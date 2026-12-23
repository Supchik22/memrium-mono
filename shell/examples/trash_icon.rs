//! Alternative drawings of the trash bin icons (`user-trash` empty, `user-trash-full`), `trash_icon <sheet.png> [save]`;
//! `trash_icon <sheet.png> [save A|B|C|D]`.
use memrium_de::icondoc::{self, Appearance, Background, Glass, IconContext, IconDoc, Kind, Layer, Node, Props, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// a rounded polygon: the fill with a stroke of the same colour
fn poly(points: &str, fill: &str, round: u32) -> String {
    svg(&format!("<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>"))
}


/// The dark look: lighter colours of the same bin, so it stands out on a dark window.
fn darken(doc: &mut IconDoc, set: &[(&str, &str, f32)]) {
    let rgb = |h: &str| -> [f32; 3] { let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap(); [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0] };
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = set.iter().find(|s| s.0 == n.name) {
            let new = Props { fill: Some(rgb(colour)), opacity: *op, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
}

fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }


fn build(full: bool) -> IconDoc {
    let mut doc = IconDoc::new(if full { "user-trash-full" } else { "user-trash" });
    // a thing in Files (a place), not a program: the bin itself with no plate in any look
    doc.context = IconContext::Place;
    doc.margin = 0.0;
    doc.background = Variants::new(Background::default());
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    if full {
        layers.push(("paper 1".into(), svg("<g transform=\"rotate(-14 220 160)\"><rect x=\"150\" y=\"56\" width=\"120\" height=\"190\" rx=\"22\" fill=\"#DDE6F4\"/></g>"), pr(g(0.6, 0.2), 1.0, 1.16)));
        layers.push(("paper 2".into(), svg("<g transform=\"rotate(11 300 150)\"><rect x=\"240\" y=\"44\" width=\"120\" height=\"200\" rx=\"22\" fill=\"#FFE9A8\"/></g>"), pr(g(0.6, 0.2), 1.0, 1.16)));
    }
    layers.push(("body".into(), svg("<path d=\"M140 196H372L352 418Q349 444 323 444H189Q163 444 160 418Z\" fill=\"#7E8CA3\" stroke=\"#7E8CA3\" stroke-width=\"14\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.0), 1.0, 1.16)));
    layers.push(("slats".into(), svg("<g fill=\"#3A4559\"><rect x=\"198\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/><rect x=\"246\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/><rect x=\"294\" y=\"248\" width=\"20\" height=\"150\" rx=\"10\"/></g>"), pr(g(0.3, 0.0), 0.9, 1.16)));
    if full {
        layers.push(("lid".into(), svg("<g transform=\"translate(36 -34) rotate(-24 360 150)\"><rect x=\"150\" y=\"112\" width=\"260\" height=\"56\" rx=\"28\" fill=\"#9AA8BE\"/></g>"), pr(g(0.9, 0.3), 1.0, 1.16)));
    } else {
        layers.push(("handle".into(), svg("<rect x=\"208\" y=\"74\" width=\"96\" height=\"62\" rx=\"26\" fill=\"#8592A9\"/>"), pr(g(0.8, 0.3), 1.0, 1.16)));
        layers.push(("lid".into(), svg("<rect x=\"112\" y=\"122\" width=\"288\" height=\"60\" rx=\"30\" fill=\"#9AA8BE\"/>"), pr(g(0.9, 0.3), 1.0, 1.16)));
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("body", "#8FA3C4", 1.0), ("slats", "#0C0F18", 1.0), ("lid", "#D4DEF0", 1.0), ("handle", "#B4C2DC", 1.0), ("paper 1", "#E8EEFA", 0.95), ("paper 2", "#FFD866", 1.0)]);
    doc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = [build(false), build(true)];
    if args.get(2).is_some_and(|a| a == "save") {
        for doc in &docs {
            match icondoc::save_generated(doc).unwrap() { true => println!("saved {}", doc.name), false => eprintln!("{}: edited since, not overwritten (see icons-proposed/)", doc.name) }
        }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let n = 256u32;
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, n * 2 + 60, image::Rgba([70, 80, 100, 255]));
    for (row, doc) in docs.iter().enumerate() {
        for (k, look) in looks.iter().enumerate() {
            let img = r.render(doc, *look, n);
            let (x, y) = (20 + k as i64 * (n as i64 + 20), 20 + row as i64 * (n as i64 + 20));
            // each look on the window it is seen on (no plate: the window shows through)
            let paper = if *look == Appearance::Dark { [30, 32, 38, 255] } else { [246, 246, 248, 255] };
            image::imageops::overlay(&mut out, &image::RgbaImage::from_pixel(n, n, image::Rgba(paper)), x, y);
            image::imageops::overlay(&mut out, &img, x, y);
        }
    }
    out.save(&args[1]).unwrap();
}
