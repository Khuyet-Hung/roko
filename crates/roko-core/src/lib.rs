//! Validated RGBA8 documents and reversible commands, independent of UI and transport.

use std::collections::{BTreeSet, VecDeque};
use thiserror::Error;

pub const MAX_DIMENSION: u32 = 1024;
pub const MAX_LAYERS: usize = 16;
pub const MAX_COMMANDS: usize = 128;
pub const MAX_BATCH_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_HISTORY_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_HISTORY_ENTRIES: usize = 128;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("canvas dimensions must be in 1..={MAX_DIMENSION}")]
    Dimensions,
    #[error("invalid document ID or layer name")]
    InvalidName,
    #[error("stale revision: expected {expected}, current {current}")]
    StaleRevision { expected: u64, current: u64 },
    #[error("revision counter exhausted")]
    RevisionExhausted,
    #[error("layer ID {0} must be nonzero, unique and greater than the ID high-water mark")]
    InvalidLayerId(u64),
    #[error("layer {0} does not exist")]
    MissingLayer(u64),
    #[error("rectangle must be nonempty and completely inside the canvas")]
    InvalidRect,
    #[error("RGBA buffer length mismatch: expected {expected}, got {actual}")]
    BufferLength { expected: usize, actual: usize },
    #[error("layer, batch or history resource limit exceeded")]
    Limit,
    #[error("batch must contain at least one command")]
    EmptyBatch,
    #[error("nothing to undo or redo")]
    EmptyHistory,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Pixel region with exclusive right/bottom edges. Coordinates never imply clipping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn byte_len(self, width: u32, height: u32) -> Result<usize> {
        if self.width == 0
            || self.height == 0
            || self.x.checked_add(self.width).is_none_or(|x| x > width)
            || self.y.checked_add(self.height).is_none_or(|y| y > height)
        {
            return Err(Error::InvalidRect);
        }
        Ok(self.width as usize * self.height as usize * 4)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    id: u64,
    name: String,
    pixels: Vec<u8>,
}

impl Layer {
    /// Construct persisted layer data. Document::from_parts validates canvas size and IDs.
    pub fn from_pixels(id: u64, name: String, pixels: Vec<u8>) -> Result<Self> {
        validate_name(&name, 256)?;
        if id == 0 {
            return Err(Error::InvalidLayerId(id));
        }
        if pixels.len() > MAX_DIMENSION as usize * MAX_DIMENSION as usize * 4 {
            return Err(Error::Limit);
        }
        Ok(Self { id, name, pixels })
    }

    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

#[derive(Debug)]
pub enum Command {
    /// IDs are chosen by the caller and increase across the whole document lifetime.
    CreateLayer { id: u64, name: String },
    /// Replace RGBA bytes exactly, including RGB under zero alpha; no blending.
    WritePixels {
        layer: u64,
        rect: Rect,
        rgba: Vec<u8>,
    },
}

#[derive(Debug)]
enum Delta {
    Created {
        id: u64,
        name: String,
    },
    /// Swapping the region makes this delta work in both directions.
    Pixels {
        layer: u64,
        rect: Rect,
        previous: Vec<u8>,
    },
}

#[derive(Debug)]
struct HistoryEntry {
    deltas: Vec<Delta>,
    bytes: usize,
}

#[derive(Debug)]
pub struct Document {
    id: String,
    width: u32,
    height: u32,
    revision: u64,
    last_layer_id: u64,
    layers: Vec<Layer>,
    undo: VecDeque<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    history_bytes: usize,
}

impl Document {
    pub fn new(id: String, width: u32, height: u32) -> Result<Self> {
        Self::from_parts(id, width, height, 0, 0, Vec::new())
    }

