use roko_session::{
    ClientId, DocumentInfo, DocumentRef, GatewayHandle, GatewayOperation, JobRef, PendingResponse,
    Preview, SessionId, Version,
};
use std::time::{Duration, Instant};
mod pixel_jobs;
pub(crate) mod resize_preview;
mod transfer;

#[derive(Clone, Copy)]
pub(crate) enum JobKind {
    Pixel,
    Preview,
    File,
}

#[cfg(test)]
mod tests;

pub(crate) enum TaskKind {
    ResizePreview(resize_preview::ResizePreviewTask),
    StartCopy,
    StartPaste,
    ClearClipboard,
    PasteClipboard {
        target: Version,
        layer: u64,
        x: u32,
        y: u32,
    },
    StartPixelJob,
    CancelPixelJob,
    Snapshot,
    Changes,
    Mutation {
        default_layer: bool,
    },
    StartPreview,
    StartFile,
    Poll(JobRef, JobKind),
    Forget,
}

pub(crate) struct Task {
    pub kind: TaskKind,
    pub response: PendingResponse,
}

pub(crate) struct Controller {
    pub resize_preview: resize_preview::ResizePreviewState,
    pub handle: GatewayHandle,
    pub session: SessionId,
    pub client: ClientId,
    pub next_id: Option<u64>,
    pub documents: Vec<DocumentInfo>,
    pub active: Option<DocumentRef>,
    pub layer: Option<u64>,
    pub preview: Option<Preview>,
    pub message: String,
    pub fatal: bool,
    pub pending: Vec<Task>,
    pub preview_job: Option<JobRef>,
    pub file_job: Option<JobRef>,
    pub pixel_job: Option<JobRef>,
    pub cursor: u64,
    pub refresh: bool,
    pub saved: Vec<Version>,
    pub clipboard: Option<roko_session::ClipboardInfo>,
    pub transfer_source: Option<roko_session::ClipboardInfo>,
    pub destination: [u32; 2],
    pub paste_target_chosen: bool,
    pub copy_pending: bool,
    pub copy_cancelled: bool,
    pub selection_update: Option<(Version, u64, roko_session::Rect)>,
    pub selection_clear_requested: bool,
    last_refresh: Instant,
    last_preview: Instant,
}

impl Controller {
    pub fn new(handle: GatewayHandle, session: SessionId, client: ClientId) -> Self {
        Self {
            resize_preview: resize_preview::ResizePreviewState::default(),
            handle,
            session,
            client,
            next_id: Some(1),
            documents: Vec::new(),
            active: None,
            layer: None,
            preview: None,
            message: "Ready".into(),
            fatal: false,
            pending: Vec::new(),
            preview_job: None,
            file_job: None,
            pixel_job: None,
            cursor: 0,
            refresh: true,
            saved: Vec::new(),
            clipboard: None,
            transfer_source: None,
            destination: [0, 0],
            paste_target_chosen: false,
            copy_pending: false,
            copy_cancelled: false,
            selection_update: None,
            selection_clear_requested: false,
            last_refresh: Instant::now() - Duration::from_secs(1),
            last_preview: Instant::now() - Duration::from_secs(1),
        }
    }

    pub fn current(&self) -> Option<&DocumentInfo> {
        self.documents
            .iter()
            .find(|info| Some(&info.version.document) == self.active.as_ref())
    }

    pub fn version(&self) -> Option<Version> {
        self.current().map(|info| info.version.clone())
    }

    pub fn mutation_pending(&self) -> bool {
        self.pixel_job.is_some()
            || self.pending.iter().any(|task| {
                matches!(
                    task.kind,
                    TaskKind::Mutation { .. }
                        | TaskKind::StartFile
                        | TaskKind::StartPixelJob
                        | TaskKind::StartCopy
                        | TaskKind::StartPaste
                        | TaskKind::PasteClipboard { .. }
                )
            })
    }

