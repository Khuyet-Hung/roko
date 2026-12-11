use crate::{
    convert,
    fault::Fault,
    output::{self, Response},
    paths::Root,
    schema::*,
};
use roko_session::{Action, DocumentRef, JobRef, Request, Session, SessionId};
use serde_json::json;
use std::{path::Path, str::FromStr};

pub(crate) struct Owner {
    session: Session,
    root: Root,
}

impl Owner {
    pub(crate) fn new(root: &Path) -> std::io::Result<Self> {
        Ok(Self {
            session: Session::new(),
            root: Root::new(root)?,
        })
    }

    pub(crate) fn session(&self) -> Response {
        Response::json(json!({"ok":true,"session_id":self.session.id().to_string(),
            "clipboard":output::clipboard(self.session.clipboard_info()),
            "next_request_id":self.session.next_request_id().map(|id|id.to_string()),
            "mode":"headless","pixel_format":"rgba8_srgb_straight_alpha",
            "limits":{"max_dimension":1024,"max_layers":16,"max_commands":128,"max_palette_colors":256,"max_tags":64,"max_tag_name_bytes":128,"max_frames":64,"max_frame_duration_ms":60000,"max_document_raster_bytes":67108864,
                "max_pixel_bytes":crate::MAX_PIXEL_BYTES,"max_batch_pixel_bytes":crate::MAX_BATCH_PIXEL_BYTES,
                "max_sheet_dimension":roko_session::MAX_SHEET_DIMENSION,"max_sheet_bytes":roko_session::MAX_SHEET_BYTES,"max_sheet_metadata_bytes":roko_session::MAX_SHEET_METADATA_BYTES,"max_input_line_bytes":crate::MAX_INPUT_LINE_BYTES},
            "instructions":"Use decimal-string IDs. Serialize mutation request IDs. Retry exact requests. Poll jobs to commit; cancel before poll to discard."}))
    }

    pub(crate) fn inspect(&self, input: InspectInput) -> Result<Response, Fault> {
        let session = self.check_session(&input.session_id)?;
        if let Some(document) = input.document {
            if let Some(id) = document.session_id {
                self.check_session(&id)?;
            }
            if let Some(revision) = document.revision {
                convert::number(&revision)?;
            }
            let reference = DocumentRef {
                session,
                document_id: document.document_id,
                generation: convert::number(&document.generation)?,
            };
            Ok(Response::json(
                json!({"ok":true,"document":output::info(&self.session.describe(&reference)?)}),
            ))
        } else {
            Ok(Response::json(
                json!({"ok":true,"documents":self.session.documents().iter().map(output::info).collect::<Vec<_>>()}),
            ))
        }
    }

    pub(crate) fn edit(&mut self, input: EditInput) -> Result<Response, Fault> {
        let session = self.check_session(&input.session_id)?;
        reject_client(input.client_id.as_deref())?;
        let action = convert::edit(input.action, session)?;
        let affected_tags = output::tag_ids(&action);
        let affected = match &action {
            Action::Edit { commands, .. } => Some(
                commands
                    .iter()
                    .filter_map(|command| match command {
                        roko_session::Command::CreateLayer { id, .. } => Some(id.to_string()),
                        roko_session::Command::WritePixels { layer, .. }
                        | roko_session::Command::WriteCelPixels { layer, .. } => {
                            Some(layer.to_string())
                        }
                        roko_session::Command::SetPalette { .. }
                        | roko_session::Command::CreateTag { .. }
                        | roko_session::Command::UpdateTag { .. }
                        | roko_session::Command::DeleteTag { .. }
                        | roko_session::Command::CreateFrame { .. }
                        | roko_session::Command::DeleteFrame { .. }
                        | roko_session::Command::SetFrameDuration { .. } => None,
                    })
                    .collect::<std::collections::BTreeSet<_>>(),
            ),
            _ => None,
        };
        let action = convert::frame_action(action, input.frame_id.as_deref())?;
        let mut response = self.submit(session, &input.request_id, action)?;
        if let Some(affected) = affected {
            response.json["affected_layer_ids"] = json!(affected);
            response.json["affected_tag_ids"] = affected_tags;
        }
        Ok(response)
    }

