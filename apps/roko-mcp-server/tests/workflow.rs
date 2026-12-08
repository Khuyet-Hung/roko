pub mod common;
use base64::{Engine, engine::general_purpose::STANDARD};
use common::*;
use serde_json::json;

#[tokio::test]
async fn actual_sdk_client_discovers_edits_observes_undoes_and_exports_via_stdio() {
    let mut client = Client::start().await;
    let tools = client.peer.list_all_tools().await.unwrap();
    let mut names = tools
        .iter()
        .map(|tool| tool.name.as_ref())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(
        names,
        [
            "roko_document",
            "roko_edit",
            "roko_file",
            "roko_job",
            "roko_preview",
            "roko_session"
        ]
    );
    for tool in &tools {
        assert_eq!(tool.input_schema.get("type").unwrap(), "object");
    }
    let initial = client.create().await;
    let before = client.inspect().await;
    assert_eq!(before["documents"][0]["layers"], json!([]));
    let request = client.mutation(json!({"op":"batch","target":initial,"commands":[
        {"op":"create_layer","layer_id":"1","name":"Sprite"},
        solid("1",4,4,24,24,[30,90,160,255]),
        {"op":"write_pixels","layer_id":"1","rect":{"x":0,"y":0,"width":1,"height":1},"pixels":{"encoding":"base64","data":STANDARD.encode([255,0,0,255])}}
    ]}));
    let edited = client.ok("roko_edit", request.clone()).await;
    assert_eq!(edited["affected_layer_ids"], json!(["1"]));
    assert_eq!(client.ok("roko_edit", request).await, edited);
    let first = edited["version"].clone();
    assert_eq!(first["revision"], "1");
    let args = client.preview(first.clone());
    let job = client.ok("roko_preview", args).await["job"].clone();
    let preview = client.poll(&job).await;
    assert_eq!(
        preview.structured_content.as_ref().unwrap()["output"]["version"],
        first
    );
    let preview_png = image(&preview);
    let (width, height, pixels) = decode(&preview_png);
    assert_eq!((width, height), (32, 32));
    assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
    assert_eq!(
        &pixels[(4 * 32 + 4) * 4..(4 * 32 + 5) * 4],
        &[30, 90, 160, 255]
    );
    assert_eq!(&pixels[(31 * 32 + 31) * 4..], &[0, 0, 0, 0]);
    let changed = client
        .batch(first, json!([solid("1", 4, 4, 24, 24, [30, 190, 90, 255])]))
        .await;
    let undo = client.mutation(json!({"op":"undo","target":changed}));
    let undone = client.ok("roko_edit", undo.clone()).await;
    assert_eq!(client.ok("roko_edit", undo).await, undone);
    let version = undone["version"].clone();
    assert_eq!(version["revision"], "3");
    let args = client.preview(version.clone());
    let job = client.ok("roko_preview", args).await["job"].clone();
    assert_eq!(image(&client.poll(&job).await), preview_png);
    let saved = client
        .file(json!({"op":"save","target":version,"path":"sprite.roko"}))
        .await;
    assert_eq!(saved["status"], "succeeded");
    let exported = client
        .file(json!({"op":"export","target":version,"path":"sprite.png"}))
        .await;
    assert_eq!(exported["status"], "succeeded");
    assert_eq!(exported["output"]["version"], version);
    assert_eq!(
        std::fs::read(client.root.path().join("sprite.png")).unwrap(),
        preview_png
    );
    let close = client.mutation(json!({"op":"close","target":version}));
    client.ok("roko_edit", close).await;
    let reopened = client.file(json!({"op":"open","path":"sprite.roko"})).await;
    let reopened = reopened["output"]["document"]["version"].clone();
    assert_ne!(reopened["generation"], version["generation"]);
    let result = client
        .file(json!({"op":"export","target":reopened,"path":"reopened.png"}))
        .await;
    assert_eq!(result["status"], "succeeded");
    assert_eq!(
        std::fs::read(client.root.path().join("reopened.png")).unwrap(),
        preview_png
    );
    if std::env::var("ROKO_MCP_EVIDENCE").as_deref() == Ok("1") {
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
            .join(".local/mcp-evidence");
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("preview.png"), &preview_png).unwrap();
        std::fs::copy(
            client.root.path().join("sprite.roko"),
            output.join("sprite.roko"),
        )
        .unwrap();
        std::fs::copy(
            client.root.path().join("sprite.png"),
            output.join("sprite.png"),
        )
        .unwrap();
        let peer = client.peer.peer_info().unwrap();
        let evidence = json!({"client":"rmcp 3.12.1 SDK client","transport":"stdio subprocess","protocol":peer.protocol_version.to_string(),"tools":names,"calls":client.transcript});
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&evidence).unwrap(),
        )
        .unwrap();
    }
    client.stop().await;
}
