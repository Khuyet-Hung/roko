use std::io::Cursor;

const FIXTURES: [&[u8]; 4] = [
    include_bytes!("../../../tests/fixtures/projects/v1.roko"),
    include_bytes!("../../../tests/fixtures/projects/v2.roko"),
    include_bytes!("../../../tests/fixtures/projects/v3.roko"),
    include_bytes!("../../../tests/fixtures/projects/v4.roko"),
];

fn assert_expected(document: &roko_core::Document, version: usize) {
    assert_eq!(document.id(), "golden");
    assert_eq!(
        (document.width(), document.height(), document.revision()),
        (2, 1, 7)
    );
    assert_eq!(document.last_layer_id(), 5);
    assert_eq!(document.frames().len(), if version >= 3 { 2 } else { 1 });
    assert_eq!(document.last_frame_id(), if version >= 3 { 12 } else { 1 });
    let frame = &document.frames()[0];
    assert_eq!(frame.id(), if version >= 3 { 4 } else { 1 });
    assert_eq!(frame.duration_ms(), if version >= 3 { 75 } else { 100 });
    assert_eq!(frame.layers()[0].id(), 3);
    assert_eq!(frame.layers()[0].name(), "nét");
    assert_eq!(frame.layers()[0].pixels(), [1, 2, 3, 0, 255, 0, 0, 255]);
    if version >= 3 {
        assert_eq!(document.frames()[1].id(), 9);
        assert_eq!(document.frames()[1].duration_ms(), 130);
        assert_eq!(
            document.frames()[1].layers()[0].pixels(),
            [0, 255, 0, 128, 7, 8, 9, 0]
        );
    }
    if version >= 2 {
        assert_eq!(
            document.palette(),
            [[7, 8, 9, 0], [255, 0, 0, 255], [0, 255, 0, 128]]
        );
    } else {
        assert_eq!(document.palette(), roko_core::DEFAULT_PALETTE);
    }
    if version == 4 {
        assert_eq!(document.last_tag_id(), 8);
        assert_eq!(
            document.tags(),
            [roko_core::Tag {
                id: 6,
                name: "đi".into(),
                start_frame: 4,
                end_frame: 9
            }]
        );
    } else {
        assert!(document.tags().is_empty());
    }
    assert!(!document.can_undo());
    assert!(!document.can_redo());
}

#[test]
fn committed_legacy_and_current_binaries_preserve_independent_expected_content() {
    for (index, fixture) in FIXTURES.iter().enumerate() {
        let document = roko_io::read_project(Cursor::new(fixture)).unwrap();
        assert_expected(&document, index + 1);
        let mut rewritten = Vec::new();
        roko_io::write_project(&mut rewritten, &document).unwrap();
        assert_eq!(&rewritten[8..12], &4_u32.to_le_bytes());
        assert_expected(
            &roko_io::read_project(Cursor::new(rewritten)).unwrap(),
            index + 1,
        );
    }
}

#[test]
fn every_truncation_unknown_version_and_trailing_payload_is_rejected() {
    for fixture in FIXTURES {
        for length in 0..fixture.len() {
            assert!(
                roko_io::read_project(Cursor::new(&fixture[..length])).is_err(),
                "length {length}"
            );
        }
        let mut invalid = fixture.to_vec();
        invalid[8..12].copy_from_slice(&5_u32.to_le_bytes());
        assert!(roko_io::read_project(Cursor::new(invalid)).is_err());
        let mut trailing = fixture.to_vec();
        trailing.push(0);
        assert!(roko_io::read_project(Cursor::new(trailing)).is_err());
    }
}
