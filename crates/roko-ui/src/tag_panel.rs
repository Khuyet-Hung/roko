use crate::editor::Editor;
use roko_session::{Command, DocumentInfo, DocumentRef, MAX_TAGS, Tag};

#[derive(Default)]
pub(crate) struct TagControls {
    document: Option<DocumentRef>,
    pub selected: Option<u64>,
    observed: Option<Tag>,
    pub name: String,
    pub start: u64,
    pub end: u64,
}

impl Editor {
    pub(crate) fn select_tag(&mut self, id: Option<u64>) {
        self.sync_tags();
        self.tags.selected = id;
        self.tags.observed = None;
        if let Some(tag) = self
            .controller
            .current()
            .and_then(|info| info.tags.iter().find(|tag| Some(tag.id) == id))
            .cloned()
        {
            self.select_frame(tag.start_frame);
        } else {
            self.tags.name.clear();
            self.tags.start = self.controller.frame_id().unwrap_or(1);
            self.tags.end = self.tags.start;
        }
        self.sync_tags();
    }

    pub(crate) fn sync_tags(&mut self) {
        let Some(info) = self.controller.current().cloned() else {
            return;
        };
        if self.tags.document.as_ref() != Some(&info.version.document) {
            self.tags = TagControls {
                document: Some(info.version.document.clone()),
                start: self.controller.frame_id().unwrap_or(1),
                end: self.controller.frame_id().unwrap_or(1),
                ..Default::default()
            };
        }
        if let Some(id) = self.tags.selected {
            if let Some(tag) = info.tags.iter().find(|tag| tag.id == id) {
                if self.tags.observed.as_ref() != Some(tag) {
                    self.tags.name = tag.name.clone();
                    self.tags.start = tag.start_frame;
                    self.tags.end = tag.end_frame;
                    self.tags.observed = Some(tag.clone());
                }
            } else {
                self.tags.selected = None;
                self.tags.observed = None;
                self.tags.name.clear();
            }
        }
    }

    pub(crate) fn apply_tag(&mut self) {
        if self.controller.mutation_pending() {
            return;
        }
        let Some(info) = self.controller.current() else {
            return;
        };
        let command = if let Some(id) = self.tags.selected {
            Command::UpdateTag {
                id,
                name: self.tags.name.clone(),
                start_frame: self.tags.start,
                end_frame: self.tags.end,
            }
        } else {
            let Some(id) = info.last_tag_id.checked_add(1) else {
                self.controller.message = "Tag ID counter exhausted".into();
                return;
            };
            Command::CreateTag {
                id,
                name: self.tags.name.clone(),
                start_frame: self.tags.start,
                end_frame: self.tags.end,
            }
        };
        self.controller.edit(vec![command]);
    }

    pub(crate) fn delete_tag(&mut self) {
        if !self.controller.mutation_pending()
            && let Some(id) = self.tags.selected
        {
            self.controller.edit(vec![Command::DeleteTag { id }]);
        }
    }

    pub(crate) fn choose_playback_tag(&mut self, id: Option<u64>) {
        if self.controller.playback_tag != id {
            self.controller.playback.clear();
            self.controller.playback_tag = id;
        }
    }

    pub(crate) fn tag_panel(&mut self, ui: &mut egui::Ui) {
        self.sync_tags();
        let Some(info) = self.controller.current().cloned() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Tags · {}/{}", info.tags.len(), MAX_TAGS));
            let mut selected = self.tags.selected;
            egui::ComboBox::from_id_salt("edit_tag")
                .selected_text(
                    info.tags
                        .iter()
                        .find(|tag| Some(tag.id) == selected)
                        .map_or("New tag", |tag| tag.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected, None, "New tag");
                    for tag in &info.tags {
                        ui.selectable_value(&mut selected, Some(tag.id), &tag.name);
                    }
                });
            if selected != self.tags.selected {
                self.select_tag(selected);
            }
            ui.add_enabled_ui(!self.controller.mutation_pending(), |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.tags.name)
                        .hint_text("Tag name")
                        .desired_width(110.0),
                );
                frame_picker(ui, "Start", &mut self.tags.start, &info);
                frame_picker(ui, "End", &mut self.tags.end, &info);
                if ui
                    .add_enabled(
                        self.tags.selected.is_some() || info.tags.len() < MAX_TAGS,
                        egui::Button::new(if self.tags.selected.is_some() {
                            "Apply tag"
                        } else {
                            "Create tag"
                        }),
                    )
                    .clicked()
                {
                    self.apply_tag();
                }
                if ui
                    .add_enabled(
                        self.tags.selected.is_some(),
                        egui::Button::new("Delete tag"),
                    )
                    .clicked()
                {
                    self.delete_tag();
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Playback range");
            let mut scope = self.controller.playback_tag;
            egui::ComboBox::from_id_salt("playback_tag")
                .selected_text(if scope.is_none() {
                    "All frames"
                } else {
                    info.tags
                        .iter()
                        .find(|tag| Some(tag.id) == scope)
                        .map_or("Missing tag", |tag| tag.name.as_str())
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut scope, None, "All frames");
                    for tag in &info.tags {
                        ui.selectable_value(&mut scope, Some(tag.id), &tag.name);
                    }
                });
            self.choose_playback_tag(scope);
            ui.label("Tag endpoints must be changed before deleting their frames");
        });
    }
}

fn frame_picker(ui: &mut egui::Ui, label: &str, value: &mut u64, info: &DocumentInfo) {
    ui.label(label);
    let selected = info
        .frames
        .iter()
        .position(|frame| frame.id == *value)
        .map_or_else(
            || "Missing frame".into(),
            |index| format!("Frame {}", index + 1),
        );
    egui::ComboBox::from_id_salt(label)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for (index, frame) in info.frames.iter().enumerate() {
                ui.selectable_value(value, frame.id, format!("Frame {}", index + 1));
            }
        });
}
