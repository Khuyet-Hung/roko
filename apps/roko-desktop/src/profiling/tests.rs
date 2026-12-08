use super::*;
use roko_session::DocumentRef;

fn version(generation: u64, revision: u64) -> Version {
    Version {
        document: DocumentRef {
            session: "00000000-0000-4000-8000-000000000001".parse().unwrap(),
            document_id: "profile".into(),
            generation,
        },
        revision,
    }
}

#[test]
fn superseded_and_reopened_versions_cannot_be_credited_with_an_old_preview() {
    let now = Instant::now();
    let mut capture = Capture::new(now);
    let a = version(1, 1);
    let b = version(1, 2);
    let reopened = version(2, 0);
    capture.record(
        now,
        Duration::from_millis(1),
        FrameObservation {
            document: Some(&a),
            painted_preview: None,
        },
    );
    capture.record(
        now + Duration::from_millis(10),
        Duration::from_millis(2),
        FrameObservation {
            document: Some(&b),
            painted_preview: Some(&a),
        },
    );
    assert!(capture.ready.is_empty());
    capture.record(
        now + Duration::from_millis(20),
        Duration::from_millis(3),
        FrameObservation {
            document: Some(&b),
            painted_preview: Some(&b),
        },
    );
    assert_eq!(capture.ready.len(), 1);
    assert_eq!(capture.ready[0].version, b);
    assert_eq!(capture.ready[0].latency_ms, 13.0);
    capture.record(
        now + Duration::from_millis(30),
        Duration::from_millis(1),
        FrameObservation {
            document: None,
            painted_preview: Some(&b),
        },
    );
    capture.record(
        now + Duration::from_millis(40),
        Duration::from_millis(1),
        FrameObservation {
            document: Some(&reopened),
            painted_preview: Some(&b),
        },
    );
    assert_eq!(capture.ready.len(), 1);
    assert_eq!(capture.pending.as_ref().unwrap().0, reopened);
    assert_eq!(capture.invalidated, 1);
}

#[test]
fn callback_cpu_and_idle_gaps_are_separate_and_same_frame_readiness_includes_cpu() {
    let now = Instant::now();
    let mut capture = Capture::new(now);
    let current = version(1, 1);
    capture.record(
        now,
        Duration::from_millis(2),
        FrameObservation {
            document: Some(&current),
            painted_preview: Some(&current),
        },
    );
    capture.record(
        now + Duration::from_millis(100),
        Duration::from_millis(1),
        FrameObservation {
            document: Some(&current),
            painted_preview: Some(&current),
        },
    );
    assert_eq!(capture.ready.len(), 1);
    assert_eq!(capture.ready[0].latency_ms, 2.0);
    assert_eq!(capture.frames[1].gap_ms, Some(100.0));
    assert_eq!(capture.frames[1].cpu_ms, 1.0);
    assert_eq!(capture.report(false)["complete"], false);
}

#[test]
fn capture_is_bounded_and_reports_dropped_samples_and_pending_work() {
    let now = Instant::now();
    let mut capture = Capture::new(now);
    for index in 0..MAX_FRAMES + 2 {
        let current = version(1, index as u64);
        capture.record(
            now + Duration::from_millis(index as u64),
            Duration::ZERO,
            FrameObservation {
                document: Some(&current),
                painted_preview: Some(&current),
            },
        );
    }
    let pending = version(2, 0);
    capture.record(
        now + Duration::from_secs(60),
        Duration::ZERO,
        FrameObservation {
            document: Some(&pending),
            painted_preview: None,
        },
    );
    let report = capture.report(true);
    assert_eq!(capture.frames.len(), MAX_FRAMES);
    assert_eq!(capture.ready.len(), MAX_READY);
    assert_eq!(report["frames_dropped"], 3);
    assert_eq!(report["ready_dropped"], MAX_FRAMES + 2 - MAX_READY);
    assert_eq!(report["pending_at_exit"]["generation"], "2");
}
