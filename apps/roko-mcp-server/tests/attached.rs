pub mod common;
use common::*;
use roko_bridge::{BridgeClient, protocol::Operation};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
};

struct Host {
    child: Child,
    descriptor: PathBuf,
    root: tempfile::TempDir,
}

impl Host {
    fn start() -> Self {
        let root = tempfile::tempdir().unwrap();
        let executable = PathBuf::from(env!("CARGO_BIN_EXE_roko-mcp-server"))
            .with_file_name(format!("roko-session-host{}", std::env::consts::EXE_SUFFIX));
        assert!(
            executable.is_file(),
            "build roko-session-host before running attached tests; cargo test --workspace builds both binaries"
        );
        let mut child = Command::new(executable)
            .arg("--root")
            .arg(root.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let descriptor = PathBuf::from(line.trim());
        assert!(descriptor.is_file());
        Self {
            child,
            descriptor,
            root,
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(mut input) = self.child.stdin.take() {
            let _ = input.write_all(b"\n");
        }
        let _ = self.child.wait();
    }
}

fn direct(client: &mut BridgeClient, value: Value) -> Value {
    let operation: Operation = serde_json::from_value(value).unwrap();
    client.execute(operation).unwrap().json
}

async fn resource(ai: &Client, uri: &str) -> Value {
    let response = ai
        .peer
        .read_resource(rmcp::model::ReadResourceRequestParams::new(uri))
        .await
        .unwrap();
    assert_eq!(response.ttl_ms, Some(0));
    assert_eq!(response.cache_scope, Some(rmcp::model::CacheScope::Private));
    assert_eq!(response.contents.len(), 1);
    let rmcp::model::ResourceContents::TextResourceContents {
        text,
        mime_type,
        uri: returned,
        ..
    } = &response.contents[0]
    else {
        panic!("expected JSON text resource");
    };
    assert_eq!(returned, uri);
    assert_eq!(mime_type.as_deref(), Some("application/json"));
    serde_json::from_str(text).unwrap()
}

#[tokio::test]
async fn attached_resources_track_shared_commits_without_consuming_mutation_ids_or_caching_snapshots()
 {
    let host = Host::start();
    let mut ai = Client::attach(&host.descriptor).await;
    let resources = ai.peer.list_all_resources().await.unwrap();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].uri, "roko://session/snapshot");
    let templates = ai.peer.list_all_resource_templates().await.unwrap();
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].uri_template, "roko://session/changes{?cursor}");
    let initial = resource(&ai, "roko://session/snapshot").await;
    assert_eq!(initial["session_id"], ai.session);
    assert_eq!(initial["cursor"], "0");
    assert_eq!(initial["documents"], json!([]));
    let target = ai.create().await;
    let mut ui = BridgeClient::connect(&host.descriptor).unwrap();
    let session = direct(&mut ui, json!({"op":"session","input":{}}));
    let request = json!({"op":"edit","input":{"session_id":ai.session,"client_id":session["client_id"],"request_id":"1",
        "action":{"op":"batch","target":target,"commands":[{"op":"create_layer","layer_id":"1","name":"shared"},solid("1",0,0,1,1,[255,0,0,255])]}}});
    let edited = direct(&mut ui, request.clone());
    assert_eq!(direct(&mut ui, request), edited);
    let snapshot = resource(&ai, "roko://session/snapshot").await;
    assert_eq!(snapshot["cursor"], "2");
    assert_eq!(snapshot["documents"][0]["version"], edited["version"]);
    let changes = resource(&ai, "roko://session/changes?cursor=0").await;
    assert_eq!(changes["cursor"], "2");
    assert_eq!(changes["changes"].as_array().unwrap().len(), 2);
    assert_eq!(changes["changes"][1]["document"], snapshot["documents"][0]);
    assert_eq!(
        resource(&ai, "roko://session/changes?cursor=2").await["changes"],
        json!([])
    );
    assert!(!snapshot.to_string().contains("rgba"));
    assert_eq!(
        ai.ok("roko_session", json!({})).await["next_request_id"],
        "2"
    );
    let close = ai.mutation(json!({"op":"close","target":edited["version"]}));
    ai.ok("roko_edit", close).await;
    let closed = resource(&ai, "roko://session/changes?cursor=2").await;
    assert_eq!(closed["changes"][0]["kind"], "closed");
    assert_eq!(
        resource(&ai, "roko://session/snapshot").await["documents"],
        json!([])
    );
    ai.stop().await;
}

