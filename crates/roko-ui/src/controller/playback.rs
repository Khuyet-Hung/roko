use super::{Controller, TaskKind};
use roko_session::{Action, Preview};
use std::time::{Duration, Instant};

impl Controller {
    pub fn toggle_playback(&mut self) {
        if self.playback.wanted {
            self.playback.pause();
            self.message = "Playback paused".into();
            return;
        }
        if self.fatal || self.mutation_pending() || self.file_job.is_some() {
            return;
        }
        let Some(info) = self.current().cloned() else {
            return;
        };
        let frames = if let Some(id) = self.playback_tag {
            let Some(tag) = info.tags.iter().find(|tag| tag.id == id) else {
                self.playback_tag = None;
                self.message = "Playback tag no longer exists; select a range".into();
                return;
            };
            let start = info
                .frames
                .iter()
                .position(|frame| frame.id == tag.start_frame)
                .expect("tag start");
            let end = info
                .frames
                .iter()
                .position(|frame| frame.id == tag.end_frame)
                .expect("tag end");
            info.frames[start..=end].to_vec()
        } else {
            info.frames
        };
        let bytes = u64::from(info.width) * u64::from(info.height) * 4 * frames.len() as u64;
        if bytes > crate::playback::MAX_PLAYBACK_BYTES {
            self.message = "Playback preview exceeds the 64 MiB cache limit".into();
            return;
        }
        if self.playback.version.as_ref() != Some(&info.version) || self.playback.frames != frames {
            self.playback.clear();
            self.playback.version = Some(info.version.clone());
            self.playback.frames = frames;
        }
        self.playback.first = self
            .playback
            .frames
            .iter()
            .position(|frame| Some(frame.id) == self.frame_id())
            .unwrap_or(0);
        if let Some(preview) = self.current_preview().cloned() {
            self.playback.accept(preview);
        }
        self.playback.wanted = true;
        self.message = "Preparing playback".into();
    }

    pub fn accept_preview(&mut self, preview: Preview) {
        if Some(&preview.version) != self.current().map(|info| &info.version) {
            return;
        }
        self.playback.accept(preview.clone());
        let info = self.current().cloned();
        self.onion.sync(info.as_ref(), self.frame_id());
        self.onion.accept(preview.clone());
        if Some(preview.frame) == self.frame_id() {
            self.preview = Some(preview);
        }
    }

    pub fn tick_playback(&mut self, now: Instant) {
        if self.playback.version.as_ref() != self.current().map(|info| &info.version) {
            self.playback.clear();
        }
        if self.fatal || self.mutation_pending() {
            self.playback.pause();
        }
        if !self.playback.wanted {
            return;
        }
        if self.playback.cache.len() != self.playback.frames.len() {
            if self.preview_job.is_none()
                && !self.refresh
                && !self
                    .pending
                    .iter()
                    .any(|task| matches!(task.kind, TaskKind::StartPreview | TaskKind::Snapshot))
                && let Some(frame) = self.playback.frames.iter().find(|frame| {
                    !self
                        .playback
                        .cache
                        .iter()
                        .any(|preview| preview.frame == frame.id)
                })
                && let Some(target) = self.version()
            {
                self.submit(
                    Action::OnFrame {
                        frame: frame.id,
                        action: Box::new(Action::Preview { target }),
                    },
                    TaskKind::StartPreview,
                );
            }
            return;
        }
        let started = *self.playback.started.get_or_insert(now);
        let (frame, ended, _) = self
            .playback
            .position(now.saturating_duration_since(started));
        self.frame = Some(frame);
        if ended {
            self.playback.pause();
            self.message = "Playback finished".into();
        } else {
            self.message = "Playing animation".into();
        }
    }

    pub fn playback_repaint(&self) -> Duration {
        if !self.playback.wanted {
            return Duration::from_millis(100);
        }
        self.playback
            .started
            .map_or(Duration::from_millis(16), |started| {
                self.playback
                    .position(started.elapsed())
                    .2
                    .max(Duration::from_millis(1))
            })
    }
}
