use crate::{BridgeError as Fault, MAX_BATCH_PIXEL_BYTES, MAX_PIXEL_BYTES, schema::*};
use base64::{Engine, engine::general_purpose::STANDARD};
use roko_session::{Command, DocumentRef, Rect, SessionId, Version};

pub fn number(value: &str) -> Result<u64, Fault> {
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(Fault::new(
            "INVALID_ID",
            "IDs and revisions must be canonical decimal strings",
        ));
    }
    value
        .parse()
        .map_err(|_| Fault::new("INVALID_ID", "decimal value exceeds u64"))
}

pub fn edit(input: EditAction, session: SessionId) -> Result<roko_session::Action, Fault> {
    use roko_session::Action;
    Ok(match input {
        EditAction::ResizeTo {
            target: input,
            layer_id,
            region,
            destination,
        } => Action::ResizeTo {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: rect(region),
            destination: rect(destination),
        },
        EditAction::PreviewResize {
            target: input,
            layer_id,
            region,
            destination,
        } => Action::PreviewResize {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: rect(region),
            destination: rect(destination),
        },
        EditAction::Resize {
            target: input,
            layer_id,
            region,
            width,
            height,
        } => Action::Resize {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: rect(region),
            width,
            height,
        },
        EditAction::Rotate {
            target: input,
            layer_id,
            region,
            direction,
        } => Action::Rotate {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: rect(region),
            direction: match direction {
                RotationDirectionInput::Clockwise => roko_session::RotationDirection::Clockwise,
                RotationDirectionInput::Counterclockwise => {
                    roko_session::RotationDirection::Counterclockwise
                }
            },
        },
        EditAction::Copy {
            target: input,
            layer_id,
            region,
        } => Action::Copy {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: rect(region),
            cut: false,
        },
        EditAction::Cut {
            target: input,
            layer_id,
            region,
        } => Action::Copy {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: rect(region),
            cut: true,
        },
        EditAction::Paste {
            target: input,
            layer_id,
            x,
            y,
            clipboard_id,
        } => Action::Paste {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            x,
            y,
            clipboard: number(&clipboard_id)?,
        },
        EditAction::ClearClipboard { clipboard_id } => Action::ClearClipboard {
            clipboard: number(&clipboard_id)?,
        },
        EditAction::Flip {
            target: input,
            layer_id,
            region,
            axis,
        } => Action::Flip {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            region: Rect {
                x: region.x,
                y: region.y,
                width: region.width,
                height: region.height,
            },
            axis: match axis {
                FlipAxisInput::Horizontal => roko_session::FlipAxis::Horizontal,
                FlipAxisInput::Vertical => roko_session::FlipAxis::Vertical,
            },
        },
        EditAction::Fill {
            target: input,
            layer_id,
            x,
            y,
            rgba,
            region,
        } => Action::Fill {
            target: target(input, session)?,
            layer: number(&layer_id)?,
            x,
            y,
            rgba,
            region: region.map(|rect| Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            }),
        },
        EditAction::Create {
            document_id,
            width,
            height,
        } => Action::Create {
            document_id,
            width,
            height,
        },
        EditAction::Batch {
            target: input,
            commands: input_commands,
        } => Action::Edit {
            target: target(input, session)?,
            commands: commands(input_commands)?,
        },
        EditAction::Undo { target: input } => Action::Undo {
            target: target(input, session)?,
        },
        EditAction::Redo { target: input } => Action::Redo {
            target: target(input, session)?,
        },
        EditAction::Close { target: input } => Action::Close {
            target: target(input, session)?,
        },
    })
}

fn rect(input: RectInput) -> Rect {
    Rect {
        x: input.x,
        y: input.y,
        width: input.width,
        height: input.height,
    }
}

pub fn target(input: Target, session: SessionId) -> Result<Version, Fault> {
    if let Some(id) = input.session_id
        && id.parse::<SessionId>().map_err(Fault::from)? != session
    {
        return Err(roko_session::Error::WrongSession.into());
    }
    Ok(Version {
        document: DocumentRef {
            session,
            document_id: input.document_id,
            generation: number(&input.generation)?,
        },
        revision: number(&input.revision)?,
    })
}

pub fn commands(input: Vec<CommandInput>) -> Result<Vec<Command>, Fault> {
    if input.len() > 128 {
        return Err(Fault::new("PAYLOAD_LIMIT", "batch exceeds 128 commands"));
    }
    let mut total = 0usize;
    input
        .into_iter()
        .map(|command| match command {
            CommandInput::CreateLayer { layer_id, name } => Ok(Command::CreateLayer {
                id: number(&layer_id)?,
                name,
            }),
            CommandInput::WritePixels {
                layer_id,
                rect,
                pixels,
            } => {
                let bytes = (rect.width as u64)
                    .checked_mul(rect.height as u64)
                    .and_then(|size| size.checked_mul(4))
                    .filter(|bytes| *bytes <= MAX_PIXEL_BYTES as u64)
                    .ok_or_else(|| Fault::new("PAYLOAD_LIMIT", "pixel region exceeds 4 MiB"))?
                    as usize;
                total += bytes;
                if total > MAX_BATCH_PIXEL_BYTES {
                    return Err(Fault::new("PAYLOAD_LIMIT", "decoded batch exceeds 16 MiB"));
                }
                let rgba = match pixels {
                    PixelInput::Solid { rgba } => rgba.repeat(bytes / 4),
                    PixelInput::Base64 { data } => {
                        let expected = bytes.div_ceil(3) * 4;
                        if data.len() != expected {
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
                Ok(Command::WritePixels {
                    layer: number(&layer_id)?,
                    rect: Rect {
                        x: rect.x,
                        y: rect.y,
                        width: rect.width,
                        height: rect.height,
                    },
                    rgba,
                })
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_ids_are_exact_and_reject_lossy_or_noncanonical_forms() {
        assert_eq!(number("18446744073709551615").unwrap(), u64::MAX);
        for value in ["", "01", "-1", "1.0", "1e3", "18446744073709551616"] {
            assert_eq!(number(value).unwrap_err().code, "INVALID_ID");
        }
    }

    #[test]
    fn solid_and_base64_decode_to_identical_core_commands() {
        let rect = || RectInput {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let solid = commands(vec![CommandInput::WritePixels {
            layer_id: "1".into(),
            rect: rect(),
            pixels: PixelInput::Solid { rgba: [1, 2, 3, 4] },
        }])
        .unwrap();
        let binary = commands(vec![CommandInput::WritePixels {
            layer_id: "1".into(),
            rect: rect(),
            pixels: PixelInput::Base64 {
                data: STANDARD.encode([1, 2, 3, 4]),
            },
        }])
        .unwrap();
        assert_eq!(solid, binary);
    }

    #[test]
    fn rejects_decoded_batch_limit_before_materializing_a_fifth_region() {
        let input = (0..5)
            .map(|_| CommandInput::WritePixels {
                layer_id: "1".into(),
                rect: RectInput {
                    x: 0,
                    y: 0,
                    width: 1024,
                    height: 1024,
                },
                pixels: PixelInput::Solid { rgba: [0; 4] },
            })
            .collect();
        assert_eq!(commands(input).unwrap_err().code, "PAYLOAD_LIMIT");
    }
}
