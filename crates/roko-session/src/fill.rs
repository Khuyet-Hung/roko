use crate::{JobOutput, JobRef, Result, Session, Version, worker::Task};

impl Session {
    pub(crate) fn launch_fill(
        &mut self,
        target: &Version,
        layer: u64,
        point: (u32, u32),
        rgba: [u8; 4],
        region: Option<crate::Rect>,
        frame: Option<u64>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, frame)?;
        self.launch(
            Task::Fill {
                document,
                target: target.clone(),
                layer,
                x: point.0,
                y: point.1,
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
