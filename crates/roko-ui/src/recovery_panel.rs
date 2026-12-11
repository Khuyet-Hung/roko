use crate::Editor;
#[cfg(test)]
mod tests;

impl Editor {
    pub fn attach_recovery(&mut self, handle: roko_session::RecoveryHandle) {
        self.recovery = Some(handle);
    }

    pub(crate) fn recovery_status(&mut self, ui: &mut egui::Ui) {
        let Some(handle) = &self.recovery else { return };
        let status = handle.status();
        ui.horizontal(|ui| {
            if ui.button("Recovery snapshots").clicked() {
                self.canvas.cancel();
                self.recovery_open = true;
            }
            ui.label(format!("Autosave: {} checkpoints", status.checkpoints));
            if let Some(error) = status.error {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
        });
    }

    pub(crate) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        if !self.recovery_open {
            return;
        }
        let Some(handle) = &self.recovery else { return };
        let status = handle.status();
        let mut open = self.recovery_open;
        let mut selected = None;
        egui::Window::new("Recovery snapshots").open(&mut open).default_width(620.0).show(ctx, |ui| {
        ui.label("Open a snapshot, then Save to your chosen project path. Existing projects are preserved.");
        ui.label("Autosave runs every 30 seconds. Changes after the last checkpoint may be lost after a crash.");
        if let Some(error) = &status.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if status.entries.is_empty() { ui.label("No snapshots available yet."); }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for entry in status.entries {
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.controller.mutation_pending() && self.controller.file_job.is_none(), egui::Button::new("Open snapshot")).clicked() {
                        selected = Some(entry.path.clone());
                    }
                    let age = entry.modified.elapsed().map_or(0, |value| value.as_secs());
                    ui.label(format!("{} KiB · {age} seconds ago", entry.bytes.div_ceil(1024)));
                });
                ui.label(entry.path.display().to_string());
                ui.separator();
            }
        });
    });
        self.recovery_open = open;
        if let Some(path) = selected {
            self.canvas.cancel();
            let Ok(relative) = path.strip_prefix(&self.root) else {
                self.controller.message = "Recovery path is outside the configured root".into();
                return;
            };
            self.controller.recovery_open_pending = true;
            self.controller
                .file("open", relative.to_string_lossy().replace('\\', "/"));
            self.file_path = "recovered.roko".into();
            self.recovery_open = false;
        }
    }
}
