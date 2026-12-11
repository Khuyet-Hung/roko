mod common;
use common::{Client, decode, host::Host, image, solid};
use serde_json::{Value, json};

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

async fn preview(client: &mut Client, target: Value, frame: &str) -> Vec<u8> {
    let mut request = client.preview(target.clone());
    request["frame_id"] = json!(frame);
    let job = client.ok("roko_preview", request).await["job"].clone();
    let result = client.poll(&job).await;
    let metadata = result.structured_content.as_ref().unwrap();
    assert_eq!(metadata["output"]["frame_id"], frame);
    assert_eq!(metadata["output"]["version"], target);
    let png = image(&result);
    let forget = client.job_mutation("forget", &job);
    client.ok("roko_job", forget).await;
    png
}

fn expected(frame: u32) -> Vec<u8> {
    let mut rgba = vec![0; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let color = if frame == 3 {
                if (12..20).contains(&x) && (12..20).contains(&y) {
                    [0, 0, 255, 255]
                } else {
                    [0; 4]
                }
            } else if (2..10).contains(&x) && (2..10).contains(&y) {
                if x >= 6 && y >= 6 {
                    if frame == 1 {
                        [255, 188, 188, 255]
                    } else {
                        [188, 255, 188, 255]
                    }
                } else if frame == 1 {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                }
            } else {
                [0; 4]
            };
            let offset = (y * 32 + x) * 4;
            rgba[offset..offset + 4].copy_from_slice(&color);
        }
    }
    rgba
}

