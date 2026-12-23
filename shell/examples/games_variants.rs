//! Icon variants for the three Memrium games: tic-tac-toe (A-D), lights out (E-H), chess (I-L).
//! `games_variants <sheet.png> [save <letter>]`; `VARS=ABCD` picks the rows.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// The dark look: the icon's own colours on a black plate.
fn darken(doc: &mut IconDoc, set: &[(&str, &str, f32)]) {
    let rgb = |h: &str| -> [f32; 3] { let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap(); [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0] };
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = set.iter().find(|s| s.0 == n.name) {
            let new = Props { fill: Some(rgb(colour)), opacity: *op, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
}

fn plate(top: [f32; 3], bottom: [f32; 3]) -> Background {
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() } }
}
fn white_plate() -> Background {
    Background { glass: Glass { enabled: true, specular: 1.0, shadow_amount: 0.4, ..Glass::default() }, ..plate([0.992, 0.992, 0.992], [0.894, 0.902, 0.894]) }
}
/// glass that does not bend (and so does not split the colours of) what is behind
fn nr(specular: f32, translucency: f32) -> Glass { Glass { refraction: 0.0, ..g(specular, translucency) } }
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }

/// An X as one rounded polygon: a plus of arm `l` and half-width `t` turned by 45 degrees.
fn xmark(cx: f32, cy: f32, l: f32, t: f32, fill: &str) -> String {
    let p = [(t, l), (t, t), (l, t), (l, -t), (t, -t), (t, -l), (-t, -l), (-t, -t), (-l, -t), (-l, t), (-t, t), (-t, l)];
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let pts: Vec<String> = p.iter().map(|(x, y)| format!("{:.1},{:.1}", cx + (x - y) * s, cy + (x + y) * s)).collect();
    format!("<polygon points=\"{}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"10\" stroke-linejoin=\"round\"/>", pts.join(" "))
}
/// An O as one filled ring.
fn ring(cx: f32, cy: f32, r: f32, w: f32, fill: &str) -> String {
    let q = r - w;
    format!("<path fill-rule=\"evenodd\" fill=\"{fill}\" d=\"M{a} {cy}a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0ZM{b} {cy}a{q} {q} 0 1 0 {e} 0a{q} {q} 0 1 0 -{e} 0Z\"/>", a = cx - r, b = cx - q, d = 2.0 * r, e = 2.0 * q)
}
/// Rounded squares as one path (subpaths), for one layer of tiles.
fn tiles(cells: &[(f32, f32)], size: f32, rad: f32, fill: &str) -> String {
    let mut d = String::new();
    for (x, y) in cells {
        let s = size - 2.0 * rad;
        d += &format!("M{} {}h{s}a{rad} {rad} 0 0 1 {rad} {rad}v{s}a{rad} {rad} 0 0 1 -{rad} {rad}h-{s}a{rad} {rad} 0 0 1 -{rad} -{rad}v-{s}a{rad} {rad} 0 0 1 {rad} -{rad}Z", x + rad, y);
    }
    format!("<path fill=\"{fill}\" d=\"{d}\"/>")
}
/// A knight facing left, standing on a base.
const KNIGHT: &str = "M178 350C176 300 212 278 226 248L150 268C120 274 98 252 110 228L190 140L204 92L238 124C324 116 380 190 362 262C354 300 336 318 336 350ZM150 372H362V430H150Z";
/// A king: cross, crown, body and base, one path.
const KING: &str = "M244 52h24v30h28v24h-28v30h-24v-30h-28v-24h28ZM182 170Q256 128 330 170L310 248H202ZM206 262H306L330 356H182ZM152 372H360V428H152Z";
const PAWN: &str = "M256 120a52 52 0 1 1 -0.1 0ZM214 214H298L280 232L318 350H194L232 232ZM164 366H348V424H164Z";

