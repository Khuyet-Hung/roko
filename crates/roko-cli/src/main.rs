use roko_core::{Command, Document, Rect};
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    match command.as_deref().and_then(|s| s.to_str()) {
        Some("demo") => {
            let output = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".local/demo"));
            if args.next().is_some() {
                return Err("usage: roko-cli demo [output-directory]".into());
            }
            std::fs::create_dir_all(&output)?;
            let mut doc = Document::new("roko-demo-potion".into(), 32, 32)?;
            let mut commands = vec![
                Command::CreateLayer {
                    id: 1,
                    name: "Bottle".into(),
                },
                Command::CreateLayer {
                    id: 2,
                    name: "Highlights".into(),
                },
            ];
            for (layer, x, y, width, height, color) in [
                (1, 12, 3, 8, 4, [62, 39, 49, 255]),
                (1, 13, 7, 6, 4, [42, 52, 78, 255]),
                (1, 10, 10, 12, 3, [42, 52, 78, 255]),
                (1, 7, 13, 18, 12, [42, 52, 78, 255]),
                (1, 10, 25, 12, 3, [42, 52, 78, 255]),
                (1, 10, 15, 12, 9, [101, 80, 190, 255]),
                (1, 12, 24, 8, 2, [101, 80, 190, 255]),
                (1, 14, 8, 4, 5, [105, 178, 190, 160]),
                (2, 10, 14, 2, 7, [160, 238, 238, 180]),
                (2, 12, 14, 4, 2, [228, 233, 255, 200]),
                (2, 19, 20, 2, 3, [212, 176, 255, 128]),
            ] {
                commands.push(Command::WritePixels {
                    layer,
                    rect: Rect {
                        x,
                        y,
                        width,
                        height,
                    },
                    rgba: color.repeat(width as usize * height as usize),
                });
            }
            doc.apply(0, commands)?;
            roko_io::save_project(output.join("potion.roko"), &doc)?;
            let restored = roko_io::load_project(output.join("potion.roko"))?;
            roko_io::export_png(output.join("potion.png"), &restored)?;
            roko_io::export_png(
                output.join("potion-preview.png"),
                &checkerboard_preview(&restored)?,
            )?;
            println!(
                "Created {} (revision {}, {} layers)",
                output.display(),
                restored.revision(),
                restored.layers().len()
            );
        }
        Some("export") => {
            let project = args
                .next()
                .ok_or("usage: roko-cli export <project.roko> <output.png>")?;
            let output = args
                .next()
                .ok_or("usage: roko-cli export <project.roko> <output.png>")?;
            if args.next().is_some() {
                return Err("too many arguments".into());
            }
            let doc = roko_io::load_project(project)?;
            roko_io::export_png(output, &doc)?;
            println!(
                "Exported document {} at revision {}",
                doc.id(),
                doc.revision()
            );
        }
        _ => {
            return Err(
                "usage: roko-cli demo [output-directory] | export <project.roko> <output.png>"
                    .into(),
            );
        }
    }
    Ok(())
}

/// Demo evidence only: 8x nearest-neighbor rendering over an opaque checkerboard.
fn checkerboard_preview(source: &Document) -> Result<Document, roko_core::Error> {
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
