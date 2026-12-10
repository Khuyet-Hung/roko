use crate::worker::{Output, Task};
use crate::{
    Artifact, DocumentInfo, DocumentRef, Error, JobRef, MAX_JOBS, MAX_WORKERS, Preview, Result,
    Session, Version,
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread::{self, JoinHandle},
};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobOutput {
    ResizePreview(crate::ResizePreview),
    Resized {
        version: Version,
        layer: u64,
        region: crate::Rect,
        destination: crate::Rect,
        changed_pixels: u32,
    },
    Rotated {
        version: Version,
        layer: u64,
        region: crate::Rect,
        destination: crate::Rect,
        direction: crate::RotationDirection,
        changed_pixels: u32,
    },
    Transfer(crate::TransferResult),
    Flipped {
        version: Version,
        layer: u64,
        region: crate::Rect,
        axis: crate::FlipAxis,
        changed_pixels: u32,
    },
    Filled {
        version: Version,
        layer: u64,
        changed_pixels: u32,
    },
    Opened(DocumentInfo),
    Preview(Preview),
    Saved(Artifact),
    Exported(Artifact),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    Succeeded(JobOutput),
    Failed(Error),
    Cancelled,
}

impl JobStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Succeeded(_) | Self::Failed(_) | Self::Cancelled)
    }
}

pub(crate) struct JobRecord {
    pub(crate) status: JobStatus,
    pub(crate) document: Option<DocumentRef>,
    pub(crate) open: bool,
    pub(crate) cancel: Arc<AtomicBool>,
    started: Arc<AtomicBool>,
    worker: JoinHandle<()>,
    receiver: Receiver<Result<Output>>,
    received: bool,
    event_slots: u64,
}

impl Session {
    pub(crate) fn job_event_slots(&self, job: JobRef) -> Result<u64> {
        self.check_job_session(job)?;
        self.jobs
            .get(&job.id)
            .map(|record| record.event_slots)
            .ok_or(Error::UnknownJob)
    }
    pub fn job_status(&self, job: JobRef) -> Result<JobStatus> {
        self.check_job_session(job)?;
        Ok(self
            .jobs
            .get(&job.id)
            .ok_or(Error::UnknownJob)?
            .status
            .clone())
    }
    pub fn job_is_settled(&self, job: JobRef) -> Result<bool> {
        self.check_job_session(job)?;
        let record = self.jobs.get(&job.id).ok_or(Error::UnknownJob)?;
        Ok(record.status.is_terminal() && record.worker.is_finished() && record.received)
    }

