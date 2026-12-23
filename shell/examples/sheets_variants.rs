//! Drawings of an icon for a spreadsheet app (tables of numbers, formulas), never saved unless `save <A-F>`;
//! `sheets_variants <sheet.png> [save A|B|C|D|E|F]`. Plates have their own glass, as every plate does.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{outlines, Form, Material, Solid};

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
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() } }
}
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }




const NAME: &str = "memrium-sheets";

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// The strokes of a Σ centred on (x, y), `h` tall.
fn sigma(x: f32, y: f32, h: f32) -> String {
    let (w, t) = (h * 0.5, h / 2.0);
    format!("M{:.0} {:.0}H{:.0}L{:.0} {y:.0}L{:.0} {:.0}H{:.0}", x + w * 0.9, y - t, x - w, x + w * 0.1, x - w, y + t, x + w)
}

/// A table of `cols` by `rows` rounded cells in a box, as one path (for an extrusion).
fn cells(cols: usize, rows: usize, side: f32, gap: f32) -> String {
    let (w, h) = (cols as f32 * side + (cols - 1) as f32 * gap, rows as f32 * side + (rows - 1) as f32 * gap);
    let mut d = String::new();
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = (50.0 - w / 2.0 + c as f32 * (side + gap), 50.0 - h / 2.0 + r as f32 * (side + gap));
            d += &format!("M{x:.1} {y:.1}h{side:.1}v{side:.1}h-{side:.1}Z ");
        }
    }
    d
}

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new(NAME);
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    let line = |x1: f32, y1: f32, x2: f32, y2: f32, c: &str, w: u32, op: f32| format!("<path d=\"M{x1} {y1}L{x2} {y2}\" stroke=\"{c}\" stroke-width=\"{w}\" stroke-linecap=\"round\" opacity=\"{op}\"/>");
    match v {
        // A: a white glass sheet with a coloured header row and a sum badge, on emerald
        'A' => {
            doc.background = Variants::new(plate([0.34, 0.86, 0.60], [0.02, 0.38, 0.30]));
            layers.push(("sheet".into(), svg("<rect x=\"58\" y=\"78\" width=\"396\" height=\"356\" rx=\"60\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.92, 1.0)));
            let mut grid = String::new();
            for x in [157.0, 256.0, 355.0] { grid += &line(x, 168.0, x, 434.0, "#0B7A55", 7, 0.35); }
            for y in [168.0, 256.0, 345.0] { grid += &line(58.0, y, 454.0, y, "#0B7A55", 7, 0.35); }
            layers.push(("grid".into(), svg(&grid), pr(flat, 1.0, 1.0)));
            layers.push(("header".into(), svg("<path d=\"M58 138Q58 78 118 78H394Q454 78 454 138V168H58Z\" fill=\"#14A36E\"/>"), pr(g(0.5, 0.0), 0.95, 1.0)));
            layers.push(("badge".into(), svg("<circle cx=\"390\" cy=\"392\" r=\"84\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.55), 0.9, 1.0)));
            layers.push(("sigma".into(), svg(&format!("<path d=\"{}\" fill=\"none\" stroke=\"#0B7A55\" stroke-width=\"16\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", sigma(390.0, 392.0, 76.0))), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("sheet", "#4FE0A0", 1.0), ("header", "#0B7A55", 1.0), ("badge", "#1A4A3A", 0.9)];
        }
        // C: a big Σ in white glass over a faint table, on violet
        'C' => {
            doc.background = Variants::new(plate([0.62, 0.42, 0.98], [0.22, 0.08, 0.60]));
            let mut grid = String::new();
            for k in 0..5 { let p = 70.0 + k as f32 * 93.0; grid += &line(p, 70.0, p, 442.0, "#FFFFFF", 8, 0.28); grid += &line(70.0, p, 442.0, p, "#FFFFFF", 8, 0.28); }
            layers.push(("grid".into(), svg(&grid), pr(g(0.6, 0.3), 0.9, 1.0)));
            layers.push(("sigma".into(), svg(&format!("<path d=\"{}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"58\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", sigma(256.0, 256.0, 280.0))), pr(g(0.9, 0.4), 0.95, 1.0)));
            dark = vec![("grid", "#7A52E8", 0.7), ("sigma", "#B79CFF", 1.0)];
        }
        // D: a paper sheet with a selected cell and its handle, on blue
        'D' => {
            doc.background = Variants::new(plate([0.40, 0.66, 1.0], [0.10, 0.22, 0.74]));
            layers.push(("paper".into(), svg("<rect x=\"62\" y=\"70\" width=\"388\" height=\"372\" rx=\"46\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.35), 0.95, 1.0)));
            let mut grid = String::new();
            for x in [159.0, 256.0, 353.0] { grid += &line(x, 70.0, x, 442.0, "#2B5FD0", 6, 0.28); }
            for y in [163.0, 256.0, 349.0] { grid += &line(62.0, y, 450.0, y, "#2B5FD0", 6, 0.28); }
            layers.push(("grid".into(), svg(&grid), pr(flat, 1.0, 1.0)));
            layers.push(("cell".into(), svg("<rect x=\"159\" y=\"163\" width=\"97\" height=\"93\" rx=\"10\" fill=\"#2F6BFF\" opacity=\".18\" stroke=\"#2F6BFF\" stroke-width=\"12\"/><rect x=\"238\" y=\"238\" width=\"34\" height=\"34\" rx=\"8\" fill=\"#2F6BFF\" stroke=\"#FFFFFF\" stroke-width=\"7\"/>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("paper", "#6EA0FF", 1.0), ("cell", "#0E2A7A", 1.0)];
        }
        // E: a table with a bar chart in its cells, on amber
        'E' => {
            doc.background = Variants::new(plate([1.0, 0.78, 0.30], [0.92, 0.36, 0.10]));
            layers.push(("sheet".into(), svg("<rect x=\"58\" y=\"74\" width=\"396\" height=\"364\" rx=\"58\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.92, 1.0)));
            let mut grid = String::new();
            for y in [165.0, 256.0, 347.0] { grid += &line(58.0, y, 454.0, y, "#C2410C", 7, 0.3); }
            layers.push(("grid".into(), svg(&grid), pr(flat, 1.0, 1.0)));
            let bar = |x: u32, h: u32, c: &str| format!("<rect x=\"{x}\" y=\"{}\" width=\"58\" height=\"{h}\" rx=\"16\" fill=\"{c}\"/>", 410 - h);
            layers.push(("bars".into(), svg(&(bar(108, 120, "#F59E0B") + &bar(194, 190, "#EA580C") + &bar(280, 150, "#F59E0B") + &bar(366, 250, "#DC2626"))), pr(g(0.7, 0.1), 1.0, 1.0)));
            dark = vec![("sheet", "#FFD27A", 1.0)];
        }
        // F: f(x) over a table, on indigo
        'F' => {
            doc.background = Variants::new(plate([0.46, 0.50, 0.98], [0.10, 0.10, 0.50]));
            layers.push(("sheet".into(), svg("<rect x=\"58\" y=\"74\" width=\"396\" height=\"364\" rx=\"58\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.92, 1.0)));
            let mut grid = String::new();
            for y in [165.0, 347.0] { grid += &line(58.0, y, 454.0, y, "#3B3FB8", 7, 0.3); }
            layers.push(("grid".into(), svg(&grid), pr(flat, 1.0, 1.0)));
            layers.push(("fx".into(), svg("<g fill=\"none\" stroke=\"#3B3FB8\" stroke-width=\"26\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M232 336V220Q232 176 276 176H296M190 232H282\"/><path d=\"M318 216L394 336M394 216L318 336\"/></g>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("sheet", "#9EA2FF", 1.0)];
        }
        // G: a white sheet that stays white to the bottom, a header row and a selected cell, on teal
        'G' => {
            doc.background = Variants::new(plate([0.34, 0.88, 0.86], [0.02, 0.40, 0.54]));
            layers.push(("sheet".into(), svg("<rect x=\"58\" y=\"78\" width=\"396\" height=\"356\" rx=\"60\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.08), 0.98, 1.0)));
            let mut grid = String::new();
            for x in [157.0, 256.0, 355.0] { grid += &line(x, 168.0, x, 434.0, "#0E7490", 7, 0.4); }
            for y in [168.0, 256.0, 345.0] { grid += &line(58.0, y, 454.0, y, "#0E7490", 7, 0.4); }
            layers.push(("grid".into(), svg(&grid), pr(flat, 1.0, 1.0)));
            layers.push(("header".into(), svg("<path d=\"M58 138Q58 78 118 78H394Q454 78 454 138V168H58Z\" fill=\"#0E9AB4\"/>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            layers.push(("cell".into(), svg("<rect x=\"157\" y=\"256\" width=\"99\" height=\"89\" rx=\"10\" fill=\"#0E9AB4\" opacity=\".2\" stroke=\"#0E9AB4\" stroke-width=\"12\"/>"), pr(flat, 1.0, 1.0)));
            dark = vec![("sheet", "#5FE0F0", 1.0), ("header", "#0A5A6E", 1.0)];
        }
        // K: two sheets, one behind the other, on coral
        'K' => {
            doc.background = Variants::new(plate([1.0, 0.56, 0.48], [0.80, 0.14, 0.30]));
            layers.push(("back".into(), svg("<rect x=\"96\" y=\"56\" width=\"360\" height=\"330\" rx=\"52\" fill=\"#FFFFFF\"/>"), pr(g(0.7, 0.2), 0.55, 1.0)));
            layers.push(("front".into(), svg("<rect x=\"56\" y=\"122\" width=\"360\" height=\"334\" rx=\"52\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.08), 0.98, 1.0)));
            let mut grid = String::new();
            for x in [146.0, 236.0, 326.0] { grid += &line(x, 190.0, x, 456.0, "#BE123C", 7, 0.35); }
            for y in [211.0, 290.0, 373.0] { grid += &line(56.0, y, 416.0, y, "#BE123C", 7, 0.35); }
            layers.push(("grid".into(), svg(&grid), pr(flat, 1.0, 1.0)));
            layers.push(("header".into(), svg("<path d=\"M56 174Q56 122 108 122H364Q416 122 416 174V211H56Z\" fill=\"#E11D48\"/>"), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("back", "#FF9AAB", 0.6), ("front", "#FF7A90", 1.0), ("header", "#7A0F2A", 1.0)];
        }
        // M: a heat map: every cell its own colour, on a white plate
        'M' => {
            doc.background = Variants::new(plate([0.992, 0.992, 0.992], [0.894, 0.902, 0.894]));
            let cols = ["#22C55E", "#84CC16", "#FACC15", "#FB923C", "#4ADE80", "#A3E635", "#FDE047", "#F97316", "#2DD4BF", "#22C55E", "#FB923C", "#EF4444", "#38BDF8", "#2DD4BF", "#84CC16", "#F59E0B"];
            for (k, c) in cols.iter().enumerate() {
                let (x, y) = (74 + (k % 4) * 92, 74 + (k / 4) * 92);
                layers.push((format!("cell {k}"), svg(&format!("<rect x=\"{x}\" y=\"{y}\" width=\"80\" height=\"80\" rx=\"20\" fill=\"{c}\"/>")), pr(g(0.7, 0.0), 1.0, 1.0)));
            }
        }
        // the solids are built below
        'B' | 'H' | 'I' | 'J' | 'L' | 'N' => {}
        _ => unreachable!(),
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    if matches!(v, 'B' | 'H' | 'I' | 'J' | 'L' | 'N') {
        solid_variant(&mut doc, v);
    }
    darken(&mut doc, &dark);
    doc
}

/// The variants that are real solids, as the 3D reference does them: one solid a layer, the plate with its own glass.
fn solid_variant(doc: &mut IconDoc, v: char) {
    let page = |d: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path fill-rule=\"evenodd\" d=\"{d}\"/></svg>");
    // (holes in a plate do not extrude cleanly: a table is thick separate cells)
    let waffle = cells(3, 3, 27.0, 6.0);
    let sigma_shape = "M20 10H80V26H44L62 50L44 74H80V90H20V82L46 50L20 18Z";
    let pi_shape = "M10 14H90V30H74V70H88V86H58V30H44V86H28V30H10Z";
    let (plate_colours, shape, material, colour, turn, tilt, scale) = match v {
        'B' => (([0.30, 0.46, 0.86], [0.06, 0.10, 0.34]), page(&cells(4, 4, 20.0, 5.0)), Material::Glass, 0xeef4ff, 24.0, 34.0, 1.12),
        'H' => (([0.30, 0.78, 0.66], [0.02, 0.32, 0.32]), page(&waffle), Material::Glass, 0xf2fffb, 20.0, 40.0, 1.1),
        'I' => (([0.992, 0.992, 0.992], [0.894, 0.902, 0.894]), page(&waffle), Material::Plastic, 0xf08a24, 24.0, 38.0, 1.1),
        'J' => (([0.62, 0.42, 0.98], [0.22, 0.08, 0.60]), page(sigma_shape), Material::Glass, 0xf4eeff, 0.0, 8.0, 1.05),
        'L' => (([1.0, 0.56, 0.62], [0.74, 0.12, 0.36]), page(pi_shape), Material::Glass, 0xfff0f3, 0.0, 8.0, 1.05),
        _ => (([0.26, 0.26, 0.30], [0.05, 0.05, 0.08]), page(sigma_shape), Material::Metal, 0xe6c46a, 0.0, 8.0, 1.05),
    };
    doc.background = Variants::new(plate(plate_colours.0, plate_colours.1));
    let rings = outlines(&shape).expect("shape").0;
    let s = Solid { form: Form::Extrude, material, colour: hex(colour), rings, depth: 0.30, bevel: 0.6, turn, tilt, rough: 0.0, fringe: 0.0, ..Solid::default() };
    let id = doc.next_id;
    doc.next_id += 1;
    doc.nodes.push(Node { id, name: "shape".into(), kind: Kind::Layer(Layer { svg: (s.to_svg()).into(), props: Variants::new(Props { scale, ..Props::default() }) }) });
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
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("GHIJKLMN".into()).chars().collect();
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
