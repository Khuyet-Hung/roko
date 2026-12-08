use roko_core::{
    Command, Document, Error, Layer, MAX_COMMANDS, MAX_DIMENSION, MAX_HISTORY_ENTRIES, Rect,
};

fn new_doc() -> Document {
    Document::new("fixture".into(), 3, 2).unwrap()
}
fn create(id: u64) -> Command {
    Command::CreateLayer {
        id,
        name: format!("Layer {id}"),
    }
}
fn pixel(layer: u64, x: u32, y: u32, rgba: [u8; 4]) -> Command {
    Command::WritePixels {
        layer,
        rect: Rect {
            x,
            y,
            width: 1,
            height: 1,
        },
        rgba: rgba.to_vec(),
    }
}

#[test]
fn pixel_coordinates_and_hidden_rgb_are_exact() {
    let mut doc = new_doc();
    doc.apply(
        0,
        vec![
            create(1),
            pixel(1, 0, 0, [255, 0, 0, 255]),
            pixel(1, 2, 0, [0, 255, 0, 128]),
            pixel(1, 0, 1, [0, 0, 255, 255]),
            pixel(1, 2, 1, [17, 29, 43, 0]),
        ],
    )
    .unwrap();
    assert_eq!(
        doc.layer(1).unwrap().pixels(),
        &[
            255, 0, 0, 255, 0, 0, 0, 0, 0, 255, 0, 128, 0, 0, 255, 255, 0, 0, 0, 0, 17, 29, 43, 0,
        ]
    );
}

#[test]
fn writes_multiple_rows_with_correct_stride() {
    let mut doc = new_doc();
    doc.apply(
        0,
        vec![
            create(1),
            Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 1,
                    y: 0,
                    width: 2,
                    height: 2,
                },
                rgba: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            },
        ],
    )
    .unwrap();
    assert_eq!(
        doc.layer(1).unwrap().pixels(),
        &[
            0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 9, 10, 11, 12, 13, 14, 15, 16,
        ]
    );
}

#[test]
fn invalid_batch_is_atomic_and_preserves_redo_and_id_allocator() {
    let mut doc = new_doc();
    doc.apply(0, vec![create(1)]).unwrap();
    doc.apply(1, vec![pixel(1, 0, 0, [1, 2, 3, 4])]).unwrap();
    doc.undo(2).unwrap();
    let before = doc.layers().to_vec();
    let error = doc.apply(
        3,
        vec![create(2), pixel(1, 0, 0, [9; 4]), pixel(2, 3, 0, [1; 4])],
    );
    assert_eq!(error, Err(Error::InvalidRect));
    assert_eq!(doc.revision(), 3);
    assert_eq!(doc.layers(), before);
    assert_eq!(doc.last_layer_id(), 1);
    assert!(doc.can_redo());
    doc.redo(3).unwrap();
    assert_eq!(&doc.layer(1).unwrap().pixels()[..4], &[1, 2, 3, 4]);
}

#[test]
fn batch_is_one_undo_group_and_overlapping_writes_reverse_in_order() {
    let mut doc = new_doc();
    doc.apply(
        0,
        vec![
            create(1),
            pixel(1, 0, 0, [1; 4]),
            pixel(1, 0, 0, [2; 4]),
            create(2),
            pixel(2, 2, 1, [3; 4]),
        ],
    )
    .unwrap();
    let expected = doc.layers().to_vec();
    assert_eq!(doc.undo(1), Ok(2));
    assert!(doc.layers().is_empty());
    assert!(!doc.can_undo());
    assert_eq!(doc.last_layer_id(), 2);
    assert_eq!(doc.redo(2), Ok(3));
    assert_eq!(doc.layers(), expected);
}

#[test]
fn stale_writes_and_history_operations_report_current_revision() {
    let mut doc = new_doc();
    doc.apply(0, vec![create(1)]).unwrap();
    let expected = Err(Error::StaleRevision {
        expected: 0,
        current: 1,
    });
    assert_eq!(doc.apply(0, vec![pixel(1, 0, 0, [1; 4])]), expected);
    assert_eq!(doc.undo(0), expected);
    assert_eq!(doc.redo(0), expected);
    assert_eq!(doc.revision(), 1);
}

