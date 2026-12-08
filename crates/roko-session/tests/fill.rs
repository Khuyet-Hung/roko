mod common;
use common::Client;
use roko_session::{Action, CoreError, Error, JobOutput, JobStatus, Reply};

fn fill(target: roko_session::Version, rgba: [u8; 4]) -> Action {
    Action::Fill {
        region: None,
        target,
        layer: 1,
        x: 0,
        y: 0,
        rgba,
    }
}

#[test]
fn fill_poll_commits_once_and_undo_redo_save_open_preserve_exact_pixels() {
    let mut client = Client::default();
    let before = client.painted();
    let request = client.prepare(fill(before.clone(), [10, 20, 30, 128]));
    let Reply::Job(job) = client.session.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    assert_eq!(client.session.execute(request.clone()), Ok(Reply::Job(job)));
    assert_eq!(
        client.session.describe(&before.document).unwrap().version,
        before
    );
    let output = client.output(job);
    let JobOutput::Filled {
        version,
        layer,
        changed_pixels,
    } = &output
    else {
        panic!("fill")
    };
    assert_eq!((*layer, *changed_pixels, version.revision), (1, 1, 2));
    assert_eq!(
        client.session.poll_job(job),
        Ok(JobStatus::Succeeded(output.clone()))
    );
    assert_eq!(client.session.execute(request), Ok(Reply::Job(job)));
    let preview = client.start(Action::Preview {
        target: version.clone(),
    });
    let JobOutput::Preview(preview) = client.output(preview) else {
        panic!("preview")
    };
    assert_eq!(&*preview.rgba, &[10, 20, 30, 128, 0, 0, 0, 0]);
    let root = tempfile::tempdir().unwrap();
    let saved = client.start(Action::Save {
        target: version.clone(),
        path: root.path().join("fill.roko"),
    });
    client.output(saved);
    let undone = client
        .request(Action::Undo {
            target: version.clone(),
        })
        .unwrap();
    let Reply::Edited(undone) = undone else {
        panic!("undo")
    };
    let redo = client.request(Action::Redo { target: undone }).unwrap();
    let Reply::Edited(redone) = redo else {
        panic!("redo")
    };
    let preview = client.start(Action::Preview { target: redone });
    let JobOutput::Preview(preview) = client.output(preview) else {
        panic!("preview")
    };
    assert_eq!(&*preview.rgba, &[10, 20, 30, 128, 0, 0, 0, 0]);
    client
        .request(Action::Close {
            target: client.session.describe(&version.document).unwrap().version,
        })
        .unwrap();
    let opened = client.start(Action::Open {
        path: root.path().join("fill.roko"),
    });
    let JobOutput::Opened(info) = client.output(opened) else {
        panic!("open")
    };
    let preview = client.start(Action::Preview {
        target: info.version,
    });
    let JobOutput::Preview(preview) = client.output(preview) else {
        panic!("preview")
    };
    assert_eq!(&*preview.rgba, &[10, 20, 30, 128, 0, 0, 0, 0]);
}

#[test]
fn no_op_preserves_revision_and_redo_branch_and_failed_seeds_do_not_commit() {
    let mut client = Client::default();
    let before = client.painted();
    let first = client.start(fill(before, [10, 20, 30, 128]));
    let JobOutput::Filled { version, .. } = client.output(first) else {
        panic!("fill")
    };
    let Reply::Edited(undone) = client.request(Action::Undo { target: version }).unwrap() else {
        panic!("undo")
    };
    let job = client.start(fill(undone.clone(), [255, 0, 0, 255]));
    assert_eq!(
        client.output(job),
        JobOutput::Filled {
            version: undone.clone(),
            layer: 1,
            changed_pixels: 0
        }
    );
    assert!(client.session.describe(&undone.document).unwrap().can_redo);
    for (layer, x, expected) in [
        (8, 0, Error::Core(CoreError::MissingLayer(8))),
        (1, 2, Error::Core(CoreError::InvalidRect)),
    ] {
        let job = client.start(Action::Fill {
            region: None,
            target: undone.clone(),
            layer,
            x,
            y: 0,
            rgba: [0; 4],
        });
        assert_eq!(client.wait(job), JobStatus::Failed(expected));
        assert_eq!(
            client.session.describe(&undone.document).unwrap().version,
            undone
        );
    }
    assert!(client.session.describe(&undone.document).unwrap().can_redo);
}

#[test]
fn newer_commit_rejects_fill_at_poll_including_a_no_op_and_stale_start_is_cached() {
    for color in [[10, 20, 30, 255], [255, 0, 0, 255]] {
        let mut client = Client::default();
        let before = client.painted();
        let job = client.start(fill(before.clone(), color));
        let current = client.edit(
            before.clone(),
            vec![roko_session::Command::WritePixels {
                layer: 1,
                rect: roko_session::Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![0, 255, 0, 255],
            }],
        );
        assert_eq!(
            client.wait(job),
            JobStatus::Failed(Error::Core(CoreError::StaleRevision {
                expected: 1,
                current: 2
            }))
        );
        assert_eq!(
            client.session.describe(&before.document).unwrap().version,
            current
        );
        let request = client.prepare(fill(before, color));
        let failure = client.session.execute(request.clone());
        assert!(matches!(
            failure,
            Err(Error::Core(CoreError::StaleRevision { .. }))
        ));
        client.request(Action::Undo { target: current }).unwrap();
        assert_eq!(client.session.execute(request), failure);
    }
}

#[test]
fn cancellation_blocks_commit_and_request_conflicts_never_launch_a_second_job() {
    let mut client = Client::default();
    let before = client.painted();
    let request = client.prepare(fill(before.clone(), [10, 20, 30, 255]));
    let Reply::Job(job) = client.session.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    let mut conflict = request.clone();
    conflict.action = fill(before.clone(), [1; 4]);
    assert_eq!(
        client.session.execute(conflict),
        Err(Error::RequestConflict(request.id))
    );
    assert_eq!(
        client.request(Action::Close {
            target: before.clone()
        }),
        Err(Error::DocumentBusy)
    );
    client.request(Action::Cancel { job }).unwrap();
    assert_eq!(client.wait(job), JobStatus::Cancelled);
    assert_eq!(
        client.session.describe(&before.document).unwrap().version,
        before
    );
    client.request(Action::Forget { job }).unwrap();
    assert_eq!(client.session.execute(request), Ok(Reply::Job(job)));
    assert_eq!(client.session.poll_job(job), Err(Error::UnknownJob));
}

#[test]
fn expired_fill_start_cannot_launch_again_after_forget() {
    let mut client = Client::default();
    let before = client.painted();
    let request = client.prepare(fill(before, [10, 20, 30, 255]));
    let Reply::Job(job) = client.session.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    let JobOutput::Filled { version, .. } = client.output(job) else {
        panic!("fill")
    };
    client.request(Action::Forget { job }).unwrap();
    for _ in 0..roko_session::MAX_CACHED_REQUESTS {
        assert_eq!(
            client.request(Action::Redo {
                target: version.clone()
            }),
            Err(Error::Core(CoreError::EmptyHistory))
        );
    }
    assert_eq!(
        client.session.execute(request.clone()),
        Err(Error::RequestExpired(request.id))
    );
    assert_eq!(
        client.session.describe(&version.document).unwrap().version,
        version
    );
    assert!(client.session.poll_jobs().is_empty());
}
