use roko_session::{CoreError, Error};
use serde_json::{Value, json};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BridgeError {
    pub code: String,
    pub message: String,
    pub details: Value,
}

impl BridgeError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            details: json!({}),
        }
    }

    pub fn json(self) -> Value {
        json!({"ok":false,"error":{"code":self.code,"message":self.message,"details":self.details}})
    }
}

impl From<Error> for BridgeError {
    fn from(error: Error) -> Self {
        let code = error.code();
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
            code: code.to_owned(),
            message: error.to_string(),
            details,
        }
    }
}

impl From<roko_session::GatewayError> for BridgeError {
    fn from(error: roko_session::GatewayError) -> Self {
        match error.session_error {
            Some(error) => error.into(),
            None => Self::new(error.code, error.message),
        }
    }
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for BridgeError {}
