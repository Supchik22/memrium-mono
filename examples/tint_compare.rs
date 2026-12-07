//! The light tinted look of every saved document drawn with the old and with the sharper dark parts, side by side:
//! `tint_compare <out.png> [first doc] [docs]`.
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer, SHARP_TINT};
use std::sync::atomic::Ordering::Relaxed;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let first: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(0);
    let count: usize = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(40);
    let docs: Vec<_> = icondoc::saved_docs().into_iter().skip(first).take(count).collect();
    let (n, gap, per_row) = (96u32, 6u32, 10usize);
    let rows = docs.len().div_ceil(per_row) as u32;
    let mut out = image::RgbaImage::from_pixel(per_row as u32 * (2 * n + 3 * gap) + gap, rows * (n + gap) + gap, image::Rgba([90, 96, 112, 255]));
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    for (k, doc) in docs.iter().enumerate() {
        let (col, row) = ((k % per_row) as u32, (k / per_row) as u32);
        for (j, sharp) in [false, true].into_iter().enumerate() {
            SHARP_TINT.store(sharp, Relaxed);
            r.forget_layers();
            let img = r.render(doc, Appearance::TintedLight, n);
            let x = gap + col * (2 * n + 3 * gap) + j as u32 * (n + gap);
            image::imageops::overlay(&mut out, &img, x as i64, (gap + row * (n + gap)) as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
