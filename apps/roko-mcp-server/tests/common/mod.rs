use base64::{Engine, engine::general_purpose::STANDARD};
pub mod host;
use rmcp::{
    ClientLifecycleMode, ClientServiceExt, RoleClient,
    model::{CallToolRequestParams, CallToolResult, ProtocolVersion},
    service::RunningService,
    transport::TokioChildProcess,
};
use serde_json::{Value, json};
use std::{io::Cursor, time::Duration};

pub struct Client {
    pub peer: RunningService<RoleClient, ()>,
    pub root: tempfile::TempDir,
    pub session: String,
    pub client_id: Option<String>,
    pub transcript: Vec<Value>,
    next: u64,
}

impl Client {
    pub async fn start() -> Self {
        Self::launch(None).await
    }

    pub async fn attach(descriptor: &std::path::Path) -> Self {
        Self::launch(Some(descriptor)).await
    }

    async fn launch(descriptor: Option<&std::path::Path>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_roko-mcp-server"));
        if let Some(descriptor) = descriptor {
            command.arg("--connect").arg(descriptor);
        } else {
            command.arg("--root").arg(root.path());
        }
        let transport = TokioChildProcess::new(command).unwrap();
        let peer = tokio::time::timeout(
            Duration::from_secs(20),
            ().serve_with_lifecycle(
                transport,
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![ProtocolVersion::V_2026_07_28],
                },
            ),
        )
        .await
        .unwrap()
        .unwrap();
        let mut client = Self {
            peer,
            root,
            session: String::new(),
            client_id: None,
            transcript: vec![],
            next: 0,
        };
        let session = client.ok("roko_session", json!({})).await;
        client.session = session["session_id"].as_str().unwrap().to_owned();
        client.client_id = session["client_id"].as_str().map(str::to_owned);
        client
    }

    pub fn mutation(&mut self, action: Value) -> Value {
        self.next += 1;
        self.with_client(
            json!({"session_id":self.session,"request_id":self.next.to_string(),"action":action}),
        )
    }

    pub fn preview(&mut self, target: Value) -> Value {
        self.next += 1;
        self.with_client(
            json!({"session_id":self.session,"request_id":self.next.to_string(),"target":target}),
        )
    }

    pub fn job_mutation(&mut self, op: &str, job: &Value) -> Value {
        self.next += 1;
        self.with_client(json!({"session_id":self.session,"action":{"op":op,"request_id":self.next.to_string(),"job_id":job["job_id"]}}))
    }

    fn with_client(&self, mut value: Value) -> Value {
        if let Some(client) = &self.client_id {
            value["client_id"] = client.clone().into();
        }
        value
    }

    pub async fn call(&mut self, name: &'static str, args: Value) -> CallToolResult {
        let params =
            CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone());
        let result = tokio::time::timeout(Duration::from_secs(20), self.peer.call_tool(params))
            .await
            .unwrap()
            .unwrap();
        self.transcript
            .push(json!({"tool":name,"arguments":args,"result":result.structured_content}));
        result
    }

    pub async fn ok(&mut self, name: &'static str, args: Value) -> Value {
        let result = self.call(name, args).await;
        assert_ne!(result.is_error, Some(true), "{result:?}");
        result.structured_content.unwrap()
    }

    pub async fn create(&mut self) -> Value {
        let args =
            self.mutation(json!({"op":"create","document_id":"sprite","width":32,"height":32}));
        self.ok("roko_edit", args).await["document"]["version"].clone()
    }

    pub async fn batch(&mut self, target: Value, commands: Value) -> Value {
        let args = self.mutation(json!({"op":"batch","target":target,"commands":commands}));
        self.ok("roko_edit", args).await["version"].clone()
    }

    pub async fn poll(&mut self, job: &Value) -> CallToolResult {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let result = self.call("roko_job",json!({"session_id":self.session,"action":{"op":"poll","job_id":job["job_id"]}})).await;
            if result.structured_content.as_ref().unwrap()["settled"] == true {
                return result;
            }
            assert!(tokio::time::Instant::now() < deadline, "job did not settle");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    pub async fn file(&mut self, action: Value) -> Value {
        let args = self.mutation(action);
        let job = self.ok("roko_file", args).await["job"].clone();
        self.poll(&job).await.structured_content.unwrap()
    }

    pub async fn inspect(&mut self) -> Value {
        self.ok("roko_document", json!({"session_id":self.session}))
            .await
    }

    pub async fn stop(self) {
        self.peer.cancel().await.unwrap();
    }
}

pub fn solid(layer: &str, x: u32, y: u32, width: u32, height: u32, color: [u8; 4]) -> Value {
    json!({"op":"write_pixels","layer_id":layer,"rect":{"x":x,"y":y,"width":width,"height":height},"pixels":{"encoding":"solid","rgba":color}})
}

pub fn image(result: &CallToolResult) -> Vec<u8> {
    let image = result
        .content
        .iter()
        .find_map(|content| content.as_image())
        .expect("MCP PNG image content");
    assert_eq!(image.mime_type, "image/png");
    STANDARD.decode(&image.data).unwrap()
}

pub fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    assert!(reader.info().srgb.is_some());
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    bytes.truncate(info.buffer_size());
    (info.width, info.height, bytes)
}
