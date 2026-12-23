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
fn st(w: u32) -> String { format!("stroke-width=\"{w}\" {W}") }

fn dk(d: &mut IconDoc, names: &[&str], c: &str) {
    let set: Vec<(&str, &str, f32)> = names.iter().map(|n| (*n, c, 1.0)).collect();
    darken(d, &set);
}

fn term_variants() -> Vec<IconDoc> {
    let mut v = vec![];
    // 1 classic >_
    let mut d = new_doc("t1", "#7BE38A", "#17803F");
    add(&mut d, "a", &format!("<polyline points=\"140,168 250,256 140,344\" {}/>", st(46)), g(), 1.0, 1.25, [0.0; 2]);
    add(&mut d, "b", &format!("<path d=\"M290 350H390\" {}/>", st(46)), g(), 1.0, 1.25, [0.0; 2]);
    dk(&mut d, &["a", "b"], "#3DDC84"); v.push(d);
    // 2 black plate, green prompt
    let mut d = new_doc("t2", "#2A2D33", "#0B0C0F");
    add(&mut d, "a", &format!("<polyline points=\"140,168 250,256 140,344\" stroke=\"#46E58A\" stroke-width=\"46\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"/>"), glass(0.5, 0.0), 1.0, 1.25, [0.0; 2]);
    add(&mut d, "b", "<path d=\"M290 350H390\" stroke=\"#46E58A\" stroke-width=\"46\" stroke-linecap=\"round\" fill=\"none\"/>", glass(0.5, 0.0), 1.0, 1.25, [0.0; 2]);
    v.push(d);
    // 3 white plate, green prompt
    let mut d = white_doc("t3");
    add(&mut d, "a", "<polyline points=\"140,168 250,256 140,344\" stroke=\"#1FB45E\" stroke-width=\"46\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"/>", glass(0.6, 0.0), 1.0, 1.25, [0.0; 2]);
    add(&mut d, "b", "<path d=\"M290 350H390\" stroke=\"#1FB45E\" stroke-width=\"46\" stroke-linecap=\"round\" fill=\"none\"/>", glass(0.6, 0.0), 1.0, 1.25, [0.0; 2]);
    v.push(d);
    // 4 block cursor
    let mut d = new_doc("t4", "#6FD6C4", "#12756A");
    add(&mut d, "a", &format!("<polyline points=\"130,170 230,256 130,342\" {}/>", st(44)), g(), 1.0, 1.25, [0.0; 2]);
    add(&mut d, "b", "<rect x=\"290\" y=\"262\" width=\"96\" height=\"96\" rx=\"20\" fill=\"#FFFFFF\"/>", g(), 1.0, 1.25, [0.0; 2]);
    dk(&mut d, &["a", "b"], "#3FE0C8"); v.push(d);
    // 5 $ prompt, graphite
    let mut d = new_doc("t5", "#5A6070", "#23262F");
    add(&mut d, "a", "<path d=\"M318 150C260 140 200 160 200 205C200 262 320 244 320 306C320 356 250 368 190 352M256 118V394\" stroke=\"#FFFFFF\" stroke-width=\"40\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"/>", g(), 1.0, 1.15, [0.0; 2]);
    dk(&mut d, &["a"], "#FFFFFF"); v.push(d);
    // 6 orange, >_ with one bar under
    let mut d = new_doc("t6", "#FFB45C", "#E5611A");
    add(&mut d, "a", &format!("<polyline points=\"140,168 250,256 140,344\" {}/>", st(46)), g(), 1.0, 1.25, [0.0; 2]);
    add(&mut d, "b", &format!("<path d=\"M290 350H390\" {}/>", st(46)), g(), 1.0, 1.25, [0.0; 2]);
    dk(&mut d, &["a", "b"], "#FF9A3D"); v.push(d);
    v
}

fn web_variants() -> Vec<IconDoc> {
    let mut v = vec![];
    // 1 current globe
    let mut d = new_doc("w1", "#5BB0FF", "#1442C4");
    add(&mut d, "r", &format!("<circle cx=\"256\" cy=\"256\" r=\"150\" {}/>", st(26)), g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "m", &format!("<ellipse cx=\"256\" cy=\"256\" rx=\"70\" ry=\"150\" {}/>", st(26)), g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "e", &format!("<path d=\"M106 256H406\" {}/>", st(26)), g(), 1.0, 1.1, [0.0; 2]);
    dk(&mut d, &["r", "m", "e"], "#5BA8FF"); v.push(d);
    // 2 compass needle in circle
    let mut d = new_doc("w2", "#4FD1C5", "#0E6F8F");
    add(&mut d, "r", &format!("<circle cx=\"256\" cy=\"256\" r=\"160\" {}/>", st(30)), g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "n", "<polygon points=\"340,172 288,288 224,224\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"20\" stroke-linejoin=\"round\"/>", g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "s", "<polygon points=\"172,340 224,224 288,288\" fill=\"#FFFFFF\" fill-opacity=\".55\" stroke=\"#FFFFFF\" stroke-opacity=\".55\" stroke-width=\"20\" stroke-linejoin=\"round\"/>", g(), 1.0, 1.1, [0.0; 2]);
    dk(&mut d, &["r", "n", "s"], "#4FD1C5"); v.push(d);
    // 3 white plate, blue globe
    let mut d = white_doc("w3");
    for (n, s) in [("r", "<circle cx=\"256\" cy=\"256\" r=\"150\"/>"), ("m", "<ellipse cx=\"256\" cy=\"256\" rx=\"70\" ry=\"150\"/>"), ("e", "<path d=\"M106 256H406\"/>")] {
        add(&mut d, n, &format!("<g stroke=\"#2F7BF0\" stroke-width=\"26\" stroke-linecap=\"round\" fill=\"none\">{s}</g>"), glass(0.6, 0.0), 1.0, 1.1, [0.0; 2]);
    }
    v.push(d);
    // 4 globe with latitudes
    let mut d = new_doc("w4", "#8B7BFF", "#3A2BB5");
    add(&mut d, "r", &format!("<circle cx=\"256\" cy=\"256\" r=\"150\" {}/>", st(24)), g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "m", &format!("<ellipse cx=\"256\" cy=\"256\" rx=\"72\" ry=\"150\" {}/>", st(24)), g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "l", &format!("<path d=\"M130 190H382M130 322H382\" {}/>", st(24)), g(), 1.0, 1.1, [0.0; 2]);
    dk(&mut d, &["r", "m", "l"], "#9A8CFF"); v.push(d);
    // 5 solid white disc with blue meridians
    let mut d = new_doc("w5", "#5BB0FF", "#1442C4");
    add(&mut d, "d", "<circle cx=\"256\" cy=\"256\" r=\"170\" fill=\"#FFFFFF\"/>", glass(0.8, 0.2), 1.0, 1.08, [0.0; 2]);
    add(&mut d, "l", "<g stroke=\"#2F7BF0\" stroke-width=\"20\" stroke-linecap=\"round\" fill=\"none\"><ellipse cx=\"256\" cy=\"256\" rx=\"72\" ry=\"170\"/><path d=\"M86 256H426\"/></g>", flat(), 1.0, 1.08, [0.0; 2]);
    dk(&mut d, &["d"], "#2F7BF0"); v.push(d);
    // 6 pointer arrow in circle
    let mut d = new_doc("w6", "#FF7A8A", "#C42B50");
    add(&mut d, "r", &format!("<circle cx=\"256\" cy=\"256\" r=\"160\" {}/>", st(28)), g(), 1.0, 1.1, [0.0; 2]);
    add(&mut d, "p", "<path d=\"M212 170L352 262L276 280L246 354Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"18\" stroke-linejoin=\"round\"/>", g(), 1.0, 1.1, [0.0; 2]);
    dk(&mut d, &["r", "p"], "#FF7A8A"); v.push(d);
    v
}


/// a plate and white glass shapes (each one layer), the dark look painting them `dark`
fn mk(name: &str, top: &str, bottom: &str, shapes: &[&str], scale: f32, dark: &str) -> IconDoc {
    let mut d = new_doc(name, top, bottom);
    let names: Vec<String> = (0..shapes.len()).map(|i| format!("s{i}")).collect();
    for (n, sh) in names.iter().zip(shapes) {
        add(&mut d, n, sh, g(), 1.0, scale, [0.0; 2]);
    }
    let refs: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    dk(&mut d, &refs, dark);
    d
}

fn term_more() -> Vec<IconDoc> {
    let w = |w: u32| format!("stroke-width=\"{w}\" {W}");
    vec![
        // thin chevron + thin bar, violet
        mk("m1", "#A78BFA", "#5B35C9", &[&format!("<polyline points=\"140,170 250,256 140,342\" {}/>", w(30)), &format!("<path d=\"M290 350H390\" {}/>", w(30))], 1.25, "#B79DFF"),
        // double chevron
        mk("m2", "#7BE38A", "#17803F", &[&format!("<polyline points=\"110,176 200,256 110,336\" {}/>", w(40)), &format!("<polyline points=\"230,176 320,256 230,336\" {}/>", w(40))], 1.25, "#3DDC84"),
        // prompt line and two output lines
        mk("m3", "#5BB0FF", "#1442C4", &[&format!("<polyline points=\"120,150 200,210 120,270\" {}/>", w(36)), &format!("<path d=\"M250 210H392M120 340H340M120 408H280\" {}/>", w(36))], 1.15, "#5BA8FF"),
        // tilde and slash: a path
        mk("m4", "#FFD166", "#E89A12", &[&format!("<path d=\"M96 280C130 210 170 210 200 250S270 290 304 220\" {}/>", w(40)), &format!("<path d=\"M340 380L410 140\" {}/>", w(40))], 1.15, "#FFC247"),
        // frame with chevron inside
        mk("m5", "#3A3F4C", "#12141A", &[&format!("<rect x=\"92\" y=\"112\" width=\"328\" height=\"288\" rx=\"58\" {}/>", w(26)), &format!("<polyline points=\"170,208 246,262 170,316\" {}/>", w(30)), &format!("<path d=\"M282 320H350\" {}/>", w(30))], 1.1, "#FFFFFF"),
        // chevron in circle
        mk("m6", "#6FD6C4", "#12756A", &[&format!("<circle cx=\"256\" cy=\"256\" r=\"158\" {}/>", w(28)), &format!("<polyline points=\"212,186 282,256 212,326\" {}/>", w(40))], 1.1, "#3FE0C8"),
        // chevron and vertical caret
        mk("m7", "#FF7A8A", "#C42B50", &[&format!("<polyline points=\"130,170 240,256 130,342\" {}/>", w(46)), &format!("<path d=\"M322 170V342\" {}/>", w(40))], 1.25, "#FF7A8A"),
        // big single chevron and a dot
        mk("m8", "#8B7BFF", "#3A2BB5", &[&format!("<polyline points=\"170,120 330,256 170,392\" {}/>", w(56)), "<circle cx=\"380\" cy=\"392\" r=\"26\" fill=\"#FFFFFF\"/>"], 1.15, "#9A8CFF"),
        // hash (root)
        mk("m9", "#FF6B5B", "#B3261E", &[&format!("<path d=\"M200 120L170 392M326 120L296 392M118 214H400M104 298H386\" {}/>", w(38))], 1.2, "#FF7A6B"),
        // lambda-like: greater-than and underscore stacked tight, graphite-green
        mk("m10", "#4B5A52", "#171D1A", &[&format!("<polyline points=\"150,170 260,256 150,342\" {}/>", w(46)), &format!("<path d=\"M300 350H400\" {}/>", w(46))], 1.25, "#7CFFB0"),
        // chevron + underscore on a dark teal gradient, cursor bar
        mk("m11", "#3FB6D0", "#0B3A5C", &[&format!("<polyline points=\"130,170 240,256 130,342\" {}/>", w(42)), &format!("<path d=\"M292 342H392\" {}/>", w(42))], 1.25, "#63D8F0"),
        // slash and chevron: ">/" 
        mk("m12", "#F59EC8", "#C2418C", &[&format!("<polyline points=\"110,176 210,256 110,336\" {}/>", w(42)), &format!("<path d=\"M390 150L300 362\" {}/>", w(42))], 1.25, "#FF86C0"),
    ]
}

/// `apply`: save the two the user picked (the yellow `~/` for the terminal, the pink pointer for the browser)
fn apply() {
    let mut t = term_more().remove(3);
    t.name = "memrium-term".into();
    let mut w = web_variants().remove(5);
    w.name = "memrium-web".into();
    for d in [t, w] {
        icondoc::save(&icondoc::doc_path(&d.name), &d).unwrap();
    }
    println!("saved");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "apply") {
        apply();
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 180u32;
    let rows: Vec<Vec<IconDoc>> = if args.get(2).is_some_and(|a| a == "more") { let m = term_more(); vec![m[..6].to_vec(), m[6..].to_vec()] } else { vec![term_variants(), web_variants()] };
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
