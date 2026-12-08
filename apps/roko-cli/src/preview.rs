use crate::client::Client;
use roko_session::{Action, Command, Preview, Rect, Reply, Version};
use std::error::Error;

pub(crate) fn checkerboard_preview(
    client: &mut Client,
    source: &Preview,
) -> Result<Version, Box<dyn Error>> {
    let scale = 8;
    let width = source.width * scale;
    let height = source.height * scale;
    let source_pixels = &source.rgba;
    let mut background = Vec::with_capacity(width as usize * height as usize * 4);
    let mut foreground = Vec::with_capacity(background.capacity());
    for y in 0..height {
        for x in 0..width {
            let shade = if (x / 32 + y / 32) % 2 == 0 { 48 } else { 68 };
            background.extend_from_slice(&[shade, shade, shade, 255]);
            let offset = ((y / scale * source.width + x / scale) * 4) as usize;
            foreground.extend_from_slice(&source_pixels[offset..offset + 4]);
        }
    }
    let Reply::Document(preview) = client.request(Action::Create {
        document_id: "demo-preview".into(),
        width,
        height,
    })?
    else {
        return Err("preview create did not return a document".into());
    };
    let rect = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let Reply::Edited(version) = client.request(Action::Edit {
        target: preview.version,
        commands: vec![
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
    })?
    else {
        return Err("preview edit did not return a revision".into());
    };
    Ok(version)
}
