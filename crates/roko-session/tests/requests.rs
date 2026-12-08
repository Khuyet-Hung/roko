use roko_session::{
    Action, Command, DocumentInfo, Error, MAX_CACHED_REQUESTS, MAX_DOCUMENTS, MAX_PATH_BYTES,
    MAX_REQUEST_BYTES, Rect, Reply, Request, Result, Session, SessionId, Version,
};

fn request(session: &Session, id: u64, action: Action) -> Request {
    Request {
        session: session.id(),
        id,
        action,
    }
}

fn create(session: &mut Session, id: u64, name: &str) -> DocumentInfo {
    let request = request(
        session,
        id,
        Action::Create {
            document_id: name.into(),
            width: 2,
            height: 1,
        },
    );
    let Reply::Document(document) = session.execute(request).unwrap() else {
        panic!("expected document")
    };
    document
}

fn edit(session: &mut Session, id: u64, target: Version, commands: Vec<Command>) -> Result<Reply> {
    let request = request(session, id, Action::Edit { target, commands });
    session.execute(request)
}

fn layer() -> Command {
    Command::CreateLayer {
        id: 1,
        name: "Layer".into(),
    }
}

#[test]
fn session_identity_is_distinct_and_round_trips_without_changing_namespace() {
    let first = Session::new();
    let second = Session::new();
    assert_ne!(first.id(), second.id());
    assert_eq!(
        first.id().to_string().parse::<SessionId>().unwrap(),
        first.id()
    );
    assert_eq!("invalid".parse::<SessionId>(), Err(Error::InvalidSessionId));
}

#[test]
fn identical_create_and_edit_retry_return_original_reply_without_reapplying() {
    let mut session = Session::new();
    let create = request(
        &session,
        1,
        Action::Create {
            document_id: "doc".into(),
            width: 2,
            height: 1,
        },
    );
    let Reply::Document(document) = session.execute(create.clone()).unwrap() else {
        panic!("expected document")
    };
    let update = request(
        &session,
        2,
        Action::Edit {
            target: document.version.clone(),
            commands: vec![layer()],
        },
    );
    let result = session.execute(update.clone()).unwrap();
    assert_eq!(session.execute(update), Ok(result));
    assert_eq!(
        session.execute(create),
        Ok(Reply::Document(document.clone()))
    );
    let info = session.describe(&document.version.document).unwrap();
    assert_eq!(info.version.revision, 1);
    assert_eq!(info.layers.len(), 1);
    assert_eq!(session.documents().len(), 1);
}

#[test]
fn request_content_conflict_does_not_create_a_second_document() {
    let mut session = Session::new();
    create(&mut session, 1, "a");
    let conflict = request(
        &session,
        1,
        Action::Create {
            document_id: "b".into(),
            width: 1,
            height: 1,
        },
    );
    assert_eq!(session.execute(conflict), Err(Error::RequestConflict(1)));
    assert_eq!(session.documents().len(), 1);
}

#[test]
fn stale_failure_is_cached_even_after_document_revision_changes() {
    let mut session = Session::new();
    let original = create(&mut session, 1, "doc");
    let Reply::Edited(version) =
        edit(&mut session, 2, original.version.clone(), vec![layer()]).unwrap()
    else {
        panic!("expected revision")
    };
    let stale = request(
        &session,
        3,
        Action::Undo {
            target: original.version.clone(),
        },
    );
    let failure = Err(Error::Core(roko_core::Error::StaleRevision {
        expected: 0,
        current: 1,
    }));
    assert_eq!(session.execute(stale.clone()), failure);
    let undo = request(&session, 4, Action::Undo { target: version });
    session.execute(undo).unwrap();
    assert_eq!(session.execute(stale), failure);
    assert_eq!(
        session
            .describe(&original.version.document)
            .unwrap()
            .version
            .revision,
        2
    );
}

#[test]
fn undo_and_redo_retry_preserve_revision_and_history() {
    let mut session = Session::new();
    let document = create(&mut session, 1, "doc");
    let Reply::Edited(version) = edit(&mut session, 2, document.version, vec![layer()]).unwrap()
    else {
        panic!("expected revision")
    };
    let undo = request(&session, 3, Action::Undo { target: version });
    let Reply::Edited(undone) = session.execute(undo.clone()).unwrap() else {
        panic!("expected revision")
    };
    assert_eq!(undone.revision, 2);
    assert_eq!(session.execute(undo), Ok(Reply::Edited(undone.clone())));
    let redo = request(&session, 4, Action::Redo { target: undone });
    let redone = session.execute(redo.clone()).unwrap();
    assert_eq!(session.execute(redo), Ok(redone));
    let info = session.documents().pop().unwrap();
    assert_eq!(info.version.revision, 3);
    assert_eq!(info.layers.len(), 1);
}

#[test]
fn failed_batch_is_atomic_and_does_not_consume_layer_ids() {
    let mut session = Session::new();
    let document = create(&mut session, 1, "doc");
    let failure = edit(
        &mut session,
        2,
        document.version.clone(),
        vec![
            layer(),
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 2,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![255; 4],
            },
        ],
    );
    assert_eq!(failure, Err(Error::Core(roko_core::Error::InvalidRect)));
    assert_eq!(
        session.describe(&document.version.document).unwrap(),
        document
    );
    edit(&mut session, 3, document.version, vec![layer()]).unwrap();
}

