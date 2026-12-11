use crate::{Layer, Rect};
use std::sync::Arc;

#[derive(Debug)]
pub(crate) enum Delta {
    Tags {
        previous: Vec<crate::Tag>,
    },
    InsertedFrame {
        id: u64,
        index: usize,
        stored: Option<crate::Frame>,
    },
    DeletedFrame {
        index: usize,
        stored: Option<crate::Frame>,
    },
    FrameDuration {
        frame: u64,
        previous: u32,
    },
    Palette {
        previous: Vec<[u8; 4]>,
    },
    Created {
        id: u64,
        name: String,
    },
    Pixels {
        frame: u64,
        layer: u64,
        rect: Rect,
        previous: Vec<u8>,
    },
}

#[derive(Debug)]
pub(crate) struct HistoryEntry {
    pub(crate) deltas: Vec<Delta>,
    pub(crate) bytes: usize,
}

pub(crate) fn swap_region(
    layers: &mut [Layer],
    width: u32,
    id: u64,
    rect: Rect,
    pixels: &mut [u8],
) {
    let layer = layers
        .iter_mut()
        .find(|l| l.id == id)
        .expect("validated layer exists");
    let row_bytes = rect.width as usize * 4;
    let destination = Arc::make_mut(&mut layer.pixels);
    for row in 0..rect.height as usize {
        let start = ((rect.y as usize + row) * width as usize + rect.x as usize) * 4;
        destination[start..start + row_bytes]
            .swap_with_slice(&mut pixels[row * row_bytes..(row + 1) * row_bytes]);
    }
}
