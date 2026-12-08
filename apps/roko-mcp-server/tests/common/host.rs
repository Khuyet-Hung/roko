use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
};

pub struct Host {
    child: Child,
    pub descriptor: PathBuf,
    pub root: tempfile::TempDir,
}

impl Host {
    pub fn start() -> Self {
        let root = tempfile::tempdir().unwrap();
        let executable = PathBuf::from(env!("CARGO_BIN_EXE_roko-mcp-server"))
            .with_file_name(format!("roko-session-host{}", std::env::consts::EXE_SUFFIX));
        assert!(
            executable.is_file(),
            "build roko-session-host before running attached tests; cargo test --workspace builds both binaries"
        );
        let mut child = Command::new(executable)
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
        assert!(descriptor.is_file());
        Self {
            child,
            descriptor,
            root,
        }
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
