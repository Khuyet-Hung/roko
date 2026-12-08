use roko_core::{Error, Rect, Result};

pub(crate) fn validate(region: Rect, width: u32, height: u32) -> Result<Rect> {
    if region.width == 0
        || region.height == 0
        || region
            .x
            .checked_add(region.width)
            .is_none_or(|end| end > width)
        || region
            .y
            .checked_add(region.height)
            .is_none_or(|end| end > height)
    {
        return Err(Error::InvalidRect);
    }
    Ok(region)
}

pub(crate) fn contains(region: Rect, x: u32, y: u32) -> bool {
    x >= region.x && y >= region.y && x < region.x + region.width && y < region.y + region.height
}
