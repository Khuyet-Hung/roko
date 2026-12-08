use super::*;
use roko_session::FlipAxis;

#[test]
fn flip_jobs_update_preview_dirty_state_and_preserve_redo_for_no_op() {
    let root = tempfile::tempdir().unwrap();
    let host = GatewayHost::start(root.path()).unwrap();
    let (session, client) = register(&host.handle());
    let mut controller = Controller::new(host.handle(), session, client);
    create(&mut controller);
    controller.edit(vec![pixel([255, 0, 0, 255])]);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 2)
            && !state.mutation_pending()
    });
    controller.saved.push(controller.version().unwrap());
    let rect = Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    controller.flip(rect, FlipAxis::Horizontal);
    assert!(controller.mutation_pending());
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 3)
            && !state.mutation_pending()
    });
    assert_eq!(
        &*controller.current_preview().unwrap().rgba,
        [0, 0, 0, 0, 255, 0, 0, 255]
    );
    assert!(controller.has_unsaved());
    controller.history(false);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 4)
            && !state.mutation_pending()
    });
    controller.saved.push(controller.version().unwrap());
    controller.flip(rect, FlipAxis::Vertical);
    spin(&mut controller, |state| {
        !state.mutation_pending() && state.message.contains("Flip complete: 0")
    });
    assert!(!controller.has_unsaved());
    assert!(controller.current().unwrap().can_redo);
    controller.history(true);
    spin(&mut controller, |state| {
        state
            .current_preview()
            .is_some_and(|preview| preview.version.revision == 5)
            && !state.mutation_pending()
    });
    assert_eq!(
        &*controller.current_preview().unwrap().rgba,
        [0, 0, 0, 0, 255, 0, 0, 255]
    );
}
