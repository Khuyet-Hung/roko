use super::Canvas;
use crate::controller::Controller;
use egui::{Color32, Pos2, Rect, Stroke as Border, StrokeKind, Vec2};
impl Canvas {
    pub(super) fn sample(
        &mut self,
        pos: Pos2,
        area: Rect,
        canvas: Rect,
        dimensions: [u32; 2],
        dpi: f32,
        controller: &mut Controller,
    ) {
        if let Some(gesture) = &mut self.gesture {
            if let Some((x, y)) = self
                .view
                .pixel(pos, canvas, dimensions, dpi)
                .filter(|_| area.contains(pos))
            {
                if let Err(error) = gesture.stroke.sample(x, y) {
                    self.cancel();
                    controller.message = format!("Stroke discarded: {error}");
                }
            } else {
                gesture.stroke.lift();
            }
        }
    }
}

impl Canvas {
    pub(super) fn paint_stroke(&self, painter: &egui::Painter, area: Rect, canvas: Rect, dpi: f32) {
        let pixel_size = self.view.zoom as f32 / dpi;
        if let Some(gesture) = &self.gesture {
            let color = gesture.stroke.color();
            for (x, y) in gesture.stroke.pixels() {
                let rect = Rect::from_min_size(
                    canvas.min + Vec2::new(x as f32, y as f32) * pixel_size,
                    Vec2::splat(pixel_size),
                );
                if !rect.intersects(area) {
                    continue;
                }
                if color[3] == 0 {
                    painter.rect_stroke(
                        rect,
                        0.0,
                        Border::new(1.0 / dpi, Color32::LIGHT_BLUE),
                        StrokeKind::Inside,
                    );
                } else {
                    painter.rect_filled(
                        rect,
                        0.0,
                        Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]),
                    );
                }
            }
        }
    }
}
