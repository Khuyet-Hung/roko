use super::{Service, call, internal};
use crate::{
    BridgeError, convert,
    output::{self, Response},
};
use roko_session::{Change, GatewayOperation, GatewayResponse};
use serde_json::json;

impl Service {
    pub(super) fn snapshot(&self, session: &str) -> Result<Response, BridgeError> {
        self.check_session(session)?;
        let GatewayResponse::Snapshot { cursor, documents } =
            call(&self.owner, GatewayOperation::Snapshot)?
        else {
            return Err(internal());
        };
        Ok(Response::json(
            json!({"ok":true,"session_id":self.session.to_string(),"cursor":cursor.to_string(),
            "documents":documents.iter().map(output::info).collect::<Vec<_>>()}),
        ))
    }

    pub(super) fn changes(&self, session: &str, cursor: &str) -> Result<Response, BridgeError> {
        self.check_session(session)?;
        let cursor = convert::number(cursor)?;
        let GatewayResponse::Changes(page) = call(&self.owner, GatewayOperation::Changes(cursor))?
        else {
            return Err(internal());
        };
        let changes = page.entries.into_iter().map(|entry| match entry.change {
            Change::Updated(info) => json!({"sequence":entry.sequence.to_string(),"kind":"updated","document":output::info(&info)}),
            Change::Closed(reference) => json!({"sequence":entry.sequence.to_string(),"kind":"closed","document":output::document_ref(&reference)}),
        }).collect::<Vec<_>>();
        Ok(Response::json(
            json!({"ok":true,"session_id":self.session.to_string(),"cursor":page.cursor.to_string(),"changes":changes}),
        ))
    }
}