async fn workflow(client: &mut Client, root: &std::path::Path) {
    let tools = client.peer.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 6);
    let schema = serde_json::to_string(&tools).unwrap();
    for name in [
        "frame_id",
        "create_frame",
        "write_cel_pixels",
        "set_frame_duration",
        "delete_frame",
    ] {
        assert!(schema.contains(name));
    }
    let target = client.create().await;
    let target = client.batch(target,json!([
        {"op":"create_layer","layer_id":"1","name":"pixels"},
        {"op":"create_layer","layer_id":"2","name":"highlight"},
        solid("1",2,2,8,8,[255,0,0,255]),
        solid("1",0,0,1,1,[7,8,9,0]),
        solid("2",6,6,4,4,[255,255,255,128]),
        {"op":"create_frame","frame_id":"2","after_frame_id":"1","source_frame_id":"1","duration_ms":250},
        {"op":"create_frame","frame_id":"3","after_frame_id":"2","source_frame_id":null,"duration_ms":75},
        {"op":"create_frame","frame_id":"4","after_frame_id":"3","source_frame_id":"1","duration_ms":100},
        {"op":"delete_frame","frame_id":"4"}
    ])).await;
    let cursor = if client.client_id.is_some() {
        Some(resource(client, "roko://session/snapshot").await["cursor"].clone())
    } else {
        None
    };
    let mut fill = client.mutation(json!({"op":"fill","target":target,"layer_id":"1","x":2,"y":2,"rgba":[0,255,0,255],"region":{"x":2,"y":2,"width":8,"height":8}}));
    fill["frame_id"] = json!("2");
    let started = client.ok("roko_edit", fill.clone()).await;
    assert_eq!(client.ok("roko_edit", fill.clone()).await, started);
    let output = client
        .poll(&started["job"])
        .await
        .structured_content
        .unwrap();
    assert_eq!(output["output"]["changed_pixels"], 64);
    let current = output["output"]["version"].clone();
    assert_eq!(client.ok("roko_edit", fill.clone()).await, started);
    let mut conflict = fill;
    conflict["frame_id"] = json!("1");
    assert_eq!(
        client
            .call("roko_edit", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    if let Some(cursor) = cursor {
        let changes = resource(
            client,
            &format!("roko://session/changes?cursor={}", cursor.as_str().unwrap()),
        )
        .await;
        assert_eq!(changes["changes"].as_array().unwrap().len(), 1);
    }
    let current = client.batch(current,json!([
        {"op":"write_cel_pixels","frame_id":"3","layer_id":"1","rect":{"x":12,"y":12,"width":8,"height":8},"pixels":{"encoding":"solid","rgba":[0,0,255,255]}},
        {"op":"set_frame_duration","frame_id":"3","duration_ms":50}
    ])).await;
    let info = client.inspect().await["documents"][0].clone();
    assert_eq!(info["last_frame_id"], "4");
    assert_eq!(
        info["frames"],
        json!([{"frame_id":"1","duration_ms":100},{"frame_id":"2","duration_ms":250},{"frame_id":"3","duration_ms":50}])
    );
    let mut pngs = vec![];
    for frame in 1..=3 {
        let png = preview(client, current.clone(), &frame.to_string()).await;
        assert_eq!(decode(&png), (32, 32, expected(frame)));
        pngs.push(png);
    }
    assert_eq!(
        client
            .file(json!({"op":"save","target":current,"path":"animation.roko"}))
            .await["status"],
        "succeeded"
    );
    let bytes = std::fs::read(root.join("animation.roko")).unwrap();
    assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let metadata: Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
    assert_eq!(metadata["animation"]["last_frame_id"], 4);
    let raster = &bytes[16 + length..];
    assert_eq!(raster.len(), 3 * 2 * 4096);
    assert_eq!(&raster[..4], &[7, 8, 9, 0]);
    assert_eq!(&raster[8192..8196], &[7, 8, 9, 0]);
    assert_eq!(&raster[16384..16388], &[0; 4]);
    let mut export = client.mutation(json!({"op":"export","target":current,"path":"frame2.png"}));
    export["frame_id"] = json!("2");
    let export_job = client.ok("roko_file", export).await["job"].clone();
    assert_eq!(
        client.poll(&export_job).await.structured_content.unwrap()["status"],
        "succeeded"
    );
    assert_eq!(std::fs::read(root.join("frame2.png")).unwrap(), pngs[1]);
    let mut denied =
        client.mutation(json!({"op":"export","target":current,"path":"../escape.png"}));
    denied["frame_id"] = json!("2");
    assert_eq!(
        client
            .call("roko_file", denied)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "PATH_DENIED"
    );
    let invalid = client.mutation(json!({"op":"batch","target":current,"commands":[{"op":"set_frame_duration","frame_id":"2","duration_ms":777},{"op":"delete_frame","frame_id":"99"}]}));
    assert_eq!(
        client
            .call("roko_edit", invalid)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "MISSING_FRAME"
    );
    assert_eq!(client.inspect().await["documents"][0], info);
    let deleted = client
        .batch(
            current.clone(),
            json!([{"op":"delete_frame","frame_id":"2"}]),
        )
        .await;
    let mut missing = client.preview(deleted.clone());
    missing["frame_id"] = json!("2");
    assert_eq!(
        client
            .call("roko_preview", missing)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "MISSING_FRAME"
    );
    let undo = client.mutation(json!({"op":"undo","target":deleted}));
    let restored = client.ok("roko_edit", undo).await["version"].clone();
    assert_eq!(preview(client, restored.clone(), "2").await, pngs[1]);
    let redo = client.mutation(json!({"op":"redo","target":restored}));
    let deleted = client.ok("roko_edit", redo).await["version"].clone();
    let undo = client.mutation(json!({"op":"undo","target":deleted}));
    let restored = client.ok("roko_edit", undo).await["version"].clone();
    let mut stale = client.mutation(
        json!({"op":"fill","target":current,"layer_id":"1","x":12,"y":12,"rgba":[0,0,0,255]}),
    );
    stale["frame_id"] = json!("3");
    assert_eq!(
        client
            .call("roko_edit", stale)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let mut pending = client.mutation(
        json!({"op":"fill","target":restored,"layer_id":"1","x":12,"y":12,"rgba":[0,0,0,255]}),
    );
    pending["frame_id"] = json!("3");
    let job = client.ok("roko_edit", pending).await["job"].clone();
    let changed = client
        .batch(
            restored,
            json!([{"op":"set_frame_duration","frame_id":"1","duration_ms":101}]),
        )
        .await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "STALE_REVISION"
    );
    let mut cancel = client.mutation(
        json!({"op":"fill","target":changed,"layer_id":"1","x":12,"y":12,"rgba":[0,0,0,255]}),
    );
    cancel["frame_id"] = json!("3");
    let job = client.ok("roko_edit", cancel).await["job"].clone();
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    let close = client.mutation(json!({"op":"close","target":changed}));
    client.ok("roko_edit", close).await;
    let opened = client
        .file(json!({"op":"open","path":"animation.roko"}))
        .await;
    assert_eq!(opened["output"]["document"]["frames"], info["frames"]);
    let version = opened["output"]["document"]["version"].clone();
    assert_eq!(preview(client, version.clone(), "2").await, pngs[1]);
    let version = client
        .batch(
            version,
            json!([{"op":"delete_frame","frame_id":"2"},{"op":"delete_frame","frame_id":"3"}]),
        )
        .await;
    let invalid = client.mutation(
        json!({"op":"batch","target":version,"commands":[{"op":"delete_frame","frame_id":"1"}]}),
    );
    assert_eq!(
        client
            .call("roko_edit", invalid)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "LAST_FRAME"
    );
    if std::env::var("ROKO_ANIMATION_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/animation-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("animation.roko"), bytes).unwrap();
        for (index, png) in pngs.into_iter().enumerate() {
            std::fs::write(output.join(format!("frame{}.png", index + 1)), png).unwrap();
        }
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn animation_over_headless_stdio() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}

#[tokio::test]
async fn animation_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    client.stop().await;
}
