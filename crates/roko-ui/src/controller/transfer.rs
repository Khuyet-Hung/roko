use super::{Controller, TaskKind};
use roko_session::{
    Action, ClipboardInfo, GatewayOperation, JobRef, TransferOperation, TransferResult, Version,
};

impl Controller {
    pub fn copy_region(&mut self, region: roko_session::Rect, cut: bool) {
        if self.mutation_pending() {
            return;
        }
        if let (Some(target), Some(layer)) = (self.version(), self.layer) {
            self.copy_pending = true;
            self.copy_cancelled = false;
            self.submit(
                Action::Copy {
                    target,
                    layer,
                    region,
                    cut,
                },
                TaskKind::StartCopy,
            );
        }
    }

    pub(crate) fn copy_started(&mut self, job: JobRef) {
        self.pixel_job = Some(job);
        if self.copy_cancelled {
            self.submit(Action::Cancel { job }, TaskKind::CancelPixelJob);
        } else {
            self.message = "Preparing copy/cut".into();
        }
    }

    pub fn cancel_clipboard_mode(&mut self) {
        self.copy_cancelled = true;
        if self.copy_pending || self.transfer_source.is_some() {
            self.cancel_pixel_job();
        }
        if let Some(info) = self.transfer_source.take() {
            self.submit(
                Action::ClearClipboard { clipboard: info.id },
                TaskKind::ClearClipboard,
            );
            self.clipboard = None;
        }
        self.paste_target_chosen = false;
    }

    pub fn paste(&mut self, x: u32, y: u32) {
        if self.mutation_pending() {
            return;
        }
        self.copy_cancelled = false;
        if let (Some(target), Some(layer)) = (self.version(), self.layer) {
            if let Some(info) = &self.transfer_source {
                self.submit(
                    Action::Paste {
                        target,
                        layer,
                        x,
                        y,
                        clipboard: info.id,
                    },
                    TaskKind::StartPaste,
                );
            } else {
                self.send(
                    TaskKind::PasteClipboard {
                        frame: self.frame_id().expect("active frame"),
                        target,
                        layer,
                        x,
                        y,
                    },
                    GatewayOperation::Clipboard,
                );
            }
        }
    }

    pub(crate) fn paste_clipboard(
        &mut self,
        target: Version,
        layer: u64,
        point: (u32, u32),
        frame: u64,
        clipboard: Option<ClipboardInfo>,
    ) {
        if self.copy_cancelled {
            return;
        }
        self.clipboard = clipboard.clone();
        if let Some(info) = clipboard {
            self.transfer_source = Some(info.clone());
            self.submit(
                Action::OnFrame {
                    frame,
                    action: Box::new(Action::Paste {
                        target,
                        layer,
                        x: point.0,
                        y: point.1,
                        clipboard: info.id,
                    }),
                },
                TaskKind::StartPaste,
            );
        } else {
            self.message = "The Roko clipboard is empty".into();
        }
    }

    pub(crate) fn finish_transfer(&mut self, result: TransferResult) {
        match result.operation {
            TransferOperation::Copied { cut, clipboard } => {
                self.copy_pending = false;
                if self.copy_cancelled {
                    self.submit(
                        Action::ClearClipboard {
                            clipboard: clipboard.id,
                        },
                        TaskKind::ClearClipboard,
                    );
                    return;
                }
                self.destination = [clipboard.region.x, clipboard.region.y];
                self.paste_target_chosen = false;
                self.transfer_source = Some(clipboard.clone());
                self.clipboard = Some(clipboard);
                self.message = if cut {
                    "Cut ready: click destination, then paste"
                } else {
                    "Copy ready: click destination, then paste"
                }
                .into();
            }
            TransferOperation::Pasted {
                cut,
                source,
                source_changed_pixels,
                ..
            } => {
                if source_changed_pixels > 0
                    && let Some(source) = source
                {
                    self.saved.retain(|saved| saved.document != source.document);
                }
                self.transfer_source = None;
                self.paste_target_chosen = false;
                if cut {
                    self.clipboard = None;
                }
                self.selection_clear_requested = true;
                self.finish_pixel_edit(result.version, result.changed_pixels, "Paste");
            }
        }
    }
}
