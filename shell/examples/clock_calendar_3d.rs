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

/// Real objects: the shading is in the layers (gradients), the renderer only adds the drop shadows. Dark look: the same
/// object on a black plate; tinted looks: the picture only recoloured.
fn finish(d: &mut IconDoc) {
    darken(d, &[]);
    plain_tinted(d);
}
fn clock_a() -> IconDoc {
    let mut d = new_doc("o1", "#6FA8FF", "#2447B8");
    add(&mut d, "bezel", r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="#B6BDC9"/><stop offset="1" stop-color="#6A7384"/></linearGradient></defs><circle cx="256" cy="256" r="198" fill="url(#b)"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "bezel-in", r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5A6272"/><stop offset="1" stop-color="#EEF1F6"/></linearGradient></defs><circle cx="256" cy="256" r="178" fill="url(#b)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "face", r##"<defs><radialGradient id="f" cx="0.4" cy="0.32" r="0.8"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.65" stop-color="#F2F4F8"/><stop offset="1" stop-color="#D3D9E3"/></radialGradient></defs><circle cx="256" cy="256" r="166" fill="url(#f)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "recess", r##"<defs><radialGradient id="r" cx="0.5" cy="0.5" r="0.5"><stop offset="0.78" stop-color="#1A2030" stop-opacity="0"/><stop offset="1" stop-color="#1A2030" stop-opacity="0.3"/></radialGradient></defs><circle cx="256" cy="256" r="166" fill="url(#r)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ticks", r##"<g><path d="M256.0 106.0L256.0 136.0" stroke="#3A404D" stroke-width="14" stroke-linecap="round"/><path d="M331.0 126.1L323.0 140.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M385.9 181.0L372.0 189.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M406.0 256.0L376.0 256.0" stroke="#3A404D" stroke-width="14" stroke-linecap="round"/><path d="M385.9 331.0L372.0 323.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M331.0 385.9L323.0 372.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M256.0 406.0L256.0 376.0" stroke="#3A404D" stroke-width="14" stroke-linecap="round"/><path d="M181.0 385.9L189.0 372.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M126.1 331.0L140.0 323.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M106.0 256.0L136.0 256.0" stroke="#3A404D" stroke-width="14" stroke-linecap="round"/><path d="M126.1 181.0L140.0 189.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/><path d="M181.0 126.1L189.0 140.0" stroke="#3A404D" stroke-width="8" stroke-linecap="round"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hour hand", r##"<path d="M256.0 256.0L180.6 203.2" stroke="#2A2F3B" stroke-width="20" stroke-linecap="round"/><path d="M256.0 256.0L180.6 203.2" stroke="#8D95A8" stroke-width="7.0" stroke-linecap="round" stroke-opacity=".5" transform="translate(-2.4 -2.4)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "minute hand", r##"<path d="M256.0 256.0L370.3 190.0" stroke="#2A2F3B" stroke-width="13" stroke-linecap="round"/><path d="M256.0 256.0L370.3 190.0" stroke="#8D95A8" stroke-width="4.5" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.6 -1.6)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "second hand", r##"<path d="M267.6 224.1L208.1 387.6" stroke="#E5352B" stroke-width="5" stroke-linecap="round"/><defs><radialGradient id="h" cx="0.4" cy="0.35" r="0.7"><stop offset="0" stop-color="#FF8B7E"/><stop offset="1" stop-color="#B4180F"/></radialGradient></defs><circle cx="256" cy="256" r="15" fill="url(#h)"/><circle cx="256" cy="256" r="5" fill="#FFFFFF" fill-opacity=".8"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "glare", r##"<defs><clipPath id="c"><circle cx="256" cy="256" r="166"/></clipPath><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.7"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><g clip-path="url(#c)"><ellipse cx="256" cy="164.7" rx="152.72" ry="102.92" fill="url(#w)"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn clock_b() -> IconDoc {
    let mut d = new_doc("o2", "#FFD97A", "#F29D1A");
    add(&mut d, "feet", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5B6270"/><stop offset="1" stop-color="#23262E"/></linearGradient></defs><path d="M150 396L116 452M362 396L396 452" stroke="url(#m)" stroke-width="30" stroke-linecap="round"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "bells", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.45" stop-color="#C3C9D4"/><stop offset="1" stop-color="#7B8394"/></linearGradient></defs><g transform="translate(150 150) rotate(-40)"><path d="M-62 0A62 62 0 0 1 62 0Z" fill="url(#m)"/><path d="M-62 0H62" stroke="#00000030" stroke-width="3"/></g><g transform="translate(362 150) rotate(40)"><path d="M-62 0A62 62 0 0 1 62 0Z" fill="url(#m)"/><path d="M-62 0H62" stroke="#00000030" stroke-width="3"/></g><path d="M256 140V104" stroke="#5B6270" stroke-width="12" stroke-linecap="round"/><circle cx="256" cy="98" r="18" fill="url(#m)"/>"##, sh(0.6), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "body", r##"<defs><radialGradient id="b" cx="0.38" cy="0.3" r="0.85"><stop offset="0" stop-color="#FF8A7A"/><stop offset="0.55" stop-color="#E83A2E"/><stop offset="1" stop-color="#9C1810"/></radialGradient></defs><circle cx="256" cy="288" r="162" fill="url(#b)"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "rim", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="#BCC3CF"/><stop offset="1" stop-color="#6F7888"/></linearGradient></defs><circle cx="256" cy="288" r="134" fill="url(#m)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "face", r##"<defs><radialGradient id="f" cx="0.4" cy="0.32" r="0.8"><stop offset="0" stop-color="#FFFEF6"/><stop offset="0.7" stop-color="#F6EFD9"/><stop offset="1" stop-color="#D9CFAE"/></radialGradient></defs><circle cx="256" cy="288" r="120" fill="url(#f)"/><defs><radialGradient id="r" cx="0.5" cy="0.5" r="0.5"><stop offset="0.78" stop-color="#3A2A10" stop-opacity="0"/><stop offset="1" stop-color="#3A2A10" stop-opacity="0.3"/></radialGradient></defs><circle cx="256" cy="288" r="120" fill="url(#r)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ticks", r##"<path d="M256.0 182.0L256.0 202.0" stroke="#4A3A20" stroke-width="10" stroke-linecap="round"/><path d="M309.0 196.2L304.0 204.9" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M347.8 235.0L339.1 240.0" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M362.0 288.0L342.0 288.0" stroke="#4A3A20" stroke-width="10" stroke-linecap="round"/><path d="M347.8 341.0L339.1 336.0" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M309.0 379.8L304.0 371.1" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M256.0 394.0L256.0 374.0" stroke="#4A3A20" stroke-width="10" stroke-linecap="round"/><path d="M203.0 379.8L208.0 371.1" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M164.2 341.0L172.9 336.0" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M150.0 288.0L170.0 288.0" stroke="#4A3A20" stroke-width="10" stroke-linecap="round"/><path d="M164.2 235.0L172.9 240.0" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/><path d="M203.0 196.2L208.0 204.9" stroke="#4A3A20" stroke-width="6" stroke-linecap="round"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hands", r##"<path d="M256.0 288.0L203.6 251.3" stroke="#2A2F3B" stroke-width="16" stroke-linecap="round"/><path d="M256.0 288.0L203.6 251.3" stroke="#8D95A8" stroke-width="5.6" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.9 -1.9)"/><path d="M256.0 288.0L335.7 242.0" stroke="#2A2F3B" stroke-width="10" stroke-linecap="round"/><path d="M256.0 288.0L335.7 242.0" stroke="#8D95A8" stroke-width="3.5" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.2 -1.2)"/><circle cx="256" cy="288" r="12" fill="#E5352B"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "glare", r##"<defs><clipPath id="c"><circle cx="256" cy="288" r="120"/></clipPath><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.7"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><g clip-path="url(#c)"><ellipse cx="256" cy="222.0" rx="110.4" ry="74.4" fill="url(#w)"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn clock_c() -> IconDoc {
    let mut d = new_doc("o3", "#555B6A", "#14161C");
    add(&mut d, "case", r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF3BF"/><stop offset="0.45" stop-color="#DDAA48"/><stop offset="1" stop-color="#7A4C0E"/></linearGradient></defs><circle cx="256" cy="256" r="198" fill="url(#g)"/>"##, sh(0.7), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "case-in", r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7A4C0E"/><stop offset="1" stop-color="#FFEFB0"/></linearGradient></defs><circle cx="256" cy="256" r="176" fill="url(#g)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "dial", r##"<defs><radialGradient id="f" cx="0.4" cy="0.3" r="0.85"><stop offset="0" stop-color="#3C4660"/><stop offset="0.7" stop-color="#171C2A"/><stop offset="1" stop-color="#080A10"/></radialGradient></defs><circle cx="256" cy="256" r="164" fill="url(#f)"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ticks", r##"<path d="M256.0 108.0L256.0 138.0" stroke="#F1D58A" stroke-width="14" stroke-linecap="round"/><path d="M330.0 127.8L323.0 140.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M384.2 182.0L372.0 189.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M404.0 256.0L374.0 256.0" stroke="#F1D58A" stroke-width="14" stroke-linecap="round"/><path d="M384.2 330.0L372.0 323.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M330.0 384.2L323.0 372.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M256.0 404.0L256.0 374.0" stroke="#F1D58A" stroke-width="14" stroke-linecap="round"/><path d="M182.0 384.2L189.0 372.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M127.8 330.0L140.0 323.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M108.0 256.0L138.0 256.0" stroke="#F1D58A" stroke-width="14" stroke-linecap="round"/><path d="M127.8 182.0L140.0 189.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/><path d="M182.0 127.8L189.0 140.0" stroke="#F1D58A" stroke-width="8" stroke-linecap="round"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "hour hand", r##"<path d="M256.0 256.0L182.3 204.4" stroke="#F0C968" stroke-width="20" stroke-linecap="round"/><path d="M256.0 256.0L182.3 204.4" stroke="#FFFFFF" stroke-width="7.0" stroke-linecap="round" stroke-opacity=".5" transform="translate(-2.4 -2.4)"/>"##, sh(0.55), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "minute hand", r##"<path d="M256.0 256.0L368.6 191.0" stroke="#F0C968" stroke-width="13" stroke-linecap="round"/><path d="M256.0 256.0L368.6 191.0" stroke="#FFFFFF" stroke-width="4.5" stroke-linecap="round" stroke-opacity=".5" transform="translate(-1.6 -1.6)"/>"##, sh(0.55), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "second", r##"<path d="M266.9 225.9L208.8 385.7" stroke="#FF5A3A" stroke-width="5" stroke-linecap="round"/><defs><radialGradient id="h" cx="0.4" cy="0.35" r="0.7"><stop offset="0" stop-color="#FFF3BF"/><stop offset="1" stop-color="#B07A20"/></radialGradient></defs><circle cx="256" cy="256" r="15" fill="url(#h)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "glare", r##"<defs><clipPath id="c"><circle cx="256" cy="256" r="164"/></clipPath><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.7"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><g clip-path="url(#c)"><ellipse cx="256" cy="165.8" rx="150.88" ry="101.67999999999999" fill="url(#w)"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn cal_a() -> IconDoc {
    let mut d = white_doc("k1");
    add(&mut d, "stack", r##"<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#E7EAF0"/><stop offset="1" stop-color="#C4C9D4"/></linearGradient></defs><rect x="104" y="150" width="304" height="300" rx="40" fill="url(#s)"/><rect x="94" y="136" width="324" height="304" rx="40" fill="url(#s)"/>"##, sh(0.45), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "page", r##"<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#E9ECF1"/></linearGradient></defs><rect x="84" y="104" width="344" height="332" rx="42" fill="url(#p)"/>"##, sh(0.6), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "header", r##"<defs><linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FF7E6E"/><stop offset="1" stop-color="#DE2E28"/></linearGradient></defs><path d="M84 146A42 42 0 0 1 126 104H386A42 42 0 0 1 428 146V200H84Z" fill="url(#h)"/><path d="M96 112H416" stroke="#FFFFFF" stroke-opacity=".45" stroke-width="3" stroke-linecap="round"/><path d="M84 200H428" stroke="#7A0F0A" stroke-opacity=".25" stroke-width="3"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "month", r##"<g transform="translate(-10 0)" fill="none" stroke="#FFFFFF" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"><path d="M198 148V184H208C224 184 232 176 232 166C232 156 224 148 208 148Z"/><path d="M284 148H256V184H284M256 166H280"/><path d="M334 154C320 142 300 150 300 166C300 182 320 190 334 178"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "day", r##"<defs><linearGradient id="n" gradientUnits="userSpaceOnUse" x1="0" y1="270" x2="0" y2="412"><stop offset="0" stop-color="#4C5260"/><stop offset="1" stop-color="#1B1F27"/></linearGradient></defs><g transform="translate(0 0) translate(256 340) scale(1.0) translate(-256 -340)" fill="none" stroke="url(#n)" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"><circle cx="256" cy="352" r="58"/><path d="M200 352C200 292 226 250 296 244"/></g>"##, sh(0.4), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "rings", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#8E96A6"/><stop offset="0.5" stop-color="#FFFFFF"/><stop offset="1" stop-color="#7B8394"/></linearGradient></defs><ellipse cx="176" cy="128" rx="13" ry="10" fill="#000" fill-opacity=".4"/><rect x="167" y="64" width="18" height="70" rx="9" fill="url(#m)"/><ellipse cx="336" cy="128" rx="13" ry="10" fill="#000" fill-opacity=".4"/><rect x="327" y="64" width="18" height="70" rx="9" fill="url(#m)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn cal_b() -> IconDoc {
    let mut d = new_doc("k2", "#FFB45C", "#E5611A");
    add(&mut d, "page", r##"<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#F0E9E0"/></linearGradient></defs><rect x="84" y="112" width="344" height="332" rx="34" fill="url(#p)"/>"##, sh(0.65), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "stack", r##"<path d="M96 452H416" stroke="#B0662A" stroke-opacity=".5" stroke-width="6" stroke-linecap="round"/><path d="M112 462H400" stroke="#B0662A" stroke-opacity=".3" stroke-width="5" stroke-linecap="round"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "month", r##"<g transform="translate(-10 40)" fill="none" stroke="#E5611A" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"><path d="M198 148V184H208C224 184 232 176 232 166C232 156 224 148 208 148Z"/><path d="M284 148H256V184H284M256 166H280"/><path d="M334 154C320 142 300 150 300 166C300 182 320 190 334 178"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "day", r##"<defs><linearGradient id="n" gradientUnits="userSpaceOnUse" x1="0" y1="270" x2="0" y2="412"><stop offset="0" stop-color="#FF9A4D"/><stop offset="1" stop-color="#D8470B"/></linearGradient></defs><g transform="translate(0 0) translate(256 340) scale(1.0) translate(-256 -340)" fill="none" stroke="url(#n)" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"><circle cx="256" cy="352" r="58"/><path d="M200 352C200 292 226 250 296 244"/></g>"##, sh(0.35), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "holes", r##"<ellipse cx="124" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/><ellipse cx="168" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/><ellipse cx="212" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/><ellipse cx="256" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/><ellipse cx="300" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/><ellipse cx="344" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/><ellipse cx="388" cy="132" rx="14" ry="11" fill="#000" fill-opacity=".45"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "coils", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="#B6BDC9"/><stop offset="1" stop-color="#6A7384"/></linearGradient></defs><rect x="118" y="84" width="12" height="62" rx="6" fill="url(#m)"/><rect x="162" y="84" width="12" height="62" rx="6" fill="url(#m)"/><rect x="206" y="84" width="12" height="62" rx="6" fill="url(#m)"/><rect x="250" y="84" width="12" height="62" rx="6" fill="url(#m)"/><rect x="294" y="84" width="12" height="62" rx="6" fill="url(#m)"/><rect x="338" y="84" width="12" height="62" rx="6" fill="url(#m)"/><rect x="382" y="84" width="12" height="62" rx="6" fill="url(#m)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn cal_c() -> IconDoc {
    let mut d = new_doc("k3", "#555B6A", "#14161C");
    add(&mut d, "page", r##"<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#474D5C"/><stop offset="1" stop-color="#1E222B"/></linearGradient></defs><rect x="84" y="104" width="344" height="332" rx="42" fill="url(#p)"/><rect x="84" y="104" width="344" height="332" rx="42" fill="none" stroke="#FFFFFF" stroke-opacity=".18" stroke-width="3"/>"##, sh(0.65), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "stitch", r##"<rect x="108" y="128" width="296" height="284" rx="28" fill="none" stroke="#F1D58A" stroke-opacity=".6" stroke-width="3" stroke-dasharray="10 9"/>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "ribbon", r##"<defs><linearGradient id="r" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FF6A5B"/><stop offset="1" stop-color="#B4180F"/></linearGradient></defs><path d="M340 104H388V196L364 176L340 196Z" fill="url(#r)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "month", r##"<g transform="translate(-34 0)" fill="none" stroke="#F1D58A" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"><path d="M198 148V184H208C224 184 232 176 232 166C232 156 224 148 208 148Z"/><path d="M284 148H256V184H284M256 166H280"/><path d="M334 154C320 142 300 150 300 166C300 182 320 190 334 178"/></g>"##, sh(0.0), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "day", r##"<defs><linearGradient id="n" gradientUnits="userSpaceOnUse" x1="0" y1="270" x2="0" y2="412"><stop offset="0" stop-color="#FFF3BF"/><stop offset="0.5" stop-color="#E2B552"/><stop offset="1" stop-color="#9A6414"/></linearGradient></defs><g transform="translate(0 0) translate(256 340) scale(1.0) translate(-256 -340)" fill="none" stroke="url(#n)" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"><circle cx="256" cy="352" r="58"/><path d="M200 352C200 292 226 250 296 244"/></g>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    add(&mut d, "rings", r##"<defs><linearGradient id="m" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#8E96A6"/><stop offset="0.5" stop-color="#FFFFFF"/><stop offset="1" stop-color="#7B8394"/></linearGradient></defs><ellipse cx="176" cy="128" rx="13" ry="10" fill="#000" fill-opacity=".4"/><rect x="167" y="64" width="18" height="70" rx="9" fill="url(#m)"/><ellipse cx="336" cy="128" rx="13" ry="10" fill="#000" fill-opacity=".4"/><rect x="327" y="64" width="18" height="70" rx="9" fill="url(#m)"/>"##, sh(0.5), 1.0, 1.0, [0.0; 2]);
    finish(&mut d);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = [clock_a(), clock_b(), clock_c(), cal_a(), cal_b(), cal_c()];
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
