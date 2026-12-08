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
            "next_request_id":self.session.next_request_id().map(|id|id.to_string()),
            "mode":"headless","pixel_format":"rgba8_srgb_straight_alpha",
            "limits":{"max_dimension":1024,"max_layers":16,"max_commands":128,
                "max_pixel_bytes":crate::MAX_PIXEL_BYTES,"max_batch_pixel_bytes":crate::MAX_BATCH_PIXEL_BYTES,
                "max_input_line_bytes":crate::MAX_INPUT_LINE_BYTES},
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
        let action = match input.action {
            EditAction::Create {
                document_id,
                width,
                height,
            } => Action::Create {
                document_id,
                width,
                height,
            },
            EditAction::Batch { target, commands } => Action::Edit {
                target: convert::target(target, session)?,
                commands: convert::commands(commands)?,
            },
            EditAction::Undo { target } => Action::Undo {
                target: convert::target(target, session)?,
            },
            EditAction::Redo { target } => Action::Redo {
                target: convert::target(target, session)?,
            },
            EditAction::Close { target } => Action::Close {
                target: convert::target(target, session)?,
            },
        };
        let affected = match &action {
            Action::Edit { commands, .. } => Some(
                commands
                    .iter()
                    .map(|command| match command {
                        roko_session::Command::CreateLayer { id, .. } => id.to_string(),
                        roko_session::Command::WritePixels { layer, .. } => layer.to_string(),
                    })
                    .collect::<std::collections::BTreeSet<_>>(),
            ),
            _ => None,
        };
        let mut response = self.submit(session, &input.request_id, action)?;
        if let Some(affected) = affected {
            response.json["affected_layer_ids"] = json!(affected);
        }
        Ok(response)
    }

    pub(crate) fn preview(&mut self, input: PreviewInput) -> Result<Response, Fault> {
        let session = self.check_session(&input.session_id)?;
        self.submit(
            session,
            &input.request_id,
            Action::Preview {
                target: convert::target(input.target, session)?,
            },
        )
    }

    pub(crate) fn file(&mut self, input: FileInput) -> Result<Response, Fault> {
        let session = self.check_session(&input.session_id)?;
        let (action, read) = match input.action {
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
        let request = Request {
            session,
            id: convert::number(&input.request_id)?,
            action,
        };
        if let Some(reply) = self.session.replay(&request)? {
            return reply.map(output::reply).map_err(Fault::from);
        }
        let path = match &request.action {
            Action::Open { path } | Action::Save { path, .. } | Action::Export { path, .. } => path,
            _ => unreachable!("file request is constructed above"),
        };
        self.root.authorize(path, read)?;
        self.session
            .execute(request)
            .map(output::reply)
            .map_err(Fault::from)
    }

    pub(crate) fn job(&mut self, input: JobInput) -> Result<Response, Fault> {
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
