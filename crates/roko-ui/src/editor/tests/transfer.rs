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
fn revision(editor: &mut Editor, value: u64) {
    settle(editor, |editor| {
        !editor.controller.mutation_pending()
            && editor
                .controller
                .current_preview()
                .is_some_and(|preview| preview.version.revision == value)
    });
}
fn source(editor: &mut Editor) {
    editor.controller.edit(vec![Command::WritePixels {
        layer: 1,
        rect: Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        },
        rgba: vec![255, 0, 0, 255, 17, 29, 43, 0],
    }]);
    revision(editor, 2);
    editor
        .controller
        .saved
        .push(editor.controller.version().unwrap());
    editor.controller.selection_update = Some((
        editor.controller.version().unwrap(),
        1,
        Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
    ));
    editor.canvas.apply_selection_update(&mut editor.controller);
}
fn canvas_frame(editor: &mut Editor, ctx: &egui::Context, events: Vec<Event>) {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            focused: true,
            events,
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                editor
                    .canvas
                    .show(ui, &mut editor.controller, editor.color, editor.tool)
            });
        },
    );
    output.textures_delta.clear();
}
fn destination(editor: &mut Editor, ctx: &egui::Context, x: f32) {
    canvas_frame(editor, ctx, vec![]);
    let pos = egui::pos2(x, 200.0);
    canvas_frame(
        editor,
        ctx,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
}

#[test]
fn cut_waits_for_paste_click_only_sets_destination_and_one_undo_restores_source() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    source(&mut editor);
    frame(&mut editor, &ctx, vec![Event::Cut], false);
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending() && editor.controller.transfer_source.is_some()
    });
    assert!(editor.controller.transfer_source.as_ref().unwrap().cut);
    assert_eq!(editor.controller.version().unwrap().revision, 2);
    assert!(!editor.has_unsaved());
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
    destination(&mut editor, &ctx, 306.0);
    assert_eq!(editor.controller.destination, [1, 0]);
    assert!(!editor.controller.mutation_pending());
    assert_eq!(
        editor.canvas.selection_rect(&editor.controller),
        Some(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1
        })
    );
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::V, Modifiers::COMMAND | Modifiers::SHIFT)],
        false,
    );
    revision(&mut editor, 3);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [0, 0, 0, 0, 255, 0, 0, 255]
    );
    assert!(editor.controller.transfer_source.is_none());
    assert!(editor.controller.clipboard.is_none());
    assert!(editor.canvas.selection_rect(&editor.controller).is_none());
    assert!(!editor.controller.paste_target_chosen);
    editor.controller.history(false);
    revision(&mut editor, 4);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [255, 0, 0, 255, 0, 0, 0, 0]
    );
}

#[test]
fn copy_paste_deselects_keeps_clipboard_and_failed_paste_keeps_source() {
    let root = tempfile::tempdir().unwrap();
    let (host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    source(&mut editor);
    frame(&mut editor, &ctx, vec![Event::Copy], false);
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending() && editor.controller.transfer_source.is_some()
    });
    let info = editor.controller.transfer_source.clone();
    let region = editor.canvas.selection_rect(&editor.controller);
    editor.controller.paste(2, 0);
    settle(&mut editor, |editor| !editor.controller.mutation_pending());
    assert_eq!(editor.controller.version().unwrap().revision, 2);
    assert_eq!(editor.controller.transfer_source, info);
    assert_eq!(editor.canvas.selection_rect(&editor.controller), region);
    destination(&mut editor, &ctx, 306.0);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::V, Modifiers::COMMAND | Modifiers::SHIFT)],
        false,
    );
    revision(&mut editor, 3);
    assert_eq!(
        &*editor.controller.current_preview().unwrap().rgba,
        [255, 0, 0, 255, 255, 0, 0, 255]
    );
    assert!(editor.controller.transfer_source.is_none());
    assert!(!editor.controller.paste_target_chosen);
    assert!(editor.canvas.selection_rect(&editor.controller).is_none());
    let GatewayResponse::Clipboard(value) = host
        .handle()
        .try_send(GatewayOperation::Clipboard)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("clipboard")
    };
    assert_eq!(value, info);
    editor.controller.paste(0, 0);
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending()
            && editor.controller.message.contains("Paste complete")
    });
    assert_eq!(editor.controller.version().unwrap().revision, 3);
    assert!(editor.controller.transfer_source.is_none());
    assert!(editor.canvas.selection_rect(&editor.controller).is_none());
}

#[test]
fn escape_while_copy_is_starting_never_publishes_a_late_border_or_cut() {
    let root = tempfile::tempdir().unwrap();
    let (host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    source(&mut editor);
    frame(&mut editor, &ctx, vec![Event::Cut], false);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::Escape, Modifiers::NONE)],
        false,
    );
    settle(&mut editor, |editor| {
        !editor.controller.mutation_pending() && !editor.controller.copy_pending
    });
    assert!(editor.controller.transfer_source.is_none());
    assert_eq!(editor.controller.version().unwrap().revision, 2);
    let GatewayResponse::Clipboard(info) = host
        .handle()
        .try_send(GatewayOperation::Clipboard)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("clipboard")
    };
    assert!(info.is_none());
}

#[test]
fn focused_text_copy_cut_paste_do_not_touch_the_raster_clipboard() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    frame(&mut editor, &ctx, vec![], true);
    frame(
        &mut editor,
        &ctx,
        vec![Event::Paste("text clipboard".into())],
        false,
    );
    frame(&mut editor, &ctx, vec![Event::Copy], false);
    frame(&mut editor, &ctx, vec![Event::Cut], false);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::V, Modifiers::COMMAND | Modifiers::SHIFT)],
        false,
    );
    assert!(editor.controller.clipboard.is_none());
    assert!(!editor.controller.mutation_pending());
    assert_eq!(editor.controller.version().unwrap().revision, 1);
}

#[test]
fn escape_before_paste_job_reply_cancels_copy_and_cut_without_writing() {
    for cut in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let (_host, mut editor) = editor(root.path());
        let ctx = egui::Context::default();
        source(&mut editor);
        frame(
            &mut editor,
            &ctx,
            vec![if cut { Event::Cut } else { Event::Copy }],
            false,
        );
        settle(&mut editor, |editor| {
            !editor.controller.mutation_pending() && editor.controller.transfer_source.is_some()
        });
        editor.controller.paste(1, 0);
        frame(
            &mut editor,
            &ctx,
            vec![key(Key::Escape, Modifiers::NONE)],
            false,
        );
        settle(&mut editor, |editor| !editor.controller.mutation_pending());
        assert_eq!(editor.controller.version().unwrap().revision, 2);
        assert!(editor.controller.transfer_source.is_none());
        assert_eq!(
            &*editor.controller.current_preview().unwrap().rgba,
            [255, 0, 0, 255, 0, 0, 0, 0]
        );
    }
}
