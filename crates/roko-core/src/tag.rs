use crate::{Command, Error, Result};

pub const MAX_TAGS: usize = 64;
pub const MAX_TAG_NAME_BYTES: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub id: u64,
    pub name: String,
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags {
    pub last_tag_id: u64,
    pub tags: Vec<Tag>,
}

impl Tags {
    pub(crate) fn validate(&self, frames: &[u64]) -> Result<()> {
        if self.tags.len() > MAX_TAGS {
            return Err(Error::Limit);
        }
        for (index, tag) in self.tags.iter().enumerate() {
            if tag.id == 0
                || tag.id > self.last_tag_id
                || self.tags[..index].iter().any(|prior| prior.id == tag.id)
            {
                return Err(Error::InvalidTagId(tag.id));
            }
            crate::limits::validate_name(&tag.name, MAX_TAG_NAME_BYTES)?;
            if self.tags[..index]
                .iter()
                .any(|prior| prior.name == tag.name)
            {
                return Err(Error::DuplicateTagName);
            }
            let start = frames
                .iter()
                .position(|frame| *frame == tag.start_frame)
                .ok_or(Error::MissingFrame(tag.start_frame))?;
            let end = frames
                .iter()
                .position(|frame| *frame == tag.end_frame)
                .ok_or(Error::MissingFrame(tag.end_frame))?;
            if start > end {
                return Err(Error::InvalidTagRange);
            }
        }
        Ok(())
    }

    pub(crate) fn bytes(&self) -> usize {
        self.tags.iter().map(|tag| tag.name.len() + 32).sum()
    }

    pub(crate) fn change(&mut self, command: &Command, frames: &[u64]) -> Result<()> {
        match command {
            Command::CreateTag {
                id,
                name,
                start_frame,
                end_frame,
            } => {
                if *id <= self.last_tag_id {
                    return Err(Error::InvalidTagId(*id));
                }
                self.tags.push(Tag {
                    id: *id,
                    name: name.clone(),
                    start_frame: *start_frame,
                    end_frame: *end_frame,
                });
                self.last_tag_id = *id;
            }
            Command::UpdateTag {
                id,
                name,
                start_frame,
                end_frame,
            } => {
                let tag = self
                    .tags
                    .iter_mut()
                    .find(|tag| tag.id == *id)
                    .ok_or(Error::MissingTag(*id))?;
                *tag = Tag {
                    id: *id,
                    name: name.clone(),
                    start_frame: *start_frame,
                    end_frame: *end_frame,
                };
            }
            Command::DeleteTag { id } => {
                let index = self
                    .tags
                    .iter()
                    .position(|tag| tag.id == *id)
                    .ok_or(Error::MissingTag(*id))?;
                self.tags.remove(index);
            }
            _ => unreachable!(),
        }
        self.validate(frames)
    }
}
