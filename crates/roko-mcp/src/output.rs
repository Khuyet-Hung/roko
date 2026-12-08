use crate::fault::Fault;
use base64::{Engine, engine::general_purpose::STANDARD};
use rmcp::model::{CallToolResult, ContentBlock};
use roko_session::{DocumentInfo, DocumentRef, JobOutput, JobRef, JobStatus, Reply, Version};
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) struct Response {
    pub(crate) json: Value,
    pub(crate) image: Option<Arc<[u8]>>,
}

impl Response {
    pub(crate) fn json(json: Value) -> Self {
        Self { json, image: None }
    }

    pub(crate) fn into_mcp(self) -> CallToolResult {
        let mut result = CallToolResult::structured(self.json);
        if let Some(image) = self.image {
            result
                .content
                .push(ContentBlock::image(STANDARD.encode(&*image), "image/png"));
        }
        result
    }
}

pub(crate) fn document_ref(reference: &DocumentRef) -> Value {
    json!({"session_id":reference.session.to_string(),"document_id":reference.document_id,"generation":reference.generation.to_string()})
}

pub(crate) fn version(version: &Version) -> Value {
    let mut value = document_ref(&version.document);
    value["revision"] = version.revision.to_string().into();
    value
}

pub(crate) fn info(info: &DocumentInfo) -> Value {
    json!({"version":version(&info.version),"width":info.width,"height":info.height,
        "last_layer_id":info.last_layer_id.to_string(),"can_undo":info.can_undo,"can_redo":info.can_redo,
        "layers":info.layers.iter().map(|layer|json!({"layer_id":layer.id.to_string(),"name":layer.name})).collect::<Vec<_>>()})
}

pub(crate) fn job_ref(job: JobRef) -> Value {
    json!({"session_id":job.session.to_string(),"job_id":job.id.to_string()})
}

pub(crate) fn reply(reply: Reply) -> Response {
    Response::json(match reply {
        Reply::Document(document) => json!({"ok":true,"document":info(&document)}),
        Reply::Edited(target) => json!({"ok":true,"version":version(&target)}),
        Reply::Job(job) => json!({"ok":true,"job":job_ref(job)}),
        Reply::Closed(reference) => json!({"ok":true,"closed":document_ref(&reference)}),
        Reply::Cancelled(job) => json!({"ok":true,"cancelled":job_ref(job)}),
        Reply::Forgotten(job) => json!({"ok":true,"forgotten":job_ref(job)}),
    })
}

pub(crate) fn job(job: JobRef, status: JobStatus, settled: bool) -> Response {
    let mut response = Response::json(json!({"ok":true,"job":job_ref(job),"settled":settled}));
    let (state, output) = match status {
        JobStatus::Queued => ("queued", Value::Null),
        JobStatus::Running => ("running", Value::Null),
        JobStatus::Cancelled => ("cancelled", Value::Null),
        JobStatus::Failed(error) => ("failed", Fault::from(error).json()),
        JobStatus::Succeeded(output) => {
            let data = match output {
                JobOutput::Opened(document) => json!({"kind":"opened","document":info(&document)}),
                JobOutput::Preview(preview) => {
                    response.image = Some(preview.png);
                    json!({"kind":"preview","version":version(&preview.version),"width":preview.width,"height":preview.height,"scale":1,"mime_type":"image/png"})
                }
                JobOutput::Saved(artifact) | JobOutput::Exported(artifact) => {
                    json!({"kind":"artifact","version":version(&artifact.version),"path":artifact.path})
                }
            };
            ("succeeded", data)
        }
    };
    response.json["status"] = state.into();
    response.json["output"] = output;
    response
}
