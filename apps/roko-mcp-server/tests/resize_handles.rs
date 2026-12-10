pub mod common;
use common::{host::Host, *};
use serde_json::{Value, json};

fn action(op: &str, target: Value) -> Value {
    json!({"op":op,"target":target,"layer_id":"2","region":{"x":1,"y":1,"width":2,"height":1},"destination":{"x":0,"y":0,"width":4,"height":2}})
}
async fn snapshot(client: &Client) -> Value {
    let result = client
        .peer
        .read_resource(rmcp::model::ReadResourceRequestParams::new(
            "roko://session/snapshot",
        ))
        .await
        .unwrap();
    let rmcp::model::ResourceContents::TextResourceContents { text, .. } = &result.contents[0]
    else {
        panic!("resource")
    };
    serde_json::from_str(text).unwrap()
}
async fn start(client: &mut Client, action: Value) -> Value {
    let request = client.mutation(action);
    client.ok("roko_edit", request).await["job"].clone()
}
async fn workflow(client: &mut Client, root: &std::path::Path) {
    let schema = client.peer.list_all_tools().await.unwrap();
    assert_eq!(schema.len(), 6);
    assert!(
        serde_json::to_string(&schema)
            .unwrap()
            .contains("preview_resize")
    );
    let request =
        client.mutation(json!({"op":"create","document_id":"handles","width":4,"height":3}));
    let created = client.ok("roko_edit", request).await["document"]["version"].clone();
    let before=client.batch(created,json!([
        {"op":"create_layer","layer_id":"1","name":"under"},solid("1",0,0,4,3,[20,40,60,255]),
        {"op":"create_layer","layer_id":"2","name":"selected"},solid("2",1,1,1,1,[255,0,0,128]),solid("2",2,1,1,1,[7,8,9,0]),
        {"op":"create_layer","layer_id":"3","name":"over"},solid("3",0,0,1,1,[0,255,0,128])
    ])).await;
    let original_preview = client.preview(before.clone());
    let original_job = client.ok("roko_preview", original_preview).await["job"].clone();
    let original = image(&client.poll(&original_job).await);
    let cursor = if client.client_id.is_some() {
        Some(snapshot(client).await["cursor"].clone())
    } else {
        None
    };
    let request = client.mutation(action("preview_resize", before.clone()));
    let started = client.ok("roko_edit", request.clone()).await;
    assert_eq!(client.ok("roko_edit", request.clone()).await, started);
    let predicted = client.poll(&started["job"]).await;
    let data = predicted.structured_content.as_ref().unwrap();
    assert_eq!(data["output"]["kind"], "resize_preview");
    assert_eq!(data["output"]["version"], before);
    assert_eq!(client.inspect().await["documents"][0]["version"], before);
    if let Some(cursor) = &cursor {
        assert_eq!(&snapshot(client).await["cursor"], cursor);
    }
    let predicted_png = image(&predicted);
    let mut conflict = request;
    conflict["action"]["destination"]["x"] = json!(1);
    assert_eq!(
        client
            .call("roko_edit", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    let job = start(client, action("resize_to", before.clone())).await;
    let committed = client.poll(&job).await.structured_content.unwrap();
    let version = committed["output"]["version"].clone();
    assert_eq!(committed["output"]["kind"], "resized");
    assert_eq!(version["revision"], "2");
    let request = client.preview(version.clone());
    let job = client.ok("roko_preview", request).await["job"].clone();
    assert_eq!(image(&client.poll(&job).await), predicted_png);
    if let Some(cursor) = cursor {
        assert_eq!(
            snapshot(client).await["cursor"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap(),
            cursor.as_str().unwrap().parse::<u64>().unwrap() + 1
        );
    }
    client
        .file(json!({"op":"save","target":version,"path":"handles.roko"}))
        .await;
    let raw = std::fs::read(root.join("handles.roko")).unwrap();
    let selected = &raw[raw.len() - 96..raw.len() - 48];
    let expected: Vec<u8> = [0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 2, 2]
        .into_iter()
        .flat_map(|i| [[255, 0, 0, 128], [7, 8, 9, 0], [0; 4]][i])
        .collect();
    assert_eq!(selected, expected);
    let request = client.mutation(json!({"op":"undo","target":version}));
    let undone = client.ok("roko_edit", request).await["version"].clone();
    let request = client.preview(undone.clone());
    let job = client.ok("roko_preview", request).await["job"].clone();
    assert_eq!(image(&client.poll(&job).await), original);
    let job = start(client, action("preview_resize", undone.clone())).await;
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    let job = start(client, action("preview_resize", undone.clone())).await;
    let current = client
        .batch(undone, json!([solid("1", 3, 2, 1, 1, [50, 60, 70, 255])]))
        .await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "STALE_REVISION"
    );
    for op in ["resize_to", "preview_resize"] {
        let mut invalid = action(op, current.clone());
        invalid["destination"]["x"] = json!(4294967295u32);
        let job = start(client, invalid).await;
        assert_eq!(
            client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
            "INVALID_RECT"
        );
    }
    assert_eq!(client.inspect().await["documents"][0]["version"], current);
    if std::env::var("ROKO_HANDLE_EVIDENCE").as_deref() == Ok("1") {
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/handle-evidence")
            .join(if client.client_id.is_some() {
                "attached"
            } else {
                "headless"
            });
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("predicted.png"), predicted_png).unwrap();
        std::fs::write(output.join("original.png"), original).unwrap();
        std::fs::write(output.join("handles.roko"), raw).unwrap();
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn handles_preview_and_commit_over_headless_stdio() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}
#[tokio::test]
async fn handles_preview_and_commit_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    client.stop().await;
}