#[test]
fn branching_discards_redo_but_never_reuses_ids() {
    let mut doc = new_doc();
    doc.apply(0, vec![create(1)]).unwrap();
    doc.undo(1).unwrap();
    assert_eq!(doc.apply(2, vec![create(1)]), Err(Error::InvalidLayerId(1)));
    assert!(doc.can_redo());
    doc.apply(2, vec![create(2)]).unwrap();
    assert!(!doc.can_redo());
    assert_eq!(doc.redo(3), Err(Error::EmptyHistory));
    assert_eq!(doc.revision(), 3);
}

#[test]
fn rejects_bad_bounds_buffers_and_missing_layers_without_editing() {
    let mut doc = new_doc();
    doc.apply(0, vec![create(1)]).unwrap();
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
            x: 2,
            y: 1,
            width: 2,
            height: 1,
        },
        Rect {
            x: 0,
            y: 2,
            width: 1,
            height: 1,
        },
    ] {
        assert_eq!(
            doc.apply(
                1,
                vec![Command::WritePixels {
                    layer: 1,
                    rect,
                    rgba: vec![0; 4]
                }]
            ),
            Err(Error::InvalidRect)
        );
    }
    assert_eq!(
        doc.apply(
            1,
            vec![Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1
                },
                rgba: vec![1; 3],
            }]
        ),
        Err(Error::BufferLength {
            expected: 4,
            actual: 3
        })
    );
    assert_eq!(
        doc.apply(1, vec![pixel(9, 0, 0, [0; 4])]),
        Err(Error::MissingLayer(9))
    );
    assert!(doc.layer(1).unwrap().pixels().iter().all(|v| *v == 0));
    assert_eq!(doc.revision(), 1);
}

#[test]
fn validates_document_identity_dimensions_and_restored_state() {
    assert!(matches!(
        Document::new(" ".into(), 1, 1),
        Err(Error::InvalidName)
    ));
    assert!(matches!(
        Document::new("id".into(), 0, 1),
        Err(Error::Dimensions)
    ));
    assert!(matches!(
        Document::new("id".into(), MAX_DIMENSION + 1, 1),
        Err(Error::Dimensions)
    ));
    let layer = Layer::from_pixels(1, "a".into(), vec![1; 4]).unwrap();
    assert!(matches!(
        Document::from_parts("id".into(), 1, 1, 0, 1, vec![layer.clone(), layer.clone()]),
        Err(Error::InvalidLayerId(1))
    ));
    assert!(matches!(
        Document::from_parts("id".into(), 1, 1, 0, 0, vec![layer.clone()]),
        Err(Error::InvalidLayerId(1))
    ));
    assert!(matches!(
        Document::from_parts("id".into(), 2, 1, 0, 1, vec![layer]),
        Err(Error::BufferLength { .. })
    ));
}

#[test]
fn limits_batch_count_layer_count_and_pixel_payload() {
    let mut doc = new_doc();
    assert_eq!(doc.apply(0, vec![]), Err(Error::EmptyBatch));
    let commands = (1..=MAX_COMMANDS + 1).map(|i| create(i as u64)).collect();
    assert_eq!(doc.apply(0, commands), Err(Error::Limit));
    assert_eq!(
        doc.apply(0, (1..=17).map(create).collect()),
        Err(Error::Limit)
    );
    assert!(doc.layers().is_empty());
    let mut big = Document::new("large".into(), 1024, 1024).unwrap();
    let mut commands = vec![create(1)];
    for _ in 0..5 {
        commands.push(Command::WritePixels {
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1024,
                height: 1024,
            },
            rgba: vec![0; 1024 * 1024 * 4],
        });
    }
    assert_eq!(big.apply(0, commands), Err(Error::Limit));
    assert!(big.layers().is_empty());
}

