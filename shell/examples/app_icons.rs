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

fn idea() -> IconDoc {
    let mut d = new_doc("com.jetbrains.IntelliJ-IDEA-Community", "#34343A", "#0A0A0D");
    add(&mut d, "gradient", "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"1\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#FC801D\"/><stop offset=\".35\" stop-color=\"#FE2857\"/><stop offset=\".7\" stop-color=\"#A53BF2\"/><stop offset=\"1\" stop-color=\"#087CFA\"/></linearGradient></defs><rect x=\"92\" y=\"92\" width=\"328\" height=\"328\" rx=\"66\" fill=\"url(#g)\"/>", glass(0.5, 0.0), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "black", "<rect x=\"92\" y=\"204\" width=\"216\" height=\"216\" rx=\"50\" fill=\"#000000\"/>", glass(0.2, 0.0), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "I", "<rect x=\"128\" y=\"246\" width=\"28\" height=\"86\" rx=\"9\" fill=\"#FFFFFF\"/>", flat(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "J", "<path d=\"M228 246 V306 C228 326 216 334 200 334 C188 334 180 330 174 322\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"28\" stroke-linecap=\"round\"/>", flat(), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "bar", "<rect x=\"128\" y=\"368\" width=\"88\" height=\"22\" rx=\"7\" fill=\"#FFFFFF\"/>", flat(), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[]);
    d
}

fn gparted() -> IconDoc {
    let mut d = white_doc("gparted");
    let parts = [("blue", "#3B82F6", 0.0, 150.0), ("green", "#22C55E", 154.0, 236.0), ("orange", "#FB923C", 240.0, 296.0), ("purple", "#A855F7", 300.0, 356.0)];
    for (n, c, a0, a1) in parts {
        add(&mut d, n, &format!("<path d=\"{}\" fill=\"{c}\"/>", wedge(256.0, 262.0, 170.0, a0 - 90.0, a1 - 90.0)), glass(0.7, 0.1), 1.0, 1.0, [0.0, 0.0]);
    }
    add(&mut d, "hole", "<circle cx=\"256\" cy=\"262\" r=\"58\" fill=\"#FFFFFF\"/>", glass(0.7, 0.2), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("hole", "#16161C", 1.0)]);
    d
}

/// Krita: the app's own logo (the colour wheel and the brush, from the Krita package's hicolor SVG, split into layers in
/// `examples/assets/krita/`), on a white plate.
fn krita() -> IconDoc {
    let mut d = white_doc("krita");
    let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
    let shadow = Glass { shadow_amount: 0.3, ..none };
    let parts = [
        ("colour wheel", include_str!("assets/krita/wheel.svg"), shadow),
        ("brush handle", include_str!("assets/krita/handle.svg"), shadow),
        ("ferrule", include_str!("assets/krita/ferrule.svg"), none),
        ("bristles", include_str!("assets/krita/bristles.svg"), none),
    ];
    for (name, svg_text, g) in parts {
        let id = d.next_id;
        d.next_id += 1;
        let props = Props { glass: g, scale: 1.0, offset: [0.01, 0.01], ..Props::default() };
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg_text.to_string()).into(), props: Variants::new(props) }) });
    }
    // on the black plate the dark brush would vanish: lighter greys
    darken(&mut d, &[("brush handle", "#A9B1C2", 1.0), ("bristles", "#D8DCE6", 1.0)]);
    plain_tinted(&mut d);
    d
}

fn protonup() -> IconDoc {
    let mut d = new_doc("protonup-qt", "#4CC3FF", "#1C4FD8");
    add(&mut d, "orbits", "<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"20\"><ellipse cx=\"250\" cy=\"250\" rx=\"170\" ry=\"62\" transform=\"rotate(0 250 250)\"/><ellipse cx=\"250\" cy=\"250\" rx=\"170\" ry=\"62\" transform=\"rotate(60 250 250)\"/><ellipse cx=\"250\" cy=\"250\" rx=\"170\" ry=\"62\" transform=\"rotate(120 250 250)\"/></g>", glass(0.6, 0.3), 0.8, 1.0, [0.0, 0.0]);
    add(&mut d, "nucleus", "<circle cx=\"250\" cy=\"250\" r=\"50\" fill=\"#FFFFFF\"/>", glass(0.9, 0.1), 1.0, 1.0, [0.0, 0.0]);
    add(&mut d, "badge", "<circle cx=\"392\" cy=\"392\" r=\"86\" fill=\"#FFFFFF\"/>", glass(0.7, 0.4), 0.9, 1.0, [0.0, 0.0]);
    add(&mut d, "arrow", "<polygon points=\"392,346 438,396 410,396 410,436 374,436 374,396 346,396\" fill=\"#2F6BFF\" stroke=\"#2F6BFF\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", flat(), 1.0, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("orbits", "#3FA9FF", 1.0), ("nucleus", "#BFE3FF", 1.0), ("badge", "#2F6BFF", 1.0), ("arrow", "#FFFFFF", 1.0)]);
    d
}

