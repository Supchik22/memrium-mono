//! Four icons of our own programs in the style of the Memrium Endorphin icon (a big dark glossy object with fine detail
//! and an accent colour on a saturated plate): terminal, paint, web, legramium. `endorphin_style <sheet.png> [save]`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use std::f32::consts::PI;

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn glass(specular: f32, translucency: f32) -> Glass {
    Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() }
}

fn flat() -> Glass {
    Glass { enabled: false, ..Glass::default() }
}

fn new_doc(name: &str, top: &str, bottom: &str) -> IconDoc {
    let mut doc = IconDoc::new(name);
    doc.margin = 0.0;
    doc.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: rgb(top), bottom: rgb(bottom), glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() } });
    doc
}

/// A white plate as Apple draws it: pure white at the top fading to a light neutral grey at the bottom, a bright white
/// rim all round (a strong specular) and a soft shadow.
fn white_doc(name: &str) -> IconDoc {
    let mut d = new_doc(name, "#FDFDFD", "#E4E6E4");
    d.background.default.glass = Glass { enabled: true, specular: 1.0, shadow_amount: 0.4, ..Glass::default() };
    d
}

fn add(doc: &mut IconDoc, name: &str, body: &str, g: Glass, opacity: f32, scale: f32, offset: [f32; 2]) {
    let id = doc.next_id;
    doc.next_id += 1;
    let props = Props { glass: g, opacity, scale, offset, ..Props::default() };
    doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(body)).into(), props: Variants::new(props) }) });
}

