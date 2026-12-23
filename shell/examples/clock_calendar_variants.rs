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



const W: &str = "stroke=\"#FFFFFF\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"";



fn g() -> Glass { glass(0.8, 0.0) }

/// a plate (or a white one) and glass shapes, each with the colour it takes in the dark look
fn mk(mut d: IconDoc, shapes: &[(&str, &str)], scale: f32) -> IconDoc {
    let mut set: Vec<(String, String)> = vec![];
    for (i, (sh, dark)) in shapes.iter().enumerate() {
        let n = format!("s{i}");
        add(&mut d, &n, sh, g(), 1.0, scale, [0.0; 2]);
        set.push((n, dark.to_string()));
    }
    let refs: Vec<(&str, &str, f32)> = set.iter().map(|(n, c)| (n.as_str(), c.as_str(), 1.0)).collect();
    darken(&mut d, &refs);
    d
}

fn st(w: u32) -> String { format!("stroke-width=\"{w}\" stroke=\"#FFFFFF\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"") }
fn sc(w: u32, c: &str) -> String { format!("stroke-width=\"{w}\" stroke=\"{c}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"") }

fn clocks() -> Vec<IconDoc> {
    let hands = |w: u32, c: &str| format!("<path d=\"M256 256V150M256 256L330 300\" {}/>", sc(w, c));
    vec![
        // 1 ring and two hands
        mk(new_doc("c1", "#5BB0FF", "#1442C4"), &[(&format!("<circle cx=\"256\" cy=\"256\" r=\"158\" {}/>", st(28)), "#5BA8FF"), (&hands(30, "#FFFFFF"), "#5BA8FF")], 1.1),
        // 2 white disc, plate-coloured hands
        mk(new_doc("c2", "#6FD6C4", "#12756A"), &[("<circle cx=\"256\" cy=\"256\" r=\"176\" fill=\"#FFFFFF\"/>", "#3FE0C8"), (&hands(28, "#12756A"), "#0B0C0F")], 1.08),
        // 3 ring with four ticks
        mk(new_doc("c3", "#FFB45C", "#E5611A"), &[(&format!("<circle cx=\"256\" cy=\"256\" r=\"170\" {}/>", st(24)), "#FF9A3D"), (&format!("<path d=\"M256 112V140M256 372V400M112 256H140M372 256H400\" {}/>", st(24)), "#FF9A3D"), (&format!("<path d=\"M256 256V170M256 256L318 292\" {}/>", st(28)), "#FF9A3D")], 1.05),
        // 4 hands only, big
        mk(new_doc("c4", "#8B7BFF", "#3A2BB5"), &[(&format!("<path d=\"M256 256V110M256 256L368 330\" {}/>", st(50)), "#9A8CFF"), ("<circle cx=\"256\" cy=\"256\" r=\"34\" fill=\"#FFFFFF\"/>", "#9A8CFF")], 1.1),
        // 5 progress ring (three quarters) and hands, dark plate
        mk(new_doc("c5", "#3A3F4C", "#12141A"), &[(&format!("<path d=\"M256 98A158 158 0 1 1 98 256\" {}/>", st(26)), "#FFFFFF"), (&hands(28, "#FFFFFF"), "#FFFFFF")], 1.1),
        // 6 white plate, grey ring, red second hand
        mk(white_doc("c6"), &[(&format!("<circle cx=\"256\" cy=\"256\" r=\"158\" {}/>", sc(26, "#30343C")), "#FFFFFF"), (&hands(28, "#30343C"), "#FFFFFF"), (&format!("<path d=\"M256 256L190 340\" {}/>", sc(14, "#FF4B3A")), "#FF4B3A")], 1.1),
    ]
}

fn calendars() -> Vec<IconDoc> {
    let dots = |c: &str, r: u32| {
        let mut s = String::new();
        for y in [250, 320, 390] {
            for x in [160, 256, 352] {
                s += &format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{c}\"/>");
            }
        }
        s
    };
    let pins = |c: &str| format!("<path d=\"M176 96V150M336 96V150\" {}/>", sc(30, c));
    vec![
        // 1 outline page, pins, dots
        mk(new_doc("k1", "#FF7A8A", "#C42B50"), &[(&format!("<rect x=\"92\" y=\"124\" width=\"328\" height=\"300\" rx=\"56\" {}/>", st(26)), "#FF7A8A"), (&pins("#FFFFFF"), "#FF7A8A"), (&dots("#FFFFFF", 16), "#FF7A8A")], 1.08),
        // 2 white plate, red header, big 7
        mk(white_doc("k2"), &[("<path d=\"M0 0H512V190H0Z\" fill=\"#FF4B3A\"/>", "#FF4B3A"), (&format!("<path d=\"M190 250H330L246 420\" {}/>", sc(44, "#30343C")), "#FFFFFF")], 1.0),
        // 3 blue plate: white card, blue header, dots
        mk(new_doc("k3", "#5BB0FF", "#1442C4"), &[("<rect x=\"92\" y=\"112\" width=\"328\" height=\"312\" rx=\"56\" fill=\"#FFFFFF\"/>", "#5BA8FF"), (&dots("#2F7BF0", 16), "#0B0C0F"), (&pins("#FFFFFF"), "#5BA8FF")], 1.05),
        // 4 minimal outline and a tick
        mk(new_doc("k4", "#6FD6C4", "#12756A"), &[(&format!("<rect x=\"96\" y=\"128\" width=\"320\" height=\"296\" rx=\"56\" {}/>", st(26)), "#3FE0C8"), (&pins("#FFFFFF"), "#3FE0C8"), (&format!("<polyline points=\"190,290 240,340 330,244\" {}/>", st(34)), "#3FE0C8")], 1.1),
        // 5 orange: dots with today solid
        mk(new_doc("k5", "#FFB45C", "#E5611A"), &[(&format!("<rect x=\"92\" y=\"124\" width=\"328\" height=\"300\" rx=\"56\" {}/>", st(26)), "#FF9A3D"), (&pins("#FFFFFF"), "#FF9A3D"), (&dots("#FFFFFF", 12).replace("r=\"12\" fill=\"#FFFFFF\"/><circle cx=\"352\" cy=\"320\" r=\"12\"", "r=\"12\" fill=\"#FFFFFF\"/><circle cx=\"352\" cy=\"320\" r=\"12\""), "#FF9A3D"), ("<circle cx=\"256\" cy=\"320\" r=\"38\" fill=\"#FFFFFF\"/>", "#FF9A3D")], 1.08),
        // 6 graphite: card and big 7
        mk(new_doc("k6", "#4B5A52", "#171D1A"), &[(&format!("<rect x=\"92\" y=\"124\" width=\"328\" height=\"300\" rx=\"56\" {}/>", st(24)), "#7CFFB0"), (&pins("#FFFFFF"), "#7CFFB0"), (&format!("<path d=\"M196 232H316L250 372\" {}/>", st(40)), "#7CFFB0")], 1.08),
    ]
}


fn clocks2() -> Vec<IconDoc> {
    let hands = |w: u32, c: &str| format!("<path d=\"M256 256V150M256 256L330 300\" {}/>", sc(w, c));
    vec![
        // 1 bold ring, hub dot
        mk(new_doc("c7", "#FF7A8A", "#C42B50"), &[(&format!("<circle cx=\"256\" cy=\"256\" r=\"156\" {}/>", st(40)), "#FF7A8A"), (&hands(40, "#FFFFFF"), "#FF7A8A")], 1.08),
        // 2 four dots round the face
        mk(new_doc("c8", "#5BB0FF", "#1442C4"), &[("<circle cx=\"256\" cy=\"108\" r=\"16\" fill=\"#FFFFFF\"/><circle cx=\"256\" cy=\"404\" r=\"16\" fill=\"#FFFFFF\"/><circle cx=\"108\" cy=\"256\" r=\"16\" fill=\"#FFFFFF\"/><circle cx=\"404\" cy=\"256\" r=\"16\" fill=\"#FFFFFF\"/>", "#5BA8FF"), (&format!("<path d=\"M256 256V160M256 256L320 296\" {}/>", st(30)), "#5BA8FF")], 1.08),
        // 3 alarm clock: bells and legs
        mk(new_doc("c9", "#FFD166", "#E89A12"), &[(&format!("<circle cx=\"256\" cy=\"282\" r=\"136\" {}/>", st(28)), "#FFC247"), (&format!("<path d=\"M256 282V204M256 282L312 316\" {}/>", st(28)), "#FFC247"), (&format!("<path d=\"M96 168C112 122 150 96 190 90M416 168C400 122 362 96 322 90\" {}/>", st(32)), "#FFC247"), (&format!("<path d=\"M150 400L120 440M362 400L392 440\" {}/>", st(28)), "#FFC247")], 1.0),
        // 4 stopwatch
        mk(new_doc("c10", "#6FD6C4", "#12756A"), &[(&format!("<circle cx=\"256\" cy=\"290\" r=\"140\" {}/>", st(28)), "#3FE0C8"), (&format!("<path d=\"M256 290L316 224M222 102H290M256 102V150\" {}/>", st(28)), "#3FE0C8")], 1.0),
        // 5 white plate, blue ring, dark hands, accent dot
        mk(white_doc("c11"), &[(&format!("<circle cx=\"256\" cy=\"256\" r=\"158\" {}/>", sc(28, "#2F7BF0")), "#5BA8FF"), (&hands(28, "#30343C"), "#FFFFFF"), ("<circle cx=\"256\" cy=\"256\" r=\"20\" fill=\"#FF4B3A\"/>", "#FF4B3A")], 1.1),
        // 6 square face
        mk(new_doc("c12", "#4B5A52", "#171D1A"), &[(&format!("<rect x=\"100\" y=\"100\" width=\"312\" height=\"312\" rx=\"84\" {}/>", st(26)), "#7CFFB0"), (&hands(28, "#FFFFFF"), "#7CFFB0")], 1.08),
    ]
}

fn calendars2() -> Vec<IconDoc> {
    vec![
        // 1 white plate, blue header
        mk(white_doc("k7"), &[("<path d=\"M0 0H512V190H0Z\" fill=\"#2F7BF0\"/>", "#5BA8FF"), (&format!("<path d=\"M190 250H330L246 420\" {}/>", sc(44, "#30343C")), "#FFFFFF")], 1.0),
        // 2 two stacked cards
        mk(new_doc("k8", "#8B7BFF", "#3A2BB5"), &[(&format!("<rect x=\"130\" y=\"96\" width=\"290\" height=\"290\" rx=\"52\" {}/>", sc(22, "#FFFFFF80")), "#9A8CFF"), ("<rect x=\"92\" y=\"150\" width=\"290\" height=\"280\" rx=\"52\" fill=\"#FFFFFF\"/>", "#9A8CFF"), (&format!("<path d=\"M92 232H382\" {}/>", sc(20, "#6A55E0")), "#0B0C0F")], 1.05),
        // 3 17
        mk(new_doc("k9", "#FFB45C", "#E5611A"), &[(&format!("<rect x=\"92\" y=\"124\" width=\"328\" height=\"300\" rx=\"56\" {}/>", st(24)), "#FF9A3D"), (&format!("<path d=\"M176 96V150M336 96V150\" {}/>", st(30)), "#FF9A3D"), (&format!("<path d=\"M168 290L200 262V380M262 262H356L304 380\" {}/>", st(34)), "#FF9A3D")], 1.08),
        // 4 week list
        mk(new_doc("k10", "#A78BFA", "#5B35C9"), &[("<rect x=\"92\" y=\"112\" width=\"328\" height=\"96\" rx=\"40\" fill=\"#FFFFFF\"/>", "#B79DFF"), (&format!("<path d=\"M130 280H382M130 346H382M130 412H300\" {}/>", st(30)), "#B79DFF")], 1.05),
        // 5 four rounded cells, one highlighted
        mk(new_doc("k11", "#6FD6C4", "#12756A"), &[("<rect x=\"96\" y=\"96\" width=\"150\" height=\"150\" rx=\"40\" fill=\"#FFFFFF\"/><rect x=\"266\" y=\"96\" width=\"150\" height=\"150\" rx=\"40\" fill=\"#FFFFFF\" fill-opacity=\".6\"/><rect x=\"96\" y=\"266\" width=\"150\" height=\"150\" rx=\"40\" fill=\"#FFFFFF\" fill-opacity=\".6\"/><rect x=\"266\" y=\"266\" width=\"150\" height=\"150\" rx=\"40\" fill=\"#FFFFFF\" fill-opacity=\".6\"/>", "#3FE0C8")], 1.0),
        // 6 white plate, red outline
        mk(white_doc("k12"), &[(&format!("<rect x=\"92\" y=\"124\" width=\"328\" height=\"300\" rx=\"56\" {}/>", sc(26, "#FF4B3A")), "#FF7A8A"), (&format!("<path d=\"M176 96V150M336 96V150\" {}/>", sc(30, "#FF4B3A")), "#FF7A8A"), (&format!("<path d=\"M92 230H420\" {}/>", sc(22, "#FF4B3A")), "#FF7A8A"), ("<circle cx=\"256\" cy=\"330\" r=\"34\" fill=\"#FF4B3A\"/>", "#FF7A8A")], 1.08),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 180u32;
    let rows = if args.get(2).is_some_and(|a| a == "more") { [clocks2(), calendars2()] } else { [clocks(), calendars()] };
    let mut out = image::RgbaImage::from_pixel(6 * (n + 12) + 12, 4 * (n + 12) + 12, image::Rgba([120, 90, 110, 255]));
    for (k, row) in rows.iter().enumerate() {
        for (j, doc) in row.iter().enumerate() {
            for (m, look) in [Appearance::Default, Appearance::Dark].into_iter().enumerate() {
                image::imageops::overlay(&mut out, &r.render(doc, look, n), (12 + j as u32 * (n + 12)) as i64, (12 + (k as u32 * 2 + m as u32) * (n + 12)) as i64);
            }
        }
    }
    out.save(&args[1]).unwrap();
}
