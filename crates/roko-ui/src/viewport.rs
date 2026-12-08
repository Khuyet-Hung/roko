use egui::{Pos2, Rect, Vec2};

pub(crate) struct Viewport {
    pub zoom: u32,
    pub pan: Vec2,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            zoom: 12,
            pan: Vec2::ZERO,
        }
    }
}

impl Viewport {
    pub fn canvas_rect(&self, area: Rect, dimensions: [u32; 2], dpi: f32) -> Rect {
        let size = Vec2::new(dimensions[0] as f32, dimensions[1] as f32) * self.zoom as f32;
        let physical_origin = (area.center().to_vec2() * dpi + self.pan - size * 0.5).floor();
        Rect::from_min_size(
            Pos2::new(physical_origin.x / dpi, physical_origin.y / dpi),
            size / dpi,
        )
    }

    pub fn pixel(
        &self,
        pointer: Pos2,
        canvas: Rect,
        dimensions: [u32; 2],
        dpi: f32,
    ) -> Option<(u32, u32)> {
        let physical = |point: f32| {
            let value = point as f64 * dpi as f64;
            if (value - value.round()).abs() < 0.001 {
                value.round()
            } else {
                value
            }
        };
        let local_x =
            (physical(pointer.x) - (canvas.min.x as f64 * dpi as f64).round()) / self.zoom as f64;
        let local_y =
            (physical(pointer.y) - (canvas.min.y as f64 * dpi as f64).round()) / self.zoom as f64;
        let local = Vec2::new(local_x as f32, local_y as f32);
        if local.x < 0.0
            || local.y < 0.0
            || local.x >= dimensions[0] as f32
            || local.y >= dimensions[1] as f32
        {
            return None;
        }
        Some((local.x.floor() as u32, local.y.floor() as u32))
    }

    pub fn zoom_at(
        &mut self,
        target: u32,
        pointer: Pos2,
        area: Rect,
        dimensions: [u32; 2],
        dpi: f32,
    ) {
        let target = target.clamp(1, 64);
        let previous = self.canvas_rect(area, dimensions, dpi);
        let pixel = (pointer - previous.min) * dpi / self.zoom as f32;
        let origin = pointer.to_vec2() * dpi - pixel * target as f32;
        self.pan = origin - area.center().to_vec2() * dpi
            + Vec2::new(dimensions[0] as f32, dimensions[1] as f32) * target as f32 * 0.5;
        self.zoom = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_use_floor_exclusive_edges_and_physical_integer_zoom_at_fractional_dpi() {
        let view = Viewport {
            zoom: 8,
            pan: Vec2::new(11.5, -4.2),
        };
        let area = Rect::from_min_size(Pos2::new(41.0, 72.0), Vec2::new(800.0, 600.0));
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let canvas = view.canvas_rect(area, [32, 16], dpi);
            assert!((canvas.min.x * dpi - (canvas.min.x * dpi).round()).abs() < 0.001);
            assert_eq!(view.pixel(canvas.min, canvas, [32, 16], dpi), Some((0, 0)));
            assert_eq!(
                view.pixel(
                    canvas.min + Vec2::new(7.9 / dpi, 0.0),
                    canvas,
                    [32, 16],
                    dpi
                ),
                Some((0, 0))
            );
            assert_eq!(
                view.pixel(
                    canvas.min + Vec2::new(8.0 / dpi, 0.0),
                    canvas,
                    [32, 16],
                    dpi
                ),
                Some((1, 0))
            );
            assert_eq!(view.pixel(canvas.max, canvas, [32, 16], dpi), None);
            assert_eq!(
                view.pixel(canvas.min - Vec2::new(0.01, 0.0), canvas, [32, 16], dpi),
                None
            );
        }
    }

    #[test]
    fn zoom_preserves_pointer_anchor_within_one_physical_pixel() {
        let mut view = Viewport::default();
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(700.0, 500.0));
        let pointer = Pos2::new(388.0, 287.0);
        let before = view.canvas_rect(area, [32, 32], 1.5);
        let anchor = (pointer - before.min) * 1.5 / view.zoom as f32;
        view.zoom_at(17, pointer, area, [32, 32], 1.5);
        let after = view.canvas_rect(area, [32, 32], 1.5);
        let projected = after.min + anchor * 17.0 / 1.5;
        assert!((projected - pointer).length() * 1.5 < 1.5);
    }
}