fn sober() -> IconDoc {
    let mut d = new_doc("org.vinegarhq.Sober", "#46D977", "#0B6E3A");
    add(&mut d, "square", "<rect x=\"112\" y=\"112\" width=\"288\" height=\"288\" rx=\"62\" fill=\"#FFFFFF\" transform=\"rotate(12 256 256)\"/>", glass(0.85, 0.3), 0.92, 1.0, [0.0, 0.0]);
    add(&mut d, "hole", "<rect x=\"204\" y=\"204\" width=\"104\" height=\"104\" rx=\"22\" fill=\"#1E9A53\" transform=\"rotate(12 256 256)\"/>", glass(0.4, 0.0), 0.95, 1.0, [0.0, 0.0]);
    darken(&mut d, &[("square", "#46D977", 1.0), ("hole", "#0B3D22", 1.0)]);
    d
}

fn stalker(name: &str, top: &str, bottom: &str, blades: &str, ring: bool, dark: &[(&str, &str, f32)]) -> IconDoc {
    let mut d = new_doc(name, top, bottom);
    if ring {
        add(&mut d, "ring", "<circle cx=\"256\" cy=\"256\" r=\"200\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"18\"/>", glass(0.6, 0.3), 0.7, 1.0, [0.0, 0.0]);
    }
    add(&mut d, "blades", &format!("<path d=\"{}\" fill=\"{blades}\" stroke=\"{blades}\" stroke-width=\"14\" stroke-linejoin=\"round\"/>", trefoil(256.0, 256.0, if ring { 160.0 } else { 186.0 }, if ring { 58.0 } else { 66.0 })), glass(0.8, 0.2), 0.97, 1.0, [0.0, 0.0]);
    add(&mut d, "dot", &format!("<circle cx=\"256\" cy=\"256\" r=\"{}\" fill=\"{blades}\"/>", if ring { 34 } else { 40 }), glass(0.8, 0.15), 0.97, 1.0, [0.0, 0.0]);
    darken(&mut d, dark);
    d
}

