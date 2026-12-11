use crate::history::HistoryEntry;
use crate::limits::validate_name;
use crate::{Animation, Command, Error, Frame, Layer, MAX_LAYERS, Result, canvas_byte_len};
use std::collections::{BTreeSet, VecDeque};
mod mutation;
mod tags;
mod validation;

#[derive(Debug)]
pub struct Document {
    id: String,
    width: u32,
    height: u32,
    revision: u64,
    last_layer_id: u64,
    frames: Vec<Frame>,
    last_frame_id: u64,
    view_frame: u64,
    palette: Vec<[u8; 4]>,
    tags: crate::Tags,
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
        Self::from_parts_with_palette(
            id,
            width,
            height,
            revision,
            last_layer_id,
            layers,
            crate::DEFAULT_PALETTE.to_vec(),
        )
    }

    pub fn from_parts_with_palette(
        id: String,
        width: u32,
        height: u32,
        revision: u64,
        last_layer_id: u64,
        layers: Vec<Layer>,
        palette: Vec<[u8; 4]>,
    ) -> Result<Self> {
        Self::from_animation(
            id,
            width,
            height,
            revision,
            last_layer_id,
            palette,
            Animation {
                last_frame_id: 1,
                frames: vec![Frame::from_layers(
                    1,
                    crate::DEFAULT_FRAME_DURATION_MS,
                    layers,
                )?],
            },
        )
    }

    pub fn from_animation(
        id: String,
        width: u32,
        height: u32,
        revision: u64,
        last_layer_id: u64,
        palette: Vec<[u8; 4]>,
        animation: Animation,
    ) -> Result<Self> {
        validate_name(&id, 128)?;
        let expected = canvas_byte_len(width, height)?;
        let frames = animation.frames;
        if frames.is_empty()
            || frames.len() > crate::MAX_FRAMES
            || palette.len() > crate::MAX_PALETTE_COLORS
        {
            return Err(Error::Limit);
        }
        let mut frame_ids = BTreeSet::new();
        let first = &frames[0];
        if first.layers.len() > MAX_LAYERS
            || first.layers.len() * frames.len() * expected > crate::MAX_DOCUMENT_RASTER_BYTES
        {
            return Err(Error::Limit);
        }
        for frame in &frames {
            if frame.id == 0 || frame.id > animation.last_frame_id || !frame_ids.insert(frame.id) {
                return Err(Error::InvalidFrameId(frame.id));
            }
            crate::frame::validate_duration(frame.duration_ms)?;
            if frame.layers.len() != first.layers.len() {
                return Err(Error::Limit);
            }
            let mut layer_ids = BTreeSet::new();
            for (layer, canonical) in frame.layers.iter().zip(&first.layers) {
                if layer.id == 0
                    || layer.id > last_layer_id
                    || !layer_ids.insert(layer.id)
                    || layer.id != canonical.id
                    || layer.name != canonical.name
                {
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
        }
        Ok(Self {
            id,
            width,
            height,
            revision,
            last_layer_id,
            view_frame: first.id,
            frames,
            last_frame_id: animation.last_frame_id,
            palette,
            tags: crate::Tags::default(),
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
    pub fn last_frame_id(&self) -> u64 {
        self.last_frame_id
    }
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }
    pub fn frame(&self, id: u64) -> Option<&Frame> {
        self.frames.iter().find(|frame| frame.id == id)
    }
    pub fn frame_id(&self) -> u64 {
        if self.frame(self.view_frame).is_some() {
            self.view_frame
        } else {
            self.frames[0].id
        }
    }
    pub fn layers(&self) -> &[Layer] {
        &self.frame(self.frame_id()).expect("view frame").layers
    }
    pub fn palette(&self) -> &[[u8; 4]] {
        &self.palette
    }
    pub fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers().iter().find(|layer| layer.id == id)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn snapshot_for_frame(&self, frame: Option<u64>) -> Result<Self> {
        let view_frame = frame.unwrap_or(self.frames[0].id);
        self.frame(view_frame)
            .ok_or(Error::MissingFrame(view_frame))?;
        let mut snapshot = Self::from_animation(
            self.id.clone(),
            self.width,
            self.height,
            self.revision,
            self.last_layer_id,
            self.palette.clone(),
            Animation {
                last_frame_id: self.last_frame_id,
                frames: self.frames.clone(),
            },
        )?;
        snapshot.view_frame = view_frame;
        snapshot.tags = self.tags.clone();
        Ok(snapshot)
    }

    pub fn pixel_command(&self, layer: u64, rect: crate::Rect, rgba: Vec<u8>) -> Command {
        if self.frame_id() == self.frames[0].id {
            Command::WritePixels { layer, rect, rgba }
        } else {
            Command::WriteCelPixels {
                frame: self.frame_id(),
                layer,
                rect,
                rgba,
            }
        }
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

    pub fn validate_batch(&self, expected_revision: u64, commands: &[Command]) -> Result<()> {
        self.check_batch(expected_revision, commands).map(|_| ())
    }
}
