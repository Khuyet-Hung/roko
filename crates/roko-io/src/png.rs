use crate::Result;
use crate::atomic::atomic_write;
use roko_core::Document;
use std::path::Path;

pub fn export_png(path: impl AsRef<Path>, document: &Document) -> Result<()> {
    let pixels = roko_render::composite(document);
    atomic_write(path.as_ref(), |file| {
        let mut encoder = png::Encoder::new(file, document.width(), document.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&pixels)?;
        writer.finish()?;
        Ok(())
    })
}
