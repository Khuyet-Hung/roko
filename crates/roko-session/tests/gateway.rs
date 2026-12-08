use roko_session::{
    Action, ClientId, ClientRequest, Command, CoreError, Error, Gateway, GatewayHandle,
    GatewayHost, GatewayOperation, GatewayResponse, JobOutput, JobStatus, MAX_CACHED_REQUESTS,
    Rect, Reply, Version,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn create(name: &str) -> Action {
    Action::Create {
        document_id: name.into(),
        width: 2,
        height: 1,
    }
}

fn envelope(gateway: &Gateway, client: ClientId, id: u64, action: Action) -> ClientRequest {
    ClientRequest {
        session: gateway.session_id(),
        client,
        id,
        action,
    }
}

fn document(gateway: &mut Gateway, client: ClientId) -> Version {
    let request = envelope(gateway, client, 1, create("doc"));
    let Reply::Document(info) = gateway.execute(request).unwrap() else {
        panic!("expected document")
    };
    info.version
}

#[test]
fn independent_clients_share_revisions_history_and_exact_replay() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let ui = gateway.register_client().unwrap();
    let ai = gateway.register_client().unwrap();
    let initial = document(&mut gateway, ui);
    let edit = envelope(
        &gateway,
        ai,
        1,
        Action::Edit {
            target: initial.clone(),
            commands: vec![
                Command::CreateLayer {
                    id: 1,
                    name: "pixels".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 2,
                        height: 1,
                    },
                    rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
                },
            ],
        },
    );
    let edited = gateway.execute(edit.clone()).unwrap();
    assert_eq!(gateway.execute(edit.clone()).unwrap(), edited);
    let mut conflict = edit;
    conflict.action = create("other");
    assert_eq!(
        gateway.execute(conflict).unwrap_err().session_error,
        Some(Error::RequestConflict(1))
    );
    let stale = envelope(
        &gateway,
        ui,
        2,
        Action::Undo {
            target: initial.clone(),
        },
    );
    let error = gateway.execute(stale.clone()).unwrap_err();
    assert_eq!(
        error.session_error,
        Some(Error::Core(CoreError::StaleRevision {
            expected: 0,
            current: 1
        }))
    );
    let Reply::Edited(version) = edited else {
        panic!("expected version")
    };
    let undo = envelope(&gateway, ui, 3, Action::Undo { target: version });
    let Reply::Edited(undone) = gateway.execute(undo.clone()).unwrap() else {
        panic!("expected undo")
    };
    assert_eq!(undone.revision, 2);
    assert_eq!(gateway.describe(&initial.document).unwrap().layers.len(), 0);
    assert_eq!(
        gateway.execute(undo).unwrap(),
        Reply::Edited(undone.clone())
    );
    assert_eq!(gateway.execute(stale).unwrap_err(), error);
    let redo = envelope(&gateway, ai, 2, Action::Redo { target: undone });
    gateway.execute(redo).unwrap();
    assert_eq!(
        gateway
            .describe(&initial.document)
            .unwrap()
            .version
            .revision,
        3
    );
    assert_eq!(gateway.next_request_id(ui).unwrap(), 4);
    assert_eq!(gateway.next_request_id(ai).unwrap(), 3);
}

#[test]
fn expired_requests_never_execute_and_client_slots_are_not_recycled() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let original = envelope(&gateway, client, 1, create("doc"));
    gateway.execute(original.clone()).unwrap();
    for id in 2..=MAX_CACHED_REQUESTS as u64 + 1 {
        let request = envelope(&gateway, client, id, create("doc"));
        assert_eq!(
            gateway.execute(request).unwrap_err().session_error,
            Some(Error::DuplicateDocument)
        );
    }
    assert_eq!(
        gateway.execute(original).unwrap_err().session_error,
        Some(Error::RequestExpired(1))
    );
    assert_eq!(gateway.documents().len(), 1);
    for _ in 1..16 {
        gateway.register_client().unwrap();
    }
    assert_eq!(gateway.register_client().unwrap_err().code, "CLIENT_LIMIT");
}

#[test]
fn invalid_envelopes_are_not_admitted_and_sessions_cannot_share_clients() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let mut other = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let foreign = other.register_client().unwrap();
    let invalid = envelope(&gateway, client, 0, create("doc"));
    assert_eq!(
        gateway.execute(invalid).unwrap_err().session_error,
        Some(Error::InvalidRequestId)
    );
    let unknown = envelope(&gateway, foreign, 1, create("doc"));
    assert_eq!(gateway.execute(unknown).unwrap_err().code, "UNKNOWN_CLIENT");
    let mut wrong = envelope(&gateway, client, 1, create("doc"));
    wrong.session = other.session_id();
    assert_eq!(
        gateway.execute(wrong).unwrap_err().session_error,
        Some(Error::WrongSession)
    );
    let large = envelope(
        &gateway,
        client,
        1,
        create(&"x".repeat(roko_session::MAX_REQUEST_BYTES)),
    );
    assert_eq!(
        gateway.execute(large).unwrap_err().session_error,
        Some(Error::RequestTooLarge)
    );
    assert_eq!(gateway.next_request_id(client).unwrap(), 1);
    document(&mut gateway, client);
}

