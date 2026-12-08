use crate::{
    BridgeError,
    endpoint::{Descriptor, Endpoint, secret, secret_eq},
    frame,
    protocol::*,
    service::{Service, call},
};
use roko_session::{ClientId, GatewayHandle, GatewayOperation, GatewayResponse, SessionId};
use std::{
    io,
    net::{Shutdown, TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

struct Registration {
    client: ClientId,
    secret: String,
}

struct State {
    stopped: Arc<AtomicBool>,
    owner: GatewayHandle,
    descriptor: Descriptor,
    clients: Mutex<Vec<Registration>>,
}

pub struct BridgeHost {
    endpoint: Endpoint,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl BridgeHost {
    pub fn start(owner: GatewayHandle, asset_root: &Path) -> Result<Self, BridgeError> {
        let GatewayResponse::SessionId(session) = call(&owner, GatewayOperation::SessionId)? else {
            return Err(BridgeError::new(
                "OWNER_FAILED",
                "unexpected session response",
            ));
        };
        let listener =
            TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).map_err(frame::io_error)?;
        listener.set_nonblocking(true).map_err(frame::io_error)?;
        let descriptor = Descriptor {
            version: PROTOCOL_VERSION,
            address: listener.local_addr().map_err(frame::io_error)?,
            session_id: session.to_string(),
            token: secret()?,
        };
        let endpoint = Endpoint::create(&descriptor)?;
        if endpoint
            .path()
            .canonicalize()
            .map_err(frame::io_error)?
            .starts_with(asset_root.canonicalize().map_err(frame::io_error)?)
        {
            return Err(BridgeError::new(
                "PATH_DENIED",
                "runtime endpoint must be outside the asset root",
            ));
        }
        let stopped = Arc::new(AtomicBool::new(false));
        let state = Arc::new(State {
            stopped: stopped.clone(),
            owner,
            descriptor,
            clients: Mutex::new(Vec::new()),
        });
        let stop = stopped.clone();
        let thread = thread::Builder::new()
            .name("roko-bridge-listener".into())
            .spawn(move || listen(listener, state, stop))
            .map_err(frame::io_error)?;
        Ok(Self {
            endpoint,
            stopped,
            thread: Some(thread),
        })
    }

    pub fn descriptor_path(&self) -> &Path {
        self.endpoint.path()
    }
}

impl Drop for BridgeHost {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn listen(listener: TcpListener, state: Arc<State>, stopped: Arc<AtomicBool>) {
    let mut workers: Vec<(JoinHandle<()>, TcpStream)> = Vec::new();
    while !stopped.load(Ordering::Acquire) {
        let mut index = 0;
        while index < workers.len() {
            if workers[index].0.is_finished() {
                let (worker, _) = workers.swap_remove(index);
                if worker.join().is_err() {
                    eprintln!("bridge connection worker failed");
                }
            } else {
                index += 1;
            }
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                if configure(&stream, 5).is_err() {
                    continue;
                }
                if workers.len() >= MAX_CONNECTIONS {
                    let _ = frame::write_json(
                        &mut stream,
                        &HandshakeResponse::Denied {
                            error: BridgeError::new("BUSY", "connection limit reached"),
                        },
                    );
                    continue;
                }
                let Ok(shutdown) = stream.try_clone() else {
                    continue;
                };
                let state = state.clone();
                match thread::Builder::new()
                    .name("roko-bridge-connection".into())
                    .spawn(move || {
                        if let Err(error) = connection(&mut stream, &state)
                            && error.code != "IO_ERROR"
                        {
                            eprintln!("bridge connection rejected: {error}");
                        }
                    }) {
                    Ok(worker) => workers.push((worker, shutdown)),
                    Err(error) => eprintln!("bridge connection could not start: {error}"),
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10))
            }
            Err(error) => {
                eprintln!("bridge listener failed: {error}");
                break;
            }
        }
    }
    for (_, stream) in &workers {
        let _ = stream.shutdown(Shutdown::Both);
    }
    for (worker, _) in workers {
        if worker.join().is_err() {
            eprintln!("bridge connection worker failed");
        }
    }
}

fn configure(stream: &TcpStream, seconds: u64) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(seconds)))?;
    stream.set_write_timeout(Some(Duration::from_secs(seconds)))
}

