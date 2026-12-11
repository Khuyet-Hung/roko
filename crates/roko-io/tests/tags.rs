use roko_core::{Command, Document, Rect};
use serde_json::{Value, json};
use std::io::Cursor;

fn encode(version: u32, metadata: &Value, raster: &[u8]) -> Vec<u8> {
    let metadata = serde_json::to_vec(metadata).unwrap();
    let mut bytes = b"ROKO2D\r\n".to_vec();
    bytes.extend(version.to_le_bytes());
    bytes.extend((metadata.len() as u32).to_le_bytes());
    bytes.extend(metadata);
    bytes.extend(raster);
    bytes
}

fn fixture() -> (Document, Value, Vec<u8>) {
    let mut document = Document::new("tags".into(), 1, 1).unwrap();
    document
        .apply(
            0,
            vec![
                Command::CreateLayer {
                    id: 1,
                    name: "pixels".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 1,
                    },
                    rgba: vec![7, 8, 9, 0],
                },
                Command::CreateTag {
                    id: 3,
                    name: "đứng".into(),
                    start_frame: 1,
                    end_frame: 1,
                },
            ],
        )
        .unwrap();
    let mut bytes = vec![];
    roko_io::write_project(&mut bytes, &document).unwrap();
    assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let metadata = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
    (document, metadata, bytes[16 + length..].to_vec())
}

#[test]
fn v4_round_trip_preserves_tags_watermarks_hidden_pixels_and_snapshot_state() {
    let (document, metadata, raster) = fixture();
    assert_eq!(raster, [7, 8, 9, 0]);
    assert_eq!(
        metadata["tags"],
        json!({"last_tag_id":3,"tags":[{"id":3,"name":"đứng","start_frame":1,"end_frame":1}]})
    );
    let restored = roko_io::read_project(Cursor::new(encode(4, &metadata, &raster))).unwrap();
    assert_eq!(restored.tags(), document.tags());
    assert_eq!(restored.last_tag_id(), 3);
    assert_eq!(restored.layers()[0].pixels(), raster);
    assert!(!restored.can_undo());
    let policy: Value =
        serde_json::from_str(include_str!("../../../config/architecture.json")).unwrap();
    assert_eq!(policy["storage"]["max_tags"], roko_core::MAX_TAGS);
    assert_eq!(
        policy["storage"]["max_tag_name_bytes"],
        roko_core::MAX_TAG_NAME_BYTES
    );
}

#[test]
fn older_versions_migrate_to_empty_tags_and_forbid_tag_extensions() {
    let (_, metadata, raster) = fixture();
    for version in 1..=3 {
        let mut legacy = metadata.clone();
        legacy.as_object_mut().unwrap().remove("tags");
        if version < 3 {
            legacy.as_object_mut().unwrap().remove("animation");
        }
        if version < 2 {
            legacy.as_object_mut().unwrap().remove("palette");
        }
        let restored =
            roko_io::read_project(Cursor::new(encode(version, &legacy, &raster))).unwrap();
        assert!(restored.tags().is_empty());
        assert_eq!(restored.last_tag_id(), 0);
        assert_eq!(restored.layers()[0].pixels(), raster);
        legacy["tags"] = metadata["tags"].clone();
        assert!(roko_io::read_project(Cursor::new(encode(version, &legacy, &raster))).is_err());
    }
}

#[test]
fn v4_rejects_missing_null_duplicate_invalid_and_oversized_tags() {
    let (_, metadata, raster) = fixture();
    let mut missing = metadata.clone();
    missing.as_object_mut().unwrap().remove("tags");
    assert!(roko_io::read_project(Cursor::new(encode(4, &missing, &raster))).is_err());
    for tags in [
        Value::Null,
        json!({}),
        json!({"last_tag_id":0,"tags":[{"id":3,"name":"x","start_frame":1,"end_frame":1}]}),
        json!({"last_tag_id":3,"tags":[{"id":3,"name":"x","start_frame":1,"end_frame":99}]}),
        json!({"last_tag_id":3,"tags":[{"id":3,"name":"x","start_frame":1,"end_frame":1,"unknown":true}]}),
        json!({"last_tag_id":99,"tags":(1..=65).map(|id|json!({"id":id,"name":id.to_string(),"start_frame":1,"end_frame":1})).collect::<Vec<_>>()}),
    ] {
        let mut invalid = metadata.clone();
        invalid["tags"] = tags;
        assert!(roko_io::read_project(Cursor::new(encode(4, &invalid, &raster))).is_err());
    }
}
