use super::*;
use crate::history::{Delta, swap_region};
use crate::{MAX_HISTORY_BYTES, MAX_HISTORY_ENTRIES, Rect};
use std::sync::Arc;

impl Document {
    pub fn apply(&mut self, expected_revision: u64, commands: Vec<Command>) -> Result<u64> {
        let (revision, last_layer, last_frame, history_bytes) =
            self.check_batch(expected_revision, &commands)?;
        let mut deltas = Vec::with_capacity(commands.len());
        for command in commands {
            let delta = match command {
                command @ (Command::CreateTag { .. }
                | Command::UpdateTag { .. }
                | Command::DeleteTag { .. }) => self.change_tag(command),
                Command::CreateFrame {
                    id,
                    after,
                    source,
                    duration_ms,
                } => {
                    let index = self
                        .frames
                        .iter()
                        .position(|frame| frame.id == after)
                        .expect("validated anchor")
                        + 1;
                    let mut frame = if let Some(source) = source {
                        self.frame(source).expect("validated source").clone()
                    } else {
                        Frame {
                            id,
                            duration_ms,
                            layers: self.blank_layers(),
                        }
                    };
                    frame.id = id;
                    frame.duration_ms = duration_ms;
                    self.frames.insert(index, frame);
                    Delta::InsertedFrame {
                        id,
                        index,
                        stored: None,
                    }
                }
                Command::DeleteFrame { frame } => {
                    let index = self
                        .frames
                        .iter()
                        .position(|value| value.id == frame)
                        .expect("validated frame");
                    Delta::DeletedFrame {
                        index,
                        stored: Some(self.frames.remove(index)),
                    }
                }
                Command::SetFrameDuration { frame, duration_ms } => {
                    let value = self
                        .frames
                        .iter_mut()
                        .find(|value| value.id == frame)
                        .expect("validated frame");
                    Delta::FrameDuration {
                        frame,
                        previous: std::mem::replace(&mut value.duration_ms, duration_ms),
                    }
                }
                Command::SetPalette { mut colors } => {
                    std::mem::swap(&mut self.palette, &mut colors);
                    Delta::Palette { previous: colors }
                }
                Command::CreateLayer { id, name } => {
                    self.create_layer(id, &name);
                    Delta::Created { id, name }
                }
                Command::WritePixels { layer, rect, rgba } => {
                    self.write_delta(self.frames[0].id, layer, rect, rgba)
                }
                Command::WriteCelPixels {
                    frame,
                    layer,
                    rect,
                    rgba,
                } => self.write_delta(frame, layer, rect, rgba),
            };
            deltas.push(delta);
        }
        self.history_bytes -= self.redo.iter().map(|entry| entry.bytes).sum::<usize>();
        self.redo.clear();
        self.history_bytes += history_bytes;
        self.undo.push_back(HistoryEntry {
            deltas,
            bytes: history_bytes,
        });
        while self.history_bytes > MAX_HISTORY_BYTES || self.undo.len() > MAX_HISTORY_ENTRIES {
            self.history_bytes -= self.undo.pop_front().expect("new entry exists").bytes;
        }
        self.last_layer_id = last_layer;
        self.last_frame_id = last_frame;
        self.revision = revision;
        Ok(revision)
    }

    pub fn undo(&mut self, expected_revision: u64) -> Result<u64> {
        let revision = self.next_revision(expected_revision)?;
        let mut entry = self.undo.pop_back().ok_or(Error::EmptyHistory)?;
        for delta in entry.deltas.iter_mut().rev() {
            self.swap_delta(delta, true);
        }
        self.redo.push(entry);
        self.revision = revision;
        Ok(revision)
    }

    pub fn redo(&mut self, expected_revision: u64) -> Result<u64> {
        let revision = self.next_revision(expected_revision)?;
        let mut entry = self.redo.pop().ok_or(Error::EmptyHistory)?;
        for delta in &mut entry.deltas {
            self.swap_delta(delta, false);
        }
        self.undo.push_back(entry);
        self.revision = revision;
        Ok(revision)
    }

    fn blank_layers(&self) -> Vec<Layer> {
        let blank = Arc::new(vec![0; self.width as usize * self.height as usize * 4]);
        self.frames[0]
            .layers
            .iter()
            .map(|layer| Layer {
                id: layer.id,
                name: layer.name.clone(),
                pixels: blank.clone(),
            })
            .collect()
    }

    fn create_layer(&mut self, id: u64, name: &str) {
        let blank = Arc::new(vec![0; self.width as usize * self.height as usize * 4]);
        for frame in &mut self.frames {
            frame.layers.push(Layer {
                id,
                name: name.into(),
                pixels: blank.clone(),
            });
        }
    }

    fn write_delta(&mut self, frame: u64, layer: u64, rect: Rect, mut rgba: Vec<u8>) -> Delta {
        self.swap_pixels(frame, layer, rect, &mut rgba);
        Delta::Pixels {
            frame,
            layer,
            rect,
            previous: rgba,
        }
    }

    fn swap_pixels(&mut self, frame: u64, layer: u64, rect: Rect, pixels: &mut [u8]) {
        let frame = self
            .frames
            .iter_mut()
            .find(|value| value.id == frame)
            .expect("validated frame");
        swap_region(&mut frame.layers, self.width, layer, rect, pixels);
    }

    fn swap_delta(&mut self, delta: &mut Delta, undo: bool) {
        match delta {
            Delta::Tags { previous } => std::mem::swap(&mut self.tags.tags, previous),
            Delta::Palette { previous } => std::mem::swap(&mut self.palette, previous),
            Delta::FrameDuration { frame, previous } => {
                let frame = self
                    .frames
                    .iter_mut()
                    .find(|value| value.id == *frame)
                    .expect("history frame");
                std::mem::swap(&mut frame.duration_ms, previous);
            }
            Delta::InsertedFrame { id, index, stored } => {
                if undo {
                    let position = self
                        .frames
                        .iter()
                        .position(|frame| frame.id == *id)
                        .expect("history inserted frame");
                    *stored = Some(self.frames.remove(position));
                } else {
                    self.frames
                        .insert(*index, stored.take().expect("history frame"));
                }
            }
            Delta::DeletedFrame { index, stored } => {
                if undo {
                    self.frames
                        .insert(*index, stored.take().expect("history deleted frame"));
                } else {
                    *stored = Some(self.frames.remove(*index));
                }
            }
            Delta::Created { id, name } => {
                if undo {
                    for frame in &mut self.frames {
                        frame.layers.retain(|layer| layer.id != *id);
                    }
                } else {
                    self.create_layer(*id, name);
                }
            }
            Delta::Pixels {
                frame,
                layer,
                rect,
                previous,
            } => self.swap_pixels(*frame, *layer, *rect, previous),
        }
    }
}
