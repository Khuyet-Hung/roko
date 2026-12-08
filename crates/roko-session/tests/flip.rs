pub mod common;
use common::Client;
use roko_session::{Action, FlipAxis, JobOutput, JobStatus, Rect, Reply, Version};

fn action(target: Version, axis: FlipAxis) -> Action {
    Action::Flip {
        target,
        layer: 1,
        region: Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        },
        axis,
    }
}
fn result(client: &mut Client, job: roko_session::JobRef) -> (Version, u32) {
    let JobStatus::Succeeded(JobOutput::Flipped {
        version,
        changed_pixels,
        ..
    }) = client.wait(job)
    else {
        panic!("flipped")
    };
    (version, changed_pixels)
}

fn preview(client: &mut Client, target: Version) -> Vec<u8> {
    let job = client.start(Action::Preview { target });
    let JobOutput::Preview(preview) = client.output(job) else {
        panic!("preview")
    };
    preview.rgba.to_vec()
}

#[test]
fn flip_poll_retry_no_op_and_history_preserve_exact_project_pixels() {
    let mut client = Client::default();
    let before = client.painted();
    let request = client.prepare(action(before.clone(), FlipAxis::Horizontal));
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
    let (flipped, count) = result(&mut client, job);
    assert_eq!(count, 2);
    assert_eq!(flipped.revision, 2);
    assert_eq!(
        preview(&mut client, flipped.clone()),
        [0, 0, 0, 0, 255, 0, 0, 255]
    );
    assert_eq!(result(&mut client, job), (flipped.clone(), 2));
    assert_eq!(client.session.execute(request).unwrap(), Reply::Job(job));
    let Reply::Edited(undone) = client.request(Action::Undo { target: flipped }).unwrap() else {
        panic!("undo")
    };
    let job = client.start(action(undone.clone(), FlipAxis::Vertical));
    assert_eq!(result(&mut client, job), (undone.clone(), 0));
    assert!(client.session.describe(&undone.document).unwrap().can_redo);
    let Reply::Edited(redone) = client.request(Action::Redo { target: undone }).unwrap() else {
        panic!("redo")
    };
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("flip.roko");
    let job = client.start(Action::Save {
        target: redone.clone(),
        path: path.clone(),
    });
    assert!(matches!(
        client.wait(job),
        JobStatus::Succeeded(JobOutput::Saved(_))
    ));
    let project = std::fs::read(&path).unwrap();
    assert_eq!(
        &project[project.len() - 8..],
        [17, 29, 43, 0, 255, 0, 0, 255]
    );
    client
        .request(Action::Close {
            target: redone.clone(),
        })
        .unwrap();
    let job = client.start(Action::Open { path });
    let JobStatus::Succeeded(JobOutput::Opened(info)) = client.wait(job) else {
        panic!("open")
    };
    assert_ne!(info.version.document.generation, redone.document.generation);
    assert_eq!(
        preview(&mut client, info.version),
        [0, 0, 0, 0, 255, 0, 0, 255]
    );
}

#[test]
fn flip_cancel_stale_and_invalid_region_do_not_modify_the_owner() {
    let mut client = Client::default();
    let before = client.painted();
    let job = client.start(action(before.clone(), FlipAxis::Horizontal));
    client.request(Action::Cancel { job }).unwrap();
    assert_eq!(client.wait(job), JobStatus::Cancelled);
    let job = client.start(action(before.clone(), FlipAxis::Vertical));
    let Reply::Edited(current) = client
        .request(Action::Undo {
            target: before.clone(),
        })
        .unwrap()
    else {
        panic!("undo")
    };
    assert!(matches!(
        client.wait(job),
        JobStatus::Failed(error) if error.code()=="STALE_REVISION"
    ));
    assert_eq!(
        client.session.describe(&current.document).unwrap().version,
        current
    );
    let invalid = Action::Flip {
        target: current.clone(),
        layer: 1,
        region: Rect {
            x: u32::MAX,
            y: 0,
            width: 2,
            height: 1,
        },
        axis: FlipAxis::Horizontal,
    };
    let job = client.start(invalid);
    assert!(matches!(client.wait(job), JobStatus::Failed(error) if error.code()=="MISSING_LAYER"));
    let Reply::Edited(current) = client.request(Action::Redo { target: current }).unwrap() else {
        panic!("redo")
    };
    let job = client.start(Action::Flip {
        target: current.clone(),
        layer: 1,
        region: Rect {
            x: u32::MAX,
            y: 0,
            width: 2,
            height: 1,
        },
        axis: FlipAxis::Horizontal,
    });
    assert!(matches!(client.wait(job), JobStatus::Failed(error) if error.code()=="INVALID_RECT"));
    assert_eq!(
        client.session.describe(&current.document).unwrap().version,
        current
    );
}
