use crate::{JobOutput, JobRef, Rect, Result, Session, Version, worker::Task};

impl Session {
    pub(crate) fn launch_resize(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        width: u32,
        height: u32,
    ) -> Result<JobRef> {
        self.launch_resize_to(
            target,
            layer,
            region,
            Rect {
                width,
                height,
                ..region
            },
            false,
        )
    }

    pub(crate) fn launch_resize_to(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        destination: Rect,
        preview: bool,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target)?;
        self.launch(
            Task::Resize {
                document,
                target: target.clone(),
                layer,
                region,
                destination,
                preview,
            },
            Some(target.document.clone()),
            false,
        )
    }

    pub(crate) fn finish_resize(
        &mut self,
        target: Version,
        layer: u64,
        region: Rect,
        plan: roko_tools::ResizePlan,
    ) -> Result<JobOutput> {
        self.validate(&target)?;
        let version = match plan.command {
            Some(command) => self.apply_commands(&target, vec![command])?,
            None => target,
        };
        Ok(JobOutput::Resized {
            version,
            layer,
            region,
            destination: plan.destination,
            changed_pixels: plan.changed_pixels,
        })
    }
}

pub(crate) fn run_resize(
    document: roko_core::Document,
    target: Version,
    layer: u64,
    region: Rect,
    destination: Rect,
    preview: bool,
) -> Result<crate::worker::Output> {
    let plan = roko_tools::resize_region_to(&document, layer, region, destination)?;
    if !preview {
        return Ok(crate::worker::Output::Resized {
            target,
            layer,
            region,
            plan,
        });
    }
    let mut virtual_document = roko_core::Document::from_parts(
        document.id().to_owned(),
        document.width(),
        document.height(),
        0,
        document.last_layer_id(),
        document.layers().to_vec(),
    )?;
    if let Some(command) = plan.command {
        virtual_document.apply(0, vec![command])?;
    }
    let rgba = roko_render::composite(&virtual_document);
    let png = roko_io::encode_png(document.width(), document.height(), &rgba)?.into();
    Ok(crate::worker::Output::ResizePreview(crate::ResizePreview {
        layer,
        region,
        destination,
        preview: crate::Preview {
            version: target,
            width: document.width(),
            height: document.height(),
            rgba: rgba.into(),
            png,
        },
    }))
}
