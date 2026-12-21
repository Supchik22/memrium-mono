//! Eight ideas for the calculator icon on one sheet (nothing is saved): `calc_variants <out.png> [dark]`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{GlassTune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn rect(x: f32, y: f32, w: f32, h: f32, rx: f32, fill: &str) -> String {
    format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\" fill=\"{fill}\"/>")
}

fn stroke(d: &str, colour: &str, w: f32) -> String {
    format!("<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{w}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>")
}

fn glass(specular: f32, translucency: f32) -> Glass {
    Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() }
}

fn doc(name: &str, top: [f32; 3], bottom: [f32; 3]) -> IconDoc {
    let mut d = IconDoc::new(name);
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.6, shadow_amount: 0.4, ..Glass::default() } });
    d
}

fn add(d: &mut IconDoc, name: &str, body: String, g: Glass, opacity: f32, scale: f32) {
    let id = d.next_id;
    d.next_id += 1;
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg(&body), props: Variants::new(Props { glass: g, opacity, scale, ..Props::default() }) }) });
}

/// a grid of keys: (column, row) -> colour
fn keys(x0: f32, y0: f32, size: f32, gap: f32, cols: u32, rows: u32, radius: f32, colour: &dyn Fn(u32, u32) -> Option<String>) -> String {
    keys_hw(x0, y0, size, size, gap, cols, rows, radius, colour)
}

fn keys_hw(x0: f32, y0: f32, w: f32, h: f32, gap: f32, cols: u32, rows: u32, radius: f32, colour: &dyn Fn(u32, u32) -> Option<String>) -> String {
    let mut s = String::new();
    for r in 0..rows {
        for c in 0..cols {
            if let Some(f) = colour(c, r) {
                s += &rect(x0 + c as f32 * (w + gap), y0 + r as f32 * (h + gap), w, h, radius, &f);
            }
        }
    }
    s
}

/// a seven-segment digit at (x, y), `h` tall, as rounded bars (`on` is a mask a..g)
fn digit(x: f32, y: f32, h: f32, n: u32, colour: &str) -> String {
    const MASK: [u8; 10] = [0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111, 0b1111111, 0b1101111];
    let (w, t) = (h * 0.55, h * 0.12);
    let half = h / 2.0;
    let bars = [(x + t, y, w - 2.0 * t, t), (x + w - t, y + t, t, half - t), (x + w - t, y + half, t, half - t), (x + t, y + h - t, w - 2.0 * t, t), (x, y + half, t, half - t), (x, y + t, t, half - t), (x + t, y + half - t / 2.0, w - 2.0 * t, t)];
    let mut s = String::new();
    for (i, b) in bars.iter().enumerate() {
        if MASK[n as usize] >> i & 1 == 1 {
            s += &rect(b.0, b.1, b.2, b.3, t / 2.0, colour);
        }
    }
    s
}

const BODY: &str = "<rect x=\"118\" y=\"78\" width=\"276\" height=\"360\" rx=\"56\" fill=\"#FFFFFF\"/>";

/// A colour: the plate's top and bottom, an accent for keys and marks, a pale tint for a display, a name.
struct Hue {
    name: &'static str,
    top: [f32; 3],
    bottom: [f32; 3],
    accent: &'static str,
    tint: &'static str,
    /// a pale plate: white symbols would vanish, so the symbols take the accent
    light: bool,
}

const HUES: [Hue; 12] = [
    Hue { name: "orange", top: [1.0, 0.66, 0.22], bottom: [0.92, 0.34, 0.06], accent: "#FF9F1C", tint: "#FFE2B5", light: false },
    Hue { name: "red", top: [1.0, 0.42, 0.40], bottom: [0.78, 0.10, 0.14], accent: "#FF5A52", tint: "#FFD0CC", light: false },
    Hue { name: "pink", top: [1.0, 0.55, 0.78], bottom: [0.84, 0.18, 0.52], accent: "#FF4FA0", tint: "#FFD3E8", light: false },
    Hue { name: "purple", top: [0.66, 0.45, 1.0], bottom: [0.38, 0.16, 0.80], accent: "#A06BFF", tint: "#E3D2FF", light: false },
    Hue { name: "indigo", top: [0.46, 0.46, 0.98], bottom: [0.20, 0.18, 0.62], accent: "#7C7CFF", tint: "#D6D6FF", light: false },
    Hue { name: "blue", top: [0.35, 0.58, 1.0], bottom: [0.14, 0.26, 0.82], accent: "#4C8DFF", tint: "#CFE0FF", light: false },
    Hue { name: "sky", top: [0.42, 0.82, 1.0], bottom: [0.10, 0.52, 0.86], accent: "#32B8FF", tint: "#D2F0FF", light: false },
    Hue { name: "teal", top: [0.20, 0.78, 0.72], bottom: [0.05, 0.50, 0.52], accent: "#2DD4BF", tint: "#C3F5EE", light: false },
    Hue { name: "green", top: [0.45, 0.85, 0.38], bottom: [0.12, 0.58, 0.20], accent: "#34C759", tint: "#D3F5CC", light: false },
    Hue { name: "yellow", top: [1.0, 0.84, 0.28], bottom: [0.93, 0.58, 0.06], accent: "#FFC400", tint: "#FFF0B0", light: false },
    Hue { name: "graphite", top: [0.36, 0.37, 0.41], bottom: [0.12, 0.13, 0.16], accent: "#FF9F1C", tint: "#9BE8B8", light: false },
    Hue { name: "white", top: [1.0, 1.0, 1.0], bottom: [0.88, 0.90, 0.89], accent: "#FF7A1A", tint: "#BFD8FF", light: true },
];

