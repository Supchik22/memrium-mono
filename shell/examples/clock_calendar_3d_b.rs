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



fn sh(shadow: f32) -> Glass {
    Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: shadow, ..Glass::default() }
}

fn finish(d: &mut IconDoc) {
    darken(d, &[]);
    plain_tinted(d);
}

fn clock_d() -> IconDoc {
    let mut d = new_doc("x", "#E88AB8", "#8E2F7A");
    add(&mut d, "bezel", r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><circle cx="256" cy="256" r="198" fill="url(#b)"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "bezel-in", r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#566078"/><stop offset="0.2" stop-color="#8AA0C8"/><stop offset="0.45" stop-color="#E9EEF8"/><stop offset="0.55" stop-color="#7F8AA2"/><stop offset="0.8" stop-color="#CFE2FF"/><stop offset="1" stop-color="#FFFFFF"/></linearGradient></defs><circle cx="256" cy="256" r="176" fill="url(#b)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "face", r##"<defs><radialGradient id="f" cx="0.4" cy="0.3" r="0.85"><stop offset="0" stop-color="#3A4258"/><stop offset="0.7" stop-color="#141926"/><stop offset="1" stop-color="#080B12"/></radialGradient></defs><circle cx="256" cy="256" r="162" fill="url(#f)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ticks", r##"<path d="M256.0 108.0L256.0 138.0" stroke="#E9EEF8" stroke-width="14" stroke-linecap="round"/><path d="M330.0 127.8L323.0 140.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M384.2 182.0L372.0 189.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M404.0 256.0L374.0 256.0" stroke="#E9EEF8" stroke-width="14" stroke-linecap="round"/><path d="M384.2 330.0L372.0 323.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M330.0 384.2L323.0 372.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M256.0 404.0L256.0 374.0" stroke="#E9EEF8" stroke-width="14" stroke-linecap="round"/><path d="M182.0 384.2L189.0 372.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M127.8 330.0L140.0 323.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M108.0 256.0L138.0 256.0" stroke="#E9EEF8" stroke-width="14" stroke-linecap="round"/><path d="M127.8 182.0L140.0 189.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/><path d="M182.0 127.8L189.0 140.0" stroke="#E9EEF8" stroke-width="8" stroke-linecap="round"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hour hand", r##"<path d="M256.0 256.0L182.3 204.4" stroke="#F4F6FA" stroke-width="20" stroke-linecap="round"/><path d="M256.0 256.0L182.3 204.4" stroke="#FFFFFF" stroke-width="7.0" stroke-linecap="round" stroke-opacity=".5" transform="translate(-2.4 -2.4)"/>"##, sh(0.55), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "minute hand", r##"<path d="M256.0 256.0L368.6 191.0" stroke="#F4F6FA" stroke-width="13" stroke-linecap="round"/><path d="M256.0 256.0L368.6 191.0" stroke="#FFFFFF" stroke-width="4.5" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.6 -1.6)"/>"##, sh(0.55), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "second", r##"<path d="M266.9 225.9L208.8 385.7" stroke="#FF5A5A" stroke-width="5" stroke-linecap="round"/><defs><radialGradient id="h" cx="0.38" cy="0.32" r="0.7"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="#C9D4EA"/><stop offset="1" stop-color="#6A7590"/></radialGradient></defs><circle cx="256" cy="256" r="16" fill="url(#h)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "glare", r##"<defs><clipPath id="c"><circle cx="256" cy="256" r="162"/></clipPath><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.7"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><g clip-path="url(#c)"><ellipse cx="256" cy="166.89999999999998" rx="149.04000000000002" ry="100.44" fill="url(#w)"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn clock_e() -> IconDoc {
    let mut d = new_doc("x", "#6FD6C4", "#12756A");
    add(&mut d, "stem", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#7F8AA2"/><stop offset="0.3" stop-color="#F6F8FC"/><stop offset="0.55" stop-color="#C9B6E6"/><stop offset="0.8" stop-color="#FFFFFF"/><stop offset="1" stop-color="#6A7590"/></linearGradient></defs><rect x="238" y="96" width="36" height="46" rx="8" fill="url(#m)"/><rect x="214" y="62" width="84" height="44" rx="14" fill="url(#m)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "side button", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#7F8AA2"/><stop offset="0.3" stop-color="#F6F8FC"/><stop offset="0.55" stop-color="#C9B6E6"/><stop offset="0.8" stop-color="#FFFFFF"/><stop offset="1" stop-color="#6A7590"/></linearGradient></defs><g transform="rotate(45 256 292)"><rect x="238" y="84" width="36" height="50" rx="10" fill="url(#m)"/></g>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "body", r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><circle cx="256" cy="292" r="172" fill="url(#b)"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ring", r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#566078"/><stop offset="0.2" stop-color="#8AA0C8"/><stop offset="0.45" stop-color="#E9EEF8"/><stop offset="0.55" stop-color="#7F8AA2"/><stop offset="0.8" stop-color="#CFE2FF"/><stop offset="1" stop-color="#FFFFFF"/></linearGradient></defs><circle cx="256" cy="292" r="150" fill="url(#b)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "face", r##"<defs><radialGradient id="f" cx="0.4" cy="0.32" r="0.8"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.7" stop-color="#F2F4F8"/><stop offset="1" stop-color="#D3D9E3"/></radialGradient></defs><circle cx="256" cy="292" r="138" fill="url(#f)"/><defs><radialGradient id="r" cx="0.5" cy="0.5" r="0.5"><stop offset="0.78" stop-color="#1A2030" stop-opacity="0"/><stop offset="1" stop-color="#1A2030" stop-opacity="0.3"/></radialGradient></defs><circle cx="256" cy="292" r="138" fill="url(#r)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ticks", r##"<path d="M256.0 168.0L256.0 192.0" stroke="#3A404D" stroke-width="10" stroke-linecap="round"/><path d="M318.0 184.6L312.0 195.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M363.4 230.0L353.0 236.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M380.0 292.0L356.0 292.0" stroke="#3A404D" stroke-width="10" stroke-linecap="round"/><path d="M363.4 354.0L353.0 348.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M318.0 399.4L312.0 389.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M256.0 416.0L256.0 392.0" stroke="#3A404D" stroke-width="10" stroke-linecap="round"/><path d="M194.0 399.4L200.0 389.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M148.6 354.0L159.0 348.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M132.0 292.0L156.0 292.0" stroke="#3A404D" stroke-width="10" stroke-linecap="round"/><path d="M148.6 230.0L159.0 236.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/><path d="M194.0 184.6L200.0 195.0" stroke="#3A404D" stroke-width="6" stroke-linecap="round"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "sweep", r##"<path d="M256 292L256 154A138 138 0 0 1 375 223Z" fill="#FF4B3A" fill-opacity=".18"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hand", r##"<path d="M239.3 311.9L328.0 206.2" stroke="#E5352B" stroke-width="9" stroke-linecap="round"/><defs><radialGradient id="h" cx="0.38" cy="0.32" r="0.7"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="#C9D4EA"/><stop offset="1" stop-color="#6A7590"/></radialGradient></defs><circle cx="256" cy="292" r="14" fill="url(#h)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "glare", r##"<defs><clipPath id="c"><circle cx="256" cy="292" r="138"/></clipPath><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.7"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><g clip-path="url(#c)"><ellipse cx="256" cy="216.1" rx="126.96000000000001" ry="85.56" fill="url(#w)"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn clock_f() -> IconDoc {
    let mut d = new_doc("x", "#4A4F5C", "#14161C");
    add(&mut d, "loop", r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><circle cx="256" cy="84" r="40" fill="none" stroke="url(#g)" stroke-width="16"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "crown", r##"<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#7F8AA2"/><stop offset="0.3" stop-color="#F6F8FC"/><stop offset="0.55" stop-color="#C9B6E6"/><stop offset="0.8" stop-color="#FFFFFF"/><stop offset="1" stop-color="#6A7590"/></linearGradient></defs><rect x="222" y="108" width="68" height="46" rx="12" fill="url(#g)"/><path d="M232 122H280M232 134H280" stroke="#3A4258" stroke-opacity=".4" stroke-width="4"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "case", r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><circle cx="256" cy="294" r="176" fill="url(#g)"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "case-in", r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#566078"/><stop offset="0.2" stop-color="#8AA0C8"/><stop offset="0.45" stop-color="#E9EEF8"/><stop offset="0.55" stop-color="#7F8AA2"/><stop offset="0.8" stop-color="#CFE2FF"/><stop offset="1" stop-color="#FFFFFF"/></linearGradient></defs><circle cx="256" cy="294" r="156" fill="url(#g)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "face", r##"<defs><radialGradient id="f" cx="0.4" cy="0.32" r="0.8"><stop offset="0" stop-color="#FFFEF8"/><stop offset="0.7" stop-color="#F1EFE8"/><stop offset="1" stop-color="#CFCCC0"/></radialGradient></defs><circle cx="256" cy="294" r="142" fill="url(#f)"/><defs><radialGradient id="r" cx="0.5" cy="0.5" r="0.5"><stop offset="0.8" stop-color="#202030" stop-opacity="0"/><stop offset="1" stop-color="#202030" stop-opacity="0.3"/></radialGradient></defs><circle cx="256" cy="294" r="142" fill="url(#r)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "marks", r##"<path d="M256.0 168.0L256.0 192.0" stroke="#2A2F3C" stroke-width="10" stroke-linecap="round"/><path d="M319.0 184.9L313.0 195.3" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M365.1 231.0L354.7 237.0" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M382.0 294.0L358.0 294.0" stroke="#2A2F3C" stroke-width="10" stroke-linecap="round"/><path d="M365.1 357.0L354.7 351.0" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M319.0 403.1L313.0 392.7" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M256.0 420.0L256.0 396.0" stroke="#2A2F3C" stroke-width="10" stroke-linecap="round"/><path d="M193.0 403.1L199.0 392.7" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M146.9 357.0L157.3 351.0" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M130.0 294.0L154.0 294.0" stroke="#2A2F3C" stroke-width="10" stroke-linecap="round"/><path d="M146.9 231.0L157.3 237.0" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><path d="M193.0 184.9L199.0 195.3" stroke="#2A2F3C" stroke-width="6" stroke-linecap="round"/><circle cx="256" cy="360" r="28" fill="none" stroke="#2A2F3C" stroke-opacity=".5" stroke-width="3"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hands", r##"<path d="M256.0 294.0L192.1 249.3" stroke="#2C4A8A" stroke-width="14" stroke-linecap="round"/><path d="M256.0 294.0L192.1 249.3" stroke="#9DB6F0" stroke-width="4.9" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.7 -1.7)"/><path d="M256.0 294.0L353.0 238.0" stroke="#2C4A8A" stroke-width="9" stroke-linecap="round"/><path d="M256.0 294.0L353.0 238.0" stroke="#9DB6F0" stroke-width="3.1" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.1 -1.1)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hub", r##"<defs><radialGradient id="h" cx="0.38" cy="0.32" r="0.7"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="#C9D4EA"/><stop offset="1" stop-color="#6A7590"/></radialGradient></defs><circle cx="256" cy="294" r="14" fill="url(#h)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "glare", r##"<defs><clipPath id="c"><circle cx="256" cy="294" r="142"/></clipPath><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.7"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><g clip-path="url(#c)"><ellipse cx="256" cy="215.89999999999998" rx="130.64000000000001" ry="88.04" fill="url(#w)"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn cal_d() -> IconDoc {
    let mut d = new_doc("x", "#4F5A70", "#171B26");
    add(&mut d, "page", r##"<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#E9ECF1"/></linearGradient></defs><path d="M126 104H386A42 42 0 0 1 428 146V340L332 436H126A42 42 0 0 1 84 394V146A42 42 0 0 1 126 104Z" fill="url(#p)"/>"##, sh(0.65), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "header", r##"<defs><linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><path d="M84 146A42 42 0 0 1 126 104H386A42 42 0 0 1 428 146V196H84Z" fill="url(#h)"/><path d="M84 196H428" stroke="#2A3042" stroke-opacity=".3" stroke-width="3"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "month", r##"<g transform="translate(-10 4)" fill="none" stroke="#2A3042" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"><path d="M198 148V184H208C224 184 232 176 232 166C232 156 224 148 208 148Z"/><path d="M284 148H256V184H284M256 166H280"/><path d="M334 154C320 142 300 150 300 166C300 182 320 190 334 178"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "day", r##"<defs><linearGradient id="n" x1="0" y1="270" x2="0" y2="412" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3E4660"/><stop offset="1" stop-color="#14182A"/></linearGradient></defs><g transform="translate(0 4)" fill="none" stroke="url(#n)" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"><circle cx="256" cy="352" r="58"/><path d="M200 352C200 292 226 250 296 244"/></g>"##, sh(0.4), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "curl", r##"<defs><linearGradient id="c" x1="1" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#B9BFCB"/></linearGradient></defs><path d="M428 340L332 436V340Z" fill="url(#c)"/><path d="M428 340L332 436" stroke="#000" stroke-opacity=".18" stroke-width="3"/>"##, sh(0.6), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "grommet", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><circle cx="256" cy="140" r="17" fill="#000" fill-opacity=".5"/><circle cx="256" cy="138" r="14" fill="none" stroke="url(#m)" stroke-width="7"/>"##, sh(0.4), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn cal_e() -> IconDoc {
    let mut d = new_doc("x", "#6FD6C4", "#12756A");
    add(&mut d, "side", r##"<defs><linearGradient id="s" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#7F8AA2"/><stop offset="0.3" stop-color="#F6F8FC"/><stop offset="0.55" stop-color="#C9B6E6"/><stop offset="0.8" stop-color="#FFFFFF"/><stop offset="1" stop-color="#6A7590"/></linearGradient></defs><path d="M396 176L428 138V380L396 424Z" fill="url(#s)"/>"##, sh(0.6), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "top", r##"<defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#B9C4DA"/></linearGradient></defs><path d="M130 134H428L396 176H92Z" fill="url(#t)"/>"##, sh(0.3), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "front", r##"<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#E9ECF1"/></linearGradient></defs><rect x="92" y="176" width="304" height="248" rx="26" fill="url(#p)"/>"##, sh(0.65), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "band", r##"<defs><linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.2" stop-color="#CFE2FF"/><stop offset="0.46" stop-color="#7F8AA2"/><stop offset="0.52" stop-color="#F6F8FC"/><stop offset="0.74" stop-color="#C9B6E6"/><stop offset="0.9" stop-color="#8AA0C8"/><stop offset="1" stop-color="#566078"/></linearGradient></defs><path d="M92 202A26 26 0 0 1 118 176H370A26 26 0 0 1 396 202V236H92Z" fill="url(#h)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "month", r##"<g transform="translate(-24 40)" fill="none" stroke="#2A3042" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"><path d="M198 148V184H208C224 184 232 176 232 166C232 156 224 148 208 148Z"/><path d="M284 148H256V184H284M256 166H280"/><path d="M334 154C320 142 300 150 300 166C300 182 320 190 334 178"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "day", r##"<defs><linearGradient id="n" x1="0" y1="270" x2="0" y2="412" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3E4660"/><stop offset="1" stop-color="#14182A"/></linearGradient></defs><g transform="translate(-12 20)" fill="none" stroke="url(#n)" stroke-width="32" stroke-linecap="round" stroke-linejoin="round"><circle cx="256" cy="352" r="58"/><path d="M200 352C200 292 226 250 296 244"/></g>"##, sh(0.4), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn cal_f() -> IconDoc {
    let mut d = new_doc("x", "#A78BFA", "#5B35C9");
    add(&mut d, "note", r##"<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF39A"/><stop offset="1" stop-color="#FFD43F"/></linearGradient></defs><path d="M100 110H412V330L330 424H100Z" fill="url(#p)"/><path d="M100 190H412M100 250H412M100 310H412" stroke="#C99A10" stroke-opacity=".18" stroke-width="3"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "curl", r##"<defs><linearGradient id="c" x1="1" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF8C4"/><stop offset="1" stop-color="#E9B820"/></linearGradient></defs><path d="M412 330L330 424V330Z" fill="url(#c)"/><path d="M412 330L330 424" stroke="#000" stroke-opacity=".15" stroke-width="3"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "month", r##"<g transform="translate(-60 76)" fill="none" stroke="#3A3F8F" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"><path d="M198 148V184H208C224 184 232 176 232 166C232 156 224 148 208 148Z"/><path d="M284 148H256V184H284M256 166H280"/><path d="M334 154C320 142 300 150 300 166C300 182 320 190 334 178"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "day", r##"<defs><linearGradient id="n" x1="0" y1="270" x2="0" y2="412" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#4A55C0"/><stop offset="1" stop-color="#222A7A"/></linearGradient></defs><g transform="translate(-20 -6)" fill="none" stroke="url(#n)" stroke-width="34" stroke-linecap="round" stroke-linejoin="round"><circle cx="256" cy="352" r="58"/><path d="M200 352C200 292 226 250 296 244"/></g>"##, sh(0.3), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "pin", r##"<ellipse cx="266" cy="156" rx="32" ry="12" fill="#000" fill-opacity=".35"/><defs><radialGradient id="p" cx="0.36" cy="0.3" r="0.75"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.3" stop-color="#CFE2FF"/><stop offset="0.55" stop-color="#7F8AA2"/><stop offset="0.75" stop-color="#C9B6E6"/><stop offset="1" stop-color="#566078"/></radialGradient></defs><circle cx="256" cy="116" r="38" fill="url(#p)"/><ellipse cx="244" cy="100" rx="13" ry="8" fill="#FFFFFF" fill-opacity=".8"/>"##, sh(0.6), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = [clock_d(), clock_e(), clock_f(), cal_d(), cal_e(), cal_f()];
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 256u32;
    let mut out = image::RgbaImage::from_pixel(3 * (n + 12) + 12, 4 * (n + 12) + 12, image::Rgba([120, 90, 110, 255]));
    for (k, doc) in docs.iter().enumerate() {
        for (m, look) in [Appearance::Default, Appearance::Dark].into_iter().enumerate() {
            let (col, row) = ((k % 3) as u32, (k / 3) as u32 * 2 + m as u32);
            image::imageops::overlay(&mut out, &r.render(doc, look, n), (12 + col * (n + 12)) as i64, (12 + row * (n + 12)) as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
