use crate::BridgeError as Fault;

pub use crate::transfer_output::clipboard;
use roko_session::{DocumentInfo, DocumentRef, JobOutput, JobRef, JobStatus, Reply, Version};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct Response {
    pub json: Value,
    pub image: Option<Arc<[u8]>>,
}

impl Response {
    pub fn json(json: Value) -> Self {
        Self { json, image: None }
    }
}

pub fn document_ref(reference: &DocumentRef) -> Value {
    json!({"session_id":reference.session.to_string(),"document_id":reference.document_id,"generation":reference.generation.to_string()})
}

pub fn version(version: &Version) -> Value {
    let mut value = document_ref(&version.document);
    value["revision"] = version.revision.to_string().into();
    value
}

pub fn info(info: &DocumentInfo) -> Value {
    json!({"version":version(&info.version),"width":info.width,"height":info.height,
        "last_layer_id":info.last_layer_id.to_string(),"can_undo":info.can_undo,"can_redo":info.can_redo,
        "layers":info.layers.iter().map(|layer|json!({"layer_id":layer.id.to_string(),"name":layer.name})).collect::<Vec<_>>()})
}

pub fn job_ref(job: JobRef) -> Value {
    json!({"session_id":job.session.to_string(),"job_id":job.id.to_string()})
}

pub fn reply(reply: Reply) -> Response {
    Response::json(match reply {
        Reply::Document(document) => json!({"ok":true,"document":info(&document)}),
        Reply::ClipboardCleared(id) => json!({"ok":true,"clipboard_cleared":id.to_string()}),
        Reply::Edited(target) => json!({"ok":true,"version":version(&target)}),
        Reply::Job(job) => json!({"ok":true,"job":job_ref(job)}),
        Reply::Closed(reference) => json!({"ok":true,"closed":document_ref(&reference)}),
        Reply::Cancelled(job) => json!({"ok":true,"cancelled":job_ref(job)}),
        Reply::Forgotten(job) => json!({"ok":true,"forgotten":job_ref(job)}),
    })
}

pub fn job(job: JobRef, status: JobStatus, settled: bool) -> Response {
    let mut response = Response::json(json!({"ok":true,"job":job_ref(job),"settled":settled}));
    let (state, output) = match status {
        JobStatus::Queued => ("queued", Value::Null),
        JobStatus::Running => ("running", Value::Null),
        JobStatus::Cancelled => ("cancelled", Value::Null),
        JobStatus::Failed(error) => ("failed", Fault::from(error).json()),
        JobStatus::Succeeded(output) => {
            let data = match output {
                JobOutput::ResizePreview(result) => {
                    response.image = Some(result.preview.png);
                    json!({"kind":"resize_preview","version":version(&result.preview.version),"layer_id":result.layer.to_string(),"region":{"x":result.region.x,"y":result.region.y,"width":result.region.width,"height":result.region.height},"destination":{"x":result.destination.x,"y":result.destination.y,"width":result.destination.width,"height":result.destination.height},"width":result.preview.width,"height":result.preview.height,"mime_type":"image/png"})
                }
                JobOutput::Filled {
                    version: target,
                    layer,
                    changed_pixels,
                } => {
                    json!({"kind":"filled","version":version(&target),"layer_id":layer.to_string(),"changed_pixels":changed_pixels})
                }
                JobOutput::Opened(document) => json!({"kind":"opened","document":info(&document)}),
                JobOutput::Transfer(result) => crate::transfer_output::result(result),
                JobOutput::Resized {
                    version: target,
                    layer,
                    region,
                    destination,
                    changed_pixels,
                } => {
                    json!({"kind":"resized","version":version(&target),"layer_id":layer.to_string(),"region":{"x":region.x,"y":region.y,"width":region.width,"height":region.height},"destination":{"x":destination.x,"y":destination.y,"width":destination.width,"height":destination.height},"changed_pixels":changed_pixels})
                }
                JobOutput::Rotated {
                    version: target,
                    layer,
                    region,
                    destination,
                    direction,
                    changed_pixels,
                } => {
                    json!({"kind":"rotated","version":version(&target),"layer_id":layer.to_string(),"region":{"x":region.x,"y":region.y,"width":region.width,"height":region.height},"destination":{"x":destination.x,"y":destination.y,"width":destination.width,"height":destination.height},"direction":match direction{roko_session::RotationDirection::Clockwise=>"clockwise",roko_session::RotationDirection::Counterclockwise=>"counterclockwise"},"changed_pixels":changed_pixels})
                }
                JobOutput::Flipped {
                    version: target,
                    layer,
                    region,
                    axis,
                    changed_pixels,
                } => {
                    json!({"kind":"flipped","version":version(&target),"layer_id":layer.to_string(),"region":{"x":region.x,"y":region.y,"width":region.width,"height":region.height},"axis":match axis{roko_session::FlipAxis::Horizontal=>"horizontal",roko_session::FlipAxis::Vertical=>"vertical"},"changed_pixels":changed_pixels})
                }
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
