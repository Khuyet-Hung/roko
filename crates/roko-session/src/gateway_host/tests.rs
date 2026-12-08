use super::*;
use crate::{Action, Command, Rect, Version};

fn mailbox() -> (GatewayHandle, mpsc::Receiver<Message>) {
    let (sender, receiver) = mpsc::sync_channel(MAX_GATEWAY_QUEUED);
    (
        GatewayHandle {
            sender,
            budget: Arc::new(Mutex::new(Budget::default())),
            stopped: Arc::new(AtomicBool::new(false)),
        },
        receiver,
    )
}

#[test]
fn queue_count_limit_releases_on_dequeue_and_dropped_response_does_not_cancel() {
    let (handle, receiver) = mailbox();
    for _ in 0..MAX_GATEWAY_QUEUED {
        drop(handle.try_send(GatewayOperation::Documents).unwrap());
    }
    assert_eq!(
        handle
            .try_send(GatewayOperation::Register)
            .err()
            .unwrap()
            .code,
        "BUSY"
    );
    drop(receiver.recv().unwrap());
    assert!(handle.try_send(GatewayOperation::Documents).is_ok());
    drop(receiver);
    assert_eq!(handle.budget.lock().unwrap().count, 0);
    assert_eq!(handle.budget.lock().unwrap().bytes, 0);
    assert_eq!(
        handle
            .try_send(GatewayOperation::Documents)
            .err()
            .unwrap()
            .code,
        "OWNER_UNAVAILABLE"
    );
}

#[test]
fn byte_limit_rejects_before_admission_without_leaking_reservations() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let request = ClientRequest {
        session: gateway.session_id(),
        client,
        id: 1,
        action: Action::Edit {
            target: Version {
                document: crate::DocumentRef {
                    session: gateway.session_id(),
                    document_id: "doc".into(),
                    generation: 1,
                },
                revision: 0,
            },
            commands: vec![Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1024,
                    height: 1024,
                },
                rgba: vec![0; 16 * 1024 * 1024],
            }],
        },
    };
    let (handle, receiver) = mailbox();
    let pending = handle
        .try_send(GatewayOperation::Submit(request.clone()))
        .unwrap();
    assert_eq!(
        handle
            .try_send(GatewayOperation::Submit(request.clone()))
            .err()
            .unwrap()
            .code,
        "BUSY"
    );
    assert_eq!(handle.budget.lock().unwrap().count, 1);
    drop(receiver.recv().unwrap());
    assert!(pending.receive().is_err());
    assert!(handle.try_send(GatewayOperation::Submit(request)).is_ok());
}
