use super::*;
use crate::onion::{ONION_TINTS, tint_rgba};
use egui::{ColorImage, Pos2, TextureOptions};

pub(super) struct OnionTexture {
    version: Version,
    frame: u64,
    opacity: u8,
    texture: TextureHandle,
}

impl Canvas {
    pub(super) fn paint_onion(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        controller: &Controller,
        canvas: Rect,
    ) {
        for (direction, tint) in ONION_TINTS.into_iter().enumerate() {
            let slot = &mut self.onion_textures[direction];
            let Some(preview) = controller.onion_preview(direction) else {
                *slot = None;
                continue;
            };
            let opacity = controller.onion.opacity;
            if slot.as_ref().is_none_or(|cached| {
                cached.version != preview.version
                    || cached.frame != preview.frame
                    || cached.opacity != opacity
            }) {
                let rgba = tint_rgba(&preview.rgba, tint, opacity);
                *slot = Some(OnionTexture {
                    version: preview.version.clone(),
                    frame: preview.frame,
                    opacity,
                    texture: ui.ctx().load_texture(
                        format!("onion-{direction}"),
                        ColorImage::from_rgba_unmultiplied(
                            [preview.width as usize, preview.height as usize],
                            &rgba,
                        ),
                        TextureOptions::NEAREST,
                    ),
                });
            }
            if let Some(cached) = slot {
                painter.image(
                    cached.texture.id(),
                    canvas,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
    }
}
