use crate::limits::validate_name;
use crate::{Error, MAX_DIMENSION, Result};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) pixels: Arc<Vec<u8>>,
}

impl Layer {
    pub fn from_pixels(id: u64, name: String, pixels: Vec<u8>) -> Result<Self> {
        validate_name(&name, 256)?;
        if id == 0 {
            return Err(Error::InvalidLayerId(id));
        }
        if pixels.len() > MAX_DIMENSION as usize * MAX_DIMENSION as usize * 4 {
            return Err(Error::Limit);
        }
        Ok(Self {
            id,
            name,
            pixels: Arc::new(pixels),
        })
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
