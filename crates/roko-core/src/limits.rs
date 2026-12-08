use crate::{Error, Result};

pub const MAX_DIMENSION: u32 = 1024;
pub const MAX_LAYERS: usize = 16;
pub const MAX_COMMANDS: usize = 128;
pub const MAX_BATCH_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_HISTORY_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_HISTORY_ENTRIES: usize = 128;

pub fn canvas_byte_len(width: u32, height: u32) -> Result<usize> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(Error::Dimensions);
    }
    Ok(width as usize * height as usize * 4)
}

pub(crate) fn validate_name(name: &str, max_bytes: usize) -> Result<()> {
    if name.trim().is_empty() || name.len() > max_bytes || name.chars().any(char::is_control) {
        return Err(Error::InvalidName);
    }
    Ok(())
}