    /// Restores content/revision/high-water mark, with empty session history.
    pub fn from_parts(
        id: String,
        width: u32,
        height: u32,
        revision: u64,
        last_layer_id: u64,
        layers: Vec<Layer>,
    ) -> Result<Self> {
        validate_name(&id, 128)?;
        let expected = canvas_byte_len(width, height)?;
        if layers.len() > MAX_LAYERS {
            return Err(Error::Limit);
        }
        let mut ids = BTreeSet::new();
        for layer in &layers {
            if layer.id == 0 || layer.id > last_layer_id || !ids.insert(layer.id) {
                return Err(Error::InvalidLayerId(layer.id));
            }
            validate_name(&layer.name, 256)?;
            if layer.pixels.len() != expected {
                return Err(Error::BufferLength {
                    expected,
                    actual: layer.pixels.len(),
                });
            }
        }
        Ok(Self {
            id,
            width,
            height,
            revision,
            last_layer_id,
            layers,
            undo: VecDeque::new(),
            redo: Vec::new(),
            history_bytes: 0,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn last_layer_id(&self) -> u64 {
        self.last_layer_id
    }
    /// Bottom-to-top stacking order.
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }
    pub fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn next_revision(&self, expected: u64) -> Result<u64> {
        if expected != self.revision {
            return Err(Error::StaleRevision {
                expected,
                current: self.revision,
            });
        }
        self.revision.checked_add(1).ok_or(Error::RevisionExhausted)
    }

    /// Validate the entire batch before changing document state or history.
    pub fn apply(&mut self, expected_revision: u64, commands: Vec<Command>) -> Result<u64> {
        let revision = self.next_revision(expected_revision)?;
        if commands.is_empty() {
            return Err(Error::EmptyBatch);
        }
        if commands.len() > MAX_COMMANDS {
            return Err(Error::Limit);
        }
        let mut known: BTreeSet<u64> = self.layers.iter().map(|l| l.id).collect();
        let mut last_id = self.last_layer_id;
        let mut payload_bytes = 0usize;
        let mut history_bytes = 0usize;
        let layer_bytes = canvas_byte_len(self.width, self.height)?;
        for command in &commands {
            match command {
                Command::CreateLayer { id, name } => {
                    validate_name(name, 256)?;
                    if *id <= last_id {
                        return Err(Error::InvalidLayerId(*id));
                    }
                    if known.len() == MAX_LAYERS {
                        return Err(Error::Limit);
                    }
                    known.insert(*id);
                    last_id = *id;
                    history_bytes += layer_bytes + name.len();
                }
                Command::WritePixels { layer, rect, rgba } => {
                    if !known.contains(layer) {
                        return Err(Error::MissingLayer(*layer));
                    }
                    let expected = rect.byte_len(self.width, self.height)?;
                    if rgba.len() != expected {
                        return Err(Error::BufferLength {
                            expected,
                            actual: rgba.len(),
                        });
                    }
                    payload_bytes += expected;
                    history_bytes += expected;
                }
            }
            if payload_bytes > MAX_BATCH_BYTES || history_bytes > MAX_HISTORY_BYTES {
                return Err(Error::Limit);
            }
        }

        let mut deltas = Vec::with_capacity(commands.len());
        for command in commands {
            match command {
                Command::CreateLayer { id, name } => {
                    self.layers.push(Layer {
                        id,
                        name: name.clone(),
                        pixels: vec![0; layer_bytes],
                    });
                    deltas.push(Delta::Created { id, name });
                }
                Command::WritePixels {
                    layer,
                    rect,
                    mut rgba,
                } => {
                    swap_region(&mut self.layers, self.width, layer, rect, &mut rgba);
                    deltas.push(Delta::Pixels {
                        layer,
                        rect,
                        previous: rgba,
                    });
                }
            }
        }
        self.history_bytes -= self.redo.iter().map(|e| e.bytes).sum::<usize>();
        self.redo.clear();
        self.history_bytes += history_bytes;
        self.undo.push_back(HistoryEntry {
            deltas,
            bytes: history_bytes,
        });
        while self.history_bytes > MAX_HISTORY_BYTES || self.undo.len() > MAX_HISTORY_ENTRIES {
            self.history_bytes -= self.undo.pop_front().expect("new entry exists").bytes;
        }
        self.last_layer_id = last_id;
        self.revision = revision;
        Ok(revision)
    }

    pub fn undo(&mut self, expected_revision: u64) -> Result<u64> {
        let revision = self.next_revision(expected_revision)?;
        let mut entry = self.undo.pop_back().ok_or(Error::EmptyHistory)?;
        for delta in entry.deltas.iter_mut().rev() {
            match delta {
                Delta::Created { id, .. } => {
                    let index = self
                        .layers
                        .iter()
                        .position(|l| l.id == *id)
                        .expect("history layer exists");
                    self.layers.remove(index);
                }
                Delta::Pixels {
                    layer,
                    rect,
                    previous,
                } => {
                    swap_region(&mut self.layers, self.width, *layer, *rect, previous);
                }
            }
        }
        self.redo.push(entry);
        self.revision = revision;
        Ok(revision)
    }

    pub fn redo(&mut self, expected_revision: u64) -> Result<u64> {
        let revision = self.next_revision(expected_revision)?;
        let mut entry = self.redo.pop().ok_or(Error::EmptyHistory)?;
        for delta in &mut entry.deltas {
            match delta {
                Delta::Created { id, name } => self.layers.push(Layer {
                    id: *id,
                    name: name.clone(),
                    pixels: vec![0; self.width as usize * self.height as usize * 4],
                }),
                Delta::Pixels {
                    layer,
                    rect,
                    previous,
                } => {
                    swap_region(&mut self.layers, self.width, *layer, *rect, previous);
                }
            }
        }
        self.undo.push_back(entry);
        self.revision = revision;
        Ok(revision)
    }
}

pub fn canvas_byte_len(width: u32, height: u32) -> Result<usize> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(Error::Dimensions);
    }
    Ok(width as usize * height as usize * 4)
}

fn validate_name(name: &str, max_bytes: usize) -> Result<()> {
    if name.trim().is_empty() || name.len() > max_bytes || name.chars().any(char::is_control) {
        return Err(Error::InvalidName);
    }
    Ok(())
}

fn swap_region(layers: &mut [Layer], width: u32, id: u64, rect: Rect, pixels: &mut [u8]) {
    let layer = layers
        .iter_mut()
        .find(|l| l.id == id)
        .expect("validated layer exists");
    let row_bytes = rect.width as usize * 4;
    for row in 0..rect.height as usize {
        let start = ((rect.y as usize + row) * width as usize + rect.x as usize) * 4;
        layer.pixels[start..start + row_bytes]
            .swap_with_slice(&mut pixels[row * row_bytes..(row + 1) * row_bytes]);
    }
}
