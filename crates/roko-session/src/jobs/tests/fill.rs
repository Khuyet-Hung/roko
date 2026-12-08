use super::*;

fn ready_fill() -> (Session, Version, JobRef) {
    let mut session = Session::new();
    let Reply::Document(info) = session
        .execute(Request {
            session: session.id(),
            id: 1,
            action: Action::Create {
                document_id: "fill".into(),
                width: 2,
                height: 1,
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
                commands: vec![crate::Command::CreateLayer {
                    id: 1,
                    name: "layer".into(),
                }],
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
            action: Action::Fill {
                region: None,
                target: version.clone(),
                layer: 1,
                x: 0,
                y: 0,
                rgba: [255, 0, 0, 255],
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
    assert!(matches!(session.jobs[&job.id].status, JobStatus::Queued));
    (session, version, job)
}

#[test]
fn completed_fill_is_not_a_commit_and_cancel_before_poll_survives_close_reopen() {
    let (mut session, version, job) = ready_fill();
    session
        .execute(Request {
            session: session.id(),
            id: 4,
            action: Action::Cancel { job },
        })
        .unwrap();
    session
        .execute(Request {
            session: session.id(),
            id: 5,
            action: Action::Close {
                target: version.clone(),
            },
        })
        .unwrap();
    let Reply::Document(reopened) = session
        .execute(Request {
            session: session.id(),
            id: 6,
            action: Action::Create {
                document_id: "fill".into(),
                width: 2,
                height: 1,
            },
        })
        .unwrap()
    else {
        panic!("reopen")
    };
    assert_ne!(
        reopened.version.document.generation,
        version.document.generation
    );
    assert_eq!(session.poll_job(job), Ok(JobStatus::Cancelled));
    assert!(session.job_is_settled(job).unwrap());
    assert_eq!(
        session.describe(&reopened.version.document).unwrap(),
        reopened
    );
}

#[test]
fn completed_fill_still_fails_when_revision_changes_before_owner_poll() {
    let (mut session, version, job) = ready_fill();
    session
        .execute(Request {
            session: session.id(),
            id: 4,
            action: Action::Undo {
                target: version.clone(),
            },
        })
        .unwrap();
    assert_eq!(
        session.poll_job(job),
        Ok(JobStatus::Failed(crate::Error::Core(
            roko_core::Error::StaleRevision {
                expected: 1,
                current: 2
            }
        )))
    );
    let current = session.describe(&version.document).unwrap();
    assert_eq!(current.version.revision, 2);
    assert!(current.layers.is_empty());
    assert!(current.can_redo);
}
