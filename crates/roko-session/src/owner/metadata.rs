use super::OpenDocument;
use crate::{DocumentInfo, DocumentRef, LayerInfo, SessionId, Version};

pub(super) fn document_info(session: SessionId, entry: &OpenDocument) -> DocumentInfo {
    let doc = &entry.document;
    DocumentInfo {
        last_tag_id: doc.last_tag_id(),
        tags: doc.tags().to_vec(),
        last_frame_id: doc.last_frame_id(),
        frames: doc
            .frames()
            .iter()
            .map(|frame| crate::FrameInfo {
                id: frame.id(),
                duration_ms: frame.duration_ms(),
            })
            .collect(),
        version: Version {
            document: DocumentRef {
                session,
                document_id: doc.id().to_owned(),
                generation: entry.generation,
            },
            revision: doc.revision(),
        },
        width: doc.width(),
        height: doc.height(),
        last_layer_id: doc.last_layer_id(),
        palette: doc.palette().to_vec(),
        layers: doc
            .layers()
            .iter()
            .map(|layer| LayerInfo {
                id: layer.id(),
                name: layer.name().to_owned(),
            })
            .collect(),
        can_undo: doc.can_undo(),
        can_redo: doc.can_redo(),
    }
}
