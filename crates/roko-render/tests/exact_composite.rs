mod reference;

use roko_core::{Command, Document, Rect};

fn add_layer(document: &mut Document, rgba: Vec<u8>) {
    let id = document.last_layer_id() + 1;
    document
        .apply(
            document.revision(),
            vec![
                Command::CreateLayer {
                    id,
                    name: format!("Layer {id}"),
                },
                Command::WritePixels {
                    layer: id,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: document.width(),
                        height: document.height(),
                    },
                    rgba,
                },
            ],
        )
        .unwrap();
}

#[test]
fn every_channel_and_alpha_round_trips_over_transparency_and_matches_reference() {
    let mut document = Document::new("channel-alpha".into(), 256, 256).unwrap();
    let pixels: Vec<u8> = (0..=255u8)
        .flat_map(|alpha| (0..=255u8).flat_map(move |c| [c, 255 - c, c.rotate_left(3), alpha]))
        .collect();
    add_layer(&mut document, pixels.clone());
    let actual = roko_render::composite(&document);
    assert_eq!(actual, reference::composite(&document));
    for (src, out) in pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(actual.as_chunks::<4>().0)
    {
        assert_eq!(out, if src[3] == 0 { &[0, 0, 0, 0] } else { src });
    }
}

#[test]
fn mixed_stacks_match_original_formula_and_preserve_hidden_pixels_and_history() {
    let mut document = Document::new("mixed".into(), 128, 64).unwrap();
    let mut seed = 0x9e37_79b9u32;
    for layer in 0..16 {
        let pixels: Vec<u8> = (0..128 * 64)
            .flat_map(|index| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let mut pixel = seed.to_le_bytes();
                pixel[3] = match (index + layer) % 5 {
                    0 => 0,
                    1 => 255,
                    _ => pixel[3],
                };
                pixel
            })
            .collect();
        add_layer(&mut document, pixels);
        let revision = document.revision();
        let original: Vec<_> = document
            .layers()
            .iter()
            .map(|l| l.pixels().to_vec())
            .collect();
        assert_eq!(
            roko_render::composite(&document),
            reference::composite(&document)
        );
        assert_eq!(document.revision(), revision);
        assert!(document.can_undo());
        for (saved, layer) in original.iter().zip(document.layers()) {
            assert_eq!(saved, layer.pixels());
        }
    }
}
