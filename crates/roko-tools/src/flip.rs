use roko_core::{Command, Document, Error, Rect, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug)]
pub struct FlipPlan {
    pub command: Option<Command>,
    pub changed_pixels: u32,
}

pub fn flip_region(
    document: &Document,
    layer: u64,
    region: Rect,
    axis: FlipAxis,
) -> Result<FlipPlan> {
    let source = document
        .layers()
        .iter()
        .find(|candidate| candidate.id() == layer)
        .ok_or(Error::MissingLayer(layer))?;
    let region = crate::region::validate(region, document.width(), document.height())?;
    let mut rgba = Vec::with_capacity(region.width as usize * region.height as usize * 4);
    let mut changed_pixels = 0;
    for y in 0..region.height {
        for x in 0..region.width {
            let source_x = region.x
                + if axis == FlipAxis::Horizontal {
                    region.width - 1 - x
                } else {
                    x
                };
            let source_y = region.y
                + if axis == FlipAxis::Vertical {
                    region.height - 1 - y
                } else {
                    y
                };
            let from = (source_y as usize * document.width() as usize + source_x as usize) * 4;
            let to =
                ((region.y + y) as usize * document.width() as usize + (region.x + x) as usize) * 4;
            let pixel = &source.pixels()[from..from + 4];
            if pixel != &source.pixels()[to..to + 4] {
                changed_pixels += 1;
            }
            rgba.extend_from_slice(pixel);
        }
    }
    Ok(FlipPlan {
        command: (changed_pixels > 0).then_some(Command::WritePixels {
            layer,
            rect: region,
            rgba,
        }),
        changed_pixels,
    })
}