/// The dark look: the icon's own colours on a black plate.
fn darken(doc: &mut IconDoc, set: &[(&str, &str, f32)]) {
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = set.iter().find(|s| s.0 == n.name) {
            let new = Props { fill: Some(rgb(colour)), opacity: *op, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
}

/// The tinted looks of a picture with detail: no automatic glass on its layers (it washes the contrast out), so the picture
/// is only recoloured.
fn plain_tinted(doc: &mut IconDoc) {
    let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
    for n in &mut doc.nodes {
        let base = n.props().default;
        for look in [Appearance::TintedLight, Appearance::TintedDark] {
            n.props_mut().pin(look, Props { glass: none, ..base });
        }
    }
}


const DARK: &str = "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#2D3140\"/><stop offset=\"1\" stop-color=\"#0A0B10\"/></linearGradient></defs>";

fn none() -> Glass {
    Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() }
}

fn shadowed() -> Glass {
    Glass { shadow_amount: 0.55, ..none() }
}

/// a rim light along the top-left of an object: a white wedge that fades
fn sheen(path: &str) -> String {
    format!("<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\" stop-opacity=\".28\"/><stop offset=\".45\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></linearGradient></defs><path d=\"{path}\" fill=\"url(#h)\"/>")
}

fn terminal() -> IconDoc {
    let mut d = new_doc("memrium-term", "#7BE38A", "#17803F");
    let screen = "M84 64H428A44 44 0 0 1 472 108V404A44 44 0 0 1 428 448H84A44 44 0 0 1 40 404V108A44 44 0 0 1 84 64Z";
    add(&mut d, "screen", &format!("{DARK}<path d=\"{screen}\" fill=\"url(#g)\"/><path d=\"{screen}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".22\" stroke-width=\"4\"/>"), shadowed(), 1.0, 1.0, [0.0, 0.0]);
    let lines: String = (0..22).map(|i| format!("<path d=\"M52 {}H460\"/>", 150 + i * 13)).collect();
    add(&mut d, "scan lines", &format!("<g stroke=\"#FFFFFF\" stroke-opacity=\".05\" stroke-width=\"2\">{lines}</g>"), none(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "title bar", "<path d=\"M84 64H428A44 44 0 0 1 472 108V132H40V108A44 44 0 0 1 84 64Z\" fill=\"#FFFFFF\" fill-opacity=\".09\"/><circle cx=\"90\" cy=\"98\" r=\"11\" fill=\"#FF6B6B\"/><circle cx=\"128\" cy=\"98\" r=\"11\" fill=\"#FFD166\"/><circle cx=\"166\" cy=\"98\" r=\"11\" fill=\"#5BE08A\"/>", none(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "prompt", "<defs><linearGradient id=\"p\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#8CFFB5\"/><stop offset=\"1\" stop-color=\"#25D26B\"/></linearGradient></defs><polyline points=\"100,222 176,288 100,354\" fill=\"none\" stroke=\"url(#p)\" stroke-width=\"30\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><path d=\"M214 366H330\" stroke=\"url(#p)\" stroke-width=\"30\" stroke-linecap=\"round\"/>", none(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "sheen", &sheen(screen), none(), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("screen", "#4A5368", 1.0)]);
    plain_tinted(&mut d);
    d
}

fn paint() -> IconDoc {
    let mut d = new_doc("memrium-paint", "#FFC15A", "#E04F1C");
    let pal = "M256 46C392 46 484 138 484 250C484 336 428 372 366 362C322 355 312 398 338 430C362 460 330 478 268 478C128 478 32 380 32 256C32 128 126 46 256 46Z";
    add(&mut d, "palette", &format!("{DARK}<path d=\"{pal}\" fill=\"url(#g)\"/><path d=\"{pal}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\"0.22\" stroke-width=\"4\"/><circle cx=\"176\" cy=\"378\" r=\"36\" fill=\"#04040A\"/><circle cx=\"176\" cy=\"378\" r=\"36\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".16\" stroke-width=\"3\"/>"), shadowed(), 1.0, 1.0, [0.0, 0.0]);
    let blob = |id: &str, cx: f32, cy: f32, r: f32, a: &str, b: &str| format!("<defs><radialGradient id=\"{id}\" cx=\".35\" cy=\".3\" r=\".8\"><stop offset=\"0\" stop-color=\"{a}\"/><stop offset=\"1\" stop-color=\"{b}\"/></radialGradient></defs><circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"url(#{id})\"/><ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"#FFFFFF\" fill-opacity=\".55\"/>", cx - r * 0.32, cy - r * 0.42, r * 0.36, r * 0.2);
    let blobs = [blob("b1", 150.0, 200.0, 44.0, "#FF8795", "#E02A47"), blob("b2", 246.0, 132.0, 44.0, "#FFE680", "#F2A900"), blob("b3", 352.0, 150.0, 44.0, "#8CF0A8", "#1FB851"), blob("b4", 412.0, 244.0, 42.0, "#8CC4FF", "#2A6FE0"), blob("b5", 112.0, 292.0, 36.0, "#D6A8FF", "#8A3FE0")];
    for (i, b) in blobs.iter().enumerate() {
        add(&mut d, &format!("paint {}", i + 1), b, none(), 1.0, 1.0, [0.0, 0.0]);
    }
    add(&mut d, "sheen", &sheen(pal), none(), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("palette", "#E8742B", 1.0)]);
    plain_tinted(&mut d);
    d
}

fn web() -> IconDoc {
    let mut d = new_doc("memrium-web", "#5BB0FF", "#1442C4");
    add(&mut d, "globe", "<defs><radialGradient id=\"g\" cx=\".38\" cy=\".3\" r=\".85\"><stop offset=\"0\" stop-color=\"#2C3F86\"/><stop offset=\"1\" stop-color=\"#070B24\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"232\" fill=\"url(#g)\"/><circle cx=\"256\" cy=\"256\" r=\"228\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".22\" stroke-width=\"4\"/>", shadowed(), 1.0, 0.98, [0.0, 0.0]);
    let mut g = String::new();
    for k in [0.28f32, 0.56, 0.84] {
        g += &format!("<ellipse cx=\"256\" cy=\"256\" rx=\"{:.1}\" ry=\"226\"/>", 226.0 * k);
    }
    g += "<path d=\"M256 30V482\"/>";
    for dy in [-150.0f32, -75.0, 0.0, 75.0, 150.0] {
        let half = (226.0f32 * 226.0 - dy * dy).sqrt();
        g += &format!("<path d=\"M{:.1} {:.1}H{:.1}\"/>", 256.0 - half, 256.0 + dy, 256.0 + half);
    }
    add(&mut d, "grid", &format!("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".15\" stroke-width=\"2.4\">{g}</g>"), none(), 1.0, 0.98, [0.0, 0.0]);
    add(&mut d, "light", "<defs><radialGradient id=\"w\" cx=\"256\" cy=\"256\" r=\"228\" gradientUnits=\"userSpaceOnUse\"><stop offset=\".4\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/><stop offset=\".7\" stop-color=\"#9DB8FF\" stop-opacity=\".4\"/><stop offset=\"1\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></radialGradient></defs><path d=\"M256 256L96 96A228 228 0 0 1 256 28Z\" fill=\"url(#w)\"/>", none(), 1.0, 0.98, [0.0, 0.0]);
    add(&mut d, "needle north", "<defs><linearGradient id=\"n\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FF9A6B\"/><stop offset=\"1\" stop-color=\"#F2431B\"/></linearGradient></defs><polygon points=\"376,136 280,280 232,232\" fill=\"url(#n)\" stroke=\"url(#n)\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", none(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "needle south", "<polygon points=\"136,376 232,232 280,280\" fill=\"#F3F6FF\" stroke=\"#F3F6FF\" stroke-width=\"8\" stroke-linejoin=\"round\"/><circle cx=\"256\" cy=\"256\" r=\"16\" fill=\"#0A0F2E\" stroke=\"#FFFFFF\" stroke-width=\"5\"/>", none(), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("globe", "#2D5BE0", 1.0)]);
    plain_tinted(&mut d);
    d
}

fn legramium() -> IconDoc {
    let mut d = new_doc("memrium-legramium", "#B49BFF", "#5A2BD4");
    let bubble = "M164 58H348A120 120 0 0 1 468 178V268A120 120 0 0 1 348 388H236L128 470L142 388H164A120 120 0 0 1 44 268V178A120 120 0 0 1 164 58Z";
    add(&mut d, "bubble", &format!("<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#322B55\"/><stop offset=\"1\" stop-color=\"#0B0918\"/></linearGradient></defs><path d=\"{bubble}\" fill=\"url(#g)\"/><path d=\"{bubble}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".22\" stroke-width=\"4\"/>"), shadowed(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "plane", "<defs><linearGradient id=\"f\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#C6D3FF\"/></linearGradient></defs><path d=\"M100 236L412 112L334 352L258 292L212 336L206 262Z\" fill=\"url(#f)\" stroke=\"url(#f)\" stroke-width=\"10\" stroke-linejoin=\"round\"/>", none(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "plane fold", "<path d=\"M206 262L412 112L258 292Z\" fill=\"#7C93E8\" fill-opacity=\".85\" stroke=\"#7C93E8\" stroke-opacity=\".85\" stroke-width=\"6\" stroke-linejoin=\"round\"/>", none(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "sheen", &sheen(bubble), none(), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("bubble", "#7A56F0", 1.0)]);
    plain_tinted(&mut d);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = vec![terminal(), paint(), web(), legramium()];
    if args.get(2).is_some_and(|a| a == "save") {
        for d in &docs {
            match icondoc::save_generated(d).unwrap() { true => {}, false => eprintln!("{}: edited since, not overwritten (the new drawing is in icons-proposed/{}.memicon)", d.name, d.name) }
        }
        println!("saved {}", docs.len());
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let (n, gap) = (220u32, 14u32);
    let mut out = image::RgbaImage::from_pixel(docs.len() as u32 * (n + gap) + gap, 2 * (n + gap) + gap, image::Rgba([70, 80, 100, 255]));
    for (k, doc) in docs.iter().enumerate() {
        for (j, look) in [Appearance::Default, Appearance::Dark].into_iter().enumerate() {
            let img = r.render(doc, look, n);
            image::imageops::overlay(&mut out, &img, (gap + k as u32 * (n + gap)) as i64, (gap + j as u32 * (n + gap)) as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
