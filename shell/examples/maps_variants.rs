#![allow(dead_code)]
//! Ideas for the Maps icon (`memrium-maps`), shapes by colours, on one sheet (nothing is saved):
//! `maps_variants <out.png> [dark]`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
#[allow(unused)]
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


/// the pin's colour: red, or white where the plate is red already
fn pin_colour(h: &Hue) -> &'static str {
    if matches!(h.name, "red" | "pink" | "orange") { "#FFFFFF" } else { "#FF3B30" }
}

/// a map pin with its round head at (cx, cy), radius r
fn pin(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    let ty = cy + 2.3 * r;
    format!(
        "<path d=\"M{cx} {ty}C{} {} {} {} {} {cy}A{r} {r} 0 0 1 {} {cy}C{} {} {} {} {cx} {ty}Z\" fill=\"{fill}\"/>",
        cx - 0.45 * r, cy + 1.45 * r, cx - r, cy + 0.85 * r, cx - r, cx + r, cx + r, cy + 0.85 * r, cx + 0.45 * r, cy + 1.45 * r
    )
}

fn pin_layers(d: &mut IconDoc, h: &Hue, cx: f32, cy: f32, r: f32) {
    let c = pin_colour(h);
    add(d, "pin", pin(cx, cy, r, c), glass(0.9, 0.0), 1.0, 1.0);
    let hole = if c == "#FFFFFF" { h.accent } else { "#FFFFFF" };
    add(d, "pin hole", format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{}\" fill=\"{hole}\"/>", r * 0.4), glass(0.3, 0.0), 1.0, 1.0);
}

/// 1: a globe with a pin (as now)
fn globe(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("globe {}", h.name), h.top, h.bottom);
    add(&mut d, "globe", format!("<circle cx=\"236\" cy=\"276\" r=\"150\" fill=\"{i}\"/>"), glass(0.9, 0.4), 0.55, 1.0);
    add(&mut d, "lines", stroke("M86 276H386M236 126C176 186 176 366 236 426C296 366 296 186 236 126M108 200H364M108 352H364", i, 12.0), glass(0.6, 0.0), 0.85, 1.0);
    pin_layers(&mut d, h, 352.0, 150.0, 58.0);
    d
}

/// 2: a folded paper map with a pin
fn folded(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("folded {}", h.name), h.top, h.bottom);
    add(&mut d, "left", poly("92,150 184,112 184,392 92,430", i, 20.0), glass(0.8, 0.3), 0.75, 1.0);
    add(&mut d, "middle", poly("184,112 328,150 328,430 184,392", i, 20.0), glass(0.8, 0.3), 0.5, 1.0);
    add(&mut d, "right", poly("328,150 420,112 420,392 328,430", i, 20.0), glass(0.8, 0.3), 0.75, 1.0);
    pin_layers(&mut d, h, 256.0, 196.0, 56.0);
    d
}

/// 3: a big pin alone
fn big_pin(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("pin {}", h.name), h.top, h.bottom);
    add(&mut d, "shadow", format!("<ellipse cx=\"256\" cy=\"418\" rx=\"86\" ry=\"24\" fill=\"{i}\"/>"), glass(0.4, 0.0), 0.35, 1.0);
    add(&mut d, "pin", pin(256.0, 188.0, 98.0, i), glass(1.0, 0.35), 0.95, 1.0);
    add(&mut d, "hole", format!("<circle cx=\"256\" cy=\"188\" r=\"38\" fill=\"{}\"/>", if h.light { "#FFFFFF" } else { h.accent }), glass(0.3, 0.0), 1.0, 1.0);
    d
}

/// 4: a compass rose
fn rose(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("rose {}", h.name), h.top, h.bottom);
    add(&mut d, "ring", format!("<circle cx=\"256\" cy=\"256\" r=\"168\" fill=\"none\" stroke=\"{i}\" stroke-width=\"22\"/>"), glass(0.8, 0.3), 0.6, 1.0);
    add(&mut d, "small", format!("<g transform=\"rotate(45 256 256)\">{}</g>", star(256.0, 256.0, 120.0, 0.22, 4, i)), glass(0.6, 0.2), 0.55, 1.0);
    add(&mut d, "rose", star(256.0, 256.0, 190.0, 0.2, 4, i), glass(1.0, 0.3), 0.95, 1.0);
    add(&mut d, "north", poly("256,72 290,236 222,236", pin_colour(h), 8.0), glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// 5: a route of dots from a start to a pin
fn route(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("route {}", h.name), h.top, h.bottom);
    add(&mut d, "path", "<path d=\"M130 400C250 400 140 250 260 250S330 180 330 160\" fill=\"none\" stroke=\"X\" stroke-width=\"22\" stroke-linecap=\"round\" stroke-dasharray=\"2 40\"/>".replace("X", i), glass(0.6, 0.0), 0.9, 1.0);
    add(&mut d, "start", format!("<circle cx=\"130\" cy=\"400\" r=\"34\" fill=\"{i}\"/>"), glass(0.9, 0.2), 0.95, 1.0);
    pin_layers(&mut d, h, 336.0, 128.0, 60.0);
    d
}

/// 6: the navigation arrow
fn arrow(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("arrow {}", h.name), h.top, h.bottom);
    add(&mut d, "arrow", format!("<g transform=\"rotate(45 256 256)\">{}</g>", poly("256,84 392,404 256,336 120,404", i, 34.0)), glass(1.0, 0.35), 0.95, 1.0);
    d
}

/// 7: a map tile with streets and a pin
fn streets(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("streets {}", h.name), h.top, h.bottom);
    add(&mut d, "tile", rect(84.0, 84.0, 344.0, 344.0, 74.0, i), glass(0.8, 0.35), if h.light { 0.25 } else { 0.4 }, 1.0);
    add(&mut d, "roads", stroke("M84 300C200 280 300 330 428 250M200 84C220 200 180 320 220 428", i, 26.0), glass(0.7, 0.0), 0.95, 1.0);
    pin_layers(&mut d, h, 318.0, 156.0, 54.0);
    d
}

