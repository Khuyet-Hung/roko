use roko_core::{Command, Document, Error, Rect};
use roko_tools::resize_region;

fn region() -> Rect {
    Rect {
        x: 1,
        y: 1,
        width: 3,
        height: 2,
    }
}
fn pixels() -> Vec<u8> {
    (0..20u8)
        .flat_map(|i| [i, i + 21, i + 47, if i.is_multiple_of(3) { 0 } else { 128 }])
        .collect()
}
fn document() -> Document {
    let mut doc = Document::new("resize".into(), 5, 4).unwrap();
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
                    width: 5,
                    height: 4,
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
fn enlarge_shrink_and_mixed_axes_match_explicit_center_sample_oracles_and_undo() {
    for (width, height, order, changed) in [
        (
            4,
            3,
            [
                0, 1, 2, 3, 4, 5, 6, 7, 7, 8, 10, 11, 12, 12, 13, 15, 11, 12, 12, 13,
            ],
            8,
        ),
        (
            2,
            1,
            [
                0, 1, 2, 3, 4, 5, 11, 13, 20, 9, 10, 20, 20, 20, 14, 15, 16, 17, 18, 19,
            ],
            6,
        ),
        (
            1,
            1,
            [
                0, 1, 2, 3, 4, 5, 12, 20, 20, 9, 10, 20, 20, 20, 14, 15, 16, 17, 18, 19,
            ],
            6,
        ),
        (
            1,
            3,
            [
                0, 1, 2, 3, 4, 5, 7, 20, 20, 9, 10, 12, 20, 20, 14, 15, 12, 17, 18, 19,
            ],
            7,
        ),
    ] {
        let mut doc = document();
        let original = pixels();
        let plan = resize_region(&doc, 1, region(), width, height).unwrap();
        assert_eq!(
            plan.destination,
            Rect {
                width,
                height,
                ..region()
            }
        );
        assert_eq!(plan.changed_pixels, changed);
        assert_eq!(doc.layers()[0].pixels(), original);
        let expected: Vec<u8> = order
            .into_iter()
            .flat_map(|i| {
                if i == 20 {
                    [0; 4]
                } else {
                    original[i * 4..i * 4 + 4].try_into().unwrap()
                }
            })
            .collect();
        doc.apply(1, vec![plan.command.unwrap()]).unwrap();
        assert_eq!(doc.layers()[0].pixels(), expected);
        assert_eq!(doc.layers()[1].pixels(), [0; 80]);
        doc.undo(2).unwrap();
        assert_eq!(doc.layers()[0].pixels(), original);
        doc.redo(3).unwrap();
        assert_eq!(doc.layers()[0].pixels(), expected);
    }
}

#[test]
fn identity_blank_and_same_bytes_are_no_ops_and_even_ties_pick_larger_index() {
    let mut doc = document();
    for (layer, width, height) in [(1, 3, 2), (2, 1, 3), (2, 4, 3)] {
        let plan = resize_region(&doc, layer, region(), width, height).unwrap();
        assert!(plan.command.is_none());
        assert_eq!(plan.changed_pixels, 0);
    }
    let plan = resize_region(
        &doc,
        1,
        Rect {
            x: 1,
            y: 1,
            width: 4,
            height: 1,
        },
        2,
        1,
    )
    .unwrap();
    doc.apply(1, vec![plan.command.unwrap()]).unwrap();
    assert_eq!(
        &doc.layers()[0].pixels()[24..32],
        &pixels()[28..32]
            .iter()
            .chain(pixels()[36..40].iter())
            .copied()
            .collect::<Vec<_>>()
    );
}

#[test]
fn invalid_dimensions_source_destination_overflow_or_layer_never_change_pixels() {
    let doc = document();
    for (region, width, height) in [
        (region(), 0, 1),
        (region(), 1, 0),
        (region(), u32::MAX, 1),
        (region(), 1, u32::MAX),
        (region(), 5, 2),
        (region(), 3, 4),
        (
            Rect {
                x: u32::MAX,
                y: 0,
                width: 2,
                height: 1,
            },
            1,
            1,
        ),
        (
            Rect {
                width: 0,
                ..region()
            },
            1,
            1,
        ),
        (
            Rect {
                x: 4,
                y: 3,
                width: 2,
                height: 1,
            },
            1,
            1,
        ),
    ] {
        assert!(matches!(
            resize_region(&doc, 1, region, width, height),
            Err(Error::InvalidRect)
        ));
    }
    assert!(matches!(
        resize_region(&doc, 3, region(), 1, 1),
        Err(Error::MissingLayer(3))
    ));
    assert_eq!(doc.layers()[0].pixels(), pixels());
    assert_eq!(doc.revision(), 1);
}

#[test]
fn one_pixel_expands_to_bounded_full_canvas_and_preserves_hidden_rgb() {
    let mut doc = Document::new("max".into(), 1024, 1024).unwrap();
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
                    width: 1,
                    height: 1,
                },
                rgba: vec![7, 8, 9, 0],
            },
        ],
    )
    .unwrap();
    let plan = resize_region(
        &doc,
        1,
        Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        1024,
        1024,
    )
    .unwrap();
    assert_eq!(plan.changed_pixels, 1024 * 1024 - 1);
    let Command::WritePixels { rgba, .. } = plan.command.unwrap() else {
        panic!("pixels")
    };
    assert_eq!(rgba.len(), 4 * 1024 * 1024);
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [7, 8, 9, 0])
    );
}
