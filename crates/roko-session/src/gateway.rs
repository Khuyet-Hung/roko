use crate::{Action, FileRoot, Reply, Request, Session, SessionId};
use std::collections::{BTreeMap, VecDeque};
use uuid::Uuid;

pub const MAX_CLIENTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClientId(Uuid);

impl std::fmt::Display for ClientId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientRequest {
    pub session: SessionId,
    pub client: ClientId,
    pub id: u64,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct GatewayError {
    pub code: &'static str,
    pub message: String,
    pub session_error: Option<crate::Error>,
}

pub type GatewayResult<T> = Result<T, GatewayError>;

impl GatewayError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            session_error: None,
        }
    }
}

impl From<crate::Error> for GatewayError {
    fn from(error: crate::Error) -> Self {
        Self {
            code: error.code(),
            message: error.to_string(),
            session_error: Some(error),
        }
    }
}

struct Entry {
    request: ClientRequest,
    result: GatewayResult<Reply>,
    bytes: usize,
}

pub struct Gateway {
    session: Session,
    root: FileRoot,
    clients: BTreeMap<ClientId, u64>,
    entries: VecDeque<Entry>,
    bytes: usize,
    changes: crate::changes::Changes,
}

impl Gateway {
    pub fn new(root: impl AsRef<std::path::Path>) -> std::io::Result<Self> {
        Ok(Self {
            session: Session::new(),
            root: FileRoot::new(root.as_ref())?,
            clients: BTreeMap::new(),
            entries: VecDeque::new(),
            bytes: 0,
            changes: crate::changes::Changes::default(),
        })
    }

    pub fn session_id(&self) -> SessionId {
        self.session.id()
    }

    pub fn register_client(&mut self) -> GatewayResult<ClientId> {
        if self.clients.len() >= MAX_CLIENTS {
            return Err(GatewayError::new(
                "CLIENT_LIMIT",
                "logical client limit reached",
            ));
        }
        let client = ClientId(Uuid::new_v4());
        self.clients.insert(client, 0);
        Ok(client)
    }

    pub fn next_request_id(&self, client: ClientId) -> GatewayResult<u64> {
        self.clients
            .get(&client)
            .ok_or_else(|| GatewayError::new("UNKNOWN_CLIENT", "client is not registered"))?
            .checked_add(1)
            .ok_or_else(|| crate::Error::CounterExhausted.into())
    }

    pub fn execute(&mut self, request: ClientRequest) -> GatewayResult<Reply> {
        if request.session != self.session.id() {
            return Err(crate::Error::WrongSession.into());
        }
        let highest = *self
            .clients
            .get(&request.client)
            .ok_or_else(|| GatewayError::new("UNKNOWN_CLIENT", "client is not registered"))?;
        if request.id == 0 {
            return Err(crate::Error::InvalidRequestId.into());
        }
        if let Some(entry) = self
            .entries
            .iter()
            .find(|entry| entry.request.client == request.client && entry.request.id == request.id)
        {
            if entry.request != request {
                return Err(crate::Error::RequestConflict(request.id).into());
            }
            return entry.result.clone();
        }
        if request.id <= highest {
            return Err(crate::Error::RequestExpired(request.id).into());
        }
        let bytes = Request::action_bytes(&request.action)? + 128;
        self.changes.ensure_capacity()?;
        let internal = Request {
            session: request.session,
            id: self
                .session
                .next_request_id()
                .ok_or(crate::Error::CounterExhausted)?,
            action: request.action.clone(),
        };
        if bytes > crate::MAX_CACHE_BYTES {
            return Err(crate::Error::RequestTooLarge.into());
        }
        let result = self.authorize(internal.action).and_then(|action| {
            self.session
                .execute(Request { action, ..internal })
                .map_err(Into::into)
        });
        if let Ok(reply) = &result {
            match reply {
                Reply::Document(info) => self.changes.push(crate::Change::Updated(info.clone())),
                Reply::Edited(version) => self.changes.push(crate::Change::Updated(
                    self.session
                        .describe(&version.document)
                        .expect("committed document exists"),
                )),
                Reply::Closed(reference) => {
                    self.changes.push(crate::Change::Closed(reference.clone()))
                }
                _ => {}
            }
        }
        while self.entries.len() >= crate::MAX_CACHED_REQUESTS
            || self.bytes + bytes > crate::MAX_CACHE_BYTES
        {
            let removed = self
                .entries
                .pop_front()
                .expect("request fits replay budget");
            self.bytes -= removed.bytes;
        }
        self.clients.insert(request.client, request.id);
        self.entries.push_back(Entry {
            request,
            result: result.clone(),
            bytes,
        });
        self.bytes += bytes;
        result
    }

