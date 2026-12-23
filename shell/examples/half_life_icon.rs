//! Half-Life's classic icon, by the picture Steam gives it: the orange lambda in its thin ring on black.
//! `half_life_icon <out.png> [save]` draws every look, and small sizes of the first.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn half_life() -> IconDoc {
    let mut doc = IconDoc::new("half-life");
    doc.margin = 0.0;
    let plate = Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: [0.23, 0.23, 0.24], bottom: [0.02, 0.02, 0.02], glass: Glass { enabled: true, specular: 0.7, shadow_amount: 0.4, ..Glass::default() } };
    doc.background = Variants::new(plate);
    // drawn on the 32 squares of the original
    let paint = "<defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"1\" x2=\"0\" y2=\"31\"><stop offset=\"0\" stop-color=\"#FF7A1F\"/><stop offset=\"1\" stop-color=\"#FF5200\"/></linearGradient></defs>";
    let svg = |body: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{paint}<g transform=\"translate(256 256) scale(14.4) translate(-16 -16)\">{body}</g></svg>");
    let glass = Glass { enabled: true, specular: 0.45, shadow_amount: 0.4, ..Glass::default() };
    for (name, body) in [
        ("ring", "<circle cx=\"16\" cy=\"16\" r=\"13.9\" fill=\"none\" stroke=\"url(#g)\" stroke-width=\"2.3\"/>"),
        ("lambda", "<path d=\"M12.1 5.3 H15.9 L22.5 20.2 L24.4 19.4 L25.3 21.6 L21.2 23.4 L16.5 12.8 L11.3 23.1 H8.1 L15.2 9.8 L14.3 7.8 H12.1 Z\" fill=\"url(#g)\"/>"),
    ] {
        let id = doc.next_id;
        doc.next_id += 1;
        let props = Props { glass, ..Props::default() };
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg(body).into(), props: Variants::new(props) }) });
        // the tinted looks only change the colour: glass would wash the thin lines out
        let plain = Props { glass: Glass { specular: 0.0, shadow_amount: 0.0, ..glass }, ..props };
        for look in [Appearance::TintedLight, Appearance::TintedDark] {
            doc.nodes.last_mut().unwrap().props_mut().pin(look, plain);
        }
    }
    doc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc = half_life();
    if args.get(2).is_some_and(|a| a == "save") {
        println!("saved: {}", icondoc::save_generated(&doc).unwrap());
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark];
    let mut out = image::RgbaImage::from_pixel(looks.len() as u32 * 280 + 24, 380, image::Rgba([70, 80, 100, 255]));
    for (i, look) in looks.into_iter().enumerate() {
        image::imageops::overlay(&mut out, &r.render(&doc, look, 256), 24 + i as i64 * 280, 24);
    }
    let mut x = 24;
    for n in [64u32, 48, 32, 24, 16] {
        image::imageops::overlay(&mut out, &r.render(&doc, Appearance::Default, n), x, 300);
        x += n as i64 + 16;
    }
    out.save(&args[1]).unwrap();
}
