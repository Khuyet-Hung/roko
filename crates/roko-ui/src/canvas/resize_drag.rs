use super::{
    Canvas,
    resize_geometry::{CORNERS, Corner, screen_region},
};
use crate::{
    controller::{Controller, resize_preview::ResizeRequest},
    tool::PixelTool,
};
use egui::{Color32, Event, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
#[cfg(test)]
mod tests;

pub(super) struct ResizeDrag {
    pub request: ResizeRequest,
    corner: Corner,
    offset: Vec2,
}

#[derive(Clone, Copy)]
pub(super) struct ResizeSpace {
    pub canvas: Rect,
    pub area: Rect,
    pub dimensions: [u32; 2],
    pub size: f32,
    pub dpi: f32,
}

impl Canvas {
    pub(super) fn resize_input(
        &mut self,
        event: &Event,
        ui: &Ui,
        controller: &mut Controller,
        space: ResizeSpace,
        enabled: bool,
        tool: PixelTool,
    ) -> bool {
        if self.resize_drag.is_some()
            && (!enabled
                || tool != PixelTool::Rectangle
                || controller.transfer_source.is_some()
                || self.resize_drag.as_ref().is_some_and(|drag| {
                    controller.version().as_ref() != Some(&drag.request.target)
                        || controller.layer != Some(drag.request.layer)
                        || controller.frame_id() != Some(drag.request.frame)
                }))
        {
            self.cancel();
            controller.want_resize_preview(None);
        }
        match event {
            Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            } if self.resize_drag.is_some() => {
                self.cancel();
                controller.want_resize_preview(None);
                true
            }
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } if enabled
                && !self.blocked
                && tool == PixelTool::Rectangle
                && controller.transfer_source.is_none()
                && space.area.contains(*pos) =>
            {
                let Some(region) = self.selection_rect(controller) else {
                    return false;
                };
                let screen = screen_region(region, space.canvas, space.size);
                let hit = CORNERS
                    .into_iter()
                    .map(|corner| (corner, corner.position(screen).distance_sq(*pos)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .filter(|(_, distance)| *distance <= (7.0 / space.dpi).powi(2));
                let Some((corner, _)) = hit else {
                    return false;
                };
                let (Some(target), Some(layer)) = (controller.version(), controller.layer) else {
                    return false;
                };
                let Some(epoch) = self.resize_epoch.checked_add(1) else {
                    controller.message = "Resize gesture counter exhausted".into();
                    return true;
                };
                self.resize_epoch = epoch;
                self.resize_drag = Some(ResizeDrag {
                    request: ResizeRequest {
                        frame: controller.frame_id().expect("active frame"),
                        epoch,
                        target,
                        layer,
                        region,
                        destination: region,
                    },
                    corner,
                    offset: *pos - corner.position(screen),
                });
                true
            }
            Event::PointerMoved(pos) if self.resize_drag.is_some() => {
                self.update_resize(
                    *pos,
                    ui.input(|input| input.modifiers.shift),
                    controller,
                    space,
                );
                true
            }
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            } if self.resize_drag.is_some() => {
                self.update_resize(*pos, modifiers.shift, controller, space);
                let drag = self.resize_drag.take().expect("active resize");
                controller.want_resize_preview(None);
                if enabled
                    && controller.version().as_ref() == Some(&drag.request.target)
                    && controller.layer == Some(drag.request.layer)
                    && controller.frame_id() == Some(drag.request.frame)
                    && drag.request.region != drag.request.destination
                {
                    controller.resize_to(drag.request);
                }
                self.blocked = false;
                true
            }
            Event::PointerGone if self.resize_drag.is_some() => {
                self.cancel();
                controller.want_resize_preview(None);
                true
            }
            _ => false,
        }
    }

    pub(super) fn update_resize(
        &mut self,
        pos: Pos2,
        free: bool,
        controller: &mut Controller,
        space: ResizeSpace,
    ) {
        let drag = self.resize_drag.as_mut().expect("active resize");
        let point = (pos - drag.offset - space.canvas.min) / space.size;
        drag.request.destination = drag.corner.destination(
            drag.request.region,
            Pos2::new(point.x, point.y),
            space.dimensions,
            free,
        );
        controller.want_resize_preview(
            (drag.request.region != drag.request.destination).then(|| drag.request.clone()),
        );
        controller.message = format!(
            "Resize {} × {} · Shift: free proportions · Esc: cancel",
            drag.request.destination.width, drag.request.destination.height
        );
    }

    pub(super) fn paint_resize_handles(
        &self,
        ui: &Ui,
        painter: &egui::Painter,
        controller: &Controller,
        space: ResizeSpace,
        tool: PixelTool,
    ) {
        if tool != PixelTool::Rectangle || controller.transfer_source.is_some() {
            return;
        }
        let region = self
            .resize_drag
            .as_ref()
            .map(|drag| drag.request.destination)
            .or_else(|| self.selection_rect(controller));
        let Some(region) = region else {
            return;
        };
        let screen = screen_region(region, space.canvas, space.size);
        if self.resize_drag.is_some() {
            painter.rect_stroke(
                screen,
                0.0,
                Stroke::new(2.0 / space.dpi, Color32::LIGHT_BLUE),
                StrokeKind::Outside,
            );
            painter.text(
                screen.left_bottom() + Vec2::new(0.0, 8.0),
                egui::Align2::LEFT_TOP,
                format!("{} × {}", region.width, region.height),
                egui::FontId::proportional(14.0),
                Color32::WHITE,
            );
        }
        for corner in CORNERS {
            let point = corner.position(screen);
            let rect = Rect::from_center_size(point, Vec2::splat(6.0 / space.dpi));
            painter.rect_filled(rect, 0.0, Color32::WHITE);
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0 / space.dpi, Color32::BLACK),
                StrokeKind::Outside,
            );
            if ui.input(|input| {
                input
                    .pointer
                    .hover_pos()
                    .is_some_and(|pos| pos.distance_sq(point) <= (7.0 / space.dpi).powi(2))
            }) {
                ui.ctx().set_cursor_icon(if corner.left == corner.top {
                    egui::CursorIcon::ResizeNwSe
                } else {
                    egui::CursorIcon::ResizeNeSw
                });
            }
        }
    }
}
