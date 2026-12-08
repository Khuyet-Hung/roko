use roko_session::Version;
use roko_ui::FrameObservation;
use serde_json::{Value, json};
use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

const MAX_FRAMES: usize = 20_000;
const MAX_READY: usize = 4_096;

struct FrameSample {
    since_start_ms: f64,
    cpu_ms: f64,
    gap_ms: Option<f64>,
    document: Option<Version>,
    painted: bool,
}

struct ReadySample {
    version: Version,
    latency_ms: f64,
}

struct Capture {
    started: Instant,
    previous_frame: Option<Instant>,
    last_document: Option<Version>,
    pending: Option<(Version, Instant)>,
    frames: Vec<FrameSample>,
    ready: Vec<ReadySample>,
    total_frames: u64,
    total_ready: u64,
    invalidated: u64,
}

impl Capture {
    fn new(started: Instant) -> Self {
        Self {
            started,
            previous_frame: None,
            last_document: None,
            pending: None,
            frames: Vec::new(),
            ready: Vec::new(),
            total_frames: 0,
            total_ready: 0,
            invalidated: 0,
        }
    }

    fn record(&mut self, started: Instant, cpu: Duration, observation: FrameObservation<'_>) {
        self.total_frames = self.total_frames.saturating_add(1);
        if observation.document != self.last_document.as_ref() {
            if self.pending.take().is_some() {
                self.invalidated = self.invalidated.saturating_add(1);
            }
            self.last_document = observation.document.cloned();
            self.pending = observation
                .document
                .cloned()
                .map(|version| (version, started));
        }
        let painted =
            observation.document.is_some() && observation.painted_preview == observation.document;
        if painted && let Some((version, first_frame)) = self.pending.take() {
            self.total_ready = self.total_ready.saturating_add(1);
            if self.ready.len() < MAX_READY {
                self.ready.push(ReadySample {
                    version,
                    latency_ms: ms(started.saturating_duration_since(first_frame) + cpu),
                });
            }
        }
        if self.frames.len() < MAX_FRAMES {
            self.frames.push(FrameSample {
                since_start_ms: ms(started.saturating_duration_since(self.started)),
                cpu_ms: ms(cpu),
                gap_ms: self
                    .previous_frame
                    .map(|previous| ms(started.saturating_duration_since(previous))),
                document: observation.document.cloned(),
                painted,
            });
        }
        self.previous_frame = Some(started);
    }

    fn report(&self, complete: bool) -> Value {
        json!({
            "schema_version":1,"complete":complete,
            "measurement":"CPU Desktop::ui callback; metadata first-frame start to same-version CPU paint queue. Callback gaps include idle scheduling. Excludes GPU execution, compositor, monitor presentation and OS input latency.",
            "frames_total":self.total_frames,"frames_dropped":self.total_frames.saturating_sub(self.frames.len() as u64),
            "ready_total":self.total_ready,"ready_dropped":self.total_ready.saturating_sub(self.ready.len() as u64),
            "invalidated_observations":self.invalidated,
            "metadata_observations_total":self.total_ready.saturating_add(self.invalidated).saturating_add(u64::from(self.pending.is_some())),
            "pending_at_exit":self.pending.as_ref().map(|(version,_)|version_json(version)),
            "frames":self.frames.iter().map(|frame|json!({"since_start_ms":frame.since_start_ms,"cpu_ms":frame.cpu_ms,
                "inter_callback_gap_ms":frame.gap_ms,"document":frame.document.as_ref().map(version_json),"paint_queued":frame.painted})).collect::<Vec<_>>(),
            "metadata_frame_to_paint_queue":self.ready.iter().map(|sample|json!({"version":version_json(&sample.version),"latency_ms":sample.latency_ms})).collect::<Vec<_>>()
        })
    }
}

pub(crate) struct Profiler {
    file: Option<File>,
    capture: Capture,
}

impl Profiler {
    pub(crate) fn create(path: &Path) -> std::io::Result<Self> {
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Self {
            file: Some(file),
            capture: Capture::new(Instant::now()),
        })
    }

    pub(crate) fn record(
        &mut self,
        started: Instant,
        cpu: Duration,
        observation: FrameObservation<'_>,
    ) {
        self.capture.record(started, cpu, observation);
    }

    pub(crate) fn finish(&mut self) {
        self.write(true);
    }

    fn write(&mut self, complete: bool) {
        if let Some(mut file) = self.file.take() {
            let result = serde_json::to_writer(&mut file, &self.capture.report(complete))
                .map_err(std::io::Error::other)
                .and_then(|()| file.flush());
            if let Err(error) = result {
                eprintln!("UI profiling report could not be written: {error}");
            }
        }
    }
}

impl Drop for Profiler {
    fn drop(&mut self) {
        self.write(false);
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn version_json(version: &Version) -> Value {
    json!({"session_id":version.document.session.to_string(),"document_id":version.document.document_id,
        "generation":version.document.generation.to_string(),"revision":version.revision.to_string()})
}
