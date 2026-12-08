use crate::preview::checkerboard_preview;
use roko_core::{Command, Document, Rect};
use std::{error::Error, path::Path};

pub(crate) fn run(output: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(output)?;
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
    Ok(())
}
