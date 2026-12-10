mod cancellation;
use super::*;
use crate::controller::TaskKind;
use roko_session::{
    Action, Command, GatewayHost, GatewayOperation, GatewayResponse, Rect as PixelRect,
};
use std::time::{Duration, Instant};

fn spin(controller: &mut Controller, ready: impl Fn(&Controller) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        controller.tick();
        if ready(controller) {
            return;
        }
        assert!(Instant::now() < deadline, "{}", controller.message);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn setup(root: &std::path::Path) -> (GatewayHost, Controller, Canvas, egui::Context) {
    let host = GatewayHost::start(root).unwrap();
    let GatewayResponse::Registered { session, client } = host
        .handle()
        .try_send(GatewayOperation::Register)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("registered")
    };
    let mut controller = Controller::new(host.handle(), session, client);
    controller.submit(
        Action::Create {
            document_id: "handles".into(),
            width: 20,
            height: 20,
        },
        TaskKind::Mutation {
            default_layer: true,
        },
    );
    spin(&mut controller, |state| {
        state.current_preview().is_some() && !state.mutation_pending()
    });
    controller.edit(vec![Command::WritePixels {
        layer: 1,
        rect: PixelRect {
            x: 8,
            y: 8,
            width: 2,
            height: 2,
        },
        rgba: vec![255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 7, 8, 9, 0],
    }]);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !state.mutation_pending()
    });
    controller.saved.push(controller.version().unwrap());
    let canvas = Canvas::default();
    let ctx = egui::Context::default();
    (host, controller, canvas, ctx)
}

fn frame(
    canvas: &mut Canvas,
    controller: &mut Controller,
    ctx: &egui::Context,
    mut events: Vec<Event>,
    free: bool,
    focused: bool,
) {
    canvas.apply_selection_update(controller);
    events.insert(
        0,
        Event::ModifiersChanged(egui::Modifiers {
            shift: free,
            ..Default::default()
        }),
    );
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            events,
            focused,
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                canvas.show(ui, controller, [9, 8, 7, 255], PixelTool::Rectangle)
            });
        },
    );
    output.textures_delta.clear();
}
fn point(canvas: &Canvas, ctx: &egui::Context, x: f32, y: f32) -> Pos2 {
    let dpi = ctx.pixels_per_point();
    let rect = canvas.view.canvas_rect(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0)),
        [20, 20],
        dpi,
    );
    rect.min + Vec2::new(x, y) * canvas.view.zoom as f32 / dpi
}
fn button(pos: Pos2, pressed: bool, free: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers {
            shift: free,
            ..Default::default()
        },
    }
}
fn select(canvas: &mut Canvas, controller: &mut Controller) {
    controller.selection_update = Some((
        controller.version().unwrap(),
        1,
        PixelRect {
            x: 8,
            y: 8,
            width: 2,
            height: 2,
        },
    ));
    canvas.apply_selection_update(controller);
}

#[test]
fn four_corner_drags_preview_without_mutation_then_commit_one_group_matching_preview() {
    for (from, to, expected) in [
        (
            (10.0, 10.0),
            (12.0, 12.0),
            PixelRect {
                x: 8,
                y: 8,
                width: 4,
                height: 4,
            },
        ),
        (
            (8.0, 10.0),
            (6.0, 12.0),
            PixelRect {
                x: 6,
                y: 8,
                width: 4,
                height: 4,
            },
        ),
        (
            (10.0, 8.0),
            (12.0, 6.0),
            PixelRect {
                x: 8,
                y: 6,
                width: 4,
                height: 4,
            },
        ),
        (
            (8.0, 8.0),
            (6.0, 6.0),
            PixelRect {
                x: 6,
                y: 6,
                width: 4,
                height: 4,
            },
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let (_host, mut controller, mut canvas, ctx) = setup(root.path());
        ctx.set_pixels_per_point(1.25);
        canvas.view.pan = Vec2::new(17.0, -9.0);
        select(&mut canvas, &mut controller);
        frame(&mut canvas, &mut controller, &ctx, vec![], false, true);
        let before = controller.current_preview().unwrap().clone();
        let from = point(&canvas, &ctx, from.0, from.1);
        let to = point(&canvas, &ctx, to.0, to.1);
        frame(
            &mut canvas,
            &mut controller,
            &ctx,
            vec![Event::PointerMoved(from), button(from, true, false)],
            false,
            true,
        );
        frame(
            &mut canvas,
            &mut controller,
            &ctx,
            vec![Event::PointerMoved(to)],
            false,
            true,
        );
        assert!(canvas.resizing());
        assert_eq!(
            canvas.resize_drag.as_ref().unwrap().request.destination,
            expected
        );
        spin(&mut controller, |state| {
            state.display_resize_preview().is_some()
        });
        let predicted = controller.display_resize_preview().unwrap().1.rgba.clone();
        assert_eq!(controller.version(), Some(before.version.clone()));
        assert!(!controller.has_unsaved());
        frame(&mut canvas, &mut controller, &ctx, vec![], false, true);
        assert!(canvas.painted_version().is_none());
        frame(
            &mut canvas,
            &mut controller,
            &ctx,
            vec![button(to, false, false)],
            false,
            true,
        );
        spin(&mut controller, |state| {
            state
                .current_preview()
                .is_some_and(|preview| preview.version.revision == 3)
                && !state.mutation_pending()
        });
        assert_eq!(controller.current_preview().unwrap().rgba, predicted);
        frame(&mut canvas, &mut controller, &ctx, vec![], false, true);
        assert_eq!(canvas.selection_rect(&controller), Some(expected));
        controller.history(false);
        spin(&mut controller, |state| {
            state
                .current_preview()
                .is_some_and(|preview| preview.version.revision == 4)
                && !state.mutation_pending()
        });
        assert_eq!(controller.current_preview().unwrap().rgba, before.rgba);
    }
}
