use super::*;
#[test]
fn shift_changes_axes_and_escape_focus_and_stale_gestures_cannot_commit_or_republish_preview() {
    for mode in ["escape", "focus", "stale"] {
        let root = tempfile::tempdir().unwrap();
        let (_host, mut controller, mut canvas, ctx) = setup(root.path());
        select(&mut canvas, &mut controller);
        frame(&mut canvas, &mut controller, &ctx, vec![], false, true);
        let from = point(&canvas, &ctx, 10.0, 10.0);
        let to = point(&canvas, &ctx, 12.0, 11.0);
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
            true,
            true,
        );
        assert_eq!(
            canvas.resize_drag.as_ref().unwrap().request.destination,
            PixelRect {
                x: 8,
                y: 8,
                width: 4,
                height: 3
            }
        );
        controller.tick();
        if mode == "escape" {
            frame(
                &mut canvas,
                &mut controller,
                &ctx,
                vec![Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                false,
                true,
            );
        } else if mode == "focus" {
            frame(&mut canvas, &mut controller, &ctx, vec![], false, false);
        } else {
            controller.edit(vec![Command::WritePixels {
                layer: 1,
                rect: PixelRect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![1, 2, 3, 255],
            }]);
            spin(&mut controller, |state| {
                state
                    .current_preview()
                    .is_some_and(|preview| preview.version.revision == 3)
                    && !state.mutation_pending()
            });
            frame(&mut canvas, &mut controller, &ctx, vec![], false, true);
        }
        assert!(!canvas.resizing());
        frame(
            &mut canvas,
            &mut controller,
            &ctx,
            vec![button(to, false, false)],
            false,
            true,
        );
        for _ in 0..30 {
            controller.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(controller.display_resize_preview().is_none());
        assert_eq!(
            controller.version().unwrap().revision,
            if mode == "stale" { 3 } else { 2 }
        );
    }
}

#[test]
fn moving_keeps_latest_finished_preview_but_a_new_gesture_never_reuses_old_results() {
    let root = tempfile::tempdir().unwrap();
    let (_host, mut controller, mut canvas, ctx) = setup(root.path());
    select(&mut canvas, &mut controller);
    frame(&mut canvas, &mut controller, &ctx, vec![], false, true);
    let from = point(&canvas, &ctx, 10.0, 10.0);
    let to = point(&canvas, &ctx, 12.0, 12.0);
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
    spin(&mut controller, |state| {
        state.display_resize_preview().is_some()
    });
    let old = controller.display_resize_preview().unwrap().0.clone();
    let moved = point(&canvas, &ctx, 14.0, 14.0);
    frame(
        &mut canvas,
        &mut controller,
        &ctx,
        vec![Event::PointerMoved(moved)],
        false,
        true,
    );
    assert_eq!(controller.display_resize_preview().unwrap().0, &old);
    spin(&mut controller, |state| {
        state
            .display_resize_preview()
            .is_some_and(|(key, _)| key.destination.width == 6)
    });
    canvas.cancel();
    frame(
        &mut canvas,
        &mut controller,
        &ctx,
        vec![button(moved, false, false)],
        false,
        true,
    );
    assert!(controller.display_resize_preview().is_none());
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
    let epoch = canvas.resize_drag.as_ref().unwrap().request.epoch;
    assert!(epoch > old.epoch);
    assert!(controller.display_resize_preview().is_none());
    spin(&mut controller, |state| {
        state
            .display_resize_preview()
            .is_some_and(|(key, _)| key.epoch == epoch)
    });
    assert_eq!(controller.version().unwrap().revision, 2);
    assert!(!controller.has_unsaved());
}
