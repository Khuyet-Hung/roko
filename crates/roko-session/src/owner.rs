use crate::{
    Action, DocumentInfo, DocumentRef, Error, LayerInfo, MAX_DOCUMENTS, Reply, Request, Result,
    SessionId, Version,
};
use crate::{cache::Cache, jobs::JobRecord};
use roko_core::Document;
use std::{collections::BTreeMap, sync::atomic::Ordering};

pub(crate) struct OpenDocument {
    pub(crate) generation: u64,
    pub(crate) document: Document,
}

pub struct Session {
    pub(crate) id: SessionId,
    pub(crate) documents: BTreeMap<String, OpenDocument>,
    pub(crate) generation: u64,
    pub(crate) next_job: u64,
    pub(crate) jobs: BTreeMap<u64, JobRecord>,
    cache: Cache,
    pub(crate) clipboard: Option<crate::transfer::Clipboard>,
    pub(crate) next_clipboard: u64,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        Self {
            id: SessionId::new(),
            documents: BTreeMap::new(),
            generation: 0,
            next_job: 0,
            jobs: BTreeMap::new(),
            cache: Cache::default(),
            clipboard: None,
            next_clipboard: 0,
        }
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn execute(&mut self, request: Request) -> Result<Reply> {
        if let Some(reply) = self.replay(&request)? {
            return reply;
        }
        let bytes = request.retained_bytes()?;
        let reply = self.perform(&request.action);
        self.cache.insert(request, reply.clone(), bytes);
        reply
    }

    pub fn next_request_id(&self) -> Option<u64> {
        self.cache.next_id()
    }

    pub fn replay(&self, request: &Request) -> Result<Option<Result<Reply>>> {
        if request.session != self.id {
            return Err(Error::WrongSession);
        }
        self.cache.find(request)
    }

    pub fn describe(&self, target: &DocumentRef) -> Result<DocumentInfo> {
        let entry = self.resolve(target)?;
        Ok(document_info(self.id, entry))
    }

    pub fn documents(&self) -> Vec<DocumentInfo> {
        self.documents
            .values()
            .map(|entry| document_info(self.id, entry))
            .collect()
    }

    fn perform(&mut self, action: &Action) -> Result<Reply> {
        match action {
            Action::Create {
                document_id,
                width,
                height,
            } => {
                let document = Document::new(document_id.clone(), *width, *height)?;
                Ok(Reply::Document(self.adopt(document)?))
            }
            Action::Open { path } => self.launch_open(path).map(Reply::Job),
            Action::Copy {
                target,
                layer,
                region,
                cut,
            } => self
                .launch_copy(target, *layer, *region, *cut)
                .map(Reply::Job),
            Action::Paste {
                target,
                layer,
                x,
                y,
                clipboard,
            } => self
                .launch_paste(target, *layer, *x, *y, *clipboard)
                .map(Reply::Job),
            Action::ClearClipboard { clipboard } => {
                self.clear_clipboard(*clipboard)?;
                Ok(Reply::ClipboardCleared(*clipboard))
            }
            Action::ResizeTo {
                target,
                layer,
                region,
                destination,
            } => self
                .launch_resize_to(target, *layer, *region, *destination, false)
                .map(Reply::Job),
            Action::PreviewResize {
                target,
                layer,
                region,
                destination,
            } => self
                .launch_resize_to(target, *layer, *region, *destination, true)
                .map(Reply::Job),
            Action::Resize {
                target,
                layer,
                region,
                width,
                height,
            } => self
                .launch_resize(target, *layer, *region, *width, *height)
                .map(Reply::Job),
            Action::Rotate {
                target,
                layer,
                region,
                direction,
            } => self
                .launch_rotate(target, *layer, *region, *direction)
                .map(Reply::Job),
            Action::Flip {
                target,
                layer,
                region,
                axis,
            } => self
                .launch_flip(target, *layer, *region, *axis)
                .map(Reply::Job),
            Action::Edit { target, commands } => self
                .apply_commands(target, commands.clone())
                .map(Reply::Edited),
            Action::Fill {
                target,
                layer,
                x,
                y,
                rgba,
                region,
            } => self
                .launch_fill(target, *layer, *x, *y, *rgba, *region)
                .map(Reply::Job),
            Action::Undo { target } | Action::Redo { target } => {
                self.validate(target)?;
                let entry = self
                    .documents
                    .get_mut(&target.document.document_id)
                    .expect("validated document");
                let revision = if matches!(action, Action::Undo { .. }) {
                    entry.document.undo(target.revision)?
                } else {
                    entry.document.redo(target.revision)?
                };
                Ok(Reply::Edited(Version {
                    document: target.document.clone(),
                    revision,
                }))
            }
            Action::Close { target } => {
                self.validate(target)?;
                if self.jobs.values().any(|job| {
                    !job.status.is_terminal() && job.document.as_ref() == Some(&target.document)
                }) {
                    return Err(Error::DocumentBusy);
                }
                self.documents.remove(&target.document.document_id);
                Ok(Reply::Closed(target.document.clone()))
            }
            Action::Preview { target } => self.launch_preview(target).map(Reply::Job),
            Action::Save { target, path } => self.launch_file(target, path, false).map(Reply::Job),
            Action::Export { target, path } => self.launch_file(target, path, true).map(Reply::Job),
            Action::Cancel { job } => {
                self.cancel_job(*job)?;
                Ok(Reply::Cancelled(*job))
            }
            Action::Forget { job } => {
                self.forget_job(*job)?;
                Ok(Reply::Forgotten(*job))
            }
        }
    }

