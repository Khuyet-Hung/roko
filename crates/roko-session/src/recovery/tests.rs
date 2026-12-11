use super::*;

#[test]
fn corrupt_and_interrupted_files_never_replace_a_readable_snapshot() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join(crate::SessionId::new().to_string());
    std::fs::create_dir(&directory).unwrap();
    let good = directory.join("1.roko");
    std::fs::write(
        &good,
        include_bytes!("../../../../tests/fixtures/projects/v4.roko"),
    )
    .unwrap();
    let corrupt = directory.join("2.roko");
    std::fs::write(&corrupt, b"ROKO2D\r\n").unwrap();
    std::fs::write(directory.join(".tmp-interrupted"), b"partial staged output").unwrap();
    let entries = store::scan(root.path()).unwrap();
    assert_eq!(entries.len(), 3);
    assert!(roko_io::load_project(&corrupt).is_err());
    assert_eq!(roko_io::load_project(&good).unwrap().id(), "golden");
    assert!(directory.join(".tmp-interrupted").exists());
}

#[test]
fn quota_and_unrecognized_entries_fail_without_deleting_snapshots() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join(crate::SessionId::new().to_string());
    std::fs::create_dir(&directory).unwrap();
    for index in 1..=MAX_RECOVERY_FILES + 1 {
        std::fs::write(directory.join(format!("{index}.roko")), b"retained").unwrap();
    }
    assert!(store::scan(root.path()).unwrap_err().contains("quota"));
    assert_eq!(
        std::fs::read(directory.join("1.roko")).unwrap(),
        b"retained"
    );
    std::fs::create_dir(root.path().join("unknown")).unwrap();
    assert!(store::scan(root.path()).is_err());
}

#[test]
fn byte_quota_reserves_full_snapshot_and_replacing_one_entry_reuses_its_budget() {
    let root = tempfile::tempdir().unwrap();
    let mut session = crate::Session::new();
    let crate::Reply::Document(info) = session
        .execute(crate::Request {
            session: session.id(),
            id: 1,
            action: crate::Action::Create {
                document_id: "quota".into(),
                width: 1,
                height: 1,
            },
        })
        .unwrap()
    else {
        panic!("create")
    };
    let path = root.path().join("1.roko");
    let entries = [RecoveryEntry {
        path: path.clone(),
        bytes: MAX_RECOVERY_BYTES,
        modified: std::time::SystemTime::now(),
    }];
    assert!(store::admit(&entries, &root.path().join("2.roko"), &info).is_err());
    assert!(store::admit(&entries, &path, &info).is_ok());
}

#[test]
fn existing_file_in_place_of_recovery_directory_is_an_explicit_startup_failure() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join(".roko-recovery"), b"preserve").unwrap();
    let owner = crate::GatewayHost::start(root.path()).unwrap();
    assert!(
        super::RecoveryService::start(
            owner.handle(),
            root.path(),
            std::time::Duration::from_secs(30)
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read(root.path().join(".roko-recovery")).unwrap(),
        b"preserve"
    );
}

#[test]
fn shutdown_cancels_a_prepared_checkpoint_before_owner_publication() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("input.roko"),
        include_bytes!("../../../../tests/fixtures/projects/v4.roko"),
    )
    .unwrap();
    let owner = crate::GatewayHost::start(root.path()).unwrap();
    let mut client = client::Client::new(owner.handle()).unwrap();
    let crate::Reply::Job(job) = client
        .submit(crate::Action::Open {
            path: "input.roko".into(),
        })
        .unwrap()
    else {
        panic!("open")
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !client.poll(job).unwrap().1 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    client.submit(crate::Action::Forget { job }).unwrap();
    let recovery_root = root.path().join(".roko-recovery");
    let directory = recovery_root.join(client.session.to_string());
    std::fs::create_dir_all(&directory).unwrap();
    let handle = RecoveryHandle(Arc::new(Mutex::new(RecoveryStatus::default())));
    let mut checkpointer = Checkpointer {
        client,
        root: recovery_root,
        directory: directory.clone(),
        saved: BTreeMap::new(),
        interval: Duration::from_secs(30),
        pending: None,
        status: handle,
    };
    checkpointer.tick().unwrap();
    assert!(checkpointer.pending.is_some());
    loop {
        let prepared = std::fs::read_dir(&directory)
            .unwrap()
            .any(|entry| roko_io::load_project(entry.unwrap().path()).is_ok());
        if prepared {
            break;
        }
        assert!(Instant::now() < deadline, "no prepared snapshot");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!directory.join("1.roko").exists());
    checkpointer.shutdown().unwrap();
    assert_eq!(std::fs::read_dir(directory).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn symlinked_session_directory_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(
        outside.path(),
        root.path().join(crate::SessionId::new().to_string()),
    )
    .unwrap();
    assert!(store::scan(root.path()).is_err());
}
