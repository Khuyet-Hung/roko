use crate::{fault::Fault, output::Response, owner::Owner, schema::*};
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
pub struct HeadlessServer {
    owner: Arc<Mutex<Owner>>,
    tool_router: ToolRouter<Self>,
}

impl HeadlessServer {
    pub fn new(root: impl AsRef<Path>) -> std::io::Result<Self> {
        Ok(Self {
            owner: Arc::new(Mutex::new(Owner::new(root.as_ref())?)),
            tool_router: Self::tool_router(),
        })
    }

    async fn run(
        &self,
        operation: impl FnOnce(&mut Owner) -> Result<Response, Fault> + Send + 'static,
    ) -> Result<CallToolResult, ErrorData> {
        let owner = self.owner.clone();
        tokio::task::spawn_blocking(move || {
            let response = {
                let mut owner = owner
                    .lock()
                    .map_err(|_| Fault::new("OWNER_FAILED", "session owner lock is poisoned"));
                match &mut owner {
                    Ok(owner) => operation(owner),
                    Err(error) => Err(Fault::new(error.code, error.message.clone())),
                }
            };
            match response {
                Ok(response) => response.into_mcp(),
                Err(error) => CallToolResult::structured_error(error.json()),
            }
        })
        .await
        .map_err(|error| ErrorData::internal_error(error.to_string(), None))
    }
}

#[tool_router]
impl HeadlessServer {
    #[tool(
        description = "Read Roko headless session identity, next mutation request ID and implemented limits. IDs are decimal strings; this server has no animation, rig or VFX tools."
    )]
    async fn roko_session(
        &self,
        Parameters(_): Parameters<EmptyInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(|owner| Ok(owner.session())).await
    }

    #[tool(
        description = "Read current document/layer metadata. Omit document to list all open documents. Read operations do not allocate mutation request IDs."
    )]
    async fn roko_document(
        &self,
        Parameters(input): Parameters<InspectInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |owner| owner.inspect(input)).await
    }

    #[tool(
        description = "Create a raster document, apply an atomic batch, undo, redo or close. Mutations need a nonzero increasing request_id; retry the exact request. Pixel writes use solid RGBA or base64 RGBA8. Use a fresh current target revision for new edits."
    )]
    async fn roko_edit(
        &self,
        Parameters(input): Parameters<EditInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |owner| owner.edit(input)).await
    }

    #[tool(
        description = "Start a PNG preview job for an exact document version. Poll roko_job for metadata plus image/png image content; rendering runs on a session worker."
    )]
    async fn roko_preview(
        &self,
        Parameters(input): Parameters<PreviewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |owner| owner.preview(input)).await
    }

    #[tool(
        description = "Start open/save .roko or export .png jobs inside the configured root. Paths must be portable relative paths and parents must exist. Poll jobs to publish files; cancel before poll to prevent publication."
    )]
    async fn roko_file(
        &self,
        Parameters(input): Parameters<FileInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |owner| owner.file(input)).await
    }

    #[tool(
        description = "Poll, cancel or forget a session job. Poll commits ready results and returns PNG image content for previews. Cancel and forget need fresh mutation request IDs; cancellation can finish before worker cleanup, reported by settled."
    )]
    async fn roko_job(
        &self,
        Parameters(input): Parameters<JobInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |owner| owner.job(input)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for HeadlessServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("roko-headless",env!("CARGO_PKG_VERSION")))
            .with_instructions("Start with roko_session. Read metadata before editing. Keep business request IDs ordered and reuse exact IDs on retry. Poll jobs to receive images and commit files. Only pixel raster editing is implemented.")
    }
}
