//! Preview of 3D objects in icons: every form and material on a plate with stripes behind it: `solid_sheet <out.png> [px]`.
use memrium_de::icondoc::{Appearance, IconDoc, Kind, Layer, Node, Props, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{Form, Material, Solid};

fn layer(doc: &mut IconDoc, svg: String, offset: [f32; 2], scale: f32) {
    let id = doc.next_id;
    doc.next_id += 1;
    doc.nodes.push(Node { id, name: "l".into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props { offset, scale, ..Props::default() }) }) });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("solid_sheet <out.png> [px]");
    let n: u32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(256);
    let stripes = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\"><rect x=\"40\" y=\"130\" width=\"432\" height=\"60\" rx=\"30\" fill=\"#ff4d6a\"/><rect x=\"40\" y=\"226\" width=\"432\" height=\"60\" rx=\"30\" fill=\"#35c759\"/><rect x=\"40\" y=\"322\" width=\"432\" height=\"60\" rx=\"30\" fill=\"#4a7dff\"/></svg>".to_string();
    let star_rings = memrium_de::solid::outlines("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path d=\"M50 5 L61 38 L96 38 L68 59 L79 93 L50 72 L21 93 L32 59 L4 38 L39 38 Z M50 40 A10 10 0 1 0 50.01 40 Z\"/></svg>").unwrap().0;
    let mut shapes: Vec<(Solid, bool)> = vec![
        (Solid { colour: [0.95, 0.97, 1.0], ..Solid::of(Form::Star) }, true),
        (Solid { colour: [0.7, 1.0, 0.75], ..Solid::of(Form::Star) }, false),
        (Solid { colour: [0.75, 0.88, 1.0], ..Solid::of(Form::Gem) }, true),
        (Solid { colour: [1.0, 0.85, 0.5], material: Material::Glass, ..Solid::of(Form::Cube) }, true),
        (Solid { colour: [0.55, 0.75, 1.0], material: Material::Jelly, ..Solid::of(Form::Blobs) }, true),
        (Solid { colour: [0.95, 0.45, 0.35], material: Material::Plastic, ..Solid::of(Form::Torus) }, false),
        (Solid { colour: [1.0, 0.78, 0.35], material: Material::Metal, rough: 0.15, ..Solid::of(Form::Sphere) }, false),
        (Solid { colour: [0.85, 0.87, 0.9], material: Material::Metal, rough: 0.05, ..Solid::of(Form::Cylinder) }, false),
        (Solid { colour: [0.6, 0.85, 1.0], rings: star_rings, depth: 0.3, bevel: 0.6, turn: 25.0, tilt: 15.0, ..Solid::of(Form::Extrude) }, true),
    ];
    // the stack of plates
    let mut stack = IconDoc::new("stack");
    for (c, y) in [([0.55, 0.7, 0.95], 0.2), ([0.35, 0.85, 0.6], 0.0), ([0.3, 0.55, 1.0], -0.2)] {
        layer(&mut stack, Solid { colour: c, density: 0.5, ..Solid::of(Form::Slab) }.to_svg(), [0.0, y], 0.8);
    }
    let mut docs: Vec<IconDoc> = shapes.drain(..).map(|(s, stripes_under)| {
        let mut d = IconDoc::new("x");
        if stripes_under {
            layer(&mut d, stripes.clone(), [0.0, 0.0], 1.0);
        }
        layer(&mut d, s.to_svg(), [0.0, 0.0], 0.92);
        d
    }).collect();
    docs.push(stack);
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = true;
    let cols = 5;
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut sheet = image::RgbaImage::from_pixel(n * cols, n * rows * 2, image::Rgba([110, 130, 160, 255]));
    for (i, d) in docs.iter().enumerate() {
        let (x, y) = (i as u32 % cols * n, i as u32 / cols * n * 2);
        let t = std::time::Instant::now();
        image::imageops::overlay(&mut sheet, &r.render(d, Appearance::Default, n), x as i64, y as i64);
        image::imageops::overlay(&mut sheet, &r.render(d, Appearance::Dark, n), x as i64, (y + n) as i64);
        eprintln!("{i}: {:?}", t.elapsed());
    }
    sheet.save(out).unwrap();
}
