use super::*;
use crate::tool::PixelTool;

fn fill_frame(
    ctx: &egui::Context,
    canvas: &mut crate::canvas::Canvas,
    controller: &mut Controller,
    events: Vec<egui::Event>,
) {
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
            egui::CentralPanel::default().show(ui, |ui| {
                canvas.show(ui, controller, [255, 0, 0, 255], PixelTool::Fill)
            });
        },
    );
    output.textures_delta.clear();
}

#[test]
fn fill_click_and_drag_submit_one_job_and_dirty_state_changes_only_on_commit() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let (session, client) = register(&host.handle());
    let mut controller = Controller::new(host.handle(), session, client);
    create(&mut controller);
    controller.saved.push(controller.version().unwrap());
    assert!(!controller.has_unsaved());
    let next = controller.next_id;
    let ctx = egui::Context::default();
    let mut canvas = crate::canvas::Canvas::default();
    let pos = egui::pos2(294.0, 200.0);
    fill_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![egui::Event::PointerMoved(pos)],
    );
    fill_frame(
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
    assert!(controller.mutation_pending());
    assert!(!canvas.drawing());
    fill_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![
            egui::Event::PointerMoved(egui::pos2(306.0, 200.0)),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(controller.next_id, next.map(|value| value + 1));
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !state.mutation_pending()
    });
    assert_eq!(
        &*controller.current_preview().unwrap().rgba,
        &[255, 0, 0, 255, 255, 0, 0, 255]
    );
    assert!(controller.has_unsaved());
    assert!(controller.message.contains("Fill complete: 2"));
    controller.saved.push(controller.version().unwrap());
    controller.fill(1, 0, [255, 0, 0, 255]);
    spin(&mut controller, |state| {
        !state.mutation_pending() && state.message.contains("Fill complete: 0")
    });
    assert_eq!(controller.version().unwrap().revision, 2);
    assert!(!controller.has_unsaved());
}

#[test]
fn ai_edit_after_fill_start_reaches_ui_as_stale_without_reapplying_fill() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let (session, ui) = register(&host.handle());
    let (_, ai) = register(&host.handle());
    let mut controller = Controller::new(host.handle(), session, ui);
    create(&mut controller);
    let before = controller.version().unwrap();
    controller.fill(0, 0, [255, 0, 0, 255]);
    host.handle()
        .try_send(GatewayOperation::Submit(ClientRequest {
            session,
            client: ai,
            id: 1,
            action: Action::Edit {
                target: before,
                commands: vec![pixel([0, 255, 0, 255])],
            },
        }))
        .unwrap()
        .receive()
        .unwrap();
    spin(&mut controller, |state| {
        !state.mutation_pending() && state.message.contains("stale revision")
    });
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
    });
    assert_eq!(
        &*controller.current_preview().unwrap().rgba,
        &[0, 255, 0, 255, 0, 0, 0, 0]
    );
    assert_eq!(controller.version().unwrap().revision, 2);
}
