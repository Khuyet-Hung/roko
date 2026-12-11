use roko_session::{Action, Command, JobOutput, JobStatus, Rect, Reply, Request, Session};
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct Client {
    session: Session,
    id: u64,
}

impl Client {
    fn action(&mut self, action: Action) -> Reply {
        self.id += 1;
        self.session
            .execute(Request {
                session: self.session.id(),
                id: self.id,
                action,
            })
            .expect("workload action")
    }

    fn job(&mut self, action: Action) -> JobOutput {
        let Reply::Job(job) = self.action(action) else {
            panic!("job expected")
        };
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let status = self.session.poll_job(job).expect("poll");
            if self.session.job_is_settled(job).expect("settled") {
                self.action(Action::Forget { job });
                let JobStatus::Succeeded(output) = status else {
                    panic!("failed: {status:?}")
                };
                return output;
            }
            assert!(Instant::now() < deadline, "workload timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(args.len(), 6, "root width height frames layers");
    let root = PathBuf::from(&args[1]);
    let width: u32 = args[2].parse().unwrap();
    let height: u32 = args[3].parse().unwrap();
    let frames: u64 = args[4].parse().unwrap();
    let layers: u64 = args[5].parse().unwrap();
    std::fs::create_dir_all(&root).unwrap();
    let mut client = Client {
        session: Session::new(),
        id: 0,
    };
    let begin = Instant::now();
    let Reply::Document(info) = client.action(Action::Create {
        document_id: "animation-workload".into(),
        width,
        height,
    }) else {
        panic!("create")
    };
    let mut version = info.version;
    let commands = (1..=layers)
        .map(|id| Command::CreateLayer {
            id,
            name: format!("Layer {id}"),
        })
        .collect();
    let Reply::Edited(updated) = client.action(Action::Edit {
        target: version,
        commands,
    }) else {
        panic!("layers")
    };
    version = updated;
    for frame in 1..=frames {
        let mut commands = Vec::new();
        if frame > 1 {
            commands.push(Command::CreateFrame {
                id: frame,
                after: frame - 1,
                source: None,
                duration_ms: 50 + frame as u32,
            });
        }
        commands.push(Command::WriteCelPixels {
            frame,
            layer: 1,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: vec![frame as u8, 255 - frame as u8, 17, 255],
        });
        let Reply::Edited(updated) = client.action(Action::Edit {
            target: version,
            commands,
        }) else {
            panic!("frame")
        };
        version = updated;
    }
    println!("build_ms={:.3}", begin.elapsed().as_secs_f64() * 1000.0);
    let begin = Instant::now();
    client.job(Action::Save {
        target: version.clone(),
        path: root.join("animation.roko"),
    });
    println!("save_ms={:.3}", begin.elapsed().as_secs_f64() * 1000.0);
    let begin = Instant::now();
    for frame in 1..=frames {
        let JobOutput::Preview(preview) = client.job(
            Action::Preview {
                target: version.clone(),
            }
            .in_frame(Some(frame))
            .unwrap(),
        ) else {
            panic!("preview")
        };
        assert_eq!(
            &preview.rgba[..4],
            [frame as u8, 255 - frame as u8, 17, 255]
        );
        assert!(preview.rgba[4..].iter().all(|byte| *byte == 0));
    }
    println!(
        "all_previews_ms={:.3}",
        begin.elapsed().as_secs_f64() * 1000.0
    );
    let begin = Instant::now();
    client.job(Action::ExportSpritesheet {
        target: version.clone(),
        path: root.join("animation.spritesheet"),
        columns: 0,
    });
    println!("sheet_ms={:.3}", begin.elapsed().as_secs_f64() * 1000.0);
    client.action(Action::Close { target: version });
    let begin = Instant::now();
    let JobOutput::Opened(info) = client.job(Action::Open {
        path: root.join("animation.roko"),
    }) else {
        panic!("open")
    };
    assert_eq!(info.frames.len(), frames as usize);
    assert_eq!(info.layers.len(), layers as usize);
    println!("open_ms={:.3}", begin.elapsed().as_secs_f64() * 1000.0);
    println!(
        "raster_bytes={}",
        u64::from(width) * u64::from(height) * 4 * frames * layers
    );
    println!("verified_frames={frames}");
}
