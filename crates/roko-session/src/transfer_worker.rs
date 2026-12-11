use crate::{ClipboardInfo, Command, Rect, Result, Version};
use roko_core::Document;
use roko_tools::{RasterBlock, RegionPlan};

pub(crate) struct CutSnapshot {
    pub document: Document,
    pub info: ClipboardInfo,
}

pub(crate) enum TransferTask {
    Copy {
        document: Document,
        target: Version,
        layer: u64,
        region: Rect,
        cut: bool,
    },
    Paste {
        document: Document,
        target: Version,
        layer: u64,
        x: u32,
        y: u32,
        clipboard: u64,
        block: RasterBlock,
        cut: Option<Box<CutSnapshot>>,
    },
}

pub(crate) enum TransferOutput {
    Copied {
        frame: u64,
        target: Version,
        layer: u64,
        region: Rect,
        cut: bool,
        block: RasterBlock,
    },
    Pasted(PasteOutput),
}

pub(crate) struct PasteOutput {
    pub target: Version,
    pub layer: u64,
    pub region: Rect,
    pub clipboard: u64,
    pub cut: Option<ClipboardInfo>,
    pub commands: Vec<Command>,
    pub changed_pixels: u32,
    pub source_plan: Option<RegionPlan>,
}

impl TransferTask {
    pub(crate) fn event_slots(&self) -> u64 {
        if matches!(self,Self::Paste{target,cut:Some(source),..} if source.info.source.document!=target.document)
        {
            2
        } else {
            1
        }
    }

    pub(crate) fn run(self) -> Result<TransferOutput> {
        Ok(match self {
            Self::Copy {
                document,
                target,
                layer,
                region,
                cut,
            } => {
                let block = roko_tools::copy_region(&document, layer, region)?;
                TransferOutput::Copied {
                    frame: document.frame_id(),
                    target,
                    layer,
                    region,
                    cut,
                    block,
                }
            }
            Self::Paste {
                document,
                target,
                layer,
                x,
                y,
                clipboard,
                block,
                cut,
            } => {
                let region = Rect {
                    x,
                    y,
                    width: block.width,
                    height: block.height,
                };
                let (commands, changed_pixels, source_plan) = if let Some(source) = &cut {
                    if source.info.source.document == target.document
                        && source.info.frame == document.frame_id()
                    {
                        let (commands, count) = roko_tools::cut_paste_region(
                            &document,
                            source.info.layer,
                            source.info.region,
                            layer,
                            x,
                            y,
                        )?;
                        (commands, count, None)
                    } else {
                        let source_plan = roko_tools::clear_region(
                            &source.document,
                            source.info.layer,
                            source.info.region,
                        )?;
                        let plan = roko_tools::paste_region(&document, layer, &block, x, y)?;
                        if source.info.source.document == target.document {
                            let commands = source_plan
                                .command
                                .into_iter()
                                .chain(plan.command)
                                .collect();
                            (
                                commands,
                                plan.changed_pixels + source_plan.changed_pixels,
                                None,
                            )
                        } else {
                            (
                                plan.command.into_iter().collect(),
                                plan.changed_pixels,
                                Some(source_plan),
                            )
                        }
                    }
                } else {
                    let plan = roko_tools::paste_region(&document, layer, &block, x, y)?;
                    (
                        plan.command.into_iter().collect(),
                        plan.changed_pixels,
                        None,
                    )
                };
                TransferOutput::Pasted(PasteOutput {
                    target,
                    layer,
                    region,
                    clipboard,
                    cut: cut.map(|source| source.info),
                    commands,
                    changed_pixels,
                    source_plan,
                })
            }
        })
    }
}
