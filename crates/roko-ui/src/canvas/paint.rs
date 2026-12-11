use super::Canvas;
use crate::controller::Controller;
use egui::{Color32, ColorImage, Pos2, Rect, Stroke as Border, StrokeKind, TextureOptions, Ui};
impl Canvas {
    pub(super) fn paint(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        controller: &Controller,
        canvas: Rect,
        dpi: f32,
    ) {
        let checker = self.checker.get_or_insert_with(|| {
            ui.ctx().load_texture(
                "transparency",
                ColorImage::new(
                    [2, 2],
                    vec![
                        Color32::from_gray(74),
                        Color32::from_gray(92),
                        Color32::from_gray(92),
                        Color32::from_gray(74),
                    ],
                ),
                TextureOptions::NEAREST_REPEAT,
            )
        });
        painter.image(
            checker.id(),
            canvas,
            Rect::from_min_max(
                Pos2::ZERO,
                Pos2::new(canvas.width() * dpi / 32.0, canvas.height() * dpi / 32.0),
            ),
            Color32::WHITE,
        );
        let speculative = controller.display_resize_preview();
        self.paint_onion(ui, painter, controller, canvas);
        if let Some((key, preview)) = speculative {
            if self
                .resize_texture
                .as_ref()
                .is_none_or(|(shown, _)| shown != key)
            {
                self.resize_texture = Some((
                    key.clone(),
                    ui.ctx().load_texture(
                        "resize-preview",
                        ColorImage::from_rgba_unmultiplied(
                            [preview.width as usize, preview.height as usize],
                            &preview.rgba,
                        ),
                        TextureOptions::NEAREST,
                    ),
                ));
            }
            if let Some((_, texture)) = &self.resize_texture {
                painter.image(
                    texture.id(),
                    canvas,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        if let Some(preview) = controller
            .current_preview()
            .filter(|_| speculative.is_none())
        {
            if self.texture.as_ref().is_none_or(|(version, _)| {
                version != &preview.version || self.texture_frame != preview.frame
            }) {
                self.texture_frame = preview.frame;
                let image = ColorImage::from_rgba_unmultiplied(
                    [preview.width as usize, preview.height as usize],
                    &preview.rgba,
                );
                self.texture = Some((
                    preview.version.clone(),
                    ui.ctx()
                        .load_texture("canvas", image, TextureOptions::NEAREST),
                ));
            }
            if let Some((_, texture)) = &self.texture {
                painter.image(
                    texture.id(),
                    canvas,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                self.painted = true;
            }
        } else if speculative.is_none() {
            painter.text(
                canvas.center(),
                egui::Align2::CENTER_CENTER,
                "Updating preview…",
                egui::FontId::proportional(14.0),
                Color32::WHITE,
            );
        }
        if self.grid
            && self.view.zoom >= 8
            && let Some(info) = controller.current()
        {
            let step = self.view.zoom as f32 / dpi;
            let border = Border::new(1.0 / dpi, Color32::from_black_alpha(40));
            for x in 1..info.width {
                let x = canvas.left() + x as f32 * step;
                painter.line_segment(
                    [Pos2::new(x, canvas.top()), Pos2::new(x, canvas.bottom())],
                    border,
                );
            }
            for y in 1..info.height {
                let y = canvas.top() + y as f32 * step;
                painter.line_segment(
                    [Pos2::new(canvas.left(), y), Pos2::new(canvas.right(), y)],
                    border,
                );
            }
        }
        painter.rect_stroke(
            canvas,
            0.0,
            Border::new(1.0 / dpi, Color32::from_gray(125)),
            StrokeKind::Outside,
        );
    }
}
