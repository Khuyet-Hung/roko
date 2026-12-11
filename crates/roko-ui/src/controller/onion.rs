use super::{Controller, TaskKind};
use roko_session::{Action, Preview};

impl Controller {
    pub fn onion_preview(&self, direction: usize) -> Option<&Preview> {
        let onion = &self.onion;
        let version = self.version()?;
        if !onion.enabled
            || self.playback.wanted
            || self.display_resize_preview().is_some()
            || self.current_preview().is_none()
            || onion.context.as_ref() != Some(&(version.clone(), self.frame_id()?))
        {
            return None;
        }
        let frame = *onion.neighbors.get(direction)?.as_ref()?;
        self.playback.preview(&version, frame).or_else(|| {
            onion
                .cache
                .iter()
                .find(|preview| preview.version == version && preview.frame == frame)
        })
    }

    pub fn tick_onion(&mut self) {
        let info = self.current().cloned();
        self.onion.sync(info.as_ref(), self.frame_id());
        if !self.onion.enabled
            || self.onion.failed
            || self.fatal
            || self.playback.wanted
            || self.mutation_pending()
            || self.refresh
            || self.current_preview().is_none()
            || self.preview_job.is_some()
            || self
                .pending
                .iter()
                .any(|task| matches!(task.kind, TaskKind::StartPreview | TaskKind::Snapshot))
        {
            return;
        }
        for direction in 0..2 {
            if let Some(frame) = self.onion.neighbors[direction]
                && self.onion_preview(direction).is_none()
                && let Some(target) = self.version()
                && self.display_resize_preview().is_none()
            {
                self.submit(
                    Action::OnFrame {
                        frame,
                        action: Box::new(Action::Preview { target }),
                    },
                    TaskKind::StartPreview,
                );
                break;
            }
        }
    }
}
