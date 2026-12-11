use super::*;

fn ready_sheet() -> (Session, JobRef, tempfile::TempDir, crate::Version) {
    let directory = tempfile::tempdir().unwrap();
    let mut session = Session::new();
    let Reply::Document(info) = session
        .execute(Request {
            session: session.id(),
            id: 1,
            action: Action::Create {
                document_id: "sheet".into(),
                width: 2,
                height: 1,
            },
        })
        .unwrap()
    else {
        panic!("document");
    };
    let request = Request {
        session: session.id(),
        id: 2,
        action: Action::ExportSpritesheet {
            target: info.version.clone(),
            path: directory.path().join("sheet.spritesheet"),
            columns: 0,
        },
    };
    let Reply::Job(job) = session.execute(request.clone()).unwrap() else {
        panic!("job");
    };
    assert_eq!(session.execute(request), Ok(Reply::Job(job)));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session.jobs[&job.id].worker.is_finished() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(1));
    }
    assert!(!directory.path().join("sheet.spritesheet").exists());
    (session, job, directory, info.version)
}

#[test]
fn completed_sheet_worker_is_not_a_commit_and_acknowledged_cancel_discards_both_files() {
    let (mut session, job, directory, _) = ready_sheet();
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    session
        .execute(Request {
            session: session.id(),
            id: 3,
            action: Action::Cancel { job },
        })
        .unwrap();
    assert_eq!(session.poll_job(job), Ok(JobStatus::Cancelled));
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[test]
fn accepted_sheet_publishes_its_snapshot_after_an_edit_without_changing_history() {
    let (mut session, job, directory, target) = ready_sheet();
    session
        .execute(Request {
            session: session.id(),
            id: 3,
            action: Action::Edit {
                target: target.clone(),
                commands: vec![crate::Command::SetPalette { colors: vec![] }],
            },
        })
        .unwrap();
    let JobStatus::Succeeded(JobOutput::SpritesheetExported(sheet)) =
        session.poll_job(job).unwrap()
    else {
        panic!("sheet");
    };
    assert_eq!(sheet.artifact.version, target);
    let metadata =
        std::fs::read_to_string(directory.path().join("sheet.spritesheet/sheet.json")).unwrap();
    assert!(metadata.contains("\"revision\": \"0\""));
    let info = session.describe(&target.document).unwrap();
    assert_eq!(info.version.revision, 1);
    assert!(info.can_undo);
    assert!(
        std::fs::read_dir(directory.path().join("sheet.spritesheet"))
            .unwrap()
            .count()
            == 2
    );
}

#[test]
fn owner_drop_discards_completed_sheet_without_publishing() {
    let (session, _, directory, _) = ready_sheet();
    drop(session);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}