/// 8: isometric blocks: the 3D city
fn blocks(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("blocks {}", h.name), h.top, h.bottom);
    // a box at (x, y) on the ground, width w, height t: its three faces
    let cube = |x: f32, y: f32, w: f32, t: f32| -> [String; 3] {
        let (dx, dy) = (w, w * 0.58);
        [
            poly(&format!("{x},{} {},{} {x},{} {},{}", y - t, x + dx, y - dy - t, y - 2.0 * dy - t, x - dx, y - dy - t), i, 8.0),
            poly(&format!("{},{} {x},{} {x},{y} {},{}", x - dx, y - dy - t, y - t, x - dx, y - dy), i, 8.0),
            poly(&format!("{x},{} {},{} {},{} {x},{y}", y - t, x + dx, y - dy - t, x + dx, y - dy), i, 8.0),
        ]
    };
    let a = cube(190.0, 420.0, 90.0, 190.0);
    let b = cube(330.0, 400.0, 80.0, 110.0);
    for (k, ops) in [(0usize, 0.95f32), (1, 0.55), (2, 0.75)] {
        add(&mut d, &format!("tall {k}"), a[k].clone(), glass(0.8, 0.2), ops, 1.0);
    }
    for (k, ops) in [(0usize, 0.95f32), (1, 0.55), (2, 0.75)] {
        add(&mut d, &format!("low {k}"), b[k].clone(), glass(0.8, 0.2), ops, 1.0);
    }
    d
}

/// 9: contour lines of a hill and a pin on top
fn contours(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("contours {}", h.name), h.top, h.bottom);
    add(&mut d, "outer", stroke("M90 300C80 170 200 90 300 110S440 230 410 330 230 440 150 400 96 340 90 300Z", i, 18.0), glass(0.6, 0.0), 0.5, 1.0);
    add(&mut d, "middle", stroke("M150 290C150 200 230 160 300 175S380 250 360 310 240 370 190 345 152 320 150 290Z", i, 18.0), glass(0.6, 0.0), 0.75, 1.0);
    add(&mut d, "inner", stroke("M212 280C214 240 250 222 285 232S322 275 305 296 236 312 212 280Z", i, 18.0), glass(0.6, 0.0), 0.95, 1.0);
    pin_layers(&mut d, h, 262.0, 160.0, 48.0);
    d
}

/// 10: two roads crossing, with lane marks
fn crossing(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("crossing {}", h.name), h.top, h.bottom);
    add(&mut d, "roads", stroke("M60 330L452 182M196 60L316 452", i, 86.0), glass(0.8, 0.3), 0.6, 1.0);
    add(&mut d, "marks", "<path d=\"M60 330L452 182M196 60L316 452\" fill=\"none\" stroke=\"X\" stroke-width=\"10\" stroke-dasharray=\"26 22\" stroke-linecap=\"round\"/>".replace("X", if h.light { "#FFFFFF" } else { h.accent }), glass(0.2, 0.0), 1.0, 1.0);
    pin_layers(&mut d, h, 256.0, 190.0, 52.0);
    d
}

/// 11: "you are here": a blue dot with its circle of doubt, on a tile
fn here(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("here {}", h.name), h.top, h.bottom);
    add(&mut d, "doubt", format!("<circle cx=\"256\" cy=\"256\" r=\"170\" fill=\"{i}\"/>"), glass(0.8, 0.4), 0.3, 1.0);
    add(&mut d, "rim", format!("<circle cx=\"256\" cy=\"256\" r=\"82\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.0), 1.0, 1.0);
    let dot = if matches!(h.name, "blue" | "sky" | "indigo") { "#FF3B30" } else { "#0A84FF" };
    add(&mut d, "dot", format!("<circle cx=\"256\" cy=\"256\" r=\"58\" fill=\"{dot}\"/>"), glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// 12: a compass needle in a ring
fn needle(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("needle {}", h.name), h.top, h.bottom);
    add(&mut d, "ring", format!("<circle cx=\"256\" cy=\"256\" r=\"178\" fill=\"{i}\"/>"), glass(0.9, 0.4), 0.4, 1.0);
    add(&mut d, "south", format!("<g transform=\"rotate(35 256 256)\">{}</g>", poly("216,256 296,256 256,410", i, 18.0)), glass(0.9, 0.2), 0.95, 1.0);
    add(&mut d, "north", format!("<g transform=\"rotate(35 256 256)\">{}</g>", poly("216,256 296,256 256,102", pin_colour(h), 18.0)), glass(0.9, 0.0), 1.0, 1.0);
    add(&mut d, "hub", format!("<circle cx=\"256\" cy=\"256\" r=\"18\" fill=\"{}\"/>", if h.light { "#22252C" } else { "#FFFFFF" }), glass(0.6, 0.0), 1.0, 1.0);
    d
}

/// A part of a drawing: a layer's name, its shapes, its glass and opacity.
type Part = (String, String, Glass, f32);

fn part(name: &str, body: String, g: Glass, op: f32) -> Part {
    (name.into(), body, g, op)
}

/// Puts parts in, moved and scaled by an SVG `transform`.
fn put(d: &mut IconDoc, parts: Vec<Part>, transform: &str) {
    for (n, body, g, op) in parts {
        add(d, &n, format!("<g transform=\"{transform}\">{body}</g>"), g, op, 1.0);
    }
}

fn p_folded(h: &Hue) -> Vec<Part> {
    let i = ink(h);
    vec![
        part("left", poly("92,150 184,112 184,392 92,430", i, 20.0), glass(0.8, 0.3), 0.75),
        part("middle", poly("184,112 328,150 328,430 184,392", i, 20.0), glass(0.8, 0.3), 0.5),
        part("right", poly("328,150 420,112 420,392 328,430", i, 20.0), glass(0.8, 0.3), 0.75),
    ]
}

fn p_pin(h: &Hue, cx: f32, cy: f32, r: f32) -> Vec<Part> {
    let c = pin_colour(h);
    let hole = if c == "#FFFFFF" { h.accent } else { "#FFFFFF" };
    vec![part("pin", pin(cx, cy, r, c), glass(0.9, 0.0), 1.0), part("pin hole", format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{}\" fill=\"{hole}\"/>", r * 0.4), glass(0.3, 0.0), 1.0)]
}

/// the dotted way, drawn in `colour` (on a white map: the accent)
fn p_dots(d: &str, colour: &str, w: f32) -> Part {
    part("dots", format!("<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{w}\" stroke-linecap=\"round\" stroke-dasharray=\"2 {}\"/>", w * 1.8), glass(0.5, 0.0), 1.0)
}

fn p_arrow(fill: &str) -> Vec<Part> {
    vec![part("arrow", format!("<g transform=\"rotate(45 256 256)\">{}</g>", poly("256,84 392,404 256,336 120,404", fill, 34.0)), glass(1.0, 0.2), 1.0)]
}

fn p_streets(h: &Hue) -> Vec<Part> {
    let i = ink(h);
    vec![
        part("tile", rect(84.0, 84.0, 344.0, 344.0, 74.0, i), glass(0.8, 0.35), if h.light { 0.25 } else { 0.4 }),
        part("roads", stroke("M84 300C200 280 300 330 428 250M200 84C220 200 180 320 220 428", i, 26.0), glass(0.7, 0.0), 0.95),
    ]
}

fn p_blocks(h: &Hue, fill: &str) -> Vec<Part> {
    let _ = h;
    let cube = |x: f32, y: f32, w: f32, t: f32| -> [String; 3] {
        let (dx, dy) = (w, w * 0.58);
        [
            poly(&format!("{x},{} {},{} {x},{} {},{}", y - t, x + dx, y - dy - t, y - 2.0 * dy - t, x - dx, y - dy - t), fill, 8.0),
            poly(&format!("{},{} {x},{} {x},{y} {},{}", x - dx, y - dy - t, y - t, x - dx, y - dy), fill, 8.0),
            poly(&format!("{x},{} {},{} {},{} {x},{y}", y - t, x + dx, y - dy - t, x + dx, y - dy), fill, 8.0),
        ]
    };
    let (a, b) = (cube(190.0, 420.0, 90.0, 190.0), cube(330.0, 400.0, 80.0, 110.0));
    let mut out = Vec::new();
    for (k, op) in [(0usize, 0.95f32), (1, 0.55), (2, 0.75)] {
        out.push(part(&format!("tall {k}"), a[k].clone(), glass(0.8, 0.1), op));
    }
    for (k, op) in [(0usize, 0.95f32), (1, 0.55), (2, 0.75)] {
        out.push(part(&format!("low {k}"), b[k].clone(), glass(0.8, 0.1), op));
    }
    out
}

fn p_needle(h: &Hue) -> Vec<Part> {
    let i = ink(h);
    vec![
        part("ring", format!("<circle cx=\"256\" cy=\"256\" r=\"178\" fill=\"{i}\"/>"), glass(0.9, 0.4), 0.45),
        part("south", format!("<g transform=\"rotate(35 256 256)\">{}</g>", poly("216,256 296,256 256,410", i, 18.0)), glass(0.9, 0.2), 0.95),
        part("north", format!("<g transform=\"rotate(35 256 256)\">{}</g>", poly("216,256 296,256 256,102", pin_colour(h), 18.0)), glass(0.9, 0.0), 1.0),
    ]
}

fn p_here(h: &Hue) -> Vec<Part> {
    let dot = if matches!(h.name, "blue" | "sky" | "indigo") { "#FF3B30" } else { "#0A84FF" };
    vec![
        part("doubt", format!("<circle cx=\"256\" cy=\"256\" r=\"150\" fill=\"{dot}\"/>"), glass(0.6, 0.3), 0.25),
        part("rim", "<circle cx=\"256\" cy=\"256\" r=\"70\" fill=\"#FFFFFF\"/>".into(), glass(0.9, 0.0), 1.0),
        part("dot", format!("<circle cx=\"256\" cy=\"256\" r=\"50\" fill=\"{dot}\"/>"), glass(0.8, 0.0), 1.0),
    ]
}

fn way_colour(h: &Hue) -> &'static str {
    if h.light { h.accent } else { "#FFFFFF" }
}

