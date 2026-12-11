use super::*;
use crate::{
    Command,
    transfer_worker::{CutSnapshot, PasteOutput},
};

impl Session {
    pub(crate) fn launch_paste(
        &mut self,
        target: &Version,
        layer: u64,
        x: u32,
        y: u32,
        clipboard: u64,
        frame: Option<u64>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, frame)?;
        let current = self.clipboard.as_ref().ok_or(Error::EmptyClipboard)?;
        if clipboard != current.info.id {
            return Err(Error::StaleClipboard {
                requested: clipboard,
                current: current.info.id,
            });
        }
        let block = current.block.clone();
        let info = current.info.clone();
        let cut = if info.cut {
            Some(Box::new(CutSnapshot {
                document: self.snapshot(&info.source, Some(info.frame))?,
                info,
            }))
        } else {
            None
        };
        self.launch(
            Task::Transfer(TransferTask::Paste {
                document,
                target: target.clone(),
                layer,
                x,
                y,
                clipboard,
                block,
                cut,
            }),
            Some(target.document.clone()),
            false,
        )
    }

    fn preflight_transfer(&self, target: &Version, commands: &[Command]) -> Result<()> {
        let entry = self.validate(target)?;
        if !commands.is_empty() {
            entry.document.validate_batch(target.revision, commands)?;
        }
        Ok(())
    }

    fn commit_preflighted(&mut self, target: Version, commands: Vec<Command>) -> Version {
        if commands.is_empty() {
            target
        } else {
            self.apply_commands(&target, commands)
                .expect("preflighted owner document is unchanged")
        }
    }

    pub(super) fn finish_paste(&mut self, output: PasteOutput) -> Result<JobOutput> {
        let PasteOutput {
            target,
            layer,
            region,
            clipboard,
            cut,
            commands,
            changed_pixels,
            source_plan,
        } = output;
        if let Some(info) = &cut {
            let current = self.clipboard.as_ref().ok_or(Error::EmptyClipboard)?;
            if current.info.id != clipboard {
                return Err(Error::StaleClipboard {
                    requested: clipboard,
                    current: current.info.id,
                });
            }
            self.validate(&info.source)?;
        }
        self.preflight_transfer(&target, &commands)?;
        let mut source_version = None;
        let mut source_changed_pixels = 0;
        let mut source_commands = Vec::new();
        if let Some(plan) = source_plan {
            let source = &cut.as_ref().expect("cross document cut").source;
            source_changed_pixels = plan.changed_pixels;
            source_commands = plan.command.into_iter().collect();
            self.preflight_transfer(source, &source_commands)?;
        }
        if let Some(info) = &cut
            && info.source.document != target.document
        {
            source_version = Some(self.commit_preflighted(info.source.clone(), source_commands));
        }
        let version = self.commit_preflighted(target, commands);
        if cut.is_some() {
            self.clipboard = None;
            if source_version.is_none() {
                source_version = Some(version.clone());
            }
        }
        Ok(JobOutput::Transfer(TransferResult {
            version,
            layer,
            region,
            changed_pixels,
            operation: TransferOperation::Pasted {
                clipboard,
                cut: cut.is_some(),
                source: source_version,
                source_changed_pixels,
            },
        }))
    }
}
