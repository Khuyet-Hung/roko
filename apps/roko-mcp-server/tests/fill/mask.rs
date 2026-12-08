use super::*;

async fn verify(client: &mut Client) {
    let create = client.mutation(json!({"op":"create","document_id":"mask","width":4,"height":3}));
    let version = client.ok("roko_edit", create).await["document"]["version"].clone();
    let initial=client.batch(version,json!([{"op":"create_layer","layer_id":"1","name":"masked"},solid("1",2,1,1,1,[7,8,9,0])])).await;
    let action = json!({"op":"fill","target":initial,"layer_id":"1","x":1,"y":0,"rgba":[20,30,40,128],"region":{"x":1,"y":0,"width":2,"height":3}});
    let request = client.mutation(action.clone());
    let started = client.ok("roko_edit", request.clone()).await;
    assert_eq!(client.ok("roko_edit", request.clone()).await, started);
    let mut conflict = request;
    conflict["action"]["region"]["width"] = 3.into();
    assert_eq!(
        client
            .call("roko_edit", conflict)
            .await
            .structured_content
            .unwrap()["error"]["code"],
        "REQUEST_CONFLICT"
    );
    let filled = client
        .poll(&started["job"])
        .await
        .structured_content
        .unwrap();
    assert_eq!(filled["output"]["changed_pixels"], 5);
    let version = filled["output"]["version"].clone();
    let png = preview(client, version.clone()).await;
    let expected: Vec<u8> = (0..3)
        .flat_map(|y| {
            (0..4).flat_map(move |x| {
                if (1..3).contains(&x) && (x, y) != (2, 1) {
                    [20, 30, 40, 128]
                } else {
                    [0; 4]
                }
            })
        })
        .collect();
    assert_eq!(decode(&png), (4, 3, expected));
    let undo = client.mutation(json!({"op":"undo","target":version}));
    let undone = client.ok("roko_edit", undo).await["version"].clone();
    assert_eq!(
        decode(&preview(client, undone.clone()).await).2,
        vec![0; 48]
    );
    let redo = client.mutation(json!({"op":"redo","target":undone}));
    let redone = client.ok("roko_edit", redo).await["version"].clone();
    assert_eq!(preview(client, redone.clone()).await, png);
    for region in [
        json!({"x":0,"y":0,"width":0,"height":1}),
        json!({"x":4294967295u32,"y":0,"width":2,"height":1}),
        json!({"x":2,"y":0,"width":2,"height":3}),
    ] {
        let mut invalid = action.clone();
        invalid["target"] = redone.clone();
        invalid["region"] = region;
        let request = client.mutation(invalid);
        let job = client.ok("roko_edit", request).await["job"].clone();
        let result = client.poll(&job).await.structured_content.unwrap();
        assert_eq!(result["status"], "failed");
        assert_eq!(result["output"]["error"]["code"], "INVALID_RECT");
    }
    let mut cancelled = action.clone();
    cancelled["target"] = redone.clone();
    cancelled["rgba"] = json!([255, 0, 0, 255]);
    let request = client.mutation(cancelled.clone());
    let job = client.ok("roko_edit", request).await["job"].clone();
    let cancel = client.job_mutation("cancel", &job);
    client.ok("roko_job", cancel).await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["status"],
        "cancelled"
    );
    let request = client.mutation(cancelled);
    let job = client.ok("roko_edit", request).await["job"].clone();
    let current = client
        .batch(redone, json!([solid("1", 0, 0, 1, 1, [255, 0, 0, 255])]))
        .await;
    assert_eq!(
        client.poll(&job).await.structured_content.unwrap()["output"]["error"]["code"],
        "STALE_REVISION"
    );
    let close = client.mutation(json!({"op":"close","target":current}));
    client.ok("roko_edit", close).await;
    if std::env::var("ROKO_FILL_EVIDENCE").as_deref() == Ok("1") {
        let mode = if client.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/mask-evidence")
            .join(mode);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("mask.png"), png).unwrap();
        std::fs::write(
            output.join("transcript.json"),
            serde_json::to_vec_pretty(&client.transcript).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn masked_fill_over_headless_stdio() {
    let mut client = Client::start().await;
    verify(&mut client).await;
    client.stop().await;
}

#[tokio::test]
async fn masked_fill_over_attached_stdio() {
    let host = Host::start();
    let mut client = Client::attach(&host.descriptor).await;
    verify(&mut client).await;
    assert!(
        client.inspect().await["documents"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    client.stop().await;
}
