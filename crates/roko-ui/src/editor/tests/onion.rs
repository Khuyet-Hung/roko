use super::*;
use roko_session::{Command, FrameInfo, Rect};
use std::time::Instant;

fn settle(editor: &mut Editor, revision: u64) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        editor.controller.tick();
        if editor
            .controller
            .version()
            .is_some_and(|version| version.revision == revision)
            && !editor.controller.mutation_pending()
            && editor.controller.current_preview().is_some()
        {
            break;
        }
        assert!(Instant::now() < deadline, "{}", editor.controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn prepared() -> (tempfile::TempDir, GatewayHost, Editor) {
    let root = tempfile::tempdir().unwrap();
    let (host, mut editor) = editor(root.path());
    editor.controller.edit(vec![
        Command::CreateFrame {
            id: 5,
            after: 1,
            source: None,
            duration_ms: 250,
        },
        Command::CreateFrame {
            id: 9,
            after: 5,
            source: None,
            duration_ms: 50,
        },
        Command::WriteCelPixels {
            frame: 1,
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![255, 0, 0, 128],
        },
        Command::WriteCelPixels {
            frame: 5,
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![0, 255, 0, 255],
        },
        Command::WriteCelPixels {
            frame: 9,
            layer: 1,
            rect: Rect {
                x: 1,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![0, 0, 255, 255],
        },
    ]);
    settle(&mut editor, 2);
    editor.select_frame(5);
    editor.controller.onion.enabled = true;
    settle(&mut editor, 2);
    let deadline = Instant::now() + Duration::from_secs(8);
    while editor.controller.onion.cache.len() != 2 {
        editor.controller.tick();
        assert!(Instant::now() < deadline, "{}", editor.controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    (root, host, editor)
}

#[test]
fn adjacency_follows_order_with_no_wrap_and_handles_single_frame_and_disabled_directions() {
    let root = tempfile::tempdir().unwrap();
    let (_host, editor) = editor(root.path());
    let mut info = editor.controller.current().unwrap().clone();
    let mut onion = crate::onion::Onion::default();
    onion.enabled = true;
    onion.sync(Some(&info), Some(1));
    assert_eq!(onion.neighbors, [None, None]);
    info.frames = [1, 5, 9]
        .map(|id| FrameInfo {
            id,
            duration_ms: 100,
        })
        .into();
    for (frame, expected) in [
        (1, [None, Some(5)]),
        (5, [Some(1), Some(9)]),
        (9, [Some(5), None]),
    ] {
        onion.sync(Some(&info), Some(frame));
        assert_eq!(onion.neighbors, expected);
    }
    onion.previous = false;
    onion.sync(Some(&info), Some(5));
    assert_eq!(onion.neighbors, [None, Some(9)]);
    onion.opacity = 0;
    onion.sync(Some(&info), Some(5));
    assert_eq!(onion.neighbors, [None, None]);
}

#[test]
fn ghost_alpha_rounds_source_coverage_and_never_leaks_hidden_rgb_or_changes_source() {
    let source = vec![7, 8, 9, 0, 255, 0, 0, 128, 1, 2, 3, 255];
    let tinted = crate::onion::tint_rgba(&source, [255, 80, 80], 25);
    assert_eq!(tinted, [0, 0, 0, 0, 255, 80, 80, 32, 255, 80, 80, 64]);
    assert_eq!(
        crate::onion::tint_rgba(&source, [80, 160, 255], 100),
        [0, 0, 0, 0, 80, 160, 255, 128, 80, 160, 255, 255]
    );
    assert_eq!(
        crate::onion::tint_rgba(&source, [80, 160, 255], 0),
        vec![0; 12]
    );
    assert_eq!(source, [7, 8, 9, 0, 255, 0, 0, 128, 1, 2, 3, 255]);
}

#[test]
fn session_neighbors_are_bounded_and_never_replace_the_current_frame_or_dirty_state() {
    let (_root, _host, mut editor) = prepared();
    assert_eq!(editor.controller.onion.neighbors, [Some(1), Some(9)]);
    assert_eq!(
        editor
            .controller
            .onion
            .cache
            .iter()
            .map(|p| p.rgba.len())
            .sum::<usize>(),
        16
    );
    assert!(
        editor
            .controller
            .onion
            .cache
            .iter()
            .all(|p| p.png.is_empty())
    );
    assert_eq!(
        &*editor.controller.onion_preview(0).unwrap().rgba,
        [255, 0, 0, 128, 0, 0, 0, 0]
    );
    assert_eq!(
        &*editor.controller.onion_preview(1).unwrap().rgba,
        [0, 0, 0, 0, 0, 0, 255, 255]
    );
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [0, 255, 0, 255, 0, 0, 0, 0]
    );
    assert_eq!(editor.controller.frame_id(), Some(5));
    assert!(!editor.has_unsaved());
    let late = editor.controller.onion_preview(1).unwrap().clone();
    let cached_pixels = editor.controller.onion.cache[0].rgba.as_ptr();
    let pending = editor.controller.pending.len();
    editor.controller.onion.opacity = 50;
    editor.controller.tick_onion();
    assert_eq!(
        editor.controller.onion.cache[0].rgba.as_ptr(),
        cached_pixels
    );
    assert_eq!(editor.controller.pending.len(), pending);
    editor.controller.onion.enabled = false;
    editor.controller.tick_onion();
    editor.controller.accept_preview(late);
    assert!(editor.controller.onion.cache.is_empty());
    assert!(editor.controller.onion_preview(0).is_none());
    assert!(!editor.has_unsaved());
}

#[test]
fn frame_revision_and_document_changes_hide_old_neighbors_and_playback_suppresses_ghosts() {
    let (_root, _host, mut editor) = prepared();
    let late = editor.controller.onion_preview(1).unwrap().clone();
    editor.select_frame(1);
    assert!(editor.controller.onion_preview(1).is_none());
    editor.controller.tick_onion();
    editor.controller.accept_preview(late.clone());
    assert!(editor.controller.onion.cache.is_empty());
    settle(&mut editor, 2);
    editor.controller.edit(vec![Command::SetFrameDuration {
        frame: 1,
        duration_ms: 200,
    }]);
    settle(&mut editor, 3);
    editor.controller.accept_preview(late);
    assert!(
        editor
            .controller
            .onion
            .cache
            .iter()
            .all(|preview| preview.version.revision == 3)
    );
    editor.controller.toggle_playback();
    assert!(editor.controller.onion_preview(1).is_none());
    editor.controller.active = None;
    editor.controller.tick_onion();
    assert!(editor.controller.onion.cache.is_empty());
    assert!(editor.controller.onion.context.is_none());
}

#[test]
fn failed_neighbor_preview_stops_retry_until_settings_change() {
    let (_root, _host, mut editor) = prepared();
    editor.controller.onion.cache.clear();
    editor.controller.complete(
        crate::controller::TaskKind::StartPreview,
        Err(roko_session::GatewayError {
            code: "INVALID_FRAME",
            message: "preview failed".into(),
            session_error: None,
        }),
    );
    assert!(editor.controller.onion.failed);
    editor.controller.refresh = false;
    let count = editor.controller.pending.len();
    editor.controller.tick_onion();
    assert_eq!(editor.controller.pending.len(), count);
    editor.controller.onion.opacity = 50;
    editor.controller.tick_onion();
    assert!(!editor.controller.onion.failed);
    assert!(
        editor
            .controller
            .pending
            .iter()
            .any(|task| matches!(task.kind, crate::controller::TaskKind::StartPreview))
    );
    assert!(!editor.has_unsaved());
}

#[test]
fn maximum_neighbor_cache_holds_eight_mib_and_rejects_oversized_or_unrelated_images() {
    let (_root, _host, mut editor) = prepared();
    let mut preview = editor.controller.onion_preview(0).unwrap().clone();
    editor.controller.onion.cache.clear();
    preview.width = 1025;
    editor.controller.onion.accept(preview.clone());
    assert!(editor.controller.onion.cache.is_empty());
    preview.width = 1024;
    preview.height = 1024;
    preview.png = std::sync::Arc::from([1, 2, 3]);
    for frame in [1, 9] {
        preview.frame = frame;
        preview.rgba = vec![frame as u8; 4 * 1024 * 1024].into();
        editor.controller.onion.accept(preview.clone());
    }
    preview.frame = 5;
    editor.controller.onion.accept(preview);
    assert_eq!(editor.controller.onion.cache.len(), 2);
    assert_eq!(
        editor
            .controller
            .onion
            .cache
            .iter()
            .map(|image| image.rgba.len())
            .sum::<usize>(),
        8 * 1024 * 1024
    );
    assert!(
        editor
            .controller
            .onion
            .cache
            .iter()
            .all(|image| image.png.is_empty())
    );
    assert!(!editor.has_unsaved());
}
