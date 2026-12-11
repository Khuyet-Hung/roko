use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmptyInput {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InspectInput {
    pub session_id: String,
    pub document: Option<DocumentInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocumentInput {
    pub session_id: Option<String>,
    pub document_id: String,
    pub generation: String,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub session_id: Option<String>,
    pub document_id: String,
    pub generation: String,
    pub revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mutation<T> {
    pub frame_id: Option<String>,
    #[schemars(
        description = "Required in attached mode: authenticated client_id from roko_session. Omit in headless mode."
    )]
    pub client_id: Option<String>,
    pub session_id: String,
    pub request_id: String,
    pub action: T,
}

pub type EditInput = Mutation<EditAction>;
pub type FileInput = Mutation<FileAction>;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum EditAction {
    ResizeTo {
        target: Target,
        layer_id: String,
        region: RectInput,
        destination: RectInput,
    },
    PreviewResize {
        target: Target,
        layer_id: String,
        region: RectInput,
        destination: RectInput,
    },
    Resize {
        target: Target,
        layer_id: String,
        region: RectInput,
        width: u32,
        height: u32,
    },
    Rotate {
        target: Target,
        layer_id: String,
        region: RectInput,
        direction: RotationDirectionInput,
    },
    Copy {
        target: Target,
        layer_id: String,
        region: RectInput,
    },
    Cut {
        target: Target,
        layer_id: String,
        region: RectInput,
    },
    Paste {
        target: Target,
        layer_id: String,
        x: u32,
        y: u32,
        clipboard_id: String,
    },
    ClearClipboard {
        clipboard_id: String,
    },
    Flip {
        target: Target,
        layer_id: String,
        region: RectInput,
        axis: FlipAxisInput,
    },
    Fill {
        target: Target,
        layer_id: String,
        x: u32,
        y: u32,
        rgba: [u8; 4],
        region: Option<RectInput>,
    },
    Create {
        document_id: String,
        width: u32,
        height: u32,
    },
    Batch {
        target: Target,
        commands: Vec<CommandInput>,
    },
    Undo {
        target: Target,
    },
    Redo {
        target: Target,
    },
    Close {
        target: Target,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum FileAction {
    ExportSpritesheet {
        target: Target,
        path: String,
        #[serde(default)]
        columns: u32,
    },
    Open {
        path: String,
    },
    Save {
        target: Target,
        path: String,
    },
    Export {
        target: Target,
        path: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewInput {
    pub frame_id: Option<String>,
    #[schemars(
        description = "Required in attached mode: authenticated client_id from roko_session. Omit in headless mode."
    )]
    pub client_id: Option<String>,
    pub session_id: String,
    pub request_id: String,
    pub target: Target,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobInput {
    #[schemars(
        description = "Required for cancel/forget in attached mode. Omit in headless mode; poll does not require it."
    )]
    pub client_id: Option<String>,
    pub session_id: String,
    pub action: JobAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum JobAction {
    Poll { job_id: String },
    Cancel { request_id: String, job_id: String },
    Forget { request_id: String, job_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommandInput {
    CreateTag {
        tag_id: String,
        name: String,
        start_frame_id: String,
        end_frame_id: String,
    },
    UpdateTag {
        tag_id: String,
        name: String,
        start_frame_id: String,
        end_frame_id: String,
    },
    DeleteTag {
        tag_id: String,
    },
    CreateFrame {
        frame_id: String,
        after_frame_id: String,
        source_frame_id: Option<String>,
        duration_ms: u32,
    },
    DeleteFrame {
        frame_id: String,
    },
    SetFrameDuration {
        frame_id: String,
        duration_ms: u32,
    },
    WriteCelPixels {
        frame_id: String,
        layer_id: String,
        rect: RectInput,
        pixels: PixelInput,
    },
    SetPalette {
        colors: Vec<[u8; 4]>,
    },
    CreateLayer {
        layer_id: String,
        name: String,
    },
    WritePixels {
        layer_id: String,
        rect: RectInput,
        pixels: PixelInput,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RectInput {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlipAxisInput {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RotationDirectionInput {
    Clockwise,
    Counterclockwise,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "encoding", rename_all = "snake_case", deny_unknown_fields)]
pub enum PixelInput {
    Solid { rgba: [u8; 4] },
    Base64 { data: String },
}
