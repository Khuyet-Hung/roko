use crate::client::Client;
use crate::preview::checkerboard_preview;
use roko_session::{Action, Command, JobOutput, Rect, Reply};
use std::{error::Error, path::Path};

pub(crate) fn run(output: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(output)?;
    let mut client = Client::new();
    let Reply::Document(document) = client.request(Action::Create {
        document_id: "roko-demo-potion".into(),
        width: 32,
        height: 32,
    })?
    else {
        return Err("create did not return a document".into());
    };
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
    let Reply::Edited(version) = client.request(Action::Edit {
        target: document.version,
        commands,
    })?
    else {
        return Err("edit did not return a revision".into());
    };
    let Reply::Job(save) = client.request(Action::Save {
        target: version.clone(),
        path: output.join("potion.roko"),
    })?
    else {
        return Err("save did not return a job".into());
    };
    client.wait(save)?;
    client.request(Action::Close { target: version })?;
    let Reply::Job(open) = client.request(Action::Open {
        path: output.join("potion.roko"),
    })?
    else {
        return Err("open did not return a job".into());
    };
    let JobOutput::Opened(restored) = client.wait(open)? else {
        return Err("open did not return a document".into());
    };
    let Reply::Job(export) = client.request(Action::Export {
        target: restored.version.clone(),
        path: output.join("potion.png"),
    })?
    else {
        return Err("export did not return a job".into());
    };
    client.wait(export)?;
    let Reply::Job(render) = client.request(Action::Preview {
        target: restored.version.clone(),
    })?
    else {
        return Err("preview did not return a job".into());
    };
    let JobOutput::Preview(preview) = client.wait(render)? else {
        return Err("render did not return a preview".into());
    };
    let version = checkerboard_preview(&mut client, &preview)?;
    let Reply::Job(export) = client.request(Action::Export {
        target: version,
        path: output.join("potion-preview.png"),
    })?
    else {
        return Err("preview export did not return a job".into());
    };
    client.wait(export)?;
    println!(
        "Created {} (revision {}, {} layers)",
        output.display(),
        restored.version.revision,
        restored.layers.len()
    );
    Ok(())
}