/// 1: the folded map with a dotted route to the pin
fn h_folded_route(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("folded+route {}", h.name), h.top, h.bottom);
    put(&mut d, p_folded(h), "");
    let c = if h.light { "#FFFFFF" } else { h.accent };
    put(&mut d, vec![p_dots("M130 380C210 380 180 270 256 270S340 240 330 210", c, 18.0)], "");
    put(&mut d, p_pin(h, 330.0, 150.0, 50.0), "");
    d
}

/// 2: the folded map with the navigation arrow on it
fn h_folded_arrow(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("folded+arrow {}", h.name), h.top, h.bottom);
    put(&mut d, p_folded(h), "");
    put(&mut d, p_arrow(pin_colour(h)), "translate(256 280) scale(0.5) translate(-256 -256)");
    d
}

/// 3: the 3D blocks standing on a tile, a road passing in front
fn h_streets_blocks(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("tile+blocks {}", h.name), h.top, h.bottom);
    add(&mut d, "tile", rect(84.0, 84.0, 344.0, 344.0, 74.0, i), glass(0.8, 0.35), if h.light { 0.2 } else { 0.32 }, 1.0);
    let f = if h.light { h.accent } else { "#FFFFFF" };
    put(&mut d, p_blocks(h, f), "translate(256 236) scale(0.7) translate(-256 -256)");
    add(&mut d, "road", stroke("M110 372C200 352 300 392 402 350", way_colour(h), 22.0), glass(0.6, 0.0), 0.95, 1.0);
    d
}

/// 4: the folded map with a compass needle as a badge
fn h_folded_needle(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("folded+needle {}", h.name), h.top, h.bottom);
    put(&mut d, p_folded(h), "translate(-24 -24)");
    put(&mut d, p_needle(h), "translate(360 360) scale(0.6) translate(-256 -256)");
    d
}

/// 5: the globe with a dotted way over it to the pin
fn h_globe_route(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("globe+route {}", h.name), h.top, h.bottom);
    add(&mut d, "globe", format!("<circle cx=\"256\" cy=\"276\" r=\"156\" fill=\"{i}\"/>"), glass(0.9, 0.4), 0.5, 1.0);
    add(&mut d, "lines", stroke("M100 276H412M256 120C196 180 196 372 256 432C316 372 316 180 256 120", i, 10.0), glass(0.6, 0.0), 0.6, 1.0);
    let c = if h.light { "#FFFFFF" } else { h.accent };
    put(&mut d, vec![p_dots("M130 380C200 300 260 330 330 200", c, 16.0)], "");
    put(&mut d, p_pin(h, 344.0, 136.0, 54.0), "");
    d
}

