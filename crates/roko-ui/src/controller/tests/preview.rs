use super::*;

#[test]
fn invalidated_background_preview_resyncs_after_edit_close_and_reopen_without_replaying_edits() {
    for transition in ["edit", "close", "reopen"] {
        let root = tempfile::tempdir().unwrap();
        let host = GatewayHost::start(root.path()).unwrap();
        let handle = host.handle();
        let (session, ui) = register(&handle);
        let (_, ai) = register(&handle);
        let mut controller = Controller::new(handle.clone(), session, ui);
        create(&mut controller);
        let stale = controller.version().unwrap();
        let action = if transition == "edit" {
            Action::Edit {
                target: stale.clone(),
                commands: vec![pixel([0, 0, 255, 255])],
            }
        } else {
            Action::Close {
                target: stale.clone(),
            }
        };
        handle
            .try_send(GatewayOperation::Submit(ClientRequest {
                session,
                client: ai,
                id: 1,
                action,
            }))
            .unwrap()
            .receive()
            .unwrap();
        if transition == "reopen" {
            handle
                .try_send(GatewayOperation::Submit(ClientRequest {
                    session,
                    client: ai,
                    id: 2,
                    action: Action::Create {
                        document_id: "ui".into(),
                        width: 2,
                        height: 1,
                    },
                }))
                .unwrap()
                .receive()
                .unwrap();
        }
        let id = controller.next_id.unwrap();
        controller.next_id = id.checked_add(1);
        let rejected = handle
            .try_send(GatewayOperation::Submit(ClientRequest {
                session,
                client: ui,
                id,
                action: Action::Preview {
                    target: stale.clone(),
                },
            }))
            .unwrap()
            .receive();
        let code = match transition {
            "edit" => "STALE_REVISION",
            "close" => "UNKNOWN_DOCUMENT",
            _ => "STALE_DOCUMENT",
        };
        assert_eq!(rejected.as_ref().unwrap_err().code, code);
        controller.message = "Previous file result".into();
        controller.complete(TaskKind::StartPreview, rejected);
        assert_eq!(controller.message, "Previous file result");
        assert!(controller.refresh);
        assert!(!controller.fatal);
        spin(&mut controller, |state| match transition {
            "close" => state.documents.is_empty() && state.active.is_none(),
            "edit" => state
                .current_preview()
                .is_some_and(|preview| preview.version.revision == 2),
            _ => state.current_preview().is_some_and(|preview| {
                preview.version.document.generation == 2 && preview.version.revision == 0
            }),
        });
        assert_eq!(controller.message, "Previous file result");
        if transition == "edit" {
            assert_eq!(
                &controller.current_preview().unwrap().rgba[..4],
                &[0, 0, 255, 255]
            );
        } else if transition == "reopen" {
            assert!(
                controller
                    .current_preview()
                    .unwrap()
                    .rgba
                    .iter()
                    .all(|byte| *byte == 0)
            );
        } else {
            let id = controller.next_id.unwrap();
            controller.next_id = id.checked_add(1);
            let rejected = handle
                .try_send(GatewayOperation::Submit(ClientRequest {
                    session,
                    client: ui,
                    id,
                    action: Action::Edit {
                        target: stale,
                        commands: vec![pixel([255, 0, 0, 255])],
                    },
                }))
                .unwrap()
                .receive();
            assert_eq!(rejected.as_ref().unwrap_err().code, "UNKNOWN_DOCUMENT");
            controller.complete(
                TaskKind::Mutation {
                    default_layer: false,
                },
                rejected,
            );
            assert!(controller.message.contains("UNKNOWN_DOCUMENT"));
        }
    }
}
