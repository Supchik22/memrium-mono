#![allow(dead_code)]
//! Ideas for the Paint icon (`memrium-paint`) with a rainbow, one sheet (nothing is saved): `paint_variants <out.png> [dark]`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
#[allow(unused)]
use memrium_de::iconrender::{load_tune, Renderer};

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
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(Props { glass: g, opacity, scale, ..Props::default() }) }) });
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



type Part = (String, String, Glass, f32);

fn part(name: &str, body: String, g: Glass, op: f32) -> Part {
    (name.into(), body, g, op)
}

fn put(d: &mut IconDoc, parts: Vec<Part>, transform: &str) {
    for (n, body, g, op) in parts {
        add(d, &n, format!("<g transform=\"{transform}\">{body}</g>"), g, op, 1.0);
    }
}

fn hue(name: &str) -> &'static Hue {
    HUES.iter().find(|h| h.name == name).unwrap()
}

fn circle(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{fill}\"/>")
}

fn path(d: &str, fill: &str) -> String {
    format!("<path d=\"{d}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"6\" stroke-linejoin=\"round\"/>")
}

const W: &str = "#FFFFFF";
const BLACK: &str = "#26282E";

/// a rounded rectangle as path commands (clockwise)
fn rrect_d(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    format!(
        "M{} {y}H{}A{r} {r} 0 0 1 {} {}V{}A{r} {r} 0 0 1 {} {}H{}A{r} {r} 0 0 1 {x} {}V{}A{r} {r} 0 0 1 {} {y}Z",
        x + r, x + w - r, x + w, y + r, y + h - r, x + w - r, y + h, x + r, y + h - r, y + r, x + r
    )
}

/// the rook as ONE path (a layer's colour change in a look reaches only its first element)
fn rook_one(fill: &str) -> String {
    let d = rrect_d(150.0, 392.0, 212.0, 44.0, 18.0)
        + &rrect_d(178.0, 362.0, 156.0, 34.0, 12.0)
        + "M198 366L212 236H300L314 366Z"
        + "M178 120H218V160H238V120H274V160H294V120H334V214Q334 240 308 240H204Q178 240 178 214Z";
    path(&d, fill)
}

/// the squares of a board as ONE path
fn checks_one(x: f32, y: f32, size: f32, n: u32, fill: &str, odd: bool) -> String {
    let c = size / n as f32;
    let mut d = String::new();
    for i in 0..n {
        for j in 0..n {
            if ((i + j) % 2 == 1) == odd {
                d += &format!("M{} {}h{c}v{c}h-{c}Z", x + i as f32 * c, y + j as f32 * c);
            }
        }
    }
    format!("<path d=\"{d}\" fill=\"{fill}\"/>")
}

#[derive(Clone, Copy)]
enum P {
    Pawn,
    Rook,
    Knight,
    Bishop,
    Queen,
    King,
}

/// the base every piece stands on
fn base(fill: &str) -> String {
    rect(150.0, 392.0, 212.0, 44.0, 18.0, fill) + &rect(178.0, 362.0, 156.0, 34.0, 12.0, fill)
}

/// One piece, drawn in 512 units standing on y=436, as one SVG body.
fn piece_svg(p: P, fill: &str) -> String {
    let b = base(fill);
    match p {
        P::Pawn => b + &path("M206 366C214 320 236 290 238 250H274C276 290 298 320 306 366Z", fill) + &rect(204.0, 232.0, 104.0, 26.0, 13.0, fill) + &circle(256.0, 182.0, 56.0, fill),
        P::Rook => rook_one(fill),
        P::Knight => b + &path("M180 366C182 320 204 290 222 268C230 256 222 246 208 250L160 268C140 276 124 262 130 242L150 184C162 148 186 122 214 108L212 78L240 98C292 94 336 124 352 178C366 228 352 300 334 366Z", fill),
        P::Bishop => b + &path("M204 366C214 318 236 292 238 258H274C276 292 298 318 308 366Z", fill) + &rect(206.0, 240.0, 100.0, 24.0, 12.0, fill) + &path("M256 104C304 146 320 196 300 238H212C192 196 208 146 256 104Z", fill) + &circle(256.0, 92.0, 22.0, fill),
        P::Queen => b + &path("M200 366C212 316 232 290 236 262H276C280 290 300 316 312 366Z", fill) + &path("M190 262L170 140L216 196L238 120L256 186L274 120L296 196L342 140L322 262Z", fill) + &circle(170.0, 132.0, 18.0, fill) + &circle(238.0, 112.0, 18.0, fill) + &circle(274.0, 112.0, 18.0, fill) + &circle(342.0, 132.0, 18.0, fill),
        P::King => b + &path("M200 366C212 316 232 290 236 262H276C280 290 300 316 312 366Z", fill) + &path("M188 262C170 220 180 172 220 166C236 164 250 172 256 182C262 172 276 164 292 166C332 172 342 220 324 262Z", fill) + &rect(244.0, 70.0, 24.0, 104.0, 10.0, fill) + &rect(214.0, 100.0, 84.0, 24.0, 10.0, fill),
    }
}

/// the details cut into a piece (the knight's eye and mane line, the bishop's slit), in `colour`
fn piece_marks(p: P, colour: &str) -> Option<String> {
    match p {
        P::Knight => Some(circle(232.0, 160.0, 13.0, colour) + &format!("<path d=\"M300 120C330 160 336 240 316 320\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"10\" stroke-linecap=\"round\"/>")),
        P::Bishop => Some(format!("<path d=\"M276 150L246 196\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"14\" stroke-linecap=\"round\"/>")),
        _ => None,
    }
}

fn piece(p: P, fill: &str, marks: &str, g: Glass, op: f32) -> Vec<Part> {
    let mut v = vec![part("piece", piece_svg(p, fill), g, op)];
    if let Some(m) = piece_marks(p, marks) {
        v.push(part("marks", m, glass(0.2, 0.0), 0.9));
    }
    v
}

fn white(p: P, h: &Hue) -> Vec<Part> {
    piece(p, W, h.accent, glass(0.95, 0.3), 0.95)
}

fn dark(p: P) -> Vec<Part> {
    piece(p, BLACK, "#6A6E78", glass(0.9, 0.0), 1.0)
}

/// a size×size board of n×n squares at (x, y); `dark_sq` paints the dark squares only
fn checks(x: f32, y: f32, size: f32, n: u32, fill: &str, odd: bool) -> String {
    let c = size / n as f32;
    let mut s = String::new();
    for i in 0..n {
        for j in 0..n {
            if ((i + j) % 2 == 1) == odd {
                s += &format!("<rect x=\"{}\" y=\"{}\" width=\"{c}\" height=\"{c}\" fill=\"{fill}\"/>", x + i as f32 * c, y + j as f32 * c);
            }
        }
    }
    s
}

fn at(cx: f32, cy: f32, k: f32) -> String {
    format!("translate({cx} {cy}) scale({k}) translate(-256 -256)")
}

