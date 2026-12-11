use roko_session::{FrameInfo, Preview, Version};
use std::time::{Duration, Instant};

pub(crate) const MAX_PLAYBACK_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) struct Playback {
    pub version: Option<Version>,
    pub frames: Vec<FrameInfo>,
    pub cache: Vec<Preview>,
    pub wanted: bool,
    pub looping: bool,
    pub started: Option<Instant>,
    pub first: usize,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            version: None,
            frames: Vec::new(),
            cache: Vec::new(),
            wanted: false,
            looping: true,
            started: None,
            first: 0,
        }
    }
}

impl Playback {
    pub fn pause(&mut self) {
        self.wanted = false;
        self.started = None;
    }

    pub fn clear(&mut self) {
        self.pause();
        self.version = None;
        self.cache.clear();
        self.frames.clear();
    }

    pub fn preview(&self, version: &Version, frame: u64) -> Option<&Preview> {
        self.cache
            .iter()
            .find(|preview| &preview.version == version && preview.frame == frame)
    }

    pub fn accept(&mut self, mut preview: Preview) {
        if self.version.as_ref() == Some(&preview.version)
            && self.frames.iter().any(|frame| frame.id == preview.frame)
            && !self
                .cache
                .iter()
                .any(|cached| cached.frame == preview.frame)
            && self
                .cache
                .iter()
                .map(|cached| cached.rgba.len())
                .sum::<usize>()
                + preview.rgba.len()
                <= MAX_PLAYBACK_BYTES as usize
        {
            preview.png = std::sync::Arc::from([]);
            self.cache.push(preview);
        }
    }

    pub fn position(&self, elapsed: Duration) -> (u64, bool, Duration) {
        let total: u128 = self
            .frames
            .iter()
            .map(|frame| u128::from(frame.duration_ms))
            .sum();
        let offset: u128 = self.frames[..self.first]
            .iter()
            .map(|frame| u128::from(frame.duration_ms))
            .sum();
        let absolute = offset + elapsed.as_millis();
        if !self.looping && absolute >= total {
            return (self.frames.last().unwrap().id, true, Duration::ZERO);
        }
        let mut cursor = absolute % total;
        for frame in &self.frames {
            let duration = u128::from(frame.duration_ms);
            if cursor < duration {
                return (
                    frame.id,
                    false,
                    Duration::from_millis((duration - cursor) as u64),
                );
            }
            cursor -= duration;
        }
        unreachable!()
    }
}
