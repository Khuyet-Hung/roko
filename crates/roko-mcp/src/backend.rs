use crate::{fault::Fault, output::Response, owner::Owner};
use roko_bridge::{
    BridgeClient,
    protocol::{ChangesInput, Operation, SnapshotInput},
};

pub(crate) enum Backend {
    Headless(Box<Owner>),
    Attached(BridgeClient),
}

impl Backend {
    pub(crate) fn execute(&mut self, operation: Operation) -> Result<Response, Fault> {
        match self {
            Self::Attached(client) => client.execute(operation),
            Self::Headless(owner) => match operation {
                Operation::Session(_) => Ok(owner.session()),
                Operation::Document(input) => owner.inspect(input),
                Operation::Edit(input) => owner.edit(input),
                Operation::Preview(input) => owner.preview(input),
                Operation::File(input) => owner.file(input),
                Operation::Job(input) => owner.job(input),
                Operation::Snapshot(_) | Operation::Changes(_) => Err(Fault::new(
                    "UNSUPPORTED_CAPABILITY",
                    "snapshot/change feed requires attached mode",
                )),
            },
        }
    }

    pub(crate) fn feed(&mut self, cursor: Option<u64>) -> Result<Response, Fault> {
        let Self::Attached(client) = self else {
            return Err(Fault::new(
                "UNSUPPORTED_CAPABILITY",
                "snapshot/change feed requires attached mode",
            ));
        };
        let session_id = client.session_id().to_owned();
        let operation = match cursor {
            Some(cursor) => Operation::Changes(ChangesInput {
                session_id,
                cursor: cursor.to_string(),
            }),
            None => Operation::Snapshot(SnapshotInput { session_id }),
        };
        client.execute(operation)
    }
}