fn doc_name(v: char) -> &'static str {
    match v {
        'A'..='D' => "memrium-tictactoe",
        'E'..='H' => "memrium-lightsout",
        _ => "memrium-chess",
    }
}

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new(doc_name(v));
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    // the grid as four long rounded bars in one path
    let bars = |w: f32, fill: &str| -> String {
        let h = w / 2.0;
        let mut d = String::new();
        for c in [196.0f32, 316.0] {
            d += &format!("M{} 96a{h} {h} 0 0 1 {w} 0V416a{h} {h} 0 0 1 -{w} 0Z", c - h);
            d += &format!("M96 {}h320a{h} {h} 0 0 1 0 {w}H96a{h} {h} 0 0 1 0 -{w}Z", c - h);
        }
        format!("<path fill=\"{fill}\" fill-rule=\"nonzero\" d=\"{d}\"/>")
    };
    match v {
        // A: white glass grid with a coral X and a cyan O, on indigo
        'A' => {
            doc.background = Variants::new(plate([0.44, 0.48, 1.0], [0.18, 0.16, 0.62]));
            layers.push(("grid".into(), svg(&bars(26.0, "#FFFFFF")), pr(g(0.8, 0.35), 0.7, 1.08)));
            layers.push(("x 1".into(), svg(&xmark(140.0, 140.0, 46.0, 14.0, "#FF5A6E")), pr(g(0.7, 0.0), 1.0, 1.08)));
            layers.push(("o 1".into(), svg(&ring(256.0, 256.0, 44.0, 22.0, "#3FD0FF")), pr(g(0.7, 0.0), 1.0, 1.08)));
            layers.push(("x 2".into(), svg(&xmark(372.0, 372.0, 46.0, 14.0, "#FF5A6E")), pr(g(0.7, 0.0), 1.0, 1.08)));
            layers.push(("o 2".into(), svg(&ring(372.0, 140.0, 44.0, 22.0, "#3FD0FF")), pr(g(0.7, 0.0), 1.0, 1.08)));
            dark = vec![("grid", "#5E66D8", 1.0)];
        }
        // B: one big X and one big O overlapping, glass, warm and cool
        'B' => {
            doc.background = Variants::new(plate([0.24, 0.26, 0.36], [0.05, 0.06, 0.12]));
            layers.push(("o".into(), svg(&ring(340.0, 340.0, 112.0, 46.0, "#35B8FF")), pr(g(0.9, 0.3), 0.95, 1.0)));
            layers.push(("x".into(), svg(&xmark(170.0, 170.0, 104.0, 30.0, "#FF6A3D")), pr(g(0.9, 0.4), 0.92, 1.0)));
        }
        // C: white plate, grey grid, three X in a diagonal struck through in gold
        'C' => {
            doc.background = Variants::new(white_plate());
            layers.push(("grid".into(), svg(&bars(22.0, "#9AA0AA")), pr(g(0.5, 0.0), 1.0, 1.08)));
            for (k, (x, y)) in [(140.0, 140.0), (256.0, 256.0), (372.0, 372.0)].iter().enumerate() {
                layers.push((format!("x {k}"), svg(&xmark(*x, *y, 42.0, 13.0, "#FF4B5C")), pr(g(0.6, 0.0), 1.0, 1.08)));
            }
            layers.push(("o 1".into(), svg(&ring(372.0, 140.0, 40.0, 20.0, "#2F8CFF")), pr(g(0.6, 0.0), 1.0, 1.08)));
            layers.push(("o 2".into(), svg(&ring(140.0, 372.0, 40.0, 20.0, "#2F8CFF")), pr(g(0.6, 0.0), 1.0, 1.08)));
            layers.push(("strike".into(), svg("<path d=\"M104 104L408 408\" stroke=\"#FFC21A\" stroke-width=\"26\" stroke-linecap=\"round\"/>"), pr(g(0.9, 0.2), 0.95, 1.08)));
            dark = vec![("grid", "#5A606C", 1.0)];
        }
        // D: nine glass tiles on teal, white X and O in them
        'D' => {
            doc.background = Variants::new(plate([0.30, 0.86, 0.80], [0.04, 0.50, 0.52]));
            let mut cells = vec![];
            for j in 0..3 { for i in 0..3 { cells.push((70.0 + i as f32 * 128.0, 70.0 + j as f32 * 128.0)); } }
            layers.push(("tiles".into(), svg(&tiles(&cells, 116.0, 30.0, "#FFFFFF")), pr(g(0.8, 0.4), 0.32, 1.0)));
            layers.push(("x".into(), svg(&xmark(128.0, 128.0, 40.0, 13.0, "#FFFFFF")), pr(g(0.9, 0.2), 1.0, 1.0)));
            layers.push(("x 2".into(), svg(&xmark(256.0, 256.0, 40.0, 13.0, "#FFFFFF")), pr(g(0.9, 0.2), 1.0, 1.0)));
            layers.push(("o".into(), svg(&ring(384.0, 128.0, 38.0, 18.0, "#FFFFFF")), pr(g(0.9, 0.2), 1.0, 1.0)));
            layers.push(("o 2".into(), svg(&ring(256.0, 384.0, 38.0, 18.0, "#FFFFFF")), pr(g(0.9, 0.2), 1.0, 1.0)));
            layers.push(("x 3".into(), svg(&xmark(384.0, 384.0, 40.0, 13.0, "#FFFFFF")), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("tiles", "#1E8A82", 0.6), ("x", "#FF6B7A", 1.0), ("x 2", "#FF6B7A", 1.0), ("x 3", "#FF6B7A", 1.0), ("o", "#5AD2FF", 1.0), ("o 2", "#5AD2FF", 1.0)];
        }
        // E: a 5x5 board, a plus of lit cells glowing yellow, on navy
        'E' | 'F' | 'H' => {
            let (n, start, size, gap) = if v == 'F' { (3, 80.0, 104.0, 20.0) } else if v == 'H' { (4, 72.0, 86.0, 14.0) } else { (5, 68.0, 64.0, 14.0) };
            let lit: Vec<(usize, usize)> = match v {
                'F' => vec![(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)],
                'H' => vec![(0, 0), (1, 1), (2, 1), (1, 2), (3, 2), (2, 3), (0, 3)],
                _ => vec![(2, 1), (1, 2), (2, 2), (3, 2), (2, 3), (0, 0), (4, 4), (4, 0)],
            };
            let at = |i: usize, j: usize| (start + i as f32 * (size + gap), start + j as f32 * (size + gap));
            let mut on = vec![];
            let mut off = vec![];
            for j in 0..n { for i in 0..n { if lit.contains(&(i, j)) { on.push(at(i, j)) } else { off.push(at(i, j)) } } }
            let rad = size * 0.26;
            match v {
                'H' => {
                    doc.background = Variants::new(plate([0.70, 0.44, 1.0], [0.34, 0.12, 0.70]));
                    layers.push(("off".into(), svg(&tiles(&off, size, rad, "#FFFFFF")), pr(g(0.6, 0.4), 0.28, 1.0)));
                    layers.push(("on".into(), svg(&tiles(&on, size, rad, "#FFFFFF")), pr(g(0.9, 0.3), 0.97, 1.0)));
                    dark = vec![("off", "#4A2A80", 1.0), ("on", "#FFD54A", 1.0)];
                }
                _ => {
                    doc.background = Variants::new(plate([0.22, 0.28, 0.50], [0.04, 0.06, 0.18]));
                    layers.push(("off".into(), svg(&tiles(&off, size, rad, "#FFFFFF")), pr(g(0.6, 0.4), 0.18, 1.0)));
                    let blur = "<defs><filter id=\"b\" x=\"-30%\" y=\"-30%\" width=\"160%\" height=\"160%\"><feGaussianBlur stdDeviation=\"18\"/></filter></defs>";
                    layers.push(("glow".into(), svg(&format!("{blur}<g filter=\"url(#b)\">{}</g>", tiles(&on, size, rad, "#FFC21A"))), pr(flat, 0.9, 1.0)));
                    layers.push(("on".into(), svg(&tiles(&on, size, rad, "#FFE070")), pr(g(0.9, 0.2), 1.0, 1.0)));
                    dark = vec![("off", "#3A4466", 1.0)];
                }
            }
        }
        // G: a light bulb with a 2x2 board inside, on yellow
        'G' => {
            doc.background = Variants::new(plate([1.0, 0.84, 0.30], [0.96, 0.52, 0.08]));
            layers.push(("bulb".into(), svg("<path d=\"M256 56C152 56 92 136 92 216C92 290 150 322 178 368H334C362 322 420 290 420 216C420 136 360 56 256 56Z\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.35), 0.9, 1.0)));
            layers.push(("screw".into(), svg("<path d=\"M180 384H332V410H180ZM188 422H324V448H188ZM216 458H296Q296 476 256 476Q216 476 216 458Z\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.2), 0.85, 1.0)));
            layers.push(("off".into(), svg(&tiles(&[(266.0, 140.0), (172.0, 234.0)], 76.0, 18.0, "#E08A10")), pr(g(0.6, 0.0), 0.55, 1.0)));
            layers.push(("on".into(), svg(&tiles(&[(172.0, 140.0), (266.0, 234.0)], 76.0, 18.0, "#FF9A1A")), pr(g(0.8, 0.0), 1.0, 1.0)));
            dark = vec![("bulb", "#FFD54A", 1.0), ("screw", "#B8B8C0", 1.0), ("off", "#7A4A08", 1.0), ("on", "#FFFFFF", 1.0)];
        }
        // I: a white glass knight on a green plate with a faint 2x2 board
        'I' => {
            doc.background = Variants::new(plate([0.50, 0.80, 0.42], [0.14, 0.46, 0.22]));
            layers.push(("board".into(), svg("<path d=\"M56 56H256V256H56ZM256 256H456V456H256Z\" fill=\"#FFFFFF\"/>"), pr(flat, 0.12, 1.0)));
            layers.push(("knight".into(), svg(&format!("<path d=\"{KNIGHT}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\"/>")), pr(g(0.9, 0.3), 0.97, 1.0)));
            layers.push(("eye".into(), svg("<circle cx=\"236\" cy=\"170\" r=\"14\" fill=\"#2E7D3A\"/>"), pr(flat, 1.0, 1.0)));
            dark = vec![("board", "#2E7D3A", 0.35), ("knight", "#9BE38A", 1.0), ("eye", "#0E2A12", 1.0)];
        }
        // J: a king and a pawn, glass, on indigo
        'J' => {
            doc.background = Variants::new(plate([0.40, 0.42, 0.62], [0.10, 0.10, 0.24]));
            layers.push(("pawn".into(), svg(&format!("<path d=\"{PAWN}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\" transform=\"translate(150 60) scale(0.8)\"/>")), pr(g(0.7, 0.4), 0.55, 1.0)));
            layers.push(("king".into(), svg(&format!("<path d=\"{KING}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\" transform=\"translate(-56 20)\"/>")), pr(g(0.9, 0.3), 0.97, 1.0)));
            dark = vec![("pawn", "#8A8FB8", 1.0), ("king", "#F2D27A", 1.0)];
        }
        // K: an isometric chessboard with a knight standing on it
        'K' => {
            doc.background = Variants::new(plate([0.42, 0.64, 0.96], [0.10, 0.24, 0.60]));
            let (tx, ty, ux, uy) = (256.0f32, 270.0f32, 50.0f32, 25.0f32); // board: top corner at (256,270), centre (256,370)
            let (mut light, mut darkc) = (String::new(), String::new());
            for i in 0..4 { for j in 0..4 {
                let x = tx + (i - j) as f32 * ux;
                let y = ty + (i + j) as f32 * uy;
                let d = format!("M{x} {y}L{} {}L{x} {}L{} {}Z", x + ux, y + uy, y + 2.0 * uy, x - ux, y + uy);
                if (i + j) % 2 == 0 { light += &d } else { darkc += &d }
            } }
            layers.push(("side".into(), svg(&format!("<path d=\"M56 370L256 470L456 370V396L256 496L56 396Z\" fill=\"#FFFFFF\"/>")), pr(nr(0.6, 0.3), 0.55, 1.0)));
            layers.push(("light".into(), svg(&format!("<path d=\"{light}\" fill=\"#FFFFFF\"/>")), pr(nr(0.8, 0.2), 0.95, 1.0)));
            layers.push(("dark".into(), svg(&format!("<path d=\"{darkc}\" fill=\"#1E3F86\"/>")), pr(nr(0.6, 0.0), 0.75, 1.0)));
            layers.push(("knight".into(), svg(&format!("<path d=\"{KNIGHT}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\" transform=\"translate(64 50) scale(0.75)\"/>")), pr(nr(0.9, 0.15), 1.0, 1.0)));
            dark = vec![("side", "#2A4A8A", 1.0), ("light", "#D8E4FF", 1.0), ("knight", "#FFD54A", 1.0)];
        }
        // L: a white glass knight on a walnut plate
        _ => {
            doc.background = Variants::new(plate([0.82, 0.58, 0.36], [0.42, 0.22, 0.10]));
            layers.push(("knight".into(), svg(&format!("<path d=\"{KNIGHT}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\"/>")), pr(g(0.9, 0.3), 0.97, 1.0)));
            layers.push(("eye".into(), svg("<circle cx=\"236\" cy=\"170\" r=\"14\" fill=\"#7A4420\"/>"), pr(flat, 1.0, 1.0)));
            dark = vec![("knight", "#E8C590", 1.0), ("eye", "#2A1608", 1.0)];
        }
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &dark);
    if v == 'K' {
        // the automatic glass of the clear and tinted looks must not bend (and split the colours of) the board either
        for n in &mut doc.nodes {
            let base = n.props().default;
            for look in [Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark] {
                n.props_mut().pin(look, Props { glass: Glass { refraction: 0.0, ..base.glass }, ..base });
            }
        }
    }
    doc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "save") {
        let doc = build(args[3].chars().next().unwrap());
        match icondoc::save_generated(&doc).unwrap() { true => println!("saved {}", doc.name), false => eprintln!("edited since, not overwritten (see icons-proposed/)") }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let n = 200u32;
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCDEFGHIJKL".into()).chars().collect();
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, (n + 20) * vs.len() as u32 + 20, image::Rgba([70, 80, 100, 255]));
    for (row, v) in vs.iter().enumerate() {
        let doc = build(*v);
        for (k, look) in looks.iter().enumerate() {
            let img = r.render(&doc, *look, n);
            image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20 + row as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
