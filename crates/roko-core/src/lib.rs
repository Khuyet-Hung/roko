mod command;
mod document;
mod error;
mod frame;
mod geometry;
mod history;
mod layer;
mod limits;
mod palette;
mod tag;
pub use tag::{MAX_TAG_NAME_BYTES, MAX_TAGS, Tag, Tags};

pub use palette::{DEFAULT_PALETTE, MAX_PALETTE_COLORS};

pub use command::Command;
pub use document::Document;
pub use error::{Error, Result};
pub use frame::{
    Animation, DEFAULT_FRAME_DURATION_MS, Frame, MAX_DOCUMENT_RASTER_BYTES, MAX_FRAME_DURATION_MS,
    MAX_FRAMES,
};
pub use geometry::Rect;
pub use layer::Layer;
pub use limits::{
    MAX_BATCH_BYTES, MAX_COMMANDS, MAX_DIMENSION, MAX_HISTORY_BYTES, MAX_HISTORY_ENTRIES,
    MAX_LAYERS, canvas_byte_len,
};
