use crate::{convert, server::HeadlessServer};
use rmcp::{
    ErrorData,
    model::{
        CacheScope, ListResourceTemplatesResult, ListResourcesResult, ReadResourceResponse,
        ReadResourceResult, Resource, ResourceContents, ResourceTemplate,
    },
};

const SNAPSHOT: &str = "roko://session/snapshot";
const CHANGES: &str = "roko://session/changes?cursor=";

pub(crate) fn list(attached: bool) -> ListResourcesResult {
    let resources = if attached {
        vec![Resource::new(SNAPSHOT,"session_snapshot")
        .with_description("Atomic document metadata and change cursor for this attached session. No pixel payloads.").with_mime_type("application/json")]
    } else {
        vec![]
    };
    ListResourcesResult::with_all_items(resources)
}

pub(crate) fn templates(attached: bool) -> ListResourceTemplatesResult {
    let templates = if attached {
        vec![ResourceTemplate::new("roko://session/changes{?cursor}","session_changes")
        .with_description("Read changes after a canonical decimal cursor. RESYNC_REQUIRED requires a fresh snapshot. No mutations or job commits.").with_mime_type("application/json")]
    } else {
        vec![]
    };
    ListResourceTemplatesResult::with_all_items(templates)
}

pub(crate) async fn read(
    server: &HeadlessServer,
    uri: String,
) -> Result<ReadResourceResponse, ErrorData> {
    if !server.attached {
        return Err(ErrorData::resource_not_found(
            "resource requires attached mode",
            None,
        ));
    }
    let cursor = if uri == SNAPSHOT {
        None
    } else if let Some(value) = uri.strip_prefix(CHANGES) {
        Some(convert::number(value).map_err(|error| {
            ErrorData::invalid_params("invalid change cursor", Some(error.json()))
        })?)
    } else {
        return Err(ErrorData::resource_not_found("unknown Roko resource", None));
    };
    let response = server
        .access(move |backend| backend.feed(cursor))
        .await?
        .map_err(|error| {
            ErrorData::invalid_params("Roko resource read failed", Some(error.json()))
        })?;
    let content =
        ResourceContents::text(response.json.to_string(), uri).with_mime_type("application/json");
    Ok(ReadResourceResult::new(vec![content])
        .with_ttl_ms(0)
        .with_cache_scope(CacheScope::Private)
        .into())
}