#[test]
fn rejected_envelopes_are_not_admitted_or_cached() {
    let mut session = Session::new();
    let mut wrong = request(
        &session,
        100,
        Action::Create {
            document_id: "doc".into(),
            width: 1,
            height: 1,
        },
    );
    wrong.session = Session::new().id();
    assert_eq!(session.execute(wrong), Err(Error::WrongSession));
    let zero = request(
        &session,
        0,
        Action::Create {
            document_id: "doc".into(),
            width: 1,
            height: 1,
        },
    );
    assert_eq!(session.execute(zero), Err(Error::InvalidRequestId));
    let large = request(
        &session,
        100,
        Action::Create {
            document_id: "x".repeat(MAX_REQUEST_BYTES),
            width: 1,
            height: 1,
        },
    );
    assert_eq!(session.execute(large), Err(Error::RequestTooLarge));
    let path = request(
        &session,
        100,
        Action::Open {
            path: "x".repeat(MAX_PATH_BYTES + 1).into(),
        },
    );
    assert_eq!(session.execute(path), Err(Error::RequestTooLarge));
    create(&mut session, 1, "doc");
}

#[test]
fn evicted_or_skipped_old_request_ids_never_execute_again() {
    let mut session = Session::new();
    let document = create(&mut session, 1, "doc");
    for id in 3..=MAX_CACHED_REQUESTS as u64 + 3 {
        let undo = request(
            &session,
            id,
            Action::Undo {
                target: document.version.clone(),
            },
        );
        assert_eq!(
            session.execute(undo),
            Err(Error::Core(roko_core::Error::EmptyHistory))
        );
    }
    let expired = request(
        &session,
        1,
        Action::Create {
            document_id: "doc".into(),
            width: 2,
            height: 1,
        },
    );
    assert_eq!(session.execute(expired), Err(Error::RequestExpired(1)));
    let skipped = request(
        &session,
        2,
        Action::Close {
            target: document.version,
        },
    );
    assert_eq!(session.execute(skipped), Err(Error::RequestExpired(2)));
    assert_eq!(session.documents().len(), 1);
}

#[test]
fn generation_prevents_old_handles_from_mutating_reopened_identity() {
    let mut session = Session::new();
    let original = create(&mut session, 1, "doc");
    let close = request(
        &session,
        2,
        Action::Close {
            target: original.version.clone(),
        },
    );
    session.execute(close.clone()).unwrap();
    assert_eq!(
        session.describe(&original.version.document),
        Err(Error::UnknownDocument)
    );
    let reopened = create(&mut session, 3, "doc");
    assert_ne!(
        reopened.version.document.generation,
        original.version.document.generation
    );
    assert_eq!(
        session.describe(&original.version.document),
        Err(Error::StaleDocument)
    );
    assert_eq!(
        edit(&mut session, 4, original.version.clone(), vec![layer()]),
        Err(Error::StaleDocument)
    );
    assert_eq!(
        session.execute(close),
        Ok(Reply::Closed(original.version.document))
    );
    assert_eq!(session.documents(), vec![reopened]);
}

#[test]
fn cross_session_document_target_is_rejected() {
    let mut first = Session::new();
    let mut second = Session::new();
    let document = create(&mut first, 1, "doc");
    create(&mut second, 1, "doc");
    assert_eq!(
        edit(&mut second, 2, document.version, vec![layer()]),
        Err(Error::WrongSession)
    );
}

#[test]
fn duplicate_identity_and_document_limit_leave_existing_documents_untouched() {
    let mut session = Session::new();
    let first = create(&mut session, 1, "doc");
    let duplicate = request(
        &session,
        2,
        Action::Create {
            document_id: "doc".into(),
            width: 1,
            height: 1,
        },
    );
    assert_eq!(session.execute(duplicate), Err(Error::DuplicateDocument));
    for index in 1..MAX_DOCUMENTS {
        create(&mut session, index as u64 + 2, &format!("doc-{index}"));
    }
    let full = request(
        &session,
        10,
        Action::Create {
            document_id: "overflow".into(),
            width: 1,
            height: 1,
        },
    );
    assert_eq!(session.execute(full), Err(Error::DocumentLimit));
    let close = request(
        &session,
        11,
        Action::Close {
            target: first.version,
        },
    );
    session.execute(close).unwrap();
    create(&mut session, 12, "replacement");
    assert_eq!(session.documents().len(), MAX_DOCUMENTS);
}

#[test]
fn cache_byte_budget_expires_large_requests_without_reexecution() {
    let mut session = Session::new();
    let new = request(
        &session,
        1,
        Action::Create {
            document_id: "large".into(),
            width: 1024,
            height: 1024,
        },
    );
    let Reply::Document(document) = session.execute(new).unwrap() else {
        panic!("expected document")
    };
    let Reply::Edited(mut version) =
        edit(&mut session, 2, document.version, vec![layer()]).unwrap()
    else {
        panic!("expected revision")
    };
    let mut first = None;
    for id in 3..=5 {
        let commands = (0..3)
            .map(|_| Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1024,
                    height: 1024,
                },
                rgba: vec![id as u8; 1024 * 1024 * 4],
            })
            .collect();
        let change = request(
            &session,
            id,
            Action::Edit {
                target: version,
                commands,
            },
        );
        if first.is_none() {
            first = Some(change.clone());
        }
        let Reply::Edited(updated) = session.execute(change).unwrap() else {
            panic!("expected revision")
        };
        version = updated;
    }
    assert_eq!(
        session.execute(first.unwrap()),
        Err(Error::RequestExpired(3))
    );
    assert_eq!(
        session
            .describe(&version.document)
            .unwrap()
            .version
            .revision,
        4
    );
}
