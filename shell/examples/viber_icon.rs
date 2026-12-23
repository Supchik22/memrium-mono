//! Redraws the Viber icon after the current one (the desktop's `200x200Icon...webp`): a violet plate, a speech bubble drawn as a
//! thick white outline with a tail at the lower left, the handset and two waves inside it, in the glass style:
//! `viber_icon <preview.png> [save]`. The handset and waves are the shape of Papirus's Viber glyph (`assets/viber_glyph.txt`).
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

/// Everything but the plate is drawn in a 512 box and moved/enlarged together.
const SYMBOL: &str = "translate(256 256) scale(1.1) translate(-256 -267)";

/// The bubble: a round-cornered body (left 92, right 420, top 94, bottom 388) with a tail whose tip is at (160, 440).
const BUBBLE: &str = "M205 94 H307 C370 94 420 134 420 200 V282 C420 348 370 388 307 388 H240 L160 440 L146 380 C108 358 92 328 92 282 V200 C92 134 142 94 205 94 Z";

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// The dark look: the icon's own violet and white on a black plate.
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
    let mut doc = IconDoc::new("viber");
    doc.margin = 0.0;
    // the violet of the original: a pinker glow at the top, a bluer violet at the bottom
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.55, 0.38, 0.95],
        bottom: [0.36, 0.31, 0.88],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32, shadow: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: shadow, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, ..Props::default() };

    // the bubble's body, very faint (a frosted pane inside the outline)
    let body = svg(&format!("<path transform=\"{SYMBOL}\" d=\"{BUBBLE}\" fill=\"#FFFFFF\"/>"));
    // the outline
    let outline = svg(&format!("<path transform=\"{SYMBOL}\" d=\"{BUBBLE}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"26\" stroke-linejoin=\"round\"/>"));
    // the handset and the two waves (Papirus's glyph is in a 64 box; its middle (30.7, 28.4) goes to (254, 238))
    let glyph_d = include_str!("assets/viber_glyph.txt").trim();
    let s = 6.4f32;
    let (tx, ty) = (240.0 - 30.7 * s, 238.0 - 28.4 * s);
    let glyph = svg(&format!("<path transform=\"{SYMBOL} translate({tx:.1} {ty:.1}) scale({s})\" d=\"{glyph_d}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"1.6\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>"));

    let layers = [
        ("body", body, p(Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() }, 0.05)),
        ("bubble", outline, p(glass(0.9, 0.2, 0.35), 0.96)),
        ("handset", glyph, p(glass(0.85, 0.15, 0.3), 0.98)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &[("body", "#6F4DE8", 0.30), ("bubble", "#9A7BFF", 1.0), ("handset", "#F1ECFF", 1.0)]);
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
