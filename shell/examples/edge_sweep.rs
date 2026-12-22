//! How the sharpness knobs change the outline of the plate: the same documents (rows) in several tunings (columns).
//! `edge_sweep <out.png> <doc.memicon>...`; `TUNES=<file>:<file>` compares tunings kept in files instead (`icon-glass`'s format)
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{load_tune, GlassTune, Renderer};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let base = load_tune();
    let files = std::env::var("TUNES").unwrap_or_default();
    let mut variants: Vec<(&str, GlassTune)> = vec![
        ("now", base),
        ("edge_sharp 2.5", GlassTune { edge_sharp: 2.5, ..base }),
        ("+ soft_light 1.5", GlassTune { edge_sharp: 2.5, soft_light: 1.5, ..base }),
        ("+ sharp 2.4, width .7", GlassTune { edge_sharp: 2.5, soft_light: 1.5, sharp: 2.4, edge_width: 0.7, ..base }),
        ("+ edge_glow .4", GlassTune { edge_sharp: 2.5, soft_light: 1.5, sharp: 2.4, edge_width: 0.7, edge_glow: 0.4, ..base }),
    ];
    if !files.is_empty() {
        variants = files.split(':').map(|f| (f, GlassTune::from_text(&std::fs::read_to_string(f).unwrap()))).collect();
    }
    let n = std::env::var("SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(256u32);
    let docs = &args[1..];
    let mut sheet = image::RgbaImage::from_pixel(n * variants.len() as u32, n * docs.len() as u32, image::Rgba([232, 232, 236, 255]));
    for (c, (label, tune)) in variants.iter().enumerate() {
        println!("column {c}: {label}");
        let mut r = Renderer::new();
        r.tune = *tune;
        for (row, p) in docs.iter().enumerate() {
            let Ok(doc) = icondoc::load(std::path::Path::new(p)) else { continue };
            image::imageops::overlay(&mut sheet, &r.render(&doc, Appearance::Default, n), (c as u32 * n) as i64, (row as u32 * n) as i64);
        }
    }
    sheet.save(&args[0]).unwrap();
    // the top left corner of the third document, four times larger, one column per tuning
    if docs.len() >= 3 {
        let mut zoom = image::RgbaImage::new(384 * variants.len() as u32, 384);
        for c in 0..variants.len() as u32 {
            let crop = image::imageops::crop_imm(&sheet, c * n, 2 * n, 96, 96).to_image();
            let big = image::imageops::resize(&crop, 384, 384, image::imageops::FilterType::Nearest);
            image::imageops::overlay(&mut zoom, &big, (c * 384) as i64, 0);
        }
        zoom.save(args[0].replace(".png", "_zoom.png")).unwrap();
    }
}
