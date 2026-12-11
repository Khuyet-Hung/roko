use crate::{FlipAxis, JobOutput, JobRef, Rect, Result, Session, Version, worker::Task};

impl Session {
    pub(crate) fn launch_flip(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        axis: FlipAxis,
        frame: Option<u64>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, frame)?;
        self.launch(
            Task::Flip {
                document,
                target: target.clone(),
                layer,
                region,
                axis,
            },
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn finish_flip(
        &mut self,
        target: Version,
        layer: u64,
        region: Rect,
        axis: FlipAxis,
        plan: roko_tools::FlipPlan,
    ) -> Result<JobOutput> {
        self.validate(&target)?;
        let version = match plan.command {
            Some(command) => self.apply_commands(&target, vec![command])?,
            None => target,
        };
        Ok(JobOutput::Flipped {
            version,
            layer,
            region,
            axis,
            changed_pixels: plan.changed_pixels,
        })
    }
}
