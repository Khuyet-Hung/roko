use crate::{BridgeError, protocol::MAX_FRAME_BYTES};
use serde::{Serialize, de::DeserializeOwned};
use std::io::{Read, Write};
use std::{
    net::TcpStream,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(crate) const JSON_FRAME: u8 = 1;
pub(crate) const PNG_FRAME: u8 = 2;

struct DeadlineReader<'a> {
    stream: &'a mut TcpStream,
    deadline: Instant,
    stopped: Option<&'a AtomicBool>,
}

impl Read for DeadlineReader<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let remaining = remaining(self.deadline, self.stopped)?;
            self.stream.set_read_timeout(Some(remaining))?;
            match self.stream.read(bytes) {
                Err(error)
                    if self.stopped.is_some()
                        && matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                {
                    continue;
                }
                result => return result,
            }
        }
    }
}

pub(crate) fn read_network_json<T: DeserializeOwned>(
    stream: &mut TcpStream,
    limit: usize,
    seconds: u64,
) -> Result<T, BridgeError> {
    let mut reader = DeadlineReader {
        stream,
        deadline: Instant::now() + Duration::from_secs(seconds),
        stopped: None,
    };
    read_json(&mut reader, limit)
}

pub(crate) fn read_network_png(stream: &mut TcpStream) -> Result<Vec<u8>, BridgeError> {
    let mut reader = DeadlineReader {
        stream,
        deadline: Instant::now() + Duration::from_secs(30),
        stopped: None,
    };
    read(&mut reader, PNG_FRAME, crate::protocol::MAX_PNG_BYTES)
}

pub(crate) fn read_owner_json<T: DeserializeOwned>(
    stream: &mut TcpStream,
    limit: usize,
    seconds: u64,
    stopped: &AtomicBool,
) -> Result<T, BridgeError> {
    let mut reader = DeadlineReader {
        stream,
        deadline: Instant::now() + Duration::from_secs(seconds),
        stopped: Some(stopped),
    };
    read_json(&mut reader, limit)
}

struct DeadlineWriter<'a> {
    stream: &'a mut TcpStream,
    deadline: Instant,
    stopped: &'a AtomicBool,
}

impl Write for DeadlineWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        loop {
            let remaining = remaining(self.deadline, Some(self.stopped))?;
            self.stream.set_write_timeout(Some(remaining))?;
            match self.stream.write(bytes) {
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                result => return result,
            }
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

fn remaining(deadline: Instant, stopped: Option<&AtomicBool>) -> std::io::Result<Duration> {
    if stopped.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::ConnectionAborted,
            "bridge stopped",
        ));
    }
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::TimedOut, "frame deadline exceeded")
        })?;
    Ok(if stopped.is_some() {
        remaining.min(Duration::from_millis(100))
    } else {
        remaining
    })
}

pub(crate) fn write_owner_json(
    stream: &mut TcpStream,
    value: &impl Serialize,
    stopped: &AtomicBool,
) -> Result<(), BridgeError> {
    let mut writer = DeadlineWriter {
        stream,
        deadline: Instant::now() + Duration::from_secs(30),
        stopped,
    };
    write_json(&mut writer, value)
}

pub(crate) fn write_owner_png(
    stream: &mut TcpStream,
    bytes: &[u8],
    stopped: &AtomicBool,
) -> Result<(), BridgeError> {
    let mut writer = DeadlineWriter {
        stream,
        deadline: Instant::now() + Duration::from_secs(30),
        stopped,
    };
    write(&mut writer, PNG_FRAME, bytes)
}

pub(crate) fn read(stream: &mut impl Read, kind: u8, limit: usize) -> Result<Vec<u8>, BridgeError> {
    let mut header = [0; 5];
    stream.read_exact(&mut header).map_err(io_error)?;
    let length = u32::from_be_bytes(header[..4].try_into().expect("fixed header")) as usize;
    if length == 0 || length > MAX_FRAME_BYTES || length - 1 > limit || header[4] != kind {
        return Err(BridgeError::new(
            "INVALID_FRAME",
            "invalid frame length or type",
        ));
    }
    let mut bytes = vec![0; length - 1];
    stream.read_exact(&mut bytes).map_err(io_error)?;
    Ok(bytes)
}

pub(crate) fn write(stream: &mut impl Write, kind: u8, bytes: &[u8]) -> Result<(), BridgeError> {
    if bytes.len() >= MAX_FRAME_BYTES {
        return Err(BridgeError::new("PAYLOAD_LIMIT", "frame too large"));
    }
    stream
        .write_all(&((bytes.len() + 1) as u32).to_be_bytes())
        .map_err(io_error)?;
    stream.write_all(&[kind]).map_err(io_error)?;
    stream.write_all(bytes).map_err(io_error)?;
    stream.flush().map_err(io_error)
}

pub(crate) fn read_json<T: DeserializeOwned>(
    stream: &mut impl Read,
    limit: usize,
) -> Result<T, BridgeError> {
    let bytes = read(stream, JSON_FRAME, limit)?;
    serde_json::from_slice(&bytes)
        .map_err(|_| BridgeError::new("INVALID_SCHEMA", "invalid bridge JSON schema"))
}

pub(crate) fn write_json(
    stream: &mut impl Write,
    value: &impl Serialize,
) -> Result<(), BridgeError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|_| BridgeError::new("INVALID_SCHEMA", "bridge serialization failed"))?;
    write(stream, JSON_FRAME, &bytes)
}

pub(crate) fn io_error(error: std::io::Error) -> BridgeError {
    BridgeError::new("IO_ERROR", error.to_string())
}
