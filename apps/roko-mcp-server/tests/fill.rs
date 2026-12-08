pub mod common;
#[path = "fill/mask.rs"]
mod mask;
use common::*;
use serde_json::{Value, json};

use common::host::Host;
fn action(target: Value, rgba: Value) -> Value {
    json!({"op":"fill","target":target,"layer_id":"1","x":5,"y":5,"rgba":rgba})
}

fn expected(filled: bool) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..32 {
        for x in 0..32 {
            let color = if (4..28).contains(&x) && (4..28).contains(&y) {
                if x == 4 || x == 27 || y == 4 || y == 27 {
                    [20, 30, 40, 255]
                } else if filled && (x, y) != (10, 10) {
                    [200, 90, 30, 128]
                } else {
                    [0; 4]
                }
            } else {
                [0; 4]
            };
            pixels.extend_from_slice(&color);
        }
    }
    pixels
}

async fn preview(client: &mut Client, target: Value) -> Vec<u8> {
    let args = client.preview(target);
    let job = client.ok("roko_preview", args).await["job"].clone();
    image(&client.poll(&job).await)
}

async fn workflow(client: &mut Client, root: &std::path::Path) {
    let tools = client.peer.list_all_tools().await.unwrap();
    let schema = serde_json::to_string(
        &tools
            .iter()
            .find(|tool| tool.name == "roko_edit")
            .unwrap()
            .input_schema,
    )
    .unwrap();
    assert!(schema.contains("fill"));
    let created = client.create().await;
    let initial = client
        .batch(
            created,
            json!([
                {"op":"create_layer","layer_id":"1","name":"fill"},
                solid("1",4,4,24,24,[20,30,40,255]),
                solid("1",5,5,22,22,[0;4]),
                solid("1",10,10,1,1,[7,8,9,0])
            ]),
        )
        .await;
    let request = client.mutation(action(initial.clone(), json!([200, 90, 30, 128])));
    let started = client.ok("roko_edit", request.clone()).await;
    assert_eq!(client.ok("roko_edit", request.clone()).await, started);
    assert_eq!(client.inspect().await["documents"][0]["version"], initial);
    let mut conflict = request.clone();
    conflict["action"]["x"] = 6.into();
    let conflict = client.call("roko_edit", conflict).await;
    assert_eq!(
        conflict.structured_content.unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    let result = client
        .poll(&started["job"])
        .await
        .structured_content
        .unwrap();
    assert_eq!(result["status"], "succeeded");
    assert_eq!(result["output"]["kind"], "filled");
    assert_eq!(result["output"]["changed_pixels"], 483);
    assert_eq!(result["output"]["layer_id"], "1");
    let filled = result["output"]["version"].clone();
    assert_eq!(filled["revision"], "2");
    assert_eq!(
        client
            .poll(&started["job"])
            .await
            .structured_content
            .unwrap(),
        result
    );
    assert_eq!(client.ok("roko_edit", request.clone()).await, started);
    let png = preview(client, filled.clone()).await;
    assert_eq!(decode(&png), (32, 32, expected(true)));
    let undo = client.mutation(json!({"op":"undo","target":filled}));
    let undone = client.ok("roko_edit", undo).await["version"].clone();
    assert_eq!(
        decode(&preview(client, undone.clone()).await).2,
        expected(false)
    );
    let redo = client.mutation(json!({"op":"redo","target":undone}));
    let redone = client.ok("roko_edit", redo).await["version"].clone();
    assert_eq!(preview(client, redone.clone()).await, png);
    let noop = client.mutation(action(redone.clone(), json!([200, 90, 30, 128])));
    let job = client.ok("roko_edit", noop).await["job"].clone();
    let noop = client.poll(&job).await.structured_content.unwrap();
    assert_eq!(noop["output"]["changed_pixels"], 0);
    assert_eq!(noop["output"]["version"], redone);
    let save = client
        .file(json!({"op":"save","target":redone,"path":"fill.roko"}))
        .await;
    assert_eq!(save["status"], "succeeded");
    let export = client
        .file(json!({"op":"export","target":redone,"path":"fill.png"}))
        .await;
    assert_eq!(export["status"], "succeeded");
    assert_eq!(std::fs::read(root.join("fill.png")).unwrap(), png);
    let stale = client.mutation(action(initial, json!([1, 2, 3, 255])));
    assert_eq!(
        client
            .call("roko_edit", stale)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let pending = client.mutation(action(redone.clone(), json!([1, 2, 3, 255])));
    let job = client.ok("roko_edit", pending).await["job"].clone();
    let current = client
        .batch(redone, json!([solid("1", 0, 0, 1, 1, [0, 255, 0, 255])]))
        .await;
    let failed = client.poll(&job).await.structured_content.unwrap();
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["output"]["error"]["code"], "STALE_REVISION");
    assert_eq!(client.inspect().await["documents"][0]["version"], current);
    let pending = client.mutation(action(current.clone(), json!([1, 2, 3, 255])));
    let job = client.ok("roko_edit", pending).await["job"].clone();
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    let forget = client.job_mutation("forget", &job);
    client.ok("roko_job", forget).await;
    let bad_seed = client.mutation(
        json!({"op":"fill","target":current,"layer_id":"1","x":32,"y":0,"rgba":[0,0,0,0]}),
    );
    let job = client.ok("roko_edit", bad_seed).await["job"].clone();
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "INVALID_RECT"
    );
    let bad_layer = client.mutation(
        json!({"op":"fill","target":current,"layer_id":"2","x":0,"y":0,"rgba":[0,0,0,0]}),
    );
    let job = client.ok("roko_edit", bad_layer).await["job"].clone();
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "MISSING_LAYER"
    );
    for invalid_color in [json!([0, 0, 0]), json!([256, 0, 0, 0])] {
        let invalid = client.mutation(action(current.clone(), invalid_color));
        let params = rmcp::model::CallToolRequestParams::new("roko_edit")
            .with_arguments(invalid.as_object().unwrap().clone());
        let response = client.peer.call_tool(params).await;
        assert!(response.is_err() || response.unwrap().is_error == Some(true));
    }
    assert_eq!(client.inspect().await["documents"][0]["version"], current);
    let close = client.mutation(json!({"op":"close","target":current}));
    client.ok("roko_edit", close).await;
    let opened = client.file(json!({"op":"open","path":"fill.roko"})).await;
    let restored = opened["output"]["document"]["version"].clone();
    assert_eq!(preview(client, restored).await, png);
    if std::env::var("ROKO_FILL_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/fill-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("fill.png"), png).unwrap();
        std::fs::copy(root.join("fill.roko"), output.join("fill.roko")).unwrap();
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn exact_fill_over_headless_stdio_commits_pixels_and_reports_failures() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}

#[tokio::test]
async fn exact_fill_over_attached_stdio_and_authenticated_ipc_uses_the_owner() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    assert_eq!(
        client.inspect().await["documents"][0]["version"]["revision"],
        "4"
    );
    client.stop().await;
}
