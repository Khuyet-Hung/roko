use roko_core::{Command, Document, Rect};

fn fixture(colors: &[[u8; 4]]) -> Document {
    let mut doc = Document::new("colors".into(), 1, 1).unwrap();
    let mut commands = vec![];
    for (i, color) in colors.iter().enumerate() {
        let id = i as u64 + 1;
        commands.push(Command::CreateLayer {
            id,
            name: format!("color {id}"),
        });
        commands.push(Command::WritePixels {
            layer: id,
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            rgba: color.to_vec(),
        });
    }
    if !commands.is_empty() {
        doc.apply(0, commands).unwrap();
    }
    doc
}

#[test]
fn empty_and_fully_transparent_layers_render_clear() {
    assert_eq!(roko_render::composite(&fixture(&[])), [0, 0, 0, 0]);
    assert_eq!(
        roko_render::composite(&fixture(&[[91, 27, 143, 0]])),
        [0, 0, 0, 0]
    );
}

#[test]
fn source_over_blends_in_linear_light_and_does_not_edit_document() {
    let doc = fixture(&[[0, 0, 255, 255], [255, 0, 0, 128]]);
    assert_eq!(roko_render::composite(&doc), [188, 0, 187, 255]);
    assert_eq!(doc.layers()[1].pixels(), &[255, 0, 0, 128]);
    assert_eq!(doc.revision(), 1);
}

#[test]
fn transparent_canvas_does_not_dark_fringe_straight_alpha_edges() {
    assert_eq!(
        roko_render::composite(&fixture(&[[231, 137, 53, 64]])),
        [231, 137, 53, 64]
    );
    assert_eq!(
        roko_render::composite(&fixture(&[[100, 200, 30, 255], [91, 27, 143, 0]])),
        [100, 200, 30, 255]
    );
}

#[test]
fn top_opaque_layer_replaces_bottom_and_opaque_bytes_round_trip() {
    for value in 0..=255u8 {
        assert_eq!(
            roko_render::composite(&fixture(&[
                [1, 2, 3, 255],
                [value, 255 - value, value, 255]
            ])),
            [value, 255 - value, value, 255]
        );
    }
}
