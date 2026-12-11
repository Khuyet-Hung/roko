use crate::tool::PixelTool;
use crate::{canvas::Canvas, controller::Controller};
use egui::{Color32, Key, Modifiers, Ui};
use roko_session::{ClientId, GatewayHandle, SessionId};
use std::{path::PathBuf, time::Duration};

#[cfg(test)]
mod tests;

pub struct Editor {
    pub(crate) recovery: Option<roko_session::RecoveryHandle>,
    pub(crate) recovery_open: bool,
    pub(crate) controller: Controller,
    pub(crate) canvas: Canvas,
    pub(crate) resize_controls: crate::resize_panel::ResizeControls,
    pub(crate) palette_selection: Option<(roko_session::DocumentRef, Vec<[u8; 4]>, usize)>,
    pub(crate) timeline: crate::timeline::TimelineState,
    pub(crate) tags: crate::tag_panel::TagControls,
    pub(crate) color: [u8; 4],
    pub(crate) tool: PixelTool,
    pub(crate) endpoint: PathBuf,
    pub(crate) root: PathBuf,
    pub(crate) file_path: String,
    pub(crate) sheet_columns: u32,
    pub(crate) layer_name: String,
    pub(crate) new_open: bool,
    pub(crate) new_name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) close_doc: bool,
}

impl Editor {
    pub fn new(
        handle: GatewayHandle,
        session: SessionId,
        client: ClientId,
        endpoint: PathBuf,
        root: PathBuf,
    ) -> Self {
        Self {
            recovery: None,
            recovery_open: false,
            controller: Controller::new(handle, session, client),
            canvas: Canvas::default(),
            resize_controls: crate::resize_panel::ResizeControls::default(),
            palette_selection: None,
            timeline: crate::timeline::TimelineState::default(),
            tags: crate::tag_panel::TagControls::default(),
            color: [75, 195, 255, 255],
            tool: PixelTool::Pencil,
            endpoint,
            root,
            file_path: "project.roko".into(),
            sheet_columns: 0,
            layer_name: "Layer".into(),
            new_open: false,
            new_name: "Untitled".into(),
            width: 32,
            height: 32,
            close_doc: false,
        }
    }

    pub fn has_unsaved(&self) -> bool {
        self.canvas.drawing() || self.controller.has_unsaved()
    }

