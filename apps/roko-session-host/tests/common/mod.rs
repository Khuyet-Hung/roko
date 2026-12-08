use roko_bridge::{BridgeClient, protocol::Operation};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};

pub struct Host {
    pub child: Child,
    pub descriptor: PathBuf,
    pub root: tempfile::TempDir,
}

impl Host {
    pub fn start() -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_roko-session-host"))
            .arg("--root")
            .arg(root.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let descriptor = PathBuf::from(line.trim());
        assert!(descriptor.is_file(), "host must create its descriptor");
        Self {
            child,
            descriptor,
            root,
        }
    }

    pub fn endpoint(&self) -> Value {
        serde_json::from_slice(&std::fs::read(&self.descriptor).unwrap()).unwrap()
    }

    pub fn client(&self) -> BridgeClient {
        BridgeClient::connect(&self.descriptor).unwrap()
    }

    pub fn socket(&self) -> TcpStream {
        let stream = TcpStream::connect(self.endpoint()["address"].as_str().unwrap()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        stream
    }

    pub fn hello(&self, resume: Value) -> Value {
        let endpoint = self.endpoint();
        json!({"version":1,"session_id":endpoint["session_id"],"token":endpoint["token"],"resume":resume})
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(mut input) = self.child.stdin.take() {
            let _ = input.write_all(b"\n");
        }
        let _ = self.child.wait();
    }
}

pub fn send(stream: &mut TcpStream, value: &Value) {
    let bytes = serde_json::to_vec(value).unwrap();
    stream
        .write_all(&((bytes.len() + 1) as u32).to_be_bytes())
        .unwrap();
    stream.write_all(&[1]).unwrap();
    stream.write_all(&bytes).unwrap();
    stream.flush().unwrap();
}

pub fn receive(stream: &mut TcpStream) -> Value {
    let mut header = [0; 5];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(header[4], 1);
    let length = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
    assert!(length > 0 && length < 24 * 1024 * 1024);
    let mut bytes = vec![0; length - 1];
    stream.read_exact(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

pub fn operation(value: Value) -> Operation {
    serde_json::from_value(value).unwrap()
}

pub fn session(client: &mut BridgeClient) -> Value {
    client
        .execute(operation(json!({"op":"session","input":{}})))
        .unwrap()
        .json
}
