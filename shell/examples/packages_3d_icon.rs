//! (copied helpers) (IDEA, GParted, Krita, ProtonUp-Qt, Sober, the three S.T.A.L.K.E.R.
//! games, Scrap Mechanic, Stardew Valley), as documents named like the icons the apps ask for, and writes a preview sheet
//! of the default and the dark looks: `app_icons <sheet.png> [save]`.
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

fn pt(cx: f32, cy: f32, rad: f32, deg: f32) -> (f32, f32) {
    let a = deg * PI / 180.0;
    (cx + rad * a.cos(), cy + rad * a.sin())
}

/// A wedge of a disc between two angles (degrees, 0 is the right, clockwise).
fn wedge(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> String {
    let (p0, p1) = (pt(cx, cy, r, a0), pt(cx, cy, r, a1));
    format!("M{cx} {cy} L{:.1} {:.1} A{r} {r} 0 {} 1 {:.1} {:.1} Z", p0.0, p0.1, (a1 - a0 > 180.0) as u8, p1.0, p1.1)
}

/// The three blades of the radiation sign.
fn trefoil(cx: f32, cy: f32, big: f32, small: f32) -> String {
    let mut d = String::new();
    for centre in [-90.0f32, 30.0, 150.0] {
        let (a0, a1) = (centre - 30.0, centre + 30.0);
        let (o0, o1, i0, i1) = (pt(cx, cy, big, a0), pt(cx, cy, big, a1), pt(cx, cy, small, a0), pt(cx, cy, small, a1));
        d += &format!("M{:.1} {:.1} L{:.1} {:.1} A{big} {big} 0 0 1 {:.1} {:.1} L{:.1} {:.1} A{small} {small} 0 0 0 {:.1} {:.1} Z ", i0.0, i0.1, o0.0, o0.1, o1.0, o1.1, i1.0, i1.1, i0.0, i0.1);
    }
    d
}

/// A gear with a hole (even-odd).
fn gear(cx: f32, cy: f32, outer: f32, inner: f32, hole: f32, teeth: u32) -> String {
    let mut pts = Vec::new();
    for t in 0..teeth {
        let base = 360.0 / teeth as f32 * t as f32;
        let w = 360.0 / teeth as f32;
        for (frac, rad) in [(0.08, inner), (0.22, outer), (0.50, outer), (0.64, inner)] {
            pts.push(pt(cx, cy, rad, base + w * frac));
        }
    }
    let ring: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect();
    format!("<path fill-rule=\"evenodd\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"12\" stroke-linejoin=\"round\" d=\"M{} Z M{} {} a{hole} {hole} 0 1 0 {} 0 a{hole} {hole} 0 1 0 {} 0 Z\"/>", ring.join(" L"), cx - hole, cy, 2.0 * hole, -2.0 * hole)
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18 & 63) as usize] as char);
        s.push(T[(n >> 12 & 63) as usize] as char);
        s.push(if c.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        s.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    s
}

