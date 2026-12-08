use crate::Rect;

#[derive(Debug)]
pub enum Command {
    CreateLayer {
        id: u64,
        name: String,
    },
    WritePixels {
        layer: u64,
        rect: Rect,
        rgba: Vec<u8>,
    },
}
