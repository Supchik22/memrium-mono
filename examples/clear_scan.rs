//! Which saved icons lose their detail in the Clear looks the way Brave did: two layers that lie over each other and differ in
//! colour, but come out of the clear treatment (`treat`: lightness only) as the same shade. Read-only.
//! `clear_scan [sheet.png]` prints the list (worst first) and, when asked, draws the worst ones as the shell draws them live.
use memrium_de::icondoc::{self, Appearance, IconContext, IconDoc, Kind};
use memrium_de::iconrender::{effective_props, frost_ink, plate_fit, ClearStyle, GlassTune, Renderer};
use std::sync::Arc;

const N: u32 = 64;

struct Stat {
    area: f32,
    shade: f32,
    colour: [f32; 3],
    alpha: Vec<f32>,
}

fn stat(img: &image::RgbaImage) -> Option<Stat> {
    let (mut area, mut sum, mut col) = (0.0f32, 0.0f32, [0.0f32; 3]);
    let mut alpha = Vec::with_capacity((N * N) as usize);
    for p in img.pixels() {
        let a = p[3] as f32 / 255.0;
        alpha.push(a);
        if a > 0.5 {
            area += 1.0;
            sum += (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
            for k in 0..3 {
                col[k] += p[k] as f32 / 255.0;
            }
        }
    }
    (area >= 8.0).then(|| Stat { area, shade: sum / area, colour: col.map(|v| v / area), alpha })
}

/// How badly the layers of `doc` run together in `look`: (score, the two layers' names)
fn merge(r: &mut Renderer, doc: &IconDoc, look: Appearance) -> Option<(f32, String)> {
    let mut stats: Vec<(String, Stat, Stat)> = Vec::new();
    for node in doc.layers() {
        let Kind::Layer(layer) = &node.kind else { continue };
        let (pc, pd) = (effective_props(node, look), effective_props(node, Appearance::Default));
        if !pc.visible || pc.opacity < 0.2 {
            continue;
        }
        // (what the layer is in the clear look, and what colour it has before that)
        let treated = r.raster(layer, &pc, doc, look, N);
        let plain = r.raster(layer, &pd, doc, Appearance::Default, N);
        if let (Some(t), Some(p)) = (stat(&treated), stat(&plain)) {
            stats.push((node.name.clone(), t, p));
        }
    }
    let mut worst: Option<(f32, String)> = None;
    for i in 0..stats.len() {
        for j in i + 1..stats.len() {
            let (a, b) = (&stats[i], &stats[j]);
            let small = a.1.area.min(b.1.area);
            if small < 0.02 * (N * N) as f32 {
                continue;
            }
            let overlap = a.1.alpha.iter().zip(&b.1.alpha).filter(|(x, y)| **x > 0.5 && **y > 0.5).count() as f32 / small;
            let dist = (0..3).map(|k| (a.2.colour[k] - b.2.colour[k]).powi(2)).sum::<f32>().sqrt();
            let shade = (a.1.shade - b.1.shade).abs();
            // the pictures ran together: they lie over each other, were apart in colour and are the same shade now
            if overlap >= 0.25 && dist >= 0.25 && shade <= 0.05 {
                let score = overlap.min(1.0) * dist * (1.0 - shade / 0.05) * (small / (N * N) as f32).sqrt();
                if worst.as_ref().is_none_or(|w| score > w.0) {
                    worst = Some((score, format!("{} / {}", a.0, b.0)));
                }
            }
        }
    }
    worst
}

fn live(r: &mut Renderer, doc: &IconDoc, look: Appearance, n: u32, back: [u8; 3], out: &mut image::RgbaImage, x: u32, y: u32) {
    let dark = look == Appearance::ClearDark;
    let crop = image::RgbaImage::from_pixel(n, n, image::Rgba([back[0], back[1], back[2], 255]));
    let tint = ClearStyle::Frost.plate_tint(dark);
    let side = n as f32 * plate_fit();
    let (c, rad) = (n as f32 / 2.0, side * 0.24);
    for (px, py, p) in crop.enumerate_pixels() {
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
    r.backdrop = Some(Arc::new(crop));
    let mut img = r.render(doc, look, n);
    r.bare = false;
    let b = back.map(|v| v as f32 / 255.0);
    for p in img.pixels_mut().filter(|p| p[3] != 0) {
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
    let docs: Vec<IconDoc> = icondoc::saved_docs().into_iter().filter(|d| d.context == IconContext::App).collect();
    let mut r = Renderer::new();
    r.tune = GlassTune { clear: ClearStyle::Frost, colour_clear: false, ..GlassTune::load() };
    let mut hits: Vec<(f32, String, String, &IconDoc)> = Vec::new();
    let mut own = 0;
    for d in &docs {
        // (a clear look drawn from another look is that look's picture: its layers are not looked at here)
        let mut worst: Option<(f32, String)> = None;
        for look in [Appearance::ClearLight, Appearance::ClearDark] {
            if d.source(look).0 != look {
                continue;
            }
            own += 1;
            if let Some(m) = merge(&mut r, d, look) {
                if worst.as_ref().is_none_or(|w| m.0 > w.0) {
                    worst = Some(m);
                }
            }
        }
        if let Some((score, layers)) = worst {
            hits.push((score, d.name.clone(), layers, d));
        }
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{} app documents ({} clear looks of their own), {} with layers that run together:", docs.len(), own, hits.len());
    for (score, name, layers, _) in &hits {
        println!("{score:6.3}  {name:48} {layers}");
    }
    if let Some(path) = args.get(1) {
        let shown: Vec<_> = hits.iter().take(24).collect();
        let (n, gap, cols) = (112u32, 14u32, 6usize);
        let rows = shown.len().div_ceil(cols) as u32;
        let (w, h) = (cols as u32 * 2 * (n + gap) + gap, rows * (n + gap) + gap);
        let back = [150u8, 175, 235];
        let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba([back[0], back[1], back[2], 255]));
        let mut plain = Renderer::new();
        plain.tune = GlassTune::load();
        for (i, (_, _, _, d)) in shown.iter().enumerate() {
            let (cx, cy) = ((i % cols) as u32 * 2, (i / cols) as u32);
            let (x, y) = (gap + cx * (n + gap), gap + cy * (n + gap));
            image::imageops::overlay(&mut out, &plain.render(d, Appearance::Default, n), x as i64, y as i64);
            live(&mut r, d, Appearance::ClearLight, n, back, &mut out, x + n + gap, y);
        }
        out.save(path).unwrap();
    }
}
