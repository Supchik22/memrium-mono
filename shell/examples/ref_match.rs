//! How near the glass is to pictures kept as the standard: every `<name>.png` of a folder is drawn again from the library's
//! document of that name, once in each tuning, and the mean and the largest difference are printed (levels of 255).
//! `ref_match <folder of pngs> <sheet.png> <preset name or tuning file>...`
//! The sheet: the standard, then each tuning, a row per icon.
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer, GLASS_PRESETS};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tunes: Vec<(String, GlassTune)> = args[2..]
        .iter()
        .map(|a| {
            let preset = GLASS_PRESETS.iter().find(|p| p.0 == a).map(|p| p.1);
            (a.clone(), preset.unwrap_or_else(|| GlassTune::from_text(&std::fs::read_to_string(a).expect("a preset or a file"))))
        })
        .collect();
    let mut pngs: Vec<_> = std::fs::read_dir(&args[0]).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    pngs.sort();
    let mut rows = Vec::new();
    let mut sums = vec![(0.0f64, 0u32); tunes.len()];
    for png in &pngs {
        let name = png.file_stem().unwrap().to_string_lossy().to_string();
        let Some(doc) = icondoc::load(&icondoc::docs_dir().join(format!("{name}.memicon"))).ok() else {
            println!("{name}: no document");
            continue;
        };
        let want = image::open(png).unwrap().to_rgba8();
        let mut row = vec![want.clone()];
        let mut line = format!("{name:45}");
        for (k, (_, tune)) in tunes.iter().enumerate() {
            let mut r = Renderer::new();
            r.tune = *tune;
            let got = r.render(&doc, Appearance::Default, want.width());
            // (compared as they are seen, over grey: under a clear pixel the colour means nothing)
            let over = |p: &image::Rgba<u8>, c: usize| p[c] as f64 * p[3] as f64 / 255.0 + 128.0 * (1.0 - p[3] as f64 / 255.0);
            let (mut sum, mut most) = (0.0, 0.0f64);
            for (a, b) in want.pixels().zip(got.pixels()) {
                for c in 0..3 {
                    let d = (over(a, c) - over(b, c)).abs();
                    sum += d;
                    most = most.max(d);
                }
            }
            let mean = sum / (want.width() * want.height() * 3) as f64;
            sums[k] = (sums[k].0 + mean, sums[k].1 + 1);
            line += &format!("  {mean:6.2} /{most:4.0}");
            row.push(got);
        }
        println!("{line}");
        rows.push(row);
    }
    for ((name, _), (sum, count)) in tunes.iter().zip(&sums) {
        println!("mean of {count}: {:.3}  {name}", sum / *count as f64);
    }
    let n = 256;
    let mut sheet = image::RgbaImage::from_pixel(n * (tunes.len() as u32 + 1), n * rows.len() as u32, image::Rgba([240, 240, 242, 255]));
    for (y, row) in rows.iter().enumerate() {
        for (x, img) in row.iter().enumerate() {
            image::imageops::overlay(&mut sheet, img, (x as u32 * n) as i64, (y as u32 * n) as i64);
        }
    }
    sheet.save(&args[1]).unwrap();
}
