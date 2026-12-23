#![allow(dead_code)]
//! Ideas for the Chess icon (`memrium-chess`), one sheet of different designs (nothing is saved):
//! `chess_variants <out.png> [dark]`.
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

fn designs() -> Vec<IconDoc> {
    let mut v = Vec::new();
    // 1-6: one piece each
    for (p, h, n) in [(P::Knight, "blue", "knight"), (P::King, "graphite", "king"), (P::Queen, "purple", "queen"), (P::Rook, "red", "rook"), (P::Pawn, "green", "pawn"), (P::Bishop, "teal", "bishop")] {
        let (mut d, hh) = on(h, n);
        put(&mut d, white(p, hh), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 7: knight on the current iso board (blue)
    {
        let (mut d, h) = on("blue", "knight on iso board");
        put(&mut d, vec![part("board", iso_board(256.0, 378.0, 196.0, 6, W, "#1E3A8A"), glass(0.8, 0.3), 0.85)], "");
        put(&mut d, white(P::Knight, h), &at(256.0, 236.0, 0.82));
        v.push(d);
    }
    // 8: king and queen, white and black
    {
        let (mut d, h) = on("orange", "king+queen");
        put(&mut d, dark(P::King), &at(300.0, 250.0, 0.86));
        put(&mut d, white(P::Queen, h), &at(206.0, 280.0, 0.78));
        v.push(d);
    }
    // 9: checker tile with a knight
    {
        let (mut d, h) = on("indigo", "checker tile+knight");
        put(&mut d, vec![part("board", rect(96.0, 96.0, 320.0, 320.0, 60.0, W), glass(0.8, 0.4), 0.3), part("squares", format!("<clipPath id=\"c\"><rect x=\"96\" y=\"96\" width=\"320\" height=\"320\" rx=\"60\"/></clipPath><g clip-path=\"url(#c)\">{}</g>", checks(96.0, 96.0, 320.0, 4, W, true)), glass(0.6, 0.2), 0.35)], "");
        put(&mut d, white(P::Knight, h), &at(256.0, 256.0, 0.74));
        v.push(d);
    }
    // 10: knight and pawn
    {
        let (mut d, h) = on("sky", "knight+pawn");
        put(&mut d, white(P::Pawn, h), &at(330.0, 300.0, 0.62));
        put(&mut d, white(P::Knight, h), &at(214.0, 262.0, 0.9));
        v.push(d);
    }
    // 11: black knight on white
    {
        let (mut d, _) = on("white", "black knight on white");
        put(&mut d, dark(P::Knight), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 12: knight in a coin
    {
        let (mut d, h) = on("yellow", "knight coin");
        put(&mut d, vec![part("coin", circle(256.0, 256.0, 176.0, W), glass(0.9, 0.4), 0.45)], "");
        put(&mut d, white(P::Knight, h), &at(256.0, 260.0, 0.74));
        v.push(d);
    }
    // 13: king and queen side by side, both white
    {
        let (mut d, h) = on("purple", "royal pair");
        put(&mut d, white(P::King, h), &at(320.0, 256.0, 0.86));
        put(&mut d, white(P::Queen, h), &at(196.0, 276.0, 0.78));
        v.push(d);
    }
    // 14: a board in perspective, a knight standing on it
    {
        let (mut d, h) = on("teal", "knight on perspective board");
        put(&mut d, vec![part("floor", floor(300.0, 440.0, 260.0, 400.0, 6, W, "#0A6E6A"), glass(0.8, 0.3), 0.8)], "");
        put(&mut d, white(P::Knight, h), &at(256.0, 220.0, 0.78));
        v.push(d);
    }
    // 15: the crown alone (king's top)
    {
        let (mut d, _) = on("graphite", "crown");
        let gold = "#FFC83D";
        put(&mut d, vec![part("crown", path("M130 360L110 180L190 250L256 130L322 250L402 180L382 360Z", gold) + &rect(130.0, 350.0, 252.0, 50.0, 18.0, gold), glass(0.95, 0.0), 1.0), part("gems", circle(110.0, 170.0, 22.0, gold) + &circle(256.0, 118.0, 24.0, gold) + &circle(402.0, 170.0, 22.0, gold), glass(0.9, 0.0), 1.0)], "");
        v.push(d);
    }
    // 16: checkmate: the king tipped over
    {
        let (mut d, h) = on("red", "checkmate");
        put(&mut d, white(P::King, h), "translate(250 300) rotate(-72) scale(0.84) translate(-256 -256)");
        put(&mut d, vec![part("shadow", format!("<ellipse cx=\"256\" cy=\"420\" rx=\"160\" ry=\"22\" fill=\"{W}\"/>"), glass(0.3, 0.0), 0.3)], "");
        v.push(d);
    }
    // 17: the knight's L move on a grid
    {
        let (mut d, h) = on("green", "knight move");
        put(&mut d, vec![part("grid", checks(96.0, 96.0, 320.0, 4, W, true), glass(0.6, 0.2), 0.3)], "");
        put(&mut d, vec![part("move", format!("<path d=\"M136 376V216H296\" fill=\"none\" stroke=\"{W}\" stroke-width=\"22\" stroke-linecap=\"round\" stroke-linejoin=\"round\" stroke-dasharray=\"2 36\"/>") + &poly("290,186 336,216 290,246", W, 14.0), glass(0.6, 0.0), 1.0)], "");
        put(&mut d, white(P::Knight, h), &at(136.0, 368.0, 0.36));
        v.push(d);
    }
    // 18: all six pieces in a row
    {
        let (mut d, h) = on("blue", "six pieces");
        for (k, p) in [P::Rook, P::Knight, P::Bishop, P::Queen, P::King, P::Pawn].iter().enumerate() {
            let (x, y) = (150.0 + (k % 3) as f32 * 106.0, 170.0 + (k / 3) as f32 * 170.0);
            put(&mut d, white(*p, h), &at(x, y, 0.4));
        }
        v.push(d);
    }
    // 19: knight half white, half black
    {
        let (mut d, _) = on("graphite", "split knight");
        put(&mut d, vec![part("white half", format!("<clipPath id=\"l\"><rect x=\"0\" y=\"0\" width=\"256\" height=\"512\"/></clipPath><g clip-path=\"url(#l)\">{}</g>", piece_svg(P::Knight, W)), glass(0.95, 0.2), 1.0), part("dark half", format!("<clipPath id=\"r\"><rect x=\"256\" y=\"0\" width=\"256\" height=\"512\"/></clipPath><g clip-path=\"url(#r)\">{}</g>", piece_svg(P::Knight, "#0E0F12")), glass(0.9, 0.0), 1.0)], &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 20: a big knight head filling the plate
    {
        let (mut d, h) = on("indigo", "big knight");
        put(&mut d, white(P::Knight, h), "translate(250 300) scale(1.35) translate(-256 -256)");
        v.push(d);
    }
    // 21: wooden: brown plate, cream knight
    {
        let mut d = plate("wood", [0.78, 0.52, 0.32], [0.48, 0.27, 0.13]);
        put(&mut d, piece(P::Knight, "#FFF1DC", "#8A5A35", glass(0.95, 0.1), 1.0), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 22: tournament board (green/cream) with a black knight
    {
        let mut d = plate("tournament", [0.93, 0.93, 0.82], [0.80, 0.80, 0.66]);
        put(&mut d, vec![part("squares", checks(64.0, 64.0, 384.0, 4, "#769656", true), glass(0.5, 0.0), 1.0)], "");
        put(&mut d, dark(P::Knight), &at(256.0, 262.0, 0.82));
        v.push(d);
    }
    // 23: pawn becomes queen
    {
        let (mut d, h) = on("pink", "promotion");
        put(&mut d, white(P::Pawn, h), &at(150.0, 320.0, 0.56));
        put(&mut d, vec![part("arrow", stroke("M200 210Q250 150 310 170", W, 18.0) + &poly("300,140 340,178 296,200", W, 10.0), glass(0.5, 0.0), 0.9)], "");
        put(&mut d, white(P::Queen, h), &at(340.0, 290.0, 0.72));
        v.push(d);
    }
    // 24: two knights facing each other
    {
        let (mut d, h) = on("teal", "duel");
        put(&mut d, white(P::Knight, h), &at(176.0, 276.0, 0.7));
        put(&mut d, dark(P::Knight), "translate(336 276) scale(-0.7 0.7) translate(-256 -256)");
        v.push(d);
    }
    // 25: rook, knight, bishop overlapping
    {
        let (mut d, h) = on("orange", "trio");
        put(&mut d, white(P::Rook, h), &at(140.0, 300.0, 0.6));
        put(&mut d, white(P::Bishop, h), &at(370.0, 290.0, 0.66));
        put(&mut d, white(P::Knight, h), &at(256.0, 260.0, 0.82));
        v.push(d);
    }
    // 26: the whole plate a checker board, a knight in a white disc
    {
        let (mut d, h) = on("graphite", "board plate");
        put(&mut d, vec![part("squares", checks(0.0, 0.0, 512.0, 6, W, true), glass(0.4, 0.0), 0.12)], "");
        put(&mut d, vec![part("disc", circle(256.0, 256.0, 150.0, W), glass(0.95, 0.2), 0.95)], "");
        put(&mut d, piece(P::Knight, BLACK, "#6A6E78", glass(0.6, 0.0), 1.0), &at(256.0, 262.0, 0.6));
        let _ = h;
        v.push(d);
    }
    // 27: knight with a spark (a hint from the engine)
    {
        let (mut d, h) = on("purple", "knight+spark");
        put(&mut d, white(P::Knight, h), &at(236.0, 270.0, 0.92));
        put(&mut d, vec![part("spark", star(380.0, 130.0, 56.0, 0.3, 4, "#FFD54A"), glass(0.8, 0.0), 1.0)], "");
        v.push(d);
    }
    // 28: chess clock
    {
        let (mut d, _) = on("red", "clock");
        put(&mut d, vec![part("body", path("M96 400L120 200H392L416 400Z", W), glass(0.9, 0.35), 0.85), part("buttons", rect(150.0, 160.0, 70.0, 34.0, 12.0, W) + &rect(292.0, 176.0, 70.0, 22.0, 10.0, W), glass(0.8, 0.0), 0.95)], "");
        put(&mut d, vec![part("dials", circle(186.0, 300.0, 58.0, "#FFF6EE") + &circle(326.0, 300.0, 58.0, "#FFF6EE"), glass(0.6, 0.0), 1.0), part("hands", stroke("M186 300V262M186 300L210 312M326 300V258M326 300L304 318", "#C81E1E", 10.0), glass(0.2, 0.0), 1.0)], "");
        v.push(d);
    }
    // 29: queen with a halo
    {
        let (mut d, h) = on("indigo", "queen halo");
        put(&mut d, vec![part("halo", circle(256.0, 150.0, 120.0, "#FFD54A"), glass(0.6, 0.5), 0.45)], "");
        put(&mut d, white(P::Queen, h), &at(256.0, 266.0, 0.96));
        v.push(d);
    }
    // 30: king on an iso board, graphite
    {
        let (mut d, h) = on("graphite", "king on iso board");
        put(&mut d, vec![part("board", iso_board(256.0, 378.0, 196.0, 6, "#E9E2D0", "#8A6A4A"), glass(0.8, 0.2), 0.95)], "");
        put(&mut d, white(P::King, h), &at(256.0, 224.0, 0.82));
        v.push(d);
    }
    // 31: knight outline only
    {
        let (mut d, _) = on("blue", "knight outline");
        put(&mut d, vec![part("outline", format!("<g fill=\"none\" stroke=\"{W}\" stroke-width=\"22\" stroke-linejoin=\"round\">{}</g>", piece_svg(P::Knight, "none").replace("fill=\"none\" stroke=\"none\"", "fill=\"none\"")), glass(0.8, 0.0), 1.0)], &at(256.0, 262.0, 0.95));
        v.push(d);
    }
    // 32: pawn alone, big, glass, sky
    {
        let (mut d, h) = on("sky", "big pawn");
        put(&mut d, white(P::Pawn, h), &at(256.0, 268.0, 1.12));
        v.push(d);
    }
    // 33: a 2×2 corner of a board, one square holding a knight
    {
        let (mut d, h) = on("green", "square");
        put(&mut d, vec![part("light", rect(90.0, 90.0, 160.0, 160.0, 30.0, W) + &rect(262.0, 262.0, 160.0, 160.0, 30.0, W), glass(0.8, 0.3), 0.85), part("dark", rect(262.0, 90.0, 160.0, 160.0, 30.0, W) + &rect(90.0, 262.0, 160.0, 160.0, 30.0, W), glass(0.8, 0.3), 0.3)], "");
        put(&mut d, piece(P::Knight, h.accent, W, glass(0.8, 0.0), 1.0), &at(170.0, 176.0, 0.36));
        put(&mut d, piece(P::Pawn, W, h.accent, glass(0.8, 0.0), 0.95), &at(342.0, 176.0, 0.34));
        v.push(d);
    }
    // 34: bishop and pawn
    {
        let (mut d, h) = on("yellow", "bishop+pawn");
        put(&mut d, white(P::Pawn, h), &at(340.0, 300.0, 0.6));
        put(&mut d, white(P::Bishop, h), &at(220.0, 262.0, 0.9));
        v.push(d);
    }
    // 35: black king on white with a red check ring
    {
        let (mut d, _) = on("white", "check");
        put(&mut d, vec![part("check", circle(256.0, 260.0, 170.0, "#FF3B30"), glass(0.6, 0.5), 0.35)], "");
        put(&mut d, dark(P::King), &at(256.0, 262.0, 0.86));
        v.push(d);
    }
    // 36: knight on pink
    {
        let (mut d, h) = on("pink", "pink knight");
        put(&mut d, white(P::Knight, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    v
}

/// the bricks and the window of a rook, in `c`
fn rook_marks(c: &str) -> String {
    stroke("M206 290H306M202 330H310M256 250V290M232 290V330M282 290V330", c, 7.0) + &rect(246.0, 168.0, 20.0, 40.0, 10.0, c)
}

fn rook_detailed(h: &Hue) -> Vec<Part> {
    let mut v = white(P::Rook, h);
    v.push(part("bricks", rook_marks(h.accent), glass(0.2, 0.0), 0.55));
    v
}

fn red() -> (IconDoc, &'static Hue) {
    on("red", "rook")
}

/// the whole plate a board of n×n, the dark squares `c` at `op`
fn board_plate(d: &mut IconDoc, n: u32, c: &str, op: f32) {
    put(d, vec![part("squares", checks(0.0, 0.0, 512.0, n, c, true), glass(0.4, 0.0), op)], "");
}

fn rooks() -> Vec<IconDoc> {
    let dark_red = "#9E1218";
    let mut v = Vec::new();
    // 1 as chosen
    {
        let (mut d, h) = red();
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 2 the plate a faint board
    {
        let (mut d, h) = red();
        board_plate(&mut d, 6, W, 0.12);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 3 the plate a board of dark red squares
    {
        let (mut d, h) = red();
        board_plate(&mut d, 6, dark_red, 0.45);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 4 bricks and window
    {
        let (mut d, h) = red();
        put(&mut d, rook_detailed(h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 5 on a board in perspective
    {
        let (mut d, h) = red();
        put(&mut d, vec![part("floor", floor(300.0, 450.0, 250.0, 420.0, 6, W, dark_red), glass(0.8, 0.3), 0.75)], "");
        put(&mut d, rook_detailed(h), &at(256.0, 226.0, 0.8));
        v.push(d);
    }
    // 6 on an iso board
    {
        let (mut d, h) = red();
        put(&mut d, vec![part("board", iso_board(256.0, 380.0, 196.0, 6, W, dark_red), glass(0.8, 0.3), 0.85)], "");
        put(&mut d, white(P::Rook, h), &at(256.0, 232.0, 0.8));
        v.push(d);
    }
    // 7 a rounded board behind
    {
        let (mut d, h) = red();
        put(&mut d, vec![part("board", rect(100.0, 100.0, 312.0, 312.0, 56.0, W), glass(0.8, 0.4), 0.25), part("squares", format!("<clipPath id=\"c\"><rect x=\"100\" y=\"100\" width=\"312\" height=\"312\" rx=\"56\"/></clipPath><g clip-path=\"url(#c)\">{}</g>", checks(100.0, 100.0, 312.0, 4, W, true)), glass(0.6, 0.2), 0.3)], "");
        put(&mut d, rook_detailed(h), &at(256.0, 262.0, 0.86));
        v.push(d);
    }
    // 8 the board as the ground: checks on the lower half, a horizon
    {
        let (mut d, h) = red();
        put(&mut d, vec![part("ground", format!("<clipPath id=\"g\"><rect x=\"0\" y=\"330\" width=\"512\" height=\"182\"/></clipPath><g clip-path=\"url(#g)\">{}</g>", checks(0.0, 0.0, 512.0, 8, W, true)), glass(0.5, 0.0), 0.22)], "");
        put(&mut d, vec![part("shadow", format!("<ellipse cx=\"256\" cy=\"436\" rx=\"130\" ry=\"18\" fill=\"#5A070B\"/>"), glass(0.0, 0.0), 0.5)], "");
        put(&mut d, rook_detailed(h), &at(256.0, 250.0, 0.95));
        v.push(d);
    }
    // 9 a board turned 45° behind
    {
        let (mut d, h) = red();
        put(&mut d, vec![part("diamond", format!("<g transform=\"rotate(45 256 256)\"><clipPath id=\"q\"><rect x=\"126\" y=\"126\" width=\"260\" height=\"260\" rx=\"36\"/></clipPath><rect x=\"126\" y=\"126\" width=\"260\" height=\"260\" rx=\"36\" fill=\"{W}\" fill-opacity=\"0.35\"/><g clip-path=\"url(#q)\">{}</g></g>", checks(126.0, 126.0, 260.0, 4, W, true)), glass(0.7, 0.3), 0.5)], "");
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 0.9));
        v.push(d);
    }
    // 10 cream board, black rook
    {
        let (mut d, _) = red();
        put(&mut d, vec![part("board", rect(84.0, 84.0, 344.0, 344.0, 60.0, "#FFF1DC"), glass(0.8, 0.0), 1.0), part("squares", format!("<clipPath id=\"c\"><rect x=\"84\" y=\"84\" width=\"344\" height=\"344\" rx=\"60\"/></clipPath><g clip-path=\"url(#c)\">{}</g>", checks(84.0, 84.0, 344.0, 4, "#C8323A", true)), glass(0.5, 0.0), 0.9)], "");
        put(&mut d, dark(P::Rook), &at(256.0, 262.0, 0.8));
        v.push(d);
    }
    // 11 bricks, faint board, shadow
    {
        let (mut d, h) = red();
        board_plate(&mut d, 6, dark_red, 0.3);
        put(&mut d, vec![part("shadow", format!("<ellipse cx=\"256\" cy=\"430\" rx=\"140\" ry=\"20\" fill=\"#5A070B\"/>"), glass(0.0, 0.0), 0.45)], "");
        put(&mut d, rook_detailed(h), &at(256.0, 256.0, 1.0));
        v.push(d);
    }
    // 12 castling: rook and king on a board row
    {
        let (mut d, h) = red();
        put(&mut d, vec![part("row", checks(56.0, 330.0, 400.0, 5, W, true).replace("height=\"80\"", "height=\"80\""), glass(0.5, 0.0), 0.25)], "");
        put(&mut d, white(P::King, h), &at(330.0, 240.0, 0.66));
        put(&mut d, rook_detailed(h), &at(190.0, 262.0, 0.66));
        put(&mut d, vec![part("swap", stroke("M180 116Q256 70 332 110", W, 14.0) + &poly("322,88 350,114 316,130", W, 8.0), glass(0.4, 0.0), 0.85)], "");
        v.push(d);
    }
    v
}

/// a layer printed on the plate: no glass of its own, mixed with `blend` (Multiply darkens the plate and keeps its
/// light and shade, Screen lightens it)
fn print(d: &mut IconDoc, name: &str, body: String, blend: icondoc::Blend, opacity: f32) {
    let id = d.next_id;
    d.next_id += 1;
    let props = Props { glass: Glass { enabled: false, ..Glass::default() }, blend, opacity, ..Props::default() };
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(props) }) });
}

/// The rook on a board plate: as it was, then printed on the plate in several ways.
fn grids() -> Vec<IconDoc> {
    use icondoc::Blend;
    let mut v = Vec::new();
    let dark_red = "#9E1218";
    // 1 as it was: squares with their own glass, over the plate's light
    {
        let (mut d, h) = red();
        board_plate(&mut d, 6, dark_red, 0.45);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 2 printed, darkening (multiply), 6×6
    {
        let (mut d, h) = red();
        print(&mut d, "squares", checks_one(0.0, 0.0, 512.0, 6, "#B86A6E", true), Blend::Multiply, 1.0);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 3 printed, lightening (screen), 6×6
    {
        let (mut d, h) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 6, "#5A3A3A", true), Blend::Screen, 1.0);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 4 printed, multiply, 8×8 (a real board)
    {
        let (mut d, h) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 8, "#B86A6E", true), Blend::Multiply, 1.0);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 5 printed, multiply, softer
    {
        let (mut d, h) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 6, "#D49A9C", true), Blend::Multiply, 1.0);
        put(&mut d, white(P::Rook, h), &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 6 printed, multiply, with the rook's bricks and a shadow under it
    {
        let (mut d, h) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 6, "#B86A6E", true), Blend::Multiply, 1.0);
        print(&mut d, "shadow", format!("<ellipse cx=\"256\" cy=\"432\" rx=\"140\" ry=\"20\" fill=\"#5A1A1C\"/>"), Blend::Multiply, 0.6);
        put(&mut d, rook_detailed(h), &at(256.0, 256.0, 1.0));
        v.push(d);
    }
    // the GrindLab lessons: the board is the source the glass bends (a see-through rook with strong refraction),
    // a facet softly lit by hand, a swipe of reflected light along the bottom edge
    let clear = Glass { enabled: true, specular: 1.0, blur: 0.1, refraction: 1.0, translucency: 0.4, shadow_amount: 0.45, bevel: 0.0, bevel_width: 0.45, ..Glass::default() };
    let rook = |d: &mut IconDoc, op: f32| {
        put(d, vec![part("rook", piece_svg(P::Rook, W), clear, op)], &at(256.0, 262.0, 1.0));
    };
    // facet: the left part of the body and the top, lit
    let facet = || {
        part(
            "facet",
            format!("<defs><linearGradient id=\"f\" x1=\"0\" x2=\"1\" y1=\"0\" y2=\"0\"><stop offset=\"0\" stop-color=\"#FFFFFF\" stop-opacity=\"0.75\"/><stop offset=\"1\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></linearGradient><clipPath id=\"r\">{}</clipPath></defs><rect x=\"150\" y=\"100\" width=\"110\" height=\"340\" fill=\"url(#f)\" clip-path=\"url(#r)\"/>", piece_svg(P::Rook, W)),
            glass(0.0, 0.0),
            0.6,
        )
    };
    // the swipe along the bottom edge
    let swipe = || part("swipe", format!("<path d=\"M196 428Q256 434 316 428\" fill=\"none\" stroke=\"{W}\" stroke-width=\"4\" stroke-linecap=\"round\"/>"), glass(0.0, 0.0), 0.7);
    // 7 see-through rook bending the board
    {
        let (mut d, _) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 6, "#B86A6E", true), Blend::Multiply, 1.0);
        rook(&mut d, 0.9);
        v.push(d);
    }
    // 8 + the lit facet
    {
        let (mut d, _) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 6, "#B86A6E", true), Blend::Multiply, 1.0);
        rook(&mut d, 0.9);
        put(&mut d, vec![facet()], &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    // 9 + the swipe of light on the bottom edge
    {
        let (mut d, _) = red();
        print(&mut d, "squares", checks(0.0, 0.0, 512.0, 6, "#B86A6E", true), Blend::Multiply, 1.0);
        rook(&mut d, 0.9);
        put(&mut d, vec![facet(), swipe()], &at(256.0, 262.0, 1.0));
        v.push(d);
    }
    v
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

/// The chosen one (2026-12-21): the rook on a red board printed on the plate, as the document `memrium-chess`.
fn chosen() -> IconDoc {
    let mut d = grids().swap_remove(1);
    d.name = "memrium-chess".into();
    darken(&mut d, &[("squares", "#7A161C", 0.9), ("piece", "#FF5A52", 1.0)]);
    // on black the squares are painted, not multiplied (multiplying black gives black)
    for n in &mut d.nodes {
        if n.name == "squares" {
            let dark = n.props().get(Appearance::Dark);
            n.props_mut().set(Appearance::Dark, Props { blend: icondoc::Blend::Normal, ..dark }, &|_, d| *d);
            // the clear and tinted looks give every layer glass of its own: the print stays a print there too
            let none = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() };
            let base = n.props().default;
            for look in [Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark] {
                n.props_mut().pin(look, Props { glass: none, ..base });
            }
        }
    }
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "final") {
        let d = chosen();
        if args.get(3).is_some_and(|a| a == "save") {
            match icondoc::save_generated(&d).unwrap() {
                true => println!("saved"),
                false => eprintln!("memrium-chess was edited since, not overwritten (see icons-proposed/)"),
            }
        }
        let mut r = Renderer::new();
        r.tune = load_tune();
        let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
        let n = 320u32;
        let mut out = image::RgbaImage::from_pixel(n * 4 + 100, n + 40, image::Rgba([236, 236, 240, 255]));
        for (k, look) in looks.iter().enumerate() {
            image::imageops::overlay(&mut out, &r.render(&d, *look, n), 20 + k as i64 * (n as i64 + 20), 20);
        }
        out.save(&args[1]).unwrap();
        return;
    }
    let look = if args.iter().skip(2).any(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let mut r = Renderer::new();
    r.tune = load_tune();
    let docs = if args.iter().any(|a| a == "grid") { grids() } else if args.iter().any(|a| a == "rook") { rooks() } else { designs() };
    let (n, gap, cols) = if args.iter().any(|a| a == "grid") { (400u32, 40u32, 3u32) } else { (300u32, 36u32, if args.iter().any(|a| a == "rook") { 4u32 } else { 6u32 }) };
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        image::imageops::overlay(&mut out, &r.render(doc, look, n), x as i64, y as i64);
    }
    out.save(&args[1]).unwrap();
}
