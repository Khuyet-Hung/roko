use roko_core::{Command, Document, Error, Rect};
use roko_tools::{RotationDirection, rotate_region};

fn region() -> Rect {
    Rect {
        x: 1,
        y: 0,
        width: 3,
        height: 2,
    }
}

fn pixels() -> Vec<u8> {
    (0..12u8)
        .flat_map(|i| [i, i + 13, i + 29, if i % 3 == 0 { 0 } else { 128 }])
        .collect()
}

fn document() -> Document {
    let mut doc = Document::new("rotate".into(), 4, 3).unwrap();
    doc.apply(
        0,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "base".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 4,
                    height: 3,
                },
                rgba: pixels(),
            },
            Command::CreateLayer {
                id: 2,
                name: "other".into(),
            },
        ],
    )
    .unwrap();
    doc
}

#[test]
fn rectangular_rotations_match_explicit_oracles_preserve_holes_and_undo_once() {
    for (direction, order, count) in [
        (
            RotationDirection::Clockwise,
            [0, 5, 1, 12, 4, 6, 2, 12, 8, 7, 3, 11],
            8,
        ),
        (
            RotationDirection::Counterclockwise,
            [0, 3, 7, 12, 4, 2, 6, 12, 8, 1, 5, 11],
            7,
        ),
    ] {
        let mut doc = document();
        let plan = rotate_region(&doc, 1, region(), direction).unwrap();
        assert_eq!(
            plan.destination,
            Rect {
                x: 1,
                y: 0,
                width: 2,
                height: 3
            }
        );
        assert_eq!(plan.changed_pixels, count);
        assert_eq!(doc.layers()[0].pixels(), pixels());
        let original = pixels();
        let expected: Vec<u8> = order
            .into_iter()
            .flat_map(|i| {
                if i == 12 {
                    [0; 4]
                } else {
                    original[i * 4..i * 4 + 4].try_into().unwrap()
                }
            })
            .collect();
        doc.apply(1, vec![plan.command.unwrap()]).unwrap();
        assert_eq!(doc.layers()[0].pixels(), expected);
        assert_eq!(doc.layers()[1].pixels(), [0; 48]);
        doc.undo(2).unwrap();
        assert_eq!(doc.layers()[0].pixels(), original);
        doc.redo(3).unwrap();
        assert_eq!(doc.layers()[0].pixels(), expected);
    }
}

#[test]
fn square_inverse_and_four_turns_restore_exact_bytes() {
    let mut doc = document();
    let rect = Rect {
        x: 1,
        y: 1,
        width: 2,
        height: 2,
    };
    for direction in [
        RotationDirection::Clockwise,
        RotationDirection::Counterclockwise,
    ] {
        let plan = rotate_region(&doc, 1, rect, direction).unwrap();
        doc.apply(doc.revision(), vec![plan.command.unwrap()])
            .unwrap();
    }
    assert_eq!(doc.layers()[0].pixels(), pixels());
    for _ in 0..4 {
        let plan = rotate_region(&doc, 1, rect, RotationDirection::Clockwise).unwrap();
        doc.apply(doc.revision(), vec![plan.command.unwrap()])
            .unwrap();
    }
    assert_eq!(doc.layers()[0].pixels(), pixels());
}

#[test]
fn no_op_invalid_source_destination_and_overflow_leave_pixels_unchanged() {
    let doc = document();
    for direction in [
        RotationDirection::Clockwise,
        RotationDirection::Counterclockwise,
    ] {
        for (layer, rect) in [
            (
                1,
                Rect {
                    x: 3,
                    y: 2,
                    width: 1,
                    height: 1,
                },
            ),
            (2, region()),
        ] {
            let plan = rotate_region(&doc, layer, rect, direction).unwrap();
            assert!(plan.command.is_none());
            assert_eq!(plan.changed_pixels, 0);
        }
        for rect in [
            Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 1,
            },
            Rect {
                x: u32::MAX,
                y: 0,
                width: 2,
                height: 1,
            },
            Rect {
                x: 0,
                y: 2,
                width: 2,
                height: 1,
            },
            Rect {
                x: 3,
                y: 0,
                width: 1,
                height: 2,
            },
            Rect {
                x: 0,
                y: 0,
                width: 5,
                height: 1,
            },
        ] {
            assert!(matches!(
                rotate_region(&doc, 1, rect, direction),
                Err(Error::InvalidRect)
            ));
        }
    }
    assert!(matches!(
        rotate_region(&doc, 3, region(), RotationDirection::Clockwise),
        Err(Error::MissingLayer(3))
    ));
    assert_eq!(doc.layers()[0].pixels(), pixels());
    assert_eq!(doc.revision(), 1);
}

#[test]
fn full_canvas_payload_remains_bounded() {
    let mut doc = Document::new("max".into(), 1024, 1024).unwrap();
    doc.apply(
        0,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "max".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                rgba: vec![9, 8, 7, 0],
            },
        ],
    )
    .unwrap();
    let plan = rotate_region(
        &doc,
        1,
        Rect {
            x: 0,
            y: 0,
            width: 1024,
            height: 1024,
        },
        RotationDirection::Clockwise,
    )
    .unwrap();
    let Command::WritePixels { rgba, .. } = plan.command.unwrap() else {
        panic!("pixels")
    };
    assert_eq!(rgba.len(), 4 * 1024 * 1024);
    assert_eq!(plan.changed_pixels, 2);
    assert_eq!(&rgba[1023 * 4..1024 * 4], [9, 8, 7, 0]);
}
