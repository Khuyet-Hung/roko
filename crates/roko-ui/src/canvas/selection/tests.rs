use super::*;
use crate::{controller::TaskKind, tool::PixelTool};
use roko_session::{Action, ClientRequest, GatewayHost, GatewayOperation, GatewayResponse};
use std::time::{Duration, Instant};
mod mask;

fn spin(controller: &mut Controller, ready: impl Fn(&Controller) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        controller.tick();
        if ready(controller) {
            return;
        }
        assert!(Instant::now() < deadline, "{}", controller.message);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn setup(root: &std::path::Path) -> (GatewayHost, Controller) {
    let host = GatewayHost::start(root).unwrap();
    let GatewayResponse::Registered { session, client } = host
        .handle()
        .try_send(GatewayOperation::Register)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("registration")
    };
    let mut controller = Controller::new(host.handle(), session, client);
    controller.submit(
        Action::Create {
            document_id: "region".into(),
            width: 4,
            height: 3,
        },
        TaskKind::Mutation {
            default_layer: true,
        },
    );
    spin(&mut controller, |state| {
        state.current_preview().is_some() && !state.mutation_pending()
    });
    controller.saved.push(controller.version().unwrap());
    (host, controller)
}

fn frame(
    ctx: &egui::Context,
    canvas: &mut Canvas,
    controller: &mut Controller,
    events: Vec<egui::Event>,
    focused: bool,
) {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            events,
            focused,
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                canvas.show(ui, controller, [10, 20, 30, 128], PixelTool::Rectangle)
            });
        },
    );
    output.textures_delta.clear();
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn region_mapping_tracks_integer_zoom_pan_and_display_scale() {
    let root = tempfile::tempdir().unwrap();
    let (_host, controller) = setup(root.path());
    for dpi in [1.0, 1.25, 2.0] {
        for zoom in [1, 12, 13, 64] {
            let mut canvas = Canvas::default();
            canvas.view.zoom = zoom;
            canvas.view.pan = Vec2::new(17.0, -9.0);
            let area = canvas.view.canvas_rect(
                Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0)),
                [4, 3],
                dpi,
            );
            let end = area.min + Vec2::new(2.5, 1.5) * zoom as f32 / dpi;
            canvas.start_selection(controller.version().unwrap(), 1, (3, 2));
            canvas.update_selection(end, area, [4, 3], dpi);
            assert_eq!(
                canvas.selection.as_ref().unwrap().rect(),
                PixelRect {
                    x: 2,
                    y: 1,
                    width: 2,
                    height: 2
                }
            );
            canvas.update_selection(area.max + Vec2::splat(100.0), area, [4, 3], dpi);
            assert_eq!(
                canvas.selection.as_ref().unwrap().rect(),
                PixelRect {
                    x: 3,
                    y: 2,
                    width: 1,
                    height: 1
                }
            );
        }
    }
}

#[test]
fn drag_region_preserves_revision_and_edits_exact_rectangle_with_one_undo() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut controller) = setup(root.path());
    let mut canvas = Canvas::default();
    let ctx = egui::Context::default();
    let first = egui::pos2(306.0, 212.0);
    let end = egui::pos2(294.0, 200.0);
    frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![egui::Event::PointerMoved(first)],
        true,
    );
    frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![button(first, true)],
        true,
    );
    frame(
        &ctx,
        &mut canvas,
        &mut controller,
        vec![egui::Event::PointerMoved(end), button(end, false)],
        true,
    );
    let rect = canvas.selection_rect(&controller).unwrap();
    assert_eq!(
        rect,
        PixelRect {
            x: 1,
            y: 1,
            width: 2,
            height: 2
        }
    );
    assert_eq!(controller.version().unwrap().revision, 1);
    assert!(!controller.has_unsaved());
    canvas.edit_selection(&mut controller, [10, 20, 30, 128]);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !state.mutation_pending()
    });
    let expected: Vec<u8> = (0..3)
        .flat_map(|y| {
            (0..4).flat_map(move |x| {
                if (1..3).contains(&x) && y >= 1 {
                    [10, 20, 30, 128]
                } else {
                    [0; 4]
                }
            })
        })
        .collect();
    assert_eq!(&*controller.current_preview().unwrap().rgba, expected);
    canvas.sync_selection(&controller);
    assert_eq!(canvas.selection_rect(&controller), Some(rect));
    controller.history(false);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 3)
            && !state.mutation_pending()
    });
    assert_eq!(&*controller.current_preview().unwrap().rgba, [0; 48]);
    controller.history(true);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 4)
            && !state.mutation_pending()
    });
    assert_eq!(&*controller.current_preview().unwrap().rgba, expected);
    canvas.start_selection(controller.version().unwrap(), 1, (2, 2));
    canvas.selecting = false;
    canvas.edit_selection(&mut controller, [0; 4]);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 5)
            && !state.mutation_pending()
    });
    let mut cleared = expected;
    cleared[40..44].fill(0);
    assert_eq!(&*controller.current_preview().unwrap().rgba, cleared);
}

