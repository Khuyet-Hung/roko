use crate::color::{decode_table, encode_srgb};
use roko_core::Document;

pub fn composite(document: &Document) -> Vec<u8> {
    let count = document.width() as usize * document.height() as usize;
    let mut output = vec![0; count * 4];
    let linear = decode_table();
    for (index, out) in output.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let mut rgb = [0.0; 3];
        let mut alpha = 0.0;
        for layer in document.layers() {
            let src = &layer.pixels()[index * 4..index * 4 + 4];
            if src[3] == 0 {
                continue;
            }
            let a = src[3] as f64 / 255.0;
            for c in 0..3 {
                rgb[c] = linear[src[c] as usize] * a + rgb[c] * (1.0 - a);
            }
            alpha = a + alpha * (1.0 - a);
        }
        if alpha > 0.0 {
            for c in 0..3 {
                out[c] = encode_srgb(rgb[c] / alpha);
            }
            out[3] = (alpha * 255.0).round() as u8;
        }
    }
    output
}
