use crate::Editor;
use roko_session::{DocumentRef, Rect};

#[derive(Default)]
pub(crate) struct ResizeControls {
    source: Option<(DocumentRef, u64, Rect)>,
    pub(crate) dimensions: [u32; 2],
}

impl ResizeControls {
    pub(crate) fn sync(&mut self, source: Option<(DocumentRef, u64, Rect)>) {
        if self.source != source {
            self.dimensions = source
                .as_ref()
                .map_or([1, 1], |(_, _, region)| [region.width, region.height]);
            self.source = source;
        }
    }
}

impl Editor {
    pub(crate) fn sync_resize(&mut self) {
        let source = self
            .canvas
            .selection_rect(&self.controller)
            .and_then(|region| {
                Some((
                    self.controller.version()?.document,
                    self.controller.layer?,
                    region,
                ))
            });
        self.resize_controls.sync(source);
    }

    pub(crate) fn resize_panel(&mut self, ui: &mut egui::Ui, region: Rect) {
        ui.label("Resize · nearest-neighbor");
        ui.horizontal(|ui| {
            let width_label = ui.label("Width");
            ui.add(egui::DragValue::new(&mut self.resize_controls.dimensions[0]).range(1..=1024))
                .labelled_by(width_label.id);
            let height_label = ui.label("Height");
            ui.add(egui::DragValue::new(&mut self.resize_controls.dimensions[1]).range(1..=1024))
                .labelled_by(height_label.id);
        });
        if ui.button("Resize region").clicked() {
            self.controller.resize(
                region,
                self.resize_controls.dimensions[0],
                self.resize_controls.dimensions[1],
            );
        }
    }
}