    pub(crate) fn preview(&mut self, input: PreviewInput) -> Result<Response, Fault> {
        reject_client(input.client_id.as_deref())?;
        let session = self.check_session(&input.session_id)?;
        self.submit(
            session,
            &input.request_id,
            convert::frame_action(
                Action::Preview {
                    target: convert::target(input.target, session)?,
                },
                input.frame_id.as_deref(),
            )?,
        )
    }

    pub(crate) fn file(&mut self, input: FileInput) -> Result<Response, Fault> {
        reject_client(input.client_id.as_deref())?;
        let session = self.check_session(&input.session_id)?;
        let (action, read) = match input.action {
            FileAction::ExportSpritesheet {
                target,
                path,
                columns,
            } => (
                Action::ExportSpritesheet {
                    target: convert::target(target, session)?,
                    path: self.root.candidate(&path, "spritesheet")?,
                    columns,
                },
                false,
            ),
            FileAction::Open { path } => (
                Action::Open {
                    path: self.root.candidate(&path, "roko")?,
                },
                true,
            ),
            FileAction::Save { target, path } => (
                Action::Save {
                    target: convert::target(target, session)?,
                    path: self.root.candidate(&path, "roko")?,
                },
                false,
            ),
            FileAction::Export { target, path } => (
                Action::Export {
                    target: convert::target(target, session)?,
                    path: self.root.candidate(&path, "png")?,
                },
                false,
            ),
        };
        let action = convert::frame_action(action, input.frame_id.as_deref())?;
        let request = Request {
            session,
            id: convert::number(&input.request_id)?,
            action,
        };
        if let Some(reply) = self.session.replay(&request)? {
            return reply.map(output::reply).map_err(Fault::from);
        }
        let (leaf, _) = request.action.frame_scope()?;
        let path = match leaf {
            Action::Open { path }
            | Action::Save { path, .. }
            | Action::Export { path, .. }
            | Action::ExportSpritesheet { path, .. } => path,
            _ => unreachable!("file request is constructed above"),
        };
        self.root.authorize(path, read)?;
        self.session
            .execute(request)
            .map(output::reply)
            .map_err(Fault::from)
    }

    pub(crate) fn job(&mut self, input: JobInput) -> Result<Response, Fault> {
        reject_client(input.client_id.as_deref())?;
        let session = self.check_session(&input.session_id)?;
        match input.action {
            JobAction::Poll { job_id } => {
                let job = JobRef {
                    session,
                    id: convert::number(&job_id)?,
                };
                let status = self.session.poll_job(job)?;
                Ok(output::job(job, status, self.session.job_is_settled(job)?))
            }
            JobAction::Cancel { request_id, job_id } => self.submit(
                session,
                &request_id,
                Action::Cancel {
                    job: JobRef {
                        session,
                        id: convert::number(&job_id)?,
                    },
                },
            ),
            JobAction::Forget { request_id, job_id } => self.submit(
                session,
                &request_id,
                Action::Forget {
                    job: JobRef {
                        session,
                        id: convert::number(&job_id)?,
                    },
                },
            ),
        }
    }

    fn check_session(&self, input: &str) -> Result<SessionId, Fault> {
        let session = SessionId::from_str(input).map_err(Fault::from)?;
        if session != self.session.id() {
            return Err(roko_session::Error::WrongSession.into());
        }
        Ok(session)
    }

    fn submit(&mut self, session: SessionId, id: &str, action: Action) -> Result<Response, Fault> {
        self.session
            .execute(Request {
                session,
                id: convert::number(id)?,
                action,
            })
            .map(output::reply)
            .map_err(Fault::from)
    }
}

fn reject_client(client: Option<&str>) -> Result<(), Fault> {
    if client.is_some() {
        return Err(Fault::new("WRONG_CLIENT", "headless mode has no client_id"));
    }
    Ok(())
}
