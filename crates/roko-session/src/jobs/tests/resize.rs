use super::*;

#[test]
fn finished_resize_worker_does_not_commit_before_poll_and_cancel_discards_plan() {
    let mut session = Session::new();
    let Reply::Document(info) = session
        .execute(Request {
            session: session.id(),
            id: 1,
            action: Action::Create {
                document_id: "resize".into(),
                width: 2,
                height: 2,
            },
        })
        .unwrap()
    else {
        panic!("document")
    };
    let Reply::Edited(version) = session
        .execute(Request {
            session: session.id(),
            id: 2,
            action: Action::Edit {
                target: info.version,
                commands: vec![
                    crate::Command::CreateLayer {
                        id: 1,
                        name: "base".into(),
                    },
                    crate::Command::WritePixels {
                        layer: 1,
                        rect: crate::Rect {
                            x: 0,
                            y: 0,
                            width: 1,
                            height: 1,
                        },
                        rgba: vec![7, 8, 9, 0],
                    },
                ],
            },
        })
        .unwrap()
    else {
        panic!("version")
    };
    let Reply::Job(job) = session
        .execute(Request {
            session: session.id(),
            id: 3,
            action: Action::Resize {
                target: version.clone(),
                layer: 1,
                region: crate::Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 2,
                },
                width: 1,
                height: 1,
            },
        })
        .unwrap()
    else {
        panic!("job")
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !session.jobs[&job.id].worker.is_finished() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        session.describe(&version.document).unwrap().version,
        version
    );
    assert_eq!(
        &session.snapshot(&version, None).unwrap().layers()[0].pixels()[..4],
        [7, 8, 9, 0]
    );
    session
        .execute(Request {
            session: session.id(),
            id: 4,
            action: Action::Cancel { job },
        })
        .unwrap();
    assert_eq!(session.poll_job(job), Ok(JobStatus::Cancelled));
    assert!(session.job_is_settled(job).unwrap());
    assert_eq!(
        session.describe(&version.document).unwrap().version,
        version
    );
    assert_eq!(
        &session.snapshot(&version, None).unwrap().layers()[0].pixels()[..4],
        [7, 8, 9, 0]
    );
}

#[test]
fn readonly_resize_preview_can_render_an_exhausted_document_revision() {
    let document = roko_core::Document::from_parts(
        "max-revision".into(),
        2,
        1,
        u64::MAX,
        1,
        vec![
            roko_core::Layer::from_pixels(1, "pixels".into(), vec![255, 0, 0, 255, 0, 0, 255, 255])
                .unwrap(),
        ],
    )
    .unwrap();
    let session = Session::new();
    let version = Version {
        document: crate::DocumentRef {
            session: session.id(),
            document_id: "max-revision".into(),
            generation: 1,
        },
        revision: u64::MAX,
    };
    let source = crate::Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    let destination = crate::Rect { width: 1, ..source };
    let output =
        crate::resize::run_resize(document, version.clone(), 1, source, destination, true).unwrap();
    let crate::worker::Output::ResizePreview(preview) = output else {
        panic!("preview")
    };
    assert_eq!(preview.preview.version, version);
    assert_eq!(&*preview.preview.rgba, [0, 0, 255, 255, 0, 0, 0, 0]);
}
