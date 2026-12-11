use super::*;
use roko_session::{Command, FrameInfo, Rect};
use std::time::Instant;

fn prepared() -> (tempfile::TempDir, GatewayHost, Editor) {
    let root = tempfile::tempdir().unwrap();
    let (host, mut editor) = editor(root.path());
    editor.controller.edit(vec![
        Command::SetFrameDuration {
            frame: 1,
            duration_ms: 100,
        },
        Command::CreateFrame {
            id: 2,
            after: 1,
            source: None,
            duration_ms: 250,
        },
        Command::CreateFrame {
            id: 3,
            after: 2,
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
            rgba: vec![255, 0, 0, 255],
        },
        Command::WriteCelPixels {
            frame: 2,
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
            frame: 3,
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![0, 0, 255, 255],
        },
    ]);
    let deadline = Instant::now() + Duration::from_secs(8);
    while editor.controller.version().unwrap().revision != 2 || editor.controller.mutation_pending()
    {
        editor.controller.tick();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.controller.toggle_playback();
    while editor.controller.playback.started.is_none() {
        editor.controller.tick();
        assert!(Instant::now() < deadline, "{}", editor.controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
    (root, host, editor)
}

#[test]
fn clock_preserves_duration_boundaries_and_skips_late_frames_without_drift() {
    let mut playback = crate::playback::Playback {
        frames: vec![
            FrameInfo {
                id: 10,
                duration_ms: 100,
            },
            FrameInfo {
                id: 20,
                duration_ms: 250,
            },
            FrameInfo {
                id: 30,
                duration_ms: 50,
            },
        ],
        ..Default::default()
    };
    for (ms, frame, remaining) in [
        (0, 10, 100),
        (99, 10, 1),
        (100, 20, 250),
        (349, 20, 1),
        (350, 30, 50),
        (399, 30, 1),
        (400, 10, 100),
        (120_350, 30, 50),
    ] {
        assert_eq!(
            playback.position(Duration::from_millis(ms)),
            (frame, false, Duration::from_millis(remaining))
        );
    }
    playback.first = 1;
    assert_eq!(playback.position(Duration::from_millis(300)).0, 10);
    playback.looping = false;
    assert_eq!(playback.position(Duration::from_millis(299)).0, 30);
    assert_eq!(
        playback.position(Duration::from_millis(300)),
        (30, true, Duration::ZERO)
    );
    playback.frames = vec![FrameInfo {
        id: 7,
        duration_ms: 1,
    }];
    playback.first = 0;
    assert_eq!(
        playback.position(Duration::from_millis(1)),
        (7, true, Duration::ZERO)
    );
}

#[test]
fn real_previews_are_cached_by_frame_and_playback_never_dirties_the_document() {
    let (_root, _host, mut editor) = prepared();
    assert_eq!(editor.controller.playback.cache.len(), 3);
    assert!(
        editor
            .controller
            .playback
            .cache
            .iter()
            .all(|preview| preview.png.is_empty())
    );
    let started = editor.controller.playback.started.unwrap();
    for (ms, frame, color) in [
        (0, 1, [255, 0, 0, 255]),
        (100, 2, [0, 255, 0, 255]),
        (350, 3, [0, 0, 255, 255]),
        (400, 1, [255, 0, 0, 255]),
    ] {
        editor
            .controller
            .tick_playback(started + Duration::from_millis(ms));
        assert_eq!(editor.controller.frame_id(), Some(frame));
        assert_eq!(
            &editor.controller.current_preview().unwrap().rgba[..4],
            color
        );
        assert_eq!(editor.controller.version().unwrap().revision, 2);
        assert!(!editor.has_unsaved());
    }
    editor.controller.playback.looping = false;
    editor
        .controller
        .tick_playback(started + Duration::from_millis(400));
    assert!(!editor.controller.playback.wanted);
    assert_eq!(editor.controller.frame_id(), Some(3));
    editor.controller.toggle_playback();
    assert_eq!(editor.controller.playback.first, 2);
    editor.select_frame(2);
    assert!(!editor.controller.playback.wanted);
    assert_eq!(editor.controller.frame_id(), Some(2));
    assert!(!editor.has_unsaved());
}

#[test]
fn revision_changes_discard_cache_and_late_previews_and_mutations_pause() {
    let (_root, _host, mut editor) = prepared();
    let old = editor.controller.current_preview().unwrap().clone();
    editor.controller.edit(vec![Command::SetFrameDuration {
        frame: 1,
        duration_ms: 200,
    }]);
    assert!(!editor.controller.playback.wanted);
    let deadline = Instant::now() + Duration::from_secs(8);
    while editor.controller.version().unwrap().revision != 3 || editor.controller.mutation_pending()
    {
        editor.controller.tick();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(editor.controller.playback.cache.is_empty());
    editor.controller.accept_preview(old);
    assert!(editor.controller.playback.cache.is_empty());
    assert!(editor.controller.current_preview().is_none());
    editor.controller.toggle_playback();
    assert!(editor.controller.playback.wanted);
    editor.controller.active = None;
    editor.controller.tick_playback(Instant::now());
    assert!(!editor.controller.playback.wanted);
    assert!(editor.controller.playback.cache.is_empty());
}

#[test]
fn preparation_can_pause_and_oversized_preview_cache_is_rejected_before_jobs() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor.controller.toggle_playback();
    assert!(editor.controller.playback.wanted);
    assert!(editor.controller.playback.started.is_none());
    editor.controller.toggle_playback();
    assert!(!editor.controller.playback.wanted);
    let info = editor.controller.documents.first_mut().unwrap();
    info.width = 1024;
    info.height = 1024;
    info.frames = (1..=64)
        .map(|id| FrameInfo {
            id,
            duration_ms: 100,
        })
        .collect();
    let pending = editor.controller.pending.len();
    editor.controller.toggle_playback();
    assert!(!editor.controller.playback.wanted);
    assert!(editor.controller.message.contains("64 MiB"));
    assert_eq!(editor.controller.pending.len(), pending);
}

#[test]
fn losing_focus_or_preview_failure_pauses_without_dirtying() {
    let (_root, _host, mut editor) = prepared();
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(
        egui::RawInput {
            focused: false,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            ..Default::default()
        },
        |ui| editor.show(ui),
    );
    output.textures_delta.clear();
    assert!(!editor.controller.playback.wanted);
    assert!(!editor.has_unsaved());
    editor.controller.toggle_playback();
    assert!(editor.controller.playback.wanted);
    editor.controller.complete(
        crate::controller::TaskKind::StartPreview,
        Err(roko_session::GatewayError {
            code: "STALE_REVISION",
            message: "preview invalidated".into(),
            session_error: None,
        }),
    );
    assert!(!editor.controller.playback.wanted);
    assert!(editor.controller.refresh);
    assert!(!editor.has_unsaved());
}
