use super::*;
use roko_session::{Command, Rect};

fn settle(editor: &mut Editor, revision: u64, frame: u64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        editor.controller.tick();
        editor.sync_frame_context();
        if !editor.controller.mutation_pending()
            && editor.controller.current_preview().is_some_and(|preview| {
                preview.version.revision == revision && preview.frame == frame
            })
        {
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
fn timeline_selects_cels_without_dirtying_and_rejects_same_revision_preview_from_another_frame() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor.controller.edit(vec![Command::WritePixels {
        layer: 1,
        rect: Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        },
        rgba: vec![255, 0, 0, 255, 0, 0, 0, 0],
    }]);
    settle(&mut editor, 2, 1);
    editor.add_frame(true);
    settle(&mut editor, 3, 1);
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    let old = editor.controller.current_preview().unwrap().clone();
    editor.select_frame(2);
    assert!(!editor.has_unsaved());
    assert_eq!(editor.controller.version().unwrap().revision, 3);
    editor.controller.preview = Some(old);
    assert!(editor.controller.current_preview().is_none());
    settle(&mut editor, 3, 2);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
    editor.controller.edit(vec![Command::WritePixels {
        layer: 1,
        rect: Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        rgba: vec![0, 0, 255, 255],
    }]);
    editor.select_frame(1);
    assert_eq!(editor.controller.frame_id(), Some(2));
    settle(&mut editor, 4, 2);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [0, 0, 255, 255, 0, 0, 0, 0]
    );
    editor.select_frame(1);
    settle(&mut editor, 4, 1);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
    assert!(editor.has_unsaved());
    editor.select_frame(2);
    settle(&mut editor, 4, 2);
    editor.set_frame_duration(250);
    settle(&mut editor, 5, 2);
    assert_eq!(
        editor.controller.current().unwrap().frames[1].duration_ms,
        250
    );
    editor.delete_frame();
    settle(&mut editor, 6, 1);
    assert_eq!(editor.controller.current().unwrap().frames.len(), 1);
    editor.controller.history(false);
    settle(&mut editor, 7, 1);
    assert_eq!(
        editor.controller.current().unwrap().frames[1].duration_ms,
        250
    );
    editor.select_frame(2);
    settle(&mut editor, 7, 2);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [0, 0, 255, 255, 0, 0, 0, 0]
    );
    editor.select_frame(999);
    assert_eq!(editor.controller.frame_id(), Some(2));
}

#[test]
fn adding_blank_frame_and_deleting_first_maintains_layer_and_last_frame_guards() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    settle(&mut editor, 1, 1);
    editor.delete_frame();
    assert!(!editor.controller.mutation_pending());
    editor.add_frame(false);
    settle(&mut editor, 2, 1);
    editor.select_frame(2);
    settle(&mut editor, 2, 2);
    assert_eq!(&*editor.controller.current_preview().unwrap().rgba, [0; 8]);
    assert_eq!(editor.controller.layer, Some(1));
    editor.select_frame(1);
    editor.delete_frame();
    settle(&mut editor, 3, 2);
    assert_eq!(editor.controller.current().unwrap().frames[0].id, 2);
    editor.add_frame(false);
    settle(&mut editor, 4, 2);
    assert_eq!(editor.controller.current().unwrap().frames[1].id, 3);
}
