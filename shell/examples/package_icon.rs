//! Draws the Memrium Packages icon from scratch (an isometric cardboard box with tape and a spark on a blue plate),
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
    let mut doc = IconDoc::new("memrium-packages");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.30, 0.55, 1.0],
        bottom: [0.14, 0.28, 0.82],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    // frosted white glass, like the symbols of the other icons
    let glass = |specular: f32, translucency: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() };
    let tape = "<path d=\"M0 0\"/>";
    let _ = tape;
    let box_scale = |g: Glass, op: f32| Props { glass: g, opacity: op, scale: 1.12, offset: [-0.05, -0.05], ..Props::default() };
    let still = |g: Glass, op: f32| Props { glass: g, opacity: op, ..Props::default() };
    let layers = [
        ("left side", poly("128,188 256,262 256,404 128,330", "#FFFFFF", 26), box_scale(glass(0.4, 0.45), 0.62)),
        ("right side", poly("256,262 384,188 384,330 256,404", "#FFFFFF", 26), box_scale(glass(0.5, 0.35), 0.8)),
        ("lid", poly("256,114 384,188 256,262 128,188", "#FFFFFF", 26), box_scale(glass(0.8, 0.25), 0.96)),
        ("tape on the lid", poly("207,141 337,216 305,234 175,159", "#8FB4FF", 4), box_scale(glass(0.3, 0.5), 0.55)),
        ("tape on the side", poly("337,216 337,361 305,380 305,234", "#8FB4FF", 4), box_scale(glass(0.3, 0.5), 0.5)),
        ("badge", svg("<circle cx=\"392\" cy=\"392\" r=\"92\" fill=\"#FFFFFF\"/>"), still(glass(0.7, 0.55), 0.8)),
        ("arrow", poly("380,350 404,350 404,386 428,386 392,428 356,386 380,386", "#3C74F0", 8), still(Glass { enabled: true, specular: 0.6, bevel: 0.0, bevel_width: 0.4, shadow_amount: 0.2, ..Glass::default() }, 0.95)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("left side","#2A4FD8",1.0),("right side","#4B78FF",1.0),("lid","#9DBBFF",1.0),("tape on the lid","#E3EDFF",0.95),("tape on the side","#C9DBFF",0.95),("badge","#3B6CF5",1.0)]);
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
