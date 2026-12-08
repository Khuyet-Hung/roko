use crate::{BridgeError, protocol::PROTOCOL_VERSION, security};
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
};
use subtle::ConstantTimeEq;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Descriptor {
    pub version: u32,
    pub address: SocketAddr,
    pub session_id: String,
    pub token: String,
}

impl Descriptor {
    pub(crate) fn read(path: &Path) -> Result<Self, BridgeError> {
        security::verify(
            path.parent()
                .ok_or_else(|| BridgeError::new("PATH_DENIED", "endpoint needs a parent"))?,
        )
        .map_err(crate::frame::io_error)?;
        security::verify(path).map_err(crate::frame::io_error)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(crate::frame::io_error)?
            .take(4097)
            .read_to_end(&mut bytes)
            .map_err(crate::frame::io_error)?;
        if bytes.len() > 4096 {
            return Err(BridgeError::new("PAYLOAD_LIMIT", "descriptor too large"));
        }
        let descriptor: Self = serde_json::from_slice(&bytes)
            .map_err(|_| BridgeError::new("INVALID_SCHEMA", "invalid endpoint descriptor"))?;
        if descriptor.version != PROTOCOL_VERSION {
            return Err(BridgeError::new(
                "PROTOCOL_MISMATCH",
                "unsupported endpoint version",
            ));
        }
        if descriptor.address.ip() != std::net::Ipv4Addr::LOCALHOST
            || descriptor.address.port() == 0
            || descriptor.token.len() != 64
        {
            return Err(BridgeError::new("PATH_DENIED", "invalid loopback endpoint"));
        }
        descriptor
            .session_id
            .parse::<roko_session::SessionId>()
            .map_err(BridgeError::from)?;
        Ok(descriptor)
    }
}

pub(crate) struct Endpoint {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

impl Endpoint {
    pub(crate) fn create(descriptor: &Descriptor) -> Result<Self, BridgeError> {
        let directory = tempfile::Builder::new()
            .prefix("roko-session-")
            .tempdir()
            .map_err(crate::frame::io_error)?;
        security::protect(directory.path()).map_err(crate::frame::io_error)?;
        let path = directory.path().join("endpoint.json");
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path).map_err(crate::frame::io_error)?;
        security::protect(&path).map_err(crate::frame::io_error)?;
        serde_json::to_writer(&mut file, descriptor)
            .map_err(|_| BridgeError::new("INVALID_SCHEMA", "descriptor serialization failed"))?;
        file.flush().map_err(crate::frame::io_error)?;
        Ok(Self {
            _directory: directory,
            path,
        })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

pub(crate) fn secret() -> Result<String, BridgeError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)
        .map_err(|_| BridgeError::new("AUTH_FAILED", "system random source unavailable"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(crate) fn secret_eq(expected: &str, actual: &str) -> bool {
    expected.len() == 64
        && actual.len() == 64
        && bool::from(expected.as_bytes().ct_eq(actual.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> Descriptor {
        Descriptor {
            version: PROTOCOL_VERSION,
            address: "127.0.0.1:12345".parse().unwrap(),
            session_id: roko_session::Session::new().id().to_string(),
            token: secret().unwrap(),
        }
    }

    #[test]
    fn endpoint_is_private_and_secret_comparison_rejects_wrong_length_and_content() {
        let descriptor = descriptor();
        let endpoint = Endpoint::create(&descriptor).unwrap();
        assert_eq!(
            Descriptor::read(endpoint.path()).unwrap().session_id,
            descriptor.session_id
        );
        assert!(secret_eq(&descriptor.token, &descriptor.token));
        assert!(!secret_eq(&descriptor.token, ""));
        assert!(!secret_eq(&descriptor.token, &"x".repeat(64)));
        let path = endpoint.path().to_owned();
        drop(endpoint);
        assert!(!path.exists());
    }

    #[cfg(windows)]
    #[test]
    fn descriptor_with_world_read_acl_is_rejected_before_reading_token() {
        use windows_permissions::{
            LocalBox, SecurityDescriptor,
            constants::{SeObjectType, SecurityInformation},
            utilities, wrappers,
        };
        let endpoint = Endpoint::create(&descriptor()).unwrap();
        let user = utilities::current_process_sid().unwrap();
        let broad: LocalBox<SecurityDescriptor> =
            format!("D:P(A;;FA;;;{user})(A;;FR;;;WD)").parse().unwrap();
        wrappers::SetNamedSecurityInfo(
            endpoint.path().as_os_str(),
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Dacl | SecurityInformation::ProtectedDacl,
            None,
            None,
            broad.dacl(),
            None,
        )
        .unwrap();
        assert!(Descriptor::read(endpoint.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn descriptor_with_world_read_mode_is_rejected_before_reading_token() {
        use std::os::unix::fs::PermissionsExt;
        let endpoint = Endpoint::create(&descriptor()).unwrap();
        std::fs::set_permissions(endpoint.path(), std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(Descriptor::read(endpoint.path()).is_err());
    }
}