#[test]
fn path_failures_are_cached_before_filesystem_changes_and_retries_cannot_change_paths() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let missing = envelope(
        &gateway,
        client,
        1,
        Action::Open {
            path: "missing.roko".into(),
        },
    );
    let error = gateway.execute(missing.clone()).unwrap_err();
    assert_eq!(error.code, "IO_ERROR");
    std::fs::write(root.path().join("missing.roko"), b"bad project").unwrap();
    assert_eq!(gateway.execute(missing).unwrap_err(), error);
    for (index, path) in [
        "../outside.roko",
        "C:/outside.roko",
        "CON.roko",
        "sub\\file.roko",
        "image.png",
    ]
    .iter()
    .enumerate()
    {
        let request = envelope(
            &gateway,
            client,
            index as u64 + 2,
            Action::Open { path: path.into() },
        );
        assert!(gateway.execute(request).is_err());
    }
    let conflict = envelope(
        &gateway,
        client,
        1,
        Action::Open {
            path: "different.roko".into(),
        },
    );
    assert_eq!(
        gateway.execute(conflict).unwrap_err().session_error,
        Some(Error::RequestConflict(1))
    );
}

fn call(handle: &GatewayHandle, operation: GatewayOperation) -> GatewayResponse {
    handle.try_send(operation).unwrap().receive().unwrap()
}

fn register(handle: &GatewayHandle) -> (roko_session::SessionId, ClientId) {
    let GatewayResponse::Registered { session, client } = call(handle, GatewayOperation::Register)
    else {
        panic!("expected client")
    };
    (session, client)
}

#[test]
fn threaded_owner_retries_after_lost_response_and_closes_with_live_handles() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let first = host.handle();
    let (session, client) = register(&first);
    let request = ClientRequest {
        session,
        client,
        id: 1,
        action: create("doc"),
    };
    let lost = first
        .try_send(GatewayOperation::Submit(request.clone()))
        .unwrap();
    drop(lost);
    let reconnected = host.handle();
    let GatewayResponse::Reply(Reply::Document(info)) =
        call(&reconnected, GatewayOperation::Submit(request))
    else {
        panic!("expected original result")
    };
    assert_eq!(info.version.revision, 0);
    let GatewayResponse::Documents(documents) = call(&first, GatewayOperation::Documents) else {
        panic!("expected list")
    };
    assert_eq!(documents.len(), 1);
    drop(host);
    assert_eq!(
        first
            .try_send(GatewayOperation::Documents)
            .err()
            .unwrap()
            .code,
        "OWNER_UNAVAILABLE"
    );
}

#[test]
fn file_jobs_commit_only_on_explicit_poll_and_open_retry_survives_deleted_source() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let ui = gateway.register_client().unwrap();
    let ai = gateway.register_client().unwrap();
    let target = document(&mut gateway, ui);
    let save = envelope(
        &gateway,
        ai,
        1,
        Action::Save {
            target: target.clone(),
            path: "test.roko".into(),
        },
    );
    let Reply::Job(job) = gateway.execute(save.clone()).unwrap() else {
        panic!("expected job")
    };
    std::thread::sleep(Duration::from_millis(30));
    assert!(!root.path().join("test.roko").exists());
    assert_eq!(gateway.execute(save).unwrap(), Reply::Job(job));
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = gateway.poll_job(job).unwrap();
        if matches!(status, JobStatus::Succeeded(JobOutput::Saved(_))) {
            break;
        }
        assert!(!matches!(status, JobStatus::Failed(_)));
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    let close = envelope(&gateway, ui, 2, Action::Close { target });
    gateway.execute(close).unwrap();
    let open = envelope(
        &gateway,
        ai,
        2,
        Action::Open {
            path: PathBuf::from("test.roko"),
        },
    );
    let result = gateway.execute(open.clone()).unwrap();
    std::fs::remove_file(root.path().join("test.roko")).unwrap();
    assert_eq!(gateway.execute(open).unwrap(), result);
}

#[test]
fn simultaneous_clients_are_serialized_and_only_one_can_commit_the_same_revision() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let handle = host.handle();
    let (session, ui) = register(&handle);
    let (_, ai) = register(&handle);
    let GatewayResponse::Reply(Reply::Document(info)) = call(
        &handle,
        GatewayOperation::Submit(ClientRequest {
            session,
            client: ui,
            id: 1,
            action: create("doc"),
        }),
    ) else {
        panic!("expected document")
    };
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
    let workers: Vec<_> = [(ui, 2), (ai, 1)]
        .into_iter()
        .map(|(client, id)| {
            let handle = host.handle();
            let barrier = barrier.clone();
            let target = info.version.clone();
            std::thread::spawn(move || {
                barrier.wait();
                handle
                    .try_send(GatewayOperation::Submit(ClientRequest {
                        session,
                        client,
                        id,
                        action: Action::Edit {
                            target,
                            commands: vec![Command::CreateLayer {
                                id: 1,
                                name: "shared".into(),
                            }],
                        },
                    }))
                    .unwrap()
                    .receive()
            })
        })
        .collect();
    barrier.wait();
    let results: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| result
                .as_ref()
                .err()
                .is_some_and(|error| error.code == "STALE_REVISION"))
            .count(),
        1
    );
    let GatewayResponse::Document(current) =
        call(&handle, GatewayOperation::Describe(info.version.document))
    else {
        panic!("expected metadata")
    };
    assert_eq!(current.version.revision, 1);
    assert_eq!(current.layers.len(), 1);
}
