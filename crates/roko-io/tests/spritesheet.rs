use roko_core::{Command, Document, Rect};
use roko_io::{prepare_spritesheet, spritesheet_layout};
use serde_json::Value;
use std::io::Cursor;

fn fixture() -> Document {
    let mut doc = Document::new("sheet".into(), 2, 1).unwrap();
    doc.apply(
        0,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "pixels".into(),
            },
            Command::CreateLayer {
                id: 2,
                name: "light".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                rgba: vec![255, 0, 0, 255, 7, 8, 9, 0],
            },
            Command::WritePixels {
                layer: 2,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![255, 255, 255, 128],
            },
            Command::CreateFrame {
                id: 4,
                after: 1,
                source: None,
                duration_ms: 250,
            },
            Command::CreateFrame {
                id: 9,
                after: 4,
                source: None,
                duration_ms: 50,
            },
            Command::WriteCelPixels {
                frame: 4,
                layer: 1,
                rect: Rect {
                    x: 1,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![0, 255, 0, 128],
            },
            Command::WriteCelPixels {
                frame: 9,
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![0, 0, 255, 255],
            },
            Command::CreateTag {
                id: 3,
                name: "đi bộ".into(),
                start_frame: 4,
                end_frame: 9,
            },
        ],
    )
    .unwrap();
    doc
}

#[test]
fn sheet_png_metadata_and_unused_cells_are_exact_and_staged_until_commit() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("test.spritesheet");
    let doc = fixture();
    let prepared = prepare_spritesheet(&path, &doc.snapshot_for_frame(Some(4)).unwrap(), 0, || {
        false
    })
    .unwrap();
    assert!(!path.exists());
    assert_eq!(prepared.layout.width, 4);
    assert_eq!(prepared.layout.height, 2);
    prepared.commit().unwrap();
    let png = std::fs::read(path.join("sheet.png")).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    assert!(reader.info().srgb.is_some());
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let output = reader.next_frame(&mut rgba).unwrap();
    assert_eq!((output.width, output.height), (4, 2));
    assert_eq!(
        rgba,
        [
            255, 188, 188, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 128, 0, 0, 255, 255, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    let json: Value =
        serde_json::from_slice(&std::fs::read(path.join("sheet.json")).unwrap()).unwrap();
    assert_eq!(json["schema"], "roko.spritesheet");
    assert_eq!(json["version"], 1);
    assert_eq!(json["source"]["revision"], "1");
    assert_eq!(json["frames"][1]["frame_id"], "4");
    assert_eq!(json["frames"][1]["duration_ms"], 250);
    assert_eq!(json["frames"][2]["rect"]["y"], 1);
    assert_eq!(json["tags"][0]["name"], "đi bộ");
    assert_eq!(json["tags"][0]["from"], 1);
    assert_eq!(json["tags"][0]["to"], 2);
    assert_eq!(
        doc.frames()[0].layers()[0].pixels(),
        [255, 0, 0, 255, 7, 8, 9, 0]
    );
    assert!(prepare_spritesheet(&path, &doc, 0, || false).is_err());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn layout_limits_and_maximum_budget_are_checked_before_allocating() {
    let maximum = spritesheet_layout(1024, 256, 64, 0).unwrap();
    assert_eq!(
        (maximum.width, maximum.height, maximum.columns, maximum.rows),
        (8192, 2048, 8, 8)
    );
    assert_eq!(
        maximum.width as usize * maximum.height as usize * 4,
        roko_io::MAX_SHEET_BYTES
    );
    assert!(spritesheet_layout(1024, 1024, 64, 64).is_err());
    assert!(spritesheet_layout(1024, 1024, 64, 0).is_err());
    assert!(spritesheet_layout(1024, 512, 64, 6).is_err());
    assert!(spritesheet_layout(1, 1, 0, 0).is_err());
    assert!(spritesheet_layout(1, 1, 65, 0).is_err());
    assert!(spritesheet_layout(1, 1, 3, 4).is_err());
    let row = spritesheet_layout(2, 1, 3, 3).unwrap();
    assert_eq!((row.width, row.height), (6, 1));
    let column = spritesheet_layout(2, 1, 3, 1).unwrap();
    assert_eq!((column.width, column.height), (2, 3));
    let policy: Value =
        serde_json::from_str(include_str!("../../../config/architecture.json")).unwrap();
    assert_eq!(
        policy["export_limits"]["max_sheet_dimension"],
        roko_io::MAX_SHEET_DIMENSION
    );
    assert_eq!(
        policy["export_limits"]["max_sheet_bytes"],
        roko_io::MAX_SHEET_BYTES
    );
    assert_eq!(
        policy["export_limits"]["max_sheet_metadata_bytes"],
        roko_io::MAX_SHEET_METADATA_BYTES
    );
}

#[test]
fn cancelled_failed_or_raced_export_never_publishes_a_partial_pair() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("cancel.spritesheet");
    let doc = fixture();
    assert!(prepare_spritesheet(&path, &doc, 0, || true).is_err());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    let prepared = prepare_spritesheet(&path, &doc, 0, || false).unwrap();
    drop(prepared);
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    let prepared = prepare_spritesheet(&path, &doc, 0, || false).unwrap();
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("original"), b"keep").unwrap();
    assert!(prepared.commit().is_err());
    assert_eq!(std::fs::read(path.join("original")).unwrap(), b"keep");
    assert!(!path.join("sheet.png").exists());
    assert!(!path.join("sheet.json").exists());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    assert!(
        prepare_spritesheet(
            &root.path().join("missing/failed.spritesheet"),
            &doc,
            0,
            || false
        )
        .is_err()
    );
}

#[test]
fn maximum_spritesheet_workload_stays_within_the_rgba_budget() {
    let root = tempfile::tempdir().unwrap();
    let mut doc = Document::new("maximum".into(), 1024, 256).unwrap();
    let commands = (2..=64)
        .map(|id| Command::CreateFrame {
            id,
            after: id - 1,
            source: None,
            duration_ms: 1,
        })
        .collect();
    doc.apply(0, commands).unwrap();
    let started = std::time::Instant::now();
    let prepared =
        prepare_spritesheet(&root.path().join("maximum.spritesheet"), &doc, 0, || false).unwrap();
    assert_eq!(
        (prepared.layout.width, prepared.layout.height),
        (8192, 2048)
    );
    assert_eq!(prepared.frame_count, 64);
    prepared.commit().unwrap();
    eprintln!(
        "spritesheet workload: frames=64 canvas=1024x256 sheet=8192x2048 rgba_bytes=67108864 one_frame_rgba_bytes=1048576 elapsed_us={}",
        started.elapsed().as_micros()
    );
}
