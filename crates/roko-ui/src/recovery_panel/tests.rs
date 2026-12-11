use roko_session::{GatewayHost, GatewayOperation, GatewayResponse};
use std::time::{Duration, Instant};

#[test]
fn recovered_document_stays_unsaved_until_explicit_save() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("snapshot.roko"),
        include_bytes!("../../../../tests/fixtures/projects/v4.roko"),
    )
    .unwrap();
    let owner = GatewayHost::start(root.path()).unwrap();
    let GatewayResponse::Registered { session, client } = owner
        .handle()
        .try_send(GatewayOperation::Register)
        .unwrap()
        .receive()
        .unwrap()
    else {
        panic!("register")
    };
    let mut controller = crate::controller::Controller::new(owner.handle(), session, client);
    controller.recovery_open_pending = true;
    controller.file("open", "snapshot.roko".into());
    let deadline = Instant::now() + Duration::from_secs(5);
    while controller.current().is_none() {
        controller.tick();
        assert!(Instant::now() < deadline, "{}", controller.message);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(controller.has_unsaved());
    assert!(!controller.recovery_open_pending);
    controller.file("save", "recovered.roko".into());
    while controller.has_unsaved() {
        controller.tick();
        assert!(Instant::now() < deadline, "{}", controller.message);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(root.path().join("recovered.roko").exists());
}
