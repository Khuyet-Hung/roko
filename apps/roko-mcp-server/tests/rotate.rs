pub mod common;
use common::{host::Host, *};
use serde_json::{Value, json};

fn color(index: u8) -> [u8; 4] {
    if index == 12 {
        return [0; 4];
    }
    [
        index * 15,
        255 - index * 10,
        index * 7,
        if index.is_multiple_of(3) { 0 } else { 128 },
    ]
}
fn expected(order: [usize; 12]) -> Vec<u8> {
    order
        .into_iter()
        .flat_map(|index| {
            let value = color(index as u8);
            if value[3] == 0 { [0; 4] } else { value }
        })
        .collect()
}
fn action(target: Value, direction: &str) -> Value {
    json!({"op":"rotate","target":target,"layer_id":"1","region":{"x":1,"y":0,"width":3,"height":2},"direction":direction})
}
async fn preview(client: &mut Client, target: Value) -> Vec<u8> {
    let args = client.preview(target);
    let job = client.ok("roko_preview", args).await["job"].clone();
    image(&client.poll(&job).await)
}
async fn resource(client: &Client, uri: &str) -> Value {
    let result = client
        .peer
        .read_resource(rmcp::model::ReadResourceRequestParams::new(uri))
        .await
        .unwrap();
    let rmcp::model::ResourceContents::TextResourceContents { text, .. } = &result.contents[0]
    else {
        panic!("resource")
    };
    serde_json::from_str(text).unwrap()
}
async fn rotate(client: &mut Client, target: Value, direction: &str) -> Value {
    let request = client.mutation(action(target, direction));
    let job = client.ok("roko_edit", request).await["job"].clone();
    let result = client.poll(&job).await.structured_content.unwrap();
    assert_eq!(result["status"], "succeeded");
    result["output"].clone()
}

