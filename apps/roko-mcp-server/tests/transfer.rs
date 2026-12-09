pub mod common;
use common::{host::Host, *};
use serde_json::{Value, json};
fn color(i: u8) -> [u8; 4] {
    [
        i * 15,
        255 - i * 10,
        i * 7,
        if i.is_multiple_of(3) { 0 } else { 128 },
    ]
}
fn bytes(indices: &[Option<u8>], composite: bool) -> Vec<u8> {
    indices
        .iter()
        .flat_map(|index| {
            let value = index.map_or([0; 4], color);
            if composite && value[3] == 0 {
                [0; 4]
            } else {
                value
            }
        })
        .collect()
}
async fn info(c: &mut Client) -> Value {
    c.ok("roko_session", json!({})).await["clipboard"].clone()
}
async fn forget(c: &mut Client, job: &Value) {
    let request = c.job_mutation("forget", job);
    c.ok("roko_job", request).await;
}
async fn settled(c: &mut Client, job: &Value) -> Value {
    let value = c.poll(job).await.structured_content.unwrap();
    forget(c, job).await;
    value
}
async fn edit(c: &mut Client, action: Value) -> Value {
    let request = c.mutation(action);
    let job = c.ok("roko_edit", request).await["job"].clone();
    let value = settled(c, &job).await;
    assert_eq!(value["status"], "succeeded");
    value["output"].clone()
}
async fn preview(c: &mut Client, target: Value) -> Vec<u8> {
    let request = c.preview(target);
    let job = c.ok("roko_preview", request).await["job"].clone();
    let png = image(&c.poll(&job).await);
    forget(c, &job).await;
    png
}
async fn file(c: &mut Client, action: Value) -> Value {
    let request = c.mutation(action);
    let job = c.ok("roko_file", request).await["job"].clone();
    let value = settled(c, &job).await;
    assert_eq!(value["status"], "succeeded");
    value["output"].clone()
}
async fn history(c: &mut Client, target: Value, redo: bool) -> Value {
    let request = c.mutation(json!({"op":if redo{"redo"}else{"undo"},"target":target}));
    c.ok("roko_edit", request).await["version"].clone()
}
async fn clear(c: &mut Client, id: &str) {
    let request = c.mutation(json!({"op":"clear_clipboard","clipboard_id":id}));
    c.ok("roko_edit", request).await;
}
async fn create(c: &mut Client, name: &str, width: u32, height: u32) -> Value {
    let request =
        c.mutation(json!({"op":"create","document_id":name,"width":width,"height":height}));
    let target = c.ok("roko_edit", request).await["document"]["version"].clone();
    c.batch(
        target,
        json!([{"op":"create_layer","layer_id":"1","name":"pixels"}]),
    )
    .await
}
fn stage(target: Value, cut: bool, region: Value) -> Value {
    json!({"op":if cut{"cut"}else{"copy"},"target":target,"layer_id":"1","region":region})
}
async fn cursor(c: &Client) -> Option<u64> {
    c.client_id.as_ref()?;
    let result = c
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
    Some(
        serde_json::from_str::<Value>(text).unwrap()["cursor"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap(),
    )
}

async fn workflow(c: &mut Client, root: &std::path::Path) -> (Value, Value) {
    let tools = c.peer.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 6);
    let schema = serde_json::to_string(&tools).unwrap();
    assert!(!schema.contains("\"move\""));
    for op in ["copy", "cut", "paste", "clear_clipboard"] {
        assert!(schema.contains(op));
    }
    let created = create(c, "source", 4, 3).await;
    let commands: Vec<Value> = (0..12u8)
        .map(|i| solid("1", u32::from(i % 4), u32::from(i / 4), 1, 1, color(i)))
        .collect();
    let before = c.batch(created, Value::Array(commands)).await;
    let original = [
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        Some(7),
        Some(8),
        Some(9),
        Some(10),
        Some(11),
    ];
    let origin_png = preview(c, before.clone()).await;
    assert_eq!(decode(&origin_png).2, bytes(&original, true));
    let start_cursor = cursor(c).await;
    let region = json!({"x":0,"y":0,"width":2,"height":2});
    let request = c.mutation(stage(before.clone(), true, region.clone()));
    let started = c.ok("roko_edit", request.clone()).await;
    assert_eq!(c.ok("roko_edit", request.clone()).await, started);
    assert!(info(c).await.is_null());
    let staged = c.poll(&started["job"]).await.structured_content.unwrap();
    assert_eq!(staged["output"]["changed_pixels"], 0);
    assert_eq!(staged["output"]["version"], before);
    assert_eq!(info(c).await["cut"], true);
    assert_eq!(info(c).await["source_region"], region);
    assert_eq!(cursor(c).await, start_cursor);
    assert_eq!(preview(c, before.clone()).await, origin_png);
    let invalid = c.mutation(
        json!({"op":"paste","target":before,"layer_id":"1","x":3,"y":2,"clipboard_id":"1"}),
    );
    let job = c.ok("roko_edit", invalid).await["job"].clone();
    assert_eq!(
        settled(c, &job).await["output"]["error"]["code"],
        "INVALID_RECT"
    );
    assert_eq!(info(c).await["clipboard_id"], "1");
    let pending = c.mutation(
        json!({"op":"paste","target":before,"layer_id":"1","x":1,"y":1,"clipboard_id":"1"}),
    );
    let job = c.ok("roko_edit", pending).await["job"].clone();
    clear(c, "1").await;
    assert_eq!(
        settled(c, &job).await["output"]["error"]["code"],
        "EMPTY_CLIPBOARD"
    );
    assert_eq!(preview(c, before.clone()).await, origin_png);
    let staged_again = edit(c, stage(before.clone(), true, region)).await;
    assert_eq!(staged_again["clipboard"]["clipboard_id"], "2");
    let pasted = edit(
        c,
        json!({"op":"paste","target":before,"layer_id":"1","x":1,"y":1,"clipboard_id":"2"}),
    )
    .await;
    assert_eq!(pasted["cut"], true);
    assert_eq!(pasted["changed_pixels"], 7);
    assert!(info(c).await.is_null());
    assert_eq!(cursor(c).await, start_cursor.map(|n| n + 1));
    let expected = [
        None,
        None,
        Some(2),
        Some(3),
        None,
        Some(0),
        Some(1),
        Some(7),
        Some(8),
        Some(4),
        Some(5),
        Some(11),
    ];
    let cut_png = preview(c, pasted["version"].clone()).await;
    assert_eq!(decode(&cut_png).2, bytes(&expected, true));
    let undone = history(c, pasted["version"].clone(), false).await;
    assert_eq!(preview(c, undone.clone()).await, origin_png);
    let current = history(c, undone, true).await;
    assert_eq!(preview(c, current.clone()).await, cut_png);
    file(
        c,
        json!({"op":"save","target":current,"path":"cut-paste.roko"}),
    )
    .await;
    let raw = std::fs::read(root.join("cut-paste.roko")).unwrap();
    assert_eq!(&raw[raw.len() - 48..], bytes(&expected, false));
    let unsupported=c.mutation(json!({"op":"move","target":current,"layer_id":"1","region":{"x":0,"y":0,"width":1,"height":1},"x":1,"y":0}));
    let response = c
        .peer
        .call_tool(
            rmcp::model::CallToolRequestParams::new("roko_edit")
                .with_arguments(unsupported.as_object().unwrap().clone()),
        )
        .await;
    assert!(response.is_err() || response.unwrap().is_error == Some(true));
    assert_eq!(c.inspect().await["documents"][0]["version"], current);
    let copied = edit(
        c,
        stage(
            current.clone(),
            false,
            json!({"x":2,"y":0,"width":2,"height":1}),
        ),
    )
    .await;
    assert_eq!(copied["clipboard"]["clipboard_id"], "3");
    let first = edit(
        c,
        json!({"op":"paste","target":current,"layer_id":"1","x":0,"y":2,"clipboard_id":"3"}),
    )
    .await;
    let second=edit(c,json!({"op":"paste","target":first["version"],"layer_id":"1","x":2,"y":2,"clipboard_id":"3"})).await;
    assert_eq!(info(c).await["clipboard_id"], "3");
    assert_eq!(info(c).await["cut"], false);
    let repeated = [
        None,
        None,
        Some(2),
        Some(3),
        None,
        Some(0),
        Some(1),
        Some(7),
        Some(2),
        Some(3),
        Some(2),
        Some(3),
    ];
    let repeated_png = preview(c, second["version"].clone()).await;
    assert_eq!(decode(&repeated_png).2, bytes(&repeated, true));
    let close = c.mutation(json!({"op":"close","target":second["version"]}));
    c.ok("roko_edit", close).await;
    let other = create(c, "other", 2, 2).await;
    let other = edit(
        c,
        json!({"op":"paste","target":other,"layer_id":"1","x":0,"y":0,"clipboard_id":"3"}),
    )
    .await["version"]
        .clone();
    let cut = edit(
        c,
        stage(
            other.clone(),
            true,
            json!({"x":0,"y":0,"width":2,"height":1}),
        ),
    )
    .await;
    let third = create(c, "third", 2, 2).await;
    let pair_cursor = cursor(c).await;
    let cross=edit(c,json!({"op":"paste","target":third,"layer_id":"1","x":0,"y":1,"clipboard_id":cut["clipboard"]["clipboard_id"]})).await;
    assert_eq!(cross["source_changed_pixels"], 2);
    assert_eq!(cursor(c).await, pair_cursor.map(|n| n + 2));
    assert!(info(c).await.is_null());
    assert_eq!(
        decode(&preview(c, cross["source_version"].clone()).await).2,
        vec![0; 16]
    );
    let third = cross["version"].clone();
    let cut = edit(
        c,
        stage(
            third.clone(),
            true,
            json!({"x":0,"y":1,"width":2,"height":1}),
        ),
    )
    .await;
    let other = cross["source_version"].clone();
    let pending=c.mutation(json!({"op":"paste","target":other,"layer_id":"1","x":0,"y":0,"clipboard_id":cut["clipboard"]["clipboard_id"]}));
    let job = c.ok("roko_edit", pending).await["job"].clone();
    let third = c
        .batch(third, json!([solid("1", 0, 0, 1, 1, [240, 10, 20, 255])]))
        .await;
    assert_eq!(
        settled(c, &job).await["output"]["error"]["code"],
        "STALE_REVISION"
    );
    assert_eq!(decode(&preview(c, other.clone()).await).2, vec![0; 16]);
    clear(c, "5").await;
    let cut = edit(
        c,
        stage(
            third.clone(),
            true,
            json!({"x":0,"y":1,"width":2,"height":1}),
        ),
    )
    .await;
    let pending=c.mutation(json!({"op":"paste","target":other,"layer_id":"1","x":0,"y":0,"clipboard_id":cut["clipboard"]["clipboard_id"]}));
    let job = c.ok("roko_edit", pending).await["job"].clone();
    let cancel = c.job_mutation("cancel", &job);
    c.ok("roko_job", cancel).await;
    assert_eq!(settled(c, &job).await["status"], "cancelled");
    assert_eq!(info(c).await["clipboard_id"], "6");
    clear(c, "6").await;
    let final_png = preview(c, third.clone()).await;
    let mut expected = bytes(&[None, None, Some(2), Some(3)], true);
    expected[..4].copy_from_slice(&[240, 10, 20, 255]);
    assert_eq!(decode(&final_png).2, expected);
    file(c, json!({"op":"save","target":third,"path":"final.roko"})).await;
    let close = c.mutation(json!({"op":"close","target":third}));
    c.ok("roko_edit", close).await;
    let opened = file(c, json!({"op":"open","path":"final.roko"})).await;
    let third = opened["document"]["version"].clone();
    assert_eq!(preview(c, third.clone()).await, final_png);
    if std::env::var("ROKO_DEFERRED_EVIDENCE").as_deref() == Ok("1") {
        let mode = if c.client_id.is_some() {
            "attached"
        } else {
            "headless"
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/deferred-cut-evidence")
            .join(mode);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, png) in [
            ("cut-paste.png", cut_png),
            ("repeated.png", repeated_png),
            ("final.png", final_png),
        ] {
            std::fs::write(dir.join(name), png).unwrap();
        }
        std::fs::copy(root.join("cut-paste.roko"), dir.join("cut-paste.roko")).unwrap();
        std::fs::write(
            dir.join("transcript.json"),
            serde_json::to_vec_pretty(&c.transcript).unwrap(),
        )
        .unwrap();
    }
    (third, other)
}

#[tokio::test]
async fn deferred_cut_over_headless_stdio() {
    let mut c = Client::start().await;
    let root = c.root.path().to_owned();
    workflow(&mut c, &root).await;
    c.stop().await;
}
#[tokio::test]
async fn deferred_cut_over_attached_stdio_and_shared_clipboard() {
    let host = Host::start();
    let mut first = Client::attach(&host.descriptor).await;
    let (third, other) = workflow(&mut first, host.root.path()).await;
    let mut second = Client::attach(&host.descriptor).await;
    assert!(info(&mut second).await.is_null());
    let copied = edit(
        &mut second,
        stage(third, false, json!({"x":0,"y":1,"width":2,"height":1})),
    )
    .await;
    assert_eq!(
        info(&mut first).await["clipboard_id"],
        copied["clipboard"]["clipboard_id"]
    );
    let pasted=edit(&mut second,json!({"op":"paste","target":other,"layer_id":"1","x":0,"y":0,"clipboard_id":copied["clipboard"]["clipboard_id"]})).await;
    assert_eq!(
        decode(&preview(&mut first, pasted["version"].clone()).await).2,
        bytes(&[Some(2), Some(3), None, None], true)
    );
    second.stop().await;
    first.stop().await;
}
