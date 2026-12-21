//! Ideas for the Icons Composer icon (`memrium-icons`), shapes by colours, on one sheet (nothing is saved):
//! `composer_variants <out.png> [dark]`.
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


fn ink(h: &Hue) -> &'static str {
    if h.light { h.accent } else { "#FFFFFF" }
}

/// the points of a star with `n` tips round (cx, cy)
fn star(cx: f32, cy: f32, r: f32, inner: f32, n: u32, fill: &str) -> String {
    let pts: Vec<String> = (0..n * 2)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
            let rr = if i % 2 == 0 { r } else { r * inner };
            format!("{:.1},{:.1}", cx + rr * a.cos(), cy + rr * a.sin())
        })
        .collect();
    format!("<polygon points=\"{}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", pts.join(" "))
}

fn poly(points: &str, fill: &str, round: f32) -> String {
    format!("<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>")
}

/// 1: as it is now: a card with three shapes and a pencil over it
fn card_pencil(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("card {}", h.name), h.top, h.bottom);
    add(&mut d, "card", rect(84.0, 92.0, 260.0, 250.0, 56.0, i), glass(0.8, 0.35), 0.5, 1.0);
    add(&mut d, "shapes", format!("<circle cx=\"150\" cy=\"160\" r=\"30\" fill=\"{i}\"/>") + &poly("250,126 290,196 210,196", i, 14.0) + &star(160.0, 262.0, 40.0, 0.45, 5, i), glass(0.7, 0.0), 0.95, 1.0);
    add(&mut d, "pencil", stroke("M412 182L256 392", i, 58.0) + &poly("232,396 270,410 226,442", i, 10.0), glass(0.8, 0.3), 0.92, 1.0);
    d
}

/// 2: a stack of three tiles fanned out: the layers of an icon
fn fan(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("fan {}", h.name), h.top, h.bottom);
    let tile = |deg: f32, dx: f32| format!("<g transform=\"translate({dx} 0) rotate({deg} 256 256)\">{}</g>", rect(140.0, 140.0, 232.0, 232.0, 62.0, i));
    add(&mut d, "back", tile(-22.0, -40.0), glass(0.7, 0.3), 0.35, 1.0);
    add(&mut d, "middle", tile(-8.0, -6.0), glass(0.7, 0.3), 0.55, 1.0);
    add(&mut d, "front", tile(8.0, 34.0), glass(0.9, 0.3), 0.92, 1.0);
    d
}

/// 3: a glass lens over a tile: the glass the editor makes
fn lens(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("lens {}", h.name), h.top, h.bottom);
    add(&mut d, "tile", rect(96.0, 170.0, 230.0, 230.0, 58.0, i), glass(0.6, 0.0), 0.55, 1.0);
    add(&mut d, "lens", format!("<circle cx=\"318\" cy=\"200\" r=\"118\" fill=\"{i}\"/>"), glass(1.0, 0.55), 0.8, 1.0);
    d
}

/// 4: a pen nib, the vector tool
fn nib(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("nib {}", h.name), h.top, h.bottom);
    add(&mut d, "nib", poly("256,78 372,262 314,404 198,404 140,262", i, 26.0), glass(0.9, 0.35), 0.92, 1.0);
    let cut = if h.light { "#FFFFFF" } else { h.accent };
    add(&mut d, "slit", stroke("M256 90V238", cut, 14.0) + &format!("<circle cx=\"256\" cy=\"262\" r=\"26\" fill=\"{cut}\"/>"), glass(0.4, 0.0), 1.0, 1.0);
    add(&mut d, "base", rect(186.0, 418.0, 140.0, 40.0, 14.0, i), glass(0.8, 0.2), 0.7, 1.0);
    d
}

