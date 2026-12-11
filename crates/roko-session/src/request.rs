use crate::{
    Command, DocumentInfo, DocumentRef, Error, JobRef, MAX_PATH_BYTES, MAX_REQUEST_BYTES, Result,
    SessionId, Version,
};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub session: SessionId,
    pub id: u64,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    ExportSpritesheet {
        target: Version,
        path: PathBuf,
        columns: u32,
    },
    OnFrame {
        frame: u64,
        action: Box<Action>,
    },
    ResizeTo {
        target: Version,
        layer: u64,
        region: crate::Rect,
        destination: crate::Rect,
    },
    PreviewResize {
        target: Version,
        layer: u64,
        region: crate::Rect,
        destination: crate::Rect,
    },
    Resize {
        target: Version,
        layer: u64,
        region: crate::Rect,
        width: u32,
        height: u32,
    },
    Rotate {
        target: Version,
        layer: u64,
        region: crate::Rect,
        direction: crate::RotationDirection,
    },
    Copy {
        target: Version,
        layer: u64,
        region: crate::Rect,
        cut: bool,
    },
    Paste {
        target: Version,
        layer: u64,
        x: u32,
        y: u32,
        clipboard: u64,
    },
    ClearClipboard {
        clipboard: u64,
    },
    Flip {
        target: Version,
        layer: u64,
        region: crate::Rect,
        axis: crate::FlipAxis,
    },
    Create {
        document_id: String,
        width: u32,
        height: u32,
    },
    Open {
        path: PathBuf,
    },
    Close {
        target: Version,
    },
    Edit {
        target: Version,
        commands: Vec<Command>,
    },
    Undo {
        target: Version,
    },
    Redo {
        target: Version,
    },
    Preview {
        target: Version,
    },
    Fill {
        target: Version,
        layer: u64,
        x: u32,
        y: u32,
        rgba: [u8; 4],
        region: Option<crate::Rect>,
    },
    Save {
        target: Version,
        path: PathBuf,
    },
    Export {
        target: Version,
        path: PathBuf,
    },
    Cancel {
        job: JobRef,
    },
    Forget {
        job: JobRef,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    ClipboardCleared(u64),
    Document(DocumentInfo),
    Edited(Version),
    Job(JobRef),
    Closed(DocumentRef),
    Cancelled(JobRef),
    Forgotten(JobRef),
}

impl Request {
    pub(crate) fn retained_bytes(&self) -> Result<usize> {
        Self::action_bytes(&self.action)
    }

    pub(crate) fn action_bytes(action: &Action) -> Result<usize> {
        let (action, scope) = action.frame_scope()?;
        let mut bytes = if scope.is_some() { 320usize } else { 256usize };
        let target = match action {
            Action::Create { document_id, .. } => {
                bytes += document_id.len();
                None
            }
            Action::Edit { target, commands } => {
                if commands.len() > roko_core::MAX_COMMANDS {
                    return Err(Error::RequestTooLarge);
                }
                for command in commands {
                    let length = match command {
                        Command::CreateLayer { name, .. }
                        | Command::CreateTag { name, .. }
                        | Command::UpdateTag { name, .. } => name.len(),
                        Command::WritePixels { rgba, .. }
                        | Command::WriteCelPixels { rgba, .. } => rgba.len(),
                        Command::CreateFrame { .. }
                        | Command::DeleteFrame { .. }
                        | Command::SetFrameDuration { .. } => 32,
                        Command::DeleteTag { .. } => 8,
                        Command::SetPalette { colors } => {
                            colors.len().checked_mul(4).ok_or(Error::RequestTooLarge)?
                        }
                    };
                    bytes = bytes
                        .checked_add(length + 64)
                        .ok_or(Error::RequestTooLarge)?;
                    if bytes > MAX_REQUEST_BYTES {
                        return Err(Error::RequestTooLarge);
                    }
                }
                Some(target)
            }
            Action::Close { target }
            | Action::ExportSpritesheet { target, .. }
            | Action::Undo { target }
            | Action::Redo { target }
            | Action::Preview { target }
            | Action::Fill { target, .. }
            | Action::Flip { target, .. }
            | Action::Rotate { target, .. }
            | Action::Resize { target, .. }
            | Action::ResizeTo { target, .. }
            | Action::PreviewResize { target, .. }
            | Action::Copy { target, .. }
            | Action::Paste { target, .. }
            | Action::Save { target, .. }
            | Action::Export { target, .. } => Some(target),
            _ => None,
        };
        if let Some(target) = target {
            bytes += target.document.document_id.len();
        }
        let path = match action {
            Action::Open { path }
            | Action::Save { path, .. }
            | Action::Export { path, .. }
            | Action::ExportSpritesheet { path, .. } => Some(path),
            _ => None,
        };
        if let Some(path) = path {
            let length = path.as_os_str().as_encoded_bytes().len();
            if length > MAX_PATH_BYTES {
                return Err(Error::RequestTooLarge);
            }
            bytes += length;
        }
        if bytes > MAX_REQUEST_BYTES {
            return Err(Error::RequestTooLarge);
        }
        Ok(bytes)
    }
}
