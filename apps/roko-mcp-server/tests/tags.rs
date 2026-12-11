mod common;
use common::host::Host;
use common::{Client, decode, solid};
use serde_json::json;

async fn workflow(client: &mut Client, root: &std::path::Path) {
    let tools = client.peer.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 6);
    let schema = serde_json::to_string(&tools).unwrap();
    for name in [
        "create_tag",
        "update_tag",
        "delete_tag",
        "start_frame_id",
        "end_frame_id",
    ] {
        assert!(schema.contains(name));
    }
    let session = client.ok("roko_session", json!({})).await;
    assert_eq!(session["limits"]["max_tags"], 64);
    assert_eq!(session["limits"]["max_tag_name_bytes"], 128);
    let target = client.create().await;
    let target=client.batch(target,json!([
        {"op":"create_layer","layer_id":"1","name":"pixels"},solid("1",2,2,8,8,[255,0,0,255]),
        {"op":"create_frame","frame_id":"4","after_frame_id":"1","source_frame_id":null,"duration_ms":250},
        {"op":"create_frame","frame_id":"9","after_frame_id":"4","source_frame_id":null,"duration_ms":50},
        {"op":"write_cel_pixels","frame_id":"4","layer_id":"1","rect":{"x":12,"y":2,"width":8,"height":8},"pixels":{"encoding":"solid","rgba":[0,255,0,255]}},
        {"op":"write_cel_pixels","frame_id":"9","layer_id":"1","rect":{"x":12,"y":12,"width":8,"height":8},"pixels":{"encoding":"solid","rgba":[0,0,255,255]}}
    ])).await;
    let create=client.mutation(json!({"op":"batch","target":target,"commands":[{"op":"create_tag","tag_id":"3","name":"walk","start_frame_id":"4","end_frame_id":"9"}]}));
    let created = client.ok("roko_edit", create.clone()).await;
    assert_eq!(created["affected_tag_ids"], json!(["3"]));
    assert_eq!(client.ok("roko_edit", create.clone()).await, created);
    let current = created["version"].clone();
    let before = client.inspect().await["documents"][0].clone();
    assert_eq!(
        before["tags"],
        json!([{"tag_id":"3","name":"walk","start_frame_id":"4","end_frame_id":"9"}])
    );
    assert_eq!(before["last_tag_id"], "3");
    let mut conflict = create;
    conflict["action"]["commands"][0]["name"] = json!("changed");
    assert_eq!(
        client
            .call("roko_edit", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    for (commands, code) in [
        (
            json!([{"op":"create_tag","tag_id":"4","name":"walk","start_frame_id":"1","end_frame_id":"1"}]),
            "DUPLICATE_TAG_NAME",
        ),
        (
            json!([{"op":"update_tag","tag_id":"3","name":"walk","start_frame_id":"9","end_frame_id":"4"}]),
            "INVALID_TAG_RANGE",
        ),
        (
            json!([{"op":"delete_frame","frame_id":"4"}]),
            "TAG_FRAME_IN_USE",
        ),
        (
            json!([{"op":"update_tag","tag_id":"3","name":"changed","start_frame_id":"1","end_frame_id":"9"},{"op":"delete_tag","tag_id":"99"}]),
            "MISSING_TAG",
        ),
        (
            json!([{"op":"create_tag","tag_id":"03","name":"bad","start_frame_id":"4","end_frame_id":"9"}]),
            "INVALID_ID",
        ),
    ] {
        let args = client.mutation(json!({"op":"batch","target":current,"commands":commands}));
        assert_eq!(
            client
                .call("roko_edit", args)
                .await
                .structured_content
                .unwrap()["error"]["code"],
            code
        );
        assert_eq!(client.inspect().await["documents"][0], before);
    }
    let stale = client.mutation(
        json!({"op":"batch","target":target,"commands":[{"op":"delete_tag","tag_id":"3"}]}),
    );
    assert_eq!(
        client
            .call("roko_edit", stale)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let updated=client.batch(current,json!([{"op":"update_tag","tag_id":"3","name":"đi bộ","start_frame_id":"1","end_frame_id":"9"}])).await;
    let args = client.mutation(json!({"op":"undo","target":updated}));
    let restored = client.ok("roko_edit", args).await["version"].clone();
    assert_eq!(
        client.inspect().await["documents"][0]["tags"],
        before["tags"]
    );
    let args = client.mutation(json!({"op":"redo","target":restored}));
    let updated = client.ok("roko_edit", args).await["version"].clone();
    let deleted = client
        .batch(updated, json!([{"op":"delete_tag","tag_id":"3"}]))
        .await;
    let reused=client.mutation(json!({"op":"batch","target":deleted,"commands":[{"op":"create_tag","tag_id":"3","name":"reused","start_frame_id":"1","end_frame_id":"9"}]}));
    assert_eq!(
        client
            .call("roko_edit", reused)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "INVALID_TAG_ID"
    );
    let current=client.batch(deleted,json!([{"op":"create_tag","tag_id":"5","name":"walk","start_frame_id":"4","end_frame_id":"9"},{"op":"create_tag","tag_id":"6","name":"all","start_frame_id":"1","end_frame_id":"9"}])).await;
    let mut pngs = vec![];
    for (frame, left, top, color) in [
        (1, 2, 2, [255, 0, 0, 255]),
        (4, 12, 2, [0, 255, 0, 255]),
        (9, 12, 12, [0, 0, 255, 255]),
    ] {
        let mut args = client.preview(current.clone());
        args["frame_id"] = json!(frame.to_string());
        let result = client.call("roko_preview", args).await;
        let job = result.structured_content.unwrap()["job"].clone();
        let output = client.poll(&job).await;
        let png = common::image(&output);
        let forget = client.job_mutation("forget", &job);
        client.ok("roko_job", forget).await;
        let mut expected = vec![0; 4096];
        for y in top..top + 8 {
            for x in left..left + 8 {
                expected[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4].copy_from_slice(&color);
            }
        }
        assert_eq!(decode(&png), (32, 32, expected));
        pngs.push(png);
    }
    client
        .file(json!({"op":"save","target":current,"path":"tags.roko"}))
        .await;
    let saved = std::fs::read(root.join("tags.roko")).unwrap();
    assert_eq!(&saved[8..12], &4u32.to_le_bytes());
    let args = client.mutation(json!({"op":"close","target":current}));
    client.ok("roko_edit", args).await;
    let opened = client.file(json!({"op":"open","path":"tags.roko"})).await;
    assert_eq!(opened["output"]["document"]["last_tag_id"], "6");
    assert_eq!(
        opened["output"]["document"]["tags"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    if std::env::var("ROKO_TAG_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/tags-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("tags.roko"), saved).unwrap();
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
async fn tags_over_headless_stdio() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}

#[tokio::test]
async fn tags_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    client.stop().await;
}
