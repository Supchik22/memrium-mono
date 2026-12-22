//! White icons on a white desktop: the Clear (light) look of some icons in each clear style, as the shell draws it live, over a white
//! backdrop and over a wallpaper, plus `Auto`: Frost that turns its symbols into dark ink where the backdrop is light (a prototype of the
//! recolouring in `iconrender::frost_ink`, nothing of the renderer or of any document is changed).
//! `clear_light_demo <out.png> [wallpaper path] [size]`
use memrium_de::icondoc::{self, Appearance, IconDoc};
use memrium_de::iconrender::{frost_ink, plate_fit, ClearStyle, load_tune, GlassTune, Renderer};
use std::sync::Arc;

const NAMES: [&str; 11] = ["memrium-blink", "brave-browser", "preferences-system", "discord", "lmms", "kdenlive", "nix-snowflake", "ai.storyteller.deckcraft", "ai.storyteller.cadcraft", "kate", "kwrite"];

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Style(ClearStyle),
    Auto,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Frost's symbol colour, but dark ink over a light backdrop: the symbol is a deep shade of the backdrop's hue (the light parts of
/// the artwork a little lighter than the dark ones), faded in as the backdrop gets lighter than 0.62 and complete at 0.82.
fn auto_ink(back: [f32; 3], lum: f32) -> [f32; 3] {
    let normal = frost_ink(back, lum, false);
    let bl = 0.299 * back[0] + 0.587 * back[1] + 0.114 * back[2];
    let k = smooth((bl - 0.62) / 0.20);
    if k <= 0.0 {
        return normal;
    }
    let m = back[0].max(back[1]).max(back[2]).max(0.05);
    let n = back.map(|v| v / m);
    let g = 0.299 * n[0] + 0.587 * n[1] + 0.114 * n[2];
    let hue = n.map(|v| (g + (v - g) * 1.25).clamp(0.0, 1.0));
    let l = ((lum - 0.5) / 0.5).clamp(0.0, 1.0);
    let ink = hue.map(|h| h * (0.30 + 0.32 * l));
    [0, 1, 2].map(|i| normal[i] + (ink[i] - normal[i]) * k)
}

fn cell(r: &mut Renderer, doc: &IconDoc, row: Row, n: u32, crop: &image::RgbaImage, out: &mut image::RgbaImage, x: u32, y: u32) {
    let look = Appearance::ClearLight;
    let style = match row {
        Row::Style(s) => s,
        Row::Auto => ClearStyle::Frost,
    };
    r.tune = GlassTune { clear: style, colour_clear: style == ClearStyle::Colour, ..load_tune() };
    let frosted = image::imageops::blur(crop, n as f32 / 18.0);
    let mut sum = [0.0f32; 3];
    for p in crop.pixels() {
        for i in 0..3 {
            sum[i] += p[i] as f32 / 255.0;
        }
    }
    let back = sum.map(|v| v / (n * n) as f32);
    let tint = style.plate_tint(false);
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
    r.bare = false;
    if style.follows_backdrop() {
        for p in img.pixels_mut().filter(|p| p[3] != 0) {
            let lum = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
            let c = if row == Row::Auto { auto_ink(back, lum) } else { frost_ink(back, lum, false) };
            for i in 0..3 {
                p[i] = (c[i] * 255.0) as u8;
            }
        }
    }
    image::imageops::overlay(out, &img, x as i64, y as i64);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(96);
    let wall_path = args.get(2).cloned().unwrap_or_else(|| format!("{}/Pictures/Wallpapers/Strata Pink.parallax", std::env::var("HOME").unwrap_or_default()));
    let docs = icondoc::saved_docs();
    let picked: Vec<&IconDoc> = NAMES.iter().filter_map(|nm| docs.iter().find(|d| d.name == *nm)).collect();
    let rows = [Row::Style(ClearStyle::Frost), Row::Style(ClearStyle::Contrast), Row::Style(ClearStyle::Ink), Row::Style(ClearStyle::Colour), Row::Auto];
    let gap = n / 8;
    let block = (n + gap) * rows.len() as u32 + gap;
    let w = (n + gap) * picked.len() as u32 + gap;
    let wall = memrium_de::wallpapers::load(std::path::Path::new(&wall_path), 2400).expect("wallpaper");
    let wall = image::DynamicImage::ImageRgba8(wall).resize_to_fill(w, block, image::imageops::FilterType::Triangle).to_rgba8();
    let white = image::RgbaImage::from_pixel(w, block, image::Rgba([247, 250, 255, 255]));
    let mut out = image::RgbaImage::new(w, block * 2);
    image::imageops::replace(&mut out, &white, 0, 0);
    image::imageops::replace(&mut out, &wall, 0, block as i64);
    let mut r = Renderer::new();
    for (b, back) in [&white, &wall].into_iter().enumerate() {
        for (ri, row) in rows.iter().enumerate() {
            for (k, doc) in picked.iter().enumerate() {
                let (x, y) = (gap + k as u32 * (n + gap), gap + ri as u32 * (n + gap));
                let crop = image::imageops::crop_imm(back, x, y, n, n).to_image();
                cell(&mut r, doc, *row, n, &crop, &mut out, x, y + b as u32 * block);
            }
        }
    }
    out.save(&args[1]).unwrap();
    println!("rows: Frost (now), Contrast, Ink, Colour, Auto (prototype); blocks: white, wallpaper; {} icons", picked.len());
}
