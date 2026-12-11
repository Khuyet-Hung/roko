use super::*;
use roko_session::Command;
use std::time::Instant;

fn settle(editor: &mut Editor, revision: u64) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        editor.controller.tick();
        editor.sync_tags();
        if editor.controller.version().unwrap().revision == revision
            && !editor.controller.mutation_pending()
        {
            break;
        }
        assert!(Instant::now() < deadline, "{}", editor.controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn tag_controls_create_edit_delete_history_and_scope_without_dirtying_selection() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor.controller.edit(vec![
        Command::CreateFrame {
            id: 4,
            after: 1,
            source: None,
            duration_ms: 250,
        },
        Command::CreateFrame {
            id: 9,
            after: 4,
            source: None,
            duration_ms: 50,
        },
    ]);
    settle(&mut editor, 2);
    editor.tags.name = "walk".into();
    editor.tags.start = 4;
    editor.tags.end = 9;
    editor.apply_tag();
    settle(&mut editor, 3);
    assert_eq!(editor.controller.current().unwrap().tags[0].name, "walk");
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.select_tag(Some(1));
    assert_eq!(editor.controller.frame_id(), Some(4));
    assert_eq!(editor.tags.start, 4);
    editor.choose_playback_tag(Some(1));
    assert!(!editor.has_unsaved());
    editor.tags.name = "run".into();
    editor.tags.start = 1;
    editor.apply_tag();
    settle(&mut editor, 4);
    assert_eq!(editor.controller.current().unwrap().tags[0].name, "run");
    editor.delete_tag();
    settle(&mut editor, 5);
    assert!(editor.controller.current().unwrap().tags.is_empty());
    editor.controller.toggle_playback();
    assert!(!editor.controller.playback.wanted);
    assert!(editor.controller.message.contains("no longer exists"));
    editor.controller.history(false);
    settle(&mut editor, 6);
    assert_eq!(editor.controller.current().unwrap().tags[0].name, "run");
    editor.controller.history(true);
    settle(&mut editor, 7);
    assert!(editor.controller.current().unwrap().tags.is_empty());
    assert_eq!(editor.controller.current().unwrap().last_tag_id, 1);
}

#[test]
fn tag_playback_prefetches_only_its_range_and_loops_or_finishes_with_its_own_timing() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor.controller.edit(vec![
        Command::CreateFrame {
            id: 4,
            after: 1,
            source: None,
            duration_ms: 250,
        },
        Command::CreateFrame {
            id: 9,
            after: 4,
            source: None,
            duration_ms: 50,
        },
        Command::CreateTag {
            id: 1,
            name: "walk".into(),
            start_frame: 4,
            end_frame: 9,
        },
    ]);
    settle(&mut editor, 2);
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.choose_playback_tag(Some(1));
    editor.controller.toggle_playback();
    let deadline = Instant::now() + Duration::from_secs(8);
    while editor.controller.playback.started.is_none() {
        editor.controller.tick();
        assert!(Instant::now() < deadline, "{}", editor.controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        editor
            .controller
            .playback
            .frames
            .iter()
            .map(|frame| frame.id)
            .collect::<Vec<_>>(),
        [4, 9]
    );
    assert_eq!(editor.controller.playback.cache.len(), 2);
    let started = editor.controller.playback.started.unwrap();
    for (ms, frame) in [(0, 4), (249, 4), (250, 9), (299, 9), (300, 4), (900, 4)] {
        editor
            .controller
            .tick_playback(started + Duration::from_millis(ms));
        assert_eq!(editor.controller.frame_id(), Some(frame));
    }
    editor.controller.playback.looping = false;
    editor
        .controller
        .tick_playback(started + Duration::from_millis(300));
    assert!(!editor.controller.playback.wanted);
    assert_eq!(editor.controller.frame_id(), Some(9));
    assert!(!editor.has_unsaved());
    editor.choose_playback_tag(None);
    editor.controller.toggle_playback();
    assert_eq!(editor.controller.playback.frames.len(), 3);
    assert!(editor.controller.playback.cache.is_empty());
}
