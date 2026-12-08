use super::*;

fn tool_frame(
    ctx: &egui::Context,
    canvas: &mut Canvas,
    controller: &mut Controller,
    tool: PixelTool,
    events: Vec<egui::Event>,
) {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            events,
            focused: true,
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                canvas.show(ui, controller, [20, 30, 40, 128], tool)
            });
        },
    );
    output.textures_delta.clear();
}

fn click(
    ctx: &egui::Context,
    canvas: &mut Canvas,
    controller: &mut Controller,
    tool: PixelTool,
    pos: Pos2,
) {
    tool_frame(
        ctx,
        canvas,
        controller,
        tool,
        vec![egui::Event::PointerMoved(pos)],
    );
    tool_frame(
        ctx,
        canvas,
        controller,
        tool,
        vec![button(pos, true), button(pos, false)],
    );
}

#[test]
fn masked_tools_reject_outside_seed_keep_mask_and_clip_pencil_then_eraser() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut controller) = setup(root.path());
    let mut canvas = Canvas::default();
    canvas.start_selection(controller.version().unwrap(), 1, (1, 1));
    canvas.selection.as_mut().unwrap().end = (2, 1);
    canvas.selecting = false;
    let ctx = egui::Context::default();
    click(
        &ctx,
        &mut canvas,
        &mut controller,
        PixelTool::Fill,
        egui::pos2(282.0, 188.0),
    );
    assert!(!controller.mutation_pending());
    assert_eq!(controller.version().unwrap().revision, 1);
    click(
        &ctx,
        &mut canvas,
        &mut controller,
        PixelTool::Fill,
        egui::pos2(294.0, 200.0),
    );
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !state.mutation_pending()
    });
    let expected: Vec<u8> = (0..12)
        .flat_map(|index| {
            if (5..7).contains(&index) {
                [20, 30, 40, 128]
            } else {
                [0; 4]
            }
        })
        .collect();
    assert_eq!(&*controller.current_preview().unwrap().rgba, expected);
    canvas.sync_selection(&controller);
    assert!(canvas.selection_rect(&controller).is_some());
    let start = egui::pos2(294.0, 200.0);
    let outside = egui::pos2(318.0, 200.0);
    tool_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        PixelTool::Eraser,
        vec![egui::Event::PointerMoved(start)],
    );
    tool_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        PixelTool::Eraser,
        vec![button(start, true)],
    );
    tool_frame(
        &ctx,
        &mut canvas,
        &mut controller,
        PixelTool::Eraser,
        vec![egui::Event::PointerMoved(outside), button(outside, false)],
    );
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 3)
            && !state.mutation_pending()
    });
    assert_eq!(&*controller.current_preview().unwrap().rgba, [0; 48]);
    canvas.sync_selection(&controller);
    click(&ctx, &mut canvas, &mut controller, PixelTool::Pencil, start);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 4)
            && !state.mutation_pending()
    });
    let mut expected = vec![0; 48];
    expected[20..24].copy_from_slice(&[20, 30, 40, 128]);
    assert_eq!(&*controller.current_preview().unwrap().rgba, expected);
    canvas.deselect();
    click(
        &ctx,
        &mut canvas,
        &mut controller,
        PixelTool::Pencil,
        outside,
    );
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 5)
            && !state.mutation_pending()
    });
    expected[28..32].copy_from_slice(&[20, 30, 40, 128]);
    assert_eq!(&*controller.current_preview().unwrap().rgba, expected);
}
