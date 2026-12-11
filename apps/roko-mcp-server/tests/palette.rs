mod common;
use common::{Client, decode, host::Host, image, solid};
use serde_json::{Value, json};

async fn snapshot(client: &Client, uri: &str) -> Value {
    let response = client
        .peer
        .read_resource(rmcp::model::ReadResourceRequestParams::new(uri))
        .await
        .unwrap();
    let rmcp::model::ResourceContents::TextResourceContents { text, .. } = &response.contents[0]
    else {
        panic!("resource")
    };
    serde_json::from_str(text).unwrap()
}

async fn workflow(client: &mut Client, root: &std::path::Path) {
    let tools = client.peer.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 6);
    assert!(
        serde_json::to_string(&tools)
            .unwrap()
            .contains("set_palette")
    );
    let target = client.create().await;
    let target = client
        .batch(
            target,
            json!([
                {"op":"create_layer","layer_id":"1","name":"raster"},
                solid("1",0,0,1,1,[255,0,0,255])
            ]),
        )
        .await;
    let before = preview(client, target.clone()).await;
    let mut expected = vec![0; 32 * 32 * 4];
    expected[..4].copy_from_slice(&[255, 0, 0, 255]);
    assert_eq!(decode(&before), (32, 32, expected));
    let default = client.inspect().await["documents"][0]["palette"].clone();
    assert_eq!(default.as_array().unwrap().len(), 8);
    let cursor = if client.client_id.is_some() {
        Some(snapshot(client, "roko://session/snapshot").await["cursor"].clone())
    } else {
        None
    };
    let colors = json!([[7, 8, 9, 0], [1, 2, 3, 128], [7, 8, 9, 0]]);
    let request = client.mutation(
        json!({"op":"batch","target":target,"commands":[{"op":"set_palette","colors":colors}]}),
    );
    let edited = client.ok("roko_edit", request.clone()).await;
    assert_eq!(edited["affected_layer_ids"], json!([]));
    assert_eq!(client.ok("roko_edit", request.clone()).await, edited);
    assert_eq!(client.inspect().await["documents"][0]["palette"], colors);
    let mut conflict = request;
    conflict["action"]["commands"][0]["colors"] = json!([]);
    assert_eq!(
        client
            .call("roko_edit", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    if let Some(cursor) = cursor {
        let changes = snapshot(
            client,
            &format!("roko://session/changes?cursor={}", cursor.as_str().unwrap()),
        )
        .await;
        assert_eq!(changes["changes"].as_array().unwrap().len(), 1);
        assert!(serde_json::to_string(&changes).unwrap().contains("palette"));
    }
    let stale = client.mutation(
        json!({"op":"batch","target":target,"commands":[{"op":"set_palette","colors":[]}]}),
    );
    assert_eq!(
        client
            .call("roko_edit", stale)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let current = edited["version"].clone();
    assert_eq!(preview(client, current.clone()).await, before);
    let invalid = client.mutation(json!({"op":"batch","target":current,"commands":[{"op":"set_palette","colors":[]},{"op":"write_pixels","layer_id":"99","rect":{"x":0,"y":0,"width":1,"height":1},"pixels":{"encoding":"solid","rgba":[0,0,0,0]}}]}));
    let failure = client.call("roko_edit", invalid).await;
    assert_eq!(failure.is_error, Some(true));
    assert_eq!(client.inspect().await["documents"][0]["palette"], colors);
    let undo = client.mutation(json!({"op":"undo","target":current}));
    let undone = client.ok("roko_edit", undo).await["version"].clone();
    assert_eq!(client.inspect().await["documents"][0]["palette"], default);
    let oversized = client.mutation(json!({"op":"batch","target":undone,"commands":[{"op":"set_palette","colors":vec![[0;4];257]}]}));
    assert_eq!(
        client
            .call("roko_edit", oversized)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "PAYLOAD_LIMIT"
    );
    assert_eq!(client.inspect().await["documents"][0]["can_redo"], true);
    let redo = client.mutation(json!({"op":"redo","target":undone}));
    let redone = client.ok("roko_edit", redo).await["version"].clone();
    assert_eq!(client.inspect().await["documents"][0]["palette"], colors);
    assert_eq!(
        client
            .file(json!({"op":"save","target":redone,"path":"palette.roko"}))
            .await["status"],
        "succeeded"
    );
    let bytes = std::fs::read(root.join("palette.roko")).unwrap();
    assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let metadata: Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
    assert_eq!(metadata["palette"], colors);
    assert_eq!(&bytes[16 + length..16 + length + 4], &[255, 0, 0, 255]);
    assert!(bytes[16 + length + 4..].iter().all(|byte| *byte == 0));
    let close = client.mutation(json!({"op":"close","target":redone}));
    client.ok("roko_edit", close).await;
    let reopened = client
        .file(json!({"op":"open","path":"palette.roko"}))
        .await;
    assert_eq!(reopened["output"]["document"]["palette"], colors);
    let version = reopened["output"]["document"]["version"].clone();
    let empty = client
        .batch(version, json!([{"op":"set_palette","colors":[]}]))
        .await;
    assert_eq!(client.inspect().await["documents"][0]["palette"], json!([]));
    let max = client
        .batch(
            empty,
            json!([{"op":"set_palette","colors":vec![[1,2,3,0];256]}]),
        )
        .await;
    assert_eq!(
        client.inspect().await["documents"][0]["palette"]
            .as_array()
            .unwrap()
            .len(),
        256
    );
    let malformed = client.mutation(
        json!({"op":"batch","target":max,"commands":[{"op":"set_palette","colors":[[1,2,3,256]]}]}),
    );
    let result = client
        .peer
        .call_tool(
            rmcp::model::CallToolRequestParams::new("roko_edit")
                .with_arguments(malformed.as_object().unwrap().clone()),
        )
        .await;
    assert!(result.is_err() || result.unwrap().is_error == Some(true));
    if std::env::var("ROKO_PALETTE_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/palette-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("palette.roko"), bytes).unwrap();
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

async fn preview(client: &mut Client, target: Value) -> Vec<u8> {
    let args = client.preview(target);
    let job = client.ok("roko_preview", args).await["job"].clone();
    let png = image(&client.poll(&job).await);
    let forget = client.job_mutation("forget", &job);
    client.ok("roko_job", forget).await;
    png
}

#[tokio::test]
async fn palette_over_headless_stdio() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}

#[tokio::test]
async fn palette_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    client.stop().await;
}
