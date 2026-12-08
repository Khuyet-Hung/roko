use super::*;
use crate::controller::TaskKind;
use roko_session::{Action, ClientRequest, Command, GatewayHost, GatewayResponse, Rect, Reply};

fn register(handle: &GatewayHandle) -> (SessionId, ClientId) {
    let GatewayResponse::Registered { session, client } = handle
        .try_send(GatewayOperation::Register)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("client")
    };
    (session, client)
}

fn spin(controller: &mut Controller, predicate: impl Fn(&Controller) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        controller.tick();
        assert!(controller.pending.len() <= 8);
        if predicate(controller) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "controller did not settle: {}",
            controller.message
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn create(controller: &mut Controller) {
    controller.submit(
        Action::Create {
            document_id: "ui".into(),
            width: 2,
            height: 1,
        },
        TaskKind::Mutation {
            default_layer: true,
        },
    );
    spin(controller, |state| {
        state
            .current()
            .is_some_and(|info| info.version.revision == 1)
            && state.current_preview().is_some()
            && !state.mutation_pending()
    });
}

fn pixel(color: [u8; 4]) -> Command {
    Command::WritePixels {
        layer: 1,
        rect: Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        rgba: color.to_vec(),
    }
}

mod fill;
mod flip;
mod preview;

#[test]
fn controller_observes_another_client_and_drops_obsolete_preview_versions() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let handle = host.handle();
    let (session, ui) = register(&handle);
    let (_, ai) = register(&handle);
    let mut controller = Controller::new(handle.clone(), session, ui);
    create(&mut controller);
    let previous = controller.current_preview().unwrap().version.clone();
    let request = ClientRequest {
        session,
        client: ai,
        id: 1,
        action: Action::Edit {
            target: previous.clone(),
            commands: vec![pixel([255, 0, 0, 255])],
        },
    };
    handle
        .try_send(GatewayOperation::Submit(request))
        .unwrap()
        .receive()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        controller.tick();
        if let Some(preview) = controller.current_preview() {
            assert_eq!(
                Some(&preview.version),
                controller.current().map(|info| &info.version)
            );
            if preview.version.revision == 2 {
                assert_eq!(&preview.rgba[..4], &[255, 0, 0, 255]);
                break;
            }
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(controller.has_unsaved());
}

#[test]
fn stale_ui_write_is_rejected_and_controller_refreshes_without_rebasing() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let handle = host.handle();
    let (session, ui) = register(&handle);
    let (_, ai) = register(&handle);
    let mut controller = Controller::new(handle.clone(), session, ui);
    create(&mut controller);
    let target = controller.version().unwrap();
    handle
        .try_send(GatewayOperation::Submit(ClientRequest {
            session,
            client: ai,
            id: 1,
            action: Action::Edit {
                target,
                commands: vec![pixel([0, 0, 255, 255])],
            },
        }))
        .unwrap()
        .receive()
        .unwrap();
    controller.edit(vec![pixel([255, 0, 0, 255])]);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !state.mutation_pending()
    });
    assert_eq!(
        &controller.current_preview().unwrap().rgba[..4],
        &[0, 0, 255, 255]
    );
    assert!(!controller.fatal);
    assert!(controller.message.contains("stale revision"));
}

#[test]
fn saving_old_snapshot_cannot_mark_new_revision_clean_and_failed_path_never_reports_saved() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let handle = host.handle();
    let (session, ui) = register(&handle);
    let (_, ai) = register(&handle);
    let mut controller = Controller::new(handle.clone(), session, ui);
    create(&mut controller);
    let target = controller.version().unwrap();
    controller.file("save", "saved.roko".into());
    let response = handle
        .try_send(GatewayOperation::Submit(ClientRequest {
            session,
            client: ai,
            id: 1,
            action: Action::Edit {
                target: target.clone(),
                commands: vec![pixel([1, 2, 3, 255])],
            },
        }))
        .unwrap()
        .receive()
        .unwrap();
    assert!(matches!(response, GatewayResponse::Reply(Reply::Edited(_))));
    spin(&mut controller, |state| {
        state.file_job.is_none()
            && !state.mutation_pending()
            && state
                .current()
                .is_some_and(|info| info.version.revision == 2)
            && state.saved.contains(&target)
    });
    assert!(controller.has_unsaved());
    assert!(root.path().join("saved.roko").exists());
    controller.file("save", "../outside.roko".into());
    spin(&mut controller, |state| {
        !state.mutation_pending() && state.message.contains("PATH_DENIED")
    });
    assert!(controller.has_unsaved());
}

fn canvas_frame(
    ctx: &egui::Context,
    canvas: &mut crate::canvas::Canvas,
    controller: &mut Controller,
    events: Vec<egui::Event>,
) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(600.0, 400.0),
        )),
        events,
        focused: true,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            canvas.show(
                ui,
                controller,
                [255, 0, 0, 255],
                crate::tool::PixelTool::Pencil,
            )
        });
    });
    output.textures_delta.clear();
}

#[test]
fn ai_commit_during_pointer_gesture_discards_overlay_without_submitting_a_rebased_stroke() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let handle = host.handle();
    let (session, ui) = register(&handle);
    let (_, ai) = register(&handle);
    let mut controller = Controller::new(handle.clone(), session, ui);
    create(&mut controller);
    let mut canvas = crate::canvas::Canvas::default();
    let ctx = egui::Context::default();
    let pos = egui::pos2(294.0, 200.0);
    canvas_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![egui::Event::PointerMoved(pos)],
    );
    canvas_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(canvas.drawing());
    let target = controller.version().unwrap();
    handle
        .try_send(GatewayOperation::Submit(ClientRequest {
            session,
            client: ai,
            id: 1,
            action: Action::Edit {
                target,
                commands: vec![pixel([0, 0, 255, 255])],
            },
        }))
        .unwrap()
        .receive()
        .unwrap();
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
    });
    canvas_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!canvas.drawing());
    assert!(controller.message.contains("gesture discarded"));
    assert!(!controller.mutation_pending());
    assert_eq!(controller.version().unwrap().revision, 2);
    assert_eq!(
        &controller.current_preview().unwrap().rgba[..4],
        &[0, 0, 255, 255]
    );
}