#[tokio::test]
async fn resource_reads_reject_unknown_uris_and_invalid_cursors_and_headless_does_not_advertise_them()
 {
    let host = Host::start();
    let ai = Client::attach(&host.descriptor).await;
    for uri in [
        "roko://session/snapshot?extra=1",
        "roko://session/changes?cursor=00",
        "roko://session/changes?cursor=-1",
        "roko://session/changes?cursor=18446744073709551616",
        "roko://session/changes?cursor=0&extra=1",
        "roko://session/changes?cursor=1",
    ] {
        assert!(
            ai.peer
                .read_resource(rmcp::model::ReadResourceRequestParams::new(uri))
                .await
                .is_err(),
            "{uri}"
        );
    }
    ai.stop().await;
    let headless = Client::start().await;
    assert!(
        headless
            .peer
            .peer_info()
            .unwrap()
            .capabilities
            .resources
            .is_none()
    );
    assert!(
        headless
            .peer
            .read_resource(rmcp::model::ReadResourceRequestParams::new(
                "roko://session/snapshot"
            ))
            .await
            .is_err()
    );
    headless.stop().await;
}

#[tokio::test]
async fn resource_expired_cursor_exposes_resync_error_data_and_snapshot_recovers() {
    let host = Host::start();
    let mut ai = Client::attach(&host.descriptor).await;
    for _ in 0..129 {
        let target = ai.create().await;
        let input = ai.mutation(json!({"op":"close","target":target}));
        ai.ok("roko_edit", input).await;
    }
    let error = ai
        .peer
        .read_resource(rmcp::model::ReadResourceRequestParams::new(
            "roko://session/changes?cursor=0",
        ))
        .await
        .unwrap_err();
    let rmcp::service::ServiceError::McpError(error) = error else {
        panic!("expected domain error data");
    };
    assert_eq!(error.data.unwrap()["error"]["code"], "RESYNC_REQUIRED");
    let snapshot = resource(&ai, "roko://session/snapshot").await;
    assert_eq!(snapshot["cursor"], "258");
    assert_eq!(
        resource(&ai, "roko://session/changes?cursor=258").await["changes"],
        json!([])
    );
    ai.stop().await;
}

#[tokio::test]
async fn attached_sdk_sidecar_and_another_client_edit_one_owner_with_binary_preview_and_files() {
    let host = Host::start();
    let mut ai = Client::attach(&host.descriptor).await;
    assert!(ai.client_id.is_some());
    let mut ui = BridgeClient::connect(&host.descriptor).unwrap();
    let ui_session = direct(&mut ui, json!({"op":"session","input":{}}));
    assert_eq!(ui_session["session_id"], ai.session);
    assert_ne!(
        ui_session["client_id"],
        ai.client_id.as_ref().unwrap().as_str()
    );
    let tools = ai.peer.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 6);
    let initial = ai.create().await;
    let painted = ai
        .batch(
            initial.clone(),
            json!([
                {"op":"create_layer","layer_id":"1","name":"pixels"},
                solid("1",0,0,32,32,[255,0,0,255])
            ]),
        )
        .await;
    let documents = direct(
        &mut ui,
        json!({"op":"document","input":{"session_id":ai.session}}),
    );
    assert_eq!(documents["documents"][0]["version"], painted);
    let stale = ai.mutation(json!({"op":"undo","target":initial}));
    let failed = ai.call("roko_edit", stale).await;
    assert_eq!(
        failed.structured_content.unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let ui_request = json!({"op":"edit","input":{"session_id":ai.session,"client_id":ui_session["client_id"],"request_id":"1",
        "action":{"op":"batch","target":painted,"commands":[solid("1",0,0,1,1,[0,0,255,255])]}}});
    let edited = direct(&mut ui, ui_request.clone());
    assert_eq!(direct(&mut ui, ui_request), edited);
    let current = edited["version"].clone();
    assert_eq!(ai.inspect().await["documents"][0]["version"], current);
    let preview = ai.preview(current.clone());
    let job = ai.ok("roko_preview", preview).await["job"].clone();
    let observed = ai.poll(&job).await;
    let png = image(&observed);
    let (width, height, bytes) = decode(&png);
    assert_eq!((width, height), (32, 32));
    assert_eq!(&bytes[..4], &[0, 0, 255, 255]);
    assert_eq!(&bytes[4..8], &[255, 0, 0, 255]);
    let undo = ai.mutation(json!({"op":"undo","target":current}));
    let undone = ai.ok("roko_edit", undo.clone()).await;
    assert_eq!(ai.ok("roko_edit", undo).await, undone);
    let redo = ai.mutation(json!({"op":"redo","target":undone["version"]}));
    let redone = ai.ok("roko_edit", redo).await["version"].clone();
    let saved = ai
        .file(json!({"op":"save","target":redone,"path":"shared.roko"}))
        .await;
    assert_eq!(saved["status"], "succeeded");
    let exported = ai
        .file(json!({"op":"export","target":redone,"path":"shared.png"}))
        .await;
    assert_eq!(exported["status"], "succeeded");
    assert!(host.root.path().join("shared.roko").is_file());
    assert_eq!(
        decode(&std::fs::read(host.root.path().join("shared.png")).unwrap()).2,
        bytes
    );
    ai.stop().await;
}

