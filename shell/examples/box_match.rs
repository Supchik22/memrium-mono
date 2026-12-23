//! The Packages icon's drawn parcel against the same parcel as a 3D object on the same plate: `box_match <out.png>`.
//! Writes the drawing, the object and their difference side by side, and prints how far apart they are. The object's
//! measures come from the environment (A, H, BEVEL, TAPE, TX, TC, TILT, TURN, LIGHT, SCALE, OX, OY, SHADOW); the best match
//! found is the default. Also writes the 3D parcel as `parcel-3d.memicon` beside the picture.
use memrium_de::icondoc::{self, Appearance, Glass, Kind, Layer, Node, Props, ShadowKind, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{Form, Material, Part, Solid};

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn env(name: &str, or: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// The box of the pixels that differ from the plate.
fn bbox(img: &image::RgbaImage, plate: &image::RgbaImage) -> [u32; 4] {
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for (x, y, p) in img.enumerate_pixels() {
        let q = plate.get_pixel(x, y);
        let d: i32 = (0..3).map(|c| (p[c] as i32 - q[c] as i32).abs()).sum();
        if d > 60 {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    b
}

fn main() {
    let out = std::env::args().nth(1).expect("box_match <out.png>");
    let home = std::env::var("HOME").unwrap();
    let doc = icondoc::load(std::path::Path::new(&format!("{home}/.local/share/memrium/icons/memrium-packages.memicon"))).unwrap();
    let a = env("A", 0.62);
    let h = [a, a * env("H", 0.961), a];
    let tape = a * env("TAPE", 0.25);
    let thin = 0.003;
    let tx = env("TX", -0.04);
    let tc = u32::from_str_radix(&std::env::var("TC").unwrap_or("f0e4cc".into()), 16).unwrap();
    let solid = Solid {
        form: Form::Cube,
        material: Material::Plastic,
        colour: hex(0xedb878),
        size: h,
        bevel: env("BEVEL", 0.12),
        turn: env("TURN", 45.0),
        tilt: env("TILT", 35.26),
        light: env("LIGHT", 35.0),
        fringe: 0.0,
        parts: vec![
            Part { form: Form::Cube, size: [tape, thin, h[2] - 0.05], at: [tx, h[1], 0.05], colour: hex(tc), bevel: 0.0 },
            Part { form: Form::Cube, size: [tape, h[1] * 0.965, thin], at: [tx, h[1] * 0.035, h[2]], colour: hex(tc), bevel: 0.0 },
        ],
        ..Solid::default()
    };
    let mut mine = doc.clone();
    mine.nodes.clear();
    let id = mine.fresh_id();
    let glass = Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow: ShadowKind::Neutral, shadow_amount: env("SHADOW", 0.5), ..Glass::default() };
    mine.nodes.push(Node { id, name: "parcel".into(), kind: Kind::Layer(Layer { svg: (solid.to_svg()).into(), props: Variants::new(Props { scale: env("SCALE", 1.08), offset: [env("OX", 0.0077), env("OY", 0.0125)], glass, ..Props::default() }) }) });
    let mut plate = doc.clone();
    plate.nodes.clear();
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = true;
    let n = 512;
    let (want, got, empty) = (r.render(&doc, Appearance::Default, n), r.render(&mine, Appearance::Default, n), r.render(&plate, Appearance::Default, n));
    let mut sheet = image::RgbaImage::from_pixel(n * 3, n, image::Rgba([255, 255, 255, 255]));
    image::imageops::overlay(&mut sheet, &want, 0, 0);
    image::imageops::overlay(&mut sheet, &got, n as i64, 0);
    let mut err = 0.0f64;
    for (x, y, p) in want.enumerate_pixels() {
        let q = got.get_pixel(x, y);
        let d: Vec<i32> = (0..3).map(|c| p[c] as i32 - q[c] as i32).collect();
        err += d.iter().map(|v| v.abs() as f64).sum::<f64>();
        let k = |v: i32| (128 + v * 3).clamp(0, 255) as u8;
        sheet.put_pixel(x + 2 * n, y, image::Rgba([k(d[0]), k(d[1]), k(d[2]), 255]));
    }
    println!("mean error {:.2} (of 255 a channel)", err / (n * n * 3) as f64);
    println!("drawn box {:?}\n3D box    {:?}", bbox(&want, &empty), bbox(&got, &empty));
    sheet.save(&out).unwrap();
    // the 3D parcel as a document, beside the picture
    let doc_path = std::path::Path::new(&out).with_file_name("parcel-3d.memicon");
    mine.name = "parcel-3d".into();
    icondoc::save(&doc_path, &mine).unwrap();
}
