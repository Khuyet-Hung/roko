pub mod common;
use common::*;
use rmcp::model::CallToolRequestParams;
use serde_json::{Value, json};

async fn error(client: &mut Client, tool: &'static str, input: Value, code: &str) -> Value {
    let result = client.call(tool, input).await;
    assert_eq!(result.is_error, Some(true));
    let output = result.structured_content.unwrap();
    assert_eq!(output["error"]["code"], code, "{output}");
    output
}

#[tokio::test]
async fn stale_revision_conflict_and_atomic_batch_failure_reach_client() {
    let mut client = Client::start().await;
    let original = client.create().await;
    let first = client
        .batch(
            original.clone(),
            json!([{"op":"create_layer","layer_id":"1","name":"Pixels"}]),
        )
        .await;
    let stale = client.mutation(json!({"op":"undo","target":original}));
    let result = error(&mut client, "roko_edit", stale, "STALE_REVISION").await;
    assert_eq!(
        result["error"]["details"],
        json!({"expected_revision":"0","current_revision":"1"})
    );
    let conflict = json!({"session_id":client.session,"request_id":"1","action":{"op":"create","document_id":"different","width":1,"height":1}});
    error(&mut client, "roko_edit", conflict, "REQUEST_CONFLICT").await;
    let invalid = client.mutation(json!({"op":"batch","target":first,"commands":[
        {"op":"create_layer","layer_id":"2","name":"Must roll back"},solid("2",32,0,1,1,[255,0,0,255])
    ]}));
    error(&mut client, "roko_edit", invalid, "INVALID_RECT").await;
    let info = client.inspect().await;
    assert_eq!(info["documents"][0]["version"], first);
    assert_eq!(info["documents"][0]["layers"].as_array().unwrap().len(), 1);
    client.stop().await;
}

#[tokio::test]
async fn schema_invalid_base64_and_size_limits_do_not_mutate_document() {
    let mut client = Client::start().await;
    let target = client.create().await;
    let params = CallToolRequestParams::new("roko_edit").with_arguments(json!({"session_id":client.session,"request_id":"2","unknown":true,"action":{"op":"undo","target":target}}).as_object().unwrap().clone());
    let rejected = client.peer.call_tool(params).await.unwrap();
    assert_eq!(rejected.is_error, Some(true), "{rejected:?}");
    assert!(
        rejected
            .content
            .iter()
            .filter_map(|content| content.as_text())
            .any(|text| text.text.contains("unknown field")),
        "{rejected:?}"
    );
    assert_eq!(
        client.ok("roko_session", json!({})).await["next_request_id"],
        "2"
    );
    let invalid = client.mutation(json!({"op":"batch","target":target,"commands":[
        {"op":"write_pixels","layer_id":"1","rect":{"x":0,"y":0,"width":1,"height":1},"pixels":{"encoding":"base64","data":"!!!!!!!!"}}
    ]}));
    error(&mut client, "roko_edit", invalid, "INVALID_BASE64").await;
    let too_large = client.mutation(
        json!({"op":"batch","target":target,"commands":[solid("1",0,0,1025,1025,[0,0,0,0])]}),
    );
    error(&mut client, "roko_edit", too_large, "PAYLOAD_LIMIT").await;
    let too_many = client.mutation(json!({"op":"batch","target":target,"commands":(0..129).map(|_|json!({"op":"create_layer","layer_id":"1","name":"x"})).collect::<Vec<_>>()}));
    error(&mut client, "roko_edit", too_many, "PAYLOAD_LIMIT").await;
    assert_eq!(client.inspect().await["documents"][0]["version"], target);
    client.stop().await;
}

#[tokio::test]
async fn expired_request_cannot_execute_again_via_transport() {
    let mut client = Client::start().await;
    let original =
        client.mutation(json!({"op":"create","document_id":"sprite","width":32,"height":32}));
    let target = client.ok("roko_edit", original.clone()).await["document"]["version"].clone();
    for _ in 0..130 {
        let args = client.mutation(json!({"op":"undo","target":target}));
        error(&mut client, "roko_edit", args, "EMPTY_HISTORY").await;
    }
    error(&mut client, "roko_edit", original, "REQUEST_EXPIRED").await;
    assert_eq!(
        client.inspect().await["documents"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    client.stop().await;
}

#[tokio::test]
async fn paths_stay_in_root_and_invalid_extensions_are_rejected() {
    let mut client = Client::start().await;
    let target = client.create().await;
    for path in [
        "../outside.png",
        "/outside.png",
        "C:\\outside.png",
        "NUL.png",
        "stream:secret.png",
    ] {
        let args = client.mutation(json!({"op":"export","target":target,"path":path}));
        error(&mut client, "roko_file", args, "PATH_DENIED").await;
    }
    let args = client.mutation(json!({"op":"export","target":target,"path":"wrong.roko"}));
    error(&mut client, "roko_file", args, "INVALID_EXTENSION").await;
    assert_eq!(std::fs::read_dir(client.root.path()).unwrap().count(), 0);
    client.stop().await;
}

#[tokio::test]
async fn cancel_prevents_publication_and_open_retry_survives_source_removal() {
    let mut client = Client::start().await;
    let target = client.create().await;
    let path = client.root.path().join("keep.png");
    std::fs::write(&path, b"original").unwrap();
    let args = client.mutation(json!({"op":"export","target":target,"path":"keep.png"}));
    let job = client.ok("roko_file", args).await["job"].clone();
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    client
        .file(json!({"op":"save","target":target,"path":"source.roko"}))
        .await;
    let close = client.mutation(json!({"op":"close","target":target}));
    client.ok("roko_edit", close).await;
    let open = client.mutation(json!({"op":"open","path":"source.roko"}));
    let started = client.ok("roko_file", open.clone()).await;
    assert_eq!(
        client
            .poll(&started["job"])
            .await
            .structured_content
            .unwrap()["status"],
        "succeeded"
    );
    std::fs::remove_file(client.root.path().join("source.roko")).unwrap();
    assert_eq!(client.ok("roko_file", open).await, started);
    client.stop().await;
}

#[tokio::test]
async fn oversized_stdio_line_is_rejected_and_connection_remains_usable() {
    let mut client = Client::start().await;
    let oversized = CallToolRequestParams::new("roko_session").with_arguments(
        json!({"padding":"x".repeat(roko_mcp::MAX_INPUT_LINE_BYTES+1)})
            .as_object()
            .unwrap()
            .clone(),
    );
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        client.peer.call_tool(oversized),
    )
    .await
    .unwrap();
    assert!(result.is_err());
    assert!(
        client.inspect().await["documents"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    client.create().await;
    client.stop().await;
}
