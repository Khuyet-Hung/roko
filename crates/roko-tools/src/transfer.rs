use roko_core::{Command, Document, Error, Rect, Result};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct RasterBlock {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
}

#[derive(Debug)]
pub struct RegionPlan {
    pub command: Option<Command>,
    pub changed_pixels: u32,
}

pub fn copy_region(document: &Document, layer: u64, region: Rect) -> Result<RasterBlock> {
    let source = document
        .layers()
        .iter()
        .find(|candidate| candidate.id() == layer)
        .ok_or(Error::MissingLayer(layer))?;
    let region = crate::region::validate(region, document.width(), document.height())?;
    let mut rgba = Vec::with_capacity(region.width as usize * region.height as usize * 4);
    for y in region.y..region.y + region.height {
        let start = (y as usize * document.width() as usize + region.x as usize) * 4;
        rgba.extend_from_slice(&source.pixels()[start..start + region.width as usize * 4]);
    }
    Ok(RasterBlock {
        width: region.width,
        height: region.height,
        rgba: rgba.into(),
    })
}

fn write_plan(document: &Document, layer: u64, region: Rect, rgba: Vec<u8>) -> Result<RegionPlan> {
    let original = copy_region(document, layer, region)?;
    if rgba.len() != original.rgba.len() {
        return Err(Error::BufferLength {
            expected: original.rgba.len(),
            actual: rgba.len(),
        });
    }
    let changed_pixels = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(original.rgba.as_chunks::<4>().0.iter())
        .filter(|(left, right)| left != right)
        .count() as u32;
    Ok(RegionPlan {
        command: (changed_pixels > 0).then_some(Command::WritePixels {
            layer,
            rect: region,
            rgba,
        }),
        changed_pixels,
    })
}

pub fn clear_region(document: &Document, layer: u64, region: Rect) -> Result<RegionPlan> {
    crate::region::validate(region, document.width(), document.height())?;
    write_plan(
        document,
        layer,
        region,
        vec![0; region.width as usize * region.height as usize * 4],
    )
}

pub fn paste_region(
    document: &Document,
    layer: u64,
    block: &RasterBlock,
    x: u32,
    y: u32,
) -> Result<RegionPlan> {
    let region = crate::region::validate(
        Rect {
            x,
            y,
            width: block.width,
            height: block.height,
        },
        document.width(),
        document.height(),
    )?;
    let expected = region.width as usize * region.height as usize * 4;
    if block.rgba.len() != expected {
        return Err(Error::BufferLength {
            expected,
            actual: block.rgba.len(),
        });
    }
    write_plan(document, layer, region, block.rgba.to_vec())
}

fn relocate_region(
    document: &Document,
    layer: u64,
    region: Rect,
    x: u32,
    y: u32,
) -> Result<RegionPlan> {
    let block = copy_region(document, layer, region)?;
    let destination = crate::region::validate(
        Rect {
            x,
            y,
            width: region.width,
            height: region.height,
        },
        document.width(),
        document.height(),
    )?;
    let left = x.min(region.x);
    let top = y.min(region.y);
    let union = Rect {
        x: left,
        y: top,
        width: (region.x + region.width).max(x + region.width) - left,
        height: (region.y + region.height).max(y + region.height) - top,
    };
    let mut rgba = copy_region(document, layer, union)?.rgba.to_vec();
    for row in 0..region.height {
        let offset = ((region.y - top + row) as usize * union.width as usize
            + (region.x - left) as usize)
            * 4;
        rgba[offset..offset + region.width as usize * 4].fill(0);
    }
    for row in 0..destination.height {
        let offset = ((destination.y - top + row) as usize * union.width as usize
            + (destination.x - left) as usize)
            * 4;
        let source = row as usize * destination.width as usize * 4;
        rgba[offset..offset + destination.width as usize * 4]
            .copy_from_slice(&block.rgba[source..source + destination.width as usize * 4]);
    }
    write_plan(document, layer, union, rgba)
}

pub fn cut_paste_region(
    document: &Document,
    source_layer: u64,
    region: Rect,
    layer: u64,
    x: u32,
    y: u32,
) -> Result<(Vec<Command>, u32)> {
    if source_layer == layer {
        let plan = relocate_region(document, layer, region, x, y)?;
        return Ok((plan.command.into_iter().collect(), plan.changed_pixels));
    }
    let block = copy_region(document, source_layer, region)?;
    let clear = clear_region(document, source_layer, region)?;
    let paste = paste_region(document, layer, &block, x, y)?;
    Ok((
        clear.command.into_iter().chain(paste.command).collect(),
        clear.changed_pixels + paste.changed_pixels,
    ))
}
