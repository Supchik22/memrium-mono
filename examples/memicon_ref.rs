//! Contact sheet to compare how a saved icon document is drawn: processor | graphics card | the picture in the theme.
//! `memicon_ref <out.png> <doc.memicon>...`

use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = &args[0];
    let n = 256u32;
    if args.get(1).map(String::as_str) == Some("--grid") {
        // every document as the graphics card draws it, in a grid
        let (side, cols) = (176u32, 8u32);
        let docs = &args[2..];
        let rows = (docs.len() as u32).div_ceil(cols);
        let mut sheet = image::RgbaImage::from_pixel(side * cols, (side + 8) * rows, image::Rgba([235, 235, 238, 255]));
        let mut gpu = Renderer::new();
        gpu.tune = GlassTune::load();
        for (i, p) in docs.iter().enumerate() {
            let Ok(doc) = icondoc::load(std::path::Path::new(p)) else { continue };
            let img = gpu.render(&doc, Appearance::Default, side);
            image::imageops::overlay(&mut sheet, &img, ((i as u32 % cols) * side) as i64, ((i as u32 / cols) * (side + 8)) as i64);
        }
        sheet.save(out).unwrap();
        return;
    }
    if args.get(1).map(String::as_str) == Some("--diff") {
        // how far the processor's picture is from the card's: the box where the picture is visible, and the mean difference
        let mut cpu = Renderer::new();
        cpu.cpu = true;
        cpu.tune = GlassTune::load();
        let mut gpu = Renderer::new();
        gpu.tune = GlassTune::load();
        let bbox = |im: &image::RgbaImage| {
            let (mut x0, mut x1, mut y0, mut y1) = (n, 0, n, 0);
            for (x, y, p) in im.enumerate_pixels() {
                if p[3] > 128 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
            (x0, x1, y0, y1)
        };
        for p in &args[2..] {
            let Ok(doc) = icondoc::load(std::path::Path::new(p)) else { continue };
            let (a, b) = (cpu.render_cpu(&doc, Appearance::Default, n), gpu.render(&doc, Appearance::Default, n));
            let d: f64 = a.pixels().zip(b.pixels()).map(|(p, q)| (0..4).map(|i| (p[i] as f64 - q[i] as f64).abs()).sum::<f64>() / 4.0).sum::<f64>() / (n * n) as f64;
            println!("{:40} cpu {:?} gpu {:?} diff {d:.2}", doc.name, bbox(&a), bbox(&b));
        }
        return;
    }
    let docs = &args[1..];
    let mut sheet = image::RgbaImage::from_pixel(n * 3 + 40, (n + 10) * docs.len() as u32, image::Rgba([235, 235, 238, 255]));
    let mut cpu = Renderer::new();
    cpu.cpu = true;
    cpu.tune = GlassTune::load();
    let mut gpu = Renderer::new();
    gpu.tune = GlassTune::load();
    for (i, p) in docs.iter().enumerate() {
        let Ok(doc) = icondoc::load(std::path::Path::new(p)) else { eprintln!("cannot read {p}"); continue };
        let y = (i as u32 * (n + 10)) as i64;
        image::imageops::overlay(&mut sheet, &cpu.render_cpu(&doc, Appearance::Default, n), 0, y);
        image::imageops::overlay(&mut sheet, &gpu.render(&doc, Appearance::Default, n), n as i64 + 20, y);
        let theme = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/icons/Memrium-Icons/256x256/apps").join(format!("{}.png", doc.name));
        if let Ok(t) = image::open(&theme) {
            image::imageops::overlay(&mut sheet, &t.to_rgba8(), 2 * n as i64 + 40, y);
        }
    }
    sheet.save(out).unwrap();
}
