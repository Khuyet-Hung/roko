use super::*;
use crate::palette_panel::PaletteEdit;
use roko_session::{Command, DEFAULT_PALETTE};

fn settle(editor: &mut Editor, revision: u64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        editor.controller.tick();
        if !editor.controller.mutation_pending()
            && editor
                .controller
                .version()
                .is_some_and(|version| version.revision == revision)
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
fn palette_add_replace_remove_selection_and_history_use_the_owner() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.tool = PixelTool::Eraser;
    editor.select_swatch(2);
    assert_eq!(editor.color, [255, 83, 97, 255]);
    assert_eq!(editor.tool, PixelTool::Pencil);
    assert!(!editor.has_unsaved());
    editor.color = [7, 8, 9, 0];
    editor.edit_palette(PaletteEdit::Replace);
    settle(&mut editor, 2);
    let replaced = editor.controller.current().unwrap().palette.clone();
    assert_eq!(replaced[2], [7, 8, 9, 0]);
    assert!(editor.has_unsaved());
    editor.select_swatch(2);
    editor.edit_palette(PaletteEdit::Replace);
    assert!(!editor.controller.mutation_pending());
    editor.edit_palette(PaletteEdit::Add);
    settle(&mut editor, 3);
    assert_eq!(
        editor.controller.current().unwrap().palette[8],
        [7, 8, 9, 0]
    );
    editor.select_swatch(8);
    editor.edit_palette(PaletteEdit::Remove);
    settle(&mut editor, 4);
    assert_eq!(editor.controller.current().unwrap().palette, replaced);
    editor.controller.history(false);
    settle(&mut editor, 5);
    assert_eq!(editor.controller.current().unwrap().palette.len(), 9);
    editor.controller.history(true);
    settle(&mut editor, 6);
    assert_eq!(editor.controller.current().unwrap().palette, replaced);
    assert_ne!(
        editor.controller.current().unwrap().palette,
        DEFAULT_PALETTE
    );
}

#[test]
fn stale_swatch_selection_cannot_replace_another_palette_or_document() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    editor.select_swatch(7);
    editor
        .controller
        .edit(vec![Command::SetPalette { colors: vec![] }]);
    settle(&mut editor, 2);
    editor.edit_palette(PaletteEdit::Remove);
    assert!(editor.palette_selection.is_none());
    assert!(!editor.controller.mutation_pending());
    editor.color = [1, 2, 3, 128];
    editor.edit_palette(PaletteEdit::Add);
    settle(&mut editor, 3);
    editor.select_swatch(0);
    editor.controller.submit(
        Action::Create {
            document_id: "other".into(),
            width: 1,
            height: 1,
        },
        crate::controller::TaskKind::Mutation {
            default_layer: false,
        },
    );
    settle(&mut editor, 0);
    editor.edit_palette(PaletteEdit::Replace);
    assert!(editor.palette_selection.is_none());
    assert!(!editor.controller.mutation_pending());
    assert_eq!(
        editor.controller.current().unwrap().palette,
        DEFAULT_PALETTE
    );
}
