use crate::{Action, Command, JobOutput, JobStatus, Rect, Reply, Request, Session, Version};
use std::time::{Duration, Instant};

fn submit(session: &mut Session, action: Action) -> Reply {
    session
        .execute(Request {
            session: session.id(),
            id: session.next_request_id().unwrap(),
            action,
        })
        .unwrap()
}
fn wait(session: &mut Session, job: crate::JobRef) -> JobStatus {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = session.poll_job(job).unwrap();
        if session.job_is_settled(job).unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn create(session: &mut Session, name: &str, pixels: Vec<u8>) -> Version {
    let Reply::Document(info) = submit(
        session,
        Action::Create {
            document_id: name.into(),
            width: 1,
            height: 1,
        },
    ) else {
        panic!("create")
    };
    let Reply::Edited(version) = submit(
        session,
        Action::Edit {
            target: info.version,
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
                    rgba: pixels,
                },
            ],
        },
    ) else {
        panic!("edit")
    };
    version
}
fn exhaust(session: &mut Session, version: &mut Version) {
    let document = session.snapshot(version, None).unwrap();
    let replacement = roko_core::Document::from_parts(
        document.id().into(),
        1,
        1,
        u64::MAX,
        document.last_layer_id(),
        document.layers().to_vec(),
    )
    .unwrap();
    session
        .documents
        .get_mut(&version.document.document_id)
        .unwrap()
        .document = replacement;
    version.revision = u64::MAX;
}

#[test]
fn cross_document_cut_preflights_both_before_modifying_either() {
    for source_exhausted in [true, false] {
        let mut session = Session::new();
        let mut source = create(&mut session, "source", vec![7, 8, 9, 0]);
        let mut target = create(&mut session, "target", vec![0; 4]);
        if source_exhausted {
            exhaust(&mut session, &mut source);
        } else {
            exhaust(&mut session, &mut target);
        }
        let Reply::Job(copy) = submit(
            &mut session,
            Action::Copy {
                target: source.clone(),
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
            panic!("copy")
        };
        assert!(matches!(
            wait(&mut session, copy),
            JobStatus::Succeeded(JobOutput::Transfer(_))
        ));
        let Reply::Job(paste) = submit(
            &mut session,
            Action::Paste {
                target: target.clone(),
                layer: 1,
                x: 0,
                y: 0,
                clipboard: 1,
            },
        ) else {
            panic!("paste")
        };
        assert!(
            matches!(wait(&mut session,paste),JobStatus::Failed(error) if error.code()=="REVISION_EXHAUSTED")
        );
        assert_eq!(
            session.snapshot(&source, None).unwrap().layers()[0].pixels(),
            [7, 8, 9, 0]
        );
        assert_eq!(
            session.snapshot(&target, None).unwrap().layers()[0].pixels(),
            [0; 4]
        );
        assert_eq!(session.clipboard_info().unwrap().id, 1);
    }
}
