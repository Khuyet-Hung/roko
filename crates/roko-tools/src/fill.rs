use roko_core::{Command, Document, Error, Rect, Result};

#[derive(Debug)]
pub struct FillPlan {
    pub command: Option<Command>,
    pub changed_pixels: u32,
}

pub fn flood_fill(
    document: &Document,
    layer: u64,
    x: u32,
    y: u32,
    rgba: [u8; 4],
) -> Result<FillPlan> {
    flood_fill_in(document, layer, x, y, rgba, None)
}

pub fn flood_fill_in(
    document: &Document,
    layer: u64,
    x: u32,
    y: u32,
    rgba: [u8; 4],
    region: Option<Rect>,
) -> Result<FillPlan> {
    let source = document
        .layers()
        .iter()
        .find(|candidate| candidate.id() == layer)
        .ok_or(Error::MissingLayer(layer))?;
    let region = crate::region::validate(
        region.unwrap_or(Rect {
            x: 0,
            y: 0,
            width: document.width(),
            height: document.height(),
        }),
        document.width(),
        document.height(),
    )?;
    if !crate::region::contains(region, x, y) {
        return Err(Error::InvalidRect);
    }
    let width = document.width() as usize;
    let seed = y as usize * width + x as usize;
    let original: [u8; 4] = source.pixels()[seed * 4..seed * 4 + 4]
        .try_into()
        .expect("validated document pixels");
    if original == rgba {
        return Ok(FillPlan {
            command: None,
            changed_pixels: 0,
        });
    }
    let mut pixels = source.pixels().to_vec();
    let mut stack = vec![seed];
    pixels[seed * 4..seed * 4 + 4].copy_from_slice(&rgba);
    let (mut left, mut right, mut top, mut bottom) = (x, x, y, y);
    let mut changed_pixels = 0;
    while let Some(index) = stack.pop() {
        let column = index % width;
        let row = index / width;
        left = left.min(column as u32);
        right = right.max(column as u32);
        top = top.min(row as u32);
        bottom = bottom.max(row as u32);
        changed_pixels += 1;
        for neighbor in [
            (column > region.x as usize).then(|| index - 1),
            (column + 1 < (region.x + region.width) as usize).then(|| index + 1),
            (row > region.y as usize).then(|| index - width),
            (row + 1 < (region.y + region.height) as usize).then(|| index + width),
        ]
        .into_iter()
        .flatten()
        {
            if pixels[neighbor * 4..neighbor * 4 + 4] == original {
                pixels[neighbor * 4..neighbor * 4 + 4].copy_from_slice(&rgba);
                stack.push(neighbor);
            }
        }
    }
    let rect = Rect {
        x: left,
        y: top,
        width: right - left + 1,
        height: bottom - top + 1,
    };
    let output = if rect.width == document.width() && rect.height == document.height() {
        pixels
    } else {
        let mut output = Vec::with_capacity(rect.width as usize * rect.height as usize * 4);
        for row in top..=bottom {
            let start = (row as usize * width + left as usize) * 4;
            output.extend_from_slice(&pixels[start..start + rect.width as usize * 4]);
        }
        output
    };
    Ok(FillPlan {
        command: Some(Command::WritePixels {
            layer,
            rect,
            rgba: output,
        }),
        changed_pixels,
    })
}
