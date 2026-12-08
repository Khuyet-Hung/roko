use roko_session::{Action, JobOutput, Reply};
use std::{error::Error, path::PathBuf};

mod client;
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
            let mut client = client::Client::new();
            let Reply::Job(open) = client.request(Action::Open {
                path: project.into(),
            })?
            else {
                return Err("open did not return a job".into());
            };
            let JobOutput::Opened(document) = client.wait(open)? else {
                return Err("open did not return a document".into());
            };
            let Reply::Job(export) = client.request(Action::Export {
                target: document.version.clone(),
                path: output.into(),
            })?
            else {
                return Err("export did not return a job".into());
            };
            client.wait(export)?;
            println!(
                "Exported document {} at revision {}",
                document.version.document.document_id, document.version.revision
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