/// S.T.A.L.K.E.R. 2, drawn by the user (Desktop/stalker2.svg): a yellow-to-orange sun with the dark walls and the "2".
fn stalker2() -> IconDoc {
    let mut d = new_doc("steam_icon_1643320", "#2A2218", "#050505");
    let still = Glass { enabled: true, specular: 0.15, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.15, ..Glass::default() };
    add(&mut d, "sun", r##"<defs id="defs1"><linearGradient id="linearGradient5" ><stop style="stop-color:#ffff00;stop-opacity:1;" offset="0" id="stop5" /><stop style="stop-color:#bd5b00;stop-opacity:1;" offset="1" id="stop6" /></linearGradient><radialGradient xlink:href="#linearGradient5" id="radialGradient6" cx="257.67877" cy="256.81985" fx="257.67877" fy="256.81985" r="233.62875" gradientTransform="matrix(1,0,0,1.0441176,0,-11.33028)" gradientUnits="userSpaceOnUse" /></defs><ellipse style="fill:url(#radialGradient6);stroke-width:0.377" id="path5" cx="257.67877" cy="256.81985" rx="233.62875" ry="243.9359" />"##, still, 1.0, 0.9, [0.0, 0.0]);
    add(&mut d, "tower", r##"<path fill="#552200" d="m 142.58225,47.670572 67.85541,-24.050018 83.31614,-3.435717 66.99648,24.908948 -66.13755,141.723325 -73.86792,-0.42947 z"/>"##, still, 1.0, 0.9, [0.0, 0.0]);
    add(&mut d, "right wall", r##"<path fill="#552200" d="m 330.25829,262.40288 156.75459,-1.71786 -21.9027,99.63579 -44.66432,55.40094 -42.517,36.50449 -83.31613,-133.99296 z"/>"##, still, 1.0, 0.9, [0.0, 0.0]);
    add(&mut d, "left wall", r##"<path fill="#552200" d="M 27.056271,254.67251 171.78585,257.2493 209.57873,316.08595 138.28761,458.23874 63.560763,392.10119 36.933957,331.11722 19.755372,270.99217 Z"/>"##, still, 1.0, 0.9, [0.0, 0.0]);
    add(&mut d, "two", r##"<path fill="#342500" d="m 220.31535,269.70377 c 0.43355,-18.32269 -5.10009,-20.20541 -2.14732,-51.53575 l 20.6143,-19.3259 34.35717,3.86518 15.46072,15.89019 -0.85893,56.68933 -38.65181,155.03672 36.93396,0.42947 4.29464,12.88394 -0.85893,10.30715 -4.72411,3.86518 c 0,0 -60.55451,1.28839 -63.99023,0.42946 -3.43571,-0.85893 -2.14732,-20.18483 -2.14732,-20.18483 l 15.03126,-44.23486 c 0,0 29.2036,-99.63579 30.49199,-122.82688 1.28839,-23.19109 -4.29465,-45.52325 -4.29465,-45.52325 l -15.03126,0.42947 c 0,0 2.57679,42.51699 -1.71786,43.37592 -4.29464,0.85893 -31.78038,-3.43572 -31.78038,-3.43572 z"/>"##, still, 1.0, 0.9, [0.0, 0.0]);
    add(&mut d, "light block", r##"<path fill="#6f2e00" d="M 195.83587,128.83939 246.51269,60.983976 H 279.152 V 126.2626 l 32.63931,18.89644 -23.19109,29.20359 -66.99648,-6.0125 z"/>"##, still, 1.0, 0.9, [0.0, 0.0]);
    darken(&mut d, &[]);
    plain_tinted(&mut d);
    d
}

fn scrap() -> IconDoc {
    // the game's own picture: an orange disc with three dark bars cut in at each side, a dark ring, a grey disc and a hub
    let mut d = white_doc("steam_icon_387990");
    let k = 1.08;
    add(&mut d, "disc", "<defs><linearGradient id=\"o\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#F7AE00\"/><stop offset=\"1\" stop-color=\"#E86A00\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"213\" fill=\"url(#o)\"/>", glass(0.5, 0.0), 1.0, k, [0.0, 0.0]);
    add(&mut d, "bars", "<defs><clipPath id=\"c\"><circle cx=\"256\" cy=\"256\" r=\"213\"/></clipPath></defs><g clip-path=\"url(#c)\" fill=\"#424242\"><rect x=\"40\" y=\"192\" width=\"56\" height=\"21\"/><rect x=\"40\" y=\"245\" width=\"56\" height=\"22\"/><rect x=\"40\" y=\"299\" width=\"56\" height=\"21\"/><rect x=\"416\" y=\"192\" width=\"56\" height=\"21\"/><rect x=\"416\" y=\"245\" width=\"56\" height=\"22\"/><rect x=\"416\" y=\"299\" width=\"56\" height=\"21\"/></g>", flat(), 1.0, k, [0.0, 0.0]);
    add(&mut d, "ring", "<circle cx=\"256\" cy=\"256\" r=\"128\" fill=\"#424242\"/>", glass(0.4, 0.0), 1.0, k, [0.0, 0.0]);
    add(&mut d, "inner", "<defs><linearGradient id=\"i\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#A5AEB6\"/><stop offset=\"1\" stop-color=\"#919BA3\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"96\" fill=\"url(#i)\"/>", glass(0.5, 0.0), 1.0, k, [0.0, 0.0]);
    add(&mut d, "hub", "<circle cx=\"256\" cy=\"256\" r=\"21\" fill=\"#424242\"/>", flat(), 1.0, k, [0.0, 0.0]);
    darken(&mut d, &[]);
    plain_tinted(&mut d);
    d
}

/// Brotato (Steam 1942280): the game's own portrait (the .ico from the Desktop) as it is, on a warm plate. A trace to
/// vectors (potrace) was tried and looked worse than the picture, so the picture stays.
fn brotato() -> IconDoc {
    let home = std::env::var("HOME").unwrap();
    let img = image::open(format!("{home}/Desktop/cf95923a6a3ae16d8b8c89d1092b28ff2e084db7.ico")).expect("the game's icon").to_rgba8();
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let mut d = new_doc("steam_icon_1942280", "#FFD36B", "#EE8A1E");
    let soft = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.3, ..Glass::default() };
    add(&mut d, "portrait", &format!("<image x=\"0\" y=\"0\" width=\"512\" height=\"512\" href=\"data:image/png;base64,{}\"/>", base64(&png)), soft, 1.0, 0.84, [0.0, 0.0]);
    darken(&mut d, &[]);
    plain_tinted(&mut d);
    d
}

/// Counter-Strike 2 (Steam 730): the game's own icon (the .ico from the Desktop) as vectors: a navy tile, the yellow half
/// and the white soldier (traced from the picture with potrace; flat colours trace cleanly), in the shape of a plate.
fn cs2() -> IconDoc {
    let mut d = new_doc("steam_icon_730", "#283A7E", "#283A7E");
    d.background.default.shape = Shape::None;
    let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
    let shadow = Glass { shadow_amount: 0.3, ..none };
    let parts = [
        ("navy tile", include_str!("assets/cs2/navy.svg"), shadow),
        ("yellow half", include_str!("assets/cs2/yellow.svg"), none),
        ("soldier", include_str!("assets/cs2/soldier.svg"), none),
    ];
    for (name, svg_text, g) in parts {
        let id = d.next_id;
        d.next_id += 1;
        let props = Props { glass: g, ..Props::default() };
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg_text.to_string()).into(), props: Variants::new(props) }) });
    }
    plain_tinted(&mut d);
    d
}

