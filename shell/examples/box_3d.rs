//! The parcel of the Packages icon made of 3D boxes, beside the drawn one: `box_3d <out.png> [reference.png]`.
use memrium_de::icondoc::{Appearance, Background, FillKind, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{Form, Material, Part, Solid};

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("box_3d <out.png> [reference.png]");
    let reference = args.next();
    let turn: f32 = std::env::var("TURN").ok().and_then(|v| v.parse().ok()).unwrap_or(45.0);
    let tilt: f32 = std::env::var("TILT").ok().and_then(|v| v.parse().ok()).unwrap_or(36.0);
    let h = [0.6, 0.56, 0.6];
    let tape = 0.13;
    let thin = 0.012;
    let s = Solid {
        form: Form::Cube,
        material: Material::Plastic,
        colour: hex(0xe6a55c),
        size: h,
        bevel: 0.12,
        turn,
        tilt,
        rough: 0.6,
        fringe: 0.0,
        light: std::env::var("LIGHT").ok().and_then(|v| v.parse().ok()).unwrap_or(35.0),
        parts: vec![
            // across the top, front to back
            Part { form: Form::Cube, size: [tape, thin, h[2] + thin], at: [0.0, h[1], 0.0], colour: hex(0xf6ead0), bevel: 0.0 },
            // and down the front
            Part { form: Form::Cube, size: [tape, h[1] * 0.42, thin], at: [0.0, h[1] * 0.58, h[2]], colour: hex(0xf6ead0), bevel: 0.0 },
        ],
        ..Solid::default()
    };
    let mut d = IconDoc::new("parcel");
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(0xfdfdfd), bottom: hex(0xe4e6ea), ..Background::default() });
    let id = d.fresh_id();
    d.nodes.push(Node { id, name: "box".into(), kind: Kind::Layer(Layer { svg: (s.to_svg()).into(), props: Variants::new(Props { scale: 1.08, ..Props::default() }) }) });
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = true;
    let n = 512;
    let mut sheet = image::RgbaImage::from_pixel(n * 2, n, image::Rgba([255, 255, 255, 255]));
    if let Some(p) = reference {
        let img = image::open(p).unwrap().to_rgba8();
        let img = image::imageops::resize(&img, n, n, image::imageops::FilterType::Lanczos3);
        image::imageops::overlay(&mut sheet, &img, 0, 0);
    }
    image::imageops::overlay(&mut sheet, &r.render(&d, Appearance::Default, n), n as i64, 0);
    sheet.save(out).unwrap();
}
