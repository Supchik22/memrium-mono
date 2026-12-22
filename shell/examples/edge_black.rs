//! The outline of the plate on black, as in a reference screenshot: the same document in several tunings, drawn at
//! 216 px on black, the top left corner six times larger, plus the whole icon. `edge_black <out.png> <doc.memicon>`
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{load_tune, GlassTune, Renderer};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let b = load_tune();
    let variants: Vec<(&str, GlassTune)> = vec![
        ("now", b),
        ("glow 0", GlassTune { edge_glow: 0.0, ..b }),
        ("glow 0, soft .3", GlassTune { edge_glow: 0.0, soft_light: 0.3, ..b }),
        ("glow 0, soft .3, width .4, sharp 3", GlassTune { edge_glow: 0.0, soft_light: 0.3, edge_width: 0.4, edge_sharp: 3.0, ..b }),
        ("+ rim .5, shadow .5", GlassTune { edge_glow: 0.0, soft_light: 0.3, edge_width: 0.4, edge_sharp: 3.0, rim: 0.5, shadow: 0.5, ..b }),
    ];
    for (l, _) in &variants {
        println!("{l}");
    }
    let doc = icondoc::load(std::path::Path::new(&args[1])).unwrap();
    let n = 216u32;
    let mut sheet = image::RgbaImage::from_pixel(n * variants.len() as u32, n + 384, image::Rgba([0, 0, 0, 255]));
    for (c, (_, t)) in variants.iter().enumerate() {
        let mut r = Renderer::new();
        r.tune = *t;
        let img = r.render(&doc, Appearance::Default, n);
        let mut on_black = image::RgbaImage::from_pixel(n, n, image::Rgba([0, 0, 0, 255]));
        image::imageops::overlay(&mut on_black, &img, 0, 0);
        image::imageops::overlay(&mut sheet, &on_black, (c as u32 * n) as i64, 0);
        let crop = image::imageops::crop_imm(&on_black, 0, 0, 64, 64).to_image();
        let big = image::imageops::resize(&crop, 216, 216, image::imageops::FilterType::Nearest);
        image::imageops::overlay(&mut sheet, &big, (c as u32 * n) as i64, n as i64 + 4);
    }
    sheet.save(&args[0]).unwrap();
}
