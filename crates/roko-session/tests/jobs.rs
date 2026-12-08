pub mod common;
use common::Client;
use roko_session::{Action, Error, JobOutput, JobRef, JobStatus, MAX_JOBS, Reply, Session};

#[test]
fn job_retry_returns_same_job_and_preview_contains_snapshot_identity() {
    let mut client = Client::default();
    let version = client.painted();
    let request = client.prepare(Action::Preview {
        target: version.clone(),
    });
    let Reply::Job(job) = client.session.execute(request.clone()).unwrap() else {
        panic!("expected job")
    };
    assert_eq!(client.session.execute(request), Ok(Reply::Job(job)));
    assert_eq!(client.session.poll_jobs().len(), 1);
    let JobOutput::Preview(preview) = client.output(job) else {
        panic!("expected preview")
    };
    assert_eq!(preview.version, version);
    assert_eq!((preview.width, preview.height), (2, 1));
    assert_eq!(&*preview.rgba, &[255, 0, 0, 255, 0, 0, 0, 0]);
}

#[test]
fn unreceived_results_reserve_worker_slots_and_failed_start_retry_stays_failed() {
    let mut client = Client::default();
    let version = client.painted();
    let first = client.start(Action::Preview {
        target: version.clone(),
    });
    let second = client.start(Action::Preview {
        target: version.clone(),
    });
    let third = client.prepare(Action::Preview {
        target: version.clone(),
    });
    assert_eq!(client.session.execute(third.clone()), Err(Error::JobLimit));
    client.output(first);
    client.output(second);
    assert_eq!(client.session.execute(third), Err(Error::JobLimit));
    let third = client.start(Action::Preview { target: version });
    client.output(third);
}

#[test]
fn job_record_limit_and_forget_do_not_allow_request_reexecution() {
    let mut client = Client::default();
    let version = client.painted();
    let first_request = client.prepare(Action::Preview {
        target: version.clone(),
    });
    let Reply::Job(first) = client.session.execute(first_request.clone()).unwrap() else {
        panic!("expected job")
    };
    client.output(first);
    for _ in 1..MAX_JOBS {
        let job = client.start(Action::Preview {
            target: version.clone(),
        });
        client.output(job);
    }
    assert_eq!(
        client.request(Action::Preview {
            target: version.clone()
        }),
        Err(Error::JobLimit)
    );
    client.request(Action::Forget { job: first }).unwrap();
    assert_eq!(client.session.poll_job(first), Err(Error::UnknownJob));
    assert_eq!(client.session.execute(first_request), Ok(Reply::Job(first)));
    let replacement = client.start(Action::Preview { target: version });
    assert!(replacement.id > first.id);
    client.output(replacement);
}

#[test]
fn close_is_blocked_by_pending_job_and_cancellation_releases_document_lifecycle() {
    let mut client = Client::default();
    let version = client.painted();
    let preview = client.start(Action::Preview {
        target: version.clone(),
    });
    assert_eq!(
        client.request(Action::Close {
            target: version.clone()
        }),
        Err(Error::DocumentBusy)
    );
    assert_eq!(
        client.request(Action::Forget { job: preview }),
        Err(Error::JobBusy)
    );
    let cancellation = client.prepare(Action::Cancel { job: preview });
    assert_eq!(
        client.session.execute(cancellation.clone()),
        Ok(Reply::Cancelled(preview))
    );
    assert_eq!(
        client.session.execute(cancellation),
        Ok(Reply::Cancelled(preview))
    );
    client
        .request(Action::Close {
            target: version.clone(),
        })
        .unwrap();
    assert_eq!(client.wait(preview), JobStatus::Cancelled);
    assert_eq!(
        client.session.describe(&version.document),
        Err(Error::UnknownDocument)
    );
}

#[test]
fn cannot_cancel_completed_job_or_access_a_job_from_another_session() {
    let mut client = Client::default();
    let version = client.painted();
    let job = client.start(Action::Preview { target: version });
    client.output(job);
    assert_eq!(
        client.request(Action::Cancel { job }),
        Err(Error::CannotCancel)
    );
    let foreign = JobRef {
        session: Session::new().id(),
        id: job.id,
    };
    assert_eq!(client.session.poll_job(foreign), Err(Error::WrongSession));
    assert_eq!(
        client.request(Action::Cancel { job: foreign }),
        Err(Error::WrongSession)
    );
    let unknown = JobRef {
        session: client.session.id(),
        id: job.id + 1,
    };
    assert_eq!(client.session.poll_job(unknown), Err(Error::UnknownJob));
}

#[test]
fn missing_project_produces_failed_job_and_retry_does_not_start_a_new_read() {
    let directory = tempfile::tempdir().unwrap();
    let mut client = Client::default();
    let request = client.prepare(Action::Open {
        path: directory.path().join("missing.roko"),
    });
    let Reply::Job(job) = client.session.execute(request.clone()).unwrap() else {
        panic!("expected job")
    };
    assert!(matches!(client.wait(job), JobStatus::Failed(Error::Io(_))));
    assert_eq!(client.session.execute(request), Ok(Reply::Job(job)));
    assert!(client.session.documents().is_empty());
    assert_eq!(client.session.poll_jobs().len(), 1);
}
