use crate::{JobOutput, JobStatus, Session};
use roko_core::{Command, Document, Rect};
use std::time::{Duration, Instant};

fn fixture(size: u32, layers: u64) -> Document {
    let mut document = Document::new("preview-measurement".into(), size, size).unwrap();
    for id in 1..=layers {
        document
            .apply(
                document.revision(),
                vec![
                    Command::CreateLayer {
                        id,
                        name: format!("Layer {id}"),
                    },
                    Command::WritePixels {
                        layer: id,
                        rect: Rect {
                            x: 0,
                            y: 0,
                            width: size,
                            height: size,
                        },
                        rgba: [(id * 31 % 256) as u8, (id * 67 % 256) as u8, 180, 96]
                            .repeat(size as usize * size as usize),
                    },
                ],
            )
            .unwrap();
    }
    document
}

#[test]
#[ignore = "opt-in release measurement, no timing assertions"]
fn preview_stage_measurements() {
    for (size, layers) in [(32, 1), (256, 8), (1024, 1), (1024, 16)] {
        let document = fixture(size, layers);
        let mut session = Session::new();
        let version = session.adopt(fixture(size, layers)).unwrap().version;
        for sample in 0..4 {
            let started = Instant::now();
            let rgba = roko_render::composite(&document);
            let composite_ms = started.elapsed().as_secs_f64() * 1000.0;
            let started = Instant::now();
            let png = roko_io::encode_png(size, size, &rgba).unwrap();
            let png_ms = started.elapsed().as_secs_f64() * 1000.0;
            let started = Instant::now();
            let job = session.launch_preview(&version, None).unwrap();
            let launch_ms = started.elapsed().as_secs_f64() * 1000.0;
            let deadline = started + Duration::from_secs(60);
            let preview = loop {
                let status = session.poll_job(job).unwrap();
                if session.job_is_settled(job).unwrap() {
                    let JobStatus::Succeeded(JobOutput::Preview(preview)) = status else {
                        panic!("preview failed: {status:?}")
                    };
                    break preview;
                }
                assert!(Instant::now() < deadline, "preview deadline exceeded");
                std::thread::sleep(Duration::from_millis(1));
            };
            let session_ms = started.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(preview.version, version);
            assert_eq!(&*preview.rgba, rgba);
            assert_eq!(&*preview.png, png);
            session.forget_job(job).unwrap();
            println!(
                "size={size} layers={layers} sample={sample} composite_ms={composite_ms:.4} png_ms={png_ms:.4} launch_ms={launch_ms:.4} session_ms={session_ms:.4}"
            );
        }
    }
}
