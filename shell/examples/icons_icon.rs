//! Draws the Memrium Icons icon from scratch (an isometric cardboard box with tape and a spark on a blue plate),
//! saves it as a document named `memrium-packages` and writes a preview: `package_icon <preview.png> [save]`.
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut doc = IconDoc::new("memrium-icons");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.52, 0.40, 1.0],
        bottom: [0.24, 0.16, 0.72],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, scale: 1.05, offset: [-0.02, -0.02], ..Props::default() };
    let pencil = |body: &str| svg(&format!("<g transform=\"translate(80 80) translate(256 256) rotate(45) scale(1.05) translate(-256 -256)\">{body}</g>"));
    let round = |pts: &str, fill: &str| format!("<polygon points=\"{pts}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"24\" stroke-linejoin=\"round\"/>");
    let layers = [
        ("shape", svg("<rect x=\"78\" y=\"78\" width=\"260\" height=\"260\" rx=\"84\" fill=\"#FFFFFF\"/>"), p(glass(0.7, 0.4), 0.7)),
        ("circle", svg("<circle cx=\"142\" cy=\"152\" r=\"32\" fill=\"#FFFFFF\"/>"), p(glass(0.9, 0.2), 0.97)),
        ("triangle", poly("262,124 304,192 220,192", "#FFFFFF", 18), p(glass(0.8, 0.25), 0.95)),
        ("star", poly("165,228 175,254 203,256 181,273 189,300 165,285 141,300 149,273 127,256 155,254", "#FFFFFF", 10), p(glass(0.8, 0.25), 0.95)),
        ("pencil body", pencil(&round("232,150 280,150 280,336 232,336", "#FFFFFF")), p(glass(0.8, 0.25), 0.95)),
        ("pencil tip", pencil(&round("232,346 280,346 256,404", "#FFFFFF")), p(glass(0.6, 0.35), 0.8)),
        ("eraser", pencil(&round("232,92 280,92 280,126 232,126", "#FFFFFF")), p(glass(0.6, 0.45), 0.6)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("shape","#5B45D6",1.0),("circle","#FF6FA8",1.0),("triangle","#FFD23F",1.0),("star","#4FE0E6",1.0),("pencil body","#B7A6FF",1.0),("pencil tip","#8C78FF",1.0),("eraser","#FF6FA8",1.0)]);
    if args.get(2).is_some_and(|a| a == "save") {
        match icondoc::save_generated(&doc).unwrap() { true => {}, false => eprintln!("{}: edited since, not overwritten (the new drawing is in icons-proposed/{}.memicon)", doc.name, doc.name) }
        println!("saved");
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let n = 256u32;
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, n + 40, image::Rgba([70, 80, 100, 255]));
    for (k, look) in looks.iter().enumerate() {
        let img = r.render(&doc, *look, n);
        image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20);
    }
    out.save(&args[1]).unwrap();
}
