//! Draws a white rounded square with each glass setting on its own, as Apple's Icon Composer shows them (blur, shadow,
//! specular, opacity, translucency), over a dark checker: `glass_params <out.png> [cpu]`.
use memrium_de::icondoc::{Appearance, Background, Glass, IconDoc, Kind, Layer, Node, Props, Shape, ShadowKind, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn doc(g: Glass, opacity: f32) -> IconDoc {
    let mut d = IconDoc::new("params");
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::None, ..Background::default() });
    let rect = |x: u32, y: u32, w: u32, fill: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{w}\" rx=\"{}\" fill=\"{fill}\"/></svg>", w / 4);
    let mut add = |name: &str, svg: String, props: Props| {
        let id = d.next_id;
        d.next_id += 1;
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(props) }) });
    };
    let none = Glass { enabled: false, ..Glass::default() };
    add("behind", rect(220, 220, 220, "#BBBBBB"), Props { glass: none, opacity: 0.8, ..Props::default() });
    add("front", rect(70, 70, 260, "#FFFFFF"), Props { glass: g, opacity, ..Props::default() });
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let base = Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow: ShadowKind::None, shadow_amount: 0.0, ..Glass::default() };
    let cases = [
        ("blur", Glass { blur: 1.0, ..base }, 1.0),
        ("shadow", Glass { shadow: ShadowKind::Neutral, shadow_amount: 0.8, ..base }, 1.0),
        ("specular", Glass { specular: 1.0, ..base }, 0.0),
        ("opacity", base, 0.5),
        ("translucency", Glass { translucency: 0.9, ..base }, 1.0),
    ];
    let n = 220u32;
    let mut out = image::RgbaImage::from_pixel(cases.len() as u32 * (n + 20) + 20, n + 40, image::Rgba([0, 0, 0, 255]));
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = args.get(2).is_some_and(|a| a == "cpu");
    for (k, (_, g, op)) in cases.iter().enumerate() {
        let img = r.render(&doc(*g, *op), Appearance::Default, n);
        // a dark checker under it, to see through
        let (x0, y0) = (20 + k as u32 * (n + 20), 20);
        for y in 0..n {
            for x in 0..n {
                let c = if (x / 28 + y / 28) % 2 == 0 { 58 } else { 84 };
                let p = img.get_pixel(x, y);
                let a = p[3] as f32 / 255.0;
                let px = out.get_pixel_mut(x0 + x, y0 + y);
                let base = if k == 3 || k == 4 { c as f32 } else { 0.0 };
                for ch in 0..3 {
                    px[ch] = (p[ch] as f32 * a + base * (1.0 - a)) as u8;
                }
            }
        }
    }
    out.save(&args[1]).unwrap();
}
