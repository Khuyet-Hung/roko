use roko_core::{Command, Document, Error, MAX_DOCUMENT_RASTER_BYTES, Rect};

fn rect() -> Rect {
    Rect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    }
}

fn fixture() -> Document {
    let mut document = Document::new("animation".into(), 2, 1).unwrap();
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
                    rect: rect(),
                    rgba: vec![255, 0, 0, 255, 7, 8, 9, 0],
                },
            ],
        )
        .unwrap();
    document
}

fn add(id: u64, after: u64, source: Option<u64>, duration_ms: u32) -> Command {
    Command::CreateFrame {
        id,
        after,
        source,
        duration_ms,
    }
}

#[test]
fn duplicate_cels_are_independent_and_mixed_history_restores_exact_bytes_and_order() {
    let mut document = fixture();
    document
        .apply(
            1,
            vec![
                add(2, 1, Some(1), 250),
                add(3, 1, None, 75),
                Command::WriteCelPixels {
                    frame: 2,
                    layer: 1,
                    rect: rect(),
                    rgba: vec![0, 255, 0, 128, 11, 12, 13, 0],
                },
            ],
        )
        .unwrap();
    assert_eq!(
        document.frames().iter().map(|f| f.id()).collect::<Vec<_>>(),
        [1, 3, 2]
    );
    assert_eq!(document.frames()[1].layers()[0].pixels(), [0; 8]);
    assert_eq!(
        document.frames()[0].layers()[0].pixels(),
        [255, 0, 0, 255, 7, 8, 9, 0]
    );
    assert_eq!(
        document.frames()[2].layers()[0].pixels(),
        [0, 255, 0, 128, 11, 12, 13, 0]
    );
    assert_eq!(document.frames()[2].duration_ms(), 250);
    let snapshot = document.snapshot_for_frame(Some(2)).unwrap();
    document
        .apply(
            2,
            vec![
                Command::SetFrameDuration {
                    frame: 2,
                    duration_ms: 500,
                },
                Command::DeleteFrame { frame: 1 },
                Command::CreateLayer {
                    id: 2,
                    name: "shared layer".into(),
                },
            ],
        )
        .unwrap();
    assert_eq!(document.frames().len(), 2);
    assert!(document.frames().iter().all(|f| f.layers().len() == 2));
    assert_eq!(
        snapshot.layer(1).unwrap().pixels(),
        [0, 255, 0, 128, 11, 12, 13, 0]
    );
    document.undo(3).unwrap();
    assert_eq!(document.frames()[0].id(), 1);
    assert_eq!(document.frames()[2].duration_ms(), 250);
    document.undo(4).unwrap();
    assert_eq!(document.frames().len(), 1);
    assert_eq!(document.last_frame_id(), 3);
    assert!(matches!(
        document.apply(5, vec![add(2, 1, None, 100)]),
        Err(Error::InvalidFrameId(2))
    ));
    document.redo(5).unwrap();
    document.redo(6).unwrap();
    assert_eq!(document.frames()[0].id(), 3);
    assert_eq!(document.frames()[1].duration_ms(), 500);
    assert_eq!(document.last_layer_id(), 2);
}

#[test]
fn batch_preflight_handles_frame_lifecycle_and_failed_batches_preserve_redo() {
    let mut document = fixture();
    document.apply(1, vec![add(2, 1, None, 100)]).unwrap();
    document.undo(2).unwrap();
    for commands in [
        vec![
            add(3, 1, None, 100),
            Command::WriteCelPixels {
                frame: 99,
                layer: 1,
                rect: rect(),
                rgba: vec![0; 8],
            },
        ],
        vec![Command::DeleteFrame { frame: 1 }],
        vec![add(3, 1, None, 0)],
        vec![add(3, 1, None, 60001)],
        vec![add(3, 99, None, 100)],
        vec![add(3, 1, Some(99), 100)],
        vec![
            add(3, 1, None, 100),
            Command::DeleteFrame { frame: 1 },
            Command::DeleteFrame { frame: 3 },
        ],
    ] {
        assert!(document.apply(3, commands).is_err());
        assert_eq!(document.frames().len(), 1);
        assert_eq!(document.revision(), 3);
        assert_eq!(document.last_frame_id(), 2);
        assert!(document.can_redo());
    }
    document.redo(3).unwrap();
    document
        .apply(
            4,
            vec![
                Command::DeleteFrame { frame: 1 },
                Command::WritePixels {
                    layer: 1,
                    rect: rect(),
                    rgba: vec![1; 8],
                },
            ],
        )
        .unwrap();
    assert_eq!(document.frames()[0].id(), 2);
    assert_eq!(document.layers()[0].pixels(), [1; 8]);
    assert!(matches!(
        document.apply(
            4,
            vec![Command::SetFrameDuration {
                frame: 2,
                duration_ms: 20
            }]
        ),
        Err(Error::StaleRevision { .. })
    ));
}

#[test]
fn scoped_snapshots_use_explicit_cels_and_do_not_mutate_owner() {
    let mut document = fixture();
    document.apply(1, vec![add(2, 1, Some(1), 100)]).unwrap();
    let mut snapshot = document.snapshot_for_frame(Some(2)).unwrap();
    let command = snapshot.pixel_command(1, rect(), vec![5; 8]);
    assert!(matches!(command, Command::WriteCelPixels { frame: 2, .. }));
    snapshot.apply(2, vec![command]).unwrap();
    assert_eq!(snapshot.layers()[0].pixels(), [5; 8]);
    assert_eq!(
        document.frames()[0].layers()[0].pixels(),
        [255, 0, 0, 255, 7, 8, 9, 0]
    );
    assert_eq!(
        document.frames()[1].layers()[0].pixels(),
        [255, 0, 0, 255, 7, 8, 9, 0]
    );
    assert!(matches!(
        document.snapshot_for_frame(Some(0)),
        Err(Error::MissingFrame(0))
    ));
}

#[test]
fn bounded_animation_workload_shares_cels_and_rejects_growth_before_allocation() {
    let started = std::time::Instant::now();
    let mut document = Document::new("workload".into(), 256, 256).unwrap();
    document
        .apply(
            0,
            (1..=4)
                .map(|id| Command::CreateLayer {
                    id,
                    name: format!("layer-{id}"),
                })
                .collect(),
        )
        .unwrap();
    document
        .apply(
            1,
            (2..=64).map(|id| add(id, id - 1, Some(1), 100)).collect(),
        )
        .unwrap();
    let logical = document
        .frames()
        .iter()
        .flat_map(|f| f.layers())
        .map(|l| l.pixels().len())
        .sum::<usize>();
    assert_eq!(logical, MAX_DOCUMENT_RASTER_BYTES);
    let pointers: std::collections::BTreeSet<_> = document
        .frames()
        .iter()
        .flat_map(|f| f.layers())
        .map(|l| l.pixels().as_ptr())
        .collect();
    assert_eq!(pointers.len(), 4);
    assert!(matches!(
        document.apply(2, vec![add(65, 64, Some(1), 100)]),
        Err(Error::Limit)
    ));
    assert!(matches!(
        document.apply(
            2,
            vec![Command::CreateLayer {
                id: 5,
                name: "over-budget".into()
            }]
        ),
        Err(Error::Limit)
    ));
    assert_eq!(document.frames().len(), 64);
    assert_eq!(document.revision(), 2);
    eprintln!(
        "animation workload: 256 cels; logical={logical} bytes; unique_active_raster={} bytes; elapsed_us={}",
        pointers.len() * 256 * 256 * 4,
        started.elapsed().as_micros()
    );
}
