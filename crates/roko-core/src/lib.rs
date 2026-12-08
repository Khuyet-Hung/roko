mod command;
mod document;
mod error;
mod geometry;
mod history;
mod layer;
mod limits;

pub use command::Command;
pub use document::Document;
pub use error::{Error, Result};
pub use geometry::Rect;
pub use layer::Layer;
pub use limits::{
    MAX_BATCH_BYTES, MAX_COMMANDS, MAX_DIMENSION, MAX_HISTORY_BYTES, MAX_HISTORY_ENTRIES,
    MAX_LAYERS, canvas_byte_len,
};
