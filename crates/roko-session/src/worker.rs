use crate::{Artifact, Error, Preview, Result, Version};
use roko_core::{Document, Rect};
use roko_io::PreparedFile;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

#[cfg(test)]
mod measurements;

pub(crate) enum Task {
    Spritesheet {
        document: Document,
        version: Version,
        path: PathBuf,
        columns: u32,
    },
    Resize {
        document: Document,
        target: Version,
        layer: u64,
        region: Rect,
        destination: Rect,
        preview: bool,
    },
    Rotate {
        document: Document,
        target: Version,
        layer: u64,
        region: Rect,
        direction: crate::RotationDirection,
    },
    Transfer(crate::transfer_worker::TransferTask),
    Flip {
        document: Document,
        target: Version,
        layer: u64,
        region: Rect,
        axis: crate::FlipAxis,
    },
    Fill {
        document: Document,
        target: Version,
        layer: u64,
        x: u32,
        y: u32,
        rgba: [u8; 4],
        region: Option<Rect>,
    },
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
    Spritesheet(crate::spritesheet::PreparedSheetOutput),
    ResizePreview(crate::ResizePreview),
    Resized {
        target: Version,
        layer: u64,
        region: Rect,
        plan: roko_tools::ResizePlan,
    },
    Rotated {
        target: Version,
        layer: u64,
        region: Rect,
        direction: crate::RotationDirection,
        plan: roko_tools::RotatePlan,
    },
    Transfer(crate::transfer_worker::TransferOutput),
    Flipped {
        target: Version,
        layer: u64,
        region: Rect,
        axis: crate::FlipAxis,
        plan: roko_tools::FlipPlan,
    },
    Filled {
        target: Version,
        layer: u64,
        plan: roko_tools::FillPlan,
    },
    Opened(Document),
    Preview(Preview),
    File {
        prepared: PreparedFile,
        artifact: Artifact,
        png: bool,
    },
}

impl Task {
    pub(crate) fn event_slots(&self) -> u64 {
        match self {
            Self::Resize { preview: true, .. } => 0,
            Self::Transfer(task) => task.event_slots(),
            _ => 1,
        }
    }
    pub(crate) fn run(self, cancel: &AtomicBool) -> Result<Output> {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let output = match self {
            Self::Spritesheet {
                document,
                version,
                path,
                columns,
            } => crate::spritesheet::run_spritesheet(document, version, path, columns, cancel)?,
            Self::Resize {
                document,
                target,
                layer,
                region,
                destination,
                preview,
            } => crate::resize::run_resize(document, target, layer, region, destination, preview)?,
            Self::Rotate {
                document,
                target,
                layer,
                region,
                direction,
            } => Output::Rotated {
                plan: roko_tools::rotate_region(&document, layer, region, direction)?,
                target,
                layer,
                region,
                direction,
            },
            Self::Transfer(task) => Output::Transfer(task.run()?),
            Self::Flip {
                document,
                target,
                layer,
                region,
                axis,
            } => Output::Flipped {
                plan: roko_tools::flip_region(&document, layer, region, axis)?,
                target,
                layer,
                region,
                axis,
            },
            Self::Fill {
                document,
                target,
                layer,
                x,
                y,
                rgba,
                region,
            } => Output::Filled {
                plan: roko_tools::flood_fill_in(&document, layer, x, y, rgba, region)?,
                target,
                layer,
            },
            Self::Open(path) => Output::Opened(roko_io::load_project(path)?),
            Self::Preview { document, version } => {
                let rgba = roko_render::composite(&document);
                let png = roko_io::encode_png(document.width(), document.height(), &rgba)?.into();
                Output::Preview(Preview {
                    frame: document.frame_id(),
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
