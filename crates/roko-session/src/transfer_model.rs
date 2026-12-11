use crate::{Rect, Version};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardInfo {
    pub frame: u64,
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub byte_len: usize,
    pub source: Version,
    pub layer: u64,
    pub region: Rect,
    pub cut: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferOperation {
    Copied {
        cut: bool,
        clipboard: ClipboardInfo,
    },
    Pasted {
        clipboard: u64,
        cut: bool,
        source: Option<Version>,
        source_changed_pixels: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferResult {
    pub version: Version,
    pub layer: u64,
    pub region: Rect,
    pub changed_pixels: u32,
    pub operation: TransferOperation,
}
