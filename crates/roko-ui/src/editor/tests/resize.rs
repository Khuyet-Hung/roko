use super::*;
use roko_session::{Command, Rect};

fn settle(editor: &mut Editor, ready: impl Fn(&Editor) -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        editor.controller.tick();
        editor.canvas.apply_selection_update(&mut editor.controller);
        if ready(editor) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "{}",
            editor.controller.message
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn resize_updates_selection_preview_and_dirty_state_and_failure_keeps_region() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.controller.submit(
        Action::Create {
            document_id: "resize-ui".into(),
            width: 3,
            height: 3,
        },
        crate::controller::TaskKind::Mutation {
            default_layer: true,
        },
    );
    settle(&mut editor, |editor| {
        editor.controller.current().is_some_and(|info| {
            info.version.document.document_id == "resize-ui" && info.version.revision == 1
        }) && !editor.controller.mutation_pending()
    });
    editor.controller.edit(vec![Command::WritePixels {
        layer: 1,
        rect: Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        },
        rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
    }]);
    settle(&mut editor, |editor| {
        editor
            .controller
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !editor.controller.mutation_pending()
    });
    let source = Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    editor.controller.selection_update = Some((editor.controller.version().unwrap(), 1, source));
    editor.canvas.apply_selection_update(&mut editor.controller);
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.controller.resize(source, 1, 2);
    assert!(editor.controller.mutation_pending());
    settle(&mut editor, |editor| {
        editor
            .controller
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 3)
            && !editor.controller.mutation_pending()
    });
    let destination = Rect {
        x: 0,
        y: 0,
        width: 1,
        height: 2,
    };
    assert_eq!(
        editor.canvas.selection_rect(&editor.controller),
        Some(destination)
    );
    let expected = [
        0, 255, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        expected
    );
    assert!(editor.has_unsaved());
    editor.controller.history(false);
    settle(&mut editor, |editor| {
        editor
            .controller
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 4)
            && !editor.controller.mutation_pending()
    });
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    let singleton = Rect {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    editor.controller.resize(singleton, 1, 1);
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending()
            && editor.controller.message.contains("Resize complete: 0")
    });
    assert_eq!(
        editor.canvas.selection_rect(&editor.controller),
        Some(singleton)
    );
    assert_eq!(editor.controller.version().unwrap().revision, 4);
    assert!(!editor.has_unsaved());
    assert!(editor.controller.current().unwrap().can_redo);
    editor.controller.resize(
        Rect {
            x: 0,
            y: 2,
            width: 2,
            height: 1,
        },
        1,
        2,
    );
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending() && editor.controller.message.contains("rectangle")
    });
    assert_eq!(
        editor.canvas.selection_rect(&editor.controller),
        Some(singleton)
    );
    assert_eq!(editor.controller.version().unwrap().revision, 4);
    editor.controller.history(true);
    settle(&mut editor, |editor| {
        editor
            .controller
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 5)
            && !editor.controller.mutation_pending()
    });
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        expected
    );
}

#[test]
fn resize_draft_tracks_selection_and_layer_but_survives_unrelated_revisions() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    let source = Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    editor.controller.selection_update = Some((editor.controller.version().unwrap(), 1, source));
    editor.canvas.apply_selection_update(&mut editor.controller);
    editor.sync_resize();
    assert_eq!(editor.resize_controls.dimensions, [2, 1]);
    editor.resize_controls.dimensions = [1, 1];
    editor.controller.edit(vec![Command::WritePixels {
        layer: 1,
        rect: Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        rgba: vec![1, 2, 3, 255],
    }]);
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending() && editor.controller.version().unwrap().revision == 2
    });
    editor.sync_resize();
    assert_eq!(editor.resize_controls.dimensions, [1, 1]);
    editor.canvas.deselect();
    editor.sync_resize();
    editor.controller.selection_update = Some((editor.controller.version().unwrap(), 1, source));
    editor.canvas.apply_selection_update(&mut editor.controller);
    editor.sync_resize();
    assert_eq!(editor.resize_controls.dimensions, [2, 1]);
    editor.resize_controls.dimensions = [1, 1];
    editor.controller.layer = None;
    editor.sync_resize();
    editor.controller.layer = Some(1);
    editor.sync_resize();
    assert_eq!(editor.resize_controls.dimensions, [2, 1]);
}