/// 6: contour lines with a route climbing to the top
fn h_contours_route(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("contours+route {}", h.name), h.top, h.bottom);
    add(&mut d, "outer", stroke("M90 300C80 170 200 90 300 110S440 230 410 330 230 440 150 400 96 340 90 300Z", i, 16.0), glass(0.6, 0.0), 0.45, 1.0);
    add(&mut d, "middle", stroke("M150 290C150 200 230 160 300 175S380 250 360 310 240 370 190 345 152 320 150 290Z", i, 16.0), glass(0.6, 0.0), 0.65, 1.0);
    add(&mut d, "inner", stroke("M212 280C214 240 250 222 285 232S322 275 305 296 236 312 212 280Z", i, 16.0), glass(0.6, 0.0), 0.85, 1.0);
    put(&mut d, vec![p_dots("M110 430C170 390 140 330 210 320S250 290 262 262", pin_colour(h), 16.0)], "");
    put(&mut d, p_pin(h, 262.0, 150.0, 48.0), "");
    d
}

/// 7: streets with "you are here"
fn h_streets_here(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("streets+here {}", h.name), h.top, h.bottom);
    put(&mut d, p_streets(h), "");
    put(&mut d, p_here(h), "translate(205 290) scale(0.62) translate(-256 -256)");
    d
}

/// 8: two roads crossing, the navigation arrow at the crossing
fn h_crossing_arrow(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("crossing+arrow {}", h.name), h.top, h.bottom);
    add(&mut d, "roads", stroke("M60 330L452 182M196 60L316 452", i, 86.0), glass(0.8, 0.3), 0.5, 1.0);
    put(&mut d, p_arrow(pin_colour(h)), "translate(256 256) scale(0.48) translate(-256 -256)");
    d
}

/// 9: the 3D blocks with a pin above them
fn h_blocks_pin(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("blocks+pin {}", h.name), h.top, h.bottom);
    put(&mut d, p_blocks(h, ink(h)), "translate(-10 30)");
    put(&mut d, p_pin(h, 340.0, 130.0, 52.0), "");
    d
}

/// 10: the compass rose behind the pin
fn h_rose_pin(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("rose+pin {}", h.name), h.top, h.bottom);
    add(&mut d, "ring", format!("<circle cx=\"256\" cy=\"256\" r=\"168\" fill=\"none\" stroke=\"{i}\" stroke-width=\"20\"/>"), glass(0.8, 0.3), 0.5, 1.0);
    add(&mut d, "rose", star(256.0, 256.0, 190.0, 0.2, 4, i), glass(1.0, 0.3), 0.6, 1.0);
    put(&mut d, p_pin(h, 256.0, 200.0, 70.0), "");
    d
}

/// 11: a dotted route that ends in the navigation arrow
fn h_route_arrow(h: &Hue) -> IconDoc {
    let i = ink(h);
    let mut d = doc(&format!("route+arrow {}", h.name), h.top, h.bottom);
    put(&mut d, vec![p_dots("M120 410C240 410 140 260 260 260S300 220 300 210", way_colour(h), 22.0)], "");
    add(&mut d, "start", format!("<circle cx=\"120\" cy=\"410\" r=\"32\" fill=\"{i}\"/>"), glass(0.9, 0.2), 0.95, 1.0);
    put(&mut d, p_arrow(pin_colour(h)), "translate(350 160) scale(0.55) translate(-256 -256)");
    d
}

/// 12: the folded map with "you are here" on it
fn h_folded_here(h: &Hue) -> IconDoc {
    let mut d = doc(&format!("folded+here {}", h.name), h.top, h.bottom);
    put(&mut d, p_folded(h), "");
    put(&mut d, p_here(h), "translate(256 270) scale(0.72) translate(-256 -256)");
    d
}

fn hue(name: &str) -> &'static Hue {
    HUES.iter().find(|h| h.name == name).unwrap()
}

fn circle(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{fill}\"/>")
}

fn ring(cx: f32, cy: f32, r: f32, colour: &str, w: f32) -> String {
    format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{w}\"/>")
}

const W: &str = "#FFFFFF";
const RED: &str = "#FF3B30";
const BLUE: &str = "#0A84FF";

/// n1: a map with a river and a pin
fn n_river(h: &Hue) -> IconDoc {
    let mut d = doc("river", h.top, h.bottom);
    add(&mut d, "land", rect(84.0, 84.0, 344.0, 344.0, 74.0, W), glass(0.8, 0.3), 0.45, 1.0);
    add(&mut d, "river", stroke("M84 330C170 290 200 360 280 320S380 230 428 240", "#5AC8FA", 34.0), glass(0.7, 0.0), 1.0, 1.0);
    add(&mut d, "park", circle(170.0, 180.0, 46.0, "#34C759"), glass(0.6, 0.0), 0.95, 1.0);
    put(&mut d, p_pin(h, 320.0, 160.0, 50.0), "");
    d
}

/// n2: a pin sending rings (sonar)
fn n_sonar(h: &Hue) -> IconDoc {
    let mut d = doc("sonar", h.top, h.bottom);
    add(&mut d, "outer", format!("<ellipse cx=\"256\" cy=\"392\" rx=\"170\" ry=\"52\" fill=\"none\" stroke=\"{W}\" stroke-width=\"14\"/>"), glass(0.6, 0.0), 0.4, 1.0);
    add(&mut d, "inner", format!("<ellipse cx=\"256\" cy=\"392\" rx=\"100\" ry=\"30\" fill=\"none\" stroke=\"{W}\" stroke-width=\"14\"/>"), glass(0.6, 0.0), 0.7, 1.0);
    add(&mut d, "pin", pin(256.0, 170.0, 92.0, W), glass(1.0, 0.3), 0.95, 1.0);
    add(&mut d, "hole", circle(256.0, 170.0, 36.0, h.accent), glass(0.3, 0.0), 1.0, 1.0);
    d
}

/// n3: the location button: an arrow in a circle
fn n_locate(h: &Hue) -> IconDoc {
    let mut d = doc("locate", h.top, h.bottom);
    add(&mut d, "disc", circle(256.0, 256.0, 170.0, W), glass(0.9, 0.3), 0.92, 1.0);
    put(&mut d, p_arrow(h.accent), "translate(256 262) scale(0.55) translate(-256 -256)");
    d
}

