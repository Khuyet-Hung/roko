use roko_session::{Action, Error, JobOutput, JobRef, JobStatus, Reply, Request, Result, Session};
use std::{thread, time::Duration};

pub(crate) struct Client {
    pub(crate) session: Session,
    next_request: u64,
}

impl Client {
    pub(crate) fn new() -> Self {
        Self {
            session: Session::new(),
            next_request: 0,
        }
    }

    pub(crate) fn request(&mut self, action: Action) -> Result<Reply> {
        self.next_request = self
            .next_request
            .checked_add(1)
            .ok_or(Error::CounterExhausted)?;
        self.session.execute(Request {
            session: self.session.id(),
            id: self.next_request,
            action,
        })
    }

    pub(crate) fn wait(&mut self, job: JobRef) -> Result<JobOutput> {
        loop {
            match self.session.poll_job(job)? {
                JobStatus::Succeeded(output) => return Ok(output),
                JobStatus::Failed(error) => return Err(error),
                JobStatus::Cancelled => return Err(Error::Cancelled),
                JobStatus::Queued | JobStatus::Running => thread::sleep(Duration::from_millis(2)),
            }
        }
    }
}
