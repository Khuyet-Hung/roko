use roko_core::{Command, Document, Rect, Result};

#[derive(Debug)]
pub struct ResizePlan {
    pub destination: Rect,
    pub command: Option<Command>,
    pub changed_pixels: u32,
}

pub fn resize_region(
    document: &Document,
    layer: u64,
    region: Rect,
    width: u32,
    height: u32,
) -> Result<ResizePlan> {
    resize_region_to(
        document,
        layer,
        region,
        Rect {
            width,
            height,
            ..region
        },
    )
}

pub fn resize_region_to(
    document: &Document,
    layer: u64,
    region: Rect,
    destination: Rect,
) -> Result<ResizePlan> {
    let block = crate::copy_region(document, layer, region)?;
    let destination = crate::region::validate(destination, document.width(), document.height())?;
    let left = region.x.min(destination.x);
    let top = region.y.min(destination.y);
    let bounds = Rect {
        x: left,
        y: top,
        width: (region.x + region.width).max(destination.x + destination.width) - left,
        height: (region.y + region.height).max(destination.y + destination.height) - top,
    };
    let original = crate::copy_region(document, layer, bounds)?;
    let mut rgba = original.rgba.to_vec();
    for y in 0..region.height {
        let offset = (((region.y - top + y) as usize * bounds.width as usize)
            + (region.x - left) as usize)
            * 4;
        rgba[offset..offset + region.width as usize * 4].fill(0);
    }
    for y in 0..destination.height {
        let source_y = ((2 * u64::from(y) + 1) * u64::from(region.height)
            / (2 * u64::from(destination.height))) as usize;
        for x in 0..destination.width {
            let source_x = ((2 * u64::from(x) + 1) * u64::from(region.width)
                / (2 * u64::from(destination.width))) as usize;
            let from = (source_y * region.width as usize + source_x) * 4;
            let to = (((destination.y - top + y) as usize * bounds.width as usize)
                + (destination.x - left + x) as usize)
                * 4;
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
    Ok(ResizePlan {
        destination,
        command: (changed_pixels > 0).then_some(Command::WritePixels {
            layer,
            rect: bounds,
            rgba,
        }),
        changed_pixels,
    })
}
