pub mod common;
use common::Client;
use roko_session::{
    Action, Command, JobOutput, JobStatus, Rect, Reply, RotationDirection, Version,
};

fn painted(client: &mut Client) -> Version {
    let Reply::Document(info) = client
        .request(Action::Create {
            document_id: "rotate".into(),
            width: 3,
            height: 3,
        })
        .unwrap()
    else {
        panic!("document")
    };
    client.edit(
        info.version,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "base".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                rgba: vec![255, 0, 0, 255, 17, 29, 43, 0],
            },
        ],
    )
}

fn action(target: Version) -> Action {
    Action::Rotate {
        target,
        layer: 1,
        region: Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        },
        direction: RotationDirection::Clockwise,
    }
}

#[test]
fn rotate_owner_poll_replay_history_and_project_roundtrip() {
    let mut client = Client::default();
    let before = painted(&mut client);
    let request = client.prepare(action(before.clone()));
    let Reply::Job(job) = client.session.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    assert_eq!(
        client.session.execute(request.clone()).unwrap(),
        Reply::Job(job)
    );
    assert_eq!(
        client.session.describe(&before.document).unwrap().version,
        before
    );
    let JobOutput::Rotated {
        version,
        destination,
        changed_pixels,
        ..
    } = client.output(job)
    else {
        panic!("rotated")
    };
    assert_eq!(
        destination,
        Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 2
        }
    );
    assert_eq!(changed_pixels, 2);
    assert_eq!(version.revision, 2);
    assert_eq!(client.session.execute(request).unwrap(), Reply::Job(job));
    let Reply::Edited(undone) = client.request(Action::Undo { target: version }).unwrap() else {
        panic!("undo")
    };
    let noop = Action::Rotate {
        target: undone.clone(),
        layer: 1,
        region: Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        direction: RotationDirection::Counterclockwise,
    };
    let noop_job = client.start(noop);
    assert!(
        matches!(client.output(noop_job), JobOutput::Rotated { version, changed_pixels: 0, .. } if version == undone)
    );
    assert!(client.session.describe(&undone.document).unwrap().can_redo);
    let Reply::Edited(redone) = client.request(Action::Redo { target: undone }).unwrap() else {
        panic!("redo")
    };
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("rotate.roko");
    let job = client.start(Action::Save {
        target: redone.clone(),
        path: path.clone(),
    });
    assert!(matches!(client.output(job), JobOutput::Saved(_)));
    let raw = std::fs::read(&path).unwrap();
    let expected = [
        255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 17, 29, 43, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(&raw[raw.len() - 36..], expected);
    client.request(Action::Close { target: redone }).unwrap();
    let job = client.start(Action::Open { path });
    let JobOutput::Opened(info) = client.output(job) else {
        panic!("opened")
    };
    let job = client.start(Action::Save {
        target: info.version,
        path: root.path().join("again.roko"),
    });
    client.output(job);
    assert_eq!(std::fs::read(root.path().join("again.roko")).unwrap(), raw);
}

#[test]
fn rotate_cancel_stale_no_op_stale_and_out_of_bounds_do_not_commit() {
    let mut client = Client::default();
    let before = painted(&mut client);
    let job = client.start(action(before.clone()));
    client.request(Action::Cancel { job }).unwrap();
    assert_eq!(client.wait(job), JobStatus::Cancelled);
    let job = client.start(action(before.clone()));
    let current = client.edit(
        before,
        vec![Command::WritePixels {
            layer: 1,
            rect: Rect {
                x: 2,
                y: 2,
                width: 1,
                height: 1,
            },
            rgba: vec![1; 4],
        }],
    );
    assert!(
        matches!(client.wait(job), JobStatus::Failed(error) if error.code() == "STALE_REVISION")
    );
    let job = client.start(Action::Rotate {
        target: current.clone(),
        layer: 1,
        region: Rect {
            x: 2,
            y: 2,
            width: 1,
            height: 1,
        },
        direction: RotationDirection::Clockwise,
    });
    let Reply::Edited(current) = client.request(Action::Undo { target: current }).unwrap() else {
        panic!("undo")
    };
    assert!(
        matches!(client.wait(job), JobStatus::Failed(error) if error.code() == "STALE_REVISION")
    );
    for (layer, region, code) in [
        (
            1,
            Rect {
                x: 0,
                y: 2,
                width: 2,
                height: 1,
            },
            "INVALID_RECT",
        ),
        (
            1,
            Rect {
                x: u32::MAX,
                y: 0,
                width: 2,
                height: 1,
            },
            "INVALID_RECT",
        ),
        (
            2,
            Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            "MISSING_LAYER",
        ),
    ] {
        let job = client.start(Action::Rotate {
            target: current.clone(),
            layer,
            region,
            direction: RotationDirection::Clockwise,
        });
        assert!(matches!(client.wait(job), JobStatus::Failed(error) if error.code() == code));
        assert_eq!(
            client.session.describe(&current.document).unwrap().version,
            current
        );
        assert!(client.session.describe(&current.document).unwrap().can_redo);
    }
}
