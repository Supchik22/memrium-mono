//! Finds the glass tuning under which our rendering of a document is closest to a reference picture (a screenshot of an
//! icon on black): coordinate descent over the glass knobs, scored by the mean difference over the whole icon.
//! `tune_fit <reference.png> <doc.memicon> <out-tuning-file>` (the file is in the format of `~/.config/memrium/icon-glass`;
//! nothing is applied, copy it over the real one to use it).
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{load_tune, GlassTune, Renderer, PLATE_MARGIN};

fn plate_box(img: &image::RgbaImage) -> (u32, u32, u32, u32) {
    // (the plate's own colour: Tahoe's grey one-pixel outline round it does not count)
    let lit = |p: &image::Rgba<u8>| p[0].max(p[1]).max(p[2]) > 100;
    let mut cols = vec![0u32; img.width() as usize];
    let mut rows = vec![0u32; img.height() as usize];
    for (x, y, p) in img.enumerate_pixels() {
        if lit(p) {
            cols[x as usize] += 1;
            rows[y as usize] += 1;
        }
    }
    let first = |v: &[u32]| v.iter().position(|c| *c > 60).unwrap_or(0) as u32;
    let last = |v: &[u32]| v.iter().rposition(|c| *c > 60).unwrap_or(0) as u32;
    (first(&cols), first(&rows), last(&cols), last(&rows))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let reference = image::open(&args[0]).unwrap().to_rgba8();
    let (x0, y0, x1, y1) = plate_box(&reference);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let n = 384u32;
    let side = (w.max(h) as f32 / (1.0 - 2.0 * PLATE_MARGIN)).round() as u32;
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let mut square = image::RgbaImage::from_pixel(side, side, image::Rgba([0, 0, 0, 255]));
    for y in 0..side {
        for x in 0..side {
            let (sx, sy) = (cx as i64 - side as i64 / 2 + x as i64, cy as i64 - side as i64 / 2 + y as i64);
            if sx >= 0 && sy >= 0 && (sx as u32) < reference.width() && (sy as u32) < reference.height() {
                square.put_pixel(x, y, *reference.get_pixel(sx as u32, sy as u32));
            }
        }
    }
    let theirs = image::imageops::resize(&square, n, n, image::imageops::FilterType::Lanczos3);
    let doc = icondoc::load(std::path::Path::new(&args[1])).unwrap();
    let mut r = Renderer::new();
    let mut score = |t: &GlassTune| -> f64 {
        r.tune = *t;
        r.tune.dress = false;
        let img = r.render(&doc, Appearance::Default, n);
        let mut on_black = image::RgbaImage::from_pixel(n, n, image::Rgba([0, 0, 0, 255]));
        image::imageops::overlay(&mut on_black, &img, 0, 0);
        // the edge band of the plate counts six times as much: the glass edge is thin, and a plain mean never notices it
        let (lo, hi) = ((PLATE_MARGIN * n as f32) as u32, ((0.045 + PLATE_MARGIN) * n as f32) as u32);
        let (mut sum, mut wsum) = (0.0f64, 0.0f64);
        for (x, y, a) in on_black.enumerate_pixels() {
            let b = theirs.get_pixel(x, y);
            let d = (0..3).map(|i| (a[i] as f64 - b[i] as f64).abs()).sum::<f64>() / 3.0;
            let dist = x.min(y).min(n - 1 - x).min(n - 1 - y);
            let w = if dist >= lo.saturating_sub(2) && dist <= hi { 6.0 } else { 1.0 };
            sum += d * w;
            wsum += w;
        }
        sum / wsum
    };
    // the knobs: name, getter/setter, lowest, highest
    type Knob = (&'static str, fn(&mut GlassTune) -> &mut f32, f32, f32);
    let knobs: Vec<Knob> = vec![
        ("light", |t| &mut t.light, 180.0, 330.0),
        ("sharp", |t| &mut t.sharp, 0.25, 2.5),
        ("edge_line", |t| &mut t.edge_line, 0.0, 6.0),
        ("edge_width", |t| &mut t.edge_width, 0.2, 8.0),
        ("edge_sharp", |t| &mut t.edge_sharp, 0.2, 4.0),
        ("soft_light", |t| &mut t.soft_light, 0.0, 12.0),
        ("rim", |t| &mut t.rim, 0.0, 4.0),
        ("sheen", |t| &mut t.sheen, 0.0, 8.0),
        ("shadow", |t| &mut t.shadow, 0.0, 2.0),
        ("shadow_soft", |t| &mut t.shadow_soft, 0.2, 4.0),
        ("shadow_dist", |t| &mut t.shadow_dist, 0.0, 3.0),
        ("inner_bend", |t| &mut t.inner_bend, 0.0, 3.0),
        ("lens_width", |t| &mut t.lens_width, 0.2, 3.0),
        ("refraction", |t| &mut t.refraction, 0.0, 2.0),
        ("edge_glow", |t| &mut t.edge_glow, 0.0, 2.0),
        ("corner", |t| &mut t.corner, 0.6, 1.6),
        ("hue_mix", |t| &mut t.hue_mix, 0.0, 1.0),
        ("edge_dark", |t| &mut t.edge_dark, 0.0, 6.0),
        ("inner_dark", |t| &mut t.inner_dark, 0.0, 6.0),
    ];
    let mut best = load_tune();
    if best.hue_mix == 0.0 {
        best.hue_mix = 1.0;
        best.edge_dark = 0.5;
        best.edge_line = 3.5;
    }
    let mut best_score = score(&best);
    println!("start: {best_score:.3}");
    let mut step = 0.5f32;
    for round in 0..8 {
        let mut improved = false;
        for (name, get, lo, hi) in &knobs {
            let cur = *get(&mut best);
            let mut pick: Option<(f32, f64)> = None;
            for cand in [cur * (1.0 + step), cur / (1.0 + step), cur + (hi - lo) * step * 0.2, cur - (hi - lo) * step * 0.2] {
                let cand = cand.clamp(*lo, *hi);
                if (cand - cur).abs() < 1e-4 {
                    continue;
                }
                let mut t = best;
                *get(&mut t) = cand;
                let s = score(&t);
                if s < pick.map_or(best_score - 1e-4, |p| p.1) {
                    pick = Some((cand, s));
                }
            }
            if let Some((cand, s)) = pick {
                println!("round {round}: {name} {cur:.3} -> {cand:.3}   {best_score:.3} -> {s:.3}");
                *get(&mut best) = cand;
                best_score = s;
                improved = true;
            }
        }
        if !improved {
            step *= 0.5;
        }
    }
    println!("final: {best_score:.3}");
    std::fs::write(&args[2], best.to_text()).unwrap();
}