#[test]
fn exhausted_revision_does_not_mutate() {
    let mut doc = Document::from_parts("id".into(), 1, 1, u64::MAX, 0, vec![]).unwrap();
    assert_eq!(
        doc.apply(u64::MAX, vec![create(1)]),
        Err(Error::RevisionExhausted)
    );
    assert!(doc.layers().is_empty());
}

#[test]
fn bounded_history_keeps_recent_deltas_usable() {
    let mut doc = new_doc();
    doc.apply(0, vec![create(1)]).unwrap();
    for i in 0..MAX_HISTORY_ENTRIES + 10 {
        doc.apply(doc.revision(), vec![pixel(1, 0, 0, [i as u8; 4])])
            .unwrap();
    }
    for _ in 0..MAX_HISTORY_ENTRIES {
        doc.undo(doc.revision()).unwrap();
    }
    assert_eq!(doc.undo(doc.revision()), Err(Error::EmptyHistory));
    assert_eq!(&doc.layer(1).unwrap().pixels()[..4], &[9; 4]);
    for _ in 0..MAX_HISTORY_ENTRIES {
        doc.redo(doc.revision()).unwrap();
    }
    assert_eq!(
        &doc.layer(1).unwrap().pixels()[..4],
        &[(MAX_HISTORY_ENTRIES + 9) as u8; 4]
    );
}

#[test]
fn deterministic_replay_and_full_history_round_trip() {
    let mut a = new_doc();
    let mut b = new_doc();
    for doc in [&mut a, &mut b] {
        doc.apply(0, vec![create(1)]).unwrap();
        for i in 0..60u32 {
            doc.apply(
                doc.revision(),
                vec![pixel(1, i % 3, (i / 3) % 2, [i as u8, 37, 91, 128])],
            )
            .unwrap();
        }
    }
    assert_eq!(a.layers(), b.layers());
    let expected = a.layers().to_vec();
    while a.can_undo() {
        a.undo(a.revision()).unwrap();
    }
    assert!(a.layers().is_empty());
    while a.can_redo() {
        a.redo(a.revision()).unwrap();
    }
    assert_eq!(a.layers(), expected);
}

#[test]
fn history_byte_budget_evicts_old_groups_without_breaking_undo() {
    let mut doc = Document::new("history-budget".into(), 1024, 1024).unwrap();
    doc.apply(0, vec![create(1)]).unwrap();
    for value in 1..=17u8 {
        doc.apply(
            doc.revision(),
            vec![Command::WritePixels {
                layer: 1,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 1024,
                    height: 1024,
                },
                rgba: vec![value; 1024 * 1024 * 4],
            }],
        )
        .unwrap();
    }
    let mut undo_count = 0;
    while doc.can_undo() {
        doc.undo(doc.revision()).unwrap();
        undo_count += 1;
    }
    assert_eq!(undo_count, 16);
    assert!(doc.layer(1).unwrap().pixels().iter().all(|byte| *byte == 1));
    while doc.can_redo() {
        doc.redo(doc.revision()).unwrap();
    }
    assert!(
        doc.layer(1)
            .unwrap()
            .pixels()
            .iter()
            .all(|byte| *byte == 17)
    );
}

#[test]
fn detached_layers_keep_original_pixels_when_live_document_changes_and_undoes() {
    let mut document = new_doc();
    document
        .apply(0, vec![create(1), pixel(1, 0, 0, [255, 0, 0, 255])])
        .unwrap();
    let snapshot = document.layers().to_vec();
    document
        .apply(1, vec![pixel(1, 0, 0, [0, 0, 255, 255])])
        .unwrap();
    assert_eq!(&snapshot[0].pixels()[..4], &[255, 0, 0, 255]);
    assert_eq!(&document.layer(1).unwrap().pixels()[..4], &[0, 0, 255, 255]);
    document.undo(2).unwrap();
    assert_eq!(document.layers(), snapshot);
    document.redo(3).unwrap();
    assert_eq!(&snapshot[0].pixels()[..4], &[255, 0, 0, 255]);
}