/// n4: A to B: two pins and the dashed line between
fn n_ab(h: &Hue) -> IconDoc {
    let mut d = doc("a-b", h.top, h.bottom);
    put(&mut d, vec![p_dots("M150 360C250 360 260 200 362 180", W, 18.0)], "");
    add(&mut d, "a", circle(150.0, 360.0, 46.0, W), glass(0.9, 0.0), 1.0, 1.0);
    add(&mut d, "a mark", stroke("M134 378L150 338L166 378M140 366H160", h.accent, 10.0), glass(0.2, 0.0), 1.0, 1.0);
    put(&mut d, p_pin(h, 362.0, 140.0, 56.0), "");
    d
}

/// n5: a signpost
fn n_signpost(h: &Hue) -> IconDoc {
    let mut d = doc("signpost", h.top, h.bottom);
    add(&mut d, "pole", rect(240.0, 96.0, 32.0, 330.0, 14.0, W), glass(0.7, 0.0), 0.8, 1.0);
    add(&mut d, "right", poly("140,130 352,130 400,172 352,214 140,214", W, 22.0), glass(0.9, 0.3), 0.95, 1.0);
    add(&mut d, "left", poly("372,250 160,250 112,292 160,334 372,334", W, 22.0), glass(0.9, 0.3), 0.75, 1.0);
    d
}

/// n6: mountains with a pin on the peak
fn n_mountain(h: &Hue) -> IconDoc {
    let mut d = doc("mountain", h.top, h.bottom);
    add(&mut d, "back", poly("250,420 350,200 460,420", W, 24.0), glass(0.8, 0.3), 0.5, 1.0);
    add(&mut d, "front", poly("60,420 200,170 340,420", W, 24.0), glass(0.9, 0.3), 0.92, 1.0);
    add(&mut d, "snow", poly("160,240 200,170 240,240 220,226 200,246 180,226", h.tint, 12.0), glass(0.4, 0.0), 1.0, 1.0);
    put(&mut d, p_pin(h, 200.0, 82.0, 40.0), "");
    d
}

/// n7: a magnifier over a map
fn n_search(h: &Hue) -> IconDoc {
    let mut d = doc("search", h.top, h.bottom);
    put(&mut d, p_folded(h), "translate(-20 -10)");
    add(&mut d, "lens", circle(300.0, 270.0, 92.0, W), glass(1.0, 0.6), 0.6, 1.0);
    add(&mut d, "rim", ring(300.0, 270.0, 92.0, W, 22.0) + &stroke("M366 336L426 396", W, 34.0), glass(0.9, 0.0), 1.0, 1.0);
    d
}

/// n8: a heart in a pin: saved places
fn n_heart(h: &Hue) -> IconDoc {
    let mut d = doc("heart pin", h.top, h.bottom);
    add(&mut d, "pin", pin(256.0, 196.0, 120.0, W), glass(1.0, 0.3), 0.95, 1.0);
    add(&mut d, "heart", format!("<path d=\"M256 260C200 220 186 192 196 170S236 150 256 176C276 150 306 148 316 170S312 220 256 260Z\" fill=\"{}\"/>", h.accent), glass(0.6, 0.0), 1.0, 1.0);
    d
}

/// n9: a star in a pin: favourites
fn n_star_pin(h: &Hue) -> IconDoc {
    let mut d = doc("star pin", h.top, h.bottom);
    add(&mut d, "pin", pin(256.0, 196.0, 120.0, W), glass(1.0, 0.3), 0.95, 1.0);
    add(&mut d, "star", star(256.0, 200.0, 70.0, 0.45, 5, h.accent), glass(0.6, 0.0), 1.0, 1.0);
    d
}

/// n10: a bus on a route with stops
fn n_bus(h: &Hue) -> IconDoc {
    let mut d = doc("bus", h.top, h.bottom);
    add(&mut d, "line", stroke("M70 400H442", W, 16.0), glass(0.5, 0.0), 0.6, 1.0);
    add(&mut d, "stops", circle(110.0, 400.0, 22.0, W) + &circle(256.0, 400.0, 22.0, W) + &circle(402.0, 400.0, 22.0, W), glass(0.8, 0.0), 1.0, 1.0);
    add(&mut d, "body", rect(130.0, 100.0, 252.0, 240.0, 50.0, W), glass(0.9, 0.3), 0.95, 1.0);
    add(&mut d, "windows", rect(158.0, 130.0, 196.0, 92.0, 20.0, h.accent), glass(0.5, 0.0), 0.9, 1.0);
    add(&mut d, "lights", circle(180.0, 290.0, 18.0, "#FFCC00") + &circle(332.0, 290.0, 18.0, "#FFCC00"), glass(0.5, 0.0), 1.0, 1.0);
    d
}

/// n11: a turn sign: the road sign of navigation
fn n_turn(h: &Hue) -> IconDoc {
    let mut d = doc("turn", h.top, h.bottom);
    add(&mut d, "sign", format!("<g transform=\"rotate(45 256 256)\">{}</g>", rect(126.0, 126.0, 260.0, 260.0, 46.0, W)), glass(0.9, 0.2), 0.95, 1.0);
    add(&mut d, "arrow", stroke("M210 360V270Q210 230 250 230H320", h.accent, 34.0) + &poly("306,196 352,230 306,264", h.accent, 18.0), glass(0.4, 0.0), 1.0, 1.0);
    d
}

/// n12: hexagon tiles with a pin
fn n_hex(h: &Hue) -> IconDoc {
    let mut d = doc("hex", h.top, h.bottom);
    let hex = |cx: f32, cy: f32, r: f32| {
        let pts: Vec<String> = (0..6).map(|k| { let a = std::f32::consts::PI / 3.0 * k as f32 + std::f32::consts::PI / 6.0; format!("{:.0},{:.0}", cx + r * a.cos(), cy + r * a.sin()) }).collect();
        poly(&pts.join(" "), W, 18.0)
    };
    add(&mut d, "a", hex(180.0, 200.0, 82.0) + &hex(332.0, 200.0, 82.0), glass(0.8, 0.3), 0.55, 1.0);
    add(&mut d, "b", hex(256.0, 334.0, 82.0), glass(0.8, 0.3), 0.85, 1.0);
    put(&mut d, p_pin(h, 256.0, 290.0, 40.0), "");
    d
}

