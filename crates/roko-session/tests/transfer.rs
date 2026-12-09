pub mod common;
use common::Client;
use roko_session::{
    Action, Command, Error, JobOutput, JobStatus, Rect, Reply, TransferOperation, TransferResult,
    Version,
};
fn region() -> Rect {
    Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    }
}
fn result(client: &mut Client, job: roko_session::JobRef) -> TransferResult {
    let JobOutput::Transfer(result) = client.output(job) else {
        panic!("transfer")
    };
    result
}
fn stage(client: &mut Client, target: Version, cut: bool) -> TransferResult {
    let job = client.start(Action::Copy {
        target,
        layer: 1,
        region: region(),
        cut,
    });
    result(client, job)
}
fn id(result: &TransferResult) -> u64 {
    let TransferOperation::Copied { clipboard, .. } = &result.operation else {
        panic!("clipboard")
    };
    clipboard.id
}
fn raw(client: &mut Client, target: Version) -> Vec<u8> {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pixels.roko");
    let job = client.start(Action::Save {
        target,
        path: path.clone(),
    });
    assert!(matches!(client.output(job), JobOutput::Saved(_)));
    client.request(Action::Forget { job }).unwrap();
    let bytes = std::fs::read(path).unwrap();
    bytes[bytes.len() - 8..].to_vec()
}
fn blank(client: &mut Client, name: &str) -> Version {
    let doc = client.create(name);
    client.edit(
        doc.version,
        vec![Command::CreateLayer {
            id: 1,
            name: "destination".into(),
        }],
    )
}

#[test]
fn copy_and_cut_are_read_only_until_paste_and_closed_source_copy_still_works() {
    let mut c = Client::default();
    let source = c.painted();
    let request = c.prepare(Action::Copy {
        target: source.clone(),
        layer: 1,
        region: region(),
        cut: false,
    });
    let Reply::Job(job) = c.session.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    assert!(c.session.clipboard_info().is_none());
    let copied = result(&mut c, job);
    assert_eq!(copied.version, source);
    assert_eq!(copied.changed_pixels, 0);
    assert_eq!(id(&copied), 1);
    assert!(!c.session.clipboard_info().unwrap().cut);
    assert_eq!(c.session.execute(request.clone()).unwrap(), Reply::Job(job));
    assert_eq!(result(&mut c, job), copied);
    let mut conflict = request;
    let Action::Copy { cut, .. } = &mut conflict.action else {
        panic!("copy")
    };
    *cut = true;
    assert!(matches!(
        c.session.execute(conflict),
        Err(Error::RequestConflict(_))
    ));
    c.request(Action::Close { target: source }).unwrap();
    let target = blank(&mut c, "destination");
    let job = c.start(Action::Paste {
        target,
        layer: 1,
        x: 0,
        y: 0,
        clipboard: 1,
    });
    let pasted = result(&mut c, job);
    assert_eq!(
        raw(&mut c, pasted.version.clone()),
        [255, 0, 0, 255, 17, 29, 43, 0]
    );
    let cut = stage(&mut c, pasted.version.clone(), true);
    assert_eq!(cut.version, pasted.version);
    assert_eq!(cut.changed_pixels, 0);
    assert!(c.session.clipboard_info().unwrap().cut);
    assert_eq!(
        raw(&mut c, cut.version.clone()),
        [255, 0, 0, 255, 17, 29, 43, 0]
    );
    let bad = c.start(Action::Paste {
        target: cut.version.clone(),
        layer: 1,
        x: 1,
        y: 0,
        clipboard: 2,
    });
    assert!(matches!(c.wait(bad),JobStatus::Failed(error) if error.code()=="INVALID_RECT"));
    assert_eq!(c.session.clipboard_info().unwrap().id, 2);
    let other = blank(&mut c, "other");
    let job = c.start(Action::Paste {
        target: other,
        layer: 1,
        x: 0,
        y: 0,
        clipboard: 2,
    });
    let pasted = result(&mut c, job);
    let TransferOperation::Pasted {
        cut: true,
        source: Some(cleared),
        source_changed_pixels: 2,
        ..
    } = pasted.operation
    else {
        panic!("cut paste")
    };
    assert!(c.session.clipboard_info().is_none());
    assert_eq!(raw(&mut c, cleared.clone()), [0; 8]);
    assert_eq!(
        raw(&mut c, pasted.version.clone()),
        [255, 0, 0, 255, 17, 29, 43, 0]
    );
    let Reply::Edited(undone) = c.request(Action::Undo { target: cleared }).unwrap() else {
        panic!("undo source")
    };
    assert_eq!(raw(&mut c, undone), [255, 0, 0, 255, 17, 29, 43, 0]);
}