/// A: a glass calculator, white (or in the accent on a pale plate)
fn glass_calc(h: &Hue) -> IconDoc {
    let ink = if h.light { h.accent } else { "#FFFFFF" };
    let mut d = doc(&format!("glass {}", h.name), h.top, h.bottom);
    add(&mut d, "body", BODY.replace("#FFFFFF", ink), glass(0.8, 0.4), 0.55, 1.08);
    add(&mut d, "display", rect(146.0, 106.0, 220.0, 78.0, 24.0, ink), glass(0.7, 0.2), 0.92, 1.08);
    let k = keys_hw(148.0, 210.0, 62.0, 46.0, 12.0, 2, 4, 15.0, &|_, _| Some(ink.into())) + &rect(302.0, 210.0, 62.0, 202.0, 15.0, ink);
    add(&mut d, "keys", k, glass(0.7, 0.2), 0.92, 1.08);
    d
}

/// B: a dark device with the hue on the display, the operation keys and the equals
fn device(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("device {}", h.name), h.top, h.bottom);
    add(&mut d, "body", rect(118.0, 78.0, 276.0, 360.0, 56.0, "#1B1C20"), glass(0.5, 0.0), 1.0, 1.08);
    add(&mut d, "display", rect(146.0, 106.0, 220.0, 78.0, 24.0, h.tint), glass(0.5, 0.0), 1.0, 1.08);
    add(&mut d, "keys", keys_hw(148.0, 210.0, 62.0, 46.0, 12.0, 2, 4, 15.0, &|_, _| Some("#4B4E5A".into())), glass(0.6, 0.0), 1.0, 1.08);
    add(&mut d, "ops", rect(302.0, 210.0, 62.0, 46.0, 15.0, "#7C8296") + &rect(302.0, 268.0, 62.0, 46.0, 15.0, "#7C8296") + &rect(302.0, 326.0, 62.0, 86.0, 15.0, h.accent), glass(0.7, 0.0), 1.0, 1.08);
    d
}

