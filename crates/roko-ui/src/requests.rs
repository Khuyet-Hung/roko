use crate::controller::{Controller, TaskKind};
use roko_session::{Action, ClientRequest, Command, GatewayOperation};

impl Controller {
    pub fn submit(&mut self, action: Action, kind: TaskKind) {
        if !matches!(
            kind,
            TaskKind::StartPreview | TaskKind::Forget | TaskKind::CancelPixelJob
        ) {
            self.playback.pause();
        }
        if self.fatal {
            return;
        }
        let action = if matches!(
            &action,
            Action::Edit { .. }
                | Action::Preview { .. }
                | Action::Export { .. }
                | Action::Fill { .. }
                | Action::Flip { .. }
                | Action::Rotate { .. }
                | Action::Resize { .. }
                | Action::ResizeTo { .. }
                | Action::PreviewResize { .. }
                | Action::Copy { .. }
                | Action::Paste { .. }
        ) {
            match action.in_frame(self.frame_id()) {
                Ok(action) => action,
                Err(error) => {
                    self.message = error.to_string();
                    return;
                }
            }
        } else {
            action
        };
        let Some(id) = self.next_id else {
            self.message = "Request counter exhausted; editing stopped".into();
            self.fatal = true;
            return;
        };
        let request = ClientRequest {
            session: self.session,
            client: self.client,
            id,
            action,
        };
        if self.send(kind, GatewayOperation::Submit(request)) {
            self.next_id = id.checked_add(1);
        }
    }

    pub fn edit(&mut self, commands: Vec<Command>) {
        if self.mutation_pending() {
            self.message = "An edit is still pending".into();
            return;
        }
        if let Some(target) = self.version() {
            self.submit(
                Action::Edit { target, commands },
                TaskKind::Mutation {
                    default_layer: false,
                },
            );
        }
    }

    pub fn add_layer(&mut self, name: String) {
        if let Some(id) = self
            .current()
            .and_then(|info| info.last_layer_id.checked_add(1))
        {
            self.edit(vec![Command::CreateLayer { id, name }]);
        } else {
            self.message = "Layer counter exhausted or no document selected".into();
        }
    }

    pub fn history(&mut self, redo: bool) {
        if self.mutation_pending() {
            return;
        }
        if let Some(target) = self.version() {
            let action = if redo {
                Action::Redo { target }
            } else {
                Action::Undo { target }
            };
            self.submit(
                action,
                TaskKind::Mutation {
                    default_layer: false,
                },
            );
        }
    }

    pub fn file(&mut self, operation: &str, path: String) {
        if self.file_job.is_some() || self.mutation_pending() {
            self.message = "A file operation is still pending".into();
            return;
        }
        let action = if operation == "open" {
            Action::Open { path: path.into() }
        } else {
            let Some(target) = self.version() else {
                return;
            };
            if operation == "save" {
                Action::Save {
                    target,
                    path: path.into(),
                }
            } else {
                Action::Export {
                    target,
                    path: path.into(),
                }
            }
        };
        self.submit(action, TaskKind::StartFile);
    }

    pub fn export_spritesheet(&mut self, path: String, columns: u32) {
        if self.file_job.is_some() || self.mutation_pending() {
            self.message = "A file operation is still pending".into();
            return;
        }
        if let Some(target) = self.version() {
            self.submit(
                Action::ExportSpritesheet {
                    target,
                    path: path.into(),
                    columns,
                },
                TaskKind::StartFile,
            );
        }
    }
}