/// a board seen from the side: the squares in perspective (a trapezoid), `n`×`n`
fn floor(y0: f32, y1: f32, w0: f32, w1: f32, n: u32, a: &str, b: &str) -> String {
    let mut s = String::new();
    for j in 0..n {
        // rows with perspective: nearer rows taller
        let t0 = (j as f32 / n as f32).powf(1.3);
        let t1 = ((j + 1) as f32 / n as f32).powf(1.3);
        let (ya, yb) = (y0 + (y1 - y0) * t0, y0 + (y1 - y0) * t1);
        let (wa, wb) = (w0 + (w1 - w0) * t0, w0 + (w1 - w0) * t1);
        for i in 0..n {
            let fill = if (i + j) % 2 == 0 { a } else { b };
            let (xa0, xa1) = (256.0 - wa / 2.0 + wa * i as f32 / n as f32, 256.0 - wa / 2.0 + wa * (i + 1) as f32 / n as f32);
            let (xb0, xb1) = (256.0 - wb / 2.0 + wb * i as f32 / n as f32, 256.0 - wb / 2.0 + wb * (i + 1) as f32 / n as f32);
            s += &format!("<polygon points=\"{xa0},{ya} {xa1},{ya} {xb1},{yb} {xb0},{yb}\" fill=\"{fill}\"/>");
        }
    }
    s
}

/// an isometric board: (cx, cy) the centre, `r` half its width
fn iso_board(cx: f32, cy: f32, r: f32, n: u32, a: &str, b: &str) -> String {
    let mut s = String::new();
    let (ux, uy) = (r / n as f32, r * 0.5 / n as f32);
    let top = (cx, cy - r * 0.5);
    for i in 0..n {
        for j in 0..n {
            let fill = if (i + j) % 2 == 0 { a } else { b };
            let p = |a: f32, b: f32| (top.0 + (a - b) * ux, top.1 + (a + b) * uy);
            let (p0, p1, p2, p3) = (p(i as f32, j as f32), p(i as f32 + 1.0, j as f32), p(i as f32 + 1.0, j as f32 + 1.0), p(i as f32, j as f32 + 1.0));
            s += &format!("<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"0.8\"/>", p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, p3.0, p3.1);
        }
    }
    s
}

fn plate(name: &str, top: [f32; 3], bottom: [f32; 3]) -> IconDoc {
    doc(name, top, bottom)
}

fn on(h: &str, name: &str) -> (IconDoc, &'static Hue) {
    let h = hue(h);
    (doc(name, h.top, h.bottom), h)
}

/// a layer printed on the plate: no glass of its own, mixed with `blend` (Multiply darkens the plate and keeps its
/// light and shade, Screen lightens it)
fn print(d: &mut IconDoc, name: &str, body: String, blend: icondoc::Blend, opacity: f32) {
    let id = d.next_id;
    d.next_id += 1;
    let props = Props { glass: Glass { enabled: false, ..Glass::default() }, blend, opacity, ..Props::default() };
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(props) }) });
}


const RAINBOW: [&str; 7] = ["#FF3B30", "#FF9500", "#FFCC00", "#34C759", "#0A84FF", "#5856D6", "#AF52DE"];

fn g_edge(spec: f32, tr: f32, refr: f32, ext: f32, fringe: f32) -> Glass {
    Glass { enabled: true, specular: spec, blur: 0.08, refraction: refr, translucency: tr, shadow_amount: 0.45, bevel: 0.0, bevel_width: 0.45, exterior: ext, fringe, ..Glass::default() }
}

fn props(g: Glass, op: f32) -> Props {
    Props { glass: g, opacity: op, ..Props::default() }
}

fn layer(d: &mut IconDoc, name: &str, body: String, p: Props) {
    let id = d.next_id;
    d.next_id += 1;
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(p) }) });
}

/// rainbow bands of an arc round (cx, cy), from radius r0 outwards, each `w` wide
fn arc_bands(cx: f32, cy: f32, r0: f32, w: f32, n: usize) -> Vec<String> {
    (0..n)
        .map(|k| {
            let r = r0 + (n - 1 - k) as f32 * w + w / 2.0;
            format!("<path d=\"M{} {cy}A{r} {r} 0 0 1 {} {cy}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>", cx - r, cx + r, RAINBOW[k], w + 1.0)
        })
        .collect()
}

/// a linear rainbow gradient across x
fn rainbow_grad(id: &str, x1: f32, y1: f32, x2: f32, y2: f32) -> String {
    let stops: String = RAINBOW.iter().enumerate().map(|(k, c)| format!("<stop offset=\"{}\" stop-color=\"{c}\"/>", k as f32 / 6.0)).collect();
    format!("<defs><linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\">{stops}</linearGradient></defs>")
}

/// a paint brush lying from (x0,y0) bristles to (x1,y1) handle end, `w` wide at the ferrule
fn brush(d: &mut IconDoc, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, tip: &str, g: Glass) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let l = (dx * dx + dy * dy).sqrt();
    let ang = dy.atan2(dx).to_degrees();
    let t = format!("translate({x0} {y0}) rotate({ang})");
    // bristles 0..0.3 of l, ferrule 0.3..0.42, handle 0.42..1
    let b = l * 0.3;
    let bristles = format!("<g transform=\"{t}\"><path d=\"M0 0C{} {} {} {} {b} {}L{b} {}C{} {} {} {} 0 0Z\" fill=\"{tip}\"/></g>", b * 0.3, -w * 0.1, b * 0.55, -w * 0.5, -w / 2.0, w / 2.0, b * 0.55, w * 0.5, b * 0.3, w * 0.1);
    layer(d, "bristles", bristles, props(g_edge(0.6, 0.0, 0.3, 0.0, 0.0), 1.0));
    let fer = format!("<g transform=\"{t}\"><rect x=\"{b}\" y=\"{}\" width=\"{}\" height=\"{w}\" rx=\"8\" fill=\"#D9DDE5\"/></g>", -w / 2.0, l * 0.12);
    layer(d, "ferrule", fer, props(g_edge(1.0, 0.0, 0.3, 0.6, 0.0), 1.0));
    let h0 = l * 0.42;
    let handle = format!("<g transform=\"{t}\"><path d=\"M{h0} {}L{} {}A{} {} 0 0 1 {} {}L{h0} {}Z\" fill=\"#FFFFFF\"/></g>", -w * 0.42, l - w * 0.22, -w * 0.22, w * 0.22, w * 0.22, l - w * 0.22, w * 0.22, w * 0.42);
    layer(d, "handle", handle, props(g, 0.95));
}

