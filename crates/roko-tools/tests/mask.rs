use roko_core::{Command, Document, Error, Rect};
use roko_tools::{Stroke, flood_fill_in};

fn document() -> Document {
    let mut doc = Document::new("mask".into(), 5, 5).unwrap();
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
                    height: 5,
                },
                rgba: [7, 8, 9, 0].repeat(25),
            },
        ],
    )
    .unwrap();
    doc
}

fn region() -> Rect {
    Rect {
        x: 1,
        y: 1,
        width: 3,
        height: 3,
    }
}

#[test]
fn stroke_clips_every_interpolated_pixel_and_eraser_preserves_hidden_rgb_outside() {
    for color in [[200, 30, 50, 128], [0; 4]] {
        let mut doc = document();
        let mut stroke = Stroke::new(5, 5, 1, color)
            .unwrap()
            .with_region(Some(region()))
            .unwrap();
        stroke.sample(0, 0).unwrap();
        stroke.sample(4, 4).unwrap();
        assert_eq!(
            stroke.pixels().collect::<Vec<_>>(),
            vec![(1, 1), (2, 2), (3, 3)]
        );
        doc.apply(1, stroke.finish().unwrap()).unwrap();
        for y in 0..5 {
            for x in 0..5 {
                let expected = if x == y && (1..4).contains(&x) {
                    color
                } else {
                    [7, 8, 9, 0]
                };
                assert_eq!(
                    &doc.layers()[0].pixels()[(y * 5 + x) * 4..(y * 5 + x + 1) * 4],
                    expected
                );
            }
        }
        doc.undo(2).unwrap();
        assert_eq!(doc.layers()[0].pixels(), [7, 8, 9, 0].repeat(25));
        doc.redo(3).unwrap();
        assert_eq!(&doc.layers()[0].pixels()[48..52], color);
    }
}

#[test]
fn flood_cannot_use_paths_outside_mask_to_join_disconnected_parts() {
    let mut doc = document();
    doc.apply(
        1,
        vec![Command::WritePixels {
            layer: 1,
            rect: Rect {
                x: 2,
                y: 1,
                width: 1,
                height: 3,
            },
            rgba: [0, 0, 0, 255].repeat(3),
        }],
    )
    .unwrap();
    let plan = flood_fill_in(&doc, 1, 1, 2, [20, 30, 40, 128], Some(region())).unwrap();
    assert_eq!(plan.changed_pixels, 3);
    doc.apply(2, vec![plan.command.unwrap()]).unwrap();
    for y in 0..5 {
        for x in 0..5 {
            let expected = if x == 1 && (1..4).contains(&y) {
                [20, 30, 40, 128]
            } else if x == 2 && (1..4).contains(&y) {
                [0, 0, 0, 255]
            } else {
                [7, 8, 9, 0]
            };
            assert_eq!(
                &doc.layers()[0].pixels()[(y * 5 + x) * 4..(y * 5 + x + 1) * 4],
                expected
            );
        }
    }
}

#[test]
fn invalid_masks_and_outside_seeds_are_rejected_before_same_color_no_op() {
    let doc = document();
    for rect in [
        Rect {
            x: 1,
            y: 1,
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
            y: 4,
            width: 1,
            height: 2,
        },
    ] {
        assert!(matches!(
            flood_fill_in(&doc, 1, 1, 1, [7, 8, 9, 0], Some(rect)),
            Err(Error::InvalidRect)
        ));
        assert!(matches!(
            Stroke::new(5, 5, 1, [0; 4])
                .unwrap()
                .with_region(Some(rect)),
            Err(Error::InvalidRect)
        ));
    }
    assert!(matches!(
        flood_fill_in(&doc, 1, 0, 0, [7, 8, 9, 0], Some(region())),
        Err(Error::InvalidRect)
    ));
    let noop = flood_fill_in(&doc, 1, 1, 1, [7, 8, 9, 0], Some(region())).unwrap();
    assert_eq!(noop.changed_pixels, 0);
    assert!(noop.command.is_none());
    assert_eq!(doc.revision(), 1);
}
