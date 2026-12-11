use crate::{Artifact, DocumentInfo, Error, Preview, SheetArtifact, Version};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobOutput {
    SpritesheetExported(SheetArtifact),
    ResizePreview(crate::ResizePreview),
    Resized {
        version: Version,
        layer: u64,
        region: crate::Rect,
        destination: crate::Rect,
        changed_pixels: u32,
    },
    Rotated {
        version: Version,
        layer: u64,
        region: crate::Rect,
        destination: crate::Rect,
        direction: crate::RotationDirection,
        changed_pixels: u32,
    },
    Transfer(crate::TransferResult),
    Flipped {
        version: Version,
        layer: u64,
        region: crate::Rect,
        axis: crate::FlipAxis,
        changed_pixels: u32,
    },
    Filled {
        version: Version,
        layer: u64,
        changed_pixels: u32,
    },
    Opened(DocumentInfo),
    Preview(Preview),
    Saved(Artifact),
    Exported(Artifact),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    Succeeded(JobOutput),
    Failed(Error),
    Cancelled,
}

impl JobStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Succeeded(_) | Self::Failed(_) | Self::Cancelled)
    }
}
