use egui::{Pos2, Rect, Vec2};
use roko_session::Rect as PixelRect;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Corner {
    pub left: bool,
    pub top: bool,
}

pub(super) const CORNERS: [Corner; 4] = [
    Corner {
        left: false,
        top: false,
    },
    Corner {
        left: true,
        top: false,
    },
    Corner {
        left: false,
        top: true,
    },
    Corner {
        left: true,
        top: true,
    },
];

pub(super) fn screen_region(region: PixelRect, canvas: Rect, size: f32) -> Rect {
    Rect::from_min_size(
        canvas.min + Vec2::new(region.x as f32, region.y as f32) * size,
        Vec2::new(region.width as f32, region.height as f32) * size,
    )
}

impl Corner {
    pub fn position(self, screen: Rect) -> Pos2 {
        Pos2::new(
            if self.left {
                screen.left()
            } else {
                screen.right()
            },
            if self.top {
                screen.top()
            } else {
                screen.bottom()
            },
        )
    }

    pub fn destination(
        self,
        source: PixelRect,
        point: Pos2,
        dimensions: [u32; 2],
        free: bool,
    ) -> PixelRect {
        let anchor_x = if self.left {
            source.x + source.width
        } else {
            source.x
        };
        let anchor_y = if self.top {
            source.y + source.height
        } else {
            source.y
        };
        let available_x = if self.left {
            anchor_x
        } else {
            dimensions[0] - anchor_x
        };
        let available_y = if self.top {
            anchor_y
        } else {
            dimensions[1] - anchor_y
        };
        let width = (if self.left {
            anchor_x as f32 - point.x
        } else {
            point.x - anchor_x as f32
        })
        .round()
        .clamp(1.0, available_x as f32);
        let height = (if self.top {
            anchor_y as f32 - point.y
        } else {
            point.y - anchor_y as f32
        })
        .round()
        .clamp(1.0, available_y as f32);
        let (width, height) = if free {
            (width as u32, height as u32)
        } else {
            let scale_x = width as f64 / source.width as f64;
            let scale_y = height as f64 / source.height as f64;
            let scale = if (scale_x - 1.0).abs() >= (scale_y - 1.0).abs() {
                scale_x
            } else {
                scale_y
            };
            let scale = scale
                .min(available_x as f64 / source.width as f64)
                .min(available_y as f64 / source.height as f64);
            (
                (source.width as f64 * scale)
                    .round()
                    .clamp(1.0, available_x as f64) as u32,
                (source.height as f64 * scale)
                    .round()
                    .clamp(1.0, available_y as f64) as u32,
            )
        };
        PixelRect {
            x: if self.left {
                anchor_x - width
            } else {
                anchor_x
            },
            y: if self.top {
                anchor_y - height
            } else {
                anchor_y
            },
            width,
            height,
        }
    }
}
