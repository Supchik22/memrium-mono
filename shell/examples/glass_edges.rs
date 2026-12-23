//! The two edge settings of the glass side by side: the exterior light (the edge lit on its outer side too, Icon Composer's
//! "Exterior" specular) down the rows, the coloured fringe of a lens across the columns, on a glass rook over a board and on a
//! lens over colour swatches.
//!
//! `glass_edges <out.png> [dark]` draws the sheet; `glass_edges diff <a.png> <b.png>` says how far two pictures differ
//! (to compare the processor with the card: `MEMRIUM_ICONS_CPU=1` and `MEMRIUM_ICONS_ANY_GPU=1`).
use memrium_de::icondoc::{Appearance, Background, Blend, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn plate(name: &str, top: [f32; 3], bottom: [f32; 3]) -> IconDoc {
    let mut d = IconDoc::new(name);
    d.background.default = Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() } };
    d
}

fn add(d: &mut IconDoc, name: &str, body: String, props: Props) {
    let id = d.next_id;
    d.next_id += 1;
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(props) }) });
}

fn checks(n: u32, fill: &str) -> String {
    let c = 512.0 / n as f32;
    let mut d = String::new();
    for i in 0..n {
        for j in 0..n {
            if (i + j) % 2 == 1 {
                d += &format!("M{} {}h{c}v{c}h-{c}Z", i as f32 * c, j as f32 * c);
            }
        }
    }
    format!("<path d=\"{d}\" fill=\"{fill}\"/>")
}

const ROOK: &str = "M168 392H344A18 18 0 0 1 362 410V418A18 18 0 0 1 344 436H168A18 18 0 0 1 150 418V410A18 18 0 0 1 168 392ZM190 362H322A12 12 0 0 1 334 374V384A12 12 0 0 1 322 396H190A12 12 0 0 1 178 384V374A12 12 0 0 1 190 362ZM198 366L212 236H300L314 366ZM178 120H218V160H238V120H274V160H294V120H334V214Q334 240 308 240H204Q178 240 178 214Z";

fn print() -> Props {
    Props { glass: Glass { enabled: false, ..Glass::default() }, blend: Blend::Multiply, ..Props::default() }
}

fn rook(exterior: f32, fringe: f32) -> IconDoc {
    let mut d = plate("rook", [1.0, 0.42, 0.40], [0.78, 0.10, 0.14]);
    add(&mut d, "squares", checks(6, "#B86A6E"), print());
    let g = Glass { enabled: true, specular: 1.0, blur: 0.1, refraction: 1.0, translucency: 0.4, shadow_amount: 0.45, bevel: 0.0, exterior, fringe, ..Glass::default() };
    add(&mut d, "rook", format!("<path d=\"{ROOK}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"6\" stroke-linejoin=\"round\"/>"), Props { glass: g, opacity: 0.9, ..Props::default() });
    d
}

fn lens(exterior: f32, fringe: f32) -> IconDoc {
    let mut d = plate("lens", [0.97, 0.97, 0.98], [0.86, 0.87, 0.9]);
    let colours = ["#FF3B30", "#FF9500", "#FFCC00", "#34C759", "#0A84FF", "#AF52DE"];
    let mut stripes = String::new();
    for (k, c) in colours.iter().enumerate() {
        stripes += &format!("<rect x=\"{}\" y=\"96\" width=\"54\" height=\"320\" rx=\"14\" fill=\"{c}\"/>", 90.0 + k as f32 * 56.0);
    }
    add(&mut d, "swatches", stripes, Props { glass: Glass { enabled: true, specular: 0.4, shadow_amount: 0.2, ..Glass::default() }, ..Props::default() });
    let g = Glass { enabled: true, specular: 1.0, blur: 0.05, refraction: 1.0, translucency: 0.9, shadow_amount: 0.5, exterior, fringe, ..Glass::default() };
    add(&mut d, "lens", "<circle cx=\"236\" cy=\"236\" r=\"124\" fill=\"#FFFFFF\"/><path d=\"M318 318L410 410\" stroke=\"#FFFFFF\" stroke-width=\"52\" stroke-linecap=\"round\"/>".into(), Props { glass: g, opacity: 0.55, ..Props::default() });
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "diff") {
        let (a, b) = (image::open(&args[2]).unwrap().to_rgba8(), image::open(&args[3]).unwrap().to_rgba8());
        let (mut worst, mut sum, mut over) = (0u8, 0u64, 0usize);
        for (p, q) in a.pixels().zip(b.pixels()) {
            for k in 0..4 {
                let d = p[k].abs_diff(q[k]);
                worst = worst.max(d);
                sum += d as u64;
                over += (d > 8) as usize;
            }
        }
        println!("largest difference {worst}, mean {:.3}, channels off by more than 8: {over}", sum as f64 / (a.len() as f64));
        return;
    }
    let look = if args.get(2).is_some_and(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let mut r = Renderer::new();
    r.tune = load_tune();
    if args.iter().any(|a| a == "zoom") {
        // the top of the rook, big: none, exterior, fringe, both
        let n = 900u32;
        let mut out = image::RgbaImage::from_pixel(4 * 460, 460, image::Rgba([236, 236, 240, 255]));
        for (k, (e, f)) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().enumerate() {
            let img = r.render(&rook(*e, *f), look, n);
            let part = image::imageops::crop_imm(&img, 260, 160, 440, 440).to_image();
            image::imageops::overlay(&mut out, &part, k as i64 * 460 + 10, 10);
        }
        out.save(&args[1]).unwrap();
        return;
    }
    let steps = [0.0f32, 0.5, 1.0];
    let (n, gap) = (300u32, 30u32);
    let mut out = image::RgbaImage::from_pixel(3 * (n + gap) + gap, 6 * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (row, make) in [rook as fn(f32, f32) -> IconDoc, lens].iter().enumerate() {
        for (i, ext) in steps.iter().enumerate() {
            for (j, fr) in steps.iter().enumerate() {
                let img = r.render(&make(*ext, *fr), look, n);
                let (x, y) = (gap + j as u32 * (n + gap), gap + (row as u32 * 3 + i as u32) * (n + gap));
                image::imageops::overlay(&mut out, &img, x as i64, y as i64);
            }
        }
    }
    out.save(&args[1]).unwrap();
}
