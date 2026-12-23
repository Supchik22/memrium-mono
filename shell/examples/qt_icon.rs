//! (helpers copied)
//! Draws the icons of a batch of third-party apps (IDEA, GParted, Krita, ProtonUp-Qt, Sober, the three S.T.A.L.K.E.R.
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


const Q: &str = "M 40,19 v 6 h -4 v 3 h 4 v 8.234376 C 40,41.881434 41.998402,44 45.585938,44 H 50 V 40 H 46.03125 C 44.101676,40 44,38.65947 44,35.835938 V 28 h 6 V 25 H 44 V 19 Z M 24.050782,18.04297 C 16.109896,18.042969 14,22.529412 14,31 c 0,8.470588 2.072781,13.054688 10.050782,13.054688 h 2.265624 l 3.300782,5.64453 3.824218,-1.410156 -3.117188,-5.648438 C 33.292774,41.22886 34,36.647058 34,31 34,22.529412 31.991668,18.042969 24.050782,18.042968 Z M 24.015624,22 C 28.859636,22 30.000012,25.51398 30,31.308594 30,37.103206 28.89634,40 24.015624,40 19.134912,40 18,37.103206 18,31.308594 18,25.51398 19.171617,22 24.015624,22 Z";

fn qt() -> IconDoc {
    let mut d = new_doc("QtIcon", "#2BE283", "#00A649");
    // the same Qt letters as the app's own icon, white frosted glass, big on the green plate
    let body = format!("<path transform=\"translate(256 262) scale(8) translate(-32 -34)\" d=\"{Q}\" stroke=\"#FFFFFF\" stroke-width=\"0.9\" stroke-linejoin=\"round\" fill=\"#FFFFFF\"/>");
    add(&mut d, "Qt", &body, glass(0.8, 0.0), 1.0, 1.3, [0.0, 0.0]);
    darken(&mut d, &[("Qt", "#00D161", 1.0)]);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc = qt();
    if args.get(2).is_some_and(|a| a == "save") {
        icondoc::save(&icondoc::doc_path(&doc.name), &doc).unwrap();
        println!("saved");
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 256u32;
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight, Appearance::TintedDark];
    let mut out = image::RgbaImage::from_pixel(looks.len() as u32 * (n + 12) + 12, n + 24, image::Rgba([120, 90, 110, 255]));
    for (j, look) in looks.into_iter().enumerate() {
        image::imageops::overlay(&mut out, &r.render(&doc, look, n), (12 + j as u32 * (n + 12)) as i64, 12);
    }
    out.save(&args[1]).unwrap();
}
