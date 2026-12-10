use roko_core::{Command, Document, Rect, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotationDirection {
    Clockwise,
    Counterclockwise,
}

#[derive(Debug)]
pub struct RotatePlan {
    pub destination: Rect,
    pub command: Option<Command>,
    pub changed_pixels: u32,
}

pub fn rotate_region(
    document: &Document,
    layer: u64,
    region: Rect,
    direction: RotationDirection,
) -> Result<RotatePlan> {
    let block = crate::copy_region(document, layer, region)?;
    let destination = crate::region::validate(
        Rect {
            x: region.x,
            y: region.y,
            width: region.height,
            height: region.width,
        },
        document.width(),
        document.height(),
    )?;
    let bounds = Rect {
        width: region.width.max(destination.width),
        height: region.height.max(destination.height),
        ..region
    };
    let original = crate::copy_region(document, layer, bounds)?;
    let mut rgba = original.rgba.to_vec();
    for y in 0..region.height {
        let offset = y as usize * bounds.width as usize * 4;
        rgba[offset..offset + region.width as usize * 4].fill(0);
    }
    for y in 0..region.height {
        for x in 0..region.width {
            let (to_x, to_y) = match direction {
                RotationDirection::Clockwise => (region.height - 1 - y, x),
                RotationDirection::Counterclockwise => (y, region.width - 1 - x),
            };
            let from = (y as usize * region.width as usize + x as usize) * 4;
            let to = (to_y as usize * bounds.width as usize + to_x as usize) * 4;
            rgba[to..to + 4].copy_from_slice(&block.rgba[from..from + 4]);
        }
    }
    let changed_pixels = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(original.rgba.as_chunks::<4>().0.iter())
        .filter(|(left, right)| left != right)
        .count() as u32;
    Ok(RotatePlan {
        destination,
        command: (changed_pixels > 0).then_some(Command::WritePixels {
            layer,
            rect: bounds,
            rgba,
        }),
        changed_pixels,
    })
}