fn packages_3d() -> IconDoc {
    let mut d = new_doc("memrium-packages", "#7DB4FF", "#2F5FE0");
    let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
    let shadowed = Glass { shadow_amount: 0.5, ..none };
    let lin = |id: &str, a: &str, b: &str| format!("<linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{a}\"/><stop offset=\"1\" stop-color=\"{b}\"/></linearGradient>");
    let face = |pts: &str, id: &str, a: &str, b: &str| format!("<defs>{}</defs><polygon points=\"{pts}\" fill=\"url(#{id})\" stroke=\"url(#{id})\" stroke-width=\"16\" stroke-linejoin=\"round\"/>", lin(id, a, b));
    let (left, right, top) = ("128,188 256,262 256,404 128,330", "256,262 384,188 384,330 256,404", "256,114 384,188 256,262 128,188");
    let k = 1.22;
    let mut add = |d: &mut IconDoc, name: &str, body: String, g: Glass, scale: f32, off: [f32; 2]| {
        let id = d.next_id;
        d.next_id += 1;
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(Props { glass: g, scale, offset: off, ..Props::default() }) }) });
    };
    let off = [-0.03, -0.04];
    add(&mut d, "box shadow", "<polygon points=\"256,114 384,188 384,330 256,404 128,330 128,188\" fill=\"#6B4318\" stroke=\"#6B4318\" stroke-width=\"16\" stroke-linejoin=\"round\"/>".into(), shadowed, k, off);
    add(&mut d, "left side", face(left, "l", "#CF9350", "#A56626"), none, k, off);
    add(&mut d, "right side", face(right, "r", "#EDB878", "#D29753"), none, k, off);
    add(&mut d, "lid", face(top, "t", "#FBDDA8", "#EDBE7A"), none, k, off);
    add(&mut d, "tape on the lid", "<defs><linearGradient id=\"a\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFDF6\"/><stop offset=\"1\" stop-color=\"#EADFC6\"/></linearGradient></defs><polygon points=\"207,141 337,216 305,234 175,159\" fill=\"url(#a)\" stroke=\"url(#a)\" stroke-width=\"4\" stroke-linejoin=\"round\"/>".into(), none, k, off);
    add(&mut d, "tape on the side", "<defs><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#F7EEDC\"/><stop offset=\"1\" stop-color=\"#D8C9A8\"/></linearGradient></defs><polygon points=\"337,216 337,361 305,380 305,234\" fill=\"url(#b)\" stroke=\"url(#b)\" stroke-width=\"4\" stroke-linejoin=\"round\"/>".into(), none, k, off);
    add(&mut d, "edge light", "<g fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><polyline points=\"128,188 256,262 384,188\" stroke=\"#FFFFFF\" stroke-opacity=\".7\" stroke-width=\"5\"/><polyline points=\"256,114 384,188\" stroke=\"#FFFFFF\" stroke-opacity=\".5\" stroke-width=\"4\"/><line x1=\"256\" y1=\"262\" x2=\"256\" y2=\"404\" stroke=\"#FFE4B8\" stroke-opacity=\".45\" stroke-width=\"4\"/></g>".into(), none, k, off);
    add(&mut d, "gloss", "<defs><radialGradient id=\"g\" cx=\".35\" cy=\".25\" r=\".6\"><stop offset=\"0\" stop-color=\"#FFFFFF\" stop-opacity=\".55\"/><stop offset=\"1\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></radialGradient></defs><polygon points=\"256,114 384,188 256,262 128,188\" fill=\"url(#g)\"/>".into(), none, k, off);
    add(&mut d, "badge", "<defs><linearGradient id=\"c\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#8FC0FF\"/><stop offset=\"1\" stop-color=\"#2D63EA\"/></linearGradient></defs><defs><clipPath id=\"k\"><circle cx=\"392\" cy=\"392\" r=\"86\"/></clipPath><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\" stop-opacity=\".55\"/><stop offset=\"1\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></linearGradient></defs><circle cx=\"392\" cy=\"392\" r=\"86\" fill=\"url(#c)\"/><path clip-path=\"url(#k)\" d=\"M300 392 C300 330 340 300 392 300 C444 300 484 330 484 392 C450 352 334 352 300 392 Z\" fill=\"url(#h)\"/>".into(), shadowed, 1.0, [0.0, 0.0]);
    add(&mut d, "arrow", "<defs><linearGradient id=\"w\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#D6E4FF\"/></linearGradient></defs><polygon points=\"378,348 406,348 406,386 432,386 392,432 352,386 378,386\" fill=\"url(#w)\" stroke=\"url(#w)\" stroke-width=\"8\" stroke-linejoin=\"round\"/>".into(), shadowed, 1.0, [0.0, 0.0]);
    darken(&mut d, &[]);
    plain_tinted(&mut d);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc = packages_3d();
    if args.get(2).is_some_and(|a| a == "save") {
        match icondoc::save_generated(&doc).unwrap() {
            true => println!("saved"),
            false => println!("{}: edited since, not overwritten (the new drawing is in icons-proposed/{}.memicon)", doc.name, doc.name),
        }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 256u32;
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, n + 40, image::Rgba([236, 238, 242, 255]));
    for (k, look) in looks.iter().enumerate() {
        let img = r.render(&doc, *look, n);
        image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20);
    }
    out.save(&args[1]).unwrap();
}
