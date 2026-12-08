pub mod common;
use common::Client;
use roko_session::{Action, Command, Error, JobOutput, JobStatus, Rect};

#[test]
fn background_save_and_preview_keep_the_captured_revision_while_document_changes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("snapshot.roko");
    let mut client = Client::default();
    let original = client.painted();
    let save = client.start(Action::Save {
        target: original.clone(),
        path: path.clone(),
    });
    let preview = client.start(Action::Preview {
        target: original.clone(),
    });
    let updated = client.edit(
        original.clone(),
        vec![Command::WritePixels {
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![0, 0, 255, 255],
        }],
    );
    let JobOutput::Saved(saved) = client.output(save) else {
        panic!("expected saved artifact")
    };
    assert_eq!(saved.version, original);
    assert_eq!(saved.path, path);
    let restored = roko_io::load_project(&saved.path).unwrap();
    assert_eq!(restored.revision(), original.revision);
    assert_eq!(
        restored.layer(1).unwrap().pixels(),
        &[255, 0, 0, 255, 17, 29, 43, 0]
    );
    let JobOutput::Preview(preview) = client.output(preview) else {
        panic!("expected preview")
    };
    assert_eq!(preview.version, original);
    assert_eq!(&*preview.rgba, &[255, 0, 0, 255, 0, 0, 0, 0]);
    assert_eq!(
        client.session.describe(&updated.document).unwrap().version,
        updated
    );
    let preview = client.start(Action::Preview {
        target: updated.clone(),
    });
    let JobOutput::Preview(preview) = client.output(preview) else {
        panic!("expected preview")
    };
    assert_eq!(preview.version, updated);
    assert_eq!(&preview.rgba[..4], &[0, 0, 255, 255]);
}

#[test]
fn cancelled_file_job_never_replaces_destination_and_cleans_temporary_data() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("existing.png");
    std::fs::write(&path, b"original bytes").unwrap();
    let mut client = Client::default();
    let version = client.painted();
    let job = client.start(Action::Export {
        target: version.clone(),
        path: path.clone(),
    });
    client.request(Action::Cancel { job }).unwrap();
    assert_eq!(client.wait(job), JobStatus::Cancelled);
    assert_eq!(std::fs::read(&path).unwrap(), b"original bytes");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    assert_eq!(
        client.session.describe(&version.document).unwrap().version,
        version
    );
}

#[test]
fn duplicate_open_fails_without_replacing_document_then_reopen_gets_new_generation() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("doc.roko");
    let mut client = Client::default();
    let version = client.painted();
    let save = client.start(Action::Save {
        target: version.clone(),
        path: path.clone(),
    });
    client.output(save);
    let duplicate = client.start(Action::Open { path: path.clone() });
    assert_eq!(
        client.wait(duplicate),
        JobStatus::Failed(Error::DuplicateDocument)
    );
    assert_eq!(client.session.documents().len(), 1);
    client
        .request(Action::Close {
            target: version.clone(),
        })
        .unwrap();
    let open = client.start(Action::Open { path });
    let JobOutput::Opened(restored) = client.output(open) else {
        panic!("expected opened document")
    };
    assert_eq!(restored.version.revision, version.revision);
    assert_ne!(
        restored.version.document.generation,
        version.document.generation
    );
    assert_eq!(
        client.session.describe(&version.document),
        Err(Error::StaleDocument)
    );
    assert!(!restored.can_undo);
}

#[test]
fn cancelled_open_does_not_adopt_a_document() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("doc.roko");
    let document = roko_core::Document::new("loaded".into(), 1, 1).unwrap();
    roko_io::save_project(&path, &document).unwrap();
    let mut client = Client::default();
    let job = client.start(Action::Open { path });
    client.request(Action::Cancel { job }).unwrap();
    assert_eq!(client.wait(job), JobStatus::Cancelled);
    assert!(client.session.documents().is_empty());
}

#[test]
fn failed_publish_preserves_existing_destination_and_reports_failure() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("existing-directory");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("sentinel"), b"keep me").unwrap();
    let mut client = Client::default();
    let version = client.painted();
    let job = client.start(Action::Save {
        target: version.clone(),
        path: path.clone(),
    });
    assert!(matches!(client.wait(job), JobStatus::Failed(Error::Io(_))));
    assert_eq!(std::fs::read(path.join("sentinel")).unwrap(), b"keep me");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    assert_eq!(
        client.session.describe(&version.document).unwrap().version,
        version
    );
}

#[test]
fn invalid_project_job_does_not_change_open_documents() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("broken.roko");
    std::fs::write(&path, b"truncated").unwrap();
    let mut client = Client::default();
    let version = client.painted();
    let job = client.start(Action::Open { path });
    assert!(matches!(client.wait(job), JobStatus::Failed(Error::Io(_))));
    assert_eq!(client.session.documents().len(), 1);
    assert_eq!(
        client.session.describe(&version.document).unwrap().version,
        version
    );
}

#[test]
fn pending_open_reserves_document_capacity_until_cancelled() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("loaded.roko");
    roko_io::save_project(
        &path,
        &roko_core::Document::new("loaded".into(), 1, 1).unwrap(),
    )
    .unwrap();
    let mut client = Client::default();
    for name in ["one", "two", "three"] {
        client.create(name);
    }
    let open = client.start(Action::Open { path });
    assert_eq!(
        client.request(Action::Create {
            document_id: "overflow".into(),
            width: 1,
            height: 1
        }),
        Err(Error::DocumentLimit)
    );
    client.request(Action::Cancel { job: open }).unwrap();
    client.create("replacement");
    assert_eq!(client.wait(open), JobStatus::Cancelled);
    assert_eq!(client.session.documents().len(), 4);
    assert!(
        client
            .session
            .documents()
            .iter()
            .all(|info| info.version.document.document_id != "loaded")
    );
}