/// 5: a Bezier curve with its anchors and handles
fn bezier(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("bezier {}", h.name), h.top, h.bottom);
    add(&mut d, "handles", stroke("M100 384L168 116M412 128L344 396", i, 8.0) + &format!("<circle cx=\"168\" cy=\"116\" r=\"20\" fill=\"{i}\"/><circle cx=\"344\" cy=\"396\" r=\"20\" fill=\"{i}\"/>"), glass(0.6, 0.0), 0.6, 1.0);
    add(&mut d, "curve", stroke("M100 384C168 116 344 396 412 128", i, 30.0), glass(0.9, 0.3), 0.95, 1.0);
    add(&mut d, "anchors", rect(74.0, 358.0, 52.0, 52.0, 12.0, i) + &rect(386.0, 102.0, 52.0, 52.0, 12.0, i), glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// 6: four tiles with a shape each
fn shapes4(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("shapes {}", h.name), h.top, h.bottom);
    let t = rect(82.0, 82.0, 168.0, 168.0, 44.0, i) + &rect(262.0, 82.0, 168.0, 168.0, 44.0, i) + &rect(82.0, 262.0, 168.0, 168.0, 44.0, i) + &rect(262.0, 262.0, 168.0, 168.0, 44.0, i);
    add(&mut d, "tiles", t, glass(0.8, 0.35), if h.light { 0.3 } else { 0.5 }, 1.0);
    let m = if h.light { h.accent } else { "#FFFFFF" };
    let marks = format!("<circle cx=\"166\" cy=\"166\" r=\"46\" fill=\"{m}\"/>") + &rect(306.0, 122.0, 88.0, 88.0, 16.0, m) + &poly("166,304 212,384 120,384", m, 16.0) + &star(346.0, 350.0, 54.0, 0.45, 5, m);
    add(&mut d, "marks", marks, glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// 7: a magic wand with sparkles
fn wand(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("wand {}", h.name), h.top, h.bottom);
    add(&mut d, "wand", stroke("M108 410L318 200", i, 44.0), glass(0.8, 0.3), 0.85, 1.0);
    add(&mut d, "star", star(358.0, 160.0, 92.0, 0.42, 4, i), glass(1.0, 0.3), 0.98, 1.0);
    add(&mut d, "sparks", star(180.0, 150.0, 34.0, 0.35, 4, i) + &star(400.0, 360.0, 40.0, 0.35, 4, i), glass(0.8, 0.0), 0.75, 1.0);
    d
}

/// 8: a selection frame with corner handles and the pointer
fn frame(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("frame {}", h.name), h.top, h.bottom);
    add(&mut d, "fill", rect(110.0, 110.0, 260.0, 260.0, 60.0, i), glass(0.6, 0.35), 0.35, 1.0);
    let handles = rect(88.0, 88.0, 44.0, 44.0, 10.0, i) + &rect(348.0, 88.0, 44.0, 44.0, 10.0, i) + &rect(88.0, 348.0, 44.0, 44.0, 10.0, i) + &rect(348.0, 348.0, 44.0, 44.0, 10.0, i);
    add(&mut d, "frame", format!("<rect x=\"110\" y=\"110\" width=\"260\" height=\"260\" rx=\"60\" fill=\"none\" stroke=\"{i}\" stroke-width=\"12\"/>") + &handles, glass(0.7, 0.0), 0.95, 1.0);
    let arrow = if h.light { "#22252C" } else { "#FFFFFF" };
    add(&mut d, "pointer", poly("300,300 446,354 380,376 420,438 392,452 352,392 306,436", arrow, 14.0), glass(0.9, 0.0), 1.0, 1.0);
    d
}

/// 9: three shapes overlapping, each its own glass
fn overlap(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("overlap {}", h.name), h.top, h.bottom);
    add(&mut d, "square", rect(222.0, 214.0, 196.0, 196.0, 38.0, i), glass(0.8, 0.4), 0.55, 1.0);
    add(&mut d, "circle", format!("<circle cx=\"196\" cy=\"200\" r=\"112\" fill=\"{i}\"/>"), glass(0.9, 0.45), 0.75, 1.0);
    add(&mut d, "triangle", poly("170,420 252,280 334,420", i, 30.0), glass(1.0, 0.3), 0.95, 1.0);
    d
}