/// Mindustry (Steam 1127400): the game's own icon (Steam's .ico) as vectors, traced with potrace from flat colours
/// (`examples/assets/mindustry/`): the grey tile, the orange rays, the bolts, the brown and beige facets, the white
/// diamond and the dark frame, in the shape of a plate.
fn mindustry() -> IconDoc {
    let mut d = new_doc("steam_icon_1127400", "#AEB6BC", "#AEB6BC");
    d.background.default.shape = Shape::None;
    let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
    let shadow = Glass { shadow_amount: 0.3, ..none };
    let parts = [
        ("grey tile", include_str!("assets/mindustry/grey.svg"), shadow),
        ("orange rays", include_str!("assets/mindustry/orange.svg"), none),
        ("bolts", include_str!("assets/mindustry/bolt.svg"), none),
        ("brown facets", include_str!("assets/mindustry/brown.svg"), none),
        ("beige facets", include_str!("assets/mindustry/beige.svg"), none),
        ("white diamond", include_str!("assets/mindustry/white.svg"), none),
        ("dark frame", include_str!("assets/mindustry/dark.svg"), none),
    ];
    for (name, svg_text, g) in parts {
        let id = d.next_id;
        d.next_id += 1;
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg_text.to_string()).into(), props: Variants::new(Props { glass: g, ..Props::default() }) }) });
    }
    plain_tinted(&mut d);
    d
}

