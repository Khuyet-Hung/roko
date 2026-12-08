use crate::{Error, MAX_CACHE_BYTES, MAX_CACHED_REQUESTS, Reply, Request, Result};
use std::collections::VecDeque;

#[derive(Default)]
pub(crate) struct Cache {
    highest: u64,
    bytes: usize,
    entries: VecDeque<Entry>,
}

struct Entry {
    request: Request,
    reply: Result<Reply>,
    bytes: usize,
}

impl Cache {
    pub(crate) fn next_id(&self) -> Option<u64> {
        self.highest.checked_add(1)
    }

    pub(crate) fn find(&self, request: &Request) -> Result<Option<Result<Reply>>> {
        if request.id == 0 {
            return Err(Error::InvalidRequestId);
        }
        if let Some(entry) = self
            .entries
            .iter()
            .find(|entry| entry.request.id == request.id)
        {
            if &entry.request != request {
                return Err(Error::RequestConflict(request.id));
            }
            return Ok(Some(entry.reply.clone()));
        }
        if request.id <= self.highest {
            return Err(Error::RequestExpired(request.id));
        }
        Ok(None)
    }

    pub(crate) fn insert(&mut self, request: Request, reply: Result<Reply>, bytes: usize) {
        while self.entries.len() >= MAX_CACHED_REQUESTS || self.bytes + bytes > MAX_CACHE_BYTES {
            let entry = self
                .entries
                .pop_front()
                .expect("request fits the cache budget");
            self.bytes -= entry.bytes;
        }
        self.highest = request.id;
        self.bytes += bytes;
        self.entries.push_back(Entry {
            request,
            reply,
            bytes,
        });
    }
}
