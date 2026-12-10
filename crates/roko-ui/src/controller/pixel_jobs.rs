use super::{Controller, TaskKind};
use roko_session::Action;

impl Controller {
    pub fn flip(&mut self, region: roko_session::Rect, axis: roko_session::FlipAxis) {
        if self.mutation_pending() {
            return;
        }
        if let (Some(target), Some(layer)) = (self.version(), self.layer) {
            self.submit(
                Action::Flip {
                    target,
                    layer,
                    region,
                    axis,
                },
                TaskKind::StartPixelJob,
            );
        }
    }

    pub fn rotate(
        &mut self,
        region: roko_session::Rect,
        direction: roko_session::RotationDirection,
    ) {
        if self.mutation_pending() {
            return;
        }
        if let (Some(target), Some(layer)) = (self.version(), self.layer) {
            self.submit(
                Action::Rotate {
                    target,
                    layer,
                    region,
                    direction,
                },
                TaskKind::StartPixelJob,
            );
        }
    }

    pub fn resize(&mut self, region: roko_session::Rect, width: u32, height: u32) {
        if self.mutation_pending() {
            return;
        }
        if let (Some(target), Some(layer)) = (self.version(), self.layer) {
            self.submit(
                Action::Resize {
                    target,
                    layer,
                    region,
                    width,
                    height,
                },
                TaskKind::StartPixelJob,
            );
        }
    }

    pub(crate) fn finish_pixel_edit(
        &mut self,
        version: roko_session::Version,
        changed_pixels: u32,
        label: &str,
    ) {
        if changed_pixels > 0 {
            self.saved
                .retain(|saved| saved.document != version.document);
            if self
                .preview
                .as_ref()
                .is_some_and(|preview| preview.version.document == version.document)
            {
                self.preview = None;
            }
        }
        self.refresh = true;
        self.message = format!("{label} complete: {changed_pixels} pixels");
    }
    pub fn fill(&mut self, x: u32, y: u32, rgba: [u8; 4]) {
        self.fill_in(x, y, rgba, None);
    }

    pub fn fill_in(&mut self, x: u32, y: u32, rgba: [u8; 4], region: Option<roko_session::Rect>) {
        if self.mutation_pending() {
            self.message = "An edit is still pending".into();
            return;
        }
        if let (Some(target), Some(layer)) = (self.version(), self.layer) {
            self.submit(
                Action::Fill {
                    target,
                    layer,
                    x,
                    y,
                    rgba,
                    region,
                },
                TaskKind::StartPixelJob,
            );
        }
    }

    pub fn cancel_pixel_job(&mut self) {
        if let Some(job) = self.pixel_job {
            self.submit(Action::Cancel { job }, TaskKind::CancelPixelJob);
        }
    }
}