async fn workflow(client: &mut Client, root: &std::path::Path) {
    let schema = client.peer.list_all_tools().await.unwrap();
    assert_eq!(schema.len(), 6);
    assert!(serde_json::to_string(&schema).unwrap().contains("rotate"));
    let create =
        client.mutation(json!({"op":"create","document_id":"rotate","width":4,"height":3}));
    let target = client.ok("roko_edit", create).await["document"]["version"].clone();
    let mut commands = vec![json!({"op":"create_layer","layer_id":"1","name":"asymmetric"})];
    for index in 0..12u8 {
        commands.push(solid(
            "1",
            u32::from(index % 4),
            u32::from(index / 4),
            1,
            1,
            color(index),
        ));
    }
    let before = client.batch(target, Value::Array(commands)).await;
    let cursor = if client.client_id.is_some() {
        Some(
            resource(client, "roko://session/snapshot").await["cursor"]
                .as_str()
                .unwrap()
                .to_owned(),
        )
    } else {
        None
    };
    let request = client.mutation(action(before.clone(), "clockwise"));
    let started = client.ok("roko_edit", request.clone()).await;
    assert_eq!(client.ok("roko_edit", request.clone()).await, started);
    assert_eq!(client.inspect().await["documents"][0]["version"], before);
    let mut conflict = request.clone();
    conflict["action"]["direction"] = json!("counterclockwise");
    assert_eq!(
        client
            .call("roko_edit", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    let result = client
        .poll(&started["job"])
        .await
        .structured_content
        .unwrap();
    assert_eq!(result["output"]["kind"], "rotated");
    assert_eq!(result["output"]["direction"], "clockwise");
    assert_eq!(result["output"]["changed_pixels"], 8);
    assert_eq!(
        result["output"]["region"],
        json!({"x":1,"y":0,"width":3,"height":2})
    );
    assert_eq!(
        result["output"]["destination"],
        json!({"x":1,"y":0,"width":2,"height":3})
    );
    let clockwise = result["output"]["version"].clone();
    let png_h = preview(client, clockwise.clone()).await;
    assert_eq!(
        decode(&png_h),
        (4, 3, expected([0, 5, 1, 12, 4, 6, 2, 12, 8, 7, 3, 11]))
    );
    assert_eq!(
        client
            .poll(&started["job"])
            .await
            .structured_content
            .unwrap(),
        result
    );
    assert_eq!(client.ok("roko_edit", request).await, started);
    if let Some(cursor) = cursor {
        assert_eq!(
            resource(client, &format!("roko://session/changes?cursor={cursor}")).await["changes"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    let undo = client.mutation(json!({"op":"undo","target":clockwise}));
    let undone = client.ok("roko_edit", undo).await["version"].clone();
    assert_eq!(
        decode(&preview(client, undone.clone()).await).2,
        expected([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])
    );
    let counterclockwise = rotate(client, undone, "counterclockwise").await;
    assert_eq!(counterclockwise["changed_pixels"], 7);
    let png_v = preview(client, counterclockwise["version"].clone()).await;
    assert_eq!(
        decode(&png_v),
        (4, 3, expected([0, 3, 7, 12, 4, 2, 6, 12, 8, 1, 5, 11]))
    );
    let undo = client.mutation(json!({"op":"undo","target":counterclockwise["version"]}));
    let undone = client.ok("roko_edit", undo).await["version"].clone();
    let noop_cursor = if client.client_id.is_some() {
        Some(resource(client, "roko://session/snapshot").await["cursor"].clone())
    } else {
        None
    };
    let noop=client.mutation(json!({"op":"rotate","target":undone,"layer_id":"1","region":{"x":0,"y":0,"width":1,"height":1},"direction":"clockwise"}));
    let job = client.ok("roko_edit", noop).await["job"].clone();
    let output = client.poll(&job).await.structured_content.unwrap();
    assert_eq!(output["output"]["changed_pixels"], 0);
    assert_eq!(output["output"]["version"], undone);
    if let Some(noop_cursor) = noop_cursor {
        assert_eq!(
            resource(client, "roko://session/snapshot").await["cursor"],
            noop_cursor
        );
    }
    assert_eq!(client.inspect().await["documents"][0]["can_redo"], true);
    let redo = client.mutation(json!({"op":"redo","target":undone}));
    let redone = client.ok("roko_edit", redo).await["version"].clone();
    assert_eq!(preview(client, redone.clone()).await, png_v);
    assert_eq!(
        client
            .file(json!({"op":"save","target":redone,"path":"rotate.roko"}))
            .await["status"],
        "succeeded"
    );
    let raw = std::fs::read(root.join("rotate.roko")).unwrap();
    let permutation = [0, 3, 7, 12, 4, 2, 6, 12, 8, 1, 5, 11];
    let expected_raw: Vec<u8> = permutation.into_iter().flat_map(color).collect();
    assert_eq!(&raw[raw.len() - 48..], expected_raw);
    assert_eq!(
        client
            .file(json!({"op":"export","target":redone,"path":"rotate.png"}))
            .await["status"],
        "succeeded"
    );
    assert_eq!(std::fs::read(root.join("rotate.png")).unwrap(), png_v);
    let stale = client.mutation(action(before, "clockwise"));
    assert_eq!(
        client
            .call("roko_edit", stale)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let cancelled = client.mutation(action(redone.clone(), "clockwise"));
    let job = client.ok("roko_edit", cancelled).await["job"].clone();
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    let pending = client.mutation(action(redone.clone(), "clockwise"));
    let job = client.ok("roko_edit", pending).await["job"].clone();
    let current = client
        .batch(redone, json!([solid("1", 0, 0, 1, 1, [255, 0, 0, 255])]))
        .await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "STALE_REVISION"
    );
    let invalid=client.mutation(json!({"op":"rotate","target":current,"layer_id":"1","region":{"x":4294967295u32,"y":0,"width":2,"height":1},"direction":"clockwise"}));
    let job = client.ok("roko_edit", invalid).await["job"].clone();
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "INVALID_RECT"
    );
    let invalid=client.mutation(json!({"op":"rotate","target":current,"layer_id":"2","region":{"x":0,"y":0,"width":1,"height":1},"direction":"counterclockwise"}));
    let job = client.ok("roko_edit", invalid).await["job"].clone();
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "MISSING_LAYER"
    );
    let invalid = client.mutation(json!({"op":"rotate","target":current,"layer_id":"1","region":{"x":3,"y":0,"width":1,"height":2},"direction":"clockwise"}));
    let job = client.ok("roko_edit", invalid).await["job"].clone();
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "INVALID_RECT"
    );
    assert_eq!(client.inspect().await["documents"][0]["version"], current);
    let mut invalid = action(current.clone(), "diagonal");
    invalid["region"]["width"] = json!(3);
    let invalid = client.mutation(invalid);
    let response = client
        .peer
        .call_tool(
            rmcp::model::CallToolRequestParams::new("roko_edit")
                .with_arguments(invalid.as_object().unwrap().clone()),
        )
        .await;
    assert!(response.is_err() || response.unwrap().is_error == Some(true));
    let close = client.mutation(json!({"op":"close","target":current}));
    client.ok("roko_edit", close).await;
    let opened = client.file(json!({"op":"open","path":"rotate.roko"})).await;
    assert_eq!(
        preview(client, opened["output"]["document"]["version"].clone()).await,
        png_v
    );
    if std::env::var("ROKO_ROTATE_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/rotate-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("clockwise.png"), png_h).unwrap();
        std::fs::write(output.join("counterclockwise.png"), png_v).unwrap();
        std::fs::copy(root.join("rotate.roko"), output.join("rotate.roko")).unwrap();
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn rotate_over_headless_stdio() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}
#[tokio::test]
async fn rotate_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    client.stop().await;
}
