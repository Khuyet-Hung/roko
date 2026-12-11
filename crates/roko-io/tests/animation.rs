use roko_core::{Command, Document, Rect};
use serde_json::{Value, json};
use std::io::Cursor;

fn encode(version: u32, metadata: Value, raster: &[u8]) -> Vec<u8> {
    let metadata = serde_json::to_vec(&metadata).unwrap();
    let mut bytes = b"ROKO2D\r\n".to_vec();
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&metadata);
    bytes.extend_from_slice(raster);
    bytes
}

fn legacy_metadata() -> Value {
    json!({"document_id":"legacy","width":2,"height":1,"revision":4,"last_layer_id":1,"layers":[{"id":1,"name":"pixels"}]})
}

#[test]
fn migrates_v1_v2_into_one_exact_frame_with_default_duration() {
    for version in [1, 2] {
        let mut metadata = legacy_metadata();
        if version == 2 {
            metadata["palette"] = json!([[7, 8, 9, 0]]);
        }
        let document = roko_io::read_project(Cursor::new(encode(
            version,
            metadata,
            &[255, 0, 0, 255, 7, 8, 9, 0],
        )))
        .unwrap();
        assert_eq!(document.frames().len(), 1);
        assert_eq!(document.frame_id(), 1);
        assert_eq!(document.last_frame_id(), 1);
        assert_eq!(document.frames()[0].duration_ms(), 100);
        assert_eq!(document.layers()[0].pixels(), [255, 0, 0, 255, 7, 8, 9, 0]);
        if version == 2 {
            assert_eq!(document.palette(), [[7, 8, 9, 0]]);
        }
    }
}

#[test]
fn v3_save_from_a_scoped_snapshot_preserves_all_frames_pixels_timing_and_id_watermarks() {
    let mut document = Document::new("animation".into(), 2, 1).unwrap();
    let rect = Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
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
                    rect,
                    rgba: vec![255, 0, 0, 255, 7, 8, 9, 0],
                },
                Command::CreateFrame {
                    id: 4,
                    after: 1,
                    source: Some(1),
                    duration_ms: 250,
                },
                Command::WriteCelPixels {
                    frame: 4,
                    layer: 1,
                    rect,
                    rgba: vec![0, 255, 0, 128, 11, 12, 13, 0],
                },
                Command::CreateFrame {
                    id: 5,
                    after: 4,
                    source: None,
                    duration_ms: 1,
                },
                Command::DeleteFrame { frame: 5 },
            ],
        )
        .unwrap();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("animation.roko");
    roko_io::save_project(&path, &document.snapshot_for_frame(Some(4)).unwrap()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
    assert_eq!(
        &bytes[bytes.len() - 16..],
        &[255, 0, 0, 255, 7, 8, 9, 0, 0, 255, 0, 128, 11, 12, 13, 0]
    );
    let reopened = roko_io::load_project(&path).unwrap();
    assert_eq!(reopened.frames(), document.frames());
    assert_eq!(reopened.last_frame_id(), 5);
    assert_eq!(reopened.frame_id(), 1);
    assert!(!reopened.can_undo());
    let policy: Value =
        serde_json::from_str(include_str!("../../../config/architecture.json")).unwrap();
    assert_eq!(policy["storage"]["project_version"], 4);
    assert_eq!(policy["storage"]["max_frames"], roko_core::MAX_FRAMES);
    assert_eq!(
        policy["storage"]["max_document_raster_bytes"],
        roko_core::MAX_DOCUMENT_RASTER_BYTES
    );
}

#[test]
fn rejects_invalid_frame_metadata_and_total_raster_before_reading_payload() {
    let mut metadata = legacy_metadata();
    metadata["palette"] = json!([]);
    for animation in [
        json!(null),
        json!({"last_frame_id":1,"frames":[]}),
        json!({"last_frame_id":1,"frames":[{"id":0,"duration_ms":100}]}),
        json!({"last_frame_id":1,"frames":[{"id":1,"duration_ms":0}]}),
        json!({"last_frame_id":1,"frames":[{"id":1,"duration_ms":60001}]}),
    ] {
        let mut invalid = metadata.clone();
        invalid["animation"] = animation;
        assert!(roko_io::read_project(Cursor::new(encode(3, invalid, &[0; 8]))).is_err());
    }
    for (last, ids) in [(1, vec![1, 2]), (2, vec![1, 1])] {
        metadata["animation"] = json!({"last_frame_id":last,"frames":ids.iter().map(|id| json!({"id":id,"duration_ms":100})).collect::<Vec<_>>()});
        assert!(roko_io::read_project(Cursor::new(encode(3, metadata.clone(), &[0; 16]))).is_err());
    }
    metadata["animation"] = json!({"last_frame_id":65,"frames":(1..=65).map(|id| json!({"id":id,"duration_ms":100})).collect::<Vec<_>>()});
    assert!(matches!(
        roko_io::read_project(Cursor::new(encode(3, metadata.clone(), &[]))),
        Err(roko_io::Error::Format("cel limit"))
    ));
    metadata["width"] = json!(1024);
    metadata["height"] = json!(1024);
    metadata["layers"] = json!(
        (1..=16)
            .map(|id| json!({"id":id,"name":"layer"}))
            .collect::<Vec<_>>()
    );
    metadata["last_layer_id"] = json!(16);
    metadata["animation"] =
        json!({"last_frame_id":2,"frames":[{"id":1,"duration_ms":100},{"id":2,"duration_ms":100}]});
    assert!(matches!(
        roko_io::read_project(Cursor::new(encode(3, metadata, &[]))),
        Err(roko_io::Error::Format("cel limit"))
    ));
}
