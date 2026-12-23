//! Alternative drawings of the Memrium Blink (camera) icon, never saved unless `save <A-F>`;
//! `blink_variants <sheet.png> [save A|B|C|D]`.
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
    let mut doc = IconDoc::new("memrium-blink");
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    match v {
        // A: a 3D lens: metal bezel, dark barrel, blue glass, reflections
        'A' => {
            doc.background = Variants::new(plate([0.36, 0.38, 0.50], [0.08, 0.09, 0.16]));
            layers.push(("bezel".into(), svg("<defs><linearGradient id=\"a\" x1=\"0.15\" y1=\"0\" x2=\"0.85\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#AEB6C8\"/><stop offset=\"1\" stop-color=\"#5A6278\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"196\" fill=\"url(#a)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("barrel".into(), svg("<defs><linearGradient id=\"b\" x1=\"0.8\" y1=\"1\" x2=\"0.2\" y2=\"0\"><stop offset=\"0\" stop-color=\"#3A4260\"/><stop offset=\"1\" stop-color=\"#05060E\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"160\" fill=\"url(#b)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("glass".into(), svg("<defs><radialGradient id=\"c\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#6A7BFF\"/><stop offset=\".45\" stop-color=\"#2335B8\"/><stop offset=\"1\" stop-color=\"#070B3A\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"122\" fill=\"url(#c)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("iris".into(), svg("<defs><radialGradient id=\"d\" cx=\".5\" cy=\".5\" r=\".5\"><stop offset=\"0\" stop-color=\"#000000\"/><stop offset=\".7\" stop-color=\"#0A0E30\"/><stop offset=\"1\" stop-color=\"#1A2380\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"66\" fill=\"url(#d)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("reflection".into(), svg("<path d=\"M168 214Q196 150 270 142Q214 168 190 232Z\" fill=\"#FFFFFF\" opacity=\".7\"/><circle cx=\"318\" cy=\"318\" r=\"14\" fill=\"#9AB0FF\" opacity=\".6\"/><circle cx=\"226\" cy=\"232\" r=\"12\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
        }
        // B: an aperture of six coloured blades on a white plate
        'B' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            let cols = ["#FF5A5F", "#FF9F1C", "#FFD60A", "#2FD16A", "#25AAE8", "#8B5CF6"];
            for (k, c) in cols.iter().enumerate() {
                let body = format!("<g transform=\"rotate({} 256 256)\"><path d=\"M256 62Q352 76 410 156L300 236Q284 214 256 214Z\" fill=\"{c}\"/></g>", k as f32 * 60.0);
                layers.push((format!("blade {k}"), svg(&body), pr(g(0.5, 0.0), 0.88, 1.0)));
            }
        }
        // C: an eye with a lens for a pupil ("blink"), on violet
        'C' => {
            doc.background = Variants::new(plate([0.66, 0.44, 1.0], [0.30, 0.12, 0.72]));
            layers.push(("eye".into(), svg("<path d=\"M44 256Q256 78 468 256Q256 434 44 256Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"12\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.88, 1.0)));
            layers.push(("iris".into(), svg("<defs><radialGradient id=\"i\" cx=\".4\" cy=\".35\" r=\".8\"><stop offset=\"0\" stop-color=\"#8C6BFF\"/><stop offset=\"1\" stop-color=\"#2A1478\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"108\" fill=\"url(#i)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("pupil".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"50\" fill=\"#0B0620\"/><circle cx=\"226\" cy=\"226\" r=\"18\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            dark = vec![("eye", "#C9B8FF", 1.0)];
        }
        // D: a camera body with a lens and a record dot, on coral
        'D' => {
            doc.background = Variants::new(plate([1.0, 0.50, 0.44], [0.80, 0.14, 0.28]));
            layers.push(("bump".into(), svg("<rect x=\"166\" y=\"100\" width=\"130\" height=\"80\" rx=\"28\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.3), 0.7, 1.04)));
            layers.push(("body".into(), svg("<rect x=\"62\" y=\"142\" width=\"388\" height=\"272\" rx=\"76\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.88, 1.04)));
            layers.push(("lens ring".into(), svg("<circle cx=\"256\" cy=\"282\" r=\"108\" fill=\"#E0334A\"/>"), pr(g(0.8, 0.2), 0.9, 1.04)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"l\" cx=\".4\" cy=\".35\" r=\".8\"><stop offset=\"0\" stop-color=\"#5B1624\"/><stop offset=\"1\" stop-color=\"#16050A\"/></radialGradient></defs><circle cx=\"256\" cy=\"282\" r=\"78\" fill=\"url(#l)\"/><circle cx=\"232\" cy=\"258\" r=\"15\" fill=\"#FFFFFF\"/><circle cx=\"398\" cy=\"196\" r=\"16\" fill=\"#E0334A\"/>"), pr(flat, 1.0, 1.04)));
            dark = vec![("bump", "#FF9AA4", 1.0), ("body", "#FF6B78", 1.0), ("lens ring", "#2A0A12", 1.0)];
        }
        // E: a mesh-gradient plate with a white glass lens ring
        'E' => {
            doc.background = Variants::new(plate([0.40, 0.55, 1.0], [0.55, 0.20, 0.85]));
            layers.push(("mesh".into(), svg("<defs><filter id=\"b\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"48\"/></filter></defs><g filter=\"url(#b)\"><circle cx=\"110\" cy=\"120\" r=\"150\" fill=\"#35E0D0\"/><circle cx=\"420\" cy=\"110\" r=\"130\" fill=\"#FFD84A\"/><circle cx=\"110\" cy=\"430\" r=\"140\" fill=\"#FF4FA0\"/><circle cx=\"430\" cy=\"420\" r=\"150\" fill=\"#6A4CFF\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("ring".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"140\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"52\"/>"), pr(g(0.9, 0.35), 0.9, 1.0)));
            layers.push(("disc".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"92\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.55), 0.5, 1.0)));
            layers.push(("glint".into(), svg("<circle cx=\"222\" cy=\"222\" r=\"20\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
        }
        // G: a glossy glass orb eye
        'G' => {
            doc.background = Variants::new(plate([0.86, 0.90, 0.99], [0.52, 0.60, 0.82]));
            layers.push(("orb".into(), svg("<defs><radialGradient id=\"o\" cx=\".34\" cy=\".28\" r=\".9\"><stop offset=\"0\" stop-color=\"#9CB8FF\"/><stop offset=\".45\" stop-color=\"#2F5BE8\"/><stop offset=\"1\" stop-color=\"#0A1766\"/></radialGradient></defs><circle cx=\"256\" cy=\"262\" r=\"196\" fill=\"url(#o)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("pupil".into(), svg("<defs><radialGradient id=\"p\" cx=\".5\" cy=\".5\" r=\".5\"><stop offset=\"0\" stop-color=\"#000010\"/><stop offset=\".8\" stop-color=\"#0A1250\"/><stop offset=\"1\" stop-color=\"#2A44C8\"/></radialGradient></defs><circle cx=\"256\" cy=\"270\" r=\"84\" fill=\"url(#p)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("shine".into(), svg("<path d=\"M130 200Q150 110 260 92Q190 130 176 230Z\" fill=\"#FFFFFF\" opacity=\".75\"/><ellipse cx=\"256\" cy=\"430\" rx=\"110\" ry=\"22\" fill=\"#7FA0FF\" opacity=\".45\"/><circle cx=\"226\" cy=\"240\" r=\"16\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
        }
        // H: a viewfinder: four corners and a focus dot
        'H' => {
            doc.background = Variants::new(plate([0.30, 0.82, 0.76], [0.04, 0.42, 0.52]));
            layers.push(("corners".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"40\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M100 190V130Q100 100 130 100H190\"/><path d=\"M322 100H382Q412 100 412 130V190\"/><path d=\"M412 322V382Q412 412 382 412H322\"/><path d=\"M190 412H130Q100 412 100 382V322\"/></g>"), pr(g(0.8, 0.35), 0.95, 1.0)));
            layers.push(("dot".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"74\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.4), 0.8, 1.0)));
            layers.push(("core".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"36\" fill=\"#0E6E7A\"/>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("corners", "#3FE0D0", 1.0), ("dot", "#BFF5EE", 1.0), ("core", "#04282E", 1.0)];
        }
        // I: the current idea evolved: more rings, a lens and a green live dot
        'I' => {
            doc.background = Variants::new(plate([0.30, 0.38, 0.95], [0.08, 0.10, 0.45]));
            layers.push(("ring 1".into(), svg("<circle cx=\"256\" cy=\"262\" r=\"196\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.5), 0.35, 1.0)));
            layers.push(("ring 2".into(), svg("<circle cx=\"256\" cy=\"262\" r=\"150\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.45), 0.5, 1.0)));
            layers.push(("ring 3".into(), svg("<circle cx=\"256\" cy=\"262\" r=\"108\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.75, 1.0)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"l\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#5B6CFF\"/><stop offset=\"1\" stop-color=\"#0C1250\"/></radialGradient></defs><circle cx=\"256\" cy=\"262\" r=\"68\" fill=\"url(#l)\"/><circle cx=\"232\" cy=\"238\" r=\"15\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("live".into(), svg("<circle cx=\"410\" cy=\"112\" r=\"34\" fill=\"#3DE07A\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("ring 1", "#2F4BD6", 0.7), ("ring 2", "#3F5BF0", 0.9), ("ring 3", "#6C86FF", 1.0)];
        }
        // J: a video-call bubble with a lens inside, on green
        'J' => {
            doc.background = Variants::new(plate([0.52, 0.90, 0.46], [0.08, 0.58, 0.40]));
            layers.push(("bubble".into(), svg("<path d=\"M112 120H400Q448 120 448 168V324Q448 372 400 372H300L220 448V372H112Q64 372 64 324V168Q64 120 112 120Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"12\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.9, 1.0)));
            layers.push(("lens".into(), svg("<circle cx=\"256\" cy=\"246\" r=\"84\" fill=\"#0E7A55\"/><circle cx=\"256\" cy=\"246\" r=\"52\" fill=\"#052E20\"/><circle cx=\"238\" cy=\"228\" r=\"12\" fill=\"#FFFFFF\"/>"), pr(g(0.6, 0.0), 1.0, 1.0)));
            dark = vec![("bubble", "#5BE08A", 1.0)];
        }
        // K: a winking face made of a lens and a closed eye, on yellow
        'K' => {
            doc.background = Variants::new(plate([1.0, 0.88, 0.34], [0.96, 0.62, 0.06]));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"l\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#6A7BFF\"/><stop offset=\".5\" stop-color=\"#2335B8\"/><stop offset=\"1\" stop-color=\"#070B3A\"/></radialGradient></defs><circle cx=\"180\" cy=\"212\" r=\"92\" fill=\"#FFFFFF\"/><circle cx=\"180\" cy=\"212\" r=\"66\" fill=\"url(#l)\"/><circle cx=\"160\" cy=\"192\" r=\"13\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.2), 1.0, 1.0)));
            layers.push(("wink".into(), svg("<path d=\"M290 224Q340 172 392 224\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"34\" stroke-linecap=\"round\"/><path d=\"M150 336Q256 428 362 336\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"34\" stroke-linecap=\"round\"/>"), pr(g(0.8, 0.3), 0.95, 1.0)));
            dark = vec![("wink", "#FFC233", 1.0)];
        }
        // L: a black glass dome with an iridescent reflection, on a dark plate
        'L' => {
            doc.background = Variants::new(plate([0.22, 0.22, 0.30], [0.03, 0.03, 0.07]));
            layers.push(("dome".into(), svg("<defs><radialGradient id=\"d\" cx=\".4\" cy=\".3\" r=\".9\"><stop offset=\"0\" stop-color=\"#3A3F5E\"/><stop offset=\".5\" stop-color=\"#0E1020\"/><stop offset=\"1\" stop-color=\"#000000\"/></radialGradient><linearGradient id=\"i\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FF6AD5\"/><stop offset=\".35\" stop-color=\"#7A6BFF\"/><stop offset=\".7\" stop-color=\"#3FD6FF\"/><stop offset=\"1\" stop-color=\"#5CFFB0\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"200\" fill=\"url(#d)\"/><circle cx=\"256\" cy=\"256\" r=\"168\" fill=\"none\" stroke=\"url(#i)\" stroke-width=\"14\" opacity=\".85\"/><circle cx=\"256\" cy=\"256\" r=\"112\" fill=\"none\" stroke=\"url(#i)\" stroke-width=\"8\" opacity=\".55\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"c\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#4B5BFF\"/><stop offset=\".6\" stop-color=\"#10186A\"/><stop offset=\"1\" stop-color=\"#02030F\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"70\" fill=\"url(#c)\"/><path d=\"M120 180Q150 110 250 94Q176 130 150 220Z\" fill=\"#FFFFFF\" opacity=\".5\"/><circle cx=\"234\" cy=\"234\" r=\"13\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
        }
        // M: viewfinder corners around the rings
        'M' => {
            doc.background = Variants::new(plate([0.30, 0.38, 0.95], [0.08, 0.10, 0.45]));
            layers.push(("corners".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"38\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M100 190V130Q100 100 130 100H190\"/><path d=\"M322 100H382Q412 100 412 130V190\"/><path d=\"M412 322V382Q412 412 382 412H322\"/><path d=\"M190 412H130Q100 412 100 382V322\"/></g>"), pr(g(0.8, 0.35), 0.95, 1.0)));
            layers.push(("ring 1".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"128\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.45), 0.4, 1.0)));
            layers.push(("ring 2".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"90\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.7, 1.0)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"l\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#6A7BFF\"/><stop offset=\".5\" stop-color=\"#2335B8\"/><stop offset=\"1\" stop-color=\"#070B3A\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"54\" fill=\"url(#l)\"/><circle cx=\"238\" cy=\"238\" r=\"11\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            dark = vec![("corners", "#6C86FF", 1.0), ("ring 1", "#2F4BD6", 0.7), ("ring 2", "#5C7CFF", 1.0)];
        }
        // N: viewfinder corners and a glossy 3D lens, on teal
        'N' => {
            doc.background = Variants::new(plate([0.30, 0.82, 0.76], [0.04, 0.42, 0.52]));
            layers.push(("corners".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"38\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M100 190V130Q100 100 130 100H190\"/><path d=\"M322 100H382Q412 100 412 130V190\"/><path d=\"M412 322V382Q412 412 382 412H322\"/><path d=\"M190 412H130Q100 412 100 382V322\"/></g>"), pr(g(0.8, 0.35), 0.95, 1.0)));
            layers.push(("bezel".into(), svg("<defs><linearGradient id=\"a\" x1=\"0.15\" y1=\"0\" x2=\"0.85\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#B4C4CC\"/><stop offset=\"1\" stop-color=\"#5C7480\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"96\" fill=\"url(#a)\"/><circle cx=\"256\" cy=\"256\" r=\"74\" fill=\"#06141A\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("glass".into(), svg("<defs><radialGradient id=\"l\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#6A7BFF\"/><stop offset=\".5\" stop-color=\"#2335B8\"/><stop offset=\"1\" stop-color=\"#070B3A\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"56\" fill=\"url(#l)\"/><path d=\"M214 238Q226 204 266 200Q236 218 228 252Z\" fill=\"#FFFFFF\" opacity=\".7\"/><circle cx=\"236\" cy=\"236\" r=\"9\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            dark = vec![("corners", "#3FE0D0", 1.0)];
        }
        // O: the rings with wide viewfinder corners and the live dot, on near black
        'O' => {
            doc.background = Variants::new(plate([0.16, 0.18, 0.34], [0.02, 0.02, 0.09]));
            layers.push(("corners".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"34\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M72 162V106Q72 72 106 72H162\"/><path d=\"M350 72H406Q440 72 440 106V162\"/><path d=\"M440 350V406Q440 440 406 440H350\"/><path d=\"M162 440H106Q72 440 72 406V350\"/></g>"), pr(g(0.8, 0.3), 0.95, 1.0)));
            layers.push(("ring 1".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"136\" fill=\"#5C7CFF\"/>"), pr(g(0.8, 0.45), 0.5, 1.0)));
            layers.push(("ring 2".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"98\" fill=\"#7C96FF\"/>"), pr(g(0.8, 0.4), 0.8, 1.0)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"l\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#6A7BFF\"/><stop offset=\".5\" stop-color=\"#2335B8\"/><stop offset=\"1\" stop-color=\"#070B3A\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"60\" fill=\"url(#l)\"/><circle cx=\"236\" cy=\"236\" r=\"12\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("live".into(), svg("<circle cx=\"376\" cy=\"136\" r=\"24\" fill=\"#3DE07A\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
        }
        // P: viewfinder corners, a focus square and a dot, on indigo
        'P' => {
            doc.background = Variants::new(plate([0.50, 0.40, 1.0], [0.22, 0.10, 0.62]));
            layers.push(("corners".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"38\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M100 190V130Q100 100 130 100H190\"/><path d=\"M322 100H382Q412 100 412 130V190\"/><path d=\"M412 322V382Q412 412 382 412H322\"/><path d=\"M190 412H130Q100 412 100 382V322\"/></g>"), pr(g(0.8, 0.35), 0.95, 1.0)));
            layers.push(("focus".into(), svg("<rect x=\"184\" y=\"184\" width=\"144\" height=\"144\" rx=\"42\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"18\"/>"), pr(g(0.8, 0.3), 0.9, 1.0)));
            layers.push(("dot".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"24\" fill=\"#FFD84A\"/>"), pr(g(0.9, 0.1), 1.0, 1.0)));
            dark = vec![("corners", "#8B7CFF", 1.0), ("focus", "#C9C0FF", 1.0)];
        }
        // Q: the rings in warm colours with a blue live dot
        'Q' => {
            doc.background = Variants::new(plate([1.0, 0.64, 0.30], [0.88, 0.22, 0.36]));
            layers.push(("ring 1".into(), svg("<circle cx=\"256\" cy=\"262\" r=\"196\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.5), 0.35, 1.0)));
            layers.push(("ring 2".into(), svg("<circle cx=\"256\" cy=\"262\" r=\"150\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.45), 0.5, 1.0)));
            layers.push(("ring 3".into(), svg("<circle cx=\"256\" cy=\"262\" r=\"108\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.75, 1.0)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"l\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#FF7A7A\"/><stop offset=\"1\" stop-color=\"#4A0A1C\"/></radialGradient></defs><circle cx=\"256\" cy=\"262\" r=\"68\" fill=\"url(#l)\"/><circle cx=\"232\" cy=\"238\" r=\"15\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("live".into(), svg("<circle cx=\"410\" cy=\"112\" r=\"34\" fill=\"#3FA2FF\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("ring 1", "#C8344A", 0.7), ("ring 2", "#E85A4A", 0.9), ("ring 3", "#FF9A5A", 1.0)];
        }
        // R: corners, a small orb lens and a red REC dot, on dark blue
        'R' => {
            doc.background = Variants::new(plate([0.20, 0.26, 0.46], [0.03, 0.04, 0.12]));
            layers.push(("corners".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"38\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M100 190V130Q100 100 130 100H190\"/><path d=\"M322 100H382Q412 100 412 130V190\"/><path d=\"M412 322V382Q412 412 382 412H322\"/><path d=\"M190 412H130Q100 412 100 382V322\"/></g>"), pr(g(0.8, 0.3), 0.95, 1.0)));
            layers.push(("orb".into(), svg("<defs><radialGradient id=\"o\" cx=\".34\" cy=\".28\" r=\".9\"><stop offset=\"0\" stop-color=\"#9CB8FF\"/><stop offset=\".45\" stop-color=\"#2F5BE8\"/><stop offset=\"1\" stop-color=\"#0A1766\"/></radialGradient></defs><circle cx=\"256\" cy=\"262\" r=\"96\" fill=\"url(#o)\"/><circle cx=\"256\" cy=\"268\" r=\"40\" fill=\"#030818\"/><path d=\"M196 236Q208 196 262 188Q222 212 214 258Z\" fill=\"#FFFFFF\" opacity=\".7\"/><circle cx=\"240\" cy=\"252\" r=\"9\" fill=\"#FFFFFF\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("rec".into(), svg("<circle cx=\"356\" cy=\"156\" r=\"20\" fill=\"#FF3B4A\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
        }
        // F: a webcam on a stand (3D)
        'F' => {
            doc.background = Variants::new(plate([0.84, 0.88, 0.96], [0.48, 0.54, 0.70]));
            layers.push(("base".into(), svg("<defs><linearGradient id=\"s\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0\" stop-color=\"#6A7288\"/><stop offset=\".35\" stop-color=\"#E4E8F2\"/><stop offset=\"1\" stop-color=\"#5E6680\"/></linearGradient></defs><ellipse cx=\"256\" cy=\"440\" rx=\"118\" ry=\"28\" fill=\"url(#s)\"/><rect x=\"232\" y=\"330\" width=\"48\" height=\"110\" rx=\"20\" fill=\"url(#s)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<defs><radialGradient id=\"h\" cx=\".35\" cy=\".28\" r=\".85\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".55\" stop-color=\"#B4BDD0\"/><stop offset=\"1\" stop-color=\"#5A6278\"/></radialGradient></defs><circle cx=\"256\" cy=\"228\" r=\"148\" fill=\"url(#h)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("lens".into(), svg("<defs><radialGradient id=\"c\" cx=\".38\" cy=\".32\" r=\".8\"><stop offset=\"0\" stop-color=\"#5B6CFF\"/><stop offset=\".5\" stop-color=\"#1D2CA8\"/><stop offset=\"1\" stop-color=\"#05082E\"/></radialGradient></defs><circle cx=\"256\" cy=\"228\" r=\"92\" fill=\"#10142C\"/><circle cx=\"256\" cy=\"228\" r=\"76\" fill=\"url(#c)\"/><circle cx=\"232\" cy=\"204\" r=\"16\" fill=\"#FFFFFF\"/><circle cx=\"256\" cy=\"108\" r=\"9\" fill=\"#35E070\"/>"), pr(flat, 1.0, 1.0)));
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
