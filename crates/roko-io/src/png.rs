use crate::atomic::prepare_write;
use crate::{PreparedFile, Result};
use roko_core::Document;
use std::io::Write;
use std::path::Path;

pub fn export_png(path: impl AsRef<Path>, document: &Document) -> Result<()> {
    prepare_png(path, document)?.commit()
}

pub fn prepare_png(path: impl AsRef<Path>, document: &Document) -> Result<PreparedFile> {
    let pixels = roko_render::composite(document);
    prepare_write(path.as_ref(), |file| {
        write_png(file, document.width(), document.height(), &pixels)
    })
}

pub fn encode_png(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>> {
    let mut encoded = Vec::new();
    write_png(&mut encoded, width, height, pixels)?;
    Ok(encoded)
}

fn write_png(writer: impl Write, width: u32, height: u32, pixels: &[u8]) -> Result<()> {
    let expected = roko_core::canvas_byte_len(width, height)?;
    if pixels.len() != expected {
        return Err(roko_core::Error::BufferLength {
            expected,
            actual: pixels.len(),
        }
        .into());
    }
    write_rgba_png(writer, width, height, pixels)
}

pub(crate) fn write_rgba_png(
    writer: impl Write,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<()> {
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    writer.finish()?;
    Ok(())
}
