use roko_session::{ClipboardInfo, Rect, TransferOperation, TransferResult};
use serde_json::{Value, json};

pub fn clipboard(info: Option<ClipboardInfo>) -> Value {
    info.map_or(Value::Null,|info|json!({"clipboard_id":info.id.to_string(),"width":info.width,"height":info.height,"byte_len":info.byte_len,"source":crate::output::version(&info.source),"source_frame_id":info.frame.to_string(),"source_layer_id":info.layer.to_string(),"source_region":rect(info.region),"cut":info.cut}))
}

fn rect(region: Rect) -> Value {
    json!({"x":region.x,"y":region.y,"width":region.width,"height":region.height})
}

pub(crate) fn result(result: TransferResult) -> Value {
    let mut value = json!({"version":crate::output::version(&result.version),"layer_id":result.layer.to_string(),"region":rect(result.region),"changed_pixels":result.changed_pixels});
    match result.operation {
        TransferOperation::Copied {
            cut,
            clipboard: info,
        } => {
            value["kind"] = json!(if cut { "cut" } else { "copied" });
            value["clipboard"] = clipboard(Some(info));
        }
        TransferOperation::Pasted {
            clipboard,
            cut,
            source,
            source_changed_pixels,
        } => {
            value["kind"] = json!("pasted");
            value["clipboard_id"] = json!(clipboard.to_string());
            value["cut"] = json!(cut);
            value["source_version"] = source.as_ref().map_or(Value::Null, crate::output::version);
            value["source_changed_pixels"] = json!(source_changed_pixels);
        }
    }
    value
}
