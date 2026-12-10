use crate::controller::{Controller, JobKind, TaskKind};
use roko_session::{
    Action, Change, ClientRequest, Command, GatewayOperation, GatewayResponse, GatewayResult,
    JobOutput, JobStatus, Reply,
};

impl Controller {
    pub fn submit(&mut self, action: Action, kind: TaskKind) {
        if self.fatal {
            return;
        }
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

    pub fn complete(&mut self, kind: TaskKind, result: GatewayResult<GatewayResponse>) {
        if let TaskKind::ResizePreview(task) = kind {
            self.complete_resize_preview(task, result);
            return;
        }
        let response = match result {
            Ok(response) => response,
            Err(error) => {
                if matches!(kind, TaskKind::StartCopy) {
                    self.copy_pending = false;
                }
                if matches!(kind, TaskKind::ClearClipboard)
                    && matches!(error.code, "EMPTY_CLIPBOARD" | "STALE_CLIPBOARD")
                {
                    return;
                }
                if error.code == "RESYNC_REQUIRED"
                    || (matches!(
                        error.code,
                        "STALE_REVISION" | "UNKNOWN_DOCUMENT" | "STALE_DOCUMENT"
                    ) && matches!(kind, TaskKind::StartPreview))
                {
                    self.refresh = true;
                    return;
                }
                self.message = error.to_string();
                self.refresh = true;
                if matches!(error.code, "OWNER_UNAVAILABLE" | "OUTCOME_UNKNOWN") {
                    self.fatal = true;
                }
                if let TaskKind::Poll(_, job_kind) = kind {
                    match job_kind {
                        JobKind::Preview => self.preview_job = None,
                        JobKind::File => self.file_job = None,
                        JobKind::Pixel => self.pixel_job = None,
                    }
                }
                return;
            }
        };
        match (kind, response) {
            (TaskKind::StartCopy, GatewayResponse::Reply(Reply::Job(job))) => {
                self.copy_started(job)
            }
            (TaskKind::StartPaste, GatewayResponse::Reply(Reply::Job(job))) => {
                self.pixel_job = Some(job);
                if self.copy_cancelled {
                    self.submit(Action::Cancel { job }, TaskKind::CancelPixelJob);
                } else {
                    self.message = "Pasting region".into();
                }
            }
            (TaskKind::ClearClipboard, GatewayResponse::Reply(Reply::ClipboardCleared(_))) => {
                if self.transfer_source.is_none() {
                    self.message = "Copy/cut cancelled".into();
                }
            }
            (
                TaskKind::PasteClipboard {
                    target,
                    layer,
                    x,
                    y,
                },
                GatewayResponse::Clipboard(clipboard),
            ) => self.paste_clipboard(target, layer, x, y, clipboard),
            (TaskKind::CancelPixelJob, GatewayResponse::Reply(Reply::Cancelled(_))) => {
                self.message = "Operation cancelled".into();
            }
            (TaskKind::StartPixelJob, GatewayResponse::Reply(Reply::Job(job))) => {
                self.pixel_job = Some(job);
                self.message = "Operation running".into();
            }
            (TaskKind::Snapshot, GatewayResponse::Snapshot { cursor, documents }) => {
                if cursor >= self.cursor {
                    self.cursor = cursor;
                    self.documents = documents;
                }
            }
            (TaskKind::Changes, GatewayResponse::Changes(page)) => {
                for entry in page
                    .entries
                    .into_iter()
                    .filter(|entry| entry.sequence > self.cursor)
                {
                    match entry.change {
                        Change::Updated(info) => {
                            self.documents.retain(|current| {
                                current.version.document != info.version.document
                            });
                            self.documents.push(info);
                        }
                        Change::Closed(reference) => self
                            .documents
                            .retain(|info| info.version.document != reference),
                    }
                }
                self.cursor = self.cursor.max(page.cursor);
            }
            (TaskKind::Mutation { default_layer }, GatewayResponse::Reply(reply)) => {
                self.message = "Edit committed".into();
                self.refresh = true;
                if let Reply::Document(info) = reply {
                    self.active = Some(info.version.document.clone());
                    let target = info.version.clone();
                    self.upsert(info);
                    if default_layer {
                        self.submit(
                            Action::Edit {
                                target,
                                commands: vec![Command::CreateLayer {
                                    id: 1,
                                    name: "Layer 1".into(),
                                }],
                            },
                            TaskKind::Mutation {
                                default_layer: false,
                            },
                        );
                    }
                }
            }
            (TaskKind::StartPreview, GatewayResponse::Reply(Reply::Job(job))) => {
                self.preview_job = Some(job)
            }
            (TaskKind::StartFile, GatewayResponse::Reply(Reply::Job(job))) => {
                self.file_job = Some(job);
                self.message = "File job running".into();
            }
            (TaskKind::Poll(job, job_kind), GatewayResponse::JobState { status, settled }) => {
                if settled {
                    if matches!(job_kind, JobKind::Pixel) {
                        self.copy_pending = false;
                    }
                    match job_kind {
                        JobKind::Preview => self.preview_job = None,
                        JobKind::File => self.file_job = None,
                        JobKind::Pixel => self.pixel_job = None,
                    }
                    match status {
                        JobStatus::Succeeded(JobOutput::Filled {
                            version,
                            changed_pixels,
                            ..
                        }) => {
                            self.finish_pixel_edit(version, changed_pixels, "Fill");
                        }
                        JobStatus::Succeeded(JobOutput::Resized {
                            version,
                            layer,
                            destination,
                            changed_pixels,
                            ..
                        }) => {
                            self.selection_update = Some((version.clone(), layer, destination));
                            self.finish_pixel_edit(version, changed_pixels, "Resize");
                        }
                        JobStatus::Succeeded(JobOutput::Rotated {
                            version,
                            layer,
                            destination,
                            changed_pixels,
                            ..
                        }) => {
                            self.selection_update = Some((version.clone(), layer, destination));
                            self.finish_pixel_edit(version, changed_pixels, "Rotate");
                        }
                        JobStatus::Succeeded(JobOutput::Flipped {
                            version,
                            changed_pixels,
                            ..
                        }) => self.finish_pixel_edit(version, changed_pixels, "Flip"),
                        JobStatus::Succeeded(JobOutput::Preview(preview)) => {
                            if Some(&preview.version) == self.current().map(|info| &info.version) {
                                self.preview = Some(preview);
                            }
                        }
                        JobStatus::Succeeded(JobOutput::Transfer(result)) => {
                            self.finish_transfer(result)
                        }
                        JobStatus::Succeeded(JobOutput::Opened(info)) => {
                            self.saved
                                .retain(|version| version.document != info.version.document);
                            self.saved.push(info.version.clone());
                            self.active = Some(info.version.document.clone());
                            self.upsert(info);
                            self.refresh = true;
                            self.message = "Project opened".into();
                        }
                        JobStatus::Succeeded(JobOutput::Saved(artifact)) => {
                            self.saved
                                .retain(|version| version.document != artifact.version.document);
                            self.saved.push(artifact.version);
                            self.message = "Project saved".into();
                        }
                        JobStatus::Succeeded(JobOutput::Exported(_)) => {
                            self.message = "PNG exported".into()
                        }
                        JobStatus::Failed(error) => self.message = error.to_string(),
                        JobStatus::Cancelled => self.message = "Job cancelled".into(),
                        _ => self.message = "Unexpected job state".into(),
                    }
                    self.submit(Action::Forget { job }, TaskKind::Forget);
                }
            }
            (TaskKind::Forget, GatewayResponse::Reply(Reply::Forgotten(_))) => {}
            _ => {
                self.message = "Unexpected owner response; editing stopped".into();
                self.fatal = true;
            }
        }
    }
}
