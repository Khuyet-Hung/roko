use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Error {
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
            other => Self::Io(other.to_string()),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
