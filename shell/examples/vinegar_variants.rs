//! Alternative drawings of the Vinegar icon (a wine glass, as Vinegar's own), never saved unless `save <A-F>`;
//! `vinegar_variants <sheet.png> [save A|B|C|D|E|F]`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// a rounded polygon: the fill with a stroke of the same colour
fn poly(points: &str, fill: &str, round: u32) -> String {
    svg(&format!("<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>"))
}


/// The dark look: the icon's own colours on a black plate (not the grey glass the automatic dark look makes of a white symbol).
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
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }



const BOWL: &str = "M146 62H366C378 190 346 296 256 306C166 296 134 190 146 62Z";
const BOWL_BIG: &str = "M124 66H388C402 210 350 312 256 320C162 312 110 210 124 66Z";
const STEM: &str = "M242 300H270V418H242Z";
const BASE: &str = "M150 440C150 414 362 414 362 440C362 466 150 466 150 440Z";
/// the wine: its top wavers a little; clipped to the bowl
fn wine(bowl: &str, fill: &str, top: u32) -> String {
    format!("<defs><clipPath id=\"c\"><path d=\"{bowl}\"/></clipPath>{fill}</defs><g clip-path=\"url(#c)\"><path d=\"M100 {top}Q178 {up} 256 {top}T412 {top}V340H100Z\" fill=\"url(#w)\"/></g>", up = top - 14)
}
fn grad(stops: &[(&str, &str)], radial: bool) -> String {
    let s: String = stops.iter().map(|(o, c)| format!("<stop offset=\"{o}\" stop-color=\"{c}\"/>")).collect();
    if radial { format!("<radialGradient id=\"w\" cx=\".4\" cy=\".3\" r=\".9\">{s}</radialGradient>") } else { format!("<linearGradient id=\"w\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">{s}</linearGradient>") }
}
fn solid(d: &str, fill: &str, round: u32) -> String {
    svg(&format!("<path d=\"{d}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>"))
}

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new("org.vinegarhq.Vinegar");
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let shade = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.5, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    match v {
        // A: a real crystal glass, light and shade painted in the layers, on a warm white plate
        'A' => {
            doc.background = Variants::new(plate([0.995, 0.985, 0.975], [0.90, 0.885, 0.88]));
            let sc = 1.06;
            layers.push(("base".into(), svg("<defs><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#9AA2B0\"/><stop offset=\".35\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#8A92A2\"/></linearGradient></defs><path d=\"M150 440C150 414 362 414 362 440C362 466 150 466 150 440Z\" fill=\"url(#b)\"/>"), pr(shade, 1.0, sc)));
            layers.push(("stem".into(), svg("<defs><linearGradient id=\"s\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#9AA2B0\"/><stop offset=\".4\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#8A92A2\"/></linearGradient></defs><path d=\"M242 300H270V430H242Z\" fill=\"url(#s)\"/>"), pr(flat, 1.0, sc)));
            layers.push(("glass".into(), svg(&format!("<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#C8CFDC\"/></linearGradient></defs><path d=\"{BOWL}\" fill=\"url(#g)\" opacity=\".75\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linejoin=\"round\"/>")), pr(shade, 1.0, sc)));
            layers.push(("wine".into(), svg(&wine(BOWL, &grad(&[("0", "#E0314A"), (".55", "#9C1230"), ("1", "#4A0614")], true), 150)), pr(flat, 1.0, sc)));
            layers.push(("surface".into(), svg("<ellipse cx=\"256\" cy=\"150\" rx=\"100\" ry=\"14\" fill=\"#FF8A9C\" opacity=\".55\"/>"), pr(flat, 1.0, sc)));
            layers.push(("highlight".into(), svg("<path d=\"M172 84Q166 190 206 262Q178 190 190 84Z\" fill=\"#FFFFFF\" opacity=\".85\"/><path d=\"M338 100Q344 170 322 232\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linecap=\"round\" opacity=\".6\"/>"), pr(flat, 1.0, sc)));
        }
        // B: frosted white glass on burgundy, the wine a translucent rose
        'B' => {
            doc.background = Variants::new(plate([0.80, 0.20, 0.32], [0.36, 0.04, 0.14]));
            let sc = 1.1;
            layers.push(("base".into(), solid(BASE, "#FFFFFF", 6), pr(g(0.8, 0.4), 0.9, sc)));
            layers.push(("stem".into(), solid(STEM, "#FFFFFF", 6), pr(g(0.8, 0.4), 0.9, sc)));
            layers.push(("bowl".into(), solid(BOWL, "#FFFFFF", 16), pr(g(0.8, 0.45), 0.85, sc)));
            layers.push(("wine".into(), svg(&wine(BOWL, &grad(&[("0", "#FF6A86"), ("1", "#C01C44")], false), 160)), pr(g(0.6, 0.15), 0.9, sc)));
            dark = vec![("base", "#E8C9D0", 1.0), ("stem", "#E8C9D0", 1.0), ("bowl", "#FF8FA3", 0.9)];
        }
        // C: bold and chunky: thick round glass on red, a dark wine and bubbles
        'C' => {
            doc.background = Variants::new(plate([0.96, 0.30, 0.34], [0.62, 0.05, 0.20]));
            let sc = 1.08;
            layers.push(("base".into(), solid("M146 442H366", "#FFFFFF", 36), pr(g(0.8, 0.35), 0.95, sc)));
            layers.push(("stem".into(), solid("M236 300H276V430H236Z", "#FFFFFF", 12), pr(g(0.8, 0.35), 0.95, sc)));
            layers.push(("bowl".into(), solid(BOWL_BIG, "#FFFFFF", 30), pr(g(0.8, 0.4), 0.95, sc)));
            layers.push(("wine".into(), svg(&wine(BOWL_BIG, &grad(&[("0", "#8E1230"), ("1", "#4A0618")], false), 170)), pr(g(0.5, 0.0), 1.0, sc)));
            layers.push(("bubbles".into(), svg("<circle cx=\"230\" cy=\"250\" r=\"13\" fill=\"#FFFFFF\" opacity=\".7\"/><circle cx=\"282\" cy=\"222\" r=\"9\" fill=\"#FFFFFF\" opacity=\".6\"/><circle cx=\"262\" cy=\"270\" r=\"7\" fill=\"#FFFFFF\" opacity=\".5\"/>"), pr(flat, 1.0, sc)));
            dark = vec![("base", "#FF6B78", 1.0), ("stem", "#FF6B78", 1.0), ("bowl", "#FF8F9A", 1.0), ("wine", "#6A0A20", 1.0)];
        }
        // D: the glass tilts and splashes, on rose gold
        'D' => {
            doc.background = Variants::new(plate([1.0, 0.76, 0.68], [0.86, 0.32, 0.44]));
            let tilt = |inner: &str| svg(&format!("<g transform=\"rotate(-24 256 256) translate(0 6)\">{inner}</g>"));
            let sc = 1.0;
            layers.push(("base".into(), tilt(&format!("<path d=\"{BASE}\" fill=\"#FFFFFF\"/>")), pr(g(0.8, 0.4), 0.9, sc)));
            layers.push(("stem".into(), tilt(&format!("<path d=\"{STEM}\" fill=\"#FFFFFF\"/>")), pr(g(0.8, 0.4), 0.9, sc)));
            layers.push(("bowl".into(), tilt(&format!("<path d=\"{BOWL}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"14\" stroke-linejoin=\"round\"/>")), pr(g(0.8, 0.45), 0.85, sc)));
            layers.push(("wine".into(), tilt(&wine(BOWL, &grad(&[("0", "#E8294F"), ("1", "#7A0C26")], false), 170)), pr(flat, 1.0, sc)));
            layers.push(("splash".into(), svg("<path d=\"M96 118Q118 70 160 74Q150 108 120 126Q104 134 96 118Z\" fill=\"#C0143C\"/><circle cx=\"84\" cy=\"176\" r=\"16\" fill=\"#C0143C\"/><circle cx=\"130\" cy=\"46\" r=\"12\" fill=\"#C0143C\"/><circle cx=\"58\" cy=\"128\" r=\"9\" fill=\"#C0143C\"/>"), pr(g(0.6, 0.1), 0.95, 1.0)));
            dark = vec![("base", "#FFC1B5", 1.0), ("stem", "#FFC1B5", 1.0), ("bowl", "#FFD6CE", 0.9)];
        }
        // E: a neon glass on near black, outlined in pink and orange light
        'E' => {
            doc.background = Variants::new(plate([0.18, 0.10, 0.20], [0.02, 0.01, 0.05]));
            let neon = "<defs><linearGradient id=\"n\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FF4FA0\"/><stop offset=\"1\" stop-color=\"#FF9A3C\"/></linearGradient></defs>";
            layers.push(("halo".into(), svg(&format!("<defs><filter id=\"b\" x=\"-30%\" y=\"-30%\" width=\"160%\" height=\"160%\"><feGaussianBlur stdDeviation=\"22\"/></filter><linearGradient id=\"n\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FF4FA0\"/><stop offset=\"1\" stop-color=\"#FF9A3C\"/></linearGradient></defs><g filter=\"url(#b)\" opacity=\".7\"><path d=\"{BOWL}\" fill=\"none\" stroke=\"url(#n)\" stroke-width=\"26\"/><path d=\"M256 306V430M160 446H352\" stroke=\"url(#n)\" stroke-width=\"26\" stroke-linecap=\"round\"/></g>")), pr(flat, 1.0, 1.06)));
            layers.push(("wine".into(), svg(&wine(BOWL, &grad(&[("0", "#FF4FA0"), ("1", "#7A1060")], false), 160)), pr(flat, 0.75, 1.06)));
            layers.push(("outline".into(), svg(&format!("{neon}<g fill=\"none\" stroke=\"url(#n)\" stroke-width=\"16\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{BOWL}\"/><path d=\"M256 306V430M160 446H352\"/></g><path d=\"M180 96Q176 170 204 232\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linecap=\"round\" opacity=\".8\"/>")), pr(flat, 1.0, 1.06)));
        }
        // F: white glass on purple with a grape badge: wine from grapes
        'F' => {
            doc.background = Variants::new(plate([0.58, 0.36, 0.90], [0.22, 0.08, 0.54]));
            let sc = 1.02;
            layers.push(("base".into(), solid(BASE, "#FFFFFF", 6), pr(g(0.8, 0.4), 0.9, sc)));
            layers.push(("stem".into(), solid(STEM, "#FFFFFF", 6), pr(g(0.8, 0.4), 0.9, sc)));
            layers.push(("bowl".into(), solid(BOWL, "#FFFFFF", 16), pr(g(0.8, 0.45), 0.85, sc)));
            layers.push(("wine".into(), svg(&wine(BOWL, &grad(&[("0", "#D0286A"), ("1", "#6A0C3C")], false), 160)), pr(g(0.6, 0.15), 0.95, sc)));
            layers.push(("badge".into(), svg("<circle cx=\"398\" cy=\"392\" r=\"84\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.55), 0.85, 1.0)));
            layers.push(("grapes".into(), svg("<g fill=\"#6A2BC8\"><circle cx=\"372\" cy=\"380\" r=\"21\"/><circle cx=\"414\" cy=\"380\" r=\"21\"/><circle cx=\"393\" cy=\"414\" r=\"21\"/></g><path d=\"M393 360Q398 336 420 330\" fill=\"none\" stroke=\"#2E8B4A\" stroke-width=\"9\" stroke-linecap=\"round\"/><path d=\"M400 340Q424 322 440 338Q420 354 400 340Z\" fill=\"#3FB05A\"/>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("base", "#C9A8FF", 1.0), ("stem", "#C9A8FF", 1.0), ("bowl", "#E0CCFF", 0.9), ("badge", "#3A1A7A", 0.9)];
        }
        _ => unreachable!(),
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &dark);
    doc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "save") {
        let doc = build(args[3].chars().next().unwrap());
        match icondoc::save_generated(&doc).unwrap() { true => println!("saved"), false => eprintln!("edited since, not overwritten (see icons-proposed/)") }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let n = 200u32;
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCDEF".into()).chars().collect();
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
