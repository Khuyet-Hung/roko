use super::{Controller, TaskKind};
use roko_session::{
    Action, GatewayOperation, GatewayResponse, GatewayResult, JobOutput, JobRef, JobStatus,
    Preview, Rect, Reply, Version,
};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResizeRequest {
    pub frame: u64,
    pub epoch: u64,
    pub target: Version,
    pub layer: u64,
    pub region: Rect,
    pub destination: Rect,
}

impl ResizeRequest {
    fn same_gesture(&self, other: &Self) -> bool {
        self.epoch == other.epoch
            && self.frame == other.frame
            && self.target == other.target
            && self.layer == other.layer
            && self.region == other.region
    }
}

pub(crate) enum ResizePreviewTask {
    Start(ResizeRequest),
    Poll(JobRef),
    Cancel,
}

pub(crate) struct ResizePreviewState {
    pub desired: Option<ResizeRequest>,
    pub image: Option<(ResizeRequest, Preview)>,
    job: Option<(ResizeRequest, JobRef, bool)>,
    starting: bool,
    last_start: Instant,
}

impl Default for ResizePreviewState {
    fn default() -> Self {
        Self {
            desired: None,
            image: None,
            job: None,
            starting: false,
            last_start: Instant::now() - Duration::from_secs(1),
        }
    }
}

impl Controller {
    pub(crate) fn want_resize_preview(&mut self, desired: Option<ResizeRequest>) {
        if self.resize_preview.desired != desired {
            if self
                .resize_preview
                .desired
                .as_ref()
                .zip(desired.as_ref())
                .is_none_or(|(old, new)| !old.same_gesture(new))
            {
                self.resize_preview.image = None;
            }
            self.resize_preview.desired = desired;
        }
    }

    pub(crate) fn display_resize_preview(&self) -> Option<(&ResizeRequest, &Preview)> {
        let (request, preview) = self.resize_preview.image.as_ref()?;
        (self
            .resize_preview
            .desired
            .as_ref()
            .is_some_and(|desired| desired.same_gesture(request))
            && self.version().as_ref() == Some(&request.target)
            && self.layer == Some(request.layer)
            && self.frame_id() == Some(request.frame)
            && preview.frame == request.frame)
            .then_some((request, preview))
    }

    pub(crate) fn resize_to(&mut self, request: ResizeRequest) {
        self.want_resize_preview(None);
        if self.mutation_pending() || self.frame_id() != Some(request.frame) {
            self.message = "An edit is still pending".into();
            return;
        }
        self.submit(
            Action::ResizeTo {
                target: request.target,
                layer: request.layer,
                region: request.region,
                destination: request.destination,
            },
            TaskKind::StartPixelJob,
        );
    }

    pub(crate) fn tick_resize_preview(&mut self) {
        if self.resize_preview.desired.as_ref().is_some_and(|request| {
            self.version().as_ref() != Some(&request.target)
                || self.layer != Some(request.layer)
                || self.frame_id() != Some(request.frame)
        }) {
            self.want_resize_preview(None);
        }
        if let Some((key, job, cancelled)) = self.resize_preview.job.clone() {
            if !self.pending.iter().any(|task| matches!(task.kind, TaskKind::ResizePreview(ResizePreviewTask::Poll(existing)) if existing == job)) {
                self.send(TaskKind::ResizePreview(ResizePreviewTask::Poll(job)), GatewayOperation::PollState(job));
            }
            if !cancelled
                && self
                    .resize_preview
                    .desired
                    .as_ref()
                    .is_none_or(|desired| !desired.same_gesture(&key))
            {
                let before = self.pending.len();
                self.submit(
                    Action::Cancel { job },
                    TaskKind::ResizePreview(ResizePreviewTask::Cancel),
                );
                if self.pending.len() > before
                    && let Some(record) = &mut self.resize_preview.job
                {
                    record.2 = true;
                }
            }
        } else if !self.resize_preview.starting
            && !self.mutation_pending()
            && self.resize_preview.last_start.elapsed() >= Duration::from_millis(150)
            && self.pending.len() < 5
            && let Some(key) = self.resize_preview.desired.clone()
            && self
                .resize_preview
                .image
                .as_ref()
                .is_none_or(|(shown, _)| shown != &key)
        {
            let before = self.pending.len();
            self.submit(
                Action::PreviewResize {
                    target: key.target.clone(),
                    layer: key.layer,
                    region: key.region,
                    destination: key.destination,
                },
                TaskKind::ResizePreview(ResizePreviewTask::Start(key)),
            );
            self.resize_preview.starting = self.pending.len() > before;
            self.resize_preview.last_start = Instant::now();
        }
    }

    pub(crate) fn complete_resize_preview(
        &mut self,
        task: ResizePreviewTask,
        result: GatewayResult<GatewayResponse>,
    ) {
        match (task, result) {
            (ResizePreviewTask::Start(key), Ok(GatewayResponse::Reply(Reply::Job(job)))) => {
                self.resize_preview.starting = false;
                self.resize_preview.job = Some((key, job, false));
            }
            (ResizePreviewTask::Poll(job), Ok(GatewayResponse::JobState { status, settled })) => {
                if !settled {
                    return;
                }
                let Some((key, expected, _)) = self.resize_preview.job.take() else {
                    return;
                };
                if expected != job {
                    self.fatal = true;
                    self.message = "Unexpected resize preview job".into();
                    return;
                }
                match status {
                    JobStatus::Succeeded(JobOutput::ResizePreview(result)) => {
                        if self
                            .resize_preview
                            .desired
                            .as_ref()
                            .is_some_and(|desired| desired.same_gesture(&key))
                            && self.version().as_ref() == Some(&key.target)
                            && self.layer == Some(key.layer)
                            && result.preview.version == key.target
                            && result.layer == key.layer
                            && result.region == key.region
                            && result.destination == key.destination
                        {
                            self.resize_preview.image = Some((key, result.preview));
                        }
                    }
                    JobStatus::Cancelled => {}
                    JobStatus::Failed(error) => {
                        self.message = error.to_string();
                        self.want_resize_preview(None);
                    }
                    _ => {
                        self.fatal = true;
                        self.message = "Unexpected resize preview output".into();
                    }
                }
                self.submit(Action::Forget { job }, TaskKind::Forget);
            }
            (ResizePreviewTask::Cancel, Ok(GatewayResponse::Reply(Reply::Cancelled(_)))) => {}
            (ResizePreviewTask::Cancel, Err(error)) if error.code == "CANNOT_CANCEL" => {}
            (task, Err(error)) => {
                if matches!(task, ResizePreviewTask::Start(_)) {
                    self.resize_preview.starting = false;
                }
                if matches!(task, ResizePreviewTask::Poll(_)) {
                    self.resize_preview.job = None;
                }
                self.want_resize_preview(None);
                self.message = error.to_string();
                self.refresh = true;
                if matches!(error.code, "OWNER_UNAVAILABLE" | "OUTCOME_UNKNOWN") {
                    self.fatal = true;
                }
            }
            _ => {
                self.fatal = true;
                self.message = "Unexpected resize preview response".into();
            }
        }
    }
}