/// Memrium Player: a vinyl record as the desktop widget draws it (fine grooves, two light wedges, a label with spokes and a
/// dot, a silver spindle), a black disc on a warm plate.
fn player() -> IconDoc {
    let mut d = new_doc("memrium-endorphin", "#FF7A8A", "#B8204E");
    let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
    let shadow = Glass { shadow_amount: 0.55, ..none };
    let k = 0.98;
    add(&mut d, "vinyl", "<defs><radialGradient id=\"v\" cx=\".4\" cy=\".35\" r=\".8\"><stop offset=\"0\" stop-color=\"#2A2A31\"/><stop offset=\"1\" stop-color=\"#0A0A0D\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"232\" fill=\"url(#v)\"/><circle cx=\"256\" cy=\"256\" r=\"228\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".22\" stroke-width=\"4\"/>", shadow, 1.0, k, [0.0, 0.0]);
    let mut rings = String::new();
    let mut r = 112.0f32;
    let mut i = 0;
    while r < 222.0 {
        rings += &format!("<circle cx=\"256\" cy=\"256\" r=\"{r:.1}\" stroke-opacity=\"{}\"/>", if i % 3 == 0 { 0.12 } else { 0.06 });
        r += 7.5;
        i += 1;
    }
    add(&mut d, "grooves", &format!("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"1.8\">{rings}</g>"), none, 1.0, k, [0.0, 0.0]);
    // a soft shade towards the rim, so that the flat pink record of the dark look is round too
    add(&mut d, "vinyl shade", "<defs><radialGradient id=\"s\" cx=\"256\" cy=\"256\" r=\"232\" gradientUnits=\"userSpaceOnUse\"><stop offset=\".5\" stop-color=\"#000000\" stop-opacity=\"0\"/><stop offset=\"1\" stop-color=\"#000000\" stop-opacity=\".38\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"232\" fill=\"url(#s)\"/>", none, 1.0, k, [0.0, 0.0]);
    let w = |a0: f32, a1: f32| format!("<path d=\"{}\"/>", wedge(256.0, 256.0, 228.0, a0, a1));
    add(&mut d, "light wedges", &format!("<defs><radialGradient id=\"w\" cx=\"256\" cy=\"256\" r=\"228\" gradientUnits=\"userSpaceOnUse\"><stop offset=\".38\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/><stop offset=\".62\" stop-color=\"#FFFFFF\" stop-opacity=\".5\"/><stop offset=\".92\" stop-color=\"#FFFFFF\" stop-opacity=\".18\"/><stop offset=\"1\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></radialGradient></defs><g fill=\"url(#w)\">{}{}</g>", w(16.0, 52.0), w(196.0, 232.0)), none, 1.0, k, [0.0, 0.0]);
    add(&mut d, "label", "<defs><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFE49A\"/><stop offset=\"1\" stop-color=\"#FF9440\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"92\" fill=\"url(#l)\"/>", none, 1.0, k, [0.0, 0.0]);
    let spokes: String = [0.0f32, 120.0, 240.0].iter().map(|a| format!("<path d=\"{}\"/>", wedge(256.0, 256.0, 84.0, a - 10.0, a + 10.0))).collect();
    add(&mut d, "label spokes", &format!("<g fill=\"#FFFFFF\" fill-opacity=\".45\">{spokes}</g><circle cx=\"309\" cy=\"256\" r=\"11\" fill=\"#FFFFFF\"/>"), none, 1.0, k, [0.0, 0.0]);
    add(&mut d, "spindle", "<circle cx=\"256\" cy=\"256\" r=\"9\" fill=\"#D6D9E0\"/>", none, 1.0, k, [0.0, 0.0]);
    // the dark look: the record is pink
    darken(&mut d, &[("vinyl", "#E03F85", 1.0)]);
    plain_tinted(&mut d);
    d
}

fn stardew() -> IconDoc {
    let png = std::fs::read(format!("{}/.local/share/icons/hicolor/256x256/apps/steam_icon_413150.png", std::env::var("HOME").unwrap())).expect("the game's own icon");
    let mut d = white_doc("steam_icon_413150");
    // glass that does nothing, so that the default look does not dress (and soften) the pixels
    let still = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.12, ..Glass::default() };
    add(&mut d, "pixel chicken", &format!("<image x=\"0\" y=\"0\" width=\"512\" height=\"512\" style=\"image-rendering:pixelated\" href=\"data:image/png;base64,{}\"/>", base64(&png)), still, 1.0, 0.78, [0.0, 0.0]);
    darken(&mut d, &[]);
    plain_tinted(&mut d);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = vec![
        idea(),
        gparted(),
        krita(),
        protonup(),
        // sober() stays the user's own older icon (restored from backup)
        stalker2(),
        stalker("steam_icon_2427430", "#A89D6E", "#2E2B18", "#FFFFFF", false, &[("blades", "#E8D55A", 1.0), ("dot", "#E8D55A", 1.0)]),
        stalker("steam_icon_2427410", "#4A4D49", "#0D0E0D", "#FFD21F", false, &[]),
        scrap(),
        brotato(),
        cs2(),
        mindustry(),
        player(),
        stardew(),
    ];
    if args.get(2).is_some_and(|a| a == "save") {
        for d in &docs {
            match icondoc::save_generated(d).unwrap() { true => {}, false => eprintln!("{}: edited since, not overwritten (the new drawing is in icons-proposed/{}.memicon)", d.name, d.name) }
        }
        println!("saved {}", docs.len());
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let (n, gap, per_row) = (180u32, 12u32, 5usize);
    let rows = docs.len().div_ceil(per_row) as u32;
    let mut out = image::RgbaImage::from_pixel(per_row as u32 * (2 * n + 2 * gap) + gap, rows * (n + gap) + gap, image::Rgba([70, 80, 100, 255]));
    for (k, doc) in docs.iter().enumerate() {
        let (col, row) = ((k % per_row) as u32, (k / per_row) as u32);
        for (j, look) in [Appearance::Default, Appearance::Dark].into_iter().enumerate() {
            let img = r.render(doc, look, n);
            image::imageops::overlay(&mut out, &img, (gap + (col * 2 + j as u32) * (n + gap)) as i64 + (col * gap) as i64, (gap + row * (n + gap)) as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
