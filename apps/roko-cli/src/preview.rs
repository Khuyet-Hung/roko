use roko_core::{Command, Document, Rect};

pub(crate) fn checkerboard_preview(source: &Document) -> Result<Document, roko_core::Error> {
    let scale = 8;
    let width = source.width() * scale;
    let height = source.height() * scale;
    let source_pixels = roko_render::composite(source);
    let mut background = Vec::with_capacity(width as usize * height as usize * 4);
    let mut foreground = Vec::with_capacity(background.capacity());
    for y in 0..height {
        for x in 0..width {
            let shade = if (x / 32 + y / 32) % 2 == 0 { 48 } else { 68 };
            background.extend_from_slice(&[shade, shade, shade, 255]);
            let offset = ((y / scale * source.width() + x / scale) * 4) as usize;
            foreground.extend_from_slice(&source_pixels[offset..offset + 4]);
        }
    }
    let mut preview = Document::new("demo-preview".into(), width, height)?;
    let rect = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    preview.apply(
        0,
        vec![
            Command::CreateLayer {
                id: 1,
                name: "Checkerboard".into(),
            },
            Command::WritePixels {
                layer: 1,
                rect,
                rgba: background,
            },
            Command::CreateLayer {
                id: 2,
                name: "8x nearest neighbor".into(),
            },
            Command::WritePixels {
                layer: 2,
                rect,
                rgba: foreground,
            },
        ],
    )?;
    Ok(preview)
}
