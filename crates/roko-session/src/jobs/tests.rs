use super::*;
mod deferred_cut;
mod fill;
mod resize;
mod rotate;
mod spritesheet;
mod transfer;
use crate::{Action, Reply, Request};
use std::time::{Duration, Instant};

fn ready_save() -> (Session, JobRef, tempfile::TempDir) {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("existing.roko"), b"original").unwrap();
    let mut session = Session::new();
    let create = Request {
        session: session.id(),
        id: 1,
        action: Action::Create {
            document_id: "doc".into(),
            width: 1,
            height: 1,
        },
    };
    let Reply::Document(document) = session.execute(create).unwrap() else {
        panic!("expected document")
    };
    let save = Request {
        session: session.id(),
        id: 2,
        action: Action::Save {
            target: document.version,
            path: directory.path().join("existing.roko"),
        },
    };
    let Reply::Job(job) = session.execute(save).unwrap() else {
        panic!("expected job")
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session.jobs[&job.id].worker.is_finished() {
        assert!(Instant::now() < deadline, "worker did not finish");
        thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(session.jobs[&job.id].status, JobStatus::Queued));
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 2);
    (session, job, directory)
}

#[test]
fn cancel_after_worker_completed_but_before_owner_commit_discards_staged_file() {
    let (mut session, job, directory) = ready_save();
    let cancel = Request {
        session: session.id(),
        id: 3,
        action: Action::Cancel { job },
    };
    assert_eq!(session.execute(cancel), Ok(Reply::Cancelled(job)));
    assert!(!session.job_is_settled(job).unwrap());
    assert_eq!(session.poll_job(job), Ok(JobStatus::Cancelled));
    assert!(session.job_is_settled(job).unwrap());
    assert_eq!(
        std::fs::read(directory.path().join("existing.roko")).unwrap(),
        b"original"
    );
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn dropping_owner_discards_completed_file_job_without_publishing() {
    let (session, _, directory) = ready_save();
    drop(session);
    assert_eq!(
        std::fs::read(directory.path().join("existing.roko")).unwrap(),
        b"original"
    );
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}