    pub fn cancel_stroke(&mut self) {
        self.canvas.cancel();
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.controller.tick();
        if !ui.ctx().input(|input| input.focused) {
            self.controller.playback.pause();
        }
        self.sync_frame_context();
        self.canvas.apply_selection_update(&mut self.controller);
        self.shortcuts(ui);
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_enabled_ui(!self.controller.fatal, |ui| self.toolbar(ui));
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            self.recovery_status(ui);
            ui.horizontal(|ui| {
                ui.label(&self.controller.message);
                if let Some(info) = self.controller.current() {
                    ui.separator();
                    ui.label(format!(
                        "{} × {}  ·  rev {}",
                        info.width, info.height, info.version.revision
                    ));
                }
                ui.separator();
                ui.label(format!(
                    "{}×  ·  display {:.0}%",
                    self.canvas.view.zoom,
                    ui.ctx().pixels_per_point() * 100.0
                ));
            });
        });
        egui::Panel::right("inspector")
            .default_size(240.0)
            .min_size(200.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
            });
        egui::Panel::bottom("timeline").show(ui, |ui| self.timeline_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.add_enabled_ui(!self.new_open && !self.close_doc, |ui| {
                    self.canvas
                        .show(ui, &mut self.controller, self.color, self.tool)
                });
            });
        self.dialogs(ui.ctx());
        self.recovery_dialog(ui.ctx());
        ui.ctx()
            .request_repaint_after(
                self.controller
                    .playback_repaint()
                    .min(Duration::from_millis(
                        if self.controller.pending.is_empty() && !self.canvas.drawing() {
                            100
                        } else {
                            16
                        },
                    )),
            );
    }

    fn shortcuts(&mut self, ui: &Ui) {
        if ui.ctx().egui_wants_keyboard_input()
            || !ui.is_enabled()
            || self.new_open
            || self.close_doc
        {
            return;
        }
        let ctx = ui.ctx();
        self.transfer_shortcuts(ctx);
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
            self.canvas.cancel();
            self.controller.history(true);
        } else if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Z)) {
            self.canvas.cancel();
            self.controller.history(false);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Y)) {
            self.canvas.cancel();
            self.controller.history(true);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::N)) {
            self.canvas.cancel();
            self.new_open = true;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::S)) {
            self.canvas.cancel();
            self.controller.file("save", self.file_path.clone());
        }
        if ctx.input(|input| input.key_pressed(Key::B)) {
            self.canvas.cancel();
            self.tool = PixelTool::Pencil;
        }
        if ctx.input(|input| input.key_pressed(Key::E)) {
            self.canvas.cancel();
            self.tool = PixelTool::Eraser;
        }
        if ctx.input(|input| input.key_pressed(Key::G)) {
            self.canvas.cancel();
            self.tool = PixelTool::Fill;
        }
        if ctx.input(|input| input.key_pressed(Key::R)) {
            self.canvas.cancel();
            self.tool = PixelTool::Rectangle;
        }
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            let resizing = self.canvas.resizing();
            self.canvas.cancel();
            if !resizing {
                self.canvas.deselect();
            }
            self.controller.cancel_clipboard_mode();
        }
        let pan = ctx.input(|input| {
            egui::vec2(
                if input.key_pressed(Key::ArrowRight) {
                    16.0
                } else if input.key_pressed(Key::ArrowLeft) {
                    -16.0
                } else {
                    0.0
                },
                if input.key_pressed(Key::ArrowDown) {
                    16.0
                } else if input.key_pressed(Key::ArrowUp) {
                    -16.0
                } else {
                    0.0
                },
            )
        });
        if pan != egui::Vec2::ZERO {
            self.canvas.cancel();
            self.canvas.view.pan += pan;
        }
    }

    pub(crate) fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading(egui::RichText::new("ROKO").color(Color32::from_rgb(90, 207, 235)));
            ui.separator();
            if ui.button("New").clicked() {
                self.canvas.cancel();
                self.new_open = true;
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.file_path)
                    .desired_width(170.0)
                    .hint_text("relative project path"),
            );
            ui.add_enabled_ui(
                !self.controller.mutation_pending() && self.controller.file_job.is_none(),
                |ui| {
                    if ui.button("Open").clicked() {
                        self.canvas.cancel();
                        self.controller.file("open", self.file_path.clone());
                    }
                    if ui
                        .add_enabled(
                            self.controller.current().is_some(),
                            egui::Button::new("Save"),
                        )
                        .clicked()
                    {
                        self.canvas.cancel();
                        self.controller.file("save", self.file_path.clone());
                    }
                    if ui
                        .add_enabled(
                            self.controller.current().is_some(),
                            egui::Button::new("Export PNG"),
                        )
                        .clicked()
                    {
                        self.canvas.cancel();
                        let path = PathBuf::from(&self.file_path).with_extension("png");
                        self.controller
                            .file("export", path.to_string_lossy().into_owned());
                    }
                },
            );
            ui.label("Columns (0=Auto)");
            ui.add(
                egui::DragValue::new(&mut self.sheet_columns).range(0..=roko_session::MAX_FRAMES),
            );
            if ui
                .add_enabled(
                    self.controller.current().is_some()
                        && !self.controller.mutation_pending()
                        && self.controller.file_job.is_none(),
                    egui::Button::new("Export sheet"),
                )
                .on_hover_text(
                    "Export all frames and tags into a new .spritesheet folder beside this path",
                )
                .clicked()
            {
                self.canvas.cancel();
                let path = PathBuf::from(&self.file_path).with_extension("spritesheet");
                self.controller
                    .export_spritesheet(path.to_string_lossy().into_owned(), self.sheet_columns);
            }
            ui.separator();
            let can_undo = self.controller.current().is_some_and(|info| info.can_undo)
                && !self.controller.mutation_pending();
            let can_redo = self.controller.current().is_some_and(|info| info.can_redo)
                && !self.controller.mutation_pending();
            if ui
                .add_enabled(can_undo, egui::Button::new("Undo"))
                .clicked()
            {
                self.canvas.cancel();
                self.controller.history(false);
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("Redo"))
                .clicked()
            {
                self.canvas.cancel();
                self.controller.history(true);
            }
        });
    }
}