    pub(crate) fn apply_commands(
        &mut self,
        target: &Version,
        commands: Vec<crate::Command>,
    ) -> Result<Version> {
        self.validate(target)?;
        let entry = self
            .documents
            .get_mut(&target.document.document_id)
            .expect("validated document");
        let revision = entry.document.apply(target.revision, commands)?;
        Ok(Version {
            document: target.document.clone(),
            revision,
        })
    }

    pub(crate) fn resolve(&self, target: &DocumentRef) -> Result<&OpenDocument> {
        if target.session != self.id {
            return Err(Error::WrongSession);
        }
        let entry = self
            .documents
            .get(&target.document_id)
            .ok_or(Error::UnknownDocument)?;
        if entry.generation != target.generation {
            return Err(Error::StaleDocument);
        }
        Ok(entry)
    }

    pub(crate) fn validate(&self, target: &Version) -> Result<&OpenDocument> {
        let entry = self.resolve(&target.document)?;
        let current = entry.document.revision();
        if current != target.revision {
            return Err(roko_core::Error::StaleRevision {
                expected: target.revision,
                current,
            }
            .into());
        }
        Ok(entry)
    }

    pub(crate) fn snapshot(&self, target: &Version) -> Result<Document> {
        let doc = &self.validate(target)?.document;
        Ok(Document::from_parts(
            doc.id().to_owned(),
            doc.width(),
            doc.height(),
            doc.revision(),
            doc.last_layer_id(),
            doc.layers().to_vec(),
        )?)
    }

    pub(crate) fn ensure_document_capacity(&self) -> Result<()> {
        let reserved = self
            .jobs
            .values()
            .filter(|job| job.open && !job.status.is_terminal())
            .count();
        if self.documents.len() + reserved >= MAX_DOCUMENTS {
            return Err(Error::DocumentLimit);
        }
        Ok(())
    }

    pub(crate) fn adopt(&mut self, document: Document) -> Result<DocumentInfo> {
        if self.documents.contains_key(document.id()) {
            return Err(Error::DuplicateDocument);
        }
        self.ensure_document_capacity()?;
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(Error::CounterExhausted)?;
        let entry = OpenDocument {
            generation,
            document,
        };
        let info = document_info(self.id, &entry);
        self.documents.insert(entry.document.id().to_owned(), entry);
        self.generation = generation;
        Ok(info)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for job in self.jobs.values() {
            job.cancel.store(true, Ordering::Release);
        }
    }
}

fn document_info(session: SessionId, entry: &OpenDocument) -> DocumentInfo {
    let doc = &entry.document;
    DocumentInfo {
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
