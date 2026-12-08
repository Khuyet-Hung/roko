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
