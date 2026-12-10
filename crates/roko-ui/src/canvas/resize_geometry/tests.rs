use super::*;

#[test]
fn four_corners_hold_opposite_anchor_with_ratio_and_shift_and_minimum_bounds() {
    let source = PixelRect {
        x: 8,
        y: 8,
        width: 6,
        height: 4,
    };
    for (corner, point, expected) in [
        (
            Corner {
                left: false,
                top: false,
            },
            Pos2::new(20.0, 16.0),
            PixelRect {
                x: 8,
                y: 8,
                width: 12,
                height: 8,
            },
        ),
        (
            Corner {
                left: true,
                top: false,
            },
            Pos2::new(2.0, 16.0),
            PixelRect {
                x: 2,
                y: 8,
                width: 12,
                height: 8,
            },
        ),
        (
            Corner {
                left: false,
                top: true,
            },
            Pos2::new(20.0, 4.0),
            PixelRect {
                x: 8,
                y: 4,
                width: 12,
                height: 8,
            },
        ),
        (
            Corner {
                left: true,
                top: true,
            },
            Pos2::new(2.0, 4.0),
            PixelRect {
                x: 2,
                y: 4,
                width: 12,
                height: 8,
            },
        ),
    ] {
        assert_eq!(corner.destination(source, point, [32, 32], false), expected);
    }
    let corner = Corner {
        left: false,
        top: false,
    };
    assert_eq!(
        corner.destination(source, Pos2::new(18.0, 11.0), [32, 32], true),
        PixelRect {
            x: 8,
            y: 8,
            width: 10,
            height: 3
        }
    );
    assert_eq!(
        corner.destination(source, Pos2::new(1000.0, 9.0), [32, 32], false),
        PixelRect {
            x: 8,
            y: 8,
            width: 24,
            height: 16
        }
    );
    assert_eq!(
        Corner {
            left: true,
            top: true
        }
        .destination(source, Pos2::new(1000.0, 1000.0), [32, 32], true),
        PixelRect {
            x: 13,
            y: 11,
            width: 1,
            height: 1
        }
    );
    assert_eq!(
        corner.destination(source, Pos2::new(14.49, 12.49), [32, 32], true),
        source
    );
    assert_eq!(
        corner.destination(source, Pos2::new(14.51, 12.51), [32, 32], true),
        PixelRect {
            x: 8,
            y: 8,
            width: 7,
            height: 5
        }
    );
}
