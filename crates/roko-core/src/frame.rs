use crate::{Error, Layer, Result};

pub const MAX_FRAMES: usize = 64;
pub const MAX_DOCUMENT_RASTER_BYTES: usize = 64 * 1024 * 1024;
pub const DEFAULT_FRAME_DURATION_MS: u32 = 100;
pub const MAX_FRAME_DURATION_MS: u32 = 60000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub(crate) id: u64,
    pub(crate) duration_ms: u32,
    pub(crate) layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Animation {
    pub last_frame_id: u64,
    pub frames: Vec<Frame>,
}

impl Frame {
    pub fn from_layers(id: u64, duration_ms: u32, layers: Vec<Layer>) -> Result<Self> {
        if id == 0 {
            return Err(Error::InvalidFrameId(id));
        }
        validate_duration(duration_ms)?;
        Ok(Self {
            id,
            duration_ms,
            layers,
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn duration_ms(&self) -> u32 {
        self.duration_ms
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }
}

pub(crate) fn validate_duration(duration_ms: u32) -> Result<()> {
    if duration_ms == 0 || duration_ms > MAX_FRAME_DURATION_MS {
        Err(Error::InvalidFrameDuration)
    } else {
        Ok(())
    }
}
