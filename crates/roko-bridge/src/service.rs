use crate::{
    BridgeError, convert,
    output::{self, Response},
    protocol::Operation,
    schema::*,
};
use roko_session::{
    Action, ClientId, ClientRequest, DocumentRef, GatewayHandle, GatewayOperation, GatewayResponse,
    JobRef, SessionId,
};
use serde_json::json;
mod feed;

pub(crate) fn call(
    owner: &GatewayHandle,
    operation: GatewayOperation,
) -> Result<GatewayResponse, BridgeError> {
    owner.try_send(operation)?.receive().map_err(Into::into)
}

pub(crate) struct Service {
    pub owner: GatewayHandle,
    pub session: SessionId,
    pub client: ClientId,
}

impl Service {
    pub(crate) fn execute(&self, operation: Operation) -> Result<Response, BridgeError> {
        match operation {
            Operation::Snapshot(input) => self.snapshot(&input.session_id),
            Operation::Changes(input) => self.changes(&input.session_id, &input.cursor),
            Operation::Session(_) => {
                let GatewayResponse::Clipboard(clipboard) =
                    call(&self.owner, GatewayOperation::Clipboard)?
                else {
                    return Err(internal());
                };
                let GatewayResponse::NextRequestId(next) =
                    call(&self.owner, GatewayOperation::NextRequestId(self.client))?
                else {
                    return Err(internal());
                };
                Ok(Response::json(
                    json!({"ok":true,"mode":"attached","protocol_version":1,
                    "session_id":self.session.to_string(),"client_id":self.client.to_string(),"next_request_id":next.to_string(),"clipboard":output::clipboard(clipboard),
                    "capabilities":{"snapshot":true,"changes":true},"pixel_format":"rgba8_srgb_straight_alpha","limits":{"max_dimension":1024,"max_layers":16,"max_commands":128,"max_palette_colors":256,"max_tags":64,"max_tag_name_bytes":128,"max_frames":64,"max_frame_duration_ms":60000,"max_document_raster_bytes":67108864,
                        "max_pixel_bytes":crate::MAX_PIXEL_BYTES,"max_batch_pixel_bytes":crate::MAX_BATCH_PIXEL_BYTES,"max_sheet_dimension":roko_session::MAX_SHEET_DIMENSION,"max_sheet_bytes":roko_session::MAX_SHEET_BYTES,"max_sheet_metadata_bytes":roko_session::MAX_SHEET_METADATA_BYTES,"max_input_line_bytes":crate::MAX_INPUT_LINE_BYTES},
                    "instructions":"Use this client_id for mutations. Serialize request IDs per client. Retry exact envelopes. Poll jobs to commit."}),
                ))
            }
            Operation::Document(input) => {
                self.check_session(&input.session_id)?;
                if let Some(document) = input.document {
                    if let Some(session) = document.session_id {
                        self.check_session(&session)?;
                    }
                    if let Some(revision) = document.revision {
                        convert::number(&revision)?;
                    }
                    let reference = DocumentRef {
                        session: self.session,
                        document_id: document.document_id,
                        generation: convert::number(&document.generation)?,
                    };
                    let GatewayResponse::Document(info) =
                        call(&self.owner, GatewayOperation::Describe(reference))?
                    else {
                        return Err(internal());
                    };
                    Ok(Response::json(
                        json!({"ok":true,"document":output::info(&info)}),
                    ))
                } else {
                    let GatewayResponse::Documents(documents) =
                        call(&self.owner, GatewayOperation::Documents)?
                    else {
                        return Err(internal());
                    };
                    Ok(Response::json(
                        json!({"ok":true,"documents":documents.iter().map(output::info).collect::<Vec<_>>()}),
                    ))
                }
            }
            Operation::Edit(input) => {
                self.check_session(&input.session_id)?;
                self.check_client(input.client_id.as_deref())?;
                let action = convert::edit(input.action, self.session)?;
                let affected_tags = output::tag_ids(&action);
                let affected = match &action {
                    Action::Edit { commands, .. } => Some(
                        commands
                            .iter()
                            .filter_map(|command| match command {
                                roko_session::Command::SetPalette { .. }
                                | roko_session::Command::CreateTag { .. }
                                | roko_session::Command::UpdateTag { .. }
                                | roko_session::Command::DeleteTag { .. }
                                | roko_session::Command::CreateFrame { .. }
                                | roko_session::Command::DeleteFrame { .. }
                                | roko_session::Command::SetFrameDuration { .. } => None,
                                roko_session::Command::CreateLayer { id, .. } => {
                                    Some(id.to_string())
                                }
                                roko_session::Command::WritePixels { layer, .. }
                                | roko_session::Command::WriteCelPixels { layer, .. } => {
                                    Some(layer.to_string())
                                }
                            })
                            .collect::<std::collections::BTreeSet<_>>(),
                    ),
                    _ => None,
                };
                let action = convert::frame_action(action, input.frame_id.as_deref())?;
                let mut response = self.submit(&input.request_id, action)?;
                if let Some(affected) = affected {
                    response.json["affected_layer_ids"] = json!(affected);
                    response.json["affected_tag_ids"] = affected_tags;
                }
                Ok(response)
            }
            Operation::Preview(input) => {
                self.check_session(&input.session_id)?;
                self.check_client(input.client_id.as_deref())?;
                self.submit(
                    &input.request_id,
                    convert::frame_action(
                        Action::Preview {
                            target: convert::target(input.target, self.session)?,
                        },
                        input.frame_id.as_deref(),
                    )?,
                )
            }
            Operation::File(input) => {
                self.check_session(&input.session_id)?;
                self.check_client(input.client_id.as_deref())?;
                let action = match input.action {
                    FileAction::ExportSpritesheet {
                        target,
                        path,
                        columns,
                    } => Action::ExportSpritesheet {
                        target: convert::target(target, self.session)?,
                        path: path.into(),
                        columns,
                    },
                    FileAction::Open { path } => Action::Open { path: path.into() },
                    FileAction::Save { target, path } => Action::Save {
                        target: convert::target(target, self.session)?,
                        path: path.into(),
                    },
                    FileAction::Export { target, path } => Action::Export {
                        target: convert::target(target, self.session)?,
                        path: path.into(),
                    },
                };
                self.submit(
                    &input.request_id,
                    convert::frame_action(action, input.frame_id.as_deref())?,
                )
            }
            Operation::Job(input) => {
                self.check_session(&input.session_id)?;
                match input.action {
                    JobAction::Poll { job_id } => {
                        let job = JobRef {
                            session: self.session,
                            id: convert::number(&job_id)?,
                        };
                        let GatewayResponse::JobState { status, settled } =
                            call(&self.owner, GatewayOperation::PollState(job))?
                        else {
                            return Err(internal());
                        };
                        Ok(output::job(job, status, settled))
                    }
                    JobAction::Cancel { request_id, job_id } => {
                        self.check_client(input.client_id.as_deref())?;
                        self.submit(
                            &request_id,
                            Action::Cancel {
                                job: JobRef {
                                    session: self.session,
                                    id: convert::number(&job_id)?,
                                },
                            },
                        )
                    }
                    JobAction::Forget { request_id, job_id } => {
                        self.check_client(input.client_id.as_deref())?;
                        self.submit(
                            &request_id,
                            Action::Forget {
                                job: JobRef {
                                    session: self.session,
                                    id: convert::number(&job_id)?,
                                },
                            },
                        )
                    }
                }
            }
        }
    }

    fn check_session(&self, value: &str) -> Result<(), BridgeError> {
        if value.parse::<SessionId>()? != self.session {
            return Err(BridgeError::new(
                "SESSION_CHANGED",
                "session identity changed",
            ));
        }
        Ok(())
    }

    fn check_client(&self, value: Option<&str>) -> Result<(), BridgeError> {
        if value != Some(self.client.to_string().as_str()) {
            return Err(BridgeError::new(
                "WRONG_CLIENT",
                "mutation must use the authenticated client_id",
            ));
        }
        Ok(())
    }

    fn submit(&self, id: &str, action: Action) -> Result<Response, BridgeError> {
        let operation = GatewayOperation::Submit(ClientRequest {
            session: self.session,
            client: self.client,
            id: convert::number(id)?,
            action,
        });
        let GatewayResponse::Reply(reply) = call(&self.owner, operation)? else {
            return Err(internal());
        };
        Ok(output::reply(reply))
    }
}

fn internal() -> BridgeError {
    BridgeError::new("OWNER_FAILED", "unexpected owner response")
}