/// n13: a perspective road with its centre line
fn n_road(h: &Hue) -> IconDoc {
    let mut d = doc("road", h.top, h.bottom);
    add(&mut d, "road", poly("222,100 290,100 440,440 72,440", W, 20.0), glass(0.8, 0.3), 0.6, 1.0);
    add(&mut d, "line", poly("250,120 262,120 266,170 246,170", W, 4.0) + &poly("244,210 268,210 274,280 238,280", W, 4.0) + &poly("234,330 278,330 286,430 226,430", W, 4.0), glass(0.8, 0.0), 1.0, 1.0);
    put(&mut d, p_arrow(h.accent), "translate(256 320) scale(0.34) translate(-256 -256)");
    d
}

/// n14: a squircle pin, the Memrium shape
fn n_squircle_pin(h: &Hue) -> IconDoc {
    let mut d = doc("squircle pin", h.top, h.bottom);
    add(&mut d, "pin", rect(136.0, 86.0, 240.0, 240.0, 80.0, W) + &poly("206,300 306,300 256,420", W, 30.0), glass(1.0, 0.3), 0.95, 1.0);
    add(&mut d, "dot", circle(256.0, 206.0, 46.0, h.accent), glass(0.5, 0.0), 1.0, 1.0);
    d
}

/// n15: "you are here" with the beam of the heading
fn n_heading(h: &Hue) -> IconDoc {
    let mut d = doc("heading", h.top, h.bottom);
    add(&mut d, "beam", format!("<path d=\"M256 280L150 90A200 200 0 0 1 362 90Z\" fill=\"{W}\"/>"), glass(0.6, 0.5), 0.5, 1.0);
    add(&mut d, "rim", circle(256.0, 290.0, 86.0, W), glass(0.9, 0.0), 1.0, 1.0);
    add(&mut d, "dot", circle(256.0, 290.0, 62.0, BLUE), glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// n16: an island in the water with a pin
fn n_island(h: &Hue) -> IconDoc {
    let mut d = doc("island", h.top, h.bottom);
    add(&mut d, "waves", stroke("M80 140q30-20 60 0t60 0M320 400q30-20 60 0t60 0M90 420q30-20 60 0", W, 14.0), glass(0.5, 0.0), 0.6, 1.0);
    add(&mut d, "land", "<path d=\"M120 300C110 220 190 170 270 190S420 220 400 300 300 380 220 370 126 340 120 300Z\" fill=\"#F7E3A8\"/>".into(), glass(0.8, 0.0), 1.0, 1.0);
    add(&mut d, "green", "<path d=\"M160 290C160 240 220 220 270 230S370 250 360 290 290 340 230 335 160 320 160 290Z\" fill=\"#34C759\"/>".into(), glass(0.6, 0.0), 1.0, 1.0);
    put(&mut d, p_pin(h, 280.0, 180.0, 46.0), "");
    d
}

/// n17: a skyline with a pin above
fn n_skyline(h: &Hue) -> IconDoc {
    let mut d = doc("skyline", h.top, h.bottom);
    add(&mut d, "back", rect(110.0, 250.0, 70.0, 180.0, 10.0, W) + &rect(330.0, 220.0, 80.0, 210.0, 10.0, W), glass(0.7, 0.3), 0.5, 1.0);
    add(&mut d, "front", rect(180.0, 180.0, 80.0, 250.0, 10.0, W) + &rect(260.0, 290.0, 70.0, 140.0, 10.0, W), glass(0.9, 0.3), 0.9, 1.0);
    put(&mut d, p_pin(h, 220.0, 92.0, 44.0), "");
    d
}

/// n18: a target over a map
fn n_target(h: &Hue) -> IconDoc {
    let mut d = doc("target", h.top, h.bottom);
    put(&mut d, p_streets(h), "");
    add(&mut d, "ring", ring(256.0, 256.0, 110.0, RED, 22.0) + &stroke("M256 120V180M256 332V392M120 256H180M332 256H392", RED, 18.0), glass(0.6, 0.0), 1.0, 1.0);
    add(&mut d, "centre", circle(256.0, 256.0, 22.0, RED), glass(0.5, 0.0), 1.0, 1.0);
    d
}

/// n19: a wireframe globe, tilted
fn n_wire(h: &Hue) -> IconDoc {
    let mut d = doc("wire", h.top, h.bottom);
    add(&mut d, "sphere", circle(256.0, 256.0, 172.0, W), glass(1.0, 0.5), 0.35, 1.0);
    add(&mut d, "wires", format!("<g transform=\"rotate(-20 256 256)\" fill=\"none\" stroke=\"{W}\" stroke-width=\"12\"><ellipse cx=\"256\" cy=\"256\" rx=\"172\" ry=\"60\"/><ellipse cx=\"256\" cy=\"256\" rx=\"70\" ry=\"172\"/><line x1=\"256\" y1=\"84\" x2=\"256\" y2=\"428\"/><ellipse cx=\"256\" cy=\"170\" rx=\"140\" ry=\"40\"/><ellipse cx=\"256\" cy=\"342\" rx=\"140\" ry=\"40\"/></g>"), glass(0.7, 0.0), 0.95, 1.0);
    d
}

/// n20: a route with three stops on a line, as a transit map
fn n_transit(h: &Hue) -> IconDoc {
    let mut d = doc("transit", h.top, h.bottom);
    add(&mut d, "line a", stroke("M90 160H260Q300 160 300 200V420", W, 34.0), glass(0.8, 0.0), 0.95, 1.0);
    add(&mut d, "line b", stroke("M90 330H220Q256 330 290 300L430 160", h.tint, 34.0), glass(0.8, 0.0), 0.95, 1.0);
    add(&mut d, "stops", circle(90.0, 160.0, 28.0, W) + &circle(300.0, 420.0, 28.0, W) + &circle(430.0, 160.0, 28.0, W) + &circle(90.0, 330.0, 28.0, W), glass(0.8, 0.0), 1.0, 1.0);
    add(&mut d, "change", circle(296.0, 300.0, 34.0, W) + &ring(296.0, 300.0, 34.0, "#22252C", 10.0), glass(0.8, 0.0), 1.0, 1.0);
    d
}

/// n21: a big pin made of a 3D cone and a sphere
fn n_pin3d(h: &Hue) -> IconDoc {
    let mut d = doc("pin 3d", h.top, h.bottom);
    add(&mut d, "shadow", format!("<ellipse cx=\"256\" cy=\"418\" rx=\"110\" ry=\"30\" fill=\"#000000\"/>"), glass(0.0, 0.0), 0.18, 1.0);
    add(&mut d, "needle", poly("246,250 266,250 258,418 254,418", "#D9DDE5", 8.0), glass(0.8, 0.0), 1.0, 1.0);
    add(&mut d, "head", "<defs><radialGradient id=\"g\" cx=\"0.35\" cy=\"0.3\" r=\"0.8\"><stop offset=\"0\" stop-color=\"#FF8A80\"/><stop offset=\"0.5\" stop-color=\"#FF3B30\"/><stop offset=\"1\" stop-color=\"#A3150D\"/></radialGradient></defs><circle cx=\"256\" cy=\"190\" r=\"100\" fill=\"url(#g)\"/>".into(), glass(0.9, 0.0), 1.0, 1.0);
    d
}

/// n22: a map split in two: flat map left, globe right
fn n_split(h: &Hue) -> IconDoc {
    let mut d = doc("split", h.top, h.bottom);
    add(&mut d, "map", rect(80.0, 120.0, 176.0, 272.0, 40.0, W), glass(0.8, 0.3), 0.6, 1.0);
    add(&mut d, "globe", format!("<path d=\"M256 120A136 136 0 0 1 256 392Z\" fill=\"{W}\"/>"), glass(0.9, 0.4), 0.9, 1.0);
    add(&mut d, "lines", stroke("M110 190H230M110 256H230M110 322H230M256 120C306 180 306 332 256 392", h.accent, 10.0), glass(0.3, 0.0), 0.9, 1.0);
    d
}

fn variants_more() -> Vec<IconDoc> {
    let list: Vec<(fn(&Hue) -> IconDoc, &str)> = vec![
        (globe, "blue"), (folded, "teal"), (big_pin, "red"), (rose, "graphite"), (route, "indigo"), (arrow, "blue"), (streets, "green"), (blocks, "sky"),
        (contours, "green"), (crossing, "graphite"), (here, "white"), (needle, "white"),
        (h_folded_route, "blue"), (h_folded_arrow, "white"), (h_folded_needle, "teal"), (h_globe_route, "purple"), (h_contours_route, "orange"), (h_crossing_arrow, "indigo"), (h_blocks_pin, "sky"), (h_rose_pin, "graphite"),
        (h_route_arrow, "blue"), (h_folded_here, "yellow"), (h_streets_here, "white"), (h_streets_blocks, "purple"),
        (n_river, "green"), (n_sonar, "blue"), (n_locate, "sky"), (n_ab, "indigo"), (n_signpost, "green"), (n_mountain, "teal"), (n_search, "orange"), (n_heart, "pink"),
        (n_star_pin, "yellow"), (n_bus, "red"), (n_turn, "blue"), (n_hex, "purple"), (n_road, "graphite"), (n_squircle_pin, "teal"), (n_heading, "graphite"), (n_island, "sky"),
        (n_skyline, "indigo"), (n_target, "white"), (n_wire, "blue"), (n_transit, "graphite"), (n_pin3d, "white"), (n_split, "teal"), (n_river, "white"), (n_squircle_pin, "red"),
    ];
    list.into_iter().map(|(f, h)| f(hue(h))).collect()
}

fn variants() -> Vec<IconDoc> {
    let designs: [fn(&Hue) -> IconDoc; 12] = [h_folded_route, h_folded_arrow, h_streets_blocks, h_folded_needle, h_globe_route, h_contours_route, h_streets_here, h_crossing_arrow, h_blocks_pin, h_rose_pin, h_route_arrow, h_folded_here];
    designs.iter().flat_map(|f| HUES.iter().map(f)).collect()
}

/// One arm of a signpost: its top edge, which way it points, its colour and tilt (degrees).
struct Arm {
    y: f32,
    right: bool,
    fill: &'static str,
    tilt: f32,
    op: f32,
}

fn arm(y: f32, right: bool, fill: &'static str) -> Arm {
    Arm { y, right, fill, tilt: 0.0, op: 0.95 }
}

/// A signpost variant.
struct Post {
    hue: &'static str,
    arms: Vec<Arm>,
    pole: &'static str,
    pin: bool,
    ground: Option<&'static str>,
    lines: bool,
    solid: bool,
    scale: f32,
}

fn post(hue: &'static str, arms: Vec<Arm>) -> Post {
    Post { hue, arms, pole: W, pin: false, ground: None, lines: false, solid: false, scale: 1.0 }
}

fn arm_svg(a: &Arm, h: f32) -> String {
    let (y0, y1, m) = (a.y, a.y + h, a.y + h / 2.0);
    let pts = if a.right {
        format!("140,{y0} 352,{y0} 400,{m} 352,{y1} 140,{y1}")
    } else {
        format!("372,{y0} 160,{y0} 112,{m} 160,{y1} 372,{y1}")
    };
    format!("<g transform=\"rotate({} 256 {m})\">{}</g>", a.tilt, poly(&pts, a.fill, 22.0))
}

fn signpost(p: &Post) -> IconDoc {
    let h = hue(p.hue);
    let mut d = doc(&format!("signpost {}", p.hue), h.top, h.bottom);
    let tr = format!("translate(256 256) scale({}) translate(-256 -256)", p.scale);
    let g = |spec: f32, tr_: f32| if p.solid { glass(spec, 0.0) } else { glass(spec, tr_) };
    if let Some(c) = p.ground {
        put(&mut d, vec![part("ground", format!("<ellipse cx=\"256\" cy=\"430\" rx=\"150\" ry=\"34\" fill=\"{c}\"/>"), glass(0.7, 0.0), 0.95)], &tr);
    }
    let top = if p.pin { 150.0 } else { 96.0 };
    let _ = top;
    put(&mut d, vec![part("pole", rect(240.0, top, 32.0, 426.0 - top, 14.0, p.pole), g(0.7, 0.0), 0.85)], &tr);
    let ah = if p.arms.len() > 2 { 70.0 } else { 84.0 };
    let accent = if h.light { "#22252C" } else { h.accent };
    for (k, a) in p.arms.iter().enumerate() {
        put(&mut d, vec![part(&format!("arm {k}"), arm_svg(a, ah), g(0.9, 0.3), a.op)], &tr);
        if p.lines {
            let (x0, x1) = if a.right { (172.0, 300.0) } else { (212.0, 340.0) };
            let ink_ = if a.fill == W { accent } else { W };
            let m = a.y + ah / 2.0;
            let body = stroke(&format!("M{x0} {}H{x1}M{x0} {}H{}", m - 12.0, m + 12.0, x1 - 50.0), ink_, 11.0);
            put(&mut d, vec![part(&format!("text {k}"), format!("<g transform=\"rotate({} 256 {m})\">{body}</g>", a.tilt), glass(0.2, 0.0), 0.9)], &tr);
        }
    }
    if p.pin {
        put(&mut d, p_pin(h, 256.0, 72.0, 38.0), &tr);
    }
    d
}

fn signposts() -> Vec<IconDoc> {
    let (g, b, o, y, r) = ("#34C759", "#0A84FF", "#FF9500", "#FFCC00", "#FF3B30");
    let tilt = |mut a: Arm, t: f32| {
        a.tilt = t;
        a
    };
    let faint = |mut a: Arm| {
        a.op = 0.7;
        a
    };
    let mut v: Vec<Post> = Vec::new();
    // 1 as chosen
    v.push(post("green", vec![arm(130.0, true, W), faint(arm(250.0, false, W))]));
    // 2 three arms
    v.push(post("green", vec![arm(110.0, true, W), faint(arm(200.0, false, W)), arm(290.0, true, W)]));
    // 3 pin on the pole
    v.push(Post { pin: true, ..post("green", vec![arm(170.0, true, W), faint(arm(280.0, false, W))]) });
    // 4 writing on the arms
    v.push(Post { lines: true, ..post("green", vec![arm(130.0, true, W), faint(arm(250.0, false, W))]) });
    // 5 tilted arms
    v.push(post("green", vec![tilt(arm(130.0, true, W), -6.0), tilt(faint(arm(250.0, false, W)), 5.0)]));
    // 6 on grass
    v.push(Post { ground: Some("#1F8E3D"), ..post("green", vec![arm(120.0, true, W), faint(arm(236.0, false, W))]) });
    // 7 solid white
    v.push(Post { solid: true, ..post("green", vec![arm(130.0, true, W), faint(arm(250.0, false, W))]) });
    // 8 bigger
    v.push(Post { scale: 1.14, ..post("green", vec![arm(136.0, true, W), faint(arm(250.0, false, W))]) });
    // 9 green signs on white
    v.push(Post { pole: "#C7CCD4", ..post("white", vec![arm(130.0, true, g), faint(arm(250.0, false, g))]) });
    // 10 road sign colours on white
    v.push(Post { pole: "#C7CCD4", lines: true, ..post("white", vec![arm(110.0, true, g), arm(200.0, false, b), arm(290.0, true, o)]) });
    // 11 road sign colours on graphite
    v.push(post("graphite", vec![arm(110.0, true, g), arm(200.0, false, b), arm(290.0, true, o)]));
    // 12 graphite, white, red pin
    v.push(Post { pin: true, ..post("graphite", vec![arm(170.0, true, W), faint(arm(280.0, false, W))]) });
    // 13 blue, writing
    v.push(Post { lines: true, ..post("blue", vec![arm(130.0, true, W), faint(arm(250.0, false, W))]) });
    // 14 blue, yellow arms
    v.push(post("blue", vec![arm(130.0, true, y), faint(arm(250.0, false, y))]));
    // 15 teal, three tilted
    v.push(post("teal", vec![tilt(arm(110.0, true, W), -5.0), tilt(faint(arm(200.0, false, W)), 4.0), tilt(arm(290.0, true, W), -3.0)]));
    // 16 sky, green arms
    v.push(Post { pole: W, ..post("sky", vec![arm(130.0, true, g), arm(250.0, false, g)]) });
    // 17 orange on sand
    v.push(Post { ground: Some("#C25A00"), ..post("orange", vec![arm(120.0, true, W), faint(arm(236.0, false, W))]) });
    // 18 yellow, writing, pin
    v.push(Post { pin: true, lines: true, ..post("yellow", vec![arm(170.0, true, W), faint(arm(280.0, false, W))]) });
    // 19 indigo, tilted, writing
    v.push(Post { lines: true, ..post("indigo", vec![tilt(arm(130.0, true, W), -6.0), tilt(faint(arm(250.0, false, W)), 5.0)]) });
    // 20 purple, three arms, pin
    v.push(Post { pin: true, ..post("purple", vec![arm(160.0, true, W), faint(arm(240.0, false, W)), arm(320.0, true, W)]) });
    // 21 red, white, writing
    v.push(Post { lines: true, ..post("red", vec![arm(130.0, true, W), faint(arm(250.0, false, W))]) });
    // 22 green, one green-white and one yellow (two ways)
    v.push(post("green", vec![arm(130.0, true, W), arm(250.0, false, y)]));
    // 23 green, solid, writing, grass
    v.push(Post { solid: true, lines: true, ground: Some("#1F8E3D"), ..post("green", vec![arm(120.0, true, W), faint(arm(236.0, false, W))]) });
    // 24 white plate, red/green/blue
    v.push(Post { pole: "#C7CCD4", pin: true, ..post("white", vec![arm(170.0, true, g), arm(280.0, false, b)]) });
    let _ = r;
    v.iter().map(signpost).collect()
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

/// The chosen one (2026-12-21): the signpost on green, as the document `memrium-maps`.
fn chosen() -> IconDoc {
    let mut d = signpost(&post("green", vec![arm(130.0, true, W), Arm { op: 0.7, ..arm(250.0, false, W) }]));
    d.name = "memrium-maps".into();
    darken(&mut d, &[("pole", "#5FD37A", 0.9), ("arm 0", "#34C759", 1.0), ("arm 1", "#8CEBA2", 1.0)]);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "final") {
        let d = chosen();
        if args.get(3).is_some_and(|a| a == "save") {
            match icondoc::save_generated(&d).unwrap() {
                true => println!("saved"),
                false => eprintln!("memrium-maps was edited since, not overwritten (see icons-proposed/)"),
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
    let look = if args.get(2).is_some_and(|a| a == "dark") || args.get(3).is_some_and(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let has = |w: &str| args.iter().skip(2).any(|a| a == w);
    let more = has("more") || has("signs");
    let (n, gap, cols) = if has("signs") { (300u32, 36u32, 6u32) } else if more { (300u32, 36u32, 8u32) } else { (200u32, 26u32, 12u32) };
    let docs = if has("signs") { signposts() } else if more { variants_more() } else { variants() };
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
