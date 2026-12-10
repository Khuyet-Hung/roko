use crate::Version;
use std::{path::PathBuf, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResizePreview {
    pub layer: u64,
    pub region: crate::Rect,
    pub destination: crate::Rect,
    pub preview: Preview,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerInfo {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentInfo {
    pub version: Version,
    pub width: u32,
    pub height: u32,
    pub last_layer_id: u64,
    pub layers: Vec<LayerInfo>,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub version: Version,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
    pub png: Arc<[u8]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub version: Version,
    pub path: PathBuf,
}
