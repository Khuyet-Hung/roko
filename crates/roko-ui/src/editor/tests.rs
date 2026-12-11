use super::*;
use egui::{Event, ImeEvent};
use roko_session::{Action, GatewayHost, GatewayOperation, GatewayResponse};
mod animation;
mod onion;
mod palette;
mod playback;
mod resize;
mod rotate;
mod spritesheet;
mod tags;
mod transfer;

fn editor(root: &std::path::Path) -> (GatewayHost, Editor) {
    let host = GatewayHost::start(root).unwrap();
    let handle = host.handle();
    let GatewayResponse::Registered { session, client } = handle
        .try_send(GatewayOperation::Register)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("client");
    };
    let mut editor = Editor::new(handle, session, client, root.join("unused"), root.into());
    editor.controller.submit(
        Action::Create {
            document_id: "input".into(),
            width: 2,
            height: 1,
        },
        crate::controller::TaskKind::Mutation {
            default_layer: true,
        },
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    while editor
        .controller
        .version()
        .is_none_or(|version| version.revision != 1)
        || editor.controller.mutation_pending()
    {
        editor.controller.tick();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    editor.layer_name.clear();
    (host, editor)
}

#[test]
fn observation_requires_paint_and_rejects_texture_after_metadata_clear_or_generation_change() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    assert!(editor.frame_observation().painted_preview.is_none());
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 700.0),
                )),
                focused: true,
                ..Default::default()
            },
            |ui| editor.show(ui),
        );
        output.textures_delta.clear();
        if editor.frame_observation().painted_preview.is_some() {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        editor.frame_observation().document,
        editor.frame_observation().painted_preview
    );
    editor.controller.documents.clear();
    editor.controller.active = None;
    assert!(editor.frame_observation().document.is_none());
    assert!(editor.frame_observation().painted_preview.is_none());
    editor
        .controller
        .documents
        .push(roko_session::DocumentInfo {
            last_tag_id: 0,
            tags: Vec::new(),
            last_frame_id: 1,
            frames: vec![roko_session::FrameInfo {
                id: 1,
                duration_ms: 100,
            }],
            version: roko_session::Version {
                document: roko_session::DocumentRef {
                    session: editor.controller.session,
                    document_id: "input".into(),
                    generation: 2,
                },
                revision: 0,
            },
            width: 2,
            height: 1,
            last_layer_id: 0,
            layers: vec![],
            palette: roko_session::DEFAULT_PALETTE.to_vec(),
            can_undo: false,
            can_redo: false,
        });
    editor.controller.active = Some(editor.controller.documents[0].version.document.clone());
    assert!(editor.frame_observation().painted_preview.is_none());
}

fn frame(editor: &mut Editor, ctx: &egui::Context, events: Vec<Event>, focus: bool) {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            events,
            focused: true,
            ..Default::default()
        },
        |ui| {
            editor.shortcuts(ui);
            let field = ui.text_edit_singleline(&mut editor.layer_name);
            if focus {
                field.request_focus();
            }
        },
    );
    output.textures_delta.clear();
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn ime_preedit_commit_and_cancel_preserve_unicode_and_do_not_submit_document_commands() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    frame(&mut editor, &ctx, vec![], true);
    frame(
        &mut editor,
        &ctx,
        vec![Event::Ime(ImeEvent::Preedit {
            text: "Tieengs".into(),
            active_range_chars: Some(0..6),
        })],
        false,
    );
    frame(
        &mut editor,
        &ctx,
        vec![Event::Ime(ImeEvent::Commit("Tiếng".into()))],
        false,
    );
    assert_eq!(editor.layer_name, "Tiếng");
    frame(
        &mut editor,
        &ctx,
        vec![Event::Ime(ImeEvent::Preedit {
            text: " Việt".into(),
            active_range_chars: None,
        })],
        false,
    );
    frame(
        &mut editor,
        &ctx,
        vec![Event::Ime(ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        })],
        false,
    );
    assert_eq!(editor.layer_name, "Tiếng");
    assert_eq!(editor.controller.version().unwrap().revision, 1);
    assert!(!editor.controller.mutation_pending());
}

#[test]
fn focused_text_entry_consumes_editor_shortcuts_without_document_undo_tool_switch_or_pan() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut editor) = editor(root.path());
    let ctx = egui::Context::default();
    frame(&mut editor, &ctx, vec![], true);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::E, Modifiers::NONE), Event::Text("e".into())],
        false,
    );
    assert_eq!(editor.layer_name, "e");
    assert_eq!(editor.tool, crate::tool::PixelTool::Pencil);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::G, Modifiers::NONE), Event::Text("g".into())],
        false,
    );
    assert_eq!(editor.tool, crate::tool::PixelTool::Pencil);
    assert_eq!(editor.layer_name, "eg");
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::R, Modifiers::NONE), Event::Text("r".into())],
        false,
    );
    assert_eq!(editor.tool, crate::tool::PixelTool::Pencil);
    assert_eq!(editor.layer_name, "egr");
    let pan = editor.canvas.view.pan;
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::ArrowRight, Modifiers::NONE)],
        false,
    );
    assert_eq!(editor.canvas.view.pan, pan);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::Z, Modifiers::COMMAND)],
        false,
    );
    assert!(!editor.controller.mutation_pending());
    assert_eq!(editor.controller.version().unwrap().revision, 1);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::N, Modifiers::COMMAND)],
        false,
    );
    assert!(!editor.new_open);
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::S, Modifiers::COMMAND)],
        false,
    );
    assert!(editor.controller.file_job.is_none());
    assert!(!editor.controller.mutation_pending());
}
