use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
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
