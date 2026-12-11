use crate::{
    Action, ClientId, ClientRequest, GatewayHandle, GatewayOperation, GatewayResponse, JobRef,
    JobStatus, Reply, SessionId,
};

pub(crate) struct Client {
    pub(crate) handle: GatewayHandle,
    pub(crate) session: SessionId,
    client: ClientId,
    next: u64,
}

impl Client {
    pub(crate) fn new(handle: GatewayHandle) -> Result<Self, String> {
        let GatewayResponse::Registered { session, client } =
            call(&handle, GatewayOperation::Register)?
        else {
            return Err("Unexpected recovery registration response".into());
        };
        Ok(Self {
            handle,
            session,
            client,
            next: 1,
        })
    }

    pub(crate) fn submit(&mut self, action: Action) -> Result<Reply, String> {
        let id = self.next;
        self.next = id.checked_add(1).ok_or("Recovery request ID exhausted")?;
        let request = ClientRequest {
            session: self.session,
            client: self.client,
            id,
            action,
        };
        let GatewayResponse::Reply(reply) = call(&self.handle, GatewayOperation::Submit(request))?
        else {
            return Err("Unexpected recovery action response".into());
        };
        Ok(reply)
    }

    pub(crate) fn poll(&self, job: JobRef) -> Result<(JobStatus, bool), String> {
        let GatewayResponse::JobState { status, settled } =
            call(&self.handle, GatewayOperation::PollState(job))?
        else {
            return Err("Unexpected recovery poll response".into());
        };
        Ok((status, settled))
    }
}

pub(crate) fn call(
    handle: &GatewayHandle,
    operation: GatewayOperation,
) -> Result<GatewayResponse, String> {
    handle
        .try_send(operation)
        .map_err(|error| error.to_string())?
        .receive()
        .map_err(|error| error.to_string())
}
