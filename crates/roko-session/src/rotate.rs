use crate::{JobOutput, JobRef, Rect, Result, RotationDirection, Session, Version, worker::Task};

impl Session {
    pub(crate) fn launch_rotate(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        direction: RotationDirection,
        frame: Option<u64>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, frame)?;
        self.launch(
            Task::Rotate {
                document,
                target: target.clone(),
                layer,
                region,
                direction,
            },
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn finish_rotate(
        &mut self,
        target: Version,
        layer: u64,
        region: Rect,
        direction: RotationDirection,
        plan: roko_tools::RotatePlan,
    ) -> Result<JobOutput> {
        self.validate(&target)?;
        let version = match plan.command {
            Some(command) => self.apply_commands(&target, vec![command])?,
            None => target,
        };
        Ok(JobOutput::Rotated {
            version,
            layer,
            region,
            destination: plan.destination,
            direction,
            changed_pixels: plan.changed_pixels,
        })
    }
}
