use crate::{Artifact, Error, Preview, Result, Version};
use roko_core::Document;
use roko_io::PreparedFile;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

#[cfg(test)]
mod measurements;

pub(crate) enum Task {
    Open(PathBuf),
    Preview {
        document: Document,
        version: Version,
    },
    File {
        document: Document,
        version: Version,
        path: PathBuf,
        png: bool,
    },
}

pub(crate) enum Output {
    Opened(Document),
    Preview(Preview),
    File {
        prepared: PreparedFile,
        artifact: Artifact,
        png: bool,
    },
}

impl Task {
    pub(crate) fn run(self, cancel: &AtomicBool) -> Result<Output> {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let output = match self {
            Self::Open(path) => Output::Opened(roko_io::load_project(path)?),
            Self::Preview { document, version } => {
                let rgba = roko_render::composite(&document);
                let png = roko_io::encode_png(document.width(), document.height(), &rgba)?.into();
                Output::Preview(Preview {
                    version,
                    width: document.width(),
                    height: document.height(),
                    rgba: rgba.into(),
                    png,
                })
            }
            Self::File {
                document,
                version,
                path,
                png,
            } => {
                let prepared = if png {
                    roko_io::prepare_png(&path, &document)?
                } else {
                    roko_io::prepare_project(&path, &document)?
                };
                Output::File {
                    prepared,
                    artifact: Artifact { version, path },
                    png,
                }
            }
        };
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        Ok(output)
    }
}
