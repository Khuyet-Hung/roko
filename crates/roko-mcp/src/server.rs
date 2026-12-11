use crate::{backend::Backend, fault::Fault, output, owner::Owner, schema::*};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        CallToolResult, Implementation, ListResourceTemplatesResult, ListResourcesResult,
        PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse,
        ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use roko_bridge::{BridgeClient, protocol::Operation};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
pub struct HeadlessServer {
    owner: Arc<Mutex<Backend>>,
    pub(crate) attached: bool,
    tool_router: ToolRouter<Self>,
}

impl HeadlessServer {
    pub fn new(root: impl AsRef<Path>) -> std::io::Result<Self> {
        Ok(Self {
            owner: Arc::new(Mutex::new(Backend::Headless(Box::new(Owner::new(
                root.as_ref(),
            )?)))),
            attached: false,
            tool_router: Self::tool_router(),
        })
    }

    pub fn connect(descriptor: impl AsRef<Path>) -> Result<Self, roko_bridge::BridgeError> {
        Ok(Self {
            owner: Arc::new(Mutex::new(Backend::Attached(BridgeClient::connect(
                descriptor,
            )?))),
            attached: true,
            tool_router: Self::tool_router(),
        })
    }

    pub(crate) async fn access(
        &self,
        operation: impl FnOnce(&mut Backend) -> Result<output::Response, Fault> + Send + 'static,
    ) -> Result<Result<output::Response, Fault>, ErrorData> {
        let owner = self.owner.clone();
        tokio::task::spawn_blocking(move || {
            let mut owner = owner
                .lock()
                .map_err(|_| Fault::new("OWNER_FAILED", "session owner lock is poisoned"))?;
            operation(&mut owner)
        })
        .await
        .map_err(|error| ErrorData::internal_error(error.to_string(), None))
    }

    async fn run(&self, operation: Operation) -> Result<CallToolResult, ErrorData> {
        Ok(
            match self
                .access(move |backend| backend.execute(operation))
                .await?
            {
                Ok(response) => output::into_mcp(response),
                Err(error) => CallToolResult::structured_error(error.json()),
            },
        )
    }
}

#[tool_router]
impl HeadlessServer {
    #[tool(
        description = "Read Roko mode, session identity, next mutation request ID and limits. Attached mode also returns client_id, required for mutations and scoped request IDs. IDs are decimal strings; frame/cel and animation tag editing are available in batch; no playback, rig or VFX tools."
    )]
    async fn roko_session(
        &self,
        Parameters(_): Parameters<EmptyInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(Operation::Session(EmptyInput {})).await
    }

    #[tool(
        description = "Read current document/layer/frame/palette metadata. Omit document to list all open documents. Read operations do not allocate mutation request IDs."
    )]
    async fn roko_document(
        &self,
        Parameters(input): Parameters<InspectInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(Operation::Document(input)).await
    }

    #[tool(
        description = "Batch supports create_tag/update_tag/delete_tag (stable IDs, named inclusive frame ranges) and create_frame/delete_frame/set_frame_duration/write_cel_pixels. Optional envelope frame_id scopes pixel edits; durations are integer milliseconds. Create, batch, fill, flip, rotate, resize, resize_to, preview_resize, copy/cut, paste, clear_clipboard, undo/redo or close. Rotate takes clockwise/counterclockwise, preserves top-left, swaps width/height, clears source and replaces destination RGBA; out-of-bounds fails. Resize takes width/height, preserves top-left, uses center-sampled nearest-neighbor without blending, clears source then replaces destination; zero/out-of-bounds fails. Resize_to takes a destination rectangle; preview_resize returns a speculative PNG without changing document state. Copy/cut only stage a snapshot; cut erases on successful paste. Paste requires clipboard_id and x/y. Cut validates source revision and consumes clipboard; copy can repeat. Clear_clipboard cancels the current ID. Jobs require polling to commit; cancel before poll to discard. Clipboard metadata is in roko_session. Use increasing request_id and attached client_id; retry exact envelopes. Mutations require current revision."
    )]
    async fn roko_edit(
        &self,
        Parameters(input): Parameters<EditInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(Operation::Edit(input)).await
    }

    #[tool(
        description = "Start a PNG preview job for an exact document version. Poll roko_job for metadata plus image/png image content; rendering runs on a session worker."
    )]
    async fn roko_preview(
        &self,
        Parameters(input): Parameters<PreviewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(Operation::Preview(input)).await
    }

    #[tool(
        description = "Start open/save .roko, export .png, or export_spritesheet jobs inside the configured root. Export_spritesheet writes all animation frames and tags into a new .spritesheet directory containing sheet.png and sheet.json; columns defaults to 0 (Auto), no frame_id scope. Existing destinations fail. Paths must be portable relative paths and parents must exist. Poll jobs to publish; cancel before poll to prevent publication."
    )]
    async fn roko_file(
        &self,
        Parameters(input): Parameters<FileInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(Operation::File(input)).await
    }

    #[tool(
        description = "Poll, cancel or forget a session job. Poll commits ready results and returns PNG image content for previews. Cancel and forget need fresh mutation request IDs; cancellation can finish before worker cleanup, reported by settled."
    )]
    async fn roko_job(
        &self,
        Parameters(input): Parameters<JobInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(Operation::Job(input)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for HeadlessServer {
    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(crate::resources::list(self.attached))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        Ok(crate::resources::templates(self.attached))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        crate::resources::read(self, request.uri).await
    }

    fn get_info(&self) -> ServerConfig {
        let capabilities = if self.attached {
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build()
        } else {
            ServerCapabilities::builder().enable_tools().build()
        };
        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new(if self.attached { "roko-attached" } else { "roko-headless" },env!("CARGO_PKG_VERSION")))
            .with_instructions("Start with roko_session and read its mode. Attached mutations require its client_id and per-client request IDs. Headless has no client_id. Attached resources provide an atomic snapshot/cursor and bounded changes; RESYNC_REQUIRED means read snapshot again. Read metadata before editing. Retry exact envelopes. Poll jobs for images/file commits. Only pixel raster editing is implemented.")
    }
}
