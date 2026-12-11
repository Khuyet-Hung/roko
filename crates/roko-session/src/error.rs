use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("invalid spritesheet: {0}")]
    InvalidSpritesheet(String),
    #[error("spritesheet destination already exists; choose a new path")]
    DestinationExists,
    #[error("frame scope supports one layer around edit, preview, export or pixel actions")]
    InvalidFrameScope,
    #[error("the Roko clipboard is empty")]
    EmptyClipboard,
    #[error("clipboard {requested} does not match current clipboard {current}")]
    StaleClipboard { requested: u64, current: u64 },
    #[error("request or target belongs to another session")]
    WrongSession,
    #[error("invalid session ID")]
    InvalidSessionId,
    #[error("request ID must be nonzero")]
    InvalidRequestId,
    #[error("request {0} has different content")]
    RequestConflict(u64),
    #[error("request {0} is expired; it will not be executed again")]
    RequestExpired(u64),
    #[error("request envelope exceeds resource limits")]
    RequestTooLarge,
    #[error("document is not open")]
    UnknownDocument,
    #[error("document reference belongs to an earlier open generation")]
    StaleDocument,
    #[error("document ID is already open")]
    DuplicateDocument,
    #[error("document limit reached")]
    DocumentLimit,
    #[error("document has unfinished jobs")]
    DocumentBusy,
    #[error("worker or job record limit reached")]
    JobLimit,
    #[error("job is unknown")]
    UnknownJob,
    #[error("job is already terminal and cannot be cancelled")]
    CannotCancel,
    #[error("job worker is still running or its result has not been received")]
    JobBusy,
    #[error("counter exhausted")]
    CounterExhausted,
    #[error("worker stopped without delivering a result")]
    WorkerStopped,
    #[error("worker panicked")]
    WorkerPanicked,
    #[error("job cancelled")]
    Cancelled,
    #[error("IO failure: {0}")]
    Io(String),
    #[error(transparent)]
    Core(#[from] roko_core::Error),
}

impl From<roko_io::Error> for Error {
    fn from(error: roko_io::Error) -> Self {
        match error {
            roko_io::Error::Core(error) => Self::Core(error),
            roko_io::Error::Spritesheet(message) => Self::InvalidSpritesheet(message.into()),
            roko_io::Error::DestinationExists => Self::DestinationExists,
            roko_io::Error::Cancelled => Self::Cancelled,
            other => Self::Io(other.to_string()),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSpritesheet(_) => "INVALID_SPRITESHEET",
            Self::DestinationExists => "DESTINATION_EXISTS",
            Error::Core(roko_core::Error::MissingTag(_)) => "MISSING_TAG",
            Error::Core(roko_core::Error::InvalidTagId(_)) => "INVALID_TAG_ID",
            Error::Core(roko_core::Error::DuplicateTagName) => "DUPLICATE_TAG_NAME",
            Error::Core(roko_core::Error::InvalidTagRange) => "INVALID_TAG_RANGE",
            Error::Core(roko_core::Error::TagFrameInUse(_)) => "TAG_FRAME_IN_USE",
            Error::InvalidFrameScope => "INVALID_FRAME_SCOPE",
            Error::Core(roko_core::Error::MissingFrame(_)) => "MISSING_FRAME",
            Error::Core(roko_core::Error::InvalidFrameId(_)) => "INVALID_FRAME_ID",
            Error::Core(roko_core::Error::InvalidFrameDuration) => "INVALID_FRAME_DURATION",
            Error::Core(roko_core::Error::LastFrame) => "LAST_FRAME",
            Error::EmptyClipboard => "EMPTY_CLIPBOARD",
            Error::StaleClipboard { .. } => "STALE_CLIPBOARD",
            Error::WrongSession | Error::InvalidSessionId => "WRONG_SESSION",
            Error::InvalidRequestId => "INVALID_REQUEST_ID",
            Error::RequestConflict(_) => "REQUEST_CONFLICT",
            Error::RequestExpired(_) => "REQUEST_EXPIRED",
            Error::RequestTooLarge => "PAYLOAD_LIMIT",
            Error::UnknownDocument => "UNKNOWN_DOCUMENT",
            Error::StaleDocument => "STALE_DOCUMENT",
            Error::DuplicateDocument => "DUPLICATE_DOCUMENT",
            Error::DocumentLimit => "DOCUMENT_LIMIT",
            Error::DocumentBusy => "DOCUMENT_BUSY",
            Error::JobLimit => "JOB_LIMIT",
            Error::UnknownJob => "UNKNOWN_JOB",
            Error::CannotCancel => "CANNOT_CANCEL",
            Error::JobBusy => "JOB_BUSY",
            Error::CounterExhausted => "COUNTER_EXHAUSTED",
            Error::WorkerStopped | Error::WorkerPanicked => "WORKER_FAILED",
            Error::Cancelled => "CANCELLED",
            Error::Io(_) => "IO_ERROR",
            Error::Core(roko_core::Error::StaleRevision { .. }) => "STALE_REVISION",
            Error::Core(roko_core::Error::InvalidRect) => "INVALID_RECT",
            Error::Core(roko_core::Error::BufferLength { .. }) => "BUFFER_LENGTH",
            Error::Core(roko_core::Error::MissingLayer(_)) => "MISSING_LAYER",
            Error::Core(roko_core::Error::InvalidLayerId(_)) => "INVALID_LAYER_ID",
            Error::Core(roko_core::Error::Dimensions) => "INVALID_DIMENSIONS",
            Error::Core(roko_core::Error::InvalidName) => "INVALID_NAME",
            Error::Core(roko_core::Error::Limit) => "RESOURCE_LIMIT",
            Error::Core(roko_core::Error::EmptyBatch) => "EMPTY_BATCH",
            Error::Core(roko_core::Error::EmptyHistory) => "EMPTY_HISTORY",
            Error::Core(roko_core::Error::RevisionExhausted) => "REVISION_EXHAUSTED",
        }
    }
}
