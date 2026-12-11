use roko_core::{Document, Tag, Tags};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TagMetadata {
    last_tag_id: u64,
    tags: Vec<TagEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TagEntry {
    id: u64,
    name: String,
    start_frame: u64,
    end_frame: u64,
}

impl TagMetadata {
    pub(super) fn from_document(document: &Document) -> Self {
        Self {
            last_tag_id: document.last_tag_id(),
            tags: document
                .tags()
                .iter()
                .map(|tag| TagEntry {
                    id: tag.id,
                    name: tag.name.clone(),
                    start_frame: tag.start_frame,
                    end_frame: tag.end_frame,
                })
                .collect(),
        }
    }

    pub(super) fn into_tags(self) -> Tags {
        Tags {
            last_tag_id: self.last_tag_id,
            tags: self
                .tags
                .into_iter()
                .map(|tag| Tag {
                    id: tag.id,
                    name: tag.name,
                    start_frame: tag.start_frame,
                    end_frame: tag.end_frame,
                })
                .collect(),
        }
    }
}

pub(super) fn deserialize_tags<'de, D>(deserializer: D) -> Result<Option<TagMetadata>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    TagMetadata::deserialize(deserializer).map(Some)
}
