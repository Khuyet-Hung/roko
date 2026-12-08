use roko_core::{Command, Document, Error, Rect};
use roko_tools::{FlipAxis, flip_region};

fn pixels() -> Vec<u8> {
    (0..12u8)
        .flat_map(|value| {
            [
                value,
                value + 13,
                value + 29,
                if value.is_multiple_of(3) { 0 } else { 128 },
            ]
        })
        .collect()
}
fn region() -> Rect {
    Rect {
        x: 1,
        y: 0,
        width: 3,
        height: 2,
    }
}
fn document() -> Document {
    let mut doc = Document::new("flip".into(), 4, 3).unwrap();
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
fn both_axes_match_independent_permutations_and_preserve_hidden_rgb_layers_and_history() {
    for (axis, permutation, count) in [
        (
            FlipAxis::Horizontal,
            [0, 3, 2, 1, 4, 7, 6, 5, 8, 9, 10, 11],
            4,
        ),
        (
            FlipAxis::Vertical,
            [0, 5, 6, 7, 4, 1, 2, 3, 8, 9, 10, 11],
            6,
        ),
    ] {
        let mut doc = document();
        let original = pixels();
        let plan = flip_region(&doc, 1, region(), axis).unwrap();
        assert_eq!(plan.changed_pixels, count);
        assert_eq!(doc.revision(), 1);
        doc.apply(1, vec![plan.command.unwrap()]).unwrap();
        let expected: Vec<u8> = permutation
            .iter()
            .flat_map(|index| original[index * 4..index * 4 + 4].iter().copied())
            .collect();
        assert_eq!(doc.layers()[0].pixels(), expected);
        assert_eq!(doc.layers()[1].pixels(), [0; 48]);
        doc.undo(2).unwrap();
        assert_eq!(doc.layers()[0].pixels(), original);
        doc.redo(3).unwrap();
        assert_eq!(doc.layers()[0].pixels(), expected);
        let back = flip_region(&doc, 1, region(), axis).unwrap();
        doc.apply(4, vec![back.command.unwrap()]).unwrap();
        assert_eq!(doc.layers()[0].pixels(), original);
    }
}

#[test]
fn no_op_and_invalid_rectangles_leave_the_source_unchanged() {
    let doc = document();
    for axis in [FlipAxis::Horizontal, FlipAxis::Vertical] {
        let plan = flip_region(
            &doc,
            1,
            Rect {
                x: 3,
                y: 2,
                width: 1,
                height: 1,
            },
            axis,
        )
        .unwrap();
        assert!(plan.command.is_none());
        assert_eq!(plan.changed_pixels, 0);
        let plan = flip_region(&doc, 2, region(), axis).unwrap();
        assert!(plan.command.is_none());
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
                width: 1,
                height: 2,
            },
        ] {
            assert!(matches!(
                flip_region(&doc, 1, rect, axis),
                Err(Error::InvalidRect)
            ));
        }
    }
    assert!(matches!(
        flip_region(&doc, 3, region(), FlipAxis::Horizontal),
        Err(Error::MissingLayer(3))
    ));
    assert_eq!(doc.revision(), 1);
    assert_eq!(doc.layers()[0].pixels(), pixels());
}