/// C: four tiles with the four operations
fn four(h: &Hue) -> IconDoc {
    let ink = if h.light { h.accent } else { "#FFFFFF" };
    let mut d = doc(&format!("four {}", h.name), h.top, h.bottom);
    let tiles = rect(82.0, 82.0, 168.0, 168.0, 44.0, ink) + &rect(262.0, 82.0, 168.0, 168.0, 44.0, ink) + &rect(82.0, 262.0, 168.0, 168.0, 44.0, ink) + &rect(262.0, 262.0, 168.0, 168.0, 44.0, ink);
    add(&mut d, "tiles", tiles, glass(0.8, 0.35), if h.light { 0.35 } else { 0.62 }, 1.0);
    let m = if h.light { h.accent } else { "#FFFFFF" };
    let marks = stroke("M166 126V206M126 166H206", m, 30.0) + &stroke("M306 166H386", m, 30.0) + &stroke("M142 318L190 366M190 318L142 366", m, 30.0) + &stroke("M306 346H386", m, 30.0) + &format!("<circle cx=\"346\" cy=\"310\" r=\"9\" fill=\"{m}\"/><circle cx=\"346\" cy=\"382\" r=\"9\" fill=\"{m}\"/>");
    add(&mut d, "marks", marks, glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// H: the retro one with round keys; the hue is the first row and the right column
fn retro(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("retro {}", h.name), h.top, h.bottom);
    add(&mut d, "body", rect(106.0, 66.0, 300.0, 380.0, 50.0, "#2B2B2F"), glass(0.5, 0.0), 1.0, 1.04);
    add(&mut d, "display", rect(136.0, 96.0, 240.0, 70.0, 18.0, "#D9DDC9"), glass(0.4, 0.0), 1.0, 1.04);
    let mut round = String::new();
    for r in 0..4 {
        for c in 0..4 {
            let colour = if c == 3 { h.accent } else if r == 0 { h.tint } else { "#E7E7EA" };
            round += &format!("<circle cx=\"{}\" cy=\"{}\" r=\"27\" fill=\"{colour}\"/>", 168 + c * 59, 214 + r * 62);
        }
    }
    add(&mut d, "keys", round, glass(0.7, 0.0), 1.0, 1.04);
    d
}

/// D: tilted white calculator, the right column in the hue
fn tilted(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("tilted {}", h.name), h.top, h.bottom);
    let rot = |inner: String| format!("<g transform=\"rotate(-14 256 256)\">{inner}</g>");
    add(&mut d, "body", rot(BODY.into()), glass(0.8, 0.3), 0.94, 1.06);
    add(&mut d, "display", rot(rect(146.0, 106.0, 220.0, 78.0, 24.0, "#2A3250")), glass(0.6, 0.0), 1.0, 1.06);
    add(&mut d, "keys", rot(keys(148.0, 210.0, 52.0, 14.0, 4, 4, 14.0, &|c, _| Some(if c == 3 { h.accent.into() } else { "#DDE3F2".into() }))), glass(0.7, 0.0), 1.0, 1.06);
    d
}

/// E: seven segments in the hue on a dark screen
fn segments(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("segments {}", h.name), h.top, h.bottom);
    add(&mut d, "screen", rect(70.0, 120.0, 372.0, 272.0, 60.0, "#101114"), glass(0.4, 0.0), 1.0, 1.0);
    let c = if h.name == "graphite" { "#9BE8B8" } else { h.tint };
    add(&mut d, "digits", digit(110.0, 160.0, 192.0, 4, c) + &digit(250.0, 160.0, 192.0, 2, c) + &rect(386.0, 336.0, 20.0, 20.0, 10.0, c), glass(0.3, 0.0), 1.0, 1.0);
    d
}

fn ink(h: &Hue) -> &'static str {
    if h.light { h.accent } else { "#FFFFFF" }
}

/// F: a big square root
fn root(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("root {}", h.name), h.top, h.bottom);
    add(&mut d, "root", stroke("M84 288L146 254L216 410L330 104H440", ink(h), 50.0), glass(0.9, 0.35), 0.95, 1.0);
    d
}

/// G: percent
fn percent(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("percent {}", h.name), h.top, h.bottom);
    let i = ink(h);
    add(&mut d, "circles", format!("<circle cx=\"166\" cy=\"166\" r=\"58\" fill=\"none\" stroke=\"{i}\" stroke-width=\"38\"/><circle cx=\"346\" cy=\"346\" r=\"58\" fill=\"none\" stroke=\"{i}\" stroke-width=\"38\"/>"), glass(0.9, 0.35), 0.95, 1.0);
    add(&mut d, "slash", stroke("M364 138L148 374", i, 42.0), glass(0.9, 0.25), 0.9, 1.0);
    d
}

/// I: a plus over an equals, like a sum
fn plus_equals(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("sum {}", h.name), h.top, h.bottom);
    let i = ink(h);
    add(&mut d, "plus", stroke("M256 86V246M176 166H336", i, 50.0), glass(0.9, 0.3), 0.75, 1.0);
    add(&mut d, "equals", stroke("M150 330H362M150 410H362", i, 50.0), glass(0.9, 0.3), 0.95, 1.0);
    d
}

