//! Why a saved icon looks the way it does in the clear looks: `clear_probe <icon name> <out.png> [size]` prints what each layer
//! is in every look and draws the Clear (light, dark) and Default looks over a white, a cream, a red and a black backdrop.
use memrium_de::icondoc::{self, Appearance, Kind, Node};
use memrium_de::iconrender::{effective_props, GlassTune, Renderer};
use std::sync::Arc;

fn show(n: &Node, looks: &[Appearance]) {
    if let Kind::Layer(_) = &n.kind {
        for l in looks {
            let p = effective_props(n, *l);
            println!(
                "  {:10} {:14} vis={} op={:.2} fill={:?} glass={} spec={:.2} blur={:.2} refr={:.2} transl={:.2} shadow={:.2} bevel={:.2}",
                n.name, l.label(), p.visible, p.opacity, p.fill.map(|c| c.map(|v| (v * 100.0).round() / 100.0)), p.glass.enabled, p.glass.specular, p.glass.blur, p.glass.refraction, p.glass.translucency, p.glass.shadow_amount, p.glass.bevel
            );
        }
    }
    for c in n.children() {
        show(c, looks);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc = icondoc::saved_docs().into_iter().find(|d| d.name == args[1]).expect("no such document");
    let n: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(200);
    let looks = [Appearance::Default, Appearance::ClearLight, Appearance::ClearDark];
    println!("== {} bases={:?} clear style {:?}", doc.name, doc.bases, memrium_de::iconrender::clear_style());
    for node in &doc.nodes {
        show(node, &looks);
    }
    let backs: [([u8; 3], &str); 4] = [([255, 255, 255], "white"), ([255, 236, 190], "cream"), ([158, 52, 60], "red"), ([14, 14, 18], "black")];
    let gap = n / 8;
    let (w, h) = ((n + gap) * backs.len() as u32 + gap, (n + gap) * looks.len() as u32 + gap);
    let mut out = image::RgbaImage::new(w, h);
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    for (row, look) in looks.iter().enumerate() {
        for (col, (rgb, _)) in backs.iter().enumerate() {
            let (x, y) = (gap + col as u32 * (n + gap), gap + row as u32 * (n + gap));
            // the cell's own colour all round, so the glass has a plain backdrop to bend
            for yy in y.saturating_sub(gap / 2)..(y + n + gap / 2).min(h) {
                for xx in x.saturating_sub(gap / 2)..(x + n + gap / 2).min(w) {
                    out.put_pixel(xx, yy, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
                }
            }
            r.backdrop = Some(Arc::new(image::imageops::crop_imm(&out, x, y, n, n).to_image()));
            let img = r.render(&doc, *look, n);
            image::imageops::overlay(&mut out, &img, x as i64, y as i64);
        }
    }
    out.save(&args[2]).unwrap();
}
