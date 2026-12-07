//! Renders SVG glyphs (Lucide style) at bar sizes, light-on-dark and dark-on-light, into one PNG to compare.
//! `cargo run --example glyph_sheet -- out.png a.svg b.svg ...`
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, files) = args.split_first().expect("usage: glyph_sheet out.png a.svg ...");
    let sizes = [16u32, 20, 24, 64];
    let pad = 12u32;
    let col_w: u32 = sizes.iter().map(|s| s + pad).sum::<u32>() + pad;
    let (w, h) = (col_w * 2, files.len() as u32 * (64 + pad) + pad);
    let mut img = image::RgbaImage::new(w, h);
    for (x, _, p) in img.enumerate_pixels_mut() {
        *p = if x < col_w { image::Rgba([28, 30, 36, 255]) } else { image::Rgba([236, 236, 240, 255]) };
    }
    for (row, file) in files.iter().enumerate() {
        let src = std::fs::read_to_string(file).expect("read svg");
        for (half, ink) in [(0u32, "#f4f4f6"), (1, "#1c1e24")] {
            let svg = src.replace("currentColor", ink);
            let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).expect("valid svg");
            let mut x = half * col_w + pad;
            for s in sizes {
                let mut pm = resvg::tiny_skia::Pixmap::new(s, s).unwrap();
                let k = s as f32 / tree.size().width();
                resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
                let y0 = pad + row as u32 * (64 + pad) + (64 - s) / 2;
                for (i, px) in pm.pixels().iter().enumerate() {
                    let (dx, dy) = (i as u32 % s, i as u32 / s);
                    let a = px.alpha() as u32;
                    let d = img.get_pixel_mut(x + dx, y0 + dy);
                    let c = [px.red(), px.green(), px.blue()];
                    for k in 0..3 {
                        d.0[k] = (c[k] as u32 + d.0[k] as u32 * (255 - a) / 255).min(255) as u8;
                    }
                }
                x += s + pad;
            }
        }
    }
    img.save(out).expect("save png");
}
