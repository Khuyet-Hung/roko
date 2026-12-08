use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmptyInput {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InspectInput {
    pub session_id: String,
    pub document: Option<DocumentInput>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocumentInput {
    pub session_id: Option<String>,
    pub document_id: String,
    pub generation: String,
    pub revision: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub session_id: Option<String>,
    pub document_id: String,
    pub generation: String,
    pub revision: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mutation<T> {
    pub session_id: String,
    pub request_id: String,
    pub action: T,
}

pub type EditInput = Mutation<EditAction>;
pub type FileInput = Mutation<FileAction>;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum EditAction {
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

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum FileAction {
    Open { path: String },
    Save { target: Target, path: String },
    Export { target: Target, path: String },
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewInput {
    pub session_id: String,
    pub request_id: String,
    pub target: Target,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobInput {
    pub session_id: String,
    pub action: JobAction,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum JobAction {
    Poll { job_id: String },
    Cancel { request_id: String, job_id: String },
    Forget { request_id: String, job_id: String },
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommandInput {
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

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RectInput {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "encoding", rename_all = "snake_case", deny_unknown_fields)]
pub enum PixelInput {
    Solid { rgba: [u8; 4] },
    Base64 { data: String },
}
