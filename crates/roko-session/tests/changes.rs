use roko_session::{
    Action, Change, ClientId, ClientRequest, Command, Gateway, JobOutput, JobStatus, Rect, Reply,
};
use std::time::{Duration, Instant};

fn submit(gateway: &mut Gateway, client: ClientId, id: u64, action: Action) -> Reply {
    gateway
        .execute(ClientRequest {
            session: gateway.session_id(),
            client,
            id,
            action,
        })
        .unwrap()
}

#[test]
fn events_follow_commits_without_duplicate_replay_or_failed_mutations_and_closed_handles_are_explicit()
 {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let request = ClientRequest {
        session: gateway.session_id(),
        client,
        id: 1,
        action: Action::Create {
            document_id: "events".into(),
            width: 1,
            height: 1,
        },
    };
    let Reply::Document(info) = gateway.execute(request.clone()).unwrap() else {
        panic!("document")
    };
    gateway.execute(request).unwrap();
    let events = gateway.changes_since(0).unwrap();
    assert_eq!(events.cursor, 1);
    assert_eq!(events.entries.len(), 1);
    assert_eq!(events.entries[0].change, Change::Updated(info.clone()));
    let failure = ClientRequest {
        session: gateway.session_id(),
        client,
        id: 2,
        action: Action::Edit {
            target: info.version.clone(),
            commands: vec![],
        },
    };
    gateway.execute(failure).unwrap_err();
    assert_eq!(gateway.snapshot().0, 1);
    submit(
        &mut gateway,
        client,
        3,
        Action::Close {
            target: info.version.clone(),
        },
    );
    assert_eq!(
        gateway.changes_since(1).unwrap().entries[0].change,
        Change::Closed(info.version.document)
    );
    assert!(gateway.snapshot().1.is_empty());
}

#[test]
fn expired_cursor_requires_atomic_snapshot_and_replay_after_eviction_cannot_emit_changes() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let Reply::Document(info) = submit(
        &mut gateway,
        client,
        1,
        Action::Create {
            document_id: "ring".into(),
            width: 1,
            height: 1,
        },
    ) else {
        panic!("document")
    };
    let Reply::Edited(mut version) = submit(
        &mut gateway,
        client,
        2,
        Action::Edit {
            target: info.version,
            commands: vec![Command::CreateLayer {
                id: 1,
                name: "layer".into(),
            }],
        },
    ) else {
        panic!("edit")
    };
    for id in 3..=270 {
        let action = Action::Edit {
            target: version,
            commands: vec![Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![1, 2, 3, 255],
            }],
        };
        let Reply::Edited(next) = submit(&mut gateway, client, id, action) else {
            panic!("edit")
        };
        version = next;
    }
    assert_eq!(
        gateway.changes_since(0).unwrap_err().code,
        "RESYNC_REQUIRED"
    );
    let (cursor, documents) = gateway.snapshot();
    assert_eq!(cursor, 270);
    assert_eq!(documents[0].version, version);
    assert!(gateway.changes_since(cursor).unwrap().entries.is_empty());
    assert_eq!(
        gateway.changes_since(cursor + 1).unwrap_err().code,
        "INVALID_CURSOR"
    );
    assert_eq!(
        gateway.changes_since(cursor - 256).unwrap().entries.len(),
        256
    );
    let expired = ClientRequest {
        session: gateway.session_id(),
        client,
        id: 1,
        action: Action::Create {
            document_id: "ring".into(),
            width: 1,
            height: 1,
        },
    };
    assert_eq!(
        gateway.execute(expired).unwrap_err().code,
        "REQUEST_EXPIRED"
    );
    assert_eq!(gateway.snapshot().0, cursor);
}

#[test]
fn open_emits_event_only_when_owner_poll_adopts_the_document() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let Reply::Document(info) = submit(
        &mut gateway,
        client,
        1,
        Action::Create {
            document_id: "saved".into(),
            width: 1,
            height: 1,
        },
    ) else {
        panic!("document")
    };
    let Reply::Job(save) = submit(
        &mut gateway,
        client,
        2,
        Action::Save {
            target: info.version.clone(),
            path: "saved.roko".into(),
        },
    ) else {
        panic!("job")
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !gateway.poll_job(save).unwrap().is_terminal() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    submit(
        &mut gateway,
        client,
        3,
        Action::Close {
            target: info.version,
        },
    );
    let before = gateway.snapshot().0;
    let Reply::Job(open) = submit(
        &mut gateway,
        client,
        4,
        Action::Open {
            path: "saved.roko".into(),
        },
    ) else {
        panic!("job")
    };
    assert_eq!(gateway.snapshot().0, before);
    loop {
        if matches!(
            gateway.poll_job(open).unwrap(),
            JobStatus::Succeeded(JobOutput::Opened(_))
        ) {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(gateway.snapshot().0, before + 1);
    gateway.poll_job(open).unwrap();
    assert_eq!(gateway.snapshot().0, before + 1);
}
