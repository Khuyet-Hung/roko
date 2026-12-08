use roko_session::{
    Action, Command, DocumentInfo, JobOutput, JobRef, JobStatus, Rect, Reply, Request, Result,
    Session, Version,
};
use std::{
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Client {
    pub session: Session,
    next: u64,
}

impl Client {
    pub fn prepare(&mut self, action: Action) -> Request {
        self.next += 1;
        Request {
            session: self.session.id(),
            id: self.next,
            action,
        }
    }

    pub fn request(&mut self, action: Action) -> Result<Reply> {
        let request = self.prepare(action);
        self.session.execute(request)
    }

    pub fn create(&mut self, name: &str) -> DocumentInfo {
        let Reply::Document(info) = self
            .request(Action::Create {
                document_id: name.into(),
                width: 2,
                height: 1,
            })
            .unwrap()
        else {
            panic!("expected document")
        };
        info
    }

    pub fn painted(&mut self) -> Version {
        let document = self.create("doc");
        self.edit(
            document.version,
            vec![
                Command::CreateLayer {
                    id: 1,
                    name: "pixels".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 2,
                        height: 1,
                    },
                    rgba: vec![255, 0, 0, 255, 17, 29, 43, 0],
                },
            ],
        )
    }

    pub fn edit(&mut self, target: Version, commands: Vec<Command>) -> Version {
        let Reply::Edited(version) = self.request(Action::Edit { target, commands }).unwrap()
        else {
            panic!("expected revision")
        };
        version
    }

    pub fn start(&mut self, action: Action) -> JobRef {
        let Reply::Job(job) = self.request(action).unwrap() else {
            panic!("expected job")
        };
        job
    }

    pub fn wait(&mut self, job: JobRef) -> JobStatus {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let status = self.session.poll_job(job).unwrap();
            if self.session.job_is_settled(job).unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "job did not settle");
            thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn output(&mut self, job: JobRef) -> JobOutput {
        let JobStatus::Succeeded(output) = self.wait(job) else {
            panic!("job failed")
        };
        output
    }
}
