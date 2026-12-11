use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid spritesheet: {0}")]
    Spritesheet(&'static str),
    #[error("spritesheet destination already exists; choose a new path")]
    DestinationExists,
    #[error("spritesheet export cancelled")]
    Cancelled,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Core(#[from] roko_core::Error),
    #[error(transparent)]
    Png(#[from] png::EncodingError),
    #[error("invalid project: {0}")]
    Format(&'static str),
}
pub type Result<T> = std::result::Result<T, Error>;
