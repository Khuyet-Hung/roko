use crate::tool::PixelTool;
use crate::{Editor, controller::TaskKind};
use egui::{Color32, Ui};
use roko_session::Action;

impl Editor {
    pub(crate) fn inspector(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        ui.heading("Pixel tools");
        ui.horizontal_wrapped(|ui| {
            for (tool, label) in [
                (PixelTool::Pencil, "Pencil  B"),
                (PixelTool::Eraser, "Eraser  E"),
                (PixelTool::Fill, "Fill  G"),
                (PixelTool::Rectangle, "Rectangle  R"),
            ] {
                if ui.selectable_label(self.tool == tool, label).clicked() {
                    self.canvas.cancel();
                    self.tool = tool;
                }
            }
        });
        self.canvas.sync_selection(&self.controller);
        self.sync_resize();
        if let Some(rect) = self.canvas.selection_rect(&self.controller) {
            ui.label(format!(
                "Region {}, {} · {} × {}",
                rect.x, rect.y, rect.width, rect.height
            ));
            ui.add_enabled_ui(!self.controller.mutation_pending(), |ui| {
                if ui.button("Fill region").clicked() {
                    self.canvas.edit_selection(&mut self.controller, self.color);
                }
                if ui.button("Clear region").clicked() {
                    self.canvas.edit_selection(&mut self.controller, [0; 4]);
                }
                if ui.button("Flip horizontal").clicked() {
                    self.controller
                        .flip(rect, roko_session::FlipAxis::Horizontal);
                }
                if ui.button("Flip vertical").clicked() {
                    self.controller.flip(rect, roko_session::FlipAxis::Vertical);
                }
                if ui.button("Rotate right 90°").clicked() {
                    self.controller
                        .rotate(rect, roko_session::RotationDirection::Clockwise);
                }
                if ui.button("Rotate left 90°").clicked() {
                    self.controller
                        .rotate(rect, roko_session::RotationDirection::Counterclockwise);
                }
                self.resize_panel(ui, rect);
            });
            if ui.button("Deselect  Esc").clicked() {
                self.canvas.deselect();
                self.sync_resize();
            }
        }
        self.transfer_panel(ui);
        if self.controller.pixel_job.is_some() && ui.button("Cancel operation").clicked() {
            self.controller.cancel_pixel_job();
        }
        ui.add_space(8.0);
        ui.label("Color");
        ui.color_edit_button_srgba_unmultiplied(&mut self.color);
        let palette = [
            [22, 24, 29, 255],
            [255, 255, 255, 255],
            [255, 83, 97, 255],
            [255, 196, 76, 255],
            [78, 216, 158, 255],
            [75, 195, 255, 255],
            [157, 117, 255, 255],
            [235, 139, 208, 255],
        ];
        ui.horizontal_wrapped(|ui| {
            for rgba in palette {
                let color = Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
                if ui
                    .add(egui::Button::new("   ").fill(color))
                    .on_hover_text(format!(
                        "RGBA {}, {}, {}, {}",
                        rgba[0], rgba[1], rgba[2], rgba[3]
                    ))
                    .clicked()
                {
                    self.canvas.cancel();
                    self.color = rgba;
                    if self.tool == PixelTool::Eraser {
                        self.tool = PixelTool::Pencil;
                    }
                }
            }
        });
        ui.label(format!(
            "RGBA  {}  {}  {}  {}",
            self.color[0], self.color[1], self.color[2], self.color[3]
        ));
        ui.separator();
        ui.heading("Documents");
        for info in self.controller.documents.clone() {
            let dirty = !self.controller.saved.contains(&info.version);
            let label = format!(
                "{}{}",
                info.version.document.document_id,
                if dirty { " *" } else { "" }
            );
            if ui
                .selectable_label(
                    self.controller.active.as_ref() == Some(&info.version.document),
                    label,
                )
                .clicked()
            {
                self.canvas.cancel();
                self.controller.active = Some(info.version.document);
                self.controller.reconcile();
            }
        }
        if ui
            .add_enabled(
                self.controller.current().is_some() && !self.controller.mutation_pending(),
                egui::Button::new("Close document"),
            )
            .clicked()
        {
            self.canvas.cancel();
            if let Some(info) = self.controller.current()
                && self.controller.saved.contains(&info.version)
            {
                self.controller.submit(
                    Action::Close {
                        target: info.version.clone(),
                    },
                    TaskKind::Mutation {
                        default_layer: false,
                    },
                );
            } else {
                self.close_doc = true;
            }
        }
        ui.separator();
        ui.heading("Layers");
        if let Some(info) = self.controller.current().cloned() {
            for layer in info.layers.iter().rev() {
                ui.push_id(layer.id, |ui| {
                    if ui
                        .selectable_label(self.controller.layer == Some(layer.id), &layer.name)
                        .clicked()
                    {
                        self.canvas.cancel();
                        self.controller.layer = Some(layer.id);
                    }
                });
            }
            if info.layers.is_empty() {
                ui.weak("Add a layer to start drawing");
            }
            ui.text_edit_singleline(&mut self.layer_name);
            if ui
                .add_enabled(
                    !self.controller.mutation_pending(),
                    egui::Button::new("Add layer"),
                )
                .clicked()
            {
                self.canvas.cancel();
                self.controller.add_layer(self.layer_name.clone());
            }
        } else {
            ui.weak("No document selected");
        }
        ui.separator();
        ui.label("View");
        ui.horizontal(|ui| {
            if ui.button("−").clicked() {
                self.canvas.cancel();
                self.canvas.view.zoom = self.canvas.view.zoom.saturating_sub(1).max(1);
            }
            ui.label(format!("{}×", self.canvas.view.zoom));
            if ui.button("+").clicked() {
                self.canvas.cancel();
                self.canvas.view.zoom = (self.canvas.view.zoom + 1).min(64);
            }
            if ui.button("Center").clicked() {
                self.canvas.cancel();
                self.canvas.view.pan = egui::Vec2::ZERO;
            }
        });
        ui.checkbox(&mut self.canvas.grid, "Pixel grid");
        ui.weak("Wheel: zoom · Middle drag / arrows: pan");
        ui.separator();
        ui.collapsing("AI connection", |ui| {
            ui.label("MCP can edit this session");
            if ui.button("Copy endpoint path").clicked() {
                ui.ctx()
                    .copy_text(self.endpoint.to_string_lossy().into_owned());
            }
            ui.label(egui::RichText::new(self.endpoint.display().to_string()).small());
            ui.weak("Use --connect with this path");
        });
        ui.collapsing("Project folder", |ui| {
            ui.label(self.root.display().to_string());
            ui.weak("Open/save paths are relative to this folder");
        });
    }

    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.new_open {
            egui::Window::new("New pixel document")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.new_name);
                    ui.horizontal(|ui| {
                        ui.label("Width");
                        ui.add(egui::DragValue::new(&mut self.width).range(1..=1024));
                        ui.label("Height");
                        ui.add(egui::DragValue::new(&mut self.height).range(1..=1024));
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !self.controller.mutation_pending(),
                                egui::Button::new("Create"),
                            )
                            .clicked()
                        {
                            self.controller.submit(
                                Action::Create {
                                    document_id: self.new_name.clone(),
                                    width: self.width,
                                    height: self.height,
                                },
                                TaskKind::Mutation {
                                    default_layer: true,
                                },
                            );
                            self.new_open = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.new_open = false;
                        }
                    });
                });
        }
        if self.close_doc {
            egui::Window::new("Close document?")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        "Unsaved changes in this document will be lost. Save it first if needed.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Close document").clicked() {
                            if let Some(target) = self.controller.version() {
                                self.controller.submit(
                                    Action::Close { target },
                                    TaskKind::Mutation {
                                        default_layer: false,
                                    },
                                );
                            }
                            self.close_doc = false;
                        }
                        if ui.button("Keep editing").clicked() {
                            self.close_doc = false;
                        }
                    });
                });
        }
    }
}
