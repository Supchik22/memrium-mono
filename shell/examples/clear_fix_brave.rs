//! Variants of the Clear looks of the saved `brave-browser` document as the shell draws them live (a frosted plate over the real
//! backdrop and the symbol in a shade of the backdrop's hue, `iconrender::frost_ink`), in memory only (nothing is saved):
//! `clear_fix_brave <out.png> [size]`. Rows: the document as it is, then ways to keep the face apart from the shield.
//! Columns: Clear (light) and Clear (dark) over a white, a cream, a red, a blue and a black backdrop.
use memrium_de::icondoc::{self, Appearance, IconDoc};
use memrium_de::iconrender::{effective_props, frost_ink, plate_fit, set_node_props, ClearStyle, load_tune, GlassTune, Renderer};
use std::sync::Arc;

/// What a look does to one layer: the grey its treatment starts from (it becomes the lightness of the shade of the backdrop),
/// and the shadow under it.
#[derive(Clone, Copy)]
struct Spec {
    fill: f32,
    shadow: f32,
}

fn patch(doc: &mut IconDoc, look: Appearance, layer: &str, s: Spec) {
    for n in &mut doc.nodes {
        if n.name == layer {
            let mut p = effective_props(n, look);
            p.fill = Some([s.fill; 3]);
            p.glass.shadow_amount = s.shadow;
            set_node_props(n, look, p);
        }
    }
}

/// The icon as the shell draws a clear icon of the Frost style: its frosted plate, then the symbol in the colour of the backdrop.
fn live(r: &mut Renderer, doc: &IconDoc, look: Appearance, n: u32, crop: &image::RgbaImage, out: &mut image::RgbaImage, x: u32, y: u32) {
    let dark = look == Appearance::ClearDark;
    // (the plate frosts what is behind it; the symbol takes the colour of that backdrop, here its mean)
    let frosted = image::imageops::blur(crop, n as f32 / 18.0);
    let mut sum = [0.0f32; 3];
    for p in crop.pixels() {
        for i in 0..3 {
            sum[i] += p[i] as f32 / 255.0;
        }
    }
    let b = sum.map(|v| v / (n * n) as f32);
    let tint = ClearStyle::Frost.plate_tint(dark);
    let side = n as f32 * plate_fit();
    let (c, rad) = (n as f32 / 2.0, side * 0.24);
    for (px, py, p) in frosted.enumerate_pixels() {
        let (dx, dy) = (((px as f32 + 0.5 - c).abs() - (side / 2.0 - rad)).max(0.0), ((py as f32 + 0.5 - c).abs() - (side / 2.0 - rad)).max(0.0));
        let cover = (rad - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0) * ((side / 2.0 + 0.5 - (px as f32 + 0.5 - c).abs()).clamp(0.0, 1.0)) * ((side / 2.0 + 0.5 - (py as f32 + 0.5 - c).abs()).clamp(0.0, 1.0));
        if cover <= 0.0 {
            continue;
        }
        let top = ((py as f32 - (c - side / 2.0)) / 3.0).clamp(0.0, 1.0);
        let rim = (1.0 - top) * 0.35;
        let o = out.get_pixel_mut(x + px, y + py);
        for i in 0..3 {
            let v = p[i] as f32 / 255.0 * (1.0 - tint[3]) + tint[i] * tint[3];
            let v = v + (1.0 - v) * rim;
            o[i] = (((o[i] as f32 / 255.0) * (1.0 - cover) + v * cover).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    r.bare = true;
    r.backdrop = Some(Arc::new(frosted));
    let mut img = r.render(doc, look, n);
    for p in img.pixels_mut() {
        if p[3] == 0 {
            continue;
        }
        let lum = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        let c = frost_ink(b, lum, dark);
        for i in 0..3 {
            p[i] = (c[i] * 255.0) as u8;
        }
    }
    image::imageops::overlay(out, &img, x as i64, y as i64);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(130);
    let orig = icondoc::saved_docs().into_iter().find(|d| d.name == "brave-browser").expect("no brave-browser document");
    let s = |fill: f32, shadow: f32| Spec { fill, shadow };
    // (name, shield in the light and the dark look, face in both)
    let variants: [(&str, [Spec; 2], Spec); 3] = [
        ("B shield a medium shade", [s(0.30, 0.35), s(0.40, 0.35)], s(1.0, 0.7)),
        ("C shield a deep shade", [s(0.10, 0.35), s(0.22, 0.35)], s(1.0, 0.7)),
        ("D deepest shield, face a touch tinted", [s(0.0, 0.4), s(0.12, 0.4)], s(0.9, 0.7)),
    ];
    let mut rows: Vec<(String, IconDoc)> = vec![("now".into(), orig.clone())];
    for (name, shield, face) in variants {
        let mut d = orig.clone();
        for (i, look) in [Appearance::ClearLight, Appearance::ClearDark].into_iter().enumerate() {
            patch(&mut d, look, "path 2", shield[i]);
            patch(&mut d, look, "path 4", face);
        }
        rows.push((name.into(), d));
    }
    let backs: [[u8; 3]; 5] = [[255, 255, 255], [255, 236, 190], [158, 52, 60], [58, 110, 208], [14, 14, 18]];
    let looks = [Appearance::ClearLight, Appearance::ClearDark];
    let gap = n / 8;
    let cols = backs.len() * looks.len();
    let (w, h) = ((n + gap) * cols as u32 + gap, (n + gap) * rows.len() as u32 + gap);
    let mut out = image::RgbaImage::new(w, h);
    let mut r = Renderer::new();
    r.tune = GlassTune { clear: ClearStyle::Frost, colour_clear: false, ..load_tune() };
    // `<wallpaper path>`: the sheet is that picture, and each icon sits over the part of it that is under it
    let wall = args.get(3).map(|p| {
        let img = memrium_de::wallpapers::load(std::path::Path::new(p), 2400).expect("wallpaper");
        image::DynamicImage::ImageRgba8(img).resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8()
    });
    if let Some(wall) = &wall {
        out = wall.clone();
    }
    for (row, (_, doc)) in rows.iter().enumerate() {
        for (col, (rgb, look)) in backs.iter().flat_map(|b| looks.iter().map(move |l| (b, l))).enumerate() {
            let (x, y) = (gap + col as u32 * (n + gap), gap + row as u32 * (n + gap));
            let crop = match &wall {
                Some(wall) => image::imageops::crop_imm(wall, x, y, n, n).to_image(),
                None => {
                    for yy in y.saturating_sub(gap / 2)..(y + n + gap / 2).min(h) {
                        for xx in x.saturating_sub(gap / 2)..(x + n + gap / 2).min(w) {
                            out.put_pixel(xx, yy, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
                        }
                    }
                    image::RgbaImage::from_pixel(n, n, image::Rgba([rgb[0], rgb[1], rgb[2], 255]))
                }
            };
            live(&mut r, doc, *look, n, &crop, &mut out, x, y);
        }
    }
    out.save(&args[1]).unwrap();
    for (i, (name, _)) in rows.iter().enumerate() {
        println!("row {}: {name}", i + 1);
    }
}
