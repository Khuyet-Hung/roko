use crate::{JobOutput, JobRef, Result, Session, Version, worker::Task};

impl Session {
    pub(crate) fn launch_fill(
        &mut self,
        target: &Version,
        layer: u64,
        x: u32,
        y: u32,
        rgba: [u8; 4],
        region: Option<crate::Rect>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target)?;
        self.launch(
            Task::Fill {
                document,
                target: target.clone(),
                layer,
                x,
                y,
                rgba,
                region,
            },
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn finish_fill(
        &mut self,
        target: Version,
        layer: u64,
        plan: roko_tools::FillPlan,
    ) -> Result<JobOutput> {
        self.validate(&target)?;
        let version = match plan.command {
            Some(command) => self.apply_commands(&target, vec![command])?,
            None => target,
        };
        Ok(JobOutput::Filled {
            version,
            layer,
            changed_pixels: plan.changed_pixels,
        })
    }
}
