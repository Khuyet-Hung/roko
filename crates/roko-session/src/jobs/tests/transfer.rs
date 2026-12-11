use crate::{Action, Command, JobStatus, Reply, Request};
use crate::{Error, JobRef, Rect, Session, Version};
use std::time::{Duration, Instant};

fn setup() -> (Session, Version) {
    let mut session = Session::new();
    let Reply::Document(doc) = submit(
        &mut session,
        Action::Create {
            document_id: "cut".into(),
            width: 1,
            height: 1,
        },
    ) else {
        panic!("create")
    };
    let Reply::Edited(target) = submit(
        &mut session,
        Action::Edit {
            target: doc.version,
            commands: vec![
                Command::CreateLayer {
                    id: 1,
                    name: "base".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 1,
                    },
                    rgba: vec![7, 8, 9, 0],
                },
            ],
        },
    ) else {
        panic!("edit")
    };
    (session, target)
}
fn submit(session: &mut Session, action: Action) -> Reply {
    session
        .execute(Request {
            session: session.id(),
            id: session.next_request_id().unwrap(),
            action,
        })
        .unwrap()
}
fn ready(session: &Session, job: JobRef) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !session.jobs[&job.id].worker.is_finished() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn completed_cut_worker_cannot_publish_after_cancel_or_counter_exhaustion() {
    for cancel in [true, false] {
        let (mut session, target) = setup();
        let Reply::Job(job) = submit(
            &mut session,
            Action::Copy {
                target: target.clone(),
                layer: 1,
                region: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                cut: true,
            },
        ) else {
            panic!("job")
        };
        ready(&session, job);
        assert!(session.clipboard_info().is_none());
        assert_eq!(
            session.snapshot(&target, None).unwrap().layers()[0].pixels(),
            [7, 8, 9, 0]
        );
        if cancel {
            submit(&mut session, Action::Cancel { job });
            assert_eq!(session.poll_job(job).unwrap(), JobStatus::Cancelled);
        } else {
            session.next_clipboard = u64::MAX;
            assert_eq!(
                session.poll_job(job).unwrap(),
                JobStatus::Failed(Error::CounterExhausted)
            );
        }
        assert!(session.clipboard_info().is_none());
        assert_eq!(session.describe(&target.document).unwrap().version, target);
        assert_eq!(
            session.snapshot(&target, None).unwrap().layers()[0].pixels(),
            [7, 8, 9, 0]
        );
    }
}
