//! Draws the memrium-convert icon (a picture with a swap badge on an amber plate),
//! saves it as a document named `memrium-convert` and writes a preview: `convert_icon <preview.png> [save]`.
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
    let mut doc = IconDoc::new("memrium-convert");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [1.0, 0.78, 0.25],
        bottom: [0.93, 0.50, 0.04],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, scale: 1.12, offset: [-0.012, -0.02], ..Props::default() };
    let own = |g: Glass, op: f32| Props { glass: g, opacity: op, ..Props::default() };
    let layers = [
        ("frame", svg("<rect x=\"70\" y=\"96\" width=\"290\" height=\"250\" rx=\"48\" fill=\"#FFFFFF\"/>"), p(glass(0.8, 0.45), 0.55)),
        ("hills", svg("<path d=\"M92 330V292L170 216L226 272L270 232L338 300V330Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"24\" stroke-linejoin=\"round\"/>"), p(glass(0.7, 0.15), 0.95)),
        ("sun", svg("<circle cx=\"272\" cy=\"162\" r=\"30\" fill=\"#FFFFFF\"/>"), p(glass(0.7, 0.1), 0.95)),
        ("badge", svg("<circle cx=\"352\" cy=\"352\" r=\"112\" fill=\"#FFFFFF\"/>"), own(glass(0.9, 0.5), 0.88)),
        ("arrows", svg("<g fill=\"none\" stroke=\"#F08A00\" stroke-width=\"20\" stroke-linecap=\"round\"><path d=\"M298 352A54 54 0 0 1 396 330\"/><path d=\"M406 352A54 54 0 0 1 308 374\"/></g><path d=\"M370 340H420V288Z\" fill=\"#F08A00\" stroke=\"#F08A00\" stroke-width=\"8\" stroke-linejoin=\"round\"/><path d=\"M334 364H284V416Z\" fill=\"#F08A00\" stroke=\"#F08A00\" stroke-width=\"8\" stroke-linejoin=\"round\"/>"), own(glass(0.6, 0.0), 1.0)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("frame","#7A4F00",1.0),("hills","#FFC83D",1.0),("sun","#FFE9A8",1.0),("badge","#FFB52E",1.0),("arrows","#1A1205",1.0)]);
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
