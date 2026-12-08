use super::*;
use crate::{Command, DocumentRef, Rect, Version};

#[test]
fn byte_eviction_preserves_client_high_water_and_never_reexecutes_old_requests() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let request = ClientRequest {
        session: gateway.session_id(),
        client,
        id: 1,
        action: Action::Edit {
            target: Version {
                document: DocumentRef {
                    session: gateway.session_id(),
                    document_id: "missing".into(),
                    generation: 1,
                },
                revision: 0,
            },
            commands: vec![Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![0; 16 * 1024 * 1024],
            }],
        },
    };
    assert_eq!(
        gateway.execute(request.clone()).unwrap_err().session_error,
        Some(crate::Error::UnknownDocument)
    );
    let mut second = request.clone();
    second.id = 2;
    gateway.execute(second).unwrap_err();
    assert_eq!(gateway.entries.len(), 1);
    assert!(gateway.bytes <= crate::MAX_CACHE_BYTES);
    assert_eq!(
        gateway.execute(request).unwrap_err().session_error,
        Some(crate::Error::RequestExpired(1))
    );
}

#[test]
fn exhausted_client_counter_never_wraps_and_retained_final_request_can_replay() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    let request = ClientRequest {
        session: gateway.session_id(),
        client,
        id: u64::MAX,
        action: Action::Create {
            document_id: "doc".into(),
            width: 1,
            height: 1,
        },
    };
    let result = gateway.execute(request.clone()).unwrap();
    assert_eq!(
        gateway.next_request_id(client).unwrap_err().session_error,
        Some(crate::Error::CounterExhausted)
    );
    assert_eq!(gateway.execute(request).unwrap(), result);
    assert_eq!(gateway.session.next_request_id(), Some(2));
}

#[test]
fn exhausted_internal_namespace_rejects_without_consuming_client_id() {
    let root = tempfile::tempdir().unwrap();
    let mut gateway = Gateway::new(root.path()).unwrap();
    let client = gateway.register_client().unwrap();
    gateway
        .session
        .execute(Request {
            session: gateway.session_id(),
            id: u64::MAX,
            action: Action::Create {
                document_id: "existing".into(),
                width: 1,
                height: 1,
            },
        })
        .unwrap();
    let error = gateway
        .execute(ClientRequest {
            session: gateway.session_id(),
            client,
            id: 1,
            action: Action::Create {
                document_id: "new".into(),
                width: 1,
                height: 1,
            },
        })
        .unwrap_err();
    assert_eq!(error.code, "COUNTER_EXHAUSTED");
    assert_eq!(gateway.next_request_id(client).unwrap(), 1);
    assert_eq!(gateway.documents().len(), 1);
}
