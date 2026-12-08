use roko_core::{Command, Document, Error, Rect};
use roko_tools::Stroke;

fn document() -> Document {
    let mut document = Document::new("stroke".into(), 8, 8).unwrap();
    document
        .apply(
            0,
            vec![
                Command::CreateLayer {
                    id: 1,
                    name: "paint".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 8,
                        height: 8,
                    },
                    rgba: [17, 29, 43, 0].repeat(64),
                },
            ],
        )
        .unwrap();
    document
}

#[test]
fn diagonal_interpolation_preserves_untouched_pixels_and_is_one_undo_group() {
    let mut document = document();
    let original = document.layers()[0].pixels().to_vec();
    let mut stroke = Stroke::new(8, 8, 1, [200, 80, 30, 255]).unwrap();
    stroke.sample(0, 0).unwrap();
    stroke.sample(3, 1).unwrap();
    assert_eq!(
        stroke.pixels().collect::<Vec<_>>(),
        vec![(0, 0), (1, 0), (2, 1), (3, 1)]
    );
    document.apply(1, stroke.finish().unwrap()).unwrap();
    for y in 0..8 {
        for x in 0..8 {
            let offset = (y * 8 + x) * 4;
            let expected = if [(0, 0), (1, 0), (2, 1), (3, 1)].contains(&(x, y)) {
                [200, 80, 30, 255]
            } else {
                [17, 29, 43, 0]
            };
            assert_eq!(
                &document.layers()[0].pixels()[offset..offset + 4],
                &expected
            );
        }
    }
    let painted = document.layers()[0].pixels().to_vec();
    document.undo(2).unwrap();
    assert_eq!(document.layers()[0].pixels(), original);
    document.redo(3).unwrap();
    assert_eq!(document.layers()[0].pixels(), painted);
}

#[test]
fn eraser_clears_exact_selected_pixels_without_filling_gaps_or_connecting_lifted_segments() {
    let mut document = document();
    let mut stroke = Stroke::new(8, 8, 1, [0; 4]).unwrap();
    stroke.sample(0, 0).unwrap();
    stroke.lift();
    stroke.sample(7, 7).unwrap();
    document.apply(1, stroke.finish().unwrap()).unwrap();
    assert_eq!(&document.layers()[0].pixels()[..4], &[0; 4]);
    assert_eq!(&document.layers()[0].pixels()[252..], &[0; 4]);
    assert_eq!(&document.layers()[0].pixels()[4..8], &[17, 29, 43, 0]);
}

#[test]
fn stroke_run_and_pixel_limits_reject_whole_gesture_and_never_clip_invalid_coordinates() {
    assert!(matches!(
        Stroke::new(0, 8, 1, [0; 4]),
        Err(Error::Dimensions)
    ));
    let mut runs = Stroke::new(1024, 1024, 1, [255; 4]).unwrap();
    for y in 0..129 {
        runs.lift();
        runs.sample(0, y).unwrap();
    }
    assert_eq!(runs.finish(), Err(Error::Limit));
    let mut pixels = Stroke::new(1024, 1024, 1, [255; 4]).unwrap();
    for y in 0..64 {
        pixels.lift();
        pixels.sample(0, y).unwrap();
        pixels.sample(1023, y).unwrap();
    }
    assert_eq!(pixels.sample(1023, 64), Err(Error::Limit));
    assert_eq!(pixels.finish(), Err(Error::Limit));
    let mut bounded = Stroke::new(8, 8, 1, [1; 4]).unwrap();
    bounded.sample(0, 0).unwrap();
    assert_eq!(bounded.sample(8, 0), Err(Error::InvalidRect));
    bounded.sample(7, 7).unwrap();
    assert_eq!(bounded.pixels().count(), 2);
}
