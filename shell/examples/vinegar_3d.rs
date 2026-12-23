//! The Vinegar wine glass as real 3D objects (turned on a lathe): `vinegar_3d <sheet.png> [save A|B|C|D]`.
//! TILT and TURN (degrees) change the view.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{Form, Material, Solid};

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// The line of (radius, height) points turned about the upright axis, as a model.
fn lathe(line: &[[f32; 2]]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    const AROUND: usize = 72;
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for p in line {
        for i in 0..AROUND {
            let a = std::f32::consts::TAU * i as f32 / AROUND as f32;
            points.push([p[0] * a.cos(), p[1], p[0] * a.sin()]);
        }
    }
    for (k, w) in line.windows(2).enumerate() {
        for i in 0..AROUND {
            let j = (i + 1) % AROUND;
            let at = |row: usize, c: usize| (row * AROUND + c) as u32;
            // (a ring that closes on the axis has one point: no sliver)
            if w[0][0] > 1e-4 {
                faces.push([at(k, i), at(k + 1, i), at(k, j)]);
            }
            if w[1][0] > 1e-4 {
                faces.push([at(k, j), at(k + 1, i), at(k + 1, j)]);
            }
        }
    }
    (points, faces)
}

/// A smooth curve through the points (Catmull-Rom), `per` steps between two of them.
fn spline(pts: &[[f32; 2]], per: usize) -> Vec<[f32; 2]> {
    let at = |i: isize| pts[i.clamp(0, pts.len() as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..pts.len() as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..per {
            let t = k as f32 / per as f32;
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push([f(a[0], b[0], c[0], d[0]).max(0.0), f(a[1], b[1], c[1], d[1])]);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

/// The bowl: a shell, its outside from the rim down and its inside back up.
fn bowl() -> Vec<[f32; 2]> {
    let mut line = spline(&[[0.50, 0.80], [0.535, 0.62], [0.50, 0.40], [0.40, 0.18], [0.22, 0.02], [0.07, -0.07], [0.045, -0.10]], 8);
    line.extend(spline(&[[0.01, -0.07], [0.15, 0.06], [0.33, 0.20], [0.43, 0.41], [0.495, 0.62], [0.465, 0.80], [0.50, 0.80]], 8));
    line
}

/// The wine: its flat top, then down inside the bowl.
fn wine() -> Vec<[f32; 2]> {
    let mut line = vec![[0.0, 0.46], [0.455, 0.46]];
    line.extend(spline(&[[0.455, 0.46], [0.45, 0.42], [0.355, 0.20], [0.18, 0.06], [0.0, 0.03]], 8));
    line
}

fn foot() -> Vec<[f32; 2]> {
    let mut line = vec![[0.0, -0.08], [0.04, -0.08]];
    line.extend(spline(&[[0.04, -0.08], [0.036, -0.60], [0.07, -0.70], [0.30, -0.76], [0.44, -0.80]], 8));
    line.extend([[0.44, -0.84], [0.0, -0.84]]);
    line
}

fn solid(line: &[[f32; 2]], material: Material, colour: u32, turn: f32, tilt: f32) -> Solid {
    let (points, faces) = lathe(line);
    Solid { form: Form::Model, material, colour: hex(colour), points, faces, turn, tilt, bevel: 0.0, rough: std::env::var("ROUGH").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0), fringe: 0.0, ..Solid::default() }
}

fn build(v: char, turn: f32, tilt: f32) -> IconDoc {
    let mut d = IconDoc::new("org.vinegarhq.Vinegar");
    d.margin = 0.0;
    let plate = |top: u32, bottom: u32| Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(top), bottom: hex(bottom), glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() } };
    let (bg, mf, mw, mb) = match v {
        'A' => (plate(0xfdfdfd, 0xe4e6ea), (Material::Glass, 0xe8f0ff), (Material::Plastic, 0xb0102c), (Material::Glass, 0xeaf2ff)),
        'B' => (plate(0xcc3350, 0x5c0a24), (Material::Glass, 0xffffff), (Material::Plastic, 0xff4468), (Material::Glass, 0xffffff)),
        'C' => (plate(0xf4efe6, 0xd8d0c2), (Material::Metal, 0xd8dce4), (Material::Plastic, 0x8e0f2a), (Material::Glass, 0xf4f8ff)),
        _ => (plate(0x3a2c5a, 0x120c24), (Material::Metal, 0xe6c46a), (Material::Plastic, 0xd0245a), (Material::Glass, 0xf0e8ff)),
    };
    d.background = Variants::new(bg);
    let mut put = |name: &str, s: Solid| {
        let id = d.fresh_id();
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (s.to_svg()).into(), props: Variants::new(Props { scale: 1.12, offset: [0.0, 0.02], ..Props::default() }) }) });
    };
    put("stem and foot", solid(&foot(), mf.0, mf.1, turn, tilt));
    put("bowl", solid(&bowl(), mb.0, mb.1, turn, tilt));
    put("wine", solid(&wine(), mw.0, mw.1, turn, tilt));
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (turn, tilt) = (num("TURN", 0.0), num("TILT", 14.0));
    if args.get(2).is_some_and(|a| a == "save") {
        match icondoc::save_generated(&build(args[3].chars().next().unwrap(), turn, tilt)).unwrap() { true => println!("saved"), false => eprintln!("edited since, not overwritten") }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = true;
    let n: u32 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
    // SINGLE=<dir>: each variant as a picture of its own, one file for every look
    if let Ok(dir) = std::env::var("SINGLE") {
        for v in std::env::var("VARS").unwrap_or("B".into()).chars() {
            let doc = build(v, turn, tilt);
            for (look, name) in [(Appearance::Default, "default"), (Appearance::Dark, "dark")] {
                r.render(&doc, look, n).save(format!("{dir}/vinegar-{v}-{name}-{n}.png")).unwrap();
            }
        }
        return;
    }
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCD".into()).chars().collect();
    let looks = [Appearance::Default, Appearance::Dark];
    let mut out = image::RgbaImage::from_pixel((n + 20) * vs.len() as u32 + 20, (n + 20) * 2 + 20, image::Rgba([70, 80, 100, 255]));
    for (col, v) in vs.iter().enumerate() {
        let doc = build(*v, turn, tilt);
        for (row, look) in looks.iter().enumerate() {
            image::imageops::overlay(&mut out, &r.render(&doc, *look, n), 20 + col as i64 * (n as i64 + 20), 20 + row as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
