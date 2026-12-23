//! Alternative drawings of the Memrium Monitor (system monitor) icon, never saved unless `save <A-F>`;
//! `monitor_variants <sheet.png> [save A|B|C|D]`.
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



fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new("memrium-monitor");
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    match v {
        // A: a pulse line on a card, on green
        'A' => {
            doc.background = Variants::new(plate([0.40, 0.88, 0.50], [0.06, 0.52, 0.36]));
            layers.push(("card".into(), svg("<rect x=\"56\" y=\"104\" width=\"400\" height=\"304\" rx=\"72\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.45, 1.0)));
            layers.push(("pulse".into(), svg("<path d=\"M92 300H168L212 190L270 370L326 168L366 300H420\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"34\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.3), 0.98, 1.0)));
            dark = vec![("card", "#15704A", 1.0), ("pulse", "#5BFF9A", 1.0)];
        }
        // B: rising bars that turn from green to red
        'B' => {
            doc.background = Variants::new(plate([0.62, 0.44, 1.0], [0.28, 0.14, 0.70]));
            let hs = [110, 190, 150, 250, 330];
            for (k, h) in hs.iter().enumerate() {
                let x = 82 + k * 70;
                layers.push((format!("bar {k}"), svg(&format!("<rect x=\"{x}\" y=\"{}\" width=\"54\" height=\"{h}\" rx=\"27\" fill=\"#FFFFFF\"/>", 420 - h)), pr(g(0.8, 0.3), 0.5 + 0.12 * k as f32, 1.0)));
            }
            dark = vec![("bar 0", "#3FE07A", 1.0), ("bar 1", "#9BE02F", 1.0), ("bar 2", "#FFD60A", 1.0), ("bar 3", "#FF9F1C", 1.0), ("bar 4", "#FF4F5A", 1.0)];
        }
        // C: a gauge with a needle
        'C' => {
            doc.background = Variants::new(plate([0.34, 0.46, 0.70], [0.06, 0.10, 0.26]));
            layers.push(("track".into(), svg("<path d=\"M100 380A160 160 0 1 1 412 380\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"44\" stroke-linecap=\"round\"/>"), pr(g(0.7, 0.3), 0.35, 1.0)));
            layers.push(("value".into(), svg("<path d=\"M100 380A160 160 0 1 1 412 380\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"44\" stroke-linecap=\"round\" stroke-dasharray=\"520 900\"/>"), pr(g(0.8, 0.3), 0.97, 1.0)));
            layers.push(("needle".into(), svg("<path d=\"M256 300L336 196L274 316Z\" fill=\"#FF9F1C\" stroke=\"#FF9F1C\" stroke-width=\"14\" stroke-linejoin=\"round\"/><circle cx=\"256\" cy=\"300\" r=\"38\" fill=\"#FF9F1C\"/><circle cx=\"256\" cy=\"300\" r=\"14\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            dark = vec![("track", "#3A4A78", 1.0), ("value", "#5BFF9A", 1.0)];
        }
        // D: a display with a two-line graph (like Activity Monitor)
        'D' => {
            doc.background = Variants::new(plate([0.56, 0.60, 0.70], [0.16, 0.18, 0.28]));
            layers.push(("stand".into(), svg("<rect x=\"220\" y=\"350\" width=\"72\" height=\"60\" rx=\"10\" fill=\"#FFFFFF\"/><rect x=\"156\" y=\"394\" width=\"200\" height=\"36\" rx=\"18\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.3), 0.8, 1.0)));
            layers.push(("screen".into(), svg("<rect x=\"56\" y=\"80\" width=\"400\" height=\"288\" rx=\"52\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.97, 1.0)));
            layers.push(("graph".into(), svg("<g fill=\"none\" stroke-width=\"22\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M100 290L172 220L226 262L290 164L352 226L412 130\" stroke=\"#25C26A\"/><path d=\"M100 320L172 300L226 306L290 266L352 290L412 250\" stroke=\"#FF7A1A\"/></g>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("screen", "#14161F", 1.0), ("stand", "#8A93A8", 1.0)];
        }
        // E: three activity rings
        'E' => {
            doc.background = Variants::new(plate([0.22, 0.22, 0.28], [0.03, 0.03, 0.06]));
            let rings = [(170.0f32, "#FF3B5C", 820.0f32), (118.0, "#7BE03A", 520.0), (66.0, "#25C7F0", 300.0)];
            for (k, (r, c, d)) in rings.iter().enumerate() {
                let circ = 2.0 * std::f32::consts::PI * r;
                layers.push((format!("track {k}"), svg(&format!("<circle cx=\"256\" cy=\"256\" r=\"{r}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"46\"/>")), pr(flat, 0.28, 1.0)));
                layers.push((format!("ring {k}"), svg(&format!("<circle cx=\"256\" cy=\"256\" r=\"{r}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"46\" stroke-linecap=\"round\" stroke-dasharray=\"{} {}\" transform=\"rotate(-90 256 256)\"/>", d.min(circ - 10.0), circ)), pr(g(0.8, 0.0), 1.0, 1.0)));
            }
        }
        // F: a processor chip with pins
        _ => {
            doc.background = Variants::new(plate([0.34, 0.66, 1.0], [0.10, 0.28, 0.80]));
            layers.push(("pins".into(), svg("<g fill=\"#FFFFFF\"><rect x=\"170\" y=\"74\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"170\" y=\"378\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"228\" y=\"74\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"228\" y=\"378\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"286\" y=\"74\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"286\" y=\"378\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"344\" y=\"74\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"344\" y=\"378\" width=\"24\" height=\"60\" rx=\"12\"/><rect x=\"74\" y=\"170\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"378\" y=\"170\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"74\" y=\"228\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"378\" y=\"228\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"74\" y=\"286\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"378\" y=\"286\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"74\" y=\"344\" width=\"60\" height=\"24\" rx=\"12\"/><rect x=\"378\" y=\"344\" width=\"60\" height=\"24\" rx=\"12\"/></g>"), pr(g(0.7, 0.2), 0.85, 1.0)));
            layers.push(("chip".into(), svg("<rect x=\"120\" y=\"120\" width=\"272\" height=\"272\" rx=\"60\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.95, 1.0)));
            layers.push(("core".into(), svg("<rect x=\"184\" y=\"184\" width=\"144\" height=\"144\" rx=\"34\" fill=\"#2A62D8\"/><path d=\"M208 270L236 244L256 262L286 226\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"14\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), pr(g(0.6, 0.0), 1.0, 1.0)));
            dark = vec![("pins", "#4A7AD0", 1.0), ("chip", "#7AA8FF", 1.0), ("core", "#0A1A40", 1.0)];
        }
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
        let mut doc = build(args[3].chars().next().unwrap());
        if let Ok(n) = std::env::var("RENAME") { doc.name = n; }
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
