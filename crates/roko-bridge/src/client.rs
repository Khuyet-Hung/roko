use crate::{BridgeError, endpoint::Descriptor, frame, output::Response, protocol::*};
use std::{
    net::{Shutdown, TcpStream},
    path::Path,
    sync::Arc,
    time::Duration,
};

pub struct BridgeClient {
    descriptor: Descriptor,
    resume: Option<Resume>,
    stream: Option<TcpStream>,
    correlation: u64,
}

impl BridgeClient {
    pub fn connect(path: impl AsRef<Path>) -> Result<Self, BridgeError> {
        let mut client = Self {
            descriptor: Descriptor::read(path.as_ref())?,
            resume: None,
            stream: None,
            correlation: 0,
        };
        client.reconnect()?;
        Ok(client)
    }

    pub fn client_id(&self) -> &str {
        &self
            .resume
            .as_ref()
            .expect("authenticated client")
            .client_id
    }

    pub fn session_id(&self) -> &str {
        &self.descriptor.session_id
    }

    pub fn disconnect(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    fn reconnect(&mut self) -> Result<(), BridgeError> {
        let mut stream =
            TcpStream::connect_timeout(&self.descriptor.address, Duration::from_secs(5)).map_err(
                |_| BridgeError::new("OWNER_UNAVAILABLE", "cannot connect to session owner"),
            )?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(frame::io_error)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(frame::io_error)?;
        stream.set_nodelay(true).map_err(frame::io_error)?;
        frame::write_json(
            &mut stream,
            &Hello {
                version: PROTOCOL_VERSION,
                session_id: self.descriptor.session_id.clone(),
                token: self.descriptor.token.clone(),
                resume: self.resume.clone(),
            },
        )?;
        let welcome = match frame::read_network_json(&mut stream, 4096, 5)? {
            HandshakeResponse::Welcome(welcome) => welcome,
            HandshakeResponse::Denied { error } => return Err(error),
        };
        if welcome.version != PROTOCOL_VERSION || welcome.session_id != self.descriptor.session_id {
            return Err(BridgeError::new(
                "SESSION_CHANGED",
                "owner identity changed",
            ));
        }
        if let Some(previous) = &self.resume
            && (previous.client_id != welcome.resume.client_id
                || !crate::endpoint::secret_eq(&previous.secret, &welcome.resume.secret))
        {
            return Err(BridgeError::new(
                "AUTH_FAILED",
                "owner did not resume the original client",
            ));
        }
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .map_err(frame::io_error)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(30)))
            .map_err(frame::io_error)?;
        self.resume = Some(welcome.resume);
        self.stream = Some(stream);
        Ok(())
    }

    pub fn execute(&mut self, operation: Operation) -> Result<Response, BridgeError> {
        if self.stream.is_none() {
            self.reconnect()?;
        }
        self.correlation = self.correlation.checked_add(1).ok_or_else(|| {
            BridgeError::new("COUNTER_EXHAUSTED", "transport correlation exhausted")
        })?;
        let request = WireRequest {
            correlation_id: self.correlation.to_string(),
            operation,
        };
        let result = self.exchange(&request);
        if let Err(error) = &result
            && matches!(
                error.code.as_str(),
                "IO_ERROR" | "INVALID_FRAME" | "INVALID_SCHEMA"
            )
        {
            self.disconnect();
            let mut unknown = BridgeError::new(
                "OUTCOME_UNKNOWN",
                "response lost; retry the exact envelope on the same client and session",
            );
            unknown.details =
                serde_json::json!({"transport_code":error.code,"transport_message":error.message});
            return Err(unknown);
        }
        result
    }

    fn exchange(&mut self, request: &WireRequest) -> Result<Response, BridgeError> {
        let stream = self.stream.as_mut().expect("connected before exchange");
        frame::write_json(stream, request)?;
        let response: WireResponse = frame::read_network_json(stream, MAX_FRAME_BYTES - 1, 30)?;
        if response.correlation_id != request.correlation_id || response.image_bytes > MAX_PNG_BYTES
        {
            return Err(BridgeError::new(
                "INVALID_FRAME",
                "response correlation or image limit mismatch",
            ));
        }
        if let Some(error) = response.error {
            if response.image_bytes != 0 {
                return Err(BridgeError::new(
                    "INVALID_FRAME",
                    "error response cannot contain an image",
                ));
            }
            return Err(error);
        }
        let image = if response.image_bytes > 0 {
            if response.result["output"]["mime_type"] != "image/png" {
                return Err(BridgeError::new("INVALID_FRAME", "preview MIME mismatch"));
            }
            let bytes = frame::read_network_png(stream)?;
            if bytes.len() != response.image_bytes {
                return Err(BridgeError::new("INVALID_FRAME", "preview length mismatch"));
            }
            Some(Arc::from(bytes))
        } else {
            None
        };
        Ok(Response {
            json: response.result,
            image,
        })
    }
}
