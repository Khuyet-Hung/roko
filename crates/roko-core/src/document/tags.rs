use super::*;
use crate::history::Delta;

impl Document {
    pub fn tags(&self) -> &[crate::Tag] {
        &self.tags.tags
    }

    pub fn last_tag_id(&self) -> u64 {
        self.tags.last_tag_id
    }

    pub fn with_tags(mut self, tags: crate::Tags) -> Result<Self> {
        tags.validate(&self.frames.iter().map(|frame| frame.id).collect::<Vec<_>>())?;
        self.tags = tags;
        self.undo.clear();
        self.redo.clear();
        self.history_bytes = 0;
        Ok(self)
    }

    pub(super) fn change_tag(&mut self, command: Command) -> Delta {
        let previous = self.tags.tags.clone();
        self.tags
            .change(
                &command,
                &self.frames.iter().map(|frame| frame.id).collect::<Vec<_>>(),
            )
            .expect("validated tags");
        Delta::Tags { previous }
    }
}
