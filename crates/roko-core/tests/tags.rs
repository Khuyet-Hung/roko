use roko_core::{Command, Document, Error, MAX_TAGS, Rect, Tag, Tags};

fn document() -> Document {
    let mut document = Document::new("tags".into(), 1, 1).unwrap();
    document
        .apply(
            0,
            vec![
                Command::CreateLayer {
                    id: 1,
                    name: "pixels".into(),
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
                Command::CreateFrame {
                    id: 4,
                    after: 1,
                    source: Some(1),
                    duration_ms: 250,
                },
                Command::CreateFrame {
                    id: 9,
                    after: 4,
                    source: Some(1),
                    duration_ms: 50,
                },
            ],
        )
        .unwrap();
    document
}

fn create(id: u64, name: &str, start_frame: u64, end_frame: u64) -> Command {
    Command::CreateTag {
        id,
        name: name.into(),
        start_frame,
        end_frame,
    }
}

#[test]
fn tags_preserve_pixels_and_stable_endpoints_across_insert_delete_undo_redo_and_snapshots() {
    let mut document = document();
    document
        .apply(
            1,
            vec![create(1, "đi bộ", 1, 9), create(5, "overlap", 4, 9)],
        )
        .unwrap();
    assert_eq!(document.tags().len(), 2);
    assert_eq!(document.last_tag_id(), 5);
    let snapshot = document.snapshot_for_frame(Some(4)).unwrap();
    assert_eq!(snapshot.tags(), document.tags());
    assert_eq!(snapshot.last_tag_id(), 5);
    assert_eq!(snapshot.layers()[0].pixels(), [7, 8, 9, 0]);
    document
        .apply(
            2,
            vec![Command::CreateFrame {
                id: 10,
                after: 4,
                source: None,
                duration_ms: 1,
            }],
        )
        .unwrap();
    assert_eq!(document.tags()[0].end_frame, 9);
    document
        .apply(3, vec![Command::DeleteFrame { frame: 10 }])
        .unwrap();
    assert_eq!(
        document.apply(4, vec![Command::DeleteFrame { frame: 9 }]),
        Err(Error::TagFrameInUse(9))
    );
    document
        .apply(
            4,
            vec![
                Command::UpdateTag {
                    id: 1,
                    name: "idle".into(),
                    start_frame: 1,
                    end_frame: 4,
                },
                Command::DeleteTag { id: 5 },
                Command::DeleteFrame { frame: 9 },
            ],
        )
        .unwrap();
    document.undo(5).unwrap();
    assert!(document.frame(9).is_some());
    assert_eq!(document.tags(), snapshot.tags());
    document.redo(6).unwrap();
    assert_eq!(document.tags()[0].name, "idle");
    assert_eq!(document.last_tag_id(), 5);
    assert_eq!(document.layers()[0].pixels(), [7, 8, 9, 0]);
}

#[test]
fn invalid_tags_and_mixed_failed_batches_leave_pixels_tags_watermark_and_redo_unchanged() {
    let mut document = document();
    document.apply(1, vec![create(2, "walk", 1, 9)]).unwrap();
    document.undo(2).unwrap();
    for command in [
        create(3, "", 1, 9),
        create(3, "  ", 1, 9),
        create(3, "bad\nname", 1, 9),
        create(3, &"x".repeat(129), 1, 9),
        create(3, "reverse", 9, 1),
        create(3, "missing", 1, 99),
        create(2, "reused", 1, 9),
    ] {
        assert!(
            document
                .apply(
                    3,
                    vec![
                        Command::WritePixels {
                            layer: 1,
                            rect: Rect {
                                x: 0,
                                y: 0,
                                width: 1,
                                height: 1
                            },
                            rgba: vec![255; 4]
                        },
                        command
                    ]
                )
                .is_err()
        );
        assert_eq!(document.revision(), 3);
        assert!(document.tags().is_empty());
        assert_eq!(document.last_tag_id(), 2);
        assert!(document.can_redo());
        assert_eq!(document.layers()[0].pixels(), [7, 8, 9, 0]);
    }
    document.redo(3).unwrap();
    assert_eq!(
        document.apply(4, vec![create(3, "walk", 1, 4)]),
        Err(Error::DuplicateTagName)
    );
    assert_eq!(
        document.apply(3, vec![Command::DeleteTag { id: 2 }]),
        Err(Error::StaleRevision {
            expected: 3,
            current: 4
        })
    );
    assert_eq!(
        document.apply(4, vec![Command::DeleteTag { id: 99 }]),
        Err(Error::MissingTag(99))
    );
}

#[test]
fn maximum_tags_are_bounded_and_ids_remain_monotonic_after_undo() {
    let mut document = document();
    let commands = (1..=MAX_TAGS as u64)
        .map(|id| create(id, &format!("{id:03}{}", "x".repeat(125)), 1, 9))
        .collect();
    document.apply(1, commands).unwrap();
    assert_eq!(
        document
            .tags()
            .iter()
            .map(|tag| tag.name.len() + 32)
            .sum::<usize>(),
        10240
    );
    assert_eq!(
        document.apply(2, vec![create(65, "overflow", 1, 9)]),
        Err(Error::Limit)
    );
    document.undo(2).unwrap();
    assert_eq!(document.last_tag_id(), 64);
    assert_eq!(
        document.apply(3, vec![create(1, "reused", 1, 9)]),
        Err(Error::InvalidTagId(1))
    );
    document.apply(3, vec![create(65, "new", 1, 9)]).unwrap();
    assert_eq!(document.last_tag_id(), 65);
}

#[test]
fn restored_tags_validate_ids_names_ranges_and_clear_history() {
    let tags = Tags {
        last_tag_id: u64::MAX,
        tags: vec![Tag {
            id: 1,
            name: "idle".into(),
            start_frame: 1,
            end_frame: 9,
        }],
    };
    let restored = document().with_tags(tags.clone()).unwrap();
    assert!(!restored.can_undo());
    assert_eq!(restored.last_tag_id(), u64::MAX);
    let mut invalid = tags;
    invalid.tags[0].id = 0;
    assert!(document().with_tags(invalid).is_err());
}
