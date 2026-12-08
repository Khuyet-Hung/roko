use crate::{fault::Fault, output::Response, owner::Owner};
use roko_bridge::{BridgeClient, protocol::Operation};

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
            },
        }
    }
}
