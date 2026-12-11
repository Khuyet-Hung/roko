use roko_core::{Command, DEFAULT_PALETTE, Document};
use serde_json::{Value, json};
use std::io::Cursor;

fn project(version: u32, metadata: Value) -> Vec<u8> {
    let json = serde_json::to_vec(&metadata).unwrap();
    let mut bytes = b"ROKO2D\r\n".to_vec();
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&(json.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&json);
    bytes
}

fn metadata() -> Value {
    json!({"document_id":"legacy","width":1,"height":1,"revision":12,"last_layer_id":0,"layers":[]})
}

#[test]
fn legacy_v1_migrates_to_default_palette_and_writes_current_version() {
    let document = roko_io::read_project(Cursor::new(project(1, metadata()))).unwrap();
    assert_eq!(document.palette(), DEFAULT_PALETTE);
    assert_eq!(document.revision(), 12);
    let mut bytes = vec![];
    roko_io::write_project(&mut bytes, &document).unwrap();
    assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
    let reopened = roko_io::read_project(Cursor::new(bytes)).unwrap();
    assert_eq!(reopened.palette(), DEFAULT_PALETTE);
    assert_eq!(reopened.revision(), 12);
}

#[test]
fn v2_round_trip_keeps_order_duplicates_alpha_empty_and_maximum() {
    for colors in [
        vec![],
        vec![[7, 8, 9, 0], [1, 2, 3, 128], [7, 8, 9, 0]],
        (0..=255).map(|v| [v, 3, 7, v]).collect(),
    ] {
        let mut document = Document::new("palette".into(), 1, 1).unwrap();
        document
            .apply(
                0,
                vec![Command::SetPalette {
                    colors: colors.clone(),
                }],
            )
            .unwrap();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("palette.roko");
        roko_io::save_project(&path, &document).unwrap();
        let restored = roko_io::load_project(&path).unwrap();
        assert_eq!(restored.palette(), colors);
        assert_eq!(restored.revision(), 1);
        assert!(!restored.can_undo());
    }
}

#[test]
fn rejects_missing_oversized_malformed_v2_palette_and_v1_palette_extension() {
    assert!(roko_io::read_project(Cursor::new(project(2, metadata()))).is_err());
    for colors in [
        json!(null),
        json!([[1, 2, 3]]),
        json!([[0, 0, 0, 256]]),
        json!([[-1, 0, 0, 0]]),
        json!([["1", 2, 3, 4]]),
        json!(vec![[0; 4]; 257]),
    ] {
        let mut data = metadata();
        data["palette"] = colors;
        assert!(roko_io::read_project(Cursor::new(project(2, data))).is_err());
    }
    let mut data = metadata();
    data["palette"] = json!([]);
    assert!(roko_io::read_project(Cursor::new(project(1, data))).is_err());
    let mut data = metadata();
    data["palette"] = json!(null);
    assert!(roko_io::read_project(Cursor::new(project(1, data))).is_err());
}
