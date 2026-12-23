//! Alternative drawings of the Memrium Files icon, never saved unless `save <A-D>`;
//! `files_variants <sheet.png> [save A|B|C|D]`.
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
const FOLDER_BACK: &str = "M70 150Q70 104 116 104H196Q216 104 228 120L246 144H396Q442 144 442 190V380Q442 426 396 426H116Q70 426 70 380Z";
const FOLDER_FRONT: &str = "M70 230Q70 190 112 190H400Q442 190 442 232V382Q442 426 398 426H114Q70 426 70 382Z";

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new("memrium-files");
    doc.margin = 0.0;
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let path = |d: &str, fill: &str| svg(&format!("<path d=\"{d}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"));
    match v {
        // A: blue folder like macOS, orange kept out
        'A' => {
            doc.background = Variants::new(plate([0.40, 0.72, 1.0], [0.10, 0.36, 0.86]));
            layers.push(("back".into(), path(FOLDER_BACK, "#FFFFFF"), pr(g(0.6, 0.4), 0.55, 1.02)));
            layers.push(("sheet".into(), svg("<rect x=\"112\" y=\"150\" width=\"288\" height=\"120\" rx=\"20\" fill=\"#FFFFFF\"/>"), pr(g(0.6, 0.2), 0.9, 1.02)));
            layers.push(("front".into(), path(FOLDER_FRONT, "#FFFFFF"), pr(g(0.9, 0.35), 0.82, 1.02)));
            dark = vec![("back", "#2B6FD6", 1.0), ("sheet", "#E8F0FF", 0.97), ("front", "#5AA2FF", 1.0)];
        }
        // B: yellow folder (classic) on a dark slate plate
        'B' => {
            doc.background = Variants::new(plate([0.46, 0.50, 0.60], [0.16, 0.18, 0.27]));
            layers.push(("back".into(), path(FOLDER_BACK, "#E8A317"), pr(Glass { enabled: false, ..Glass::default() }, 1.0, 1.02)));
            layers.push(("sheet".into(), svg("<rect x=\"112\" y=\"150\" width=\"288\" height=\"120\" rx=\"20\" fill=\"#FFFFFF\"/>"), pr(g(0.6, 0.2), 0.95, 1.02)));
            layers.push(("front".into(), path(FOLDER_FRONT, "#FFC83D"), pr(g(0.7, 0.1), 1.0, 1.02)));
        }
        // C: two folders side by side as tabs/panes (a file manager with two panels)
        'C' => {
            doc.background = Variants::new(plate([1.0, 0.74, 0.22], [0.96, 0.42, 0.10]));
            layers.push(("pane left".into(), svg("<rect x=\"64\" y=\"96\" width=\"186\" height=\"320\" rx=\"46\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.4), 0.6, 1.02)));
            layers.push(("pane right".into(), svg("<rect x=\"262\" y=\"96\" width=\"186\" height=\"320\" rx=\"46\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.35), 0.9, 1.02)));
            layers.push(("lines".into(), svg("<g fill=\"#F08A00\"><rect x=\"296\" y=\"142\" width=\"118\" height=\"26\" rx=\"13\"/><rect x=\"296\" y=\"196\" width=\"118\" height=\"26\" rx=\"13\"/><rect x=\"296\" y=\"250\" width=\"118\" height=\"26\" rx=\"13\"/><rect x=\"296\" y=\"304\" width=\"80\" height=\"26\" rx=\"13\"/></g><path d=\"M98 160Q98 144 114 144H134Q142 144 147 150L154 158H202Q218 158 218 174V264Q218 280 202 280H114Q98 280 98 264Z\" fill=\"#F08A00\"/>"), pr(g(0.4, 0.0), 1.0, 1.02)));
            dark = vec![("pane left", "#8A4B08", 1.0), ("pane right", "#FFC233", 1.0), ("lines", "#1A1205", 1.0)];
        }
        // E: the orange folder with a blue "open" badge
        'E' => {
            doc.background = Variants::new(plate([1.0, 0.74, 0.22], [0.96, 0.42, 0.10]));
            layers.push(("back".into(), path(FOLDER_BACK, "#FFFFFF"), pr(g(0.6, 0.4), 0.55, 1.02)));
            layers.push(("front".into(), path(FOLDER_FRONT, "#FFFFFF"), pr(g(0.9, 0.35), 0.85, 1.02)));
            layers.push(("badge".into(), svg("<circle cx=\"382\" cy=\"380\" r=\"92\" fill=\"#2F7BFF\"/>"), pr(g(0.9, 0.3), 1.0, 1.0)));
            layers.push(("arrow".into(), svg("<path d=\"M346 380H412M386 350L416 380L386 410\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"22\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), pr(g(0.4, 0.0), 1.0, 1.0)));
            dark = vec![("back", "#D98A00", 1.0), ("front", "#FFC233", 1.0)];
        }
        // F: three folders in a cascade on indigo
        'F' => {
            doc.background = Variants::new(plate([0.62, 0.52, 1.0], [0.28, 0.20, 0.78]));
            for (k, (dy, op)) in [(0.0f32, 0.45f32), (52.0, 0.65), (104.0, 0.92)].iter().enumerate() {
                let body = format!("<g transform=\"translate(0 {})\"><path d=\"M70 120Q70 84 106 84H196Q214 84 224 98L238 116H406Q442 116 442 152V268Q442 304 406 304H106Q70 304 70 268Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>", dy);
                layers.push((format!("folder {k}"), svg(&body), pr(g(0.8, 0.3), *op, 1.0)));
            }
            dark = vec![("folder 0", "#4B3BC0", 1.0), ("folder 1", "#7A66F0", 1.0), ("folder 2", "#B3A6FF", 1.0)];
        }
        // G: a folder tree
        'G' => {
            doc.background = Variants::new(plate([0.16, 0.84, 0.82], [0.04, 0.46, 0.66]));
            layers.push(("links".into(), svg("<path d=\"M256 190V256M146 256H366M146 256V318M366 256V318\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"20\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), pr(g(0.5, 0.2), 0.85, 1.0)));
            layers.push(("root".into(), svg("<rect x=\"166\" y=\"84\" width=\"180\" height=\"112\" rx=\"34\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.97, 1.0)));
            layers.push(("left".into(), svg("<rect x=\"68\" y=\"310\" width=\"156\" height=\"110\" rx=\"32\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.3), 0.85, 1.0)));
            layers.push(("right".into(), svg("<rect x=\"288\" y=\"310\" width=\"156\" height=\"110\" rx=\"32\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.3), 0.85, 1.0)));
            dark = vec![("links", "#2FD6C0", 1.0), ("root", "#7FF0E0", 1.0), ("left", "#2AB6B0", 1.0), ("right", "#2AB6B0", 1.0)];
        }
        // H: a bold gradient folder on a white plate
        'H' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            layers.push(("back".into(), path(FOLDER_BACK, "#F59B0B"), pr(Glass { enabled: false, ..Glass::default() }, 1.0, 1.06)));
            layers.push(("sheet".into(), svg("<rect x=\"112\" y=\"150\" width=\"288\" height=\"120\" rx=\"20\" fill=\"#FFFFFF\"/>"), pr(g(0.3, 0.0), 1.0, 1.06)));
            layers.push(("front".into(), svg("<defs><linearGradient id=\"f\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD04A\"/><stop offset=\"1\" stop-color=\"#FF9F1C\"/></linearGradient></defs><path d=\"M70 230Q70 190 112 190H400Q442 190 442 232V382Q442 426 398 426H114Q70 426 70 382Z\" fill=\"url(#f)\"/>"), pr(g(0.7, 0.0), 1.0, 1.06)));
        }
        // I: a folder with three papers sticking out, on coral
        'I' => {
            doc.background = Variants::new(plate([1.0, 0.55, 0.50], [0.86, 0.20, 0.30]));
            layers.push(("back".into(), path(FOLDER_BACK, "#FFFFFF"), pr(g(0.6, 0.4), 0.55, 1.02)));
            layers.push(("paper 1".into(), svg("<g transform=\"rotate(-9 190 200)\"><rect x=\"120\" y=\"80\" width=\"150\" height=\"190\" rx=\"20\" fill=\"#FFFFFF\"/></g>"), pr(g(0.6, 0.2), 0.8, 1.02)));
            layers.push(("paper 2".into(), svg("<g transform=\"rotate(8 330 200)\"><rect x=\"250\" y=\"72\" width=\"150\" height=\"200\" rx=\"20\" fill=\"#FFFFFF\"/></g>"), pr(g(0.6, 0.2), 0.95, 1.02)));
            layers.push(("front".into(), path(FOLDER_FRONT, "#FFFFFF"), pr(g(0.9, 0.35), 0.85, 1.02)));
            dark = vec![("back", "#B8283A", 1.0), ("paper 1", "#FFD0CC", 0.9), ("paper 2", "#FFF0EE", 1.0), ("front", "#FF6B6B", 1.0)];
        }
        // J: four small folders in a grid on graphite
        'J' => {
            doc.background = Variants::new(plate([0.50, 0.52, 0.58], [0.18, 0.19, 0.24]));
            let cell = |x: i32, y: i32, n: &str, op: f32| (n.to_string(), svg(&format!("<g transform=\"translate({x} {y})\"><path d=\"M0 40Q0 14 26 14H66Q78 14 85 24L92 32H130Q156 32 156 58V120Q156 146 130 146H26Q0 146 0 120Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linejoin=\"round\"/></g>")), pr(g(0.8, 0.3), op, 1.04));
            layers.push(cell(88, 92, "f1", 0.95));
            layers.push(cell(268, 92, "f2", 0.7));
            layers.push(cell(88, 262, "f3", 0.7));
            layers.push(cell(268, 262, "f4", 0.95));
            dark = vec![("f1", "#FFC233", 1.0), ("f2", "#E08A00", 1.0), ("f3", "#E08A00", 1.0), ("f4", "#FFC233", 1.0)];
        }
        // K: a document page with a folded corner and a folder badge, on slate-blue
        'K' => {
            doc.background = Variants::new(plate([0.42, 0.62, 0.90], [0.18, 0.30, 0.66]));
            layers.push(("page".into(), svg("<path d=\"M120 84Q120 56 148 56H292L392 156V404Q392 440 356 440H156Q120 440 120 404Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.75, 1.0)));
            layers.push(("fold".into(), svg("<path d=\"M292 56V132Q292 156 316 156H392Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.2), 0.95, 1.0)));
            layers.push(("lines".into(), svg("<g fill=\"#FFFFFF\"><rect x=\"168\" y=\"210\" width=\"176\" height=\"22\" rx=\"11\"/><rect x=\"168\" y=\"256\" width=\"140\" height=\"22\" rx=\"11\"/></g>"), pr(g(0.5, 0.0), 0.85, 1.0)));
            layers.push(("badge".into(), svg("<path d=\"M236 340Q236 314 262 314H300Q312 314 319 324L326 332H382Q408 332 408 358V412Q408 438 382 438H262Q236 438 236 412Z\" fill=\"#FFB52E\" stroke=\"#FFB52E\" stroke-width=\"8\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            dark = vec![("page", "#4A6FB8", 1.0), ("fold", "#8FB0F0", 1.0), ("lines", "#B8CCF5", 1.0)];
        }
        // L: Apple Files style: blue folder on a white plate
        'L' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            layers.push(("back".into(), svg("<defs><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#4FA3FF\"/><stop offset=\"1\" stop-color=\"#1E6FEA\"/></linearGradient></defs><path d=\"M70 150Q70 104 116 104H196Q216 104 228 120L246 144H396Q442 144 442 190V380Q442 426 396 426H116Q70 426 70 380Z\" fill=\"url(#b)\"/>"), pr(Glass { enabled: false, ..Glass::default() }, 1.0, 1.06)));
            layers.push(("front".into(), svg("<defs><linearGradient id=\"f\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#7DBBFF\"/><stop offset=\"1\" stop-color=\"#2F80F5\"/></linearGradient></defs><path d=\"M70 230Q70 190 112 190H400Q442 190 442 232V382Q442 426 398 426H114Q70 426 70 382Z\" fill=\"url(#f)\"/>"), pr(g(0.7, 0.0), 1.0, 1.06)));
        }
        // D: a filing drawer (cabinet) with two open handles
        'D' => {
            doc.background = Variants::new(plate([0.55, 0.85, 0.50], [0.10, 0.55, 0.40]));
            layers.push(("cabinet".into(), svg("<rect x=\"98\" y=\"72\" width=\"316\" height=\"368\" rx=\"56\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.6, 1.02)));
            layers.push(("drawer 1".into(), svg("<rect x=\"128\" y=\"104\" width=\"256\" height=\"148\" rx=\"32\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.25), 0.95, 1.02)));
            layers.push(("drawer 2".into(), svg("<rect x=\"128\" y=\"268\" width=\"256\" height=\"140\" rx=\"32\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.25), 0.95, 1.02)));
            layers.push(("handles".into(), svg("<rect x=\"206\" y=\"158\" width=\"100\" height=\"30\" rx=\"15\" fill=\"#1E9B6E\"/><rect x=\"206\" y=\"320\" width=\"100\" height=\"30\" rx=\"15\" fill=\"#1E9B6E\"/>"), pr(g(0.4, 0.0), 1.0, 1.02)));
            dark = vec![("cabinet", "#157A55", 1.0), ("drawer 1", "#7ED957", 1.0), ("drawer 2", "#5BC27A", 1.0), ("handles", "#06281C", 1.0)];
        }
        _ => unreachable!(),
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
    for (k, v) in std::env::var("VARS").unwrap_or("ABCD".into()).chars().collect::<Vec<_>>().iter().enumerate() {
        let doc = build(*v);
        for (j, look) in looks.iter().enumerate() {
            let img = r.render(&doc, *look, n);
            image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20 + j as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
