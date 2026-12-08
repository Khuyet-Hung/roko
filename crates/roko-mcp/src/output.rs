use base64::{Engine, engine::general_purpose::STANDARD};
use rmcp::model::{CallToolResult, ContentBlock};
pub(crate) use roko_bridge::output::*;

pub(crate) fn into_mcp(response: Response) -> CallToolResult {
    let mut result = CallToolResult::structured(response.json);
    if let Some(image) = response.image {
        result
            .content
            .push(ContentBlock::image(STANDARD.encode(&*image), "image/png"));
    }
    result
}
