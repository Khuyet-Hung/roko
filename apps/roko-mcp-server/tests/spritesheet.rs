mod common;
use common::host::Host;
use common::{Client, decode, image, solid};
use serde_json::{Value, json};

fn expected_frame(frame: usize) -> Vec<u8> {
    let mut rgba = vec![0; 4096];
    for y in 0..32 {
        for x in 0..32 {
            let color = match frame {
                0 if (2..10).contains(&x) && (2..10).contains(&y) => {
                    if x >= 6 && y >= 6 {
                        [255, 188, 188, 255]
                    } else {
                        [255, 0, 0, 255]
                    }
                }
                1 if (12..20).contains(&x) && (2..10).contains(&y) => [0, 255, 0, 128],
                2 if (12..20).contains(&x) && (12..20).contains(&y) => [0, 0, 255, 255],
                _ => [0; 4],
            };
            rgba[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4].copy_from_slice(&color);
        }
    }
    rgba
}

fn verify_bundle(path: &std::path::Path, columns: usize) -> (Vec<u8>, Value) {
    let png = std::fs::read(path.join("sheet.png")).unwrap();
    let (width, height, rgba) = decode(&png);
    let rows = 3usize.div_ceil(columns);
    assert_eq!((width, height), (columns as u32 * 32, rows as u32 * 32));
    let mut expected = vec![0; columns * rows * 4096];
    for frame in 0..3 {
        let source = expected_frame(frame);
        for row in 0..32 {
            let start = ((frame / columns * 32 + row) * columns * 32 + frame % columns * 32) * 4;
            expected[start..start + 128].copy_from_slice(&source[row * 128..row * 128 + 128]);
        }
    }
    assert_eq!(rgba, expected);
    let metadata: Value =
        serde_json::from_slice(&std::fs::read(path.join("sheet.json")).unwrap()).unwrap();
    assert_eq!(metadata["schema"], "roko.spritesheet");
    assert_eq!(metadata["version"], 1);
    assert_eq!(metadata["frames"].as_array().unwrap().len(), 3);
    for (index, id, duration) in [(0, "1", 100), (1, "4", 250), (2, "9", 50)] {
        assert_eq!(metadata["frames"][index]["frame_id"], id);
        assert_eq!(metadata["frames"][index]["duration_ms"], duration);
        assert_eq!(metadata["frames"][index]["rect"]["x"], index % columns * 32);
        assert_eq!(metadata["frames"][index]["rect"]["y"], index / columns * 32);
    }
    assert_eq!(metadata["tags"][0]["from"], 1);
    assert_eq!(metadata["tags"][0]["to"], 2);
    assert_eq!(metadata["tags"][0]["tag_id"], "5");
    assert_eq!(metadata["tags"][0]["name"], "walk");
    assert_eq!(std::fs::read_dir(path).unwrap().count(), 2);
    (png, metadata)
}