fn connection(stream: &mut TcpStream, state: &State) -> Result<(), BridgeError> {
    let hello: Hello = frame::read_owner_json(stream, 4096, 5, &state.stopped)?;
    let service = match authenticate(state, hello) {
        Ok((service, welcome)) => {
            frame::write_owner_json(stream, &HandshakeResponse::Welcome(welcome), &state.stopped)?;
            service
        }
        Err(error) => {
            frame::write_owner_json(stream, &HandshakeResponse::Denied { error }, &state.stopped)?;
            return Ok(());
        }
    };
    configure(stream, 30).map_err(frame::io_error)?;
    loop {
        let request: WireRequest =
            frame::read_owner_json(stream, MAX_FRAME_BYTES - 1, 30, &state.stopped)?;
        if crate::convert::number(&request.correlation_id)? == 0 {
            return Err(BridgeError::new(
                "INVALID_ID",
                "correlation ID must be nonzero",
            ));
        }
        let response = service.execute(request.operation);
        let (result, error, image) = match response {
            Ok(response) => (response.json, None, response.image),
            Err(error) => (serde_json::Value::Null, Some(error), None),
        };
        let image_bytes = image.as_ref().map_or(0, |image| image.len());
        if image_bytes > MAX_PNG_BYTES {
            return Err(BridgeError::new("PAYLOAD_LIMIT", "preview too large"));
        }
        frame::write_owner_json(
            stream,
            &WireResponse {
                correlation_id: request.correlation_id,
                result,
                error,
                image_bytes,
            },
            &state.stopped,
        )?;
        if let Some(image) = image {
            frame::write_owner_png(stream, &image, &state.stopped)?;
        }
    }
}

fn authenticate(state: &State, hello: Hello) -> Result<(Service, Welcome), BridgeError> {
    if hello.version != PROTOCOL_VERSION {
        return Err(BridgeError::new(
            "PROTOCOL_MISMATCH",
            "unsupported bridge version",
        ));
    }
    if !secret_eq(&state.descriptor.token, &hello.token) {
        return Err(BridgeError::new(
            "AUTH_FAILED",
            "invalid endpoint credential",
        ));
    }
    if hello.session_id != state.descriptor.session_id {
        return Err(BridgeError::new(
            "SESSION_CHANGED",
            "session identity changed",
        ));
    }
    let mut clients = state
        .clients
        .lock()
        .map_err(|_| BridgeError::new("OWNER_FAILED", "registration state failed"))?;
    let (client, resume) = if let Some(resume) = hello.resume {
        let registration = clients
            .iter()
            .find(|entry| {
                entry.client.to_string() == resume.client_id
                    && secret_eq(&entry.secret, &resume.secret)
            })
            .ok_or_else(|| BridgeError::new("AUTH_FAILED", "invalid resume credential"))?;
        (registration.client, resume)
    } else {
        let credential = secret()?;
        let GatewayResponse::Registered { client, .. } =
            call(&state.owner, GatewayOperation::Register)?
        else {
            return Err(BridgeError::new(
                "OWNER_FAILED",
                "unexpected registration response",
            ));
        };
        let resume = Resume {
            client_id: client.to_string(),
            secret: credential.clone(),
        };
        clients.push(Registration {
            client,
            secret: credential,
        });
        (client, resume)
    };
    let session: SessionId = state.descriptor.session_id.parse()?;
    let service = Service {
        owner: state.owner.clone(),
        session,
        client,
    };
    Ok((
        service,
        Welcome {
            version: PROTOCOL_VERSION,
            session_id: session.to_string(),
            resume,
        },
    ))
}
