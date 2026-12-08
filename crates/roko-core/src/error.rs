use crate::MAX_DIMENSION;
use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("canvas dimensions must be in 1..={MAX_DIMENSION}")]
    Dimensions,
    #[error("invalid document ID or layer name")]
    InvalidName,
    #[error("stale revision: expected {expected}, current {current}")]
    StaleRevision { expected: u64, current: u64 },
    #[error("revision counter exhausted")]
    RevisionExhausted,
    #[error("layer ID {0} must be nonzero, unique and greater than the ID high-water mark")]
    InvalidLayerId(u64),
    #[error("layer {0} does not exist")]
    MissingLayer(u64),
    #[error("rectangle must be nonempty and completely inside the canvas")]
    InvalidRect,
    #[error("RGBA buffer length mismatch: expected {expected}, got {actual}")]
    BufferLength { expected: usize, actual: usize },
    #[error("layer, batch or history resource limit exceeded")]
    Limit,
    #[error("batch must contain at least one command")]
    EmptyBatch,
    #[error("nothing to undo or redo")]
    EmptyHistory,
}

pub type Result<T> = std::result::Result<T, Error>;