#[test]
fn cut_paste_overlap_is_one_undo_and_consumes_even_a_same_place_no_op() {
    let mut c = Client::default();
    let before = c.painted();
    let job = c.start(Action::Copy {
        target: before.clone(),
        layer: 1,
        region: Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        cut: true,
    });
    let cut = result(&mut c, job);
    assert_eq!(cut.version, before);
    let job = c.start(Action::Paste {
        target: before,
        layer: 1,
        x: 1,
        y: 0,
        clipboard: id(&cut),
    });
    let pasted = result(&mut c, job);
    assert_eq!(pasted.changed_pixels, 2);
    assert_eq!(
        raw(&mut c, pasted.version.clone()),
        [0, 0, 0, 0, 255, 0, 0, 255]
    );
    assert!(c.session.clipboard_info().is_none());
    let Reply::Edited(undone) = c
        .request(Action::Undo {
            target: pasted.version,
        })
        .unwrap()
    else {
        panic!("undo")
    };
    assert_eq!(raw(&mut c, undone.clone()), [255, 0, 0, 255, 17, 29, 43, 0]);
    let cut = stage(&mut c, undone.clone(), true);
    let job = c.start(Action::Paste {
        target: undone.clone(),
        layer: 1,
        x: 0,
        y: 0,
        clipboard: id(&cut),
    });
    let noop = result(&mut c, job);
    assert_eq!(noop.version, undone);
    assert_eq!(noop.changed_pixels, 0);
    assert!(c.session.clipboard_info().is_none());
    assert!(c.session.describe(&undone.document).unwrap().can_redo);
    let Reply::Edited(redone) = c.request(Action::Redo { target: undone }).unwrap() else {
        panic!("redo")
    };
    assert_eq!(raw(&mut c, redone), [0, 0, 0, 0, 255, 0, 0, 255]);
}

#[test]
fn cut_paste_requires_unchanged_source_and_cannot_commit_after_clear_or_cancel() {
    let mut c = Client::default();
    let before = c.painted();
    let cut = stage(&mut c, before.clone(), true);
    let job = c.start(Action::Paste {
        target: before.clone(),
        layer: 1,
        x: 0,
        y: 0,
        clipboard: id(&cut),
    });
    c.request(Action::ClearClipboard {
        clipboard: id(&cut),
    })
    .unwrap();
    assert!(matches!(
        c.wait(job),
        JobStatus::Failed(Error::EmptyClipboard)
    ));
    assert_eq!(raw(&mut c, before.clone()), [255, 0, 0, 255, 17, 29, 43, 0]);
    let cut = stage(&mut c, before.clone(), true);
    let job = c.start(Action::Paste {
        target: before.clone(),
        layer: 1,
        x: 0,
        y: 0,
        clipboard: id(&cut),
    });
    c.request(Action::Cancel { job }).unwrap();
    assert_eq!(c.wait(job), JobStatus::Cancelled);
    assert_eq!(c.session.clipboard_info().unwrap().id, id(&cut));
    let job = c.start(Action::Paste {
        target: before.clone(),
        layer: 1,
        x: 0,
        y: 0,
        clipboard: id(&cut),
    });
    let Reply::Edited(current) = c.request(Action::Undo { target: before }).unwrap() else {
        panic!("undo")
    };
    assert!(matches!(c.wait(job),JobStatus::Failed(error) if error.code()=="STALE_REVISION"));
    assert_eq!(c.session.clipboard_info().unwrap().id, id(&cut));
    assert!(
        matches!(c.request(Action::Paste{target:current,layer:1,x:0,y:0,clipboard:id(&cut)}),Err(error) if error.code()=="STALE_REVISION")
    );
}

#[test]
fn copy_payload_is_pinned_and_expired_cut_cannot_restage_or_delete() {
    let mut c = Client::default();
    let target = c.painted();
    let copied = stage(&mut c, target.clone(), false);
    let job = c.start(Action::Paste {
        target: target.clone(),
        layer: 1,
        x: 0,
        y: 0,
        clipboard: id(&copied),
    });
    let replacement = c.start(Action::Copy {
        target: target.clone(),
        layer: 1,
        region: Rect {
            x: 1,
            y: 0,
            width: 1,
            height: 1,
        },
        cut: false,
    });
    assert_eq!(id(&result(&mut c, replacement)), 2);
    assert_eq!(result(&mut c, job).version, target);
    let request = c.prepare(Action::Copy {
        target: target.clone(),
        layer: 1,
        region: region(),
        cut: true,
    });
    let Reply::Job(job) = c.session.execute(request.clone()).unwrap() else {
        panic!("job")
    };
    let cut = result(&mut c, job);
    c.request(Action::Forget { job }).unwrap();
    for _ in 0..=roko_session::MAX_CACHED_REQUESTS {
        assert!(
            c.request(Action::Redo {
                target: target.clone()
            })
            .is_err()
        );
    }
    assert!(matches!(
        c.session.execute(request),
        Err(Error::RequestExpired(_))
    ));
    assert_eq!(c.session.clipboard_info().unwrap().id, id(&cut));
    assert_eq!(raw(&mut c, target), [255, 0, 0, 255, 17, 29, 43, 0]);
}
