mod client;
mod store;
#[cfg(test)]
mod tests;

pub use store::{MAX_RECOVERY_BYTES, MAX_RECOVERY_FILES, RecoveryEntry};

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::{
    Action, GatewayHandle, GatewayOperation, GatewayResponse, JobOutput, JobRef, JobStatus, Reply,
    Version,
};
use client::{Client, call};

#[derive(Clone, Debug, Default)]
pub struct RecoveryStatus {
    pub entries: Vec<RecoveryEntry>,
    pub checkpoints: u64,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct RecoveryHandle(Arc<Mutex<RecoveryStatus>>);

impl RecoveryHandle {
    pub fn status(&self) -> RecoveryStatus {
        self.0.lock().expect("recovery status lock").clone()
    }
}

pub struct RecoveryService {
    handle: RecoveryHandle,
    stop: mpsc::Sender<()>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct Checkpointer {
    client: Client,
    root: PathBuf,
    directory: PathBuf,
    saved: BTreeMap<u64, (Version, Instant)>,
    interval: Duration,
    pending: Option<(JobRef, Version)>,
    status: RecoveryHandle,
}

impl RecoveryService {
    pub fn start(
        owner: GatewayHandle,
        root: impl AsRef<std::path::Path>,
        interval: Duration,
    ) -> std::io::Result<Self> {
        if interval.is_zero() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Recovery interval must be nonzero",
            ));
        }
        let root = root.as_ref().canonicalize()?.join(".roko-recovery");
        match std::fs::create_dir(&root) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error),
        }
        store::checked_directory(&root).map_err(std::io::Error::other)?;
        let handle = RecoveryHandle(Arc::new(Mutex::new(RecoveryStatus::default())));
        let status = handle.clone();
        let (stop, receiver) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("roko-recovery".into())
            .spawn(move || {
                let result = (|| -> Result<(), String> {
                    let client = Client::new(owner)?;
                    let directory = root.join(client.session.to_string());
                    std::fs::create_dir(&directory).map_err(|error| error.to_string())?;
                    let mut worker = Checkpointer {
                        client,
                        root,
                        directory,
                        saved: BTreeMap::new(),
                        interval,
                        pending: None,
                        status: status.clone(),
                    };
                    let mut next = Instant::now();
                    loop {
                        if Instant::now() >= next {
                            match worker.tick() {
                                Ok(()) => {
                                    status.0.lock().expect("recovery status lock").error = None
                                }
                                Err(error) => {
                                    status.0.lock().expect("recovery status lock").error =
                                        Some(error)
                                }
                            }
                            next = Instant::now()
                                + if worker.pending.is_some() {
                                    Duration::from_millis(50)
                                } else {
                                    interval
                                };
                        }
                        match receiver.recv_timeout(
                            next.saturating_duration_since(Instant::now())
                                .min(Duration::from_millis(100)),
                        ) {
                            Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                                return worker.shutdown();
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => (),
                        }
                    }
                })();
                if let Err(error) = result {
                    eprintln!("Recovery: {error}");
                    status.0.lock().expect("recovery status lock").error = Some(error);
                }
            })?;
        Ok(Self {
            handle,
            stop,
            thread: Some(thread),
        })
    }

    pub fn handle(&self) -> RecoveryHandle {
        self.handle.clone()
    }
}

impl Drop for RecoveryService {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if self
            .thread
            .take()
            .is_some_and(|thread| thread.join().is_err())
        {
            eprintln!("Recovery thread panicked");
        }
    }
}

impl Checkpointer {
    fn tick(&mut self) -> Result<(), String> {
        if let Some((job, version)) = self.pending.clone() {
            let (status, settled) = self.client.poll(job)?;
            if !settled {
                return Ok(());
            }
            self.client.submit(Action::Forget { job })?;
            self.pending = None;
            match status {
                JobStatus::Succeeded(JobOutput::Saved(artifact)) if artifact.version == version => {
                    self.saved
                        .insert(version.document.generation, (version, Instant::now()));
                    self.status
                        .0
                        .lock()
                        .expect("recovery status lock")
                        .checkpoints += 1;
                }
                JobStatus::Failed(error) => return Err(error.to_string()),
                other => return Err(format!("Unexpected recovery completion: {other:?}")),
            }
        }
        let entries = store::scan(&self.root)?;
        self.status.0.lock().expect("recovery status lock").entries = entries
            .iter()
            .filter(|entry| {
                entry
                    .path
                    .extension()
                    .is_some_and(|extension| extension == "roko")
            })
            .cloned()
            .collect();
        let GatewayResponse::Documents(documents) =
            call(&self.client.handle, GatewayOperation::Documents)?
        else {
            return Err("Unexpected recovery documents response".into());
        };
        self.saved.retain(|generation, _| {
            documents
                .iter()
                .any(|info| info.version.document.generation == *generation)
        });
        for document in documents {
            let version = &document.version;
            if self
                .saved
                .get(&version.document.generation)
                .is_some_and(|(saved, time)| saved == version || time.elapsed() < self.interval)
            {
                continue;
            }
            store::checked_directory(&self.directory)?;
            let path = self
                .directory
                .join(format!("{}.roko", version.document.generation));
            store::admit(&entries, &path, &document)?;
            let Reply::Job(job) = self.client.submit(Action::Save {
                target: version.clone(),
                path: format!(
                    ".roko-recovery/{}/{}.roko",
                    self.client.session, version.document.generation
                )
                .into(),
            })?
            else {
                return Err("Unexpected recovery save response".into());
            };
            self.pending = Some((job, version.clone()));
            break;
        }
        Ok(())
    }

    fn shutdown(&mut self) -> Result<(), String> {
        if let Some((job, _)) = self.pending.take() {
            self.client.submit(Action::Cancel { job })?;
            let deadline = Instant::now() + Duration::from_secs(5);
            while !self.client.poll(job)?.1 {
                if Instant::now() >= deadline {
                    return Err(
                        "Cancelled recovery worker has not settled; owner will clean up".into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            self.client.submit(Action::Forget { job })?;
        }
        Ok(())
    }
}
