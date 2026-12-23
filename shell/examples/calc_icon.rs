//! Draws the memrium-calc icon from scratch (an isometric cardboard box with tape and a spark on a blue plate),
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
    let mut doc = IconDoc::new("memrium-calc");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.46, 0.50, 0.60],
        bottom: [0.16, 0.18, 0.27],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, scale: 1.08, ..Props::default() };
    let layers = [
        ("body", svg("<rect x=\"118\" y=\"78\" width=\"276\" height=\"360\" rx=\"56\" fill=\"#FFFFFF\"/>"), p(glass(0.8, 0.4), 0.55)),
        ("display", svg("<rect x=\"146\" y=\"106\" width=\"220\" height=\"78\" rx=\"24\" fill=\"#FFFFFF\"/>"), p(glass(0.7, 0.2), 0.92)),
        ("keys", svg("<path d=\"M163 210H195A15 15 0 0 1 210 225V241A15 15 0 0 1 195 256H163A15 15 0 0 1 148 241V225A15 15 0 0 1 163 210ZM240 210H272A15 15 0 0 1 287 225V241A15 15 0 0 1 272 256H240A15 15 0 0 1 225 241V225A15 15 0 0 1 240 210ZM163 264H195A15 15 0 0 1 210 279V295A15 15 0 0 1 195 310H163A15 15 0 0 1 148 295V279A15 15 0 0 1 163 264ZM240 264H272A15 15 0 0 1 287 279V295A15 15 0 0 1 272 310H240A15 15 0 0 1 225 295V279A15 15 0 0 1 240 264ZM163 318H195A15 15 0 0 1 210 333V349A15 15 0 0 1 195 364H163A15 15 0 0 1 148 349V333A15 15 0 0 1 163 318ZM240 318H272A15 15 0 0 1 287 333V349A15 15 0 0 1 272 364H240A15 15 0 0 1 225 349V333A15 15 0 0 1 240 318ZM163 372H195A15 15 0 0 1 210 387V403A15 15 0 0 1 195 418H163A15 15 0 0 1 148 403V387A15 15 0 0 1 163 372ZM240 372H272A15 15 0 0 1 287 387V403A15 15 0 0 1 272 418H240A15 15 0 0 1 225 403V387A15 15 0 0 1 240 372ZM317 210H349A15 15 0 0 1 364 225V241A15 15 0 0 1 349 256H317A15 15 0 0 1 302 241V225A15 15 0 0 1 317 210ZM317 264H349A15 15 0 0 1 364 279V295A15 15 0 0 1 349 310H317A15 15 0 0 1 302 295V279A15 15 0 0 1 317 264ZM317 318H349A15 15 0 0 1 364 333V349A15 15 0 0 1 349 364H317A15 15 0 0 1 302 349V333A15 15 0 0 1 317 318Z\" fill=\"#FFFFFF\"/>"), p(glass(0.7, 0.2), 0.9)),
        ("equals", svg("<rect x=\"302\" y=\"372\" width=\"62\" height=\"46\" rx=\"15\" fill=\"#FF9F1C\"/>"), p(glass(0.8, 0.1), 1.0)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("body","#3B4252",1.0),("display","#8FE3B0",1.0),("keys","#7F8DB5",1.0)]);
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