#[tokio::test]
async fn attached_rejects_wrong_client_and_paths_and_never_falls_back_after_host_shutdown() {
    let host = Host::start();
    let mut ai = Client::attach(&host.descriptor).await;
    let mut input = ai.mutation(json!({"op":"create","document_id":"sprite","width":2,"height":1}));
    input.as_object_mut().unwrap().remove("client_id");
    assert_eq!(
        ai.call("roko_edit", input.clone())
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "WRONG_CLIENT"
    );
    input["client_id"] = "another-client".into();
    assert_eq!(
        ai.call("roko_edit", input.clone())
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "WRONG_CLIENT"
    );
    input["client_id"] = ai.client_id.clone().unwrap().into();
    let document = ai.ok("roko_edit", input).await["document"]["version"].clone();
    let traversal = ai.mutation(json!({"op":"save","target":document,"path":"../escape.roko"}));
    assert_eq!(
        ai.call("roko_file", traversal)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "PATH_DENIED"
    );
    let request =
        ai.mutation(json!({"op":"create","document_id":"after-close","width":1,"height":1}));
    drop(host);
    let result = ai.call("roko_edit", request.clone()).await;
    assert_eq!(
        result.structured_content.unwrap()["error"]["code"],
        "OUTCOME_UNKNOWN"
    );
    let retry = ai.call("roko_edit", request).await;
    assert_eq!(
        retry.structured_content.unwrap()["error"]["code"],
        "OWNER_UNAVAILABLE"
    );
    ai.stop().await;
}

#[tokio::test]
async fn attached_cancel_prevents_file_publication_and_open_replay_survives_source_removal() {
    let host = Host::start();
    let mut ai = Client::attach(&host.descriptor).await;
    let target = ai.create().await;
    let export = ai.mutation(json!({"op":"export","target":target,"path":"cancelled.png"}));
    let job = ai.ok("roko_file", export).await["job"].clone();
    let cancel = ai.job_mutation("cancel", &job);
    ai.ok("roko_job", cancel).await;
    assert_eq!(
        ai.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    assert!(!host.root.path().join("cancelled.png").exists());
    assert_eq!(
        ai.file(json!({"op":"save","target":target,"path":"saved.roko"}))
            .await["status"],
        "succeeded"
    );
    let close = ai.mutation(json!({"op":"close","target":target}));
    ai.ok("roko_edit", close).await;
    let open = ai.mutation(json!({"op":"open","path":"saved.roko"}));
    let started = ai.ok("roko_file", open.clone()).await;
    let opened = ai.poll(&started["job"]).await.structured_content.unwrap();
    assert_eq!(opened["status"], "succeeded");
    std::fs::remove_file(host.root.path().join("saved.roko")).unwrap();
    assert_eq!(ai.ok("roko_file", open).await, started);
    ai.stop().await;
}
