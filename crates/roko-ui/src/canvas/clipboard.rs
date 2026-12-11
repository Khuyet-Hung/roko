use super::Canvas;
use crate::controller::Controller;
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};

fn screen(region: roko_session::Rect, canvas: Rect, size: f32) -> Rect {
    Rect::from_min_size(
        canvas.min + Vec2::new(region.x as f32, region.y as f32) * size,
        Vec2::new(region.width as f32, region.height as f32) * size,
    )
}

fn dashed(painter: &egui::Painter, rect: Rect, dpi: f32) {
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(2.0 / dpi, Color32::BLACK),
        StrokeKind::Inside,
    );
    let clip = painter.clip_rect();
    for (start, end) in [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.left_bottom(), rect.right_bottom()),
        (rect.left_top(), rect.left_bottom()),
    ] {
        let horizontal = (start.y - end.y).abs() < 0.01;
        if horizontal && (start.y < clip.min.y || start.y > clip.max.y)
            || !horizontal && (start.x < clip.min.x || start.x > clip.max.x)
        {
            continue;
        }
        let (first, last) = if horizontal {
            (start.x.max(clip.min.x), end.x.min(clip.max.x))
        } else {
            (start.y.max(clip.min.y), end.y.min(clip.max.y))
        };
        let mut offset = first;
        while offset < last {
            let tail = (offset + 4.0 / dpi).min(last);
            let (a, b) = if horizontal {
                (Pos2::new(offset, start.y), Pos2::new(tail, start.y))
            } else {
                (Pos2::new(start.x, offset), Pos2::new(start.x, tail))
            };
            painter.line_segment([a, b], Stroke::new(1.0 / dpi, Color32::WHITE));
            offset += 8.0 / dpi;
        }
    }
}

impl Canvas {
    pub(super) fn paint_clipboard(
        &self,
        painter: &egui::Painter,
        controller: &Controller,
        canvas: Rect,
        size: f32,
        dpi: f32,
    ) {
        let Some(info) = &controller.transfer_source else {
            return;
        };
        if controller.paste_target_chosen {
            let destination = roko_session::Rect {
                x: controller.destination[0],
                y: controller.destination[1],
                width: info.width,
                height: info.height,
            };
            painter.rect_stroke(
                screen(destination, canvas, size),
                0.0,
                Stroke::new(1.0 / dpi, Color32::LIGHT_BLUE),
                StrokeKind::Inside,
            );
        }
        if controller
            .version()
            .is_some_and(|version| version.document == info.source.document)
            && controller.frame_id() == Some(info.frame)
        {
            dashed(painter, screen(info.region, canvas, size), dpi);
        }
    }
}
