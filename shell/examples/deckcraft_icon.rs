//! Draws the DeckCraft icon from scratch (an isometric cardboard box with tape and a spark on a blue plate),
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
    let mut doc = IconDoc::new("ai.storyteller.deckcraft");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [1.0, 0.64, 0.22],
        bottom: [0.90, 0.32, 0.08],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, scale: 1.1, ..Props::default() };
    let layers = [
        ("screen", svg("<rect x=\"92\" y=\"96\" width=\"328\" height=\"262\" rx=\"44\" fill=\"#FFFFFF\"/>"), p(glass(0.85, 0.4), 0.6)),
        ("bar short", svg("<rect x=\"146\" y=\"236\" width=\"52\" height=\"74\" rx=\"14\" fill=\"#FFFFFF\"/>"), p(glass(0.7, 0.2), 0.9)),
        ("bar middle", svg("<rect x=\"230\" y=\"196\" width=\"52\" height=\"114\" rx=\"14\" fill=\"#FFFFFF\"/>"), p(glass(0.7, 0.2), 0.93)),
        ("bar tall", svg("<rect x=\"314\" y=\"152\" width=\"52\" height=\"158\" rx=\"14\" fill=\"#FFFFFF\"/>"), p(glass(0.8, 0.15), 0.97)),
        ("stand", svg("<path d=\"M256 362 V420 M178 422 H334\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"30\" stroke-linecap=\"round\"/>"), p(glass(0.6, 0.3), 0.8)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("screen","#8A3E10",1.0),("bar short","#FF9A3D",1.0),("bar middle","#FFC27A",1.0),("bar tall","#FFE08A",1.0),("stand","#D9702A",1.0)]);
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
