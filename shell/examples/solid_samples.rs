//! Sample icons made of 3D objects, to show what the editor can do: `solid_samples <out dir> [px]`. Writes every icon as a
//! `.memicon` document into the folder, and a sheet of them all (light and dark) as `sheet.png`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{outlines, Form, Material, Solid};

fn layer(doc: &mut IconDoc, svg: String, offset: [f32; 2], scale: f32) {
    let id = doc.fresh_id();
    doc.nodes.push(Node { id, name: format!("layer {id}"), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props { offset, scale, ..Props::default() }) }) });
}

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// A plate with a gradient from `top` to `bottom`, or the system's plate when there is none.
fn icon(name: &str, plate: Option<(u32, u32)>) -> IconDoc {
    let mut d = IconDoc::new(name);
    let mut b = Background { shape: Shape::Squircle, fill: FillKind::System, ..Background::default() };
    if let Some((top, bottom)) = plate {
        b.fill = FillKind::Gradient;
        b.top = hex(top);
        b.bottom = hex(bottom);
    }
    d.background = Variants::new(b);
    d
}

fn shape(path: &str) -> Vec<Vec<[f32; 2]>> {
    outlines(&format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path fill-rule=\"evenodd\" d=\"{path}\"/></svg>")).expect(path).0
}

fn circle_path(cx: f32, cy: f32, r: f32) -> String {
    format!("M{} {cy} A{r} {r} 0 1 0 {} {cy} A{r} {r} 0 1 0 {} {cy} Z", cx - r, cx + r, cx - r)
}

fn gear() -> String {
    let teeth = 9;
    let mut d = String::new();
    for i in 0..teeth * 4 {
        let a = std::f32::consts::TAU * i as f32 / (teeth * 4) as f32;
        let r = if i % 4 < 2 { 46.0 } else { 36.0 };
        d += &format!("{}{:.2} {:.2} ", if i == 0 { "M" } else { "L" }, 50.0 + r * a.cos(), 50.0 + r * a.sin());
    }
    d + "Z " + &circle_path(50.0, 50.0, 15.0)
}

fn flatten(s: Solid) -> Solid {
    let (turn, tilt) = match s.form {
        // (a ring and a gem read only from a little above)
        Form::Torus => (0.0, -62.0),
        Form::Gem => (0.0, 12.0),
        Form::Cube => (0.0, 0.0),
        _ => (0.0, 4.0),
    };
    let depth = match s.form {
        Form::Extrude | Form::Star => 0.16,
        _ => s.depth,
    };
    Solid { turn, tilt, roll: 0.0, depth, bevel: s.bevel.max(0.85), ..s }
}