fn designs() -> Vec<IconDoc> {
    use icondoc::Blend;
    let _ = Blend::Normal;
    let mut v = Vec::new();
    // 1 a rainbow arc of thick glass bands on white, a brush painting its end
    {
        let (mut d, _) = on("white", "rainbow arc + brush");
        for (k, b) in arc_bands(256.0, 330.0, 70.0, 26.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(g_edge(0.7, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        brush(&mut d, 400.0, 330.0, 470.0, 470.0, 46.0, "#AF52DE", g_edge(1.0, 0.3, 0.5, 0.6, 0.0));
        v.push(d);
    }
    // 2 the canvas: the whole plate a rainbow, a clear glass brush over it bending it
    {
        let mut d = plate("rainbow plate", [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
        let n = 7.0;
        let mut bands = String::new();
        for (k, c) in RAINBOW.iter().enumerate() {
            bands += &format!("<rect x=\"0\" y=\"{}\" width=\"512\" height=\"{}\" fill=\"{c}\"/>", k as f32 * 512.0 / n, 512.0 / n + 1.0);
        }
        print(&mut d, "bands", format!("<g transform=\"rotate(-20 256 256) translate(-80 -80) scale(1.32)\">{bands}</g>"), icondoc::Blend::Normal, 1.0);
        brush(&mut d, 130.0, 400.0, 420.0, 100.0, 64.0, "#FFFFFF", g_edge(1.0, 0.55, 1.0, 0.8, 0.5));
        v.push(d);
    }
    // 3 a white glass palette over a rainbow arc
    {
        let (mut d, _) = on("indigo", "palette over arc");
        for (k, b) in arc_bands(256.0, 300.0, 110.0, 22.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(g_edge(0.5, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        layer(&mut d, "palette", "<path d=\"M256 150C360 150 430 210 430 290C430 350 380 360 350 345C320 330 300 350 310 380C320 410 300 430 256 430C150 430 82 370 82 290C82 210 150 150 256 150ZM190 360A26 26 0 1 0 190 308A26 26 0 1 0 190 360Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\"/>".into(), props(g_edge(1.0, 0.45, 1.0, 0.7, 0.4), 0.9));
        v.push(d);
    }
    // 4 a rainbow brush stroke (an S swoosh) on white, with the brush at its end
    {
        let (mut d, _) = on("white", "rainbow stroke");
        let grad = rainbow_grad("rb", 90.0, 0.0, 400.0, 0.0);
        layer(&mut d, "stroke", format!("{grad}<path d=\"M90 360C150 230 230 400 300 270S380 170 400 170\" fill=\"none\" stroke=\"url(#rb)\" stroke-width=\"70\" stroke-linecap=\"round\"/>"), props(g_edge(0.9, 0.0, 0.3, 0.4, 0.0), 1.0));
        brush(&mut d, 400.0, 170.0, 470.0, 50.0, 44.0, "#AF52DE", g_edge(1.0, 0.3, 0.5, 0.5, 0.0));
        v.push(d);
    }
    // 5 a paint drop full of rainbow, glass with a fringe
    {
        let (mut d, _) = on("graphite", "rainbow drop");
        let grad = rainbow_grad("dr", 0.0, 90.0, 0.0, 440.0);
        layer(&mut d, "drop", format!("{grad}<path d=\"M256 70C256 70 380 220 380 310C380 380 324 440 256 440C188 440 132 380 132 310C132 220 256 70 256 70Z\" fill=\"url(#dr)\"/>"), props(g_edge(1.0, 0.0, 0.4, 0.8, 0.3), 1.0));
        layer(&mut d, "shine", "<path d=\"M196 300C196 250 220 210 236 186\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"18\" stroke-linecap=\"round\"/>".into(), props(Glass { enabled: false, ..Glass::default() }, 0.55));
        v.push(d);
    }
    // 6 the colour wheel: a ring of rainbow segments, a white brush across
    {
        let (mut d, _) = on("white", "wheel + brush");
        for k in 0..7 {
            let a0 = k as f32 / 7.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let a1 = (k + 1) as f32 / 7.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let (r0, r1) = (90.0, 176.0);
            let p = |r: f32, a: f32| (256.0 + r * a.cos(), 256.0 + r * a.sin());
            let (a, b, c, e) = (p(r1, a0), p(r1, a1), p(r0, a1), p(r0, a0));
            layer(&mut d, &format!("seg {k}"), format!("<path d=\"M{} {}A{r1} {r1} 0 0 1 {} {}L{} {}A{r0} {r0} 0 0 0 {} {}Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"3\"/>", a.0, a.1, b.0, b.1, c.0, c.1, e.0, e.1, RAINBOW[k], RAINBOW[k]), props(g_edge(0.6, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        brush(&mut d, 150.0, 360.0, 430.0, 80.0, 56.0, "#FFFFFF", g_edge(1.0, 0.5, 1.0, 0.8, 0.5));
        v.push(d);
    }
    // 7 the palette itself made of rainbow (the paint is the palette), on orange (the app's colour)
    {
        let (mut d, _) = on("orange", "rainbow palette");
        let grad = rainbow_grad("pl", 90.0, 160.0, 430.0, 420.0);
        layer(&mut d, "palette", format!("{grad}<path d=\"M256 120C370 120 440 190 440 280C440 345 385 355 352 340C318 324 296 346 308 378C320 410 298 432 250 432C140 432 72 365 72 280C72 190 145 120 256 120ZM176 350A28 28 0 1 0 176 294A28 28 0 1 0 176 350Z\" fill=\"url(#pl)\" fill-rule=\"evenodd\"/>"), props(g_edge(1.0, 0.0, 0.4, 0.6, 0.2), 1.0));
        layer(&mut d, "dabs", (0..4).map(|k| circle(220.0 + k as f32 * 52.0, 200.0 + if k % 2 == 0 { 0.0 } else { 14.0 }, 22.0, "#FFFFFF")).collect(), props(g_edge(0.9, 0.3, 0.4, 0.0, 0.0), 0.85));
        v.push(d);
    }
    // 8 a glass lens of a drop over rainbow stripes (refraction source), the Parakeet way
    {
        let mut d = plate("lens over stripes", [0.98, 0.98, 0.99], [0.88, 0.89, 0.92]);
        let mut st = String::new();
        for (k, c) in RAINBOW.iter().enumerate() {
            st += &format!("<rect x=\"{}\" y=\"0\" width=\"{}\" height=\"512\" fill=\"{c}\"/>", 40.0 + k as f32 * 62.0, 63.0);
        }
        print(&mut d, "stripes", format!("<clipPath id=\"q\"><rect x=\"40\" y=\"40\" width=\"432\" height=\"432\" rx=\"96\"/></clipPath><g clip-path=\"url(#q)\">{st}</g>"), icondoc::Blend::Normal, 1.0);
        layer(&mut d, "drop", "<path d=\"M256 96C256 96 372 236 372 318C372 384 320 436 256 436C192 436 140 384 140 318C140 236 256 96 256 96Z\" fill=\"#FFFFFF\"/>".into(), props(g_edge(1.0, 0.75, 1.0, 1.0, 0.6), 0.75));
        v.push(d);
    }
    // 9 a pencil drawing a rainbow arc
    {
        let (mut d, _) = on("sky", "pencil + arc");
        for (k, b) in arc_bands(236.0, 360.0, 60.0, 20.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(g_edge(0.6, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        layer(&mut d, "pencil", "<g transform=\"rotate(40 380 250)\"><path d=\"M350 90H410V360L380 410L350 360Z\" fill=\"#FFFFFF\"/></g>".into(), props(g_edge(1.0, 0.3, 0.6, 0.6, 0.0), 0.95));
        v.push(d);
    }
    // 10 a paint tube squeezing a rainbow ribbon
    {
        let (mut d, _) = on("teal", "tube");
        let grad = rainbow_grad("tb", 120.0, 0.0, 420.0, 0.0);
        layer(&mut d, "ribbon", format!("{grad}<path d=\"M190 200C260 120 320 260 400 180S430 360 360 380\" fill=\"none\" stroke=\"url(#tb)\" stroke-width=\"46\" stroke-linecap=\"round\"/>"), props(g_edge(0.9, 0.0, 0.3, 0.3, 0.0), 1.0));
        layer(&mut d, "tube", "<g transform=\"rotate(-35 180 300)\"><path d=\"M120 240H250L270 270V330L250 360H120Q100 330 120 300Q100 270 120 240Z\" fill=\"#FFFFFF\"/><rect x=\"268\" y=\"280\" width=\"40\" height=\"40\" rx=\"8\" fill=\"#FFFFFF\"/></g>".into(), props(g_edge(1.0, 0.25, 0.5, 0.5, 0.0), 0.95));
        v.push(d);
    }
    // 11 the app's own palette kept (dark, round blobs), the blobs now a full rainbow and glass, on orange
    {
        let (mut d, _) = on("orange", "classic palette rainbow");
        layer(&mut d, "palette", "<path d=\"M256 96C376 96 446 172 446 262C446 330 390 344 356 328C320 312 298 336 310 370C322 404 300 430 252 430C138 430 66 360 66 262C66 172 140 96 256 96ZM150 380A26 26 0 1 0 150 328A26 26 0 1 0 150 380Z\" fill=\"#1E2028\" fill-rule=\"evenodd\"/>".into(), props(g_edge(0.9, 0.0, 0.3, 0.6, 0.0), 1.0));
        let spots = [(140.0, 280.0), (150.0, 200.0), (210.0, 148.0), (290.0, 136.0), (362.0, 168.0), (396.0, 238.0), (250.0, 230.0)];
        for (k, (x, y)) in spots.iter().enumerate() {
            layer(&mut d, &format!("paint {k}"), circle(*x, *y, 30.0, RAINBOW[k]), props(g_edge(1.0, 0.1, 0.5, 0.5, 0.2), 1.0));
        }
        v.push(d);
    }
    // 12 a rainbow arc on the plate as a canvas (orange sky), a brush with rainbow paint
    {
        let (mut d, _) = on("blue", "sky arc + brush");
        for (k, b) in arc_bands(256.0, 420.0, 120.0, 30.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(g_edge(0.5, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        brush(&mut d, 256.0, 250.0, 360.0, 90.0, 56.0, "#FFCC00", g_edge(1.0, 0.45, 1.0, 0.8, 0.4));
        v.push(d);
    }
    v
}

fn none() -> Glass {
    Glass { enabled: false, ..Glass::default() }
}

/// a blob of `k` bumps round (cx, cy), radius r +- wob
fn blob(cx: f32, cy: f32, r: f32, wob: f32, k: f32, phase: f32) -> String {
    let n = 96;
    let mut d = String::new();
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let rr = r + wob * (k * a + phase).sin() + wob * 0.4 * (2.3 * k * a + 1.0).sin();
        d += &format!("{}{} {}", if i == 0 { "M" } else { "L" }, cx + rr * a.cos(), cy + rr * a.sin());
    }
    d + "Z"
}

fn more() -> Vec<IconDoc> {
    use std::f32::consts::{PI, TAU};
    let mut v = Vec::new();
    // 1 a glass prism splitting a white beam into a rainbow, on graphite
    {
        let (mut d, _) = on("graphite", "prism");
        for k in 0..7 {
            let (y0, y1) = (214.0 + k as f32 * 7.0, 221.0 + k as f32 * 7.0);
            let (z0, z1) = (230.0 + k as f32 * 30.0, 260.0 + k as f32 * 30.0);
            layer(&mut d, &format!("ray {k}"), format!("<path d=\"M300 {y0}L300 {y1}L470 {z1}L470 {z0}Z\" fill=\"{}\"/>", RAINBOW[k]), props(none(), 1.0));
        }
        layer(&mut d, "beam", "<path d=\"M42 300L220 232L220 246L42 318Z\" fill=\"#FFFFFF\"/>".into(), props(none(), 0.95));
        layer(&mut d, "prism", "<path d=\"M256 112L376 376H136Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"26\" stroke-linejoin=\"round\"/>".into(), props(g_edge(1.0, 0.7, 1.0, 1.0, 0.8), 0.6));
        v.push(d);
    }
    // 2 rainbow paint dripping down from the top of a white plate
    {
        let (mut d, _) = on("white", "drips");
        let lens = [250.0, 330.0, 210.0, 380.0, 270.0, 320.0, 230.0];
        for k in 0..7 {
            let x = 84.0 + k as f32 * 49.0;
            let l = lens[k];
            layer(&mut d, &format!("drip {k}"), format!("<path d=\"M{x} 110A24.5 24.5 0 0 1 {} 110V{}A24.5 24.5 0 0 1 {x} {}Z\" fill=\"{}\"/>", x + 49.0, l + 40.0, l + 40.0, RAINBOW[k]), props(g_edge(0.8, 0.0, 0.3, 0.4, 0.0), 1.0));
        }
        v.push(d);
    }
    // 3 seven brush strokes stacked, a swatch card
    {
        let (mut d, _) = on("white", "strokes");
        for k in 0..7 {
            let y = 92.0 + k as f32 * 48.0;
            let (x0, x1) = (96.0 + (k % 3) as f32 * 14.0, 420.0 - ((k * 5) % 4) as f32 * 22.0);
            layer(&mut d, &format!("stroke {k}"), format!("<path d=\"M{x0} {}Q{} {} {x1} {}Q{} {} {x1} {}L{} {}Q{} {} {x0} {}Q{} {} {x0} {}Z\" fill=\"{}\"/>", y + 6.0, (x0 + x1) / 2.0, y - 4.0, y + 2.0, x1 + 18.0, y + 20.0, y + 40.0, x1 - 30.0, y + 34.0, (x0 + x1) / 2.0, y + 44.0, y + 38.0, x0 - 16.0, y + 22.0, y + 6.0, RAINBOW[k]), props(g_edge(0.7, 0.0, 0.2, 0.3, 0.0), 1.0));
        }
        v.push(d);
    }
    // 4 seven glass dots round a ring, a colour picker
    {
        let (mut d, _) = on("white", "dot ring");
        for k in 0..7 {
            let a = k as f32 / 7.0 * TAU - PI / 2.0;
            layer(&mut d, &format!("dot {k}"), circle(256.0 + 138.0 * a.cos(), 256.0 + 138.0 * a.sin(), 56.0, RAINBOW[k]), props(g_edge(1.0, 0.1, 0.5, 0.6, 0.3), 1.0));
        }
        layer(&mut d, "middle", circle(256.0, 256.0, 54.0, "#FFFFFF"), props(g_edge(1.0, 0.6, 1.0, 0.8, 0.6), 0.75));
        v.push(d);
    }
    // 5 seven crayons fanned out
    {
        let (mut d, _) = on("white", "crayons");
        for k in 0..7 {
            let ang = -42.0 + k as f32 * 14.0;
            layer(&mut d, &format!("crayon {k}"), format!("<g transform=\"rotate({ang} 256 470)\"><path d=\"M232 440V190L244 150L256 110L268 150L280 190V440Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"8\" stroke-linejoin=\"round\"/></g>", RAINBOW[k], RAINBOW[k]), props(g_edge(0.8, 0.0, 0.3, 0.4, 0.0), 1.0));
        }
        v.push(d);
    }
    // 6 a splash of rainbow paint
    {
        let (mut d, _) = on("white", "splash");
        let grad = rainbow_grad("sp", 110.0, 110.0, 400.0, 400.0);
        let drops = format!("<path d=\"{}\"/>{}{}{}", blob(250.0, 260.0, 150.0, 22.0, 7.0, 0.4), circle(420.0, 120.0, 22.0, ""), circle(96.0, 410.0, 16.0, ""), circle(430.0, 400.0, 12.0, ""));
        layer(&mut d, "splash", format!("{grad}<g fill=\"url(#sp)\">{}</g>", drops.replace(" fill=\"\"", "")), props(g_edge(1.0, 0.0, 0.4, 0.7, 0.3), 1.0));
        v.push(d);
    }
    // 7 a canvas on the plate with a rainbow painted on it
    {
        let (mut d, _) = on("orange", "canvas");
        layer(&mut d, "canvas", rect(86.0, 96.0, 340.0, 300.0, 26.0, "#FFFFFF"), props(g_edge(1.0, 0.0, 0.3, 0.6, 0.0), 1.0));
        for (k, b) in arc_bands(256.0, 340.0, 50.0, 18.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(none(), 1.0));
        }
        layer(&mut d, "legs", "<path d=\"M150 396L120 470M362 396L392 470\" stroke=\"#FFFFFF\" stroke-width=\"22\" stroke-linecap=\"round\"/>".into(), props(g_edge(0.8, 0.0, 0.3, 0.3, 0.0), 0.9));
        v.push(d);
    }
    // 8 the plate a colour wheel (printed), a clear glass palette on it
    {
        let mut d = plate("wheel plate", [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
        let mut w = String::new();
        for k in 0..7 {
            let (a0, a1) = (k as f32 / 7.0 * TAU, (k + 1) as f32 / 7.0 * TAU + 0.01);
            w += &format!("<path d=\"M256 256L{} {}A400 400 0 0 1 {} {}Z\" fill=\"{}\"/>", 256.0 + 400.0 * a0.cos(), 256.0 + 400.0 * a0.sin(), 256.0 + 400.0 * a1.cos(), 256.0 + 400.0 * a1.sin(), RAINBOW[k]);
        }
        print(&mut d, "wheel", w, icondoc::Blend::Normal, 1.0);
        layer(&mut d, "palette", "<path d=\"M256 110C376 110 446 182 446 268C446 334 390 346 356 330C320 314 298 338 310 372C322 404 300 428 252 428C138 428 66 358 66 268C66 182 140 110 256 110ZM160 370A28 28 0 1 0 160 314A28 28 0 1 0 160 370Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\"/>".into(), props(g_edge(1.0, 0.7, 1.0, 1.0, 0.7), 0.7));
        v.push(d);
    }
    // 9 a pencil striped in the rainbow along its length
    {
        let (mut d, _) = on("white", "rainbow pencil");
        let mut st = String::new();
        for k in 0..7 {
            st += &format!("<rect x=\"{}\" y=\"150\" width=\"17\" height=\"260\" fill=\"{}\"/>", 196.0 + k as f32 * 17.2, RAINBOW[k]);
        }
        layer(&mut d, "body", format!("<g transform=\"rotate(45 256 256)\"><clipPath id=\"pc\"><rect x=\"196\" y=\"150\" width=\"120\" height=\"270\" rx=\"18\"/></clipPath><g clip-path=\"url(#pc)\">{st}</g></g>"), props(g_edge(0.9, 0.0, 0.3, 0.5, 0.0), 1.0));
        layer(&mut d, "wood", "<g transform=\"rotate(45 256 256)\"><path d=\"M196 150L256 40L316 150Z\" fill=\"#F5D7A8\" stroke=\"#F5D7A8\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>".into(), props(g_edge(0.6, 0.0, 0.2, 0.3, 0.0), 1.0));
        layer(&mut d, "tip", "<g transform=\"rotate(45 256 256)\"><path d=\"M234 80L256 40L278 80Z\" fill=\"#2A2C33\" stroke=\"#2A2C33\" stroke-width=\"8\" stroke-linejoin=\"round\"/></g>".into(), props(none(), 1.0));
        layer(&mut d, "eraser", "<g transform=\"rotate(45 256 256)\"><rect x=\"196\" y=\"410\" width=\"120\" height=\"58\" rx=\"18\" fill=\"#FFFFFF\"/></g>".into(), props(g_edge(1.0, 0.3, 0.5, 0.6, 0.0), 0.95));
        v.push(d);
    }
    // 10 a spray can and a rainbow mist
    {
        let (mut d, _) = on("indigo", "spray");
        for k in 0..7 {
            for j in 0..5 {
                let a = -1.2 + k as f32 * 0.12 + j as f32 * 0.02;
                let r = 110.0 + j as f32 * 40.0 + (k % 2) as f32 * 12.0;
                layer(&mut d, &format!("mist {k} {j}"), circle(190.0 + r * a.cos(), 300.0 + r * a.sin(), 15.0 - j as f32 * 1.6, RAINBOW[6 - k]), props(none(), 1.0 - j as f32 * 0.12));
            }
        }
        layer(&mut d, "can", "<path d=\"M110 230H230V440Q230 456 214 456H126Q110 456 110 440ZM140 190H200V230H140ZM156 160H184V190H156Z\" fill=\"#FFFFFF\"/>".into(), props(g_edge(1.0, 0.3, 0.6, 0.7, 0.2), 0.95));
        v.push(d);
    }
    // 11 a rainbow of waves across an indigo plate
    {
        let (mut d, _) = on("blue", "waves");
        for k in 0..7 {
            let y = 140.0 + k as f32 * 38.0;
            layer(&mut d, &format!("wave {k}"), format!("<path d=\"M40 {y}C120 {} 180 {} 256 {y}S392 {} 472 {y}\" fill=\"none\" stroke=\"{}\" stroke-width=\"34\" stroke-linecap=\"round\"/>", y - 70.0, y + 70.0, y - 70.0, RAINBOW[k]), props(g_edge(0.7, 0.0, 0.2, 0.3, 0.0), 1.0));
        }
        v.push(d);
    }
    // 12 one thick rainbow stroke, an arc, painted by a white brush, on graphite
    {
        let (mut d, _) = on("graphite", "arc stroke");
        let grad = rainbow_grad("as", 90.0, 0.0, 422.0, 0.0);
        layer(&mut d, "stroke", format!("{grad}<path d=\"M100 380A160 160 0 0 1 412 330\" fill=\"none\" stroke=\"url(#as)\" stroke-width=\"86\" stroke-linecap=\"round\"/>"), props(g_edge(1.0, 0.0, 0.4, 0.8, 0.2), 1.0));
        brush(&mut d, 412.0, 330.0, 470.0, 470.0, 50.0, "#AF52DE", g_edge(1.0, 0.4, 0.8, 0.8, 0.3));
        v.push(d);
    }
    // 13 a rainbow between two glass clouds
    {
        let (mut d, _) = on("sky", "clouds");
        for (k, b) in arc_bands(256.0, 350.0, 80.0, 22.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(g_edge(0.6, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        for (x, name) in [(98.0, "cloud l"), (414.0, "cloud r")] {
            layer(&mut d, name, format!("{}{}{}<rect x=\"{}\" y=\"350\" width=\"150\" height=\"50\" rx=\"25\" fill=\"#FFFFFF\"/>", circle(x - 30.0, 360.0, 40.0, W), circle(x + 18.0, 340.0, 52.0, W), circle(x + 52.0, 370.0, 30.0, W), x - 70.0), props(g_edge(1.0, 0.5, 0.8, 0.8, 0.3), 0.9));
        }
        v.push(d);
    }
    // 14 a P drawn as one rainbow stroke
    {
        let (mut d, _) = on("white", "letter P");
        let grad = rainbow_grad("lp", 0.0, 100.0, 0.0, 430.0);
        layer(&mut d, "P", format!("{grad}<path d=\"M190 420V110H286A92 92 0 0 1 286 294H190\" fill=\"none\" stroke=\"url(#lp)\" stroke-width=\"80\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), props(g_edge(1.0, 0.0, 0.4, 0.7, 0.2), 1.0));
        v.push(d);
    }
    // 15 a clear glass palette over printed rainbow bands
    {
        let mut d = plate("palette over bands", [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
        let mut b = String::new();
        for (k, c) in RAINBOW.iter().enumerate() {
            b += &format!("<rect x=\"0\" y=\"{}\" width=\"512\" height=\"{}\" fill=\"{c}\"/>", k as f32 * 512.0 / 7.0, 512.0 / 7.0 + 1.0);
        }
        print(&mut d, "bands", b, icondoc::Blend::Normal, 1.0);
        layer(&mut d, "palette", "<path d=\"M256 110C376 110 446 182 446 268C446 334 390 346 356 330C320 314 298 338 310 372C322 404 300 428 252 428C138 428 66 358 66 268C66 182 140 110 256 110ZM160 370A28 28 0 1 0 160 314A28 28 0 1 0 160 370Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\"/>".into(), props(g_edge(1.0, 0.6, 1.0, 1.0, 0.6), 0.8));
        v.push(d);
    }
    // 16 rainbow drops falling from a brush
    {
        let (mut d, _) = on("teal", "falling drops");
        brush(&mut d, 200.0, 190.0, 440.0, 60.0, 58.0, "#FFFFFF", g_edge(1.0, 0.4, 0.8, 0.8, 0.3));
        for k in 0..7 {
            let (x, y) = (200.0 - k as f32 * 18.0 + (k % 2) as f32 * 44.0, 262.0 + k as f32 * 30.0);
            let r = 22.0 + k as f32 * 1.5;
            layer(&mut d, &format!("drop {k}"), format!("<path d=\"M{x} {}C{x} {} {} {} {} {}A{r} {r} 0 1 1 {} {}C{} {} {x} {} {x} {}Z\" fill=\"{}\"/>", y - 2.4 * r, y - 1.6 * r, x + r, y - 0.6 * r, x + r, y, x - r, y, x - r, y - 0.6 * r, y - 1.6 * r, y - 2.4 * r, RAINBOW[k]), props(g_edge(1.0, 0.0, 0.4, 0.6, 0.2), 1.0));
        }
        v.push(d);
    }
    v
}

const PALETTE_D: &str = "M256 110C376 110 446 182 446 268C446 334 390 346 356 330C320 314 298 338 310 372C322 404 300 428 252 428C138 428 66 358 66 268C66 182 140 110 256 110ZM160 370A28 28 0 1 0 160 314A28 28 0 1 0 160 370Z";

fn play() -> Vec<IconDoc> {
    use std::f32::consts::{PI, TAU};
    let mut v = Vec::new();
    let clear = |f: f32| g_edge(1.0, 0.5, 1.0, 0.8, f);
    // 29 a brush whose bristles are the rainbow
    {
        let (mut d, _) = on("white", "rainbow bristles");
        let t = "rotate(35 256 256)";
        let mut st = String::new();
        for k in 0..7 {
            st += &format!("<rect x=\"{}\" y=\"290\" width=\"18\" height=\"200\" fill=\"{}\"/>", 196.0 + k as f32 * 17.2, RAINBOW[k]);
        }
        layer(&mut d, "bristles", format!("<g transform=\"{t}\"><clipPath id=\"br\"><path d=\"M196 296H316C316 380 284 420 256 476C228 420 196 380 196 296Z\"/></clipPath><g clip-path=\"url(#br)\">{st}</g></g>"), props(g_edge(0.9, 0.0, 0.3, 0.5, 0.0), 1.0));
        layer(&mut d, "ferrule", format!("<g transform=\"{t}\"><rect x=\"190\" y=\"236\" width=\"132\" height=\"64\" rx=\"12\" fill=\"#D9DDE5\"/></g>"), props(g_edge(1.0, 0.0, 0.3, 0.6, 0.0), 1.0));
        layer(&mut d, "handle", format!("<g transform=\"{t}\"><path d=\"M212 236H300L284 70A28 28 0 0 0 228 70Z\" fill=\"#FFFFFF\"/></g>"), props(g_edge(1.0, 0.3, 0.6, 0.7, 0.0), 0.95));
        v.push(d);
    }
    // 30 seven jars of paint
    {
        let (mut d, _) = on("sky", "jars");
        let spots: Vec<(f32, f32)> = (0..4).map(|i| (62.0 + i as f32 * 100.0, 92.0)).chain((0..3).map(|i| (112.0 + i as f32 * 100.0, 270.0))).collect();
        for (k, (x, y)) in spots.iter().enumerate() {
            layer(&mut d, &format!("paint {k}"), rect(x + 8.0, y + 60.0, 72.0, 92.0, 18.0, RAINBOW[k]), props(g_edge(0.6, 0.0, 0.2, 0.0, 0.0), 1.0));
            layer(&mut d, &format!("jar {k}"), format!("{}{}", rect(*x, y + 26.0, 88.0, 134.0, 24.0, W), rect(x + 4.0, *y, 80.0, 30.0, 12.0, W)), props(g_edge(1.0, 0.8, 0.6, 1.0, 0.4), 0.4));
        }
        v.push(d);
    }
    // 31 a rainbow target, a clear brush across it
    {
        let (mut d, _) = on("white", "target");
        for k in 0..7 {
            layer(&mut d, &format!("ring {k}"), circle(256.0, 256.0, 196.0 - k as f32 * 26.0, RAINBOW[k]), props(g_edge(0.5, 0.0, 0.1, 0.0, 0.0), 1.0));
        }
        brush(&mut d, 150.0, 380.0, 430.0, 90.0, 60.0, "#FFFFFF", clear(0.5));
        v.push(d);
    }
    // 32 a rainbow heart on graphite
    {
        let (mut d, _) = on("graphite", "heart");
        let grad = rainbow_grad("ht", 0.0, 130.0, 0.0, 430.0);
        layer(&mut d, "heart", format!("{grad}<path d=\"M256 436C120 346 64 264 92 180C122 104 222 104 256 180C290 104 390 104 420 180C448 264 392 346 256 436Z\" fill=\"url(#ht)\"/>"), props(g_edge(1.0, 0.0, 0.4, 0.9, 0.3), 1.0));
        v.push(d);
    }
    // 33 a palette filled with rainbow rings
    {
        let (mut d, _) = on("white", "ringed palette");
        let mut r = String::new();
        for k in 0..7 {
            r += &circle(256.0, 470.0, 400.0 - k as f32 * 44.0, RAINBOW[k]);
        }
        layer(&mut d, "palette", format!("<clipPath id=\"pp\"><path d=\"{PALETTE_D}\" fill-rule=\"evenodd\" clip-rule=\"evenodd\"/></clipPath><g clip-path=\"url(#pp)\">{r}</g>"), props(g_edge(1.0, 0.0, 0.4, 0.7, 0.2), 1.0));
        v.push(d);
    }
    // 34 a soap bubble over a rainbow
    {
        let (mut d, _) = on("sky", "bubble");
        for (k, b) in arc_bands(256.0, 400.0, 130.0, 24.0, 7).into_iter().enumerate() {
            layer(&mut d, &format!("band {k}"), b, props(none(), 1.0));
        }
        layer(&mut d, "bubble", circle(256.0, 250.0, 150.0, W), props(g_edge(1.0, 0.95, 1.0, 1.0, 1.0), 0.35));
        layer(&mut d, "glint", "<path d=\"M170 200A100 100 0 0 1 230 140\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linecap=\"round\"/>".into(), props(none(), 0.8));
        v.push(d);
    }
    // 35 a grid of colour tiles, a brush on it
    {
        let (mut d, _) = on("graphite", "tiles");
        let cols = ["#FF3B30", "#FF9500", "#FFCC00", "#34C759", "#30D5C8", "#0A84FF", "#5856D6", "#AF52DE", "#FF2D92"];
        for k in 0..9 {
            let (x, y) = (86.0 + (k % 3) as f32 * 118.0, 86.0 + (k / 3) as f32 * 118.0);
            layer(&mut d, &format!("tile {k}"), rect(x, y, 104.0, 104.0, 26.0, cols[k]), props(g_edge(0.8, 0.0, 0.3, 0.4, 0.0), 1.0));
        }
        brush(&mut d, 180.0, 330.0, 450.0, 60.0, 58.0, "#FFFFFF", clear(0.5));
        v.push(d);
    }
    // 36 a pen nib writing a rainbow
    {
        let (mut d, _) = on("indigo", "nib");
        let grad = rainbow_grad("nb", 340.0, 380.0, 110.0, 300.0);
        layer(&mut d, "ink", format!("{grad}<path d=\"M336 378C300 460 170 450 140 400S96 320 140 290\" fill=\"none\" stroke=\"url(#nb)\" stroke-width=\"40\" stroke-linecap=\"round\"/>"), props(g_edge(0.9, 0.0, 0.3, 0.5, 0.0), 1.0));
        layer(&mut d, "nib", "<g transform=\"rotate(-35 256 256)\"><path d=\"M196 80H316L344 240L256 400L168 240ZM250 230V390H262V230ZM256 242A16 16 0 1 0 256 210A16 16 0 1 0 256 242Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>".into(), props(g_edge(1.0, 0.3, 0.6, 0.8, 0.2), 0.95));
        v.push(d);
    }
    // 37 a roller painting a rainbow stripe
    {
        let (mut d, _) = on("white", "roller");
        let grad = rainbow_grad("rl", 0.0, 118.0, 0.0, 214.0);
        layer(&mut d, "stripe", format!("{grad}<path d=\"M74 118H330V214H74Q62 190 80 166Q60 142 74 118Z\" fill=\"url(#rl)\"/>"), props(g_edge(0.6, 0.0, 0.2, 0.3, 0.0), 1.0));
        layer(&mut d, "handle", "<path d=\"M440 166H462V270H330V330\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"18\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/><rect x=\"308\" y=\"330\" width=\"44\" height=\"130\" rx=\"20\" fill=\"#FFFFFF\"/>".into(), props(g_edge(1.0, 0.2, 0.5, 0.6, 0.0), 0.95));
        layer(&mut d, "roller", rect(300.0, 108.0, 150.0, 116.0, 40.0, W), props(clear(0.4), 0.9));
        v.push(d);
    }
    // 38 a glass jar of rainbow layers, a brush in it
    {
        let (mut d, _) = on("teal", "jar of layers");
        brush(&mut d, 400.0, 60.0, 280.0, 300.0, 46.0, "#FFFFFF", g_edge(1.0, 0.2, 0.5, 0.6, 0.0));
        let mut l = String::new();
        for k in 0..7 {
            l += &format!("<rect x=\"150\" y=\"{}\" width=\"212\" height=\"29\" fill=\"{}\"/>", 226.0 + k as f32 * 28.0, RAINBOW[k]);
        }
        layer(&mut d, "layers", format!("<clipPath id=\"jr\"><rect x=\"150\" y=\"150\" width=\"212\" height=\"274\" rx=\"36\"/></clipPath><g clip-path=\"url(#jr)\">{l}</g>"), props(none(), 1.0));
        layer(&mut d, "jar", format!("{}{}", rect(136.0, 150.0, 240.0, 290.0, 48.0, W), rect(126.0, 128.0, 260.0, 42.0, 20.0, W)), props(g_edge(1.0, 0.9, 1.0, 1.0, 0.5), 0.4));
        v.push(d);
    }
    // 39 a rainbow spiral
    {
        let (mut d, _) = on("white", "spiral");
        let turns = 6.0 * PI;
        for k in 0..7 {
            let mut pts = String::new();
            for i in 0..=40 {
                let th = (k as f32 + i as f32 / 40.0) / 7.0 * turns;
                let r = 22.0 + 160.0 * th / turns;
                pts += &format!("{}{} {}", if i == 0 { "M" } else { "L" }, 256.0 + r * th.cos(), 256.0 + r * th.sin());
            }
            layer(&mut d, &format!("turn {k}"), format!("<path d=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"30\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", RAINBOW[6 - k]), props(g_edge(0.8, 0.0, 0.3, 0.4, 0.0), 1.0));
        }
        v.push(d);
    }
    // 40 a rainbow palette crossed by a clear brush, on orange
    {
        let (mut d, _) = on("orange", "palette + brush");
        let grad = rainbow_grad("pb", 70.0, 120.0, 440.0, 430.0);
        layer(&mut d, "palette", format!("{grad}<path d=\"{PALETTE_D}\" fill=\"url(#pb)\" fill-rule=\"evenodd\"/>"), props(g_edge(1.0, 0.0, 0.4, 0.6, 0.2), 1.0));
        brush(&mut d, 200.0, 300.0, 460.0, 60.0, 56.0, "#FFFFFF", clear(0.5));
        v.push(d);
    }
    // 41 a pixel rainbow
    {
        let (mut d, _) = on("white", "pixel arc");
        let cell = 14.0;
        for k in 0..7 {
            let (r1, r0) = (228.0 - k as f32 * 28.0, 200.0 - k as f32 * 28.0);
            let mut px = String::new();
            for i in 0..37 {
                for j in 0..20 {
                    let (cx, cy) = (bump(i) * cell, 120.0 + j as f32 * cell);
                    let dist = ((cx + cell / 2.0 - 256.0).powi(2) + (cy + cell / 2.0 - 400.0).powi(2)).sqrt();
                    if dist <= r1 && dist > r0 && cy + cell <= 400.0 {
                        px += &format!("<rect x=\"{cx}\" y=\"{cy}\" width=\"{}\" height=\"{}\" rx=\"2\"/>", cell - 1.5, cell - 1.5);
                    }
                }
            }
            layer(&mut d, &format!("band {k}"), format!("<g fill=\"{}\">{px}</g>", RAINBOW[k]), props(g_edge(0.6, 0.0, 0.2, 0.2, 0.0), 1.0));
        }
        v.push(d);
    }
    // 42 a rainbow ring painted round, the brush at its end, on graphite
    {
        let (mut d, _) = on("graphite", "ring stroke");
        for k in 0..7 {
            let (a0, a1) = ((120.0 + k as f32 * 42.0).to_radians(), (120.0 + (k + 1) as f32 * 42.0 + 2.0).to_radians());
            let r = 150.0;
            layer(&mut d, &format!("arc {k}"), format!("<path d=\"M{} {}A{r} {r} 0 0 1 {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"64\" stroke-linecap=\"{}\"/>", 256.0 + r * a0.cos(), 256.0 + r * a0.sin(), 256.0 + r * a1.cos(), 256.0 + r * a1.sin(), RAINBOW[k], if k == 0 { "round" } else { "butt" }), props(g_edge(0.8, 0.0, 0.3, 0.6, 0.0), 1.0));
        }
        let end = (120.0f32 + 7.0 * 42.0).to_radians();
        brush(&mut d, 256.0 + 150.0 * end.cos(), 256.0 + 150.0 * end.sin(), 470.0, 470.0, 50.0, "#AF52DE", clear(0.4));
        v.push(d);
    }
    // 43 seven coloured pencils lying in a row
    {
        let (mut d, _) = on("white", "pencil row");
        for k in 0..7 {
            let y = 98.0 + k as f32 * 46.0;
            let x0 = 70.0 + ((k * 3) % 5) as f32 * 12.0;
            layer(&mut d, &format!("pencil {k}"), format!("<path d=\"M{x0} {y}H340L404 {}L340 {}H{x0}Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"6\" stroke-linejoin=\"round\"/>", y + 18.0, y + 36.0, RAINBOW[k], RAINBOW[k]), props(g_edge(0.8, 0.0, 0.3, 0.4, 0.0), 1.0));
            layer(&mut d, &format!("wood {k}"), format!("<path d=\"M340 {y}L384 {}L384 {}L340 {}Z\" fill=\"#F5D7A8\"/>", y + 12.0, y + 24.0, y + 36.0), props(none(), 1.0));
        }
        v.push(d);
    }
    // 44 watercolour blots printed over each other (multiply)
    {
        let mut d = plate("watercolour", [1.0, 1.0, 1.0], [0.92, 0.93, 0.92]);
        for k in 0..7 {
            let a = k as f32 / 7.0 * TAU - PI / 2.0;
            let c = ["#FF6B60", "#FFB040", "#FFE040", "#5CD97A", "#40A0FF", "#8078F0", "#C878F0"][k];
            print(&mut d, &format!("blot {k}"), format!("<path d=\"{}\" fill=\"{c}\"/>", blob(256.0 + 92.0 * a.cos(), 256.0 + 92.0 * a.sin(), 92.0, 10.0, 5.0, k as f32)), icondoc::Blend::Multiply, 0.7);
        }
        v.push(d);
    }
    // 45 a rainbow frame round the plate, a clear brush in it
    {
        let (mut d, _) = on("white", "frame");
        let mut f = String::new();
        for k in 0..7 {
            let i = 24.0 + k as f32 * 16.0;
            f += &format!("<rect x=\"{i}\" y=\"{i}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"17\"/>", 512.0 - 2.0 * i, 512.0 - 2.0 * i, (110.0 - k as f32 * 14.0).max(20.0), RAINBOW[k]);
        }
        print(&mut d, "frame", f, icondoc::Blend::Normal, 1.0);
        brush(&mut d, 170.0, 350.0, 360.0, 150.0, 52.0, "#FF3B30", g_edge(1.0, 0.3, 0.6, 0.6, 0.2));
        v.push(d);
    }
    // 46 three lights mixing (screen) on black: painting with light
    {
        let mut d = plate("light mix", [0.12, 0.12, 0.14], [0.02, 0.02, 0.03]);
        for (k, (a, c)) in [(-90.0f32, "#FF2A2A"), (30.0, "#2A6BFF"), (150.0, "#2ADD55")].iter().enumerate() {
            let a = a.to_radians();
            print(&mut d, &format!("light {k}"), circle(256.0 + 70.0 * a.cos(), 270.0 + 70.0 * a.sin(), 128.0, c), icondoc::Blend::Screen, 1.0);
        }
        v.push(d);
    }
    // 47 a drop falling into a rainbow puddle
    {
        let (mut d, _) = on("sky", "puddle");
        for k in 0..7 {
            let (rx, ry) = (200.0 - k as f32 * 26.0, 70.0 - k as f32 * 9.0);
            layer(&mut d, &format!("ripple {k}"), format!("<ellipse cx=\"256\" cy=\"380\" rx=\"{rx}\" ry=\"{ry}\" fill=\"{}\"/>", RAINBOW[k]), props(g_edge(0.6, 0.0, 0.2, 0.0, 0.0), 1.0));
        }
        layer(&mut d, "drop", "<path d=\"M256 70C256 70 330 170 330 220C330 262 297 292 256 292C215 292 182 262 182 220C182 170 256 70 256 70Z\" fill=\"#FFFFFF\"/>".into(), props(clear(0.7), 0.75));
        v.push(d);
    }
    // 48 a fan of colour swatch cards
    {
        let (mut d, _) = on("white", "swatch fan");
        for k in 0..7 {
            let ang = -6.0 + k as f32 * 12.0;
            layer(&mut d, &format!("card {k}"), format!("<g transform=\"rotate({ang} 130 410)\"><rect x=\"92\" y=\"90\" width=\"76\" height=\"340\" rx=\"18\" fill=\"{}\"/><circle cx=\"130\" cy=\"390\" r=\"10\" fill=\"#FFFFFF\"/></g>", RAINBOW[k]), props(g_edge(0.8, 0.0, 0.3, 0.4, 0.0), 1.0));
        }
        layer(&mut d, "pin", circle(130.0, 410.0, 18.0, W), props(g_edge(1.0, 0.0, 0.3, 0.6, 0.0), 1.0));
        v.push(d);
    }
    v
}

/// the column number of a pixel of the pixel rainbow, so its middle falls on x = 256
fn bump(i: u32) -> f32 {
    i as f32 - 0.5
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let look = if args.iter().skip(2).any(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let mut r = Renderer::new();
    r.tune = load_tune();
    let docs = if args.iter().skip(2).any(|a| a == "more") { more() } else if args.iter().skip(2).any(|a| a == "play") { play() } else { designs() };
    let (n, gap, cols) = (320u32, 36u32, 4u32);
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        image::imageops::overlay(&mut out, &r.render(doc, look, n), x as i64, y as i64);
    }
    out.save(&args[1]).unwrap();
}
