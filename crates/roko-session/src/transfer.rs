use crate::{
    ClipboardInfo, Error, JobOutput, JobRef, Rect, Result, Session, TransferOperation,
    TransferResult, Version,
    transfer_worker::{TransferOutput, TransferTask},
    worker::Task,
};
use roko_tools::RasterBlock;
mod paste;

pub(crate) struct Clipboard {
    info: ClipboardInfo,
    block: RasterBlock,
}

impl Session {
    pub fn clipboard_info(&self) -> Option<ClipboardInfo> {
        self.clipboard
            .as_ref()
            .map(|clipboard| clipboard.info.clone())
    }

    pub(crate) fn clear_clipboard(&mut self, id: u64) -> Result<()> {
        let current = self.clipboard.as_ref().ok_or(Error::EmptyClipboard)?;
        if current.info.id != id {
            return Err(Error::StaleClipboard {
                requested: id,
                current: current.info.id,
            });
        }
        self.clipboard = None;
        Ok(())
    }

    pub(crate) fn launch_copy(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        cut: bool,
        frame: Option<u64>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, frame)?;
        self.launch(
            Task::Transfer(TransferTask::Copy {
                document,
                target: target.clone(),
                layer,
                region,
                cut,
            }),
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn finish_transfer(&mut self, output: TransferOutput) -> Result<JobOutput> {
        match output {
            TransferOutput::Copied {
                frame,
                target,
                layer,
                region,
                cut,
                block,
            } => {
                self.validate(&target)?;
                let id = self
                    .next_clipboard
                    .checked_add(1)
                    .ok_or(Error::CounterExhausted)?;
                let info = ClipboardInfo {
                    frame,
                    id,
                    width: block.width,
                    height: block.height,
                    byte_len: block.rgba.len(),
                    source: target.clone(),
                    layer,
                    region,
                    cut,
                };
                self.clipboard = Some(Clipboard {
                    info: info.clone(),
                    block,
                });
                self.next_clipboard = id;
                Ok(JobOutput::Transfer(TransferResult {
                    version: target,
                    layer,
                    region,
                    changed_pixels: 0,
                    operation: TransferOperation::Copied {
                        cut,
                        clipboard: info,
                    },
                }))
            }
            TransferOutput::Pasted(output) => self.finish_paste(output),
        }
    }
}
