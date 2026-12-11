use crate::{Action, Command, Error, Result};

impl Action {
    pub fn in_frame(self, frame: Option<u64>) -> Result<Self> {
        match frame {
            Some(frame) => {
                let action = Self::OnFrame {
                    frame,
                    action: Box::new(self),
                };
                action.frame_scope()?;
                Ok(action)
            }
            None => Ok(self),
        }
    }

    pub fn frame_scope(&self) -> Result<(&Self, Option<u64>)> {
        if let Self::OnFrame { frame, action } = self {
            if !matches!(
                &**action,
                Self::Edit { .. }
                    | Self::Preview { .. }
                    | Self::Export { .. }
                    | Self::Fill { .. }
                    | Self::Flip { .. }
                    | Self::Rotate { .. }
                    | Self::Resize { .. }
                    | Self::ResizeTo { .. }
                    | Self::PreviewResize { .. }
                    | Self::Copy { .. }
                    | Self::Paste { .. }
            ) {
                return Err(Error::InvalidFrameScope);
            }
            Ok((action, Some(*frame)))
        } else {
            Ok((self, None))
        }
    }
}

pub(crate) fn frame_commands(commands: &[Command], frame: Option<u64>) -> Vec<Command> {
    commands
        .iter()
        .map(|command| match (frame, command) {
            (Some(frame), Command::WritePixels { layer, rect, rgba }) => Command::WriteCelPixels {
                frame,
                layer: *layer,
                rect: *rect,
                rgba: rgba.clone(),
            },
            _ => command.clone(),
        })
        .collect()
}
