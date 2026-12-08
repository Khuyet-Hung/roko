use roko_core::{Command, Document, Rect};
use std::io::Cursor;

fn fixture() -> Document {
    let mut doc = Document::new("round-trip".into(), 2, 1).unwrap();
    doc.apply(
        0,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "Màu nền".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                rgba: vec![255, 0, 0, 255, 17, 29, 43, 0],
            },
        ],
    )
    .unwrap();
    doc.apply(
        1,
        vec![Command::CreateLayer {
            id: 2,
            name: "Temporary".into(),
        }],
    )
    .unwrap();
    doc.undo(2).unwrap();
    doc
}

fn bytes(doc: &Document) -> Vec<u8> {
    let mut bytes = vec![];
    roko_io::write_project(&mut bytes, doc).unwrap();
    bytes
}

#[test]
fn round_trip_preserves_ids_revision_names_pixels_and_id_high_water() {
    let original = fixture();
    let mut restored = roko_io::read_project(Cursor::new(bytes(&original))).unwrap();
    assert_eq!(restored.id(), original.id());
    assert_eq!((restored.width(), restored.height()), (2, 1));
    assert_eq!(restored.revision(), 3);
    assert_eq!(restored.last_layer_id(), 2);
    assert_eq!(restored.layers(), original.layers());
    assert!(!restored.can_undo());
    assert!(!restored.can_redo());
    assert_eq!(
        restored.apply(
            3,
            vec![Command::CreateLayer {
                id: 2,
                name: "reused".into()
            }]
        ),
        Err(roko_core::Error::InvalidLayerId(2))
    );
    assert_eq!(bytes(&restored), bytes(&original));
}

#[test]
fn rejects_unknown_versions_oversized_headers_truncation_and_trailing_data() {
    let data = bytes(&fixture());
    for length in [0, 7, 8, 11, 15, data.len() - 1] {
        assert!(roko_io::read_project(Cursor::new(&data[..length])).is_err());
    }
    let mut unknown = data.clone();
    unknown[8..12].copy_from_slice(&99u32.to_le_bytes());
    assert!(matches!(
        roko_io::read_project(Cursor::new(unknown)),
        Err(roko_io::Error::Format("unsupported version"))
    ));
    let mut large = data.clone();
    large[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        roko_io::read_project(Cursor::new(large)),
        Err(roko_io::Error::Format("metadata limit"))
    ));
    let mut trailing = data.clone();
    trailing.push(0);
    assert!(matches!(
        roko_io::read_project(Cursor::new(trailing)),
        Err(roko_io::Error::Format("trailing bytes"))
    ));
    let mut wrong_magic = data;
    wrong_magic[0] = 0;
    assert!(matches!(
        roko_io::read_project(Cursor::new(wrong_magic)),
        Err(roko_io::Error::Format("magic"))
    ));
}

fn raw_project(metadata: serde_json::Value, pixels: &[u8]) -> Vec<u8> {
    let json = serde_json::to_vec(&metadata).unwrap();
    let mut file = b"ROKO2D\r\n".to_vec();
    file.extend(1u32.to_le_bytes());
    file.extend((json.len() as u32).to_le_bytes());
    file.extend(json);
    file.extend(pixels);
    file
}

#[test]
fn rejects_invalid_restored_dimensions_ids_and_unknown_fields() {
    let base = serde_json::json!({"document_id":"id","width":1,"height":1,"revision":0,
        "last_layer_id":1,"layers":[{"id":1,"name":"a"}]});
    let mut dimensions = base.clone();
    dimensions["width"] = u32::MAX.into();
    assert!(matches!(
        roko_io::read_project(Cursor::new(raw_project(dimensions, &[]))),
        Err(roko_io::Error::Core(roko_core::Error::Dimensions))
    ));
    let mut duplicate = base.clone();
    duplicate["layers"] = serde_json::json!([{"id":1,"name":"a"},{"id":1,"name":"b"}]);
    assert!(matches!(
        roko_io::read_project(Cursor::new(raw_project(duplicate, &[0; 8]))),
        Err(roko_io::Error::Core(roko_core::Error::InvalidLayerId(1)))
    ));
    let mut highwater = base.clone();
    highwater["last_layer_id"] = 0.into();
    assert!(roko_io::read_project(Cursor::new(raw_project(highwater, &[0; 4]))).is_err());
    let mut extra = base;
    extra["unexpected"] = true.into();
    assert!(matches!(
        roko_io::read_project(Cursor::new(raw_project(extra, &[0; 4]))),
        Err(roko_io::Error::Json(_))
    ));
}

#[test]
fn disk_save_replaces_existing_project_and_reopens_exactly() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("fixture.roko");
    let mut doc = fixture();
    roko_io::save_project(&path, &doc).unwrap();
    doc.apply(
        3,
        vec![Command::WritePixels {
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![1, 2, 3, 4],
        }],
    )
    .unwrap();
    roko_io::save_project(&path, &doc).unwrap();
    assert_eq!(roko_io::load_project(path).unwrap().layers(), doc.layers());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn exported_png_decodes_to_expected_rgba_and_srgb_metadata() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("fixture.png");
    roko_io::export_png(&path, &fixture()).unwrap();
    let decoder = png::Decoder::new(Cursor::new(std::fs::read(&path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    assert!(reader.info().srgb.is_some());
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (2, 1));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    assert_eq!(&pixels[..info.buffer_size()], &[255, 0, 0, 255, 0, 0, 0, 0]);
    // Export must not flatten or discard the editable project's hidden RGB.
    assert_eq!(&fixture().layer(1).unwrap().pixels()[4..], &[17, 29, 43, 0]);
}
