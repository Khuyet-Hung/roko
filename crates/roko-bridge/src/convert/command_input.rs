use super::*;

pub(super) fn commands(input: Vec<CommandInput>) -> Result<Vec<Command>, Fault> {
    if input.len() > 128 {
        return Err(Fault::new("PAYLOAD_LIMIT", "batch exceeds 128 commands"));
    }
    let mut total = 0usize;
    input
        .into_iter()
        .map(|command| match command {
            CommandInput::CreateTag {
                tag_id,
                name,
                start_frame_id,
                end_frame_id,
            } => Ok(Command::CreateTag {
                id: number(&tag_id)?,
                name,
                start_frame: number(&start_frame_id)?,
                end_frame: number(&end_frame_id)?,
            }),
            CommandInput::UpdateTag {
                tag_id,
                name,
                start_frame_id,
                end_frame_id,
            } => Ok(Command::UpdateTag {
                id: number(&tag_id)?,
                name,
                start_frame: number(&start_frame_id)?,
                end_frame: number(&end_frame_id)?,
            }),
            CommandInput::DeleteTag { tag_id } => Ok(Command::DeleteTag {
                id: number(&tag_id)?,
            }),
            CommandInput::CreateFrame {
                frame_id,
                after_frame_id,
                source_frame_id,
                duration_ms,
            } => Ok(Command::CreateFrame {
                id: number(&frame_id)?,
                after: number(&after_frame_id)?,
                source: source_frame_id.as_deref().map(number).transpose()?,
                duration_ms,
            }),
            CommandInput::DeleteFrame { frame_id } => Ok(Command::DeleteFrame {
                frame: number(&frame_id)?,
            }),
            CommandInput::SetFrameDuration {
                frame_id,
                duration_ms,
            } => Ok(Command::SetFrameDuration {
                frame: number(&frame_id)?,
                duration_ms,
            }),
            CommandInput::SetPalette { colors } => {
                if colors.len() > roko_session::MAX_PALETTE_COLORS {
                    return Err(Fault::new("PAYLOAD_LIMIT", "palette exceeds 256 colors"));
                }
                Ok(Command::SetPalette { colors })
            }
            CommandInput::CreateLayer { layer_id, name } => Ok(Command::CreateLayer {
                id: number(&layer_id)?,
                name,
            }),
            CommandInput::WritePixels {
                layer_id,
                rect,
                pixels,
            } => pixel_command(None, layer_id, rect, pixels, &mut total),
            CommandInput::WriteCelPixels {
                frame_id,
                layer_id,
                rect,
                pixels,
            } => pixel_command(Some(number(&frame_id)?), layer_id, rect, pixels, &mut total),
        })
        .collect()
}

fn pixel_command(
    frame: Option<u64>,
    layer_id: String,
    region: RectInput,
    pixels: PixelInput,
    total: &mut usize,
) -> Result<Command, Fault> {
    let bytes = (region.width as u64)
        .checked_mul(region.height as u64)
        .and_then(|size| size.checked_mul(4))
        .filter(|bytes| *bytes <= MAX_PIXEL_BYTES as u64)
        .ok_or_else(|| Fault::new("PAYLOAD_LIMIT", "pixel region exceeds 4 MiB"))?
        as usize;
    *total += bytes;
    if *total > MAX_BATCH_PIXEL_BYTES {
        return Err(Fault::new("PAYLOAD_LIMIT", "decoded batch exceeds 16 MiB"));
    }
    let rgba = match pixels {
        PixelInput::Solid { rgba } => rgba.repeat(bytes / 4),
        PixelInput::Base64 { data } => {
            if data.len() != bytes.div_ceil(3) * 4 {
                return Err(Fault::new(
                    "BUFFER_LENGTH",
                    "base64 length does not match the region",
                ));
            }
            let decoded = STANDARD.decode(data).map_err(|_| {
                Fault::new("INVALID_BASE64", "pixel payload is not canonical base64")
            })?;
            if decoded.len() != bytes {
                return Err(Fault::new(
                    "BUFFER_LENGTH",
                    "decoded bytes do not match the region",
                ));
            }
            decoded
        }
    };
    let layer = number(&layer_id)?;
    let rect = rect(region);
    Ok(match frame {
        Some(frame) => Command::WriteCelPixels {
            frame,
            layer,
            rect,
            rgba,
        },
        None => Command::WritePixels { layer, rect, rgba },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_cel_and_legacy_pixel_commands_share_the_decoded_payload_budget() {
        let input = (0..5)
            .map(|index| {
                let rect = RectInput {
                    x: 0,
                    y: 0,
                    width: 1024,
                    height: 1024,
                };
                let pixels = PixelInput::Solid { rgba: [7, 8, 9, 0] };
                if index % 2 == 0 {
                    CommandInput::WriteCelPixels {
                        frame_id: "2".into(),
                        layer_id: "1".into(),
                        rect,
                        pixels,
                    }
                } else {
                    CommandInput::WritePixels {
                        layer_id: "1".into(),
                        rect,
                        pixels,
                    }
                }
            })
            .collect();
        assert_eq!(commands(input).unwrap_err().code, "PAYLOAD_LIMIT");
    }
}
