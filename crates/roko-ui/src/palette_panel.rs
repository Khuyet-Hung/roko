use crate::{Editor, tool::PixelTool};
use egui::{Color32, Ui};
use roko_session::{Command, MAX_PALETTE_COLORS};

impl Editor {
    pub(crate) fn palette_panel(&mut self, ui: &mut Ui) {
        let Some(info) = self.controller.current().cloned() else {
            self.palette_selection = None;
            ui.weak("Open a document to use its palette");
            return;
        };
        self.sync_palette_selection(&info.version.document, &info.palette);
        ui.label(format!(
            "Palette · {}/{}",
            info.palette.len(),
            MAX_PALETTE_COLORS
        ));
        egui::ScrollArea::vertical()
            .id_salt("palette_swatches")
            .max_height(120.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, rgba) in info.palette.iter().enumerate() {
                        let color =
                            Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
                        let text_color = if rgba[3] > 128
                            && u16::from(rgba[0]) + u16::from(rgba[1]) + u16::from(rgba[2]) > 384
                        {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        };
                        let selected = self
                            .palette_selection
                            .as_ref()
                            .is_some_and(|(_, _, selected)| *selected == index);
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("{}", index + 1)).color(text_color),
                                )
                                .fill(color)
                                .selected(selected),
                            )
                            .on_hover_text(format!(
                                "Swatch {} · RGBA {}, {}, {}, {}",
                                index + 1,
                                rgba[0],
                                rgba[1],
                                rgba[2],
                                rgba[3]
                            ))
                            .clicked()
                        {
                            self.select_swatch(index);
                        }
                    }
                });
            });
        let selected = self.palette_selection.as_ref().map(|(_, _, index)| *index);
        ui.add_enabled_ui(!self.controller.mutation_pending(), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        info.palette.len() < MAX_PALETTE_COLORS,
                        egui::Button::new("Add color"),
                    )
                    .clicked()
                {
                    self.edit_palette(PaletteEdit::Add);
                }
                if ui
                    .add_enabled(
                        selected.is_some_and(|index| info.palette[index] != self.color),
                        egui::Button::new("Replace color"),
                    )
                    .clicked()
                {
                    self.edit_palette(PaletteEdit::Replace);
                }
                if ui
                    .add_enabled(selected.is_some(), egui::Button::new("Remove color"))
                    .clicked()
                {
                    self.edit_palette(PaletteEdit::Remove);
                }
            });
        });
    }

    fn sync_palette_selection(
        &mut self,
        document: &roko_session::DocumentRef,
        palette: &[[u8; 4]],
    ) {
        if self.palette_selection.as_ref().is_some_and(
            |(selected_document, selected_palette, index)| {
                selected_document != document
                    || selected_palette != palette
                    || *index >= palette.len()
            },
        ) {
            self.palette_selection = None;
        }
    }

    pub(crate) fn select_swatch(&mut self, index: usize) {
        let Some(info) = self.controller.current() else {
            return;
        };
        let Some(color) = info.palette.get(index).copied() else {
            return;
        };
        self.palette_selection = Some((info.version.document.clone(), info.palette.clone(), index));
        self.canvas.cancel();
        self.color = color;
        if self.tool == PixelTool::Eraser {
            self.tool = PixelTool::Pencil;
        }
    }

    pub(crate) fn edit_palette(&mut self, edit: PaletteEdit) {
        let Some(info) = self.controller.current().cloned() else {
            return;
        };
        self.sync_palette_selection(&info.version.document, &info.palette);
        let mut colors = info.palette;
        match edit {
            PaletteEdit::Add if colors.len() < MAX_PALETTE_COLORS => colors.push(self.color),
            PaletteEdit::Replace | PaletteEdit::Remove => {
                let Some((_, _, index)) = self.palette_selection.as_ref() else {
                    return;
                };
                if matches!(edit, PaletteEdit::Replace) {
                    if colors[*index] == self.color {
                        return;
                    }
                    colors[*index] = self.color;
                } else {
                    colors.remove(*index);
                }
            }
            _ => return,
        }
        self.canvas.cancel();
        self.controller.edit(vec![Command::SetPalette { colors }]);
    }
}

pub(crate) enum PaletteEdit {
    Add,
    Replace,
    Remove,
}
