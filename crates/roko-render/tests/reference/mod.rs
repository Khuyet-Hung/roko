use roko_core::Document;

pub fn composite(document: &Document) -> Vec<u8> {
    let mut output = vec![0; document.width() as usize * document.height() as usize * 4];
    for (index, out) in output.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let mut rgb = [0.0; 3];
        let mut alpha = 0.0;
        for layer in document.layers() {
            let src = &layer.pixels()[index * 4..index * 4 + 4];
            let a = src[3] as f64 / 255.0;
            for c in 0..3 {
                let s = src[c] as f64 / 255.0;
                let linear = if s <= 0.04045 {
                    s / 12.92
                } else {
                    ((s + 0.055) / 1.055).powf(2.4)
                };
                rgb[c] = linear * a + rgb[c] * (1.0 - a);
            }
            alpha = a + alpha * (1.0 - a);
        }
        if alpha > 0.0 {
            for c in 0..3 {
                let value = rgb[c] / alpha;
                let s = if value <= 0.0031308 {
                    value * 12.92
                } else {
                    1.055 * value.powf(1.0 / 2.4) - 0.055
                };
                out[c] = (s.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            out[3] = (alpha * 255.0).round() as u8;
        }
    }
    output
}
