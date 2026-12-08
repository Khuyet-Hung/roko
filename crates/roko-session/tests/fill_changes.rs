use roko_session::{Action, ClientRequest, Command, Gateway, JobOutput, JobStatus, Reply};
use std::time::{Duration, Instant};

fn poll(gateway: &mut Gateway, job: roko_session::JobRef) -> JobStatus {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = gateway.poll_job(job).unwrap();
        if gateway.job_is_settled(job).unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn fill_emits_one_event_at_poll_and_no_op_preserves_redo_without_events() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let session = gateway.session_id();
    let submit = |id, action| ClientRequest {
        session,
        client,
        id,
        action,
    };
    let Reply::Document(info) = gateway
        .execute(submit(
            1,
            Action::Create {
                document_id: "feed".into(),
                width: 3,
                height: 3,
            },
        ))
        .unwrap()
    else {
        panic!("document")
    };
    let Reply::Edited(before) = gateway
        .execute(submit(
            2,
            Action::Edit {
                target: info.version,
                commands: vec![Command::CreateLayer {
                    id: 1,
                    name: "base".into(),
                }],
            },
        ))
        .unwrap()
    else {
        panic!("layer")
    };
    let request = submit(
        3,
        Action::Fill {
            region: None,
            target: before.clone(),
            layer: 1,
            x: 0,
            y: 0,
            rgba: [1, 2, 3, 255],
        },
    );
    let Reply::Job(job) = gateway.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    assert_eq!(gateway.snapshot().0, 2);
    assert_eq!(gateway.execute(request.clone()).unwrap(), Reply::Job(job));
    let status = poll(&mut gateway, job);
    let JobStatus::Succeeded(JobOutput::Filled {
        version,
        changed_pixels,
        ..
    }) = &status
    else {
        panic!("filled")
    };
    assert_eq!(*changed_pixels, 9);
    assert_eq!(gateway.changes_since(2).unwrap().entries.len(), 1);
    assert_eq!(gateway.snapshot().0, 3);
    assert_eq!(gateway.poll_job(job).unwrap(), status);
    gateway.execute(request).unwrap();
    assert_eq!(gateway.snapshot().0, 3);
    let Reply::Edited(undone) = gateway
        .execute(submit(
            4,
            Action::Undo {
                target: version.clone(),
            },
        ))
        .unwrap()
    else {
        panic!("undo")
    };
    let Reply::Job(no_op) = gateway
        .execute(submit(
            5,
            Action::Fill {
                region: None,
                target: undone.clone(),
                layer: 1,
                x: 2,
                y: 2,
                rgba: [0; 4],
            },
        ))
        .unwrap()
    else {
        panic!("no-op job")
    };
    assert_eq!(
        poll(&mut gateway, no_op),
        JobStatus::Succeeded(JobOutput::Filled {
            version: undone.clone(),
            layer: 1,
            changed_pixels: 0
        })
    );
    assert_eq!(gateway.snapshot().0, 4);
    assert!(gateway.describe(&undone.document).unwrap().can_redo);
    let stale = gateway
        .execute(submit(
            6,
            Action::Fill {
                region: None,
                target: before,
                layer: 1,
                x: 0,
                y: 0,
                rgba: [1; 4],
            },
        ))
        .unwrap_err();
    assert_eq!(stale.code, "STALE_REVISION");
    assert_eq!(gateway.snapshot().0, 4);
}
