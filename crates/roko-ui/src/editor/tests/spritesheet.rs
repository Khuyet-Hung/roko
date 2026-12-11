use super::*;
use roko_session::Command;
use std::time::Instant;

fn wait(editor: &mut Editor) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        editor.controller.tick();
        if editor.controller.file_job.is_none()
            && !editor.controller.mutation_pending()
            && !editor.controller.refresh
            && !editor
                .controller
                .pending
                .iter()
                .any(|task| matches!(task.kind, crate::controller::TaskKind::Snapshot))
        {
            break;
        }
        assert!(Instant::now() < deadline, "{}", editor.controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn export_sheet_includes_all_frames_despite_view_and_tag_scope_and_never_marks_saved() {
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
            id: 3,
            name: "walk".into(),
            start_frame: 4,
            end_frame: 9,
        },
    ]);
    wait(&mut editor);
    editor.select_frame(4);
    editor.choose_playback_tag(Some(3));
    assert!(editor.has_unsaved());
    let version = editor.controller.version().unwrap();
    editor
        .controller
        .export_spritesheet("ui.spritesheet".into(), 3);
    wait(&mut editor);
    assert!(
        editor.controller.message.contains("Spritesheet exported"),
        "{}",
        editor.controller.message
    );
    assert!(root.path().join("ui.spritesheet/sheet.png").is_file());
    let metadata = std::fs::read_to_string(root.path().join("ui.spritesheet/sheet.json")).unwrap();
    assert!(metadata.contains("\"frame_id\": \"1\""));
    assert!(metadata.contains("\"frame_id\": \"9\""));
    assert!(metadata.contains("\"columns\": 3"));
    assert!(metadata.contains("\"width\": 6"));
    assert_eq!(editor.controller.version(), Some(version.clone()));
    assert!(editor.has_unsaved());
    editor
        .controller
        .export_spritesheet("ui.spritesheet".into(), 0);
    wait(&mut editor);
    assert!(
        editor
            .controller
            .message
            .contains("destination already exists"),
        "{}",
        editor.controller.message
    );
    assert!(!editor.controller.message.contains("Spritesheet exported"));
    assert_eq!(editor.controller.version(), Some(version));
}
