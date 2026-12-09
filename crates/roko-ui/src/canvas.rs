mod clipboard;
mod paint;
mod selection;
use crate::tool::PixelTool;
use crate::{controller::Controller, viewport::Viewport};
use egui::{
    Color32, Event, Pos2, Rect, Sense, Stroke as Border, StrokeKind, TextureHandle, Ui, Vec2,
};
use roko_session::Version;
use roko_tools::Stroke;

struct Gesture {
    version: Version,
    stroke: Stroke,
}

#[derive(Default)]
pub(crate) struct Canvas {
    pub view: Viewport,
    texture: Option<(Version, TextureHandle)>,
    painted: bool,
    checker: Option<TextureHandle>,
    gesture: Option<Gesture>,
    panning: bool,
    blocked: bool,
    pub grid: bool,
    selection: Option<selection::Region>,
    selecting: bool,
}

impl Canvas {
    pub(crate) fn painted_version(&self) -> Option<&Version> {
        self.texture
            .as_ref()
            .filter(|_| self.painted)
            .map(|(version, _)| version)
    }

    pub fn cancel(&mut self) {
        if self.selecting {
            self.selection = None;
            self.selecting = false;
        }
        self.gesture = None;
        self.blocked = true;
    }

    pub fn drawing(&self) -> bool {
        self.gesture.is_some()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        controller: &mut Controller,
        color: [u8; 4],
        tool: PixelTool,
    ) {
        self.painted = false;
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, Color32::from_rgb(22, 24, 29));
        let Some(info) = controller.current().cloned() else {
            self.deselect();
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                "Create or open a pixel document",
                egui::FontId::proportional(20.0),
                Color32::from_gray(150),
            );
            self.gesture = None;
            return;
        };
        let dimensions = [info.width, info.height];
        self.sync_selection(controller);
        let dpi = ui.ctx().pixels_per_point();
        let (middle_pressed, middle_down, delta, pointer, scroll, focused) = ui.input(|input| {
            (
                input.pointer.button_pressed(egui::PointerButton::Middle),
                input.pointer.button_down(egui::PointerButton::Middle),
                input.pointer.delta(),
                input.pointer.hover_pos(),
                input
                    .events
                    .iter()
                    .filter_map(|event| {
                        if let Event::MouseWheel {
                            delta, modifiers, ..
                        } = event
                            && !modifiers.ctrl
                            && !modifiers.command
                        {
                            Some(delta.y)
                        } else {
                            None
                        }
                    })
                    .sum::<f32>(),
                input.focused,
            )
        });
        if middle_pressed && response.hovered() {
            self.panning = true;
            self.cancel();
        }
        if self.panning && middle_down {
            self.view.pan += delta * dpi;
        }
        if !middle_down {
            self.panning = false;
        }
        if response.hovered()
            && scroll.abs() > 0.1
            && let Some(pointer) = pointer
        {
            let zoom = if scroll > 0.0 {
                self.view.zoom.saturating_add(1)
            } else {
                self.view.zoom.saturating_sub(1)
            };
            self.view.zoom_at(zoom, pointer, area, dimensions, dpi);
            self.cancel();
        }
        let canvas = self.view.canvas_rect(area, dimensions, dpi);
        self.paint(ui, &painter, controller, canvas, dpi);
        if self.gesture.as_ref().is_some_and(|gesture| {
            gesture.version != info.version || Some(gesture.stroke.layer()) != controller.layer
        }) {
            self.cancel();
            controller.message = "Document changed during the stroke; gesture discarded".into();
        }
        if !focused {
            self.cancel();
        }
        let enabled = ui.is_enabled()
            && !controller.fatal
            && !controller.mutation_pending()
            && controller.current_preview().is_some();
        for event in ui.input(|input| input.events.clone()) {
            match event {
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    if enabled
                        && !self.blocked
                        && response.hovered()
                        && area.contains(pos)
                        && let Some((x, y)) = self.view.pixel(pos, canvas, dimensions, dpi)
                        && let Some(layer) = controller.layer
                    {
                        if controller.transfer_source.is_some() {
                            controller.destination = [x, y];
                            controller.paste_target_chosen = true;
                            controller.message = format!("Paste target: {x}, {y}");
                            self.blocked = true;
                            continue;
                        }
                        if tool == PixelTool::Rectangle {
                            self.start_selection(info.version.clone(), layer, (x, y));
                            continue;
                        }
                        let mask = self.selection_rect(controller);
                        if mask.is_some_and(|rect| {
                            x < rect.x
                                || y < rect.y
                                || x >= rect.x + rect.width
                                || y >= rect.y + rect.height
                        }) {
                            self.blocked = true;
                            continue;
                        }
                        if tool == PixelTool::Fill {
                            if mask.is_some() {
                                controller.fill_in(x, y, color, mask);
                            } else {
                                controller.fill(x, y, color);
                            }
                            self.blocked = true;
                            continue;
                        }
                        match Stroke::new(
                            info.width,
                            info.height,
                            layer,
                            if tool == PixelTool::Eraser {
                                [0; 4]
                            } else {
                                color
                            },
                        )
                        .and_then(|stroke| stroke.with_region(mask))
                        {
                            Ok(mut stroke) => match stroke.sample(x, y) {
                                Ok(()) => {
                                    self.gesture = Some(Gesture {
                                        version: info.version.clone(),
                                        stroke,
                                    })
                                }
                                Err(error) => controller.message = error.to_string(),
                            },
                            Err(error) => controller.message = error.to_string(),
                        }
                    }
                }
                Event::PointerMoved(pos) => {
                    self.update_selection(pos, canvas, dimensions, dpi);
                    self.sample(pos, area, canvas, dimensions, dpi, controller)
                }
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    self.update_selection(pos, canvas, dimensions, dpi);
                    self.selecting = false;
                    self.sample(pos, area, canvas, dimensions, dpi, controller);
                    if let Some(gesture) = self.gesture.take() {
                        if enabled && Some(gesture.version) == controller.version() {
                            match gesture.stroke.finish() {
                                Ok(commands) => controller.edit(commands),
                                Err(error) => {
                                    controller.message = format!("Stroke discarded: {error}")
                                }
                            }
                        } else {
                            controller.message =
                                "Stroke discarded because the document is no longer ready".into();
                        }
                    }
                    self.blocked = false;
                }
                Event::PointerGone => {
                    if let Some(gesture) = &mut self.gesture {
                        gesture.stroke.lift();
                    }
                }
                _ => {}
            }
        }
        if !ui.input(|input| input.pointer.button_down(egui::PointerButton::Primary)) {
            self.blocked = false;
            self.selecting = false;
        }
        let pixel_size = self.view.zoom as f32 / dpi;
        if controller.transfer_source.is_some() {
            self.paint_clipboard(&painter, controller, canvas, pixel_size, dpi);
        } else {
            self.paint_selection(&painter, canvas, pixel_size, dpi);
        }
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
        if response.hovered()
            && let Some(pos) = pointer
            && let Some((x, y)) = self.view.pixel(pos, canvas, dimensions, dpi)
        {
            let rect = Rect::from_min_size(
                canvas.min + Vec2::new(x as f32, y as f32) * pixel_size,
                Vec2::splat(pixel_size),
            );
            painter.rect_stroke(
                rect,
                0.0,
                Border::new(1.0 / dpi, Color32::WHITE),
                StrokeKind::Inside,
            );
        }
    }

    fn sample(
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
