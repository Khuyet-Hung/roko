use crate::{JobOutput, JobRef, Rect, Result, Session, Version, worker::Task};

impl Session {
    pub(crate) fn launch_resize(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        width: u32,
        height: u32,
        frame: Option<u64>,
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
            frame,
        )
    }

    pub(crate) fn launch_resize_to(
        &mut self,
        target: &Version,
        layer: u64,
        region: Rect,
        destination: Rect,
        preview: bool,
        frame: Option<u64>,
    ) -> Result<JobRef> {
        self.ensure_job_capacity()?;
        let document = self.snapshot(target, frame)?;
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
    let mut virtual_document = roko_core::Document::from_animation(
        document.id().to_owned(),
        document.width(),
        document.height(),
        0,
        document.last_layer_id(),
        document.palette().to_vec(),
        roko_core::Animation {
            last_frame_id: document.last_frame_id(),
            frames: document.frames().to_vec(),
        },
    )?
    .snapshot_for_frame(Some(document.frame_id()))?;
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
            frame: document.frame_id(),
            version: target,
            width: document.width(),
            height: document.height(),
            rgba: rgba.into(),
            png,
        },
    }))
}