/// J: only the keys, a 3 by 3 pad of glass squircles with the equals in the hue's deepest shade
fn keypad(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("keypad {}", h.name), h.top, h.bottom);
    let i = ink(h);
    add(&mut d, "keys", keys(86.0, 86.0, 98.0, 22.0, 3, 3, 30.0, &|c, r| (c != 2 || r != 2).then(|| i.into())), glass(0.8, 0.35), 0.7, 1.0);
    let eq = if h.light { "#FFFFFF" } else { "#FFFFFF" };
    add(&mut d, "equals", rect(326.0, 326.0, 98.0, 98.0, 30.0, eq) + &stroke("M350 360H400M350 390H400", h.accent, 14.0), glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// K: a light device (white body) with the keys in the hue
fn light_device(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("light {}", h.name), h.top, h.bottom);
    add(&mut d, "body", rect(118.0, 78.0, 276.0, 360.0, 56.0, "#F7F8FA"), glass(0.7, 0.0), 1.0, 1.08);
    add(&mut d, "display", rect(146.0, 106.0, 220.0, 78.0, 24.0, "#23262E"), glass(0.5, 0.0), 1.0, 1.08);
    add(&mut d, "keys", keys_hw(148.0, 210.0, 62.0, 46.0, 12.0, 2, 4, 15.0, &|_, _| Some("#DADDE5".into())), glass(0.6, 0.0), 1.0, 1.08);
    add(&mut d, "ops", rect(302.0, 210.0, 62.0, 46.0, 15.0, h.tint) + &rect(302.0, 268.0, 62.0, 46.0, 15.0, h.tint) + &rect(302.0, 326.0, 62.0, 86.0, 15.0, h.accent), glass(0.7, 0.0), 1.0, 1.08);
    d
}

/// L: a graphing calculator: a curve on the display, a few keys under it
fn graphing(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("graph {}", h.name), h.top, h.bottom);
    add(&mut d, "body", rect(126.0, 60.0, 260.0, 392.0, 50.0, "#1E2026"), glass(0.5, 0.0), 1.0, 1.04);
    add(&mut d, "display", rect(150.0, 86.0, 212.0, 170.0, 22.0, "#0E1A16"), glass(0.4, 0.0), 1.0, 1.04);
    let c = if h.name == "graphite" { "#9BE8B8" } else { h.tint };
    add(&mut d, "curve", stroke("M164 220C196 220 206 112 240 112S288 236 320 200 344 140 350 136", c, 12.0) + &stroke("M164 172H350", "#3A4A44", 4.0), glass(0.2, 0.0), 1.0, 1.04);
    add(&mut d, "keys", keys_hw(152.0, 278.0, 44.0, 32.0, 12.0, 4, 4, 10.0, &|c, r| Some(if r == 0 { h.accent.into() } else if c == 3 { "#8E95A8".into() } else { "#4B4E5A".into() })), glass(0.6, 0.0), 1.0, 1.04);
    d
}

fn variants() -> Vec<IconDoc> {
    let designs: [fn(&Hue) -> IconDoc; 12] = [glass_calc, device, four, retro, tilted, segments, root, percent, plus_equals, keypad, light_device, graphing];
    designs.iter().flat_map(|f| HUES.iter().map(f)).collect()
}

/// The dark look: the icon's own colours on a black plate.
fn darken(doc: &mut IconDoc, set: &[(&str, &str, f32)]) {
    let rgb = |h: &str| -> [f32; 3] {
        let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
        [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
    };
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = set.iter().find(|s| s.0 == n.name) {
            let base = n.props().default.clone();
            // (see-through glass fades the colour out on black: solid here)
            let new = Props { fill: Some(rgb(colour)), opacity: *op, glass: Glass { translucency: 0.0, ..base.glass }, ..base };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
}

/// The chosen one (2026-12-21): the sum on pink, as the document `memrium-calc`.
fn chosen() -> IconDoc {
    let pink = HUES.iter().find(|h| h.name == "pink").unwrap();
    let mut d = plus_equals(pink);
    d.name = "memrium-calc".into();
    darken(&mut d, &[("plus", "#FF5FAA", 1.0), ("equals", "#FF8CC4", 1.0)]);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "final") {
        let d = chosen();
        if args.get(3).is_some_and(|a| a == "save") {
            match icondoc::save_generated(&d).unwrap() {
                true => println!("saved"),
                false => eprintln!("memrium-calc was edited since, not overwritten (see icons-proposed/)"),
            }
        }
        let mut r = Renderer::new();
        r.tune = GlassTune::load();
        let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
        let n = 320u32;
        let mut out = image::RgbaImage::from_pixel(n * 4 + 100, n + 40, image::Rgba([236, 236, 240, 255]));
        for (k, look) in looks.iter().enumerate() {
            image::imageops::overlay(&mut out, &r.render(&d, *look, n), 20 + k as i64 * (n as i64 + 20), 20);
        }
        out.save(&args[1]).unwrap();
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let look = if args.get(2).is_some_and(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let (n, gap, cols) = (200u32, 26u32, 12u32);
    let docs = variants();
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        let img = r.render(doc, look, n);
        image::imageops::overlay(&mut out, &img, x as i64, y as i64);
        eprintln!("{}", doc.name);
    }
    out.save(&args[1]).unwrap();
}