    pub fn has_unsaved(&self) -> bool {
        self.mutation_pending()
            || self.file_job.is_some()
            || self
                .documents
                .iter()
                .any(|info| !self.saved.contains(&info.version))
    }

    pub fn current_preview(&self) -> Option<&Preview> {
        self.preview
            .as_ref()
            .filter(|preview| Some(&preview.version) == self.current().map(|info| &info.version))
    }

    pub fn tick(&mut self) {
        let tasks = std::mem::take(&mut self.pending);
        let mut ready = Vec::new();
        for task in tasks {
            match task.response.try_receive() {
                Ok(Some(result)) => ready.push((task.kind, result)),
                Ok(None) => self.pending.push(task),
                Err(error) => ready.push((task.kind, Err(error))),
            }
        }
        for (kind, result) in ready {
            self.complete(kind, result);
        }
        self.reconcile();
        if self.fatal {
            return;
        }
        self.tick_resize_preview();
        let querying = self
            .pending
            .iter()
            .any(|task| matches!(task.kind, TaskKind::Snapshot | TaskKind::Changes));
        if !querying && (self.refresh || self.last_refresh.elapsed() >= Duration::from_millis(100))
        {
            let (kind, operation) = if self.refresh {
                (TaskKind::Snapshot, GatewayOperation::Snapshot)
            } else {
                (TaskKind::Changes, GatewayOperation::Changes(self.cursor))
            };
            if self.send(kind, operation) {
                self.refresh = false;
                self.last_refresh = Instant::now();
            }
        }
        for (job, kind) in [
            (self.preview_job, JobKind::Preview),
            (self.file_job, JobKind::File),
            (self.pixel_job, JobKind::Pixel),
        ] {
            if let Some(job) = job
                && !self
                    .pending
                    .iter()
                    .any(|task| matches!(task.kind, TaskKind::Poll(existing, _) if existing == job))
            {
                self.send(TaskKind::Poll(job, kind), GatewayOperation::PollState(job));
            }
        }
        let preview_starting = self
            .pending
            .iter()
            .any(|task| matches!(task.kind, TaskKind::StartPreview | TaskKind::Snapshot));
        if self.current_preview().is_none()
            && self.preview_job.is_none()
            && !preview_starting
            && !self.refresh
            && !self.mutation_pending()
            && self.last_preview.elapsed() >= Duration::from_millis(250)
            && let Some(target) = self.version()
        {
            self.last_preview = Instant::now();
            self.submit(
                roko_session::Action::Preview { target },
                TaskKind::StartPreview,
            );
        }
    }

    pub fn send(&mut self, kind: TaskKind, operation: GatewayOperation) -> bool {
        if self.pending.len() >= 8 {
            self.message = "Editor queue is busy; try again".into();
            return false;
        }
        match self.handle.try_send(operation) {
            Ok(response) => {
                self.pending.push(Task { kind, response });
                true
            }
            Err(error) => {
                self.message = error.to_string();
                if error.code == "OWNER_UNAVAILABLE" {
                    self.fatal = true;
                }
                false
            }
        }
    }

    pub fn reconcile(&mut self) {
        self.saved.retain(|version| {
            self.documents
                .iter()
                .any(|info| info.version.document == version.document)
        });
        if !self
            .documents
            .iter()
            .any(|info| Some(&info.version.document) == self.active.as_ref())
        {
            self.active = self
                .documents
                .first()
                .map(|info| info.version.document.clone());
            self.layer = None;
        }
        if let Some(info) = self.current() {
            if !info.layers.iter().any(|layer| Some(layer.id) == self.layer) {
                self.layer = info.layers.last().map(|layer| layer.id);
            }
        } else {
            self.layer = None;
        }
        if self.current_preview().is_none() {
            self.preview = None;
        }
    }

    pub fn upsert(&mut self, info: DocumentInfo) {
        self.documents
            .retain(|current| current.version.document != info.version.document);
        self.documents.push(info);
    }
}
