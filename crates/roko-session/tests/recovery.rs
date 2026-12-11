use roko_session::{
    Action, ClientRequest, Command, GatewayHandle, GatewayHost, GatewayOperation, GatewayResponse,
    JobOutput, JobStatus, RecoveryService, Rect, Reply,
};
use std::path::Path;
use std::time::{Duration, Instant};

struct Client {
    handle: GatewayHandle,
    session: roko_session::SessionId,
    client: roko_session::ClientId,
    id: u64,
}

impl Client {
    fn new(owner: &GatewayHost) -> Self {
        let handle = owner.handle();
        let GatewayResponse::Registered { session, client } = handle
            .try_send(GatewayOperation::Register)
            .unwrap()
            .receive()
            .unwrap()
        else {
            panic!("register")
        };
        Self {
            handle,
            session,
            client,
            id: 0,
        }
    }

    fn submit(&mut self, action: Action) -> Reply {
        self.id += 1;
        let GatewayResponse::Reply(reply) = self
            .handle
            .try_send(GatewayOperation::Submit(ClientRequest {
                session: self.session,
                client: self.client,
                id: self.id,
                action,
            }))
            .unwrap()
            .receive()
            .unwrap()
        else {
            panic!("submit")
        };
        reply
    }

    fn output(&mut self, action: Action) -> JobOutput {
        let Reply::Job(job) = self.submit(action) else {
            panic!("job")
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let GatewayResponse::JobState { status, settled } = self
                .handle
                .try_send(GatewayOperation::PollState(job))
                .unwrap()
                .receive()
                .unwrap()
            else {
                panic!("poll")
            };
            if settled {
                self.submit(Action::Forget { job });
                let JobStatus::Succeeded(output) = status else {
                    panic!("job failed: {status:?}")
                };
                return output;
            }
            assert!(Instant::now() < deadline, "job timeout");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn paint(client: &mut Client) -> roko_session::Version {
    let Reply::Document(info) = client.submit(Action::Create {
        document_id: "crash-fixture".into(),
        width: 2,
        height: 1,
    }) else {
        panic!("create")
    };
    let Reply::Edited(version) = client.submit(Action::Edit {
        target: info.version,
        commands: vec![
            Command::CreateLayer {
                id: 3,
                name: "nét".into(),
            },
            Command::WritePixels {
                layer: 3,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                rgba: vec![1, 2, 3, 0, 255, 0, 0, 255],
            },
            Command::SetPalette {
                colors: vec![[7, 8, 9, 0], [255, 0, 0, 255]],
            },
            Command::CreateFrame {
                id: 9,
                after: 1,
                source: Some(1),
                duration_ms: 130,
            },
            Command::CreateTag {
                id: 6,
                name: "đi".into(),
                start_frame: 1,
                end_frame: 9,
            },
        ],
    }) else {
        panic!("edit")
    };
    version
}

fn wait_checkpoint(service: &RecoveryService, revision: u64) -> std::path::PathBuf {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let status = service.handle().status();
        assert!(status.error.is_none(), "{:?}", status.error);
        for entry in status.entries {
            if let Ok(document) = roko_io::load_project(&entry.path)
                && document.revision() == revision
            {
                return entry.path;
            }
        }
        assert!(Instant::now() < deadline, "checkpoint timeout");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn recovery_crash_child() {
    let Some(root) = std::env::var_os("ROKO_RECOVERY_CRASH_ROOT") else {
        return;
    };
    let root = Path::new(&root);
    let owner = GatewayHost::start(root).unwrap();
    let mut client = Client::new(&owner);
    let version = paint(&mut client);
    let service = RecoveryService::start(owner.handle(), root, Duration::from_millis(20)).unwrap();
    let path = wait_checkpoint(&service, version.revision);
    std::fs::write(root.join("ready"), path.to_string_lossy().as_bytes()).unwrap();
    loop {
        std::thread::park_timeout(Duration::from_secs(1));
    }
}

struct ChildGuard(std::process::Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn killed_process_recovers_exact_animation_without_overwriting_user_project() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("user.roko");
    std::fs::write(&source, b"original user file").unwrap();
    let mut child = ChildGuard(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "recovery_crash_child", "--nocapture"])
            .env("ROKO_RECOVERY_CRASH_ROOT", root.path())
            .stdout(std::process::Stdio::null())
            .stderr(std::fs::File::create(root.path().join("child-stderr.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let ready = root.path().join("ready");
    while !ready.exists() {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "child exited before checkpoint"
        );
        assert!(Instant::now() < deadline, "child timeout");
        std::thread::sleep(Duration::from_millis(10));
    }
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    let path = std::path::PathBuf::from(std::fs::read_to_string(ready).unwrap());
    let owner = GatewayHost::start(root.path()).unwrap();
    let mut client = Client::new(&owner);
    let JobOutput::Opened(info) = client.output(Action::Open {
        path: path
            .strip_prefix(root.path().canonicalize().unwrap())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
            .into(),
    }) else {
        panic!("open")
    };
    assert_eq!(info.palette, [[7, 8, 9, 0], [255, 0, 0, 255]]);
    assert_eq!(info.frames.len(), 2);
    assert_eq!(info.last_frame_id, 9);
    assert_eq!(info.frames[1].duration_ms, 130);
    assert_eq!(info.tags[0].name, "đi");
    assert_eq!(info.last_tag_id, 6);
    assert!(!info.can_undo);
    let output = root.path().join("recovered.roko");
    client.output(Action::Save {
        target: info.version.clone(),
        path: "recovered.roko".into(),
    });
    let document = roko_io::load_project(output).unwrap();
    for frame in document.frames() {
        assert_eq!(frame.layers()[0].pixels(), [1, 2, 3, 0, 255, 0, 0, 255]);
    }
    assert_eq!(std::fs::read(source).unwrap(), b"original user file");
    assert_eq!(
        roko_io::load_project(path).unwrap().revision(),
        document.revision()
    );
}

#[test]
fn autosave_preserves_version_history_and_does_not_rewrite_unchanged_checkpoints() {
    let root = tempfile::tempdir().unwrap();
    let owner = GatewayHost::start(root.path()).unwrap();
    let mut client = Client::new(&owner);
    let version = paint(&mut client);
    let service =
        RecoveryService::start(owner.handle(), root.path(), Duration::from_millis(20)).unwrap();
    wait_checkpoint(&service, version.revision);
    let checkpoints = service.handle().status().checkpoints;
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(service.handle().status().checkpoints, checkpoints);
    let GatewayResponse::Document(info) = client
        .handle
        .try_send(GatewayOperation::Describe(version.document.clone()))
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("describe")
    };
    assert_eq!(info.version, version);
    assert!(info.can_undo);
    let Reply::Edited(undone) = client.submit(Action::Undo { target: version }) else {
        panic!("undo")
    };
    wait_checkpoint(&service, undone.revision);
    drop(service);
    assert_eq!(
        RecoveryService::start(owner.handle(), root.path(), Duration::ZERO)
            .err()
            .unwrap()
            .kind(),
        std::io::ErrorKind::InvalidInput
    );
}
