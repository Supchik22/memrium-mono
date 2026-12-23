//! Drawings of an icon for a text editor (text first, code second), never saved unless `save <A-H>`;
//! `editor_variants <sheet.png> [save A]`, `VARS=ABC` picks the rows. Plates have their own glass.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{outlines, Form, Material, Solid};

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
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() } }
}
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }
fn hex(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }

const NAME: &str = "memrium-diple";

/// round-capped line segments as one path
fn lines(segs: &[(f32, f32, f32, f32)], colour: &str, w: u32, op: f32) -> String {
    let mut d = String::new();
    for (x1, y1, x2, y2) in segs { d += &format!("M{x1} {y1}L{x2} {y2}"); }
    svg(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{w}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"{op}\"/>"))
}

/// the strokes of `</>` centred in the canvas
const CODE: &str = "M176 156L76 256L176 356M336 156L436 256L336 356M292 126L220 386";
/// the strokes of `{ }`
const BRACES: &str = "M206 96Q150 96 150 152V212Q150 250 108 256Q150 262 150 300V360Q150 416 206 416M306 96Q362 96 362 152V212Q362 250 404 256Q362 262 362 300V360Q362 416 306 416";

fn stroke(d: &str, colour: &str, w: u32) -> String {
    svg(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{w}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"))
}

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new(NAME);
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    let page = "<path d=\"M96 56H300L416 172V424Q416 456 384 456H128Q96 456 96 424Z\" fill=\"#FFFFFF\"/>";
    let fold = "<path d=\"M300 56V140Q300 172 332 172H416Z\" fill=\"#FFFFFF\"/>";
    match v {
        // A: a white page with lines of text and a caret, on blue
        'A' => {
            doc.background = Variants::new(plate([0.40, 0.66, 1.0], [0.10, 0.22, 0.74]));
            layers.push(("page".into(), svg(page), pr(g(0.8, 0.35), 0.95, 1.0)));
            layers.push(("fold".into(), svg(fold), pr(g(0.6, 0.2), 0.7, 1.0)));
            layers.push(("text".into(), lines(&[(156.0, 236.0, 356.0, 236.0), (156.0, 296.0, 356.0, 296.0), (156.0, 356.0, 270.0, 356.0)], "#2B5FD0", 26, 0.9), pr(flat, 1.0, 1.0)));
            layers.push(("caret".into(), lines(&[(306.0, 330.0, 306.0, 384.0)], "#FF8A1F", 18, 1.0), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("page", "#6EA0FF", 1.0), ("fold", "#9DBBFF", 0.8)];
        }
        // B: a big letter A in white glass, on teal
        'B' => {
            doc.background = Variants::new(plate([0.22, 0.78, 0.74], [0.02, 0.26, 0.38]));
            layers.push(("letter".into(), stroke("M96 410L256 100L416 410M150 306H362", "#FFFFFF", 56), pr(g(0.9, 0.4), 0.96, 1.0)));
            dark = vec![("letter", "#4FE0D0", 1.0)];
        }
        // C: a notepad with spiral rings and ruled lines, on yellow
        'C' => {
            doc.background = Variants::new(plate([1.0, 0.86, 0.34], [0.96, 0.58, 0.08]));
            layers.push(("pad".into(), svg("<rect x=\"84\" y=\"84\" width=\"344\" height=\"376\" rx=\"52\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.12), 0.96, 1.0)));
            layers.push(("rules".into(), lines(&[(144.0, 240.0, 372.0, 240.0), (144.0, 308.0, 372.0, 308.0), (144.0, 376.0, 290.0, 376.0)], "#C2610C", 20, 0.55), pr(flat, 1.0, 1.0)));
            layers.push(("rings".into(), svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"26\" stroke-linecap=\"round\"><path d=\"M150 60V120M226 60V120M302 60V120M378 60V120\"/></g>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("pad", "#FFD27A", 1.0), ("rings", "#FFB04A", 1.0)];
        }
        // D: a paragraph mark in white glass, on violet
        'D' => {
            doc.background = Variants::new(plate([0.66, 0.44, 1.0], [0.24, 0.08, 0.62]));
            layers.push(("pilcrow".into(), stroke("M300 96V416M376 96V416M300 96H244Q160 96 160 186Q160 276 244 276H300", "#FFFFFF", 50), pr(g(0.9, 0.4), 0.96, 1.0)));
            dark = vec![("pilcrow", "#B79CFF", 1.0)];
        }
        // E: a pencil over a page, on yellow-orange
        'E' => {
            doc.background = Variants::new(plate([1.0, 0.80, 0.30], [0.94, 0.42, 0.10]));
            layers.push(("page".into(), svg(page), pr(g(0.8, 0.3), 0.92, 1.0)));
            layers.push(("text".into(), lines(&[(150.0, 236.0, 320.0, 236.0), (150.0, 296.0, 360.0, 296.0)], "#C2410C", 24, 0.5), pr(flat, 1.0, 1.0)));
            layers.push(("pencil".into(), svg("<g transform=\"rotate(40 340 340)\"><rect x=\"310\" y=\"170\" width=\"60\" height=\"220\" rx=\"12\" fill=\"#FFFFFF\"/><path d=\"M310 390H370L340 450Z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.35), 0.95, 1.0)));
            layers.push(("lead".into(), svg("<g transform=\"rotate(40 340 340)\"><path d=\"M326 420H354L340 450Z\" fill=\"#F97316\"/><rect x=\"310\" y=\"170\" width=\"60\" height=\"34\" rx=\"12\" fill=\"#F97316\"/></g>"), pr(g(0.4, 0.0), 1.0, 1.0)));
            dark = vec![("page", "#FFD27A", 1.0), ("pencil", "#FFB04A", 1.0)];
        }
        // F: white plate, a heading and paragraph lines in colour
        'F' => {
            doc.background = Variants::new(plate([0.992, 0.992, 0.992], [0.894, 0.902, 0.894]));
            layers.push(("heading".into(), lines(&[(100.0, 130.0, 300.0, 130.0)], "#2F6BFF", 46, 1.0), pr(g(0.7, 0.0), 1.0, 1.0)));
            layers.push(("lines".into(), lines(&[(100.0, 230.0, 412.0, 230.0), (100.0, 310.0, 412.0, 310.0), (100.0, 390.0, 250.0, 390.0)], "#1F2937", 30, 0.75), pr(g(0.5, 0.0), 1.0, 1.0)));
        }
        // G: lines of text with an I-beam cursor, on blue-green
        'G' => {
            doc.background = Variants::new(plate([0.34, 0.88, 0.86], [0.02, 0.40, 0.54]));
            layers.push(("lines".into(), lines(&[(90.0, 140.0, 422.0, 140.0), (90.0, 220.0, 422.0, 220.0), (90.0, 300.0, 290.0, 300.0), (90.0, 380.0, 250.0, 380.0)], "#FFFFFF", 32, 0.9), pr(g(0.8, 0.3), 0.9, 1.0)));
            layers.push(("beam".into(), stroke("M338 282H410M374 282V438M338 438H410", "#FFFFFF", 30), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("lines", "#5FE0F0", 1.0), ("beam", "#FFFFFF", 1.0)];
        }
        // J: a letter A top-left, short lines beside it, ruled lines and the cursor below, on teal
        'J' => {
            doc.background = Variants::new(plate([0.34, 0.88, 0.86], [0.02, 0.40, 0.54]));
            layers.push(("letter".into(), stroke("M72 262L150 96L228 262M98 206H202", "#FFFFFF", 38), pr(g(0.9, 0.35), 0.96, 1.0)));
            layers.push(("beside".into(), lines(&[(288.0, 120.0, 430.0, 120.0), (288.0, 190.0, 430.0, 190.0)], "#FFFFFF", 30, 0.9), pr(g(0.8, 0.3), 0.9, 1.0)));
            layers.push(("lines".into(), lines(&[(84.0, 330.0, 300.0, 330.0), (84.0, 410.0, 250.0, 410.0)], "#FFFFFF", 30, 0.8), pr(g(0.8, 0.3), 0.85, 1.0)));
            layers.push(("beam".into(), stroke("M338 300H410M374 300V430M338 430H410", "#FFFFFF", 30), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("letter", "#4FE0D0", 1.0), ("beside", "#5FE0F0", 1.0), ("lines", "#3AA0B0", 1.0), ("beam", "#FFFFFF", 1.0)];
        }
        // K: text lines with the diple mark (>) in the margin, and the cursor, on teal
        'K' => {
            doc.background = Variants::new(plate([0.34, 0.88, 0.86], [0.02, 0.40, 0.54]));
            layers.push(("diple".into(), stroke("M70 172L124 220L70 268", "#FFFFFF", 44), pr(g(0.9, 0.3), 1.0, 1.0)));
            layers.push(("lines".into(), lines(&[(176.0, 130.0, 430.0, 130.0), (176.0, 220.0, 430.0, 220.0), (176.0, 310.0, 330.0, 310.0), (176.0, 400.0, 290.0, 400.0)], "#FFFFFF", 32, 0.9), pr(g(0.8, 0.3), 0.9, 1.0)));
            layers.push(("beam".into(), stroke("M346 290H418M382 290V440M346 440H418", "#FFFFFF", 30), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("diple", "#4FE0D0", 1.0), ("lines", "#5FE0F0", 1.0), ("beam", "#FFFFFF", 1.0)];
        }
        // L: A, the diple after it, and ruled lines under, on teal
        'L' => {
            doc.background = Variants::new(plate([0.34, 0.88, 0.86], [0.02, 0.40, 0.54]));
            layers.push(("letter".into(), stroke("M64 272L152 90L240 272M96 208H208", "#FFFFFF", 42), pr(g(0.9, 0.35), 0.96, 1.0)));
            layers.push(("diple".into(), stroke("M306 126L378 182L306 238", "#FFFFFF", 44), pr(g(0.9, 0.3), 1.0, 1.0)));
            layers.push(("lines".into(), lines(&[(72.0, 350.0, 440.0, 350.0), (72.0, 420.0, 330.0, 420.0)], "#FFFFFF", 30, 0.85), pr(g(0.8, 0.3), 0.9, 1.0)));
            dark = vec![("letter", "#4FE0D0", 1.0), ("diple", "#5FE0F0", 1.0), ("lines", "#3AA0B0", 1.0)];
        }
        // M: lines, the diple, the cursor AND a small A badge, on teal
        'M' => {
            doc.background = Variants::new(plate([0.34, 0.88, 0.86], [0.02, 0.40, 0.54]));
            layers.push(("diple".into(), stroke("M64 122L112 170L64 218", "#FFFFFF", 40), pr(g(0.9, 0.3), 1.0, 1.0)));
            layers.push(("lines".into(), lines(&[(158.0, 120.0, 440.0, 120.0), (158.0, 218.0, 440.0, 218.0), (80.0, 316.0, 300.0, 316.0)], "#FFFFFF", 32, 0.9), pr(g(0.8, 0.3), 0.9, 1.0)));
            layers.push(("badge".into(), svg("<circle cx=\"380\" cy=\"372\" r=\"96\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.5), 0.85, 1.0)));
            layers.push(("letter".into(), stroke("M338 408L380 330L422 408M352 382H408", "#0E7490", 20), pr(g(0.5, 0.0), 1.0, 1.0)));
            dark = vec![("diple", "#4FE0D0", 1.0), ("lines", "#5FE0F0", 1.0), ("badge", "#1A4A5A", 0.9)];
        }
        // H: the solid `</>` and braces, as the 3D reference does them
        'H' | 'I' => {}
        _ => unreachable!(),
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    if matches!(v, 'H' | 'I') { solid_variant(&mut doc, v); }
    darken(&mut doc, &dark);
    doc
}

fn solid_variant(doc: &mut IconDoc, v: char) {
    let shape = |d: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path fill-rule=\"evenodd\" d=\"{d}\"/></svg>");
    // a solid letter A (outline + counter)
    let a = "M8 90L42 10H58L92 90H74L67 72H33L26 90Z M39 57H61L50 29Z";
    let (plate_colours, body, material, colour) = match v {
        'H' => (([0.30, 0.46, 0.86], [0.06, 0.10, 0.34]), shape(a), Material::Glass, 0xeef4ff),
        _ => (([0.26, 0.26, 0.30], [0.05, 0.05, 0.08]), shape(a), Material::Metal, 0xe6c46a),
    };
    doc.background = Variants::new(plate(plate_colours.0, plate_colours.1));
    let rings = outlines(&body).expect("shape").0;
    let s = Solid { form: Form::Extrude, material, colour: hex(colour), rings, depth: 0.30, bevel: 0.6, turn: 0.0, tilt: 8.0, rough: 0.0, fringe: 0.0, ..Solid::default() };
    let id = doc.next_id;
    doc.next_id += 1;
    doc.nodes.push(Node { id, name: "shape".into(), kind: Kind::Layer(Layer { svg: (s.to_svg()).into(), props: Variants::new(Props { scale: 1.05, ..Props::default() }) }) });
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
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCDEFGHI".into()).chars().collect();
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