async fn workflow(client: &mut Client, root: &std::path::Path) {
    let tools = client.peer.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 6);
    let schema = serde_json::to_string(&tools).unwrap();
    assert!(schema.contains("export_spritesheet"));
    assert!(schema.contains("columns"));
    let session = client.ok("roko_session", json!({})).await;
    assert_eq!(session["limits"]["max_sheet_dimension"], 8192);
    assert_eq!(session["limits"]["max_sheet_bytes"], 67108864);
    let original = client.create().await;
    let target=client.batch(original.clone(),json!([
        {"op":"create_layer","layer_id":"1","name":"pixels"},{"op":"create_layer","layer_id":"2","name":"light"},
        solid("1",2,2,8,8,[255,0,0,255]),solid("1",0,0,1,1,[7,8,9,0]),solid("2",6,6,4,4,[255,255,255,128]),
        {"op":"create_frame","frame_id":"4","after_frame_id":"1","source_frame_id":null,"duration_ms":250},
        {"op":"create_frame","frame_id":"9","after_frame_id":"4","source_frame_id":null,"duration_ms":50},
        {"op":"write_cel_pixels","frame_id":"4","layer_id":"1","rect":{"x":12,"y":2,"width":8,"height":8},"pixels":{"encoding":"solid","rgba":[0,255,0,128]}},
        {"op":"write_cel_pixels","frame_id":"9","layer_id":"1","rect":{"x":12,"y":12,"width":8,"height":8},"pixels":{"encoding":"solid","rgba":[0,0,255,255]}},
        {"op":"create_tag","tag_id":"5","name":"walk","start_frame_id":"4","end_frame_id":"9"}
    ])).await;
    let before = client.inspect().await["documents"][0].clone();
    for (index, frame) in ["1", "4", "9"].into_iter().enumerate() {
        let mut args = client.preview(target.clone());
        args["frame_id"] = json!(frame);
        let job = client.ok("roko_preview", args).await["job"].clone();
        let png = image(&client.poll(&job).await);
        assert_eq!(decode(&png), (32, 32, expected_frame(index)));
        let forget = client.job_mutation("forget", &job);
        client.ok("roko_job", forget).await;
    }
    client
        .file(json!({"op":"save","target":target,"path":"source.roko"}))
        .await;
    let args = client
        .mutation(json!({"op":"export_spritesheet","target":target,"path":"auto.spritesheet"}));
    let started = client.ok("roko_file", args.clone()).await;
    assert!(!root.join("auto.spritesheet").exists());
    let output = client
        .poll(&started["job"])
        .await
        .structured_content
        .unwrap();
    assert_eq!(output["status"], "succeeded");
    assert_eq!(output["output"]["kind"], "spritesheet");
    assert_eq!(output["output"]["version"], target);
    assert_eq!(output["output"]["frame_count"], 3);
    let (png, metadata) = verify_bundle(&root.join("auto.spritesheet"), 2);
    assert_eq!(metadata["source"]["revision"], "1");
    assert_eq!(client.ok("roko_file", args.clone()).await, started);
    let mut conflict = args;
    conflict["action"]["columns"] = json!(1);
    assert_eq!(
        client
            .call("roko_file", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    let repeated = client
        .file(json!({"op":"export_spritesheet","target":target,"path":"auto.spritesheet"}))
        .await;
    assert_eq!(repeated["status"], "failed");
    assert_eq!(repeated["output"]["error"]["code"], "DESTINATION_EXISTS");
    assert_eq!(
        std::fs::read(root.join("auto.spritesheet/sheet.png")).unwrap(),
        png
    );
    for (path, columns, expected) in [
        ("../escape.spritesheet", 0, "PATH_DENIED"),
        ("wrong.png", 0, "INVALID_EXTENSION"),
        ("columns.spritesheet", 4, "INVALID_SPRITESHEET"),
    ] {
        let args = client.mutation(
            json!({"op":"export_spritesheet","target":target,"path":path,"columns":columns}),
        );
        assert_eq!(
            client
                .call("roko_file", args)
                .await
                .structured_content
                .unwrap()["error"]["code"],
            expected
        );
    }
    let stale = client
        .mutation(json!({"op":"export_spritesheet","target":original,"path":"stale.spritesheet"}));
    assert_eq!(
        client
            .call("roko_file", stale)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "STALE_REVISION"
    );
    let mut scoped = client
        .mutation(json!({"op":"export_spritesheet","target":target,"path":"scoped.spritesheet"}));
    scoped["frame_id"] = json!("4");
    assert_eq!(
        client
            .call("roko_file", scoped)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "INVALID_FRAME_SCOPE"
    );
    let cancel = client
        .mutation(json!({"op":"export_spritesheet","target":target,"path":"cancel.spritesheet"}));
    let job = client.ok("roko_file", cancel).await["job"].clone();
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    assert!(!root.join("cancel.spritesheet").exists());
    assert_eq!(client.inspect().await["documents"][0], before);
    let row = client
        .file(
            json!({"op":"export_spritesheet","target":target,"path":"row.spritesheet","columns":3}),
        )
        .await;
    assert_eq!(row["status"], "succeeded");
    verify_bundle(&root.join("row.spritesheet"), 3);
    let column=client.file(json!({"op":"export_spritesheet","target":target,"path":"column.spritesheet","columns":1})).await;
    assert_eq!(column["status"], "succeeded");
    verify_bundle(&root.join("column.spritesheet"), 1);
    if std::env::var("ROKO_SHEET_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/spritesheet-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::copy(root.join("source.roko"), output.join("source.roko")).unwrap();
        for name in ["auto", "row", "column"] {
            let dest = output.join(format!("{name}.spritesheet"));
            std::fs::create_dir_all(&dest).unwrap();
            for file in ["sheet.png", "sheet.json"] {
                std::fs::copy(
                    root.join(format!("{name}.spritesheet/{file}")),
                    dest.join(file),
                )
                .unwrap();
            }
        }
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn spritesheet_over_headless_stdio() {
    let mut client = Client::start().await;
    let root = client.root.path().to_owned();
    workflow(&mut client, &root).await;
    client.stop().await;
}

#[tokio::test]
async fn spritesheet_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    workflow(&mut client, host.root.path()).await;
    client.stop().await;
}
