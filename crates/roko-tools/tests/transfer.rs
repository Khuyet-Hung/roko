use roko_core::{Command, Document, Error, Rect};
use roko_tools::{RasterBlock, clear_region, copy_region, cut_paste_region, paste_region};

fn color(index: u8) -> [u8; 4] {
    [
        index,
        index + 16,
        index + 32,
        if index.is_multiple_of(2) { 0 } else { 128 },
    ]
}
fn original() -> Vec<u8> {
    (0..15).flat_map(color).collect()
}
fn source() -> Document {
    let mut doc = Document::new("transfer".into(), 5, 3).unwrap();
    doc.apply(
        0,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "source".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 5,
                    height: 3,
                },
                rgba: original(),
            },
            Command::CreateLayer {
                id: 2,
                name: "destination".into(),
            },
        ],
    )
    .unwrap();
    doc
}

#[test]
fn overlapping_move_uses_original_source_and_one_undo_preserving_other_pixels() {
    let mut doc = source();
    let region = Rect {
        x: 0,
        y: 0,
        width: 3,
        height: 2,
    };
    let (commands, changed_pixels) = cut_paste_region(&doc, 1, region, 1, 1, 1).unwrap();
    assert_eq!(changed_pixels, 10);
    doc.apply(1, commands).unwrap();
    let indices = [
        None,
        None,
        None,
        Some(3),
        Some(4),
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(9),
        Some(10),
        Some(5),
        Some(6),
        Some(7),
        Some(14),
    ];
    let expected: Vec<u8> = indices
        .into_iter()
        .flat_map(|index| index.map_or([0; 4], color))
        .collect();
    assert_eq!(doc.layers()[0].pixels(), expected);
    assert_eq!(doc.layers()[1].pixels(), [0; 60]);
    doc.undo(2).unwrap();
    assert_eq!(doc.layers()[0].pixels(), original());
    doc.redo(3).unwrap();
    assert_eq!(doc.layers()[0].pixels(), expected);
}

#[test]
fn copy_clear_and_cross_layer_paste_preserve_exact_hidden_bytes() {
    let mut doc = source();
    let region = Rect {
        x: 1,
        y: 0,
        width: 2,
        height: 2,
    };
    let block = copy_region(&doc, 1, region).unwrap();
    assert_eq!((block.width, block.height), (2, 2));
    assert_eq!(
        &*block.rgba,
        [1, 2, 6, 7].into_iter().flat_map(color).collect::<Vec<_>>()
    );
    assert_eq!(doc.revision(), 1);
    let plan = paste_region(&doc, 2, &block, 3, 1).unwrap();
    assert_eq!(plan.changed_pixels, 4);
    doc.apply(1, vec![plan.command.unwrap()]).unwrap();
    assert_eq!(doc.layers()[0].pixels(), original());
    let expected: Vec<u8> = (0..15)
        .flat_map(|index| match index {
            8 => color(1),
            9 => color(2),
            13 => color(6),
            14 => color(7),
            _ => [0; 4],
        })
        .collect();
    assert_eq!(doc.layers()[1].pixels(), expected);
    let plan = clear_region(&doc, 1, region).unwrap();
    assert_eq!(plan.changed_pixels, 4);
    doc.apply(2, vec![plan.command.unwrap()]).unwrap();
    for index in [1, 2, 6, 7] {
        assert_eq!(&doc.layers()[0].pixels()[index * 4..index * 4 + 4], [0; 4]);
    }
    assert_eq!(doc.layers()[1].pixels(), expected);
}

#[test]
fn no_op_and_invalid_transfer_leave_the_document_unchanged() {
    let doc = source();
    let region = Rect {
        x: 0,
        y: 0,
        width: 3,
        height: 2,
    };
    assert!(
        cut_paste_region(&doc, 1, region, 1, 0, 0)
            .unwrap()
            .0
            .is_empty()
    );
    let block = copy_region(&doc, 1, region).unwrap();
    assert!(
        paste_region(&doc, 1, &block, 0, 0)
            .unwrap()
            .command
            .is_none()
    );
    assert!(clear_region(&doc, 2, region).unwrap().command.is_none());
    assert!(matches!(
        copy_region(&doc, 3, region),
        Err(Error::MissingLayer(3))
    ));
    for bad in [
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
        assert!(matches!(copy_region(&doc, 1, bad), Err(Error::InvalidRect)));
    }
    assert!(matches!(
        cut_paste_region(&doc, 1, region, 1, 3, 2),
        Err(Error::InvalidRect)
    ));
    assert!(matches!(
        paste_region(&doc, 1, &block, u32::MAX, 0),
        Err(Error::InvalidRect)
    ));
    let malformed = RasterBlock {
        width: 1,
        height: 1,
        rgba: vec![1, 2, 3].into(),
    };
    assert!(matches!(
        paste_region(&doc, 1, &malformed, 0, 0),
        Err(Error::BufferLength {
            expected: 4,
            actual: 3
        })
    ));
    assert_eq!(doc.revision(), 1);
    assert_eq!(doc.layers()[0].pixels(), original());
}

#[test]
fn maximum_clipboard_payload_stays_at_four_mib() {
    let mut doc = Document::new("maximum".into(), 1024, 1024).unwrap();
    doc.apply(
        0,
        vec![Command::CreateLayer {
            id: 1,
            name: "base".into(),
        }],
    )
    .unwrap();
    let block = copy_region(
        &doc,
        1,
        Rect {
            x: 0,
            y: 0,
            width: 1024,
            height: 1024,
        },
    )
    .unwrap();
    assert_eq!(block.rgba.len(), 4 * 1024 * 1024);
    assert!(
        paste_region(&doc, 1, &block, 0, 0)
            .unwrap()
            .command
            .is_none()
    );
}

#[test]
fn cut_paste_between_layers_is_one_batch_and_one_undo() {
    let mut doc = source();
    let region = Rect {
        x: 1,
        y: 0,
        width: 2,
        height: 2,
    };
    let (commands, count) = cut_paste_region(&doc, 1, region, 2, 3, 1).unwrap();
    assert_eq!(commands.len(), 2);
    assert_eq!(count, 8);
    doc.apply(1, commands).unwrap();
    let mut expected = original();
    for index in [1, 2, 6, 7] {
        expected[index * 4..index * 4 + 4].fill(0);
    }
    assert_eq!(doc.layers()[0].pixels(), expected);
    let target: Vec<u8> = (0..15)
        .flat_map(|index| match index {
            8 => color(1),
            9 => color(2),
            13 => color(6),
            14 => color(7),
            _ => [0; 4],
        })
        .collect();
    assert_eq!(doc.layers()[1].pixels(), target);
    doc.undo(2).unwrap();
    assert_eq!(doc.layers()[0].pixels(), original());
    assert_eq!(doc.layers()[1].pixels(), [0; 60]);
}
