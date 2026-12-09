use super::Canvas;
use crate::controller::Controller;
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};
use roko_session::{Command, Rect as PixelRect, Version};

pub(super) struct Region {
    target: Version,
    layer: u64,
    anchor: (u32, u32),
    end: (u32, u32),
}

impl Region {
    fn rect(&self) -> PixelRect {
        PixelRect {
            x: self.anchor.0.min(self.end.0),
            y: self.anchor.1.min(self.end.1),
            width: self.anchor.0.abs_diff(self.end.0) + 1,
            height: self.anchor.1.abs_diff(self.end.1) + 1,
        }
    }
}

impl Canvas {
    pub fn apply_selection_update(&mut self, controller: &mut Controller) {
        if std::mem::take(&mut controller.selection_clear_requested) {
            self.deselect();
            controller.selection_update = None;
            return;
        }
        let Some((target, layer, region)) = controller.selection_update.clone() else {
            return;
        };
        let Some(current) = controller.version() else {
            controller.selection_update = None;
            return;
        };
        if current.document != target.document || controller.layer != Some(layer) {
            controller.selection_update = None;
            return;
        }
        if current.revision < target.revision {
            return;
        }
        self.start_selection(current, layer, (region.x, region.y));
        self.selection.as_mut().expect("selection initialized").end =
            (region.x + region.width - 1, region.y + region.height - 1);
        self.selecting = false;
        controller.selection_update = None;
    }
    pub fn deselect(&mut self) {
        self.selection = None;
        self.selecting = false;
    }

    pub fn selection_rect(&self, controller: &Controller) -> Option<PixelRect> {
        self.selection
            .as_ref()
            .filter(|region| {
                !self.selecting
                    && Some(&region.target.document)
                        == controller
                            .version()
                            .as_ref()
                            .map(|version| &version.document)
                    && Some(region.layer) == controller.layer
            })
            .map(Region::rect)
    }

    pub fn edit_selection(&mut self, controller: &mut Controller, rgba: [u8; 4]) {
        if let Some(rect) = self.selection_rect(controller) {
            let layer = self.selection.as_ref().expect("selected region").layer;
            controller.edit(vec![Command::WritePixels {
                layer,
                rect,
                rgba: rgba.repeat(rect.width as usize * rect.height as usize),
            }]);
        }
    }

    pub(crate) fn sync_selection(&mut self, controller: &Controller) {
        let current = controller.version();
        if self.selection.as_ref().is_some_and(|region| {
            Some(&region.target.document) != current.as_ref().map(|version| &version.document)
                || Some(region.layer) != controller.layer
                || (self.selecting && Some(&region.target) != current.as_ref())
        }) {
            self.deselect();
        } else if let (Some(region), Some(version)) = (&mut self.selection, current) {
            region.target = version;
        }
    }

    pub(super) fn start_selection(&mut self, target: Version, layer: u64, anchor: (u32, u32)) {
        self.selection = Some(Region {
            target,
            layer,
            anchor,
            end: anchor,
        });
        self.selecting = true;
    }

    pub(super) fn update_selection(
        &mut self,
        pos: Pos2,
        canvas: Rect,
        dimensions: [u32; 2],
        dpi: f32,
    ) {
        if !self.selecting {
            return;
        }
        let point = pos.clamp(
            canvas.min,
            canvas.max - Vec2::splat(self.view.zoom as f32 / dpi * 0.5),
        );
        if let Some(pixel) = self.view.pixel(point, canvas, dimensions, dpi)
            && let Some(region) = &mut self.selection
        {
            region.end = pixel;
        }
    }

    pub(super) fn paint_selection(
        &self,
        painter: &egui::Painter,
        canvas: Rect,
        size: f32,
        dpi: f32,
    ) {
        if let Some(region) = &self.selection {
            let rect = region.rect();
            let screen = Rect::from_min_size(
                canvas.min + Vec2::new(rect.x as f32, rect.y as f32) * size,
                Vec2::new(rect.width as f32, rect.height as f32) * size,
            );
            painter.rect_stroke(
                screen,
                0.0,
                Stroke::new(3.0 / dpi, Color32::BLACK),
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                screen,
                0.0,
                Stroke::new(1.0 / dpi, Color32::WHITE),
                StrokeKind::Inside,
            );
        }
    }
}

#[cfg(test)]
mod tests;
