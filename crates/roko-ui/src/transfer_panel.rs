use crate::Editor;
use egui::{Event, Key, Modifiers, Ui};

impl Editor {
    pub(crate) fn copy_selection(&mut self, cut: bool) {
        self.canvas.cancel();
        if let Some(region) = self.canvas.selection_rect(&self.controller) {
            self.controller.copy_region(region, cut);
        } else {
            self.controller.message = "Select a region first".into();
        }
    }

    pub(crate) fn transfer_shortcuts(&mut self, ctx: &egui::Context) {
        let (copy, cut, paste) = ctx.input_mut(|input| {
            let copy = input.consume_key(Modifiers::COMMAND, Key::C)
                || input
                    .events
                    .iter()
                    .any(|event| matches!(event, Event::Copy));
            let cut = input.consume_key(Modifiers::COMMAND, Key::X)
                || input.events.iter().any(|event| matches!(event, Event::Cut));
            let paste = input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::V)
                || input
                    .events
                    .iter()
                    .any(|event| matches!(event, Event::Paste(_)));
            (copy, cut, paste)
        });
        if copy {
            self.copy_selection(false);
        } else if cut {
            self.copy_selection(true);
        } else if paste {
            self.canvas.cancel();
            self.controller.paste(
                self.controller.destination[0],
                self.controller.destination[1],
            );
        }
    }

    pub(crate) fn transfer_panel(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label("Roko clipboard");
        if let Some(clipboard) = &self.controller.clipboard {
            ui.weak(format!(
                "Last used: {} × {} pixels",
                clipboard.width, clipboard.height
            ));
        }
        let region = self.canvas.selection_rect(&self.controller);
        ui.add_enabled_ui(!self.controller.mutation_pending(), |ui| {
            ui.add_enabled_ui(region.is_some(), |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Copy  Ctrl+C").clicked() {
                        self.copy_selection(false);
                    }
                    if ui.button("Cut  Ctrl+X").clicked() {
                        self.copy_selection(true);
                    }
                });
            });
            if self.controller.transfer_source.is_some() {
                ui.label("Click canvas to set paste destination");
                ui.label(format!(
                    "Paste at {}, {}",
                    self.controller.destination[0], self.controller.destination[1]
                ));
            }
            let can_paste = self.controller.current().is_some() && self.controller.layer.is_some();
            if ui
                .add_enabled(can_paste, egui::Button::new("Paste  Ctrl+Shift+V"))
                .clicked()
            {
                self.canvas.cancel();
                self.controller.paste(
                    self.controller.destination[0],
                    self.controller.destination[1],
                );
            }
        });
    }
}
