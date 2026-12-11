mod common;
use common::Client;
use roko_session::{Action, Command, Error, JobOutput, JobStatus, Rect, Reply, Version};

fn scoped(action: Action, frame: u64) -> Action {
    action.in_frame(Some(frame)).unwrap()
}

fn preview(client: &mut Client, target: Version, frame: u64) -> Vec<u8> {
    let job = client.start(scoped(
        Action::Preview {
            target: target.clone(),
        },
        frame,
    ));
    let JobOutput::Preview(preview) = client.output(job) else {
        panic!("preview")
    };
    assert_eq!(preview.frame, frame);
    assert_eq!(preview.version, target);
    preview.rgba.to_vec()
}

#[test]
fn scoped_worker_pixels_preview_cut_across_frames_and_history_share_one_owner() {
    let mut client = Client::default();
    let original = client.painted();
    let version = client.edit(
        original.clone(),
        vec![Command::CreateFrame {
            id: 2,
            after: 1,
            source: Some(1),
            duration_ms: 250,
        }],
    );
    let job = client.start(scoped(
        Action::Fill {
            target: version.clone(),
            layer: 1,
            x: 0,
            y: 0,
            rgba: [0, 255, 0, 128],
            region: None,
        },
        2,
    ));
    let JobOutput::Filled { version, .. } = client.output(job) else {
        panic!("fill")
    };
    assert_eq!(
        preview(&mut client, version.clone(), 1),
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
    assert_eq!(
        preview(&mut client, version.clone(), 2),
        [0, 255, 0, 128, 0, 0, 0, 0]
    );
    let job = client.start(scoped(
        Action::Copy {
            target: version.clone(),
            layer: 1,
            region: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            cut: true,
        },
        2,
    ));
    client.output(job);
    let clipboard = client.session.clipboard_info().unwrap();
    assert_eq!(clipboard.frame, 2);
    let job = client.start(scoped(
        Action::Paste {
            target: version.clone(),
            layer: 1,
            x: 1,
            y: 0,
            clipboard: clipboard.id,
        },
        1,
    ));
    let JobOutput::Transfer(result) = client.output(job) else {
        panic!("paste")
    };
    assert_eq!(result.version.revision, version.revision + 1);
    assert_eq!(
        preview(&mut client, result.version.clone(), 1),
        [255, 0, 0, 255, 0, 255, 0, 128]
    );
    assert_eq!(preview(&mut client, result.version.clone(), 2), [0; 8]);
    let Reply::Edited(undone) = client
        .request(Action::Undo {
            target: result.version,
        })
        .unwrap()
    else {
        panic!("undo")
    };
    assert_eq!(
        preview(&mut client, undone.clone(), 1),
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
    assert_eq!(
        preview(&mut client, undone.clone(), 2),
        [0, 255, 0, 128, 0, 0, 0, 0]
    );
    let stale = client.request(scoped(
        Action::Edit {
            target: original,
            commands: vec![Command::SetPalette { colors: vec![] }],
        },
        2,
    ));
    assert!(matches!(
        stale,
        Err(Error::Core(roko_session::CoreError::StaleRevision { .. }))
    ));
    assert!(client.session.describe(&undone.document).unwrap().can_redo);
}

#[test]
fn scoped_replay_stale_cancel_and_missing_frame_never_modify_other_cels() {
    let mut client = Client::default();
    let original = client.painted();
    let target = client.edit(
        original,
        vec![Command::CreateFrame {
            id: 2,
            after: 1,
            source: Some(1),
            duration_ms: 100,
        }],
    );
    let request = client.prepare(scoped(
        Action::Edit {
            target: target.clone(),
            commands: vec![Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![1, 2, 3, 255],
            }],
        },
        2,
    ));
    let receipt = client.session.execute(request.clone()).unwrap();
    assert_eq!(client.session.execute(request.clone()).unwrap(), receipt);
    let mut conflict = request;
    let Action::OnFrame { frame, .. } = &mut conflict.action else {
        panic!("scope")
    };
    *frame = 1;
    assert!(matches!(
        client.session.execute(conflict),
        Err(Error::RequestConflict(_))
    ));
    let Reply::Edited(target) = receipt else {
        panic!("edit")
    };
    let cancelled = client.start(scoped(
        Action::Fill {
            target: target.clone(),
            layer: 1,
            x: 0,
            y: 0,
            rgba: [5; 4],
            region: None,
        },
        2,
    ));
    client.request(Action::Cancel { job: cancelled }).unwrap();
    assert_eq!(client.wait(cancelled), JobStatus::Cancelled);
    let stale_job = client.start(scoped(
        Action::Fill {
            target: target.clone(),
            layer: 1,
            x: 0,
            y: 0,
            rgba: [9; 4],
            region: None,
        },
        2,
    ));
    let current = client.edit(target, vec![Command::DeleteFrame { frame: 2 }]);
    assert!(matches!(
        client.wait(stale_job),
        JobStatus::Failed(Error::Core(roko_session::CoreError::StaleRevision { .. }))
    ));
    assert!(matches!(
        client.request(scoped(
            Action::Preview {
                target: current.clone()
            },
            2
        )),
        Err(Error::Core(roko_session::CoreError::MissingFrame(2)))
    ));
    assert_eq!(
        preview(&mut client, current.clone(), 1),
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
    assert_eq!(
        client.session.describe(&current.document).unwrap().version,
        current
    );
    assert!(matches!(
        Action::Save {
            target: current.clone(),
            path: "invalid.roko".into()
        }
        .in_frame(Some(1)),
        Err(Error::InvalidFrameScope)
    ));
    let nested = Action::OnFrame {
        frame: 1,
        action: Box::new(scoped(Action::Preview { target: current }, 1)),
    };
    assert!(matches!(
        client.request(nested),
        Err(Error::InvalidFrameScope)
    ));
}

#[test]
fn every_transform_and_speculative_resize_commit_to_the_scoped_cel() {
    let mut client = Client::default();
    let Reply::Document(info) = client
        .request(Action::Create {
            document_id: "transform".into(),
            width: 2,
            height: 2,
        })
        .unwrap()
    else {
        panic!("create")
    };
    let mut target = client.edit(
        info.version,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "pixels".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
            },
            Command::CreateFrame {
                id: 2,
                after: 1,
                source: Some(1),
                duration_ms: 100,
            },
        ],
    );
    let job = client.start(scoped(
        Action::Flip {
            target: target.clone(),
            layer: 1,
            region: Rect {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
            },
            axis: roko_session::FlipAxis::Horizontal,
        },
        2,
    ));
    let JobOutput::Flipped { version, .. } = client.output(job) else {
        panic!("flip")
    };
    target = version;
    assert_eq!(
        preview(&mut client, target.clone(), 2),
        [0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    let job = client.start(scoped(
        Action::Rotate {
            target: target.clone(),
            layer: 1,
            region: Rect {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
            },
            direction: roko_session::RotationDirection::Clockwise,
        },
        2,
    ));
    let JobOutput::Rotated { version, .. } = client.output(job) else {
        panic!("rotate")
    };
    target = version;
    let job = client.start(scoped(
        Action::Resize {
            target: target.clone(),
            layer: 1,
            region: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 2,
            },
            width: 2,
            height: 2,
        },
        2,
    ));
    let JobOutput::Resized { version, .. } = client.output(job) else {
        panic!("resize")
    };
    target = version;
    assert_eq!(
        preview(&mut client, target.clone(), 2),
        [
            0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 0, 255, 255, 0, 0, 255
        ]
    );
    let region = Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 2,
    };
    let destination = Rect {
        x: 1,
        y: 0,
        width: 1,
        height: 2,
    };
    let job = client.start(scoped(
        Action::PreviewResize {
            target: target.clone(),
            layer: 1,
            region,
            destination,
        },
        2,
    ));
    let JobOutput::ResizePreview(speculative) = client.output(job) else {
        panic!("speculative")
    };
    assert_eq!(speculative.preview.frame, 2);
    assert_eq!(
        client.session.describe(&target.document).unwrap().version,
        target
    );
    let job = client.start(scoped(
        Action::ResizeTo {
            target: target.clone(),
            layer: 1,
            region,
            destination,
        },
        2,
    ));
    let JobOutput::Resized { version, .. } = client.output(job) else {
        panic!("resize to")
    };
    assert_eq!(
        preview(&mut client, version.clone(), 2),
        speculative.preview.rgba.to_vec()
    );
    assert_eq!(
        preview(&mut client, version, 1),
        [255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0]
    );
}
