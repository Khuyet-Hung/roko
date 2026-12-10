use roko_core::{Command, Document, Rect};
use roko_tools::resize_region_to;

#[test]
fn moved_destination_preserves_snapshot_overlap_holes_hidden_rgba_and_undo() {
    for (destination, order) in [
        (
            Rect {
                x: 0,
                y: 0,
                width: 4,
                height: 2,
            },
            [5, 5, 6, 6, 5, 5, 6, 6, 8, 9, 10, 11],
        ),
        (
            Rect {
                x: 3,
                y: 2,
                width: 1,
                height: 1,
            },
            [0, 1, 2, 3, 4, 12, 12, 7, 8, 9, 10, 6],
        ),
    ] {
        let raw: Vec<u8> = (0..12u8)
            .flat_map(|i| [i, i + 10, i + 20, if i == 6 { 0 } else { 128 }])
            .collect();
        let mut doc = Document::new("to".into(), 4, 3).unwrap();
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
                    rgba: raw.clone(),
                },
            ],
        )
        .unwrap();
        let plan = resize_region_to(
            &doc,
            1,
            Rect {
                x: 1,
                y: 1,
                width: 2,
                height: 1,
            },
            destination,
        )
        .unwrap();
        let expected: Vec<u8> = order
            .into_iter()
            .flat_map(|i| {
                if i == 12 {
                    [0; 4]
                } else {
                    raw[i * 4..i * 4 + 4].try_into().unwrap()
                }
            })
            .collect();
        doc.apply(1, vec![plan.command.unwrap()]).unwrap();
        assert_eq!(doc.layers()[0].pixels(), expected);
        doc.undo(2).unwrap();
        assert_eq!(doc.layers()[0].pixels(), raw);
        assert!(
            resize_region_to(
                &doc,
                1,
                Rect {
                    x: 1,
                    y: 1,
                    width: 2,
                    height: 1
                },
                Rect {
                    x: u32::MAX,
                    y: 0,
                    width: 2,
                    height: 1
                }
            )
            .is_err()
        );
    }
}
