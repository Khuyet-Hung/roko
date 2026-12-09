use crate::history::{Delta, HistoryEntry, swap_region};
use crate::limits::validate_name;
use crate::{
    Command, Error, Layer, MAX_BATCH_BYTES, MAX_COMMANDS, MAX_HISTORY_BYTES, MAX_HISTORY_ENTRIES,
    MAX_LAYERS, Result, canvas_byte_len,
};
use std::collections::{BTreeSet, VecDeque};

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

    fn check_batch(
        &self,
        expected_revision: u64,
        commands: &[Command],
    ) -> Result<(u64, u64, usize)> {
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
        for command in commands {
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

        Ok((revision, last_id, history_bytes))
    }

    pub fn validate_batch(&self, expected_revision: u64, commands: &[Command]) -> Result<()> {
        self.check_batch(expected_revision, commands).map(|_| ())
    }

    pub fn apply(&mut self, expected_revision: u64, commands: Vec<Command>) -> Result<u64> {
        let (revision, last_id, history_bytes) = self.check_batch(expected_revision, &commands)?;
        let layer_bytes = canvas_byte_len(self.width, self.height)?;
        let mut deltas = Vec::with_capacity(commands.len());
        for command in commands {
            match command {
                Command::CreateLayer { id, name } => {
                    self.layers.push(Layer {
                        id,
                        name: name.clone(),
                        pixels: vec![0; layer_bytes].into(),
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
                    pixels: vec![0; self.width as usize * self.height as usize * 4].into(),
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
