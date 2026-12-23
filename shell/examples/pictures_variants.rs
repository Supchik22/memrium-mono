//! Alternative drawings of the Memrium Pictures (gallery) icon, never saved unless `save <A-D>`;
//! `pictures_variants <sheet.png> [save A|B|C|D]`.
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


fn teal() -> Background {
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: [0.16, 0.84, 0.82], bottom: [0.04, 0.46, 0.66], glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() } }
}
fn white() -> Background {
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: [0.99, 0.99, 0.99], bottom: [0.894, 0.902, 0.894], glass: Glass { enabled: true, specular: 1.0, shadow_amount: 0.4, ..Glass::default() } }
}
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new("memrium-pictures");
    doc.margin = 0.0;
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    let pr = |gl: Glass, op: f32, scale: f32, off: [f32; 2]| Props { glass: gl, opacity: op, scale, offset: off, ..Props::default() };
    match v {
        // A: a stack of two tilted photos
        'A' => {
            doc.background = Variants::new(teal());
            layers.push(("back photo".into(), svg("<g transform=\"rotate(-12 256 256)\"><rect x=\"110\" y=\"96\" width=\"290\" height=\"290\" rx=\"46\" fill=\"#FFFFFF\"/></g>"), pr(g(0.7, 0.5), 0.5, 1.08, [0.0; 2])));
            layers.push(("front photo".into(), svg("<g transform=\"rotate(8 256 256)\"><rect x=\"108\" y=\"120\" width=\"296\" height=\"290\" rx=\"46\" fill=\"#FFFFFF\"/></g>"), pr(g(0.8, 0.4), 0.75, 1.08, [0.0; 2])));
            layers.push(("hills".into(), svg("<g transform=\"rotate(8 256 256)\"><path d=\"M130 370V330L216 250L270 304L316 262L384 330V370Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"26\" stroke-linejoin=\"round\"/></g>"), pr(g(0.7, 0.15), 0.98, 1.08, [0.0; 2])));
            layers.push(("sun".into(), svg("<circle cx=\"320\" cy=\"196\" r=\"30\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.2), 0.98, 1.08, [0.0; 2])));
            dark = vec![("back photo", "#0F6E80", 1.0), ("front photo", "#168798", 1.0), ("hills", "#2FD6A0", 1.0), ("sun", "#FFD23F", 1.0)];
        }
        // B: an instant photo (white card, thick bottom border)
        'B' => {
            doc.background = Variants::new(teal());
            layers.push(("card".into(), svg("<g transform=\"rotate(-7 256 256)\"><rect x=\"112\" y=\"68\" width=\"288\" height=\"376\" rx=\"34\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.3), 0.92, 1.05, [0.0; 2])));
            layers.push(("picture".into(), svg("<g transform=\"rotate(-7 256 256)\"><rect x=\"138\" y=\"94\" width=\"236\" height=\"236\" rx=\"18\" fill=\"#1F9FB8\"/><path d=\"M138 330V280L214 206L262 254L302 214L374 286V330Z\" fill=\"#0E6C85\"/><circle cx=\"318\" cy=\"150\" r=\"26\" fill=\"#FFD23F\"/></g>"), pr(Glass { enabled: false, ..Glass::default() }, 1.0, 1.05, [0.0; 2])));
            dark = vec![("card", "#E8EEF0", 1.0)];
        }
        // C: Apple Photos style pinwheel of eight petals on a white plate
        'C' => {
            doc.background = Variants::new(white());
            let cols = ["#FF5A5F", "#FF9F1C", "#FFD60A", "#9BE02F", "#2FD16A", "#25C7E8", "#3B82F6", "#A855F7"];
            for (k, c) in cols.iter().enumerate() {
                let body = format!("<g transform=\"rotate({} 256 256)\"><ellipse cx=\"256\" cy=\"158\" rx=\"56\" ry=\"96\" fill=\"{c}\"/></g>", k as f32 * 45.0);
                layers.push((format!("petal {k}"), svg(&body), pr(g(0.5, 0.0), 0.82, 1.0, [0.0; 2])));
            }
        }
        // D: a 2x2 gallery grid
        _ => {
            doc.background = Variants::new(teal());
            let tiles = [(92, 92, 0.95, "tile 1"), (264, 92, 0.7, "tile 2"), (92, 264, 0.7, "tile 3"), (264, 264, 0.95, "tile 4")];
            for (x, y, op, n) in tiles {
                layers.push((n.into(), svg(&format!("<rect x=\"{x}\" y=\"{y}\" width=\"156\" height=\"156\" rx=\"38\" fill=\"#FFFFFF\"/>")), pr(g(0.8, 0.35), op, 1.08, [0.0; 2])));
            }
            layers.push(("sun".into(), svg("<circle cx=\"170\" cy=\"170\" r=\"30\" fill=\"#FFD23F\"/>"), pr(g(0.5, 0.0), 1.0, 1.08, [0.0; 2])));
            layers.push(("hills".into(), svg("<path d=\"M290 400V372L334 326L362 354L384 332L404 352V400Z\" fill=\"#2AB6B0\" stroke=\"#2AB6B0\" stroke-width=\"14\" stroke-linejoin=\"round\"/>"), pr(g(0.5, 0.0), 1.0, 1.08, [0.0; 2])));
            dark = vec![("tile 1", "#168798", 1.0), ("tile 2", "#0F6E80", 1.0), ("tile 3", "#0F6E80", 1.0), ("tile 4", "#168798", 1.0)];
        }
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    if !dark.is_empty() { darken(&mut doc, &dark); }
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
    let looks = [Appearance::Default, Appearance::Dark, Appearance::TintedLight];
    let n = 256u32;
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, n * 3 + 80, image::Rgba([70, 80, 100, 255]));
    for (k, v) in ['A', 'B', 'C', 'D'].iter().enumerate() {
        let doc = build(*v);
        for (j, look) in looks.iter().enumerate() {
            let img = r.render(&doc, *look, n);
            image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20 + j as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
