//! Alternative drawings of the Memrium Archive (zip) icon, never saved unless `save <A-D>`;
//! `archive_variants <sheet.png> [save A|B|C|D]`.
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
    let mut doc = IconDoc::new("memrium-archive");
    doc.margin = 0.0;
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    match v {
        // A: a box with a zipper down the middle, on copper
        'A' => {
            doc.background = Variants::new(plate([0.92, 0.66, 0.42], [0.64, 0.36, 0.18]));
            layers.push(("box".into(), svg("<rect x=\"96\" y=\"72\" width=\"320\" height=\"368\" rx=\"64\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.78, 1.02)));
            layers.push(("teeth".into(), svg("<rect x=\"230\" y=\"120\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"256\" y=\"142\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"230\" y=\"164\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"256\" y=\"186\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"230\" y=\"208\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"256\" y=\"230\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"230\" y=\"252\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"256\" y=\"274\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/><rect x=\"230\" y=\"296\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#8A5A2B\"/>"), pr(g(0.3, 0.0), 1.0, 1.02)));
            layers.push(("pull".into(), svg("<rect x=\"226\" y=\"322\" width=\"60\" height=\"84\" rx=\"22\" fill=\"#8A5A2B\"/><rect x=\"244\" y=\"352\" width=\"24\" height=\"34\" rx=\"10\" fill=\"#FFFFFF\"/>"), pr(g(0.5, 0.0), 1.0, 1.02)));
            dark = vec![("box", "#B97A44", 1.0), ("teeth", "#2A1A0C", 1.0), ("pull", "#FFD6A8", 1.0)];
        }
        // B: a page squeezed from both sides (compress arrows), on graphite-green
        'B' => {
            doc.background = Variants::new(plate([0.42, 0.78, 0.62], [0.08, 0.40, 0.34]));
            layers.push(("page".into(), svg("<path d=\"M150 84Q150 56 178 56H278L362 140V404Q362 440 326 440H186Q150 440 150 404Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.85, 1.02)));
            layers.push(("arrows".into(), svg("<g fill=\"none\" stroke=\"#0E7A5F\" stroke-width=\"26\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M86 256H210M168 214L210 256L168 298\"/><path d=\"M426 256H302M344 214L302 256L344 298\"/></g>"), pr(g(0.3, 0.0), 1.0, 1.02)));
            dark = vec![("page", "#3FCB9C", 1.0), ("arrows", "#04261D", 1.0)];
        }
        // C: a document with a zipper (like Apple's Archive Utility), on slate
        'C' => {
            doc.background = Variants::new(plate([0.50, 0.54, 0.64], [0.16, 0.18, 0.28]));
            layers.push(("page".into(), svg("<path d=\"M120 84Q120 56 148 56H292L392 156V404Q392 440 356 440H156Q120 440 120 404Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.35), 0.9, 1.02)));
            layers.push(("fold".into(), svg("<path d=\"M292 56V132Q292 156 316 156H392Z\" fill=\"#C9CED8\" stroke=\"#C9CED8\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.5, 0.0), 1.0, 1.02)));
            layers.push(("teeth".into(), svg("<rect x=\"230\" y=\"150\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"256\" y=\"172\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"230\" y=\"194\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"256\" y=\"216\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"230\" y=\"238\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"256\" y=\"260\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"230\" y=\"282\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"256\" y=\"304\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"230\" y=\"326\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"256\" y=\"348\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"230\" y=\"370\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/><rect x=\"256\" y=\"392\" width=\"26\" height=\"15\" rx=\"5\" fill=\"#555B66\"/>"), pr(g(0.3, 0.0), 1.0, 1.02)));
            layers.push(("pull".into(), svg("<rect x=\"226\" y=\"170\" width=\"60\" height=\"74\" rx=\"22\" fill=\"#FF9F1C\"/><rect x=\"244\" y=\"194\" width=\"24\" height=\"28\" rx=\"10\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.0), 1.0, 1.02)));
            dark = vec![("page", "#7F8DB5", 1.0), ("fold", "#4A5578", 1.0), ("teeth", "#10131C", 1.0)];
        }
        // E: a zipped pouch with papers sticking out, on blue
        'E' => {
            doc.background = Variants::new(plate([0.42, 0.68, 1.0], [0.12, 0.30, 0.82]));
            layers.push(("back".into(), svg("<rect x=\"84\" y=\"140\" width=\"344\" height=\"280\" rx=\"60\" fill=\"#FFFFFF\"/>"), pr(g(0.6, 0.4), 0.55, 1.02)));
            layers.push(("paper 1".into(), svg("<g transform=\"rotate(-9 190 200)\"><rect x=\"120\" y=\"70\" width=\"150\" height=\"190\" rx=\"20\" fill=\"#FFFFFF\"/></g>"), pr(g(0.6, 0.2), 0.8, 1.02)));
            layers.push(("paper 2".into(), svg("<g transform=\"rotate(8 330 200)\"><rect x=\"250\" y=\"62\" width=\"150\" height=\"200\" rx=\"20\" fill=\"#FFFFFF\"/></g>"), pr(g(0.6, 0.2), 0.95, 1.02)));
            layers.push(("front".into(), svg("<rect x=\"70\" y=\"220\" width=\"372\" height=\"204\" rx=\"56\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.35), 0.88, 1.02)));
            layers.push(("zip".into(), svg("<line x1=\"112\" y1=\"262\" x2=\"400\" y2=\"262\" stroke=\"#1F5FD0\" stroke-width=\"26\" stroke-dasharray=\"16 10\"/><rect x=\"328\" y=\"232\" width=\"64\" height=\"60\" rx=\"20\" fill=\"#FFB52E\"/><circle cx=\"360\" cy=\"262\" r=\"10\" fill=\"#FFFFFF\"/>"), pr(g(0.5, 0.0), 1.0, 1.02)));
            dark = vec![("back", "#1F4FB0", 1.0), ("paper 1", "#C8DAFF", 0.9), ("paper 2", "#EEF4FF", 1.0), ("front", "#4A8CFF", 1.0), ("zip", "#07163A", 1.0)];
        }
        // F: a big diagonal zipper across the plate
        'F' => {
            doc.background = Variants::new(plate([0.40, 0.42, 0.52], [0.12, 0.13, 0.20]));
            layers.push(("teeth".into(), svg("<g transform=\"rotate(-38 256 256)\"><rect x=\"210\" y=\"20\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"60\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"210\" y=\"100\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"140\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"210\" y=\"180\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"220\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"210\" y=\"260\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"300\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"210\" y=\"340\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"380\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"210\" y=\"420\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"460\" width=\"46\" height=\"28\" rx=\"8\" fill=\"#FFFFFF\"/></g>"), pr(g(0.7, 0.2), 0.92, 1.0)));
            layers.push(("pull".into(), svg("<g transform=\"rotate(-38 256 256)\"><rect x=\"212\" y=\"180\" width=\"88\" height=\"120\" rx=\"34\" fill=\"#FF9F1C\"/><rect x=\"240\" y=\"220\" width=\"32\" height=\"48\" rx=\"14\" fill=\"#FFFFFF\"/></g>"), pr(g(0.8, 0.0), 1.0, 1.0)));
            dark = vec![("teeth", "#9AA3C0", 1.0)];
        }
        // G: the box with a zipper, bigger teeth, on copper
        'G' => {
            doc.background = Variants::new(plate([0.92, 0.66, 0.42], [0.64, 0.36, 0.18]));
            layers.push(("box".into(), svg("<rect x=\"96\" y=\"72\" width=\"320\" height=\"368\" rx=\"64\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.85, 1.02)));
            layers.push(("teeth".into(), svg("<rect x=\"214\" y=\"96\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/><rect x=\"256\" y=\"132\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/><rect x=\"214\" y=\"168\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/><rect x=\"256\" y=\"204\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/><rect x=\"214\" y=\"240\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/><rect x=\"256\" y=\"276\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/><rect x=\"214\" y=\"312\" width=\"42\" height=\"26\" rx=\"8\" fill=\"#6B3F18\"/>"), pr(g(0.3, 0.0), 1.0, 1.02)));
            layers.push(("pull".into(), svg("<rect x=\"216\" y=\"330\" width=\"80\" height=\"96\" rx=\"28\" fill=\"#6B3F18\"/><rect x=\"240\" y=\"366\" width=\"32\" height=\"40\" rx=\"12\" fill=\"#FFFFFF\"/>"), pr(g(0.5, 0.0), 1.0, 1.02)));
            dark = vec![("box", "#C8864A", 1.0), ("teeth", "#2A1A0C", 1.0), ("pull", "#FFD6A8", 1.0)];
        }
        // H: a storage box with a lid and a handle slot, on khaki
        'H' => {
            doc.background = Variants::new(plate([0.86, 0.78, 0.56], [0.58, 0.48, 0.28]));
            layers.push(("body".into(), svg("<path d=\"M110 200H402V380Q402 430 352 430H160Q110 430 110 380Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.85, 1.04)));
            layers.push(("lid".into(), svg("<rect x=\"78\" y=\"96\" width=\"356\" height=\"128\" rx=\"44\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.97, 1.04)));
            layers.push(("slot".into(), svg("<rect x=\"196\" y=\"262\" width=\"120\" height=\"44\" rx=\"22\" fill=\"#7A6232\"/>"), pr(g(0.4, 0.0), 1.0, 1.04)));
            dark = vec![("body", "#B09550", 1.0), ("lid", "#E8D08A", 1.0), ("slot", "#1E1708", 1.0)];
        }
        // I: a strapped stack of sheets, on magenta
        'I' => {
            doc.background = Variants::new(plate([0.90, 0.50, 1.0], [0.52, 0.16, 0.82]));
            layers.push(("sheet 1".into(), svg("<g transform=\"rotate(-10 256 256)\"><rect x=\"128\" y=\"60\" width=\"256\" height=\"392\" rx=\"34\" fill=\"#FFFFFF\"/></g>"), pr(g(0.6, 0.3), 0.6, 1.0)));
            layers.push(("sheet 2".into(), svg("<g transform=\"rotate(9 256 256)\"><rect x=\"128\" y=\"60\" width=\"256\" height=\"392\" rx=\"34\" fill=\"#FFFFFF\"/></g>"), pr(g(0.6, 0.3), 0.8, 1.0)));
            layers.push(("sheet 3".into(), svg("<rect x=\"128\" y=\"60\" width=\"256\" height=\"392\" rx=\"34\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.3), 0.97, 1.0)));
            layers.push(("strap".into(), svg("<rect x=\"92\" y=\"212\" width=\"328\" height=\"88\" rx=\"30\" fill=\"#FFB52E\"/>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            layers.push(("clasp".into(), svg("<rect x=\"216\" y=\"200\" width=\"80\" height=\"112\" rx=\"26\" fill=\"#FFFFFF\"/><rect x=\"240\" y=\"232\" width=\"32\" height=\"48\" rx=\"14\" fill=\"#C97800\"/>"), pr(g(0.8, 0.0), 1.0, 1.0)));
            dark = vec![("sheet 1", "#A98CE0", 0.8), ("sheet 2", "#C9B4F5", 0.9), ("sheet 3", "#F0E8FF", 1.0), ("strap", "#FFB52E", 1.0), ("clasp", "#2A1A00", 1.0)];
        }
        // J: a yellow zipped folder on a white plate
        'J' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            layers.push(("back".into(), svg("<path d=\"M70 150Q70 104 116 104H196Q216 104 228 120L246 144H396Q442 144 442 190V380Q442 426 396 426H116Q70 426 70 380Z\" fill=\"#F59B0B\" stroke=\"#F59B0B\" stroke-width=\"8\" stroke-linejoin=\"round\"/>"), pr(flat, 1.0, 1.06)));
            layers.push(("front".into(), svg("<defs><linearGradient id=\"f\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD04A\"/><stop offset=\"1\" stop-color=\"#FF9F1C\"/></linearGradient></defs><path d=\"M70 230Q70 190 112 190H400Q442 190 442 232V382Q442 426 398 426H114Q70 426 70 382Z\" fill=\"url(#f)\"/>"), pr(g(0.7, 0.0), 1.0, 1.06)));
            layers.push(("zip".into(), svg("<line x1=\"112\" y1=\"262\" x2=\"390\" y2=\"262\" stroke=\"#6B3F18\" stroke-width=\"26\" stroke-dasharray=\"18 10\"/><rect x=\"310\" y=\"228\" width=\"72\" height=\"68\" rx=\"22\" fill=\"#FFFFFF\"/><circle cx=\"346\" cy=\"262\" r=\"11\" fill=\"#6B3F18\"/>"), pr(g(0.5, 0.0), 1.0, 1.06)));
        }
        // K: a press: two slabs squeeze a sheet, on graphite
        'K' => {
            doc.background = Variants::new(plate([0.46, 0.50, 0.60], [0.14, 0.16, 0.26]));
            layers.push(("sheet".into(), svg("<rect x=\"150\" y=\"84\" width=\"212\" height=\"344\" rx=\"32\" fill=\"#FF9F1C\"/>"), pr(g(0.7, 0.1), 1.0, 1.0)));
            layers.push(("top slab".into(), svg("<rect x=\"72\" y=\"96\" width=\"368\" height=\"92\" rx=\"38\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.95, 1.0)));
            layers.push(("bottom slab".into(), svg("<rect x=\"72\" y=\"324\" width=\"368\" height=\"92\" rx=\"38\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.3), 0.95, 1.0)));
            layers.push(("arrows".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"22\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M256 222V250M232 236L256 262L280 236\"/><path d=\"M256 290V262M232 276L256 250L280 276\"/></g>"), pr(g(0.5, 0.0), 0.95, 1.0)));
            dark = vec![("top slab", "#9AA3C0", 1.0), ("bottom slab", "#9AA3C0", 1.0)];
        }
        // L: a close-up zipper opening, on amber
        'L' => {
            doc.background = Variants::new(plate([1.0, 0.82, 0.30], [0.95, 0.52, 0.05]));
            layers.push(("teeth".into(), svg("<rect x=\"216\" y=\"76\" width=\"40\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"110\" width=\"40\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"216\" y=\"144\" width=\"40\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"256\" y=\"178\" width=\"40\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"216\" y=\"212\" width=\"40\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.2), 0.95, 1.0)));
            layers.push(("open".into(), svg("<rect x=\"110\" y=\"300\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"358\" y=\"300\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"102\" y=\"334\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"366\" y=\"334\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"94\" y=\"368\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"374\" y=\"368\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"86\" y=\"402\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/><rect x=\"382\" y=\"402\" width=\"44\" height=\"24\" rx=\"8\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.2), 0.85, 1.0)));
            layers.push(("pull".into(), svg("<path d=\"M196 196H316L292 300Q286 322 266 322H246Q226 322 220 300Z\" fill=\"#FFFFFF\"/><rect x=\"236\" y=\"226\" width=\"40\" height=\"56\" rx=\"16\" fill=\"#C97800\"/>"), pr(g(0.9, 0.1), 1.0, 1.0)));
            dark = vec![("teeth", "#FFB52E", 1.0), ("open", "#C97800", 1.0), ("pull", "#FFE2A8", 1.0)];
        }
        // D: a folder closed with a horizontal zipper, on purple
        'D' => {
            doc.background = Variants::new(plate([0.74, 0.52, 1.0], [0.40, 0.20, 0.80]));
            layers.push(("back".into(), svg("<path d=\"M70 150Q70 104 116 104H196Q216 104 228 120L246 144H396Q442 144 442 190V380Q442 426 396 426H116Q70 426 70 380Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.6, 0.4), 0.6, 1.02)));
            layers.push(("front".into(), svg("<path d=\"M70 230Q70 190 112 190H400Q442 190 442 232V382Q442 426 398 426H114Q70 426 70 382Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/>"), pr(g(0.9, 0.35), 0.9, 1.02)));
            layers.push(("zip".into(), svg("<rect x=\"96\" y=\"262\" width=\"320\" height=\"24\" rx=\"12\" fill=\"#7A3FE0\"/><rect x=\"300\" y=\"240\" width=\"62\" height=\"68\" rx=\"20\" fill=\"#FFB52E\"/><circle cx=\"331\" cy=\"274\" r=\"11\" fill=\"#FFFFFF\"/>"), pr(g(0.6, 0.0), 1.0, 1.02)));
            dark = vec![("back", "#6A3BC0", 1.0), ("front", "#A07CFF", 1.0), ("zip", "#1A0F33", 1.0)];
        }
        _ => unreachable!(),
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    let _ = flat;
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
