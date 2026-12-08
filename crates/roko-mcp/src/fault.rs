use roko_session::{CoreError, Error};
use serde_json::{Value, json};

#[derive(Debug)]
pub(crate) struct Fault {
    pub(crate) code: &'static str,
    pub(crate) message: String,
    pub(crate) details: Value,
}

impl Fault {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: json!({}),
        }
    }

    pub(crate) fn json(self) -> Value {
        json!({"ok":false,"error":{"code":self.code,"message":self.message,"details":self.details}})
    }
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        let code = match &error {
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
            Error::Core(CoreError::StaleRevision { .. }) => "STALE_REVISION",
            Error::Core(CoreError::InvalidRect) => "INVALID_RECT",
            Error::Core(CoreError::BufferLength { .. }) => "BUFFER_LENGTH",
            Error::Core(CoreError::MissingLayer(_)) => "MISSING_LAYER",
            Error::Core(CoreError::InvalidLayerId(_)) => "INVALID_LAYER_ID",
            Error::Core(CoreError::Dimensions) => "INVALID_DIMENSIONS",
            Error::Core(CoreError::InvalidName) => "INVALID_NAME",
            Error::Core(CoreError::Limit) => "RESOURCE_LIMIT",
            Error::Core(CoreError::EmptyBatch) => "EMPTY_BATCH",
            Error::Core(CoreError::EmptyHistory) => "EMPTY_HISTORY",
            Error::Core(CoreError::RevisionExhausted) => "REVISION_EXHAUSTED",
        };
        let details = match &error {
            Error::Core(CoreError::StaleRevision { expected, current }) => {
                json!({"expected_revision":expected.to_string(),"current_revision":current.to_string()})
            }
            Error::RequestConflict(id) | Error::RequestExpired(id) => {
                json!({"request_id":id.to_string()})
            }
            _ => json!({}),
        };
        Self {
            code,
            message: error.to_string(),
            details,
        }
    }
}