/// 10: an icon tile on the icon: a squircle with a sparkle in it
fn tile_spark(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("tile {}", h.name), h.top, h.bottom);
    add(&mut d, "tile", rect(100.0, 100.0, 312.0, 312.0, 92.0, i), glass(0.9, 0.35), if h.light { 0.25 } else { 0.55 }, 1.0);
    let m = if h.light { h.accent } else { "#FFFFFF" };
    add(&mut d, "spark", star(256.0, 256.0, 112.0, 0.3, 4, m), glass(1.0, 0.0), 1.0, 1.0);
    add(&mut d, "small", star(352.0, 166.0, 34.0, 0.3, 4, m), glass(0.8, 0.0), 0.85, 1.0);
    d
}

/// 11: three isometric sheets stacked: layers
fn layers(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("layers {}", h.name), h.top, h.bottom);
    let sheet = |dy: f32| poly(&format!("256,{} 412,{} 256,{} 100,{}", 112.0 + dy, 196.0 + dy, 280.0 + dy, 196.0 + dy), i, 34.0);
    add(&mut d, "bottom", sheet(132.0), glass(0.7, 0.3), 0.4, 1.0);
    add(&mut d, "middle", sheet(66.0), glass(0.8, 0.3), 0.65, 1.0);
    add(&mut d, "top", sheet(0.0), glass(1.0, 0.3), 0.95, 1.0);
    d
}

/// 12: a ruler and a pencil crossed
fn ruler(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("ruler {}", h.name), h.top, h.bottom);
    let mut ticks = String::new();
    for k in 0..7 {
        let x = 150.0 + k as f32 * 36.0;
        ticks += &rect(x, 226.0, 10.0, if k % 2 == 0 { 34.0 } else { 22.0 }, 4.0, h.accent);
    }
    add(&mut d, "ruler", format!("<g transform=\"rotate(45 256 256)\">{}</g>", rect(110.0, 210.0, 292.0, 92.0, 22.0, i)), glass(0.8, 0.3), 0.7, 1.0);
    add(&mut d, "ticks", format!("<g transform=\"rotate(45 256 256)\">{ticks}</g>"), glass(0.3, 0.0), if h.light { 0.0 } else { 0.9 }, 1.0);
    add(&mut d, "pencil", stroke("M380 132L172 340", i, 52.0) + &poly("150,362 186,370 142,406", i, 10.0), glass(0.9, 0.3), 0.95, 1.0);
    d
}

fn variants() -> Vec<IconDoc> {
    let designs: [fn(&Hue) -> IconDoc; 12] = [card_pencil, fan, lens, nib, bezier, shapes4, wand, frame, overlap, tile_spark, layers, ruler];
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

/// The chosen one (2026-12-21): the card with shapes and the pencil on green, as the document `memrium-icons`. One element
/// per layer, so that the dark look can recolour each.
fn chosen() -> IconDoc {
    let h = HUES.iter().find(|h| h.name == "green").unwrap();
    let mut d = doc("memrium-icons", h.top, h.bottom);
    d.name = "memrium-icons".into();
    let w = "#FFFFFF";
    add(&mut d, "card", rect(84.0, 92.0, 260.0, 250.0, 56.0, w), glass(0.8, 0.35), 0.5, 1.0);
    add(&mut d, "circle", format!("<circle cx=\"150\" cy=\"160\" r=\"30\" fill=\"{w}\"/>"), glass(0.7, 0.0), 0.95, 1.0);
    add(&mut d, "triangle", poly("250,126 290,196 210,196", w, 14.0), glass(0.7, 0.0), 0.95, 1.0);
    add(&mut d, "star", star(160.0, 262.0, 40.0, 0.45, 5, w), glass(0.7, 0.0), 0.95, 1.0);
    add(&mut d, "pencil", poly("433,197 391,167 236,373 222,436 277,407", w, 30.0), glass(0.8, 0.3), 0.92, 1.0);
    darken(&mut d, &[("card", "#34C759", 0.45), ("circle", "#8CEBA2", 1.0), ("triangle", "#8CEBA2", 1.0), ("star", "#8CEBA2", 1.0), ("pencil", "#34C759", 1.0)]);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "final") {
        let d = chosen();
        if args.get(3).is_some_and(|a| a == "save") {
            match icondoc::save_generated(&d).unwrap() {
                true => println!("saved"),
                false => eprintln!("memrium-icons was edited since, not overwritten (see icons-proposed/)"),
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
