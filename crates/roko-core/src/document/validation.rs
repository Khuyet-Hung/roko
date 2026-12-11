use super::*;
use crate::{
    MAX_BATCH_BYTES, MAX_COMMANDS, MAX_DOCUMENT_RASTER_BYTES, MAX_FRAMES, MAX_HISTORY_BYTES,
};

impl Document {
    pub(super) fn check_batch(
        &self,
        expected_revision: u64,
        commands: &[Command],
    ) -> Result<(u64, u64, u64, usize)> {
        let revision = self.next_revision(expected_revision)?;
        if commands.is_empty() {
            return Err(Error::EmptyBatch);
        }
        if commands.len() > MAX_COMMANDS {
            return Err(Error::Limit);
        }
        let mut known: BTreeSet<u64> = self.frames[0].layers.iter().map(|layer| layer.id).collect();
        let mut frames: Vec<u64> = self.frames.iter().map(|frame| frame.id).collect();
        let mut last_layer = self.last_layer_id;
        let mut last_frame = self.last_frame_id;
        let mut tags = self.tags.clone();
        let mut payload = 0usize;
        let mut history = 0usize;
        let mut palette_length = self.palette.len();
        let mut layer_names_bytes: usize = self.frames[0]
            .layers
            .iter()
            .map(|layer| layer.name.len())
            .sum();
        let layer_bytes = canvas_byte_len(self.width, self.height)?;
        for command in commands {
            match command {
                Command::CreateTag { .. }
                | Command::UpdateTag { .. }
                | Command::DeleteTag { .. } => {
                    let previous_bytes = tags.bytes();
                    tags.change(command, &frames)?;
                    history += previous_bytes.max(tags.bytes());
                    if let Command::CreateTag { name, .. } | Command::UpdateTag { name, .. } =
                        command
                    {
                        payload += name.len();
                    }
                }
                Command::CreateFrame {
                    id,
                    after,
                    source,
                    duration_ms,
                } => {
                    if *id <= last_frame {
                        return Err(Error::InvalidFrameId(*id));
                    }
                    let index = frames
                        .iter()
                        .position(|frame| frame == after)
                        .ok_or(Error::MissingFrame(*after))?;
                    if let Some(source) = source {
                        require_frame(&frames, *source)?;
                    }
                    crate::frame::validate_duration(*duration_ms)?;
                    if frames.len() == MAX_FRAMES {
                        return Err(Error::Limit);
                    }
                    frames.insert(index + 1, *id);
                    last_frame = *id;
                    history += known.len() * layer_bytes + layer_names_bytes + 32;
                }
                Command::DeleteFrame { frame } => {
                    require_frame(&frames, *frame)?;
                    if tags
                        .tags
                        .iter()
                        .any(|tag| tag.start_frame == *frame || tag.end_frame == *frame)
                    {
                        return Err(Error::TagFrameInUse(*frame));
                    }
                    if frames.len() == 1 {
                        return Err(Error::LastFrame);
                    }
                    frames.retain(|id| id != frame);
                    history += known.len() * layer_bytes + layer_names_bytes + 32;
                }
                Command::SetFrameDuration { frame, duration_ms } => {
                    require_frame(&frames, *frame)?;
                    crate::frame::validate_duration(*duration_ms)?;
                    history += 4;
                }
                Command::SetPalette { colors } => {
                    if colors.len() > crate::MAX_PALETTE_COLORS {
                        return Err(Error::Limit);
                    }
                    history += palette_length.max(colors.len()) * 4;
                    payload += colors.len() * 4;
                    palette_length = colors.len();
                }
                Command::CreateLayer { id, name } => {
                    validate_name(name, 256)?;
                    if *id <= last_layer {
                        return Err(Error::InvalidLayerId(*id));
                    }
                    if known.len() == MAX_LAYERS {
                        return Err(Error::Limit);
                    }
                    known.insert(*id);
                    last_layer = *id;
                    layer_names_bytes += name.len();
                    history += (layer_bytes + name.len()) * frames.len();
                }
                Command::WritePixels { layer, rect, rgba }
                | Command::WriteCelPixels {
                    layer, rect, rgba, ..
                } => {
                    if let Command::WriteCelPixels { frame, .. } = command {
                        require_frame(&frames, *frame)?;
                    }
                    if !known.contains(layer) {
                        return Err(Error::MissingLayer(*layer));
                    }
                    let expected = rect.byte_len(self.width, self.height)?;
                    if rgba.len() != expected {
                        return Err(Error::BufferLength {
                            expected,
                            actual: rgba.len(),
                        });
                    }
                    payload += expected;
                    history += expected;
                }
            }
            if payload > MAX_BATCH_BYTES
                || history > MAX_HISTORY_BYTES
                || known.len() * frames.len() * layer_bytes > MAX_DOCUMENT_RASTER_BYTES
            {
                return Err(Error::Limit);
            }
        }
        Ok((revision, last_layer, last_frame, history))
    }
}

fn require_frame(frames: &[u64], frame: u64) -> Result<()> {
    if frames.contains(&frame) {
        Ok(())
    } else {
        Err(Error::MissingFrame(frame))
    }
}