const STRIPES: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\"><rect x=\"40\" y=\"130\" width=\"432\" height=\"60\" rx=\"30\" fill=\"#ff4d6a\"/><rect x=\"40\" y=\"226\" width=\"432\" height=\"60\" rx=\"30\" fill=\"#35c759\"/><rect x=\"40\" y=\"322\" width=\"432\" height=\"60\" rx=\"30\" fill=\"#4a7dff\"/></svg>";

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("solid_samples <out dir> [px]"));
    let n: u32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(256);
    std::fs::create_dir_all(&out).unwrap();
    let ex = |rings, material, colour, depth, bevel| Solid { form: Form::Extrude, rings, material, colour, depth, bevel, turn: 22.0, tilt: 14.0, ..Solid::default() };
    let flat = std::env::var("FLAT").is_ok_and(|v| v == "1");
    let mut docs = Vec::new();
    let mut one = |name: &str, plate: Option<(u32, u32)>, under: Option<&str>, s: Solid, scale: f32| {
        let mut d = icon(name, plate);
        if let Some(svg) = under {
            layer(&mut d, svg.to_string(), [0.0, 0.0], 1.0);
        }
        // FLAT=1: seen from the front as the flat icons are, thin, with only the rounded edge to tell it is solid
        let s = if flat { flatten(s) } else { s };
        layer(&mut d, s.to_svg(), [0.0, 0.0], scale);
        docs.push(d);
    };

    one("crystal-star", Some((0x6d4bd8, 0x2a1a6e)), None, Solid { colour: [0.97, 0.97, 1.0], dispersion: 1.0, ..Solid::of(Form::Star) }, 0.9);
    one("diamond", Some((0x1c2340, 0x05070f)), None, Solid { colour: [0.92, 0.96, 1.0], ior: 2.4, dispersion: 1.0, ..Solid::of(Form::Gem) }, 0.88);
    one("heart", Some((0xffd6e4, 0xff8fb3)), None, ex(shape("M50 88 C20 66 6 50 6 32 C6 18 17 8 30 8 C39 8 46 13 50 20 C54 13 61 8 70 8 C83 8 94 18 94 32 C94 50 80 66 50 88 Z"), Material::Jelly, hex(0xff4f86), 0.45, 0.9), 0.86);
    one("bolt", Some((0x2b2b30, 0x0b0b0e)), None, ex(shape("M58 4 L18 56 L46 56 L38 96 L82 40 L54 40 Z"), Material::Metal, hex(0xffc94a), 0.32, 0.55), 0.86);
    one("play", None, None, ex(shape("M30 14 C26 12 22 14 22 19 L22 81 C22 86 26 88 30 86 L84 54 C88 52 88 48 84 46 Z"), Material::Plastic, hex(0xff3b30), 0.38, 0.9), 0.78);
    one("chat", Some((0x5fe08a, 0x1f9d55)), None, ex(shape("M50 10 C74 10 92 25 92 44 C92 63 74 78 50 78 C45 78 40 77 36 76 L16 90 L21 70 C12 63 8 54 8 44 C8 25 26 10 50 10 Z"), Material::Glass, hex(0xe8fff0), 0.4, 0.9), 0.86);
    one("cloud", Some((0x8fd3ff, 0x2f7ff0)), None, ex(shape("M28 76 C14 76 6 66 6 55 C6 44 15 36 26 36 C28 22 40 14 52 14 C66 14 77 24 79 37 C89 38 96 46 96 56 C96 67 87 76 76 76 Z"), Material::Jelly, hex(0xf2f8ff), 0.42, 1.0), 0.88);
    one("gear", Some((0xc9ced6, 0x7b828d)), None, ex(shape(&gear()), Material::Metal, hex(0xe3e7ee), 0.3, 0.35), 0.86);
    one("donut", Some((0xd7f7e8, 0x8fe0c0)), None, Solid { material: Material::Plastic, colour: hex(0xff8fb8), ..Solid::of(Form::Torus) }, 0.86);
    one("lens", None, Some(STRIPES), Solid { colour: [0.97, 0.98, 1.0], dispersion: 0.9, rough: 0.0, ..Solid::of(Form::Sphere) }, 0.78);
    one("coin", Some((0x3a2a10, 0x120c03)), None, Solid { form: Form::Extrude, rings: shape(&circle_path(50.0, 50.0, 46.0)), material: Material::Metal, colour: hex(0xffcf5a), depth: 0.16, bevel: 0.7, turn: 38.0, tilt: 18.0, rough: 0.12, ..Solid::default() }, 0.86);
    one("blobs", Some((0x2a1240, 0x0d0618)), None, Solid { material: Material::Jelly, colour: hex(0xff9a5a), count: 5, merge: 0.55, seed: 3, ..Solid::of(Form::Blobs) }, 0.9);
    one("ice-cube", Some((0x5ad1d1, 0x138a9c)), None, Solid { colour: hex(0xdaf6ff), bevel: 0.7, dispersion: 0.7, density: 0.2, ..Solid::of(Form::Cube) }, 0.82);
    one("pin", None, None, ex(shape(&("M50 96 C38 80 16 60 16 38 C16 19 31 6 50 6 C69 6 84 19 84 38 C84 60 62 80 50 96 Z ".to_string() + &circle_path(50.0, 38.0, 13.0))), Material::Plastic, hex(0x34c759), 0.4, 0.8), 0.84);
    one("shield", Some((0x1a2a52, 0x070c1c)), None, ex(shape("M50 6 L86 18 C86 52 74 78 50 94 C26 78 14 52 14 18 Z"), Material::Glass, hex(0x8ab8ff), 0.42, 0.8), 0.84);
    // the stack of plates
    let mut stack = icon("layers", Some((0xeef3ff, 0xbcd0f5)));
    for (c, y) in [(0x8fb3f2, 0.2), (0x5ad99a, 0.0), (0x4d8dff, -0.2)] {
        layer(&mut stack, Solid { colour: hex(c), density: 0.5, ..Solid::of(Form::Slab) }.to_svg(), [0.0, y], 0.8);
    }
    docs.push(stack);

    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = true;
    let cols = 4;
    let rows = (docs.len() as u32).div_ceil(cols);
    let gap = n / 16;
    let cell = n + gap;
    let mut sheet = image::RgbaImage::from_pixel(cols * cell * 2 + gap, rows * cell + gap, image::Rgba([96, 112, 140, 255]));
    for (i, d) in docs.iter().enumerate() {
        icondoc::save(&out.join(format!("{}.memicon", d.name)), d).unwrap();
        let (x, y) = (gap + i as u32 % cols * cell, gap + i as u32 / cols * cell);
        let t = std::time::Instant::now();
        image::imageops::overlay(&mut sheet, &r.render(d, Appearance::Default, n), x as i64, y as i64);
        image::imageops::overlay(&mut sheet, &r.render(d, Appearance::Dark, n), (x + cols * cell) as i64, y as i64);
        eprintln!("{}: {:?}", d.name, t.elapsed());
    }
    sheet.save(out.join("sheet.png")).unwrap();
}
