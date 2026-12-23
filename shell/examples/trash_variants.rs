//! Alternative drawings of the trash bin icons (`user-trash` empty, `user-trash-full`), `trash_variants <sheet.png> [save <A-F>]` (E and F are in the 3D modeled style);
//! `trash_variants <sheet.png> [save A|B|C|D]`.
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



const BODY: &str = "M140 196H372L352 418Q349 444 323 444H189Q163 444 160 418Z";

fn build(v: char, full: bool) -> IconDoc {
    let mut doc = IconDoc::new(if full { "user-trash-full" } else { "user-trash" });
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    let papers = |l: &mut Vec<(String, String, Props)>, y: i32, s: f32| {
        l.push(("paper 1".into(), svg(&format!("<g transform=\"rotate(-12 220 160)\"><rect x=\"158\" y=\"{y}\" width=\"112\" height=\"180\" rx=\"22\" fill=\"#FFFFFF\"/></g>")), pr(g(0.6, 0.2), 0.8, s)));
        l.push(("paper 2".into(), svg(&format!("<g transform=\"rotate(10 300 150)\"><rect x=\"244\" y=\"{}\" width=\"112\" height=\"190\" rx=\"22\" fill=\"#FFE9A8\"/></g>", y - 10)), pr(g(0.6, 0.2), 1.0, s)));
    };
    match v {
        // A: a wire-mesh bin
        'A' => {
            doc.background = Variants::new(plate([0.30, 0.78, 0.74], [0.06, 0.40, 0.52]));
            if full { papers(&mut layers, 70, 1.16); }
            layers.push(("body".into(), svg(&format!("<path d=\"{BODY}\" fill=\"#FFFFFF\"/>")), pr(g(0.8, 0.5), 0.45, 1.16)));
            let mut mesh = String::new();
            for k in 0..6 { let x = 168 + k * 36; mesh += &format!("<line x1=\"{x}\" y1=\"200\" x2=\"{x}\" y2=\"440\"/>"); }
            for k in 0..5 { let y = 230 + k * 48; mesh += &format!("<line x1=\"140\" y1=\"{y}\" x2=\"372\" y2=\"{y}\"/>"); }
            layers.push(("mesh".into(), svg(&format!("<clipPath id=\"c\"><path d=\"{BODY}\"/></clipPath><g clip-path=\"url(#c)\" stroke=\"#FFFFFF\" stroke-width=\"11\" stroke-linecap=\"round\">{mesh}</g>")), pr(g(0.5, 0.0), 0.95, 1.16)));
            layers.push(("rim".into(), svg("<rect x=\"112\" y=\"150\" width=\"288\" height=\"58\" rx=\"29\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.97, 1.16)));
            dark = vec![("body", "#6BA8C0", 0.6), ("mesh", "#BFE8F0", 1.0), ("rim", "#E6F6FA", 1.0), ("paper 1", "#E8EEFA", 0.95), ("paper 2", "#FFD866", 1.0)];
        }
        // B: a blue-grey bin on a white plate
        'B' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            if full { papers(&mut layers, 70, 1.16); }
            layers.push(("body".into(), svg(&format!("<defs><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#9DB0D0\"/><stop offset=\"1\" stop-color=\"#5E73A0\"/></linearGradient></defs><path d=\"{BODY}\" fill=\"url(#b)\" stroke=\"url(#b)\" stroke-width=\"14\" stroke-linejoin=\"round\"/>")), pr(flat, 1.0, 1.16)));
            layers.push(("slats".into(), svg("<g fill=\"#FFFFFF\"><rect x=\"198\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/><rect x=\"246\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/><rect x=\"294\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/></g>"), pr(g(0.3, 0.0), 0.85, 1.16)));
            layers.push(("lid".into(), svg("<rect x=\"112\" y=\"122\" width=\"288\" height=\"60\" rx=\"30\" fill=\"#B9C8E2\"/>"), pr(g(0.8, 0.0), 1.0, 1.16)));
        }
        // C: a round bin seen from slightly above
        'C' => {
            doc.background = Variants::new(plate([0.74, 0.52, 1.0], [0.40, 0.20, 0.80]));
            layers.push(("body".into(), svg("<path d=\"M124 180Q124 170 136 170H376Q388 170 388 180L362 412Q356 456 312 456H200Q156 456 150 412Z\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.85, 1.1)));
            layers.push(("inside".into(), svg("<ellipse cx=\"256\" cy=\"176\" rx=\"130\" ry=\"44\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.2), 0.97, 1.1)));
            layers.push(("hole".into(), svg("<ellipse cx=\"256\" cy=\"182\" rx=\"108\" ry=\"30\" fill=\"#5B2AA8\"/>"), pr(flat, 0.9, 1.1)));
            if full { papers(&mut layers, 60, 1.1); }
            layers.push(("slats".into(), svg("<g fill=\"#7A4FD0\"><rect x=\"196\" y=\"262\" width=\"22\" height=\"140\" rx=\"11\"/><rect x=\"245\" y=\"262\" width=\"22\" height=\"140\" rx=\"11\"/><rect x=\"294\" y=\"262\" width=\"22\" height=\"140\" rx=\"11\"/></g>"), pr(g(0.3, 0.0), 0.9, 1.1)));
            dark = vec![("body", "#A07CFF", 1.0), ("inside", "#C9B4F5", 1.0), ("slats", "#1A0F33", 1.0), ("paper 1", "#E8EEFA", 0.95), ("paper 2", "#FFD866", 1.0)];
        }
        // D: a chunky white bin on red
        'D' => {
            doc.background = Variants::new(plate([1.0, 0.50, 0.46], [0.78, 0.12, 0.24]));
            if full { papers(&mut layers, 60, 1.2); }
            layers.push(("body".into(), svg("<path d=\"M122 190H390L368 418Q364 450 332 450H180Q148 450 144 418Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"20\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.92, 1.2)));
            layers.push(("slats".into(), svg("<g fill=\"#D8344A\"><rect x=\"212\" y=\"246\" width=\"34\" height=\"158\" rx=\"17\"/><rect x=\"268\" y=\"246\" width=\"34\" height=\"158\" rx=\"17\"/></g>"), pr(g(0.3, 0.0), 0.9, 1.2)));
            layers.push(("lid".into(), svg("<rect x=\"92\" y=\"118\" width=\"328\" height=\"70\" rx=\"35\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.98, 1.2)));
            dark = vec![("body", "#FF6B6B", 1.0), ("slats", "#1A0508", 1.0), ("lid", "#FFB4B4", 1.0), ("paper 1", "#E8EEFA", 0.95), ("paper 2", "#FFD866", 1.0)];
        }
        // E: a shaded metal can (3D modeled)
        'E' => {
            doc.background = Variants::new(plate([0.66, 0.74, 0.88], [0.24, 0.30, 0.46]));
            let defs = "<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#7D8AA3\"/><stop offset=\".22\" stop-color=\"#E9EEF7\"/><stop offset=\".5\" stop-color=\"#BCC6D8\"/><stop offset=\".8\" stop-color=\"#8C99B2\"/><stop offset=\"1\" stop-color=\"#66738C\"/></linearGradient><linearGradient id=\"r\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#AAB6CC\"/><stop offset=\".3\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#9AA7BF\"/></linearGradient></defs>";
            layers.push(("can".into(), svg(&format!("{defs}<path d=\"M132 176L154 418Q256 478 358 418L380 176Z\" fill=\"url(#h)\"/>")), pr(flat, 1.0, 1.1)));
            layers.push(("ribs".into(), svg("<g fill=\"#3E4A64\" opacity=\".35\"><rect x=\"200\" y=\"236\" width=\"16\" height=\"170\" rx=\"8\"/><rect x=\"248\" y=\"242\" width=\"16\" height=\"176\" rx=\"8\"/><rect x=\"296\" y=\"236\" width=\"16\" height=\"170\" rx=\"8\"/></g>"), pr(flat, 1.0, 1.1)));
            layers.push(("inside".into(), svg("<ellipse cx=\"256\" cy=\"176\" rx=\"126\" ry=\"38\" fill=\"#2C3550\"/>"), pr(flat, 1.0, 1.1)));
            if full { papers(&mut layers, 70, 1.1); }
            layers.push(("rim".into(), svg("<ellipse cx=\"256\" cy=\"176\" rx=\"130\" ry=\"42\" fill=\"none\" stroke=\"url(#r)\" stroke-width=\"16\"/><defs><linearGradient id=\"r\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#AAB6CC\"/><stop offset=\".3\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#9AA7BF\"/></linearGradient></defs>"), pr(g(0.6, 0.0), 1.0, 1.1)));
            layers.push(("gloss".into(), svg("<path d=\"M168 214L184 392Q192 404 204 400L192 214Z\" fill=\"#FFFFFF\" opacity=\".55\"/>"), pr(flat, 1.0, 1.1)));
        }
        // G: a 3D wire basket
        'G' => {
            doc.background = Variants::new(plate([0.62, 0.70, 0.84], [0.20, 0.26, 0.42]));
            let defs = "<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#6F7C95\"/><stop offset=\".25\" stop-color=\"#DDE4F0\"/><stop offset=\".55\" stop-color=\"#AEB9CE\"/><stop offset=\"1\" stop-color=\"#5E6B84\"/></linearGradient></defs>";
            layers.push(("can".into(), svg(&format!("{defs}<path d=\"M132 176L154 418Q256 478 358 418L380 176Z\" fill=\"url(#h)\"/>")), pr(flat, 1.0, 1.1)));
            let mut mesh = String::new();
            for k in 0..8 { let x = 150 + k * 30; mesh += &format!("<line x1=\"{x}\" y1=\"190\" x2=\"{}\" y2=\"470\"/>", 256 + (x - 256) * 78 / 100); }
            for k in 0..4 { let y = 236 + k * 58; mesh += &format!("<path d=\"M130 {y}Q256 {}380 {y}\" fill=\"none\"/>", y + 52).replace("380 ", "382 "); }
            layers.push(("mesh".into(), svg(&format!("<clipPath id=\"c\"><path d=\"M132 176L154 418Q256 478 358 418L380 176Z\"/></clipPath><g clip-path=\"url(#c)\" stroke=\"#33405A\" stroke-width=\"7\" opacity=\".6\">{mesh}</g>")), pr(flat, 1.0, 1.1)));
            layers.push(("inside".into(), svg("<ellipse cx=\"256\" cy=\"176\" rx=\"126\" ry=\"38\" fill=\"#2C3550\"/>"), pr(flat, 1.0, 1.1)));
            if full { papers(&mut layers, 70, 1.1); }
            layers.push(("rim".into(), svg("<ellipse cx=\"256\" cy=\"176\" rx=\"130\" ry=\"42\" fill=\"none\" stroke=\"#E9EEF7\" stroke-width=\"14\"/>"), pr(g(0.6, 0.0), 1.0, 1.1)));
        }
        // H: a glass bin over a blue glow
        'H' => {
            doc.background = Variants::new(plate([0.16, 0.22, 0.44], [0.04, 0.06, 0.20]));
            layers.push(("glow".into(), svg("<circle cx=\"256\" cy=\"330\" r=\"150\" fill=\"#3FA2FF\"/>"), pr(flat, 0.85, 1.0)));
            layers.push(("glow 2".into(), svg("<circle cx=\"170\" cy=\"200\" r=\"90\" fill=\"#FF5FA8\"/>"), pr(flat, 0.8, 1.0)));
            if full { papers(&mut layers, 70, 1.16); }
            layers.push(("body".into(), svg(&format!("<path d=\"{BODY}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"14\" stroke-linejoin=\"round\"/>")), pr(Glass { enabled: true, specular: 1.0, bevel: 0.0, bevel_width: 0.45, blur: 0.5, refraction: 0.8, translucency: 0.7, shadow_amount: 0.3, ..Glass::default() }, 0.55, 1.16)));
            layers.push(("lid".into(), svg("<rect x=\"112\" y=\"122\" width=\"288\" height=\"60\" rx=\"30\" fill=\"#FFFFFF\"/>"), pr(Glass { enabled: true, specular: 1.0, bevel: 0.0, bevel_width: 0.45, blur: 0.4, refraction: 0.7, translucency: 0.6, shadow_amount: 0.3, ..Glass::default() }, 0.7, 1.16)));
            layers.push(("handle".into(), svg("<rect x=\"208\" y=\"74\" width=\"96\" height=\"62\" rx=\"26\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.5), 0.6, 1.16)));
        }
        // I: a white bin on a blue to pink plate
        'I' => {
            doc.background = Variants::new(plate([0.35, 0.85, 1.0], [1.0, 0.45, 0.75]));
            if full { papers(&mut layers, 70, 1.16); }
            layers.push(("body".into(), svg(&format!("<path d=\"{BODY}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"14\" stroke-linejoin=\"round\"/>")), pr(g(0.8, 0.35), 0.93, 1.16)));
            layers.push(("slats".into(), svg("<g fill=\"#E060A8\"><rect x=\"198\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/><rect x=\"246\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/><rect x=\"294\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/></g>"), pr(g(0.3, 0.0), 0.8, 1.16)));
            layers.push(("handle".into(), svg("<rect x=\"208\" y=\"74\" width=\"96\" height=\"62\" rx=\"26\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.3), 0.9, 1.16)));
            layers.push(("lid".into(), svg("<rect x=\"112\" y=\"122\" width=\"288\" height=\"60\" rx=\"30\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.98, 1.16)));
            dark = vec![("body", "#7FD8FF", 1.0), ("slats", "#0A1A30", 1.0), ("handle", "#FF9ED0", 1.0), ("lid", "#FF9ED0", 1.0), ("paper 1", "#E8EEFA", 0.95), ("paper 2", "#FFD866", 1.0)];
        }
        // J: a red pedal bin (3D)
        'J' => {
            doc.background = Variants::new(plate([0.97, 0.90, 0.82], [0.86, 0.76, 0.66]));
            let defs = "<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#B8202F\"/><stop offset=\".28\" stop-color=\"#FF6A6A\"/><stop offset=\".6\" stop-color=\"#E03040\"/><stop offset=\"1\" stop-color=\"#8E1426\"/></linearGradient><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#C82838\"/><stop offset=\".3\" stop-color=\"#FF8A8A\"/><stop offset=\"1\" stop-color=\"#A01A2C\"/></linearGradient></defs>";
            if full { papers(&mut layers, 60, 1.1); }
            layers.push(("body".into(), svg(&format!("{defs}<path d=\"M146 170L166 410Q168 438 196 438H316Q344 438 346 410L366 170Z\" fill=\"url(#h)\" stroke=\"url(#h)\" stroke-width=\"10\" stroke-linejoin=\"round\"/>")), pr(flat, 1.0, 1.1)));
            layers.push(("pedal".into(), svg("<rect x=\"206\" y=\"440\" width=\"100\" height=\"30\" rx=\"15\" fill=\"#3A0E16\"/>"), pr(flat, 1.0, 1.1)));
            let lid = if full { "<g transform=\"translate(40 -40) rotate(-22 386 176)\">" } else { "<g>" };
            layers.push(("lid".into(), svg(&format!("<defs><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#C82838\"/><stop offset=\".3\" stop-color=\"#FF8A8A\"/><stop offset=\"1\" stop-color=\"#A01A2C\"/></linearGradient></defs>{lid}<path d=\"M120 178Q120 98 256 98Q392 98 392 178Z\" fill=\"url(#l)\"/><rect x=\"234\" y=\"72\" width=\"44\" height=\"34\" rx=\"17\" fill=\"#FFB4B4\"/></g>")), pr(g(0.7, 0.0), 1.0, 1.1)));
        }
        // K: a green container with wheels (3D)
        'K' => {
            doc.background = Variants::new(plate([0.72, 0.80, 0.92], [0.34, 0.42, 0.60]));
            let defs = "<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#4FD08A\"/><stop offset=\"1\" stop-color=\"#1E8E5A\"/></linearGradient><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#2FAE72\"/><stop offset=\"1\" stop-color=\"#17734A\"/></linearGradient></defs>";
            if full { papers(&mut layers, 60, 1.1); }
            layers.push(("body".into(), svg(&format!("{defs}<path d=\"M104 190H408L384 410Q380 442 348 442H164Q132 442 128 410Z\" fill=\"url(#h)\" stroke=\"url(#h)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><g fill=\"#0F5A38\" opacity=\".35\"><rect x=\"168\" y=\"232\" width=\"20\" height=\"170\" rx=\"10\"/><rect x=\"246\" y=\"232\" width=\"20\" height=\"170\" rx=\"10\"/><rect x=\"324\" y=\"232\" width=\"20\" height=\"170\" rx=\"10\"/></g><circle cx=\"168\" cy=\"458\" r=\"24\" fill=\"#1B2230\"/><circle cx=\"344\" cy=\"458\" r=\"24\" fill=\"#1B2230\"/>")), pr(flat, 1.0, 1.1)));
            let lid = if full { "<g transform=\"translate(30 -34) rotate(-14 410 170)\">" } else { "<g>" };
            layers.push(("lid".into(), svg(&format!("<defs><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#5FE0A0\"/><stop offset=\"1\" stop-color=\"#23A168\"/></linearGradient></defs>{lid}<rect x=\"88\" y=\"140\" width=\"336\" height=\"58\" rx=\"22\" fill=\"url(#l)\"/></g>")), pr(g(0.7, 0.0), 1.0, 1.1)));
        }
        // L: a bold outline bin on orange
        'L' => {
            doc.background = Variants::new(plate([1.0, 0.78, 0.28], [0.95, 0.46, 0.06]));
            if full { papers(&mut layers, 60, 1.14); }
            layers.push(("outline".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"28\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M148 214H364L346 408Q343 440 313 440H199Q169 440 166 408Z\"/><path d=\"M118 160H394\"/><path d=\"M214 160V122Q214 106 230 106H282Q298 106 298 122V160\"/><path d=\"M212 270V374M256 270V374M300 270V374\"/></g>"), pr(g(0.8, 0.35), 0.95, 1.14)));
            dark = vec![("outline", "#FFB52E", 1.0), ("paper 1", "#E8EEFA", 0.95), ("paper 2", "#FFD866", 1.0)];
        }
        // F: a modeled bin with a hinged lid
        'F' => {
            doc.background = Variants::new(plate([0.40, 0.44, 0.52], [0.12, 0.14, 0.22]));
            let defs = "<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#2F8F6B\"/><stop offset=\".25\" stop-color=\"#5FD9A2\"/><stop offset=\".6\" stop-color=\"#34A97C\"/><stop offset=\"1\" stop-color=\"#1D6A4C\"/></linearGradient><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#8FF0C4\"/><stop offset=\"1\" stop-color=\"#34A97C\"/></linearGradient></defs>";
            layers.push(("bin".into(), svg(&format!("{defs}<path d=\"M128 190L156 424Q158 448 184 448H328Q354 448 356 424L384 190Z\" fill=\"url(#h)\" stroke=\"url(#h)\" stroke-width=\"12\" stroke-linejoin=\"round\"/>")), pr(flat, 1.0, 1.1)));
            layers.push(("symbol".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"22\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\".9\"><path d=\"M214 300L242 256L270 300M270 300H236M300 340L272 384L244 340M244 340H280\"/></g>"), pr(g(0.4, 0.0), 0.75, 1.1)));
            if full { papers(&mut layers, 70, 1.1); }
            layers.push(("lid".into(), svg("<defs><linearGradient id=\"l\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#A8F5D2\"/><stop offset=\"1\" stop-color=\"#3DB88A\"/></linearGradient></defs><rect x=\"98\" y=\"130\" width=\"316\" height=\"64\" rx=\"32\" fill=\"url(#l)\"/>"), pr(g(0.8, 0.0), 1.0, 1.1)));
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
        let v = args[3].chars().next().unwrap();
        for full in [false, true] {
            let doc = build(v, full);
            match icondoc::save_generated(&doc).unwrap() { true => println!("saved {}", doc.name), false => eprintln!("{}: edited since, not overwritten (see icons-proposed/)", doc.name) }
        }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 200u32;
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCDEF".into()).chars().collect();
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, (n + 20) * vs.len() as u32 + 20, image::Rgba([70, 80, 100, 255]));
    for (row, v) in vs.iter().enumerate() {
        let cols = [(false, Appearance::Default), (true, Appearance::Default), (false, Appearance::Dark), (true, Appearance::Dark)];
        for (k, (full, look)) in cols.iter().enumerate() {
            let img = r.render(&build(*v, *full), *look, n);
            image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20 + row as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
