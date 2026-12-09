use crate::{
    ClientId, ClientRequest, DocumentInfo, DocumentRef, Gateway, GatewayError, GatewayResult,
    JobRef, JobStatus, Reply, Request, SessionId,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const MAX_GATEWAY_QUEUED: usize = 32;
pub const MAX_GATEWAY_QUEUE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub enum GatewayOperation {
    Clipboard,
    SessionId,
    Register,
    NextRequestId(ClientId),
    Submit(ClientRequest),
    Documents,
    Snapshot,
    Changes(u64),
    Describe(DocumentRef),
    Poll(JobRef),
    PollState(JobRef),
    Settled(JobRef),
}

#[derive(Debug)]
pub enum GatewayResponse {
    Clipboard(Option<crate::ClipboardInfo>),
    SessionId(SessionId),
    Registered {
        session: SessionId,
        client: ClientId,
    },
    NextRequestId(u64),
    Reply(Reply),
    Documents(Vec<DocumentInfo>),
    Snapshot {
        cursor: u64,
        documents: Vec<DocumentInfo>,
    },
    Changes(crate::ChangePage),
    Document(DocumentInfo),
    Job(JobStatus),
    JobState {
        status: JobStatus,
        settled: bool,
    },
    Settled(bool),
}

#[derive(Default)]
struct Budget {
    count: usize,
    bytes: usize,
}

struct Reservation {
    budget: Arc<Mutex<Budget>>,
    bytes: usize,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let mut budget = self
            .budget
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        budget.count -= 1;
        budget.bytes -= self.bytes;
    }
}

struct Message {
    operation: GatewayOperation,
    reply: mpsc::Sender<GatewayResult<GatewayResponse>>,
    reservation: Reservation,
}

pub struct PendingResponse(mpsc::Receiver<GatewayResult<GatewayResponse>>);

impl PendingResponse {
    pub fn try_receive(&self) -> GatewayResult<Option<GatewayResult<GatewayResponse>>> {
        match self.0.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(outcome_unknown()),
        }
    }

    pub fn receive(self) -> GatewayResult<GatewayResponse> {
        self.0.recv().map_err(|_| outcome_unknown())?
    }
}

#[derive(Clone)]
pub struct GatewayHandle {
    sender: mpsc::SyncSender<Message>,
    budget: Arc<Mutex<Budget>>,
    stopped: Arc<AtomicBool>,
}

impl GatewayHandle {
    pub fn try_send(&self, operation: GatewayOperation) -> GatewayResult<PendingResponse> {
        if self.stopped.load(Ordering::Acquire) {
            return Err(unavailable());
        }
        let bytes = match &operation {
            GatewayOperation::Submit(request) => Request::action_bytes(&request.action)? + 128,
            GatewayOperation::Describe(target) => {
                if target.document_id.len() > 128 {
                    return Err(crate::Error::RequestTooLarge.into());
                }
                256 + target.document_id.len()
            }
            _ => 256,
        };
        let reservation = {
            let mut budget = self.budget.lock().map_err(|_| unavailable())?;
            if budget.count >= MAX_GATEWAY_QUEUED || budget.bytes + bytes > MAX_GATEWAY_QUEUE_BYTES
            {
                return Err(GatewayError::new("BUSY", "owner queue capacity reached"));
            }
            budget.count += 1;
            budget.bytes += bytes;
            Reservation {
                budget: self.budget.clone(),
                bytes,
            }
        };
        let (reply, receiver) = mpsc::channel();
        self.sender
            .try_send(Message {
                operation,
                reply,
                reservation,
            })
            .map_err(|error| match error {
                mpsc::TrySendError::Full(_) => {
                    GatewayError::new("BUSY", "owner queue capacity reached")
                }
                mpsc::TrySendError::Disconnected(_) => unavailable(),
            })?;
        Ok(PendingResponse(receiver))
    }
}

pub struct GatewayHost {
    handle: GatewayHandle,
    thread: Option<JoinHandle<()>>,
}

impl GatewayHost {
    pub fn start(root: impl AsRef<std::path::Path>) -> std::io::Result<Self> {
        let mut gateway = Gateway::new(root)?;
        let (sender, receiver) = mpsc::sync_channel::<Message>(MAX_GATEWAY_QUEUED);
        let stopped = Arc::new(AtomicBool::new(false));
        let handle = GatewayHandle {
            sender,
            budget: Arc::new(Mutex::new(Budget::default())),
            stopped: stopped.clone(),
        };
        let thread = thread::Builder::new()
            .name("roko-session-owner".into())
            .spawn(move || {
                while !stopped.load(Ordering::Acquire) {
                    match receiver.recv_timeout(Duration::from_millis(20)) {
                        Ok(message) => {
                            let Message {
                                operation,
                                reply,
                                reservation,
                            } = message;
                            drop(reservation);
                            let result = dispatch(&mut gateway, operation);
                            let _ = reply.send(result);
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                stopped.store(true, Ordering::Release);
            })?;
        Ok(Self {
            handle,
            thread: Some(thread),
        })
    }

    pub fn handle(&self) -> GatewayHandle {
        self.handle.clone()
    }
}

impl Drop for GatewayHost {
    fn drop(&mut self) {
        self.handle.stopped.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn unavailable() -> GatewayError {
    GatewayError::new("OWNER_UNAVAILABLE", "session owner is unavailable")
}

fn outcome_unknown() -> GatewayError {
    GatewayError::new(
        "OUTCOME_UNKNOWN",
        "response lost; reconcile or retry the exact request on the same session",
    )
}

fn dispatch(gateway: &mut Gateway, operation: GatewayOperation) -> GatewayResult<GatewayResponse> {
    Ok(match operation {
        GatewayOperation::Clipboard => GatewayResponse::Clipboard(gateway.clipboard_info()),
        GatewayOperation::SessionId => GatewayResponse::SessionId(gateway.session_id()),
        GatewayOperation::Register => GatewayResponse::Registered {
            session: gateway.session_id(),
            client: gateway.register_client()?,
        },
        GatewayOperation::NextRequestId(client) => {
            GatewayResponse::NextRequestId(gateway.next_request_id(client)?)
        }
        GatewayOperation::Submit(request) => GatewayResponse::Reply(gateway.execute(request)?),
        GatewayOperation::Documents => GatewayResponse::Documents(gateway.documents()),
        GatewayOperation::Snapshot => {
            let (cursor, documents) = gateway.snapshot();
            GatewayResponse::Snapshot { cursor, documents }
        }
        GatewayOperation::Changes(cursor) => {
            GatewayResponse::Changes(gateway.changes_since(cursor)?)
        }
        GatewayOperation::Describe(target) => GatewayResponse::Document(gateway.describe(&target)?),
        GatewayOperation::Poll(job) => GatewayResponse::Job(gateway.poll_job(job)?),
        GatewayOperation::PollState(job) => {
            let status = gateway.poll_job(job)?;
            let settled = gateway.job_is_settled(job)?;
            GatewayResponse::JobState { status, settled }
        }
        GatewayOperation::Settled(job) => GatewayResponse::Settled(gateway.job_is_settled(job)?),
    })
}

#[cfg(test)]
mod tests;
