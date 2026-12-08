use roko_core::{Command, Document, Error, Rect};
use roko_tools::flood_fill;
use std::collections::{BTreeSet, VecDeque};

fn document(width: u32, height: u32, colors: &[[u8; 4]]) -> Document {
    let mut document = Document::new("fill".into(), width, height).unwrap();
    document
        .apply(
            0,
            vec![
                Command::CreateLayer {
                    id: 1,
                    name: "base".into(),
                },
                Command::WritePixels {
                    layer: 1,
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width,
                        height,
                    },
                    rgba: colors.concat(),
                },
            ],
        )
        .unwrap();
    document
}

#[test]
fn all_small_binary_regions_match_independent_coordinate_walk() {
    let replacement = [201, 17, 91, 128];
    for mask in 0..512u32 {
        let colors: Vec<[u8; 4]> = (0..9)
            .map(|i| {
                if mask & (1 << i) == 0 {
                    [1, 2, 3, 255]
                } else {
                    [4, 5, 6, 255]
                }
            })
            .collect();
        for seed in [(0u32, 0u32), (1, 1), (2, 2)] {
            let original = colors[(seed.1 * 3 + seed.0) as usize];
            let mut connected = BTreeSet::from([seed]);
            let mut queue = VecDeque::from([seed]);
            while let Some((x, y)) = queue.pop_front() {
                for (nx, ny) in [
                    (x as i32 - 1, y as i32),
                    (x as i32 + 1, y as i32),
                    (x as i32, y as i32 - 1),
                    (x as i32, y as i32 + 1),
                ] {
                    if (0..3).contains(&nx)
                        && (0..3).contains(&ny)
                        && colors[(ny * 3 + nx) as usize] == original
                        && connected.insert((nx as u32, ny as u32))
                    {
                        queue.push_back((nx as u32, ny as u32));
                    }
                }
            }
            let mut expected = colors.clone();
            for &(x, y) in &connected {
                expected[(y * 3 + x) as usize] = replacement;
            }
            let mut doc = document(3, 3, &colors);
            let plan = flood_fill(&doc, 1, seed.0, seed.1, replacement).unwrap();
            assert_eq!(plan.changed_pixels as usize, connected.len());
            assert_eq!(doc.layers()[0].pixels(), colors.concat());
            doc.apply(1, vec![plan.command.unwrap()]).unwrap();
            assert_eq!(doc.layers()[0].pixels(), expected.concat());
        }
    }
}

#[test]
fn exact_hidden_rgb_alpha_and_selected_layer_define_connectivity() {
    let a = [17, 29, 43, 0];
    let b = [18, 29, 43, 0];
    let c = [17, 29, 43, 1];
    let mut doc = document(5, 1, &[a, a, b, c, a]);
    doc.apply(
        1,
        vec![
            Command::CreateLayer {
                id: 2,
                name: "overlay".into(),
            },
            Command::WritePixels {
                layer: 2,
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 5,
                    height: 1,
                },
                rgba: [255, 255, 255, 255].repeat(5),
            },
        ],
    )
    .unwrap();
    let replacement = [90, 80, 70, 64];
    let plan = flood_fill(&doc, 1, 0, 0, replacement).unwrap();
    assert_eq!(plan.changed_pixels, 2);
    doc.apply(2, vec![plan.command.unwrap()]).unwrap();
    assert_eq!(
        doc.layers()[0].pixels(),
        [replacement, replacement, b, c, a].concat()
    );
    assert_eq!(doc.layers()[1].pixels(), [255, 255, 255, 255].repeat(5));
}

#[test]
fn holes_inside_bounding_rectangle_and_history_are_preserved() {
    let a = [0, 0, 0, 0];
    let b = [12, 34, 56, 78];
    let colors = [a, a, a, a, b, a, a, a, a];
    let mut doc = document(3, 3, &colors);
    let plan = flood_fill(&doc, 1, 2, 2, [255, 0, 0, 255]).unwrap();
    assert_eq!(plan.changed_pixels, 8);
    doc.apply(1, vec![plan.command.unwrap()]).unwrap();
    assert_eq!(&doc.layers()[0].pixels()[16..20], &b);
    doc.undo(2).unwrap();
    assert_eq!(doc.layers()[0].pixels(), colors.concat());
    doc.redo(3).unwrap();
    assert_eq!(&doc.layers()[0].pixels()[16..20], &b);
}

#[test]
fn no_op_and_invalid_seeds_never_edit_the_snapshot() {
    let doc = document(1, 1, &[[13, 27, 91, 0]]);
    let plan = flood_fill(&doc, 1, 0, 0, [13, 27, 91, 0]).unwrap();
    assert!(plan.command.is_none());
    assert_eq!(plan.changed_pixels, 0);
    assert!(matches!(
        flood_fill(&doc, 9, 0, 0, [0; 4]),
        Err(Error::MissingLayer(9))
    ));
    for (x, y) in [(1, 0), (0, 1), (u32::MAX, u32::MAX)] {
        assert!(matches!(
            flood_fill(&doc, 1, x, y, [0; 4]),
            Err(Error::InvalidRect)
        ));
    }
    assert_eq!(doc.revision(), 1);
    assert_eq!(doc.layers()[0].pixels(), [13, 27, 91, 0]);
}

#[test]
fn maximum_canvas_fill_is_one_bounded_command() {
    let mut doc = Document::new("maximum".into(), 1024, 1024).unwrap();
    doc.apply(
        0,
        vec![Command::CreateLayer {
            id: 1,
            name: "base".into(),
        }],
    )
    .unwrap();
    let started = std::time::Instant::now();
    let plan = flood_fill(&doc, 1, 1023, 1023, [10, 20, 30, 128]).unwrap();
    println!("maximum fill planning: {:?}", started.elapsed());
    assert_eq!(plan.changed_pixels, 1048576);
    let Command::WritePixels { rect, rgba, .. } = plan.command.unwrap() else {
        panic!("write expected")
    };
    assert_eq!(
        rect,
        Rect {
            x: 0,
            y: 0,
            width: 1024,
            height: 1024
        }
    );
    assert_eq!(rgba, [10, 20, 30, 128].repeat(1048576));
    assert_eq!(doc.revision(), 1);
}
