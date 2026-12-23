//! Draws the memrium-maps icon from scratch (an isometric cardboard box with tape and a spark on a blue plate),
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
    let mut doc = IconDoc::new("memrium-maps");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.992, 0.992, 0.992],
        bottom: [0.894, 0.902, 0.894],
        glass: Glass { enabled: true, specular: 1.0, shadow_amount: 0.4, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, scale: 1.1, offset: [-0.02, 0.0], ..Props::default() };
    let layers = [
        ("globe", svg("<circle cx=\"236\" cy=\"286\" r=\"156\" fill=\"#2E9BFF\"/>"), p(glass(0.85, 0.15), 0.95)),
        ("land", svg("<g fill=\"#3FD07A\" stroke=\"#3FD07A\" stroke-width=\"10\" stroke-linejoin=\"round\"><path d=\"M150 250 C150 210 200 190 230 210 C250 230 240 260 210 275 C180 290 150 280 150 250Z\"/><path d=\"M270 300 C300 290 340 300 345 330 C348 360 320 380 292 372 C265 362 255 320 270 300Z\"/></g>"), p(glass(0.5, 0.1), 0.95)),
        ("grid", svg("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linecap=\"round\"><ellipse cx=\"236\" cy=\"286\" rx=\"68\" ry=\"150\"/><path d=\"M88 286 H384\"/><path d=\"M108 214 Q236 250 364 214\"/><path d=\"M108 358 Q236 394 364 358\"/></g>"), p(Glass::default(), 0.45)),
        ("route", svg("<path d=\"M130 392 C190 322 250 392 312 296\" fill=\"none\" stroke=\"#FF8A1F\" stroke-width=\"22\" stroke-dasharray=\"1 38\" stroke-linecap=\"round\"/>"), p(glass(0.6, 0.0), 1.0)),
        ("pin", svg("<path d=\"M352 268 C298 202 288 180 288 150 A64 64 0 0 1 416 150 C416 180 406 202 352 268Z\" fill=\"#FF3B4E\" stroke=\"#FF3B4E\" stroke-width=\"12\" stroke-linejoin=\"round\"/>"), p(glass(0.9, 0.05), 1.0)),
        ("pin hole", svg("<circle cx=\"352\" cy=\"150\" r=\"26\" fill=\"#FFFFFF\"/>"), p(Glass::default(), 1.0)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[]);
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
