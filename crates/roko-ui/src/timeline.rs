use crate::Editor;
use roko_session::{
    Command, DEFAULT_FRAME_DURATION_MS, DocumentRef, MAX_FRAME_DURATION_MS, MAX_FRAMES,
};

#[derive(Default)]
pub(crate) struct TimelineState {
    context: Option<(DocumentRef, u64)>,
    observed_duration: Option<u32>,
    duration: u32,
}

impl Editor {
    pub(crate) fn sync_frame_context(&mut self) {
        let context = self.controller.current().and_then(|info| {
            self.controller
                .frame_id()
                .map(|frame| (info.version.document.clone(), frame))
        });
        if self.timeline.context != context {
            self.canvas.deselect();
            self.controller.want_resize_preview(None);
            self.controller.selection_update = None;
            self.timeline.context = context;
            self.timeline.observed_duration = None;
        }
        let duration = self.controller.current().and_then(|info| {
            info.frames
                .iter()
                .find(|frame| Some(frame.id) == self.controller.frame_id())
                .map(|frame| frame.duration_ms)
        });
        if self.timeline.observed_duration != duration {
            self.timeline.duration = duration.unwrap_or(DEFAULT_FRAME_DURATION_MS);
            self.timeline.observed_duration = duration;
        }
    }

    pub(crate) fn select_frame(&mut self, frame: u64) {
        if self.controller.mutation_pending()
            || !self
                .controller
                .current()
                .is_some_and(|info| info.frames.iter().any(|value| value.id == frame))
        {
            return;
        }
        self.controller.frame = Some(frame);
        self.controller.playback.pause();
        self.controller.preview = None;
        self.sync_frame_context();
    }

    pub(crate) fn add_frame(&mut self, duplicate: bool) {
        let Some(info) = self.controller.current() else {
            return;
        };
        let Some(after) = self.controller.frame_id() else {
            return;
        };
        if info.frames.len() == MAX_FRAMES {
            return;
        }
        let Some(id) = info.last_frame_id.checked_add(1) else {
            self.controller.message = "Frame counter exhausted".into();
            return;
        };
        let duration_ms = if duplicate {
            info.frames
                .iter()
                .find(|frame| frame.id == after)
                .map(|frame| frame.duration_ms)
                .unwrap_or(DEFAULT_FRAME_DURATION_MS)
        } else {
            DEFAULT_FRAME_DURATION_MS
        };
        self.canvas.cancel();
        self.controller.edit(vec![Command::CreateFrame {
            id,
            after,
            source: duplicate.then_some(after),
            duration_ms,
        }]);
    }

    pub(crate) fn delete_frame(&mut self) {
        if self
            .controller
            .current()
            .is_none_or(|info| info.frames.len() <= 1)
        {
            return;
        }
        if let Some(frame) = self.controller.frame_id() {
            self.canvas.deselect();
            self.controller.edit(vec![Command::DeleteFrame { frame }]);
        }
    }

    pub(crate) fn set_frame_duration(&mut self, duration_ms: u32) {
        if let Some(frame) = self.controller.frame_id() {
            self.canvas.cancel();
            self.controller
                .edit(vec![Command::SetFrameDuration { frame, duration_ms }]);
        }
    }

    pub(crate) fn timeline_panel(&mut self, ui: &mut egui::Ui) {
        self.sync_frame_context();
        let Some(info) = self.controller.current().cloned() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong("Timeline");
            if ui
                .add_enabled(
                    !self.controller.mutation_pending(),
                    egui::Button::new(if self.controller.playback.wanted {
                        "Pause"
                    } else {
                        "Play"
                    }),
                )
                .clicked()
            {
                self.canvas.cancel();
                self.controller.want_resize_preview(None);
                self.controller.toggle_playback();
            }
            ui.checkbox(&mut self.controller.playback.looping, "Loop");
            ui.label(format!("{}/{} frames", info.frames.len(), MAX_FRAMES));
            ui.add_enabled_ui(!self.controller.mutation_pending(), |ui| {
                if ui
                    .add_enabled(
                        info.frames.len() < MAX_FRAMES,
                        egui::Button::new("Add frame"),
                    )
                    .clicked()
                {
                    self.add_frame(false);
                }
                if ui
                    .add_enabled(
                        info.frames.len() < MAX_FRAMES,
                        egui::Button::new("Duplicate frame"),
                    )
                    .clicked()
                {
                    self.add_frame(true);
                }
                if ui
                    .add_enabled(info.frames.len() > 1, egui::Button::new("Delete frame"))
                    .clicked()
                {
                    self.delete_frame();
                }
                ui.label("Duration ms");
                ui.add(
                    egui::DragValue::new(&mut self.timeline.duration)
                        .range(1..=MAX_FRAME_DURATION_MS),
                );
                if ui
                    .add_enabled(
                        Some(self.timeline.duration) != self.timeline.observed_duration,
                        egui::Button::new("Apply duration"),
                    )
                    .clicked()
                {
                    self.set_frame_duration(self.timeline.duration);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            let onion = &mut self.controller.onion;
            ui.checkbox(&mut onion.enabled, "Onion skin");
            ui.add_enabled_ui(onion.enabled, |ui| {
                ui.checkbox(&mut onion.previous, "Previous");
                ui.checkbox(&mut onion.next, "Next");
                ui.add(egui::Slider::new(&mut onion.opacity, 0..=100).text("Opacity %"));
                ui.label("Previous: red · Next: blue");
            });
        });
        self.controller.tick_onion();
        egui::ScrollArea::horizontal()
            .id_salt("frame_strip")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, frame) in info.frames.iter().enumerate() {
                        if ui
                            .add_enabled(
                                !self.controller.mutation_pending(),
                                egui::Button::new(format!(
                                    "Frame {} · {} ms",
                                    index + 1,
                                    frame.duration_ms
                                ))
                                .selected(Some(frame.id) == self.controller.frame_id()),
                            )
                            .on_hover_text(format!("Frame ID {}", frame.id))
                            .clicked()
                        {
                            self.select_frame(frame.id);
                        }
                    }
                });
            });
        self.tag_panel(ui);
    }
}
