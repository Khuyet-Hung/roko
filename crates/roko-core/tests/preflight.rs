use roko_core::{Command, Document, Error, Rect};

#[test]
fn preflight_shares_apply_validation_and_never_changes_pixels_or_history() {
    let mut doc = Document::new("preflight".into(), 1, 1).unwrap();
    let commands = vec![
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
    ];
    doc.validate_batch(0, &commands).unwrap();
    assert_eq!(doc.revision(), 0);
    assert!(doc.layers().is_empty());
    doc.apply(0, commands).unwrap();
    doc.undo(1).unwrap();
    assert!(doc.can_redo());
    let invalid = vec![
        Command::CreateLayer {
            id: 2,
            name: "new".into(),
        },
        Command::WritePixels {
            layer: 2,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![1, 2, 3],
        },
    ];
    assert!(matches!(
        doc.validate_batch(2, &invalid),
        Err(Error::BufferLength { .. })
    ));
    assert!(doc.apply(2, invalid).is_err());
    assert!(doc.layers().is_empty());
    assert_eq!(doc.revision(), 2);
    assert!(doc.can_redo());
    doc.redo(2).unwrap();
    assert_eq!(doc.layers()[0].pixels(), [7, 8, 9, 0]);
}
