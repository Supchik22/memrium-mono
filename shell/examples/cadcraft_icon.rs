//! Redraws the original CadCraft icon (flatpak ai.storyteller.cadcraft: a blue plate with a drawing grid, a cream
//! set-square with ticks on its edge, a compass arc, a pivot dot and an orange dot) in the glass style:
//! `cadcraft_icon <preview.png> [save]`. Same composition as the original, only the colours, plate and glass are ours.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

/// The symbol (everything but the grid) is drawn in the original's 512 box and moved/enlarged together: the group's
/// middle (287, 259) goes to the plate's middle and the whole thing is 1.1 times bigger.
const SYMBOL: &str = "translate(256 256) scale(1.1) translate(-287 -259)";

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// A right triangle with the right angle at the bottom left: left edge `x0`, bottom edge `y1`, diagonal `y = x + c`,
/// moved in by `d` (a negative `d` grows it).
fn tri(x0: f32, y1: f32, c: f32, d: f32) -> String {
    let c = c + d * std::f32::consts::SQRT_2;
    let (x0, y1) = (x0 + d, y1 - d);
    format!("M{x0:.1} {:.1} L{x0:.1} {y1:.1} L{:.1} {y1:.1} Z", x0 + c, y1 - c)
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut doc = IconDoc::new("ai.storyteller.cadcraft");
    doc.margin = 0.0;
    // the original's blue (#14A0C8), lighter at the top and deeper at the bottom
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.22, 0.72, 0.90],
        bottom: [0.05, 0.50, 0.72],
        glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32, shadow: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: shadow, ..Glass::default() };
    let p = |g: Glass, op: f32| Props { glass: g, opacity: op, ..Props::default() };

    // the grid of the drawing paper: thin lines every 64 px, as in the original
    let mut grid = String::new();
    for k in 1..8 {
        let v = k * 64;
        grid += &format!("M{v} 44 V468 M44 {v} H468 ");
    }
    let grid = svg(&format!("<path d=\"{grid}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"5\" stroke-linecap=\"round\"/>"));

    // the set-square: outer triangle (100,100)-(100,418)-(418,418) with a hole, drawn as the fill plus a round stroke of the
    // same colour; the outer path is moved in and the hole grown by half the stroke so the sizes are the visible ones
    let w = 24.0;
    let body = svg(&format!(
        "<path transform=\"{SYMBOL}\" d=\"{} {}\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"{w}\" stroke-linejoin=\"round\"/>",
        tri(100.0, 418.0, 0.0, w / 2.0),
        tri(154.0, 372.0, 56.0, -w / 2.0)
    ));
    // the ticks of the ruler along the left edge
    let mut t = String::new();
    for k in 0..8 {
        t += &format!("M114 {y} H134 ", y = 150 + k * 36);
    }
    let ticks = svg(&format!("<path transform=\"{SYMBOL}\" d=\"{t}\" fill=\"none\" stroke=\"#0A5C7E\" stroke-width=\"9\" stroke-linecap=\"round\"/>"));
    let arc = svg(&format!("<path transform=\"{SYMBOL}\" d=\"M302 138 A163 163 0 0 1 463 258\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"22\" stroke-linecap=\"round\"/>"));
    let pivot = svg(&format!("<circle transform=\"{SYMBOL}\" cx=\"322\" cy=\"280\" r=\"21\" fill=\"#FFFFFF\"/>"));
    let spark = svg(&format!("<circle transform=\"{SYMBOL}\" cx=\"452\" cy=\"284\" r=\"20\" fill=\"#FF8A3C\"/>"));

    let layers = [
        ("grid", grid, p(Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() }, 0.42)),
        ("set-square", body, p(glass(0.85, 0.12, 0.35), 0.97)),
        ("ticks", ticks, p(Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() }, 0.75)),
        ("arc", arc, p(glass(0.8, 0.2, 0.3), 0.96)),
        ("pivot", pivot, p(glass(0.7, 0.2, 0.3), 0.96)),
        ("spark", spark, p(glass(0.8, 0.0, 0.3), 1.0)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    // dark look: the original's own colours (cream square, blue lines) on black
    darken(&mut doc, &[("grid", "#1F9CC4", 0.45), ("set-square", "#F0E8D8", 1.0), ("ticks", "#3A3528", 0.8), ("arc", "#38BDE6", 1.0), ("pivot", "#38BDE6", 1.0)]);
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
