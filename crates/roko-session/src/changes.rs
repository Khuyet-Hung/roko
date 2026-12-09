use crate::{DocumentInfo, DocumentRef, GatewayError, GatewayResult};
use std::collections::VecDeque;

pub const MAX_CHANGES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Updated(DocumentInfo),
    Closed(DocumentRef),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeEntry {
    pub sequence: u64,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangePage {
    pub cursor: u64,
    pub entries: Vec<ChangeEntry>,
}

#[derive(Default)]
pub(crate) struct Changes {
    sequence: u64,
    entries: VecDeque<ChangeEntry>,
}

impl Changes {
    pub(crate) fn cursor(&self) -> u64 {
        self.sequence
    }

    pub(crate) fn ensure_capacity(&self) -> crate::Result<()> {
        self.ensure_capacity_for(1)
    }

    pub(crate) fn ensure_capacity_for(&self, count: u64) -> crate::Result<()> {
        self.sequence
            .checked_add(count)
            .map(|_| ())
            .ok_or(crate::Error::CounterExhausted)
    }

    pub(crate) fn push(&mut self, change: Change) {
        self.sequence = self
            .sequence
            .checked_add(1)
            .expect("event capacity checked before commit");
        if self.entries.len() == MAX_CHANGES {
            self.entries.pop_front();
        }
        self.entries.push_back(ChangeEntry {
            sequence: self.sequence,
            change,
        });
    }

    pub(crate) fn since(&self, cursor: u64) -> GatewayResult<ChangePage> {
        if cursor > self.sequence {
            return Err(GatewayError::new(
                "INVALID_CURSOR",
                "cursor is ahead of the owner",
            ));
        }
        if self
            .entries
            .front()
            .is_some_and(|entry| cursor < entry.sequence - 1)
        {
            return Err(GatewayError::new(
                "RESYNC_REQUIRED",
                "change cursor expired; read an atomic snapshot",
            ));
        }
        Ok(ChangePage {
            cursor: self.sequence,
            entries: self
                .entries
                .iter()
                .filter(|entry| entry.sequence > cursor)
                .cloned()
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_counter_exhaustion_is_detected_before_commit() {
        let changes = Changes {
            sequence: u64::MAX,
            entries: VecDeque::new(),
        };
        assert_eq!(
            changes.ensure_capacity(),
            Err(crate::Error::CounterExhausted)
        );
    }
}
