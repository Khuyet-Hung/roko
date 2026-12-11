use crate::worker::{Output, Task};
use crate::{Artifact, Error, JobOutput, JobRef, Result, Session, Version};
use roko_core::Document;
pub use roko_io::{MAX_SHEET_BYTES, MAX_SHEET_DIMENSION, MAX_SHEET_METADATA_BYTES};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetArtifact {
    pub artifact: Artifact,
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub frame_count: usize,
}

pub(crate) struct PreparedSheetOutput {
    prepared: roko_io::PreparedSpritesheet,
    artifact: SheetArtifact,
}

impl PreparedSheetOutput {
    pub(crate) fn commit(self) -> Result<JobOutput> {
        self.prepared.commit()?;
        Ok(JobOutput::SpritesheetExported(self.artifact))
    }
}

impl Session {
    pub(crate) fn launch_spritesheet(
        &mut self,
        target: &Version,
        path: &Path,
        columns: u32,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, None)?;
        roko_io::spritesheet_layout(
            document.width(),
            document.height(),
            document.frames().len(),
            columns,
        )?;
        let path = std::path::absolute(path).map_err(|error| Error::Io(error.to_string()))?;
        self.launch(
            Task::Spritesheet {
                document,
                version: target.clone(),
                path,
                columns,
            },
            Some(target.document.clone()),
            false,
        )
    }
}

pub(crate) fn run_spritesheet(
    document: Document,
    version: Version,
    path: PathBuf,
    columns: u32,
    cancel: &AtomicBool,
) -> Result<Output> {
    let prepared =
        roko_io::prepare_spritesheet(&path, &document, columns, || cancel.load(Ordering::Acquire))?;
    let layout = prepared.layout;
    let artifact = SheetArtifact {
        artifact: Artifact { version, path },
        width: layout.width,
        height: layout.height,
        columns: layout.columns,
        rows: layout.rows,
        frame_count: prepared.frame_count,
    };
    Ok(Output::Spritesheet(PreparedSheetOutput {
        prepared,
        artifact,
    }))
}
