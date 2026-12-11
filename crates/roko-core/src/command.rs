use crate::Rect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    CreateTag {
        id: u64,
        name: String,
        start_frame: u64,
        end_frame: u64,
    },
    UpdateTag {
        id: u64,
        name: String,
        start_frame: u64,
        end_frame: u64,
    },
    DeleteTag {
        id: u64,
    },
    CreateFrame {
        id: u64,
        after: u64,
        source: Option<u64>,
        duration_ms: u32,
    },
    DeleteFrame {
        frame: u64,
    },
    SetFrameDuration {
        frame: u64,
        duration_ms: u32,
    },
    WriteCelPixels {
        frame: u64,
        layer: u64,
        rect: Rect,
        rgba: Vec<u8>,
    },
    SetPalette {
        colors: Vec<[u8; 4]>,
    },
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
