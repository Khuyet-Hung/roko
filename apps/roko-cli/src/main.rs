use std::{error::Error, path::PathBuf};

mod demo;
mod preview;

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
            demo::run(&output)?;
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