    pub fn poll_job(&mut self, job: JobRef) -> Result<JobStatus> {
        self.check_job_session(job)?;
        let mut record = self.jobs.remove(&job.id).ok_or(Error::UnknownJob)?;
        if !record.status.is_terminal() {
            record.status = match record.receiver.try_recv() {
                Ok(output) => {
                    record.received = true;
                    match output.and_then(|output| self.finish_output(output)) {
                        Ok(output) => JobStatus::Succeeded(output),
                        Err(error) => JobStatus::Failed(error),
                    }
                }
                Err(TryRecvError::Empty) => {
                    if record.started.load(Ordering::Acquire) {
                        JobStatus::Running
                    } else {
                        JobStatus::Queued
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    record.received = true;
                    JobStatus::Failed(Error::WorkerStopped)
                }
            };
        } else if matches!(record.status, JobStatus::Cancelled) {
            match record.receiver.try_recv() {
                Ok(discarded) => {
                    record.received = true;
                    drop(discarded);
                }
                Err(TryRecvError::Empty) => (),
                Err(TryRecvError::Disconnected) => record.received = true,
            }
        }
        let status = record.status.clone();
        self.jobs.insert(job.id, record);
        Ok(status)
    }

    pub fn poll_jobs(&mut self) -> Vec<(JobRef, JobStatus)> {
        let ids: Vec<_> = self.jobs.keys().copied().collect();
        ids.into_iter()
            .map(|id| {
                let job = JobRef {
                    session: self.id,
                    id,
                };
                let status = self.poll_job(job).expect("job selected from this session");
                (job, status)
            })
            .collect()
    }

    pub(crate) fn cancel_job(&mut self, job: JobRef) -> Result<()> {
        self.check_job_session(job)?;
        let record = self.jobs.get_mut(&job.id).ok_or(Error::UnknownJob)?;
        if record.status.is_terminal() {
            return Err(Error::CannotCancel);
        }
        record.cancel.store(true, Ordering::Release);
        record.status = JobStatus::Cancelled;
        Ok(())
    }

    pub(crate) fn forget_job(&mut self, job: JobRef) -> Result<()> {
        self.check_job_session(job)?;
        let record = self.jobs.get(&job.id).ok_or(Error::UnknownJob)?;
        if !record.status.is_terminal() || !record.worker.is_finished() {
            return Err(Error::JobBusy);
        }
        self.jobs.remove(&job.id);
        Ok(())
    }

    pub(crate) fn launch_open(&mut self, path: &Path) -> Result<JobRef> {
        self.ensure_document_capacity()?;
        self.ensure_job_capacity()?;
        let path = std::path::absolute(path).map_err(|error| Error::Io(error.to_string()))?;
        self.launch(Task::Open(path), None, true)
    }

    pub(crate) fn launch_preview(&mut self, target: &Version) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target)?;
        self.launch(
            Task::Preview {
                document,
                version: target.clone(),
            },
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn launch_file(
        &mut self,
        target: &Version,
        path: &Path,
        png: bool,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target)?;
        let path = std::path::absolute(path).map_err(|error| Error::Io(error.to_string()))?;
        self.launch(
            Task::File {
                document,
                version: target.clone(),
                path,
                png,
            },
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn launch(
        &mut self,
        task: Task,
        document: Option<DocumentRef>,
        open: bool,
    ) -> Result<JobRef> {
        let id = self
            .next_job
            .checked_add(1)
            .ok_or(Error::CounterExhausted)?;
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(false));
        let event_slots = task.event_slots();
        let worker_cancel = cancel.clone();
        let worker_started = started.clone();
        let worker = thread::Builder::new()
            .name(format!("roko-job-{id}"))
            .spawn(move || {
                worker_started.store(true, Ordering::Release);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    task.run(&worker_cancel)
                }))
                .unwrap_or(Err(Error::WorkerPanicked));
                match sender.send(result) {
                    Ok(()) => (),
                    Err(undelivered) => drop(undelivered.0),
                }
            })
            .map_err(|error| Error::Io(error.to_string()))?;
        self.jobs.insert(
            id,
            JobRecord {
                status: JobStatus::Queued,
                document,
                open,
                cancel,
                started,
                worker,
                receiver,
                received: false,
                event_slots,
            },
        );
        self.next_job = id;
        Ok(JobRef {
            session: self.id,
            id,
        })
    }

    pub(crate) fn ensure_job_capacity(&self) -> Result<()> {
        let active = self
            .jobs
            .values()
            .filter(|job| !job.status.is_terminal() || !job.worker.is_finished())
            .count();
        if self.jobs.len() >= MAX_JOBS || active >= MAX_WORKERS {
            return Err(Error::JobLimit);
        }
        Ok(())
    }

    fn check_job_session(&self, job: JobRef) -> Result<()> {
        if job.session != self.id {
            return Err(Error::WrongSession);
        }
        Ok(())
    }

    fn finish_output(&mut self, output: Output) -> Result<JobOutput> {
        match output {
            Output::ResizePreview(preview) => {
                self.validate(&preview.preview.version)?;
                Ok(JobOutput::ResizePreview(preview))
            }
            Output::Resized {
                target,
                layer,
                region,
                plan,
            } => self.finish_resize(target, layer, region, plan),
            Output::Rotated {
                target,
                layer,
                region,
                direction,
                plan,
            } => self.finish_rotate(target, layer, region, direction, plan),
            Output::Transfer(output) => self.finish_transfer(output),
            Output::Flipped {
                target,
                layer,
                region,
                axis,
                plan,
            } => self.finish_flip(target, layer, region, axis, plan),
            Output::Filled {
                target,
                layer,
                plan,
            } => self.finish_fill(target, layer, plan),
            Output::Opened(document) => self.adopt(document).map(JobOutput::Opened),
            Output::Preview(preview) => Ok(JobOutput::Preview(preview)),
            Output::File {
                prepared,
                artifact,
                png,
            } => {
                prepared.commit()?;
                Ok(if png {
                    JobOutput::Exported(artifact)
                } else {
                    JobOutput::Saved(artifact)
                })
            }
        }
    }
}
