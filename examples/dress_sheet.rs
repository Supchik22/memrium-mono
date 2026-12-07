//! Compares the dressed default and dark looks with the plain ones and with the look tinted by the icon:
//! `dress_sheet <out.png> [first doc] [docs]`. A row for each icon: default plain, default dressed, dark plain, dark
//! dressed, tinted by its own colour.
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};
use memrium_de::wallpapers;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let first: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(0);
    let count: usize = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(8);
    let docs: Vec<_> = icondoc::saved_docs().into_iter().skip(first).take(count).collect();
    let walls = wallpapers::scan();
    let wall = wallpapers::load(&wallpapers::named("Scarlet Tree").unwrap_or_else(|| walls[0].clone()).1, 1600).expect("wallpaper");
    let (n, gap, cols) = (200u32, 20u32, 5u32);
    let (w, h) = ((n + gap) * cols + gap, (n + gap) * docs.len() as u32 + gap);
    let mut out = image::DynamicImage::ImageRgba8(wall).resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8();
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    for (row, doc) in docs.iter().enumerate() {
        let cells = [(Appearance::Default, false, false), (Appearance::Default, true, false), (Appearance::Dark, false, false), (Appearance::Dark, true, false), (Appearance::TintedLight, false, true)];
        for (col, (look, dress, by_icon)) in cells.into_iter().enumerate() {
            let (x, y) = (gap + col as u32 * (n + gap), gap + row as u32 * (n + gap));
            r.backdrop = Some(Arc::new(image::imageops::crop_imm(&out, x, y, n, n).to_image()));
            r.tune.dress = dress;
            r.tint_by_icon = by_icon;
            let img = r.render(doc, look, n);
            image::imageops::overlay(&mut out, &img, x as i64, y as i64);
        }
        eprintln!("{:2} {}", row + 1, doc.name);
    }
    out.save(&args[1]).unwrap();
}