    fn authorize(&self, mut action: Action) -> GatewayResult<Action> {
        if let Action::OnFrame {
            frame,
            action: inner,
        } = action
        {
            let scoped = Action::OnFrame {
                frame,
                action: inner,
            };
            scoped.frame_scope()?;
            let Action::OnFrame { action: inner, .. } = scoped else {
                unreachable!()
            };
            return Ok(Action::OnFrame {
                frame,
                action: Box::new(self.authorize(*inner)?),
            });
        }
        let (path, extension, read) = match &mut action {
            Action::Open { path } => (path, "roko", true),
            Action::Save { path, .. } => (path, "roko", false),
            Action::Export { path, .. } => (path, "png", false),
            Action::ExportSpritesheet { path, .. } => (path, "spritesheet", false),
            _ => return Ok(action),
        };
        let input = path
            .to_str()
            .ok_or_else(|| GatewayError::new("PATH_DENIED", "path must be UTF-8"))?;
        let candidate = self.root.candidate(input, extension)?;
        self.root.authorize(&candidate, read)?;
        *path = candidate;
        Ok(action)
    }

    pub fn documents(&self) -> Vec<crate::DocumentInfo> {
        self.session.documents()
    }

    pub fn clipboard_info(&self) -> Option<crate::ClipboardInfo> {
        self.session.clipboard_info()
    }

    pub fn describe(&self, target: &crate::DocumentRef) -> crate::Result<crate::DocumentInfo> {
        self.session.describe(target)
    }

    pub fn poll_job(&mut self, job: crate::JobRef) -> crate::Result<crate::JobStatus> {
        let before = self.session.job_status(job)?;
        if !before.is_terminal() {
            self.changes
                .ensure_capacity_for(self.session.job_event_slots(job)?)?;
        }
        let status = self.session.poll_job(job)?;
        if !before.is_terminal() {
            match &status {
                crate::JobStatus::Succeeded(crate::JobOutput::Opened(info)) => {
                    self.changes.push(crate::Change::Updated(info.clone()))
                }
                crate::JobStatus::Succeeded(
                    crate::JobOutput::Filled {
                        version,
                        changed_pixels,
                        ..
                    }
                    | crate::JobOutput::Flipped {
                        version,
                        changed_pixels,
                        ..
                    }
                    | crate::JobOutput::Rotated {
                        version,
                        changed_pixels,
                        ..
                    }
                    | crate::JobOutput::Resized {
                        version,
                        changed_pixels,
                        ..
                    }
                    | crate::JobOutput::Transfer(crate::TransferResult {
                        version,
                        changed_pixels,
                        ..
                    }),
                ) if *changed_pixels > 0 => self.changes.push(crate::Change::Updated(
                    self.session
                        .describe(&version.document)
                        .expect("committed pixel edit document exists"),
                )),
                _ => {}
            }
            if let crate::JobStatus::Succeeded(crate::JobOutput::Transfer(crate::TransferResult {
                version,
                operation:
                    crate::TransferOperation::Pasted {
                        source: Some(source),
                        source_changed_pixels,
                        ..
                    },
                ..
            })) = &status
                && *source_changed_pixels > 0
                && source.document != version.document
            {
                self.changes.push(crate::Change::Updated(
                    self.session
                        .describe(&source.document)
                        .expect("committed cut source exists"),
                ));
            }
        }
        Ok(status)
    }

    pub fn changes_since(&self, cursor: u64) -> GatewayResult<crate::ChangePage> {
        self.changes.since(cursor)
    }

    pub fn snapshot(&self) -> (u64, Vec<crate::DocumentInfo>) {
        (self.changes.cursor(), self.documents())
    }

    pub fn job_is_settled(&self, job: crate::JobRef) -> crate::Result<bool> {
        self.session.job_is_settled(job)
    }
}

#[cfg(test)]
mod tests;