#[test]
fn rectangle_clamps_both_edges_and_cancel_or_layer_change_discards_it() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut controller) = setup(root.path());
    let mut canvas = Canvas::default();
    let area = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(48.0, 36.0));
    canvas.start_selection(controller.version().unwrap(), 1, (1, 1));
    canvas.update_selection(Pos2::new(500.0, 500.0), area, [4, 3], 1.0);
    assert_eq!(
        canvas.selection.as_ref().unwrap().rect(),
        PixelRect {
            x: 1,
            y: 1,
            width: 3,
            height: 2
        }
    );
    canvas.update_selection(Pos2::new(-500.0, -500.0), area, [4, 3], 1.0);
    assert_eq!(
        canvas.selection.as_ref().unwrap().rect(),
        PixelRect {
            x: 0,
            y: 0,
            width: 2,
            height: 2
        }
    );
    canvas.cancel();
    assert!(canvas.selection.is_none());
    canvas.start_selection(controller.version().unwrap(), 1, (3, 2));
    canvas.selecting = false;
    assert_eq!(
        canvas.selection_rect(&controller).unwrap(),
        PixelRect {
            x: 3,
            y: 2,
            width: 1,
            height: 1
        }
    );
    controller.layer = Some(2);
    canvas.sync_selection(&controller);
    assert!(canvas.selection.is_none());
}

#[test]
fn focus_loss_cancels_drag_and_concurrent_edit_cannot_rebase_region_write() {
    let root = tempfile::tempdir().unwrap();
    let (host, mut controller) = setup(root.path());
    let mut canvas = Canvas::default();
    let ctx = egui::Context::default();
    canvas.start_selection(controller.version().unwrap(), 1, (0, 0));
    frame(&ctx, &mut canvas, &mut controller, vec![], false);
    assert!(canvas.selection.is_none());
    canvas.start_selection(controller.version().unwrap(), 1, (0, 0));
    canvas.selecting = false;
    let GatewayResponse::Registered { session, client } = host
        .handle()
        .try_send(GatewayOperation::Register)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("registration")
    };
    host.handle()
        .try_send(GatewayOperation::Submit(ClientRequest {
            session,
            client,
            id: 1,
            action: Action::Edit {
                target: controller.version().unwrap(),
                commands: vec![Command::WritePixels {
                    layer: 1,
                    rect: PixelRect {
                        x: 3,
                        y: 2,
                        width: 1,
                        height: 1,
                    },
                    rgba: vec![255, 0, 0, 255],
                }],
            },
        }))
        .unwrap()
        .receive()
        .unwrap();
    canvas.edit_selection(&mut controller, [0, 255, 0, 255]);
    spin(&mut controller, |state| {
        !state.mutation_pending() && state.message.contains("stale revision")
    });
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
    });
    assert_eq!(&controller.current_preview().unwrap().rgba[..44], [0; 44]);
    assert_eq!(
        &controller.current_preview().unwrap().rgba[44..],
        [255, 0, 0, 255]
    );
    canvas.sync_selection(&controller);
    assert!(canvas.selection.is_some());
}
