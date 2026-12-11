use roko_core::{Command, DEFAULT_PALETTE, Document, Error, MAX_PALETTE_COLORS, Rect};

fn palette(colors: &[[u8; 4]]) -> Command {
    Command::SetPalette {
        colors: colors.to_vec(),
    }
}

#[test]
fn exact_palette_and_pixels_share_atomic_history_with_reverse_order() {
    let mut document = Document::new("palette".into(), 1, 1).unwrap();
    assert_eq!(document.palette(), DEFAULT_PALETTE);
    let colors = [[7, 8, 9, 0], [1, 2, 3, 128], [7, 8, 9, 0]];
    document
        .apply(
            0,
            vec![
                palette(&colors),
                Command::CreateLayer {
                    id: 1,
                    name: "layer".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 1,
                    },
                    rgba: vec![11, 12, 13, 0],
                },
                palette(&[]),
            ],
        )
        .unwrap();
    assert!(document.palette().is_empty());
    assert_eq!(document.layer(1).unwrap().pixels(), [11, 12, 13, 0]);
    document.undo(1).unwrap();
    assert_eq!(document.palette(), DEFAULT_PALETTE);
    assert!(document.layers().is_empty());
    document.redo(2).unwrap();
    assert!(document.palette().is_empty());
    assert_eq!(document.layer(1).unwrap().pixels(), [11, 12, 13, 0]);
    document.apply(3, vec![palette(&colors)]).unwrap();
    assert_eq!(document.palette(), colors);
    document.undo(4).unwrap();
    assert!(document.palette().is_empty());
    document.redo(5).unwrap();
    assert_eq!(document.palette(), colors);
}

#[test]
fn failed_batches_stale_and_limits_preserve_palette_revision_and_redo() {
    let mut document = Document::new("palette".into(), 1, 1).unwrap();
    document.apply(0, vec![palette(&[[1, 2, 3, 4]])]).unwrap();
    document.undo(1).unwrap();
    let invalid = vec![
        palette(&[]),
        Command::WritePixels {
            layer: 99,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![0; 4],
        },
    ];
    assert!(matches!(
        document.apply(2, invalid),
        Err(Error::MissingLayer(99))
    ));
    assert!(matches!(
        document.apply(2, vec![palette(&vec![[0; 4]; MAX_PALETTE_COLORS + 1])]),
        Err(Error::Limit)
    ));
    assert!(matches!(
        document.apply(0, vec![palette(&[])]),
        Err(Error::StaleRevision { .. })
    ));
    assert_eq!(document.palette(), DEFAULT_PALETTE);
    assert_eq!(document.revision(), 2);
    assert!(document.can_redo());
    document.redo(2).unwrap();
    assert_eq!(document.palette(), [[1, 2, 3, 4]]);
}

#[test]
fn maximum_palette_empty_palette_and_identity_follow_batch_semantics() {
    let mut document = Document::new("palette".into(), 1, 1).unwrap();
    let colors: Vec<_> = (0..=255).map(|v| [v, 255 - v, 17, v]).collect();
    document.apply(0, vec![palette(&colors)]).unwrap();
    document.apply(1, vec![palette(&colors)]).unwrap();
    document.undo(2).unwrap();
    assert_eq!(document.palette(), colors);
    document.undo(3).unwrap();
    assert_eq!(document.palette(), DEFAULT_PALETTE);
    document.redo(4).unwrap();
    document.apply(5, vec![palette(&[])]).unwrap();
    assert!(document.palette().is_empty());
    assert!(!document.can_redo());
    document.undo(6).unwrap();
    assert_eq!(document.palette(), colors);
}

#[test]
fn restored_palette_validates_limits_and_exhausted_revision_cannot_mutate() {
    assert!(matches!(
        Document::from_parts_with_palette("p".into(), 1, 1, 0, 0, vec![], vec![[0; 4]; 257]),
        Err(Error::Limit)
    ));
    let colors = vec![[7, 8, 9, 0]];
    let mut document =
        Document::from_parts_with_palette("p".into(), 1, 1, u64::MAX, 0, vec![], colors.clone())
            .unwrap();
    assert!(matches!(
        document.apply(u64::MAX, vec![palette(&[])]),
        Err(Error::RevisionExhausted)
    ));
    assert_eq!(document.palette(), colors);
    assert!(!document.can_undo());
}
