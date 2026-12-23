//! Ideas for the Paint icon (`memrium-paint`) as real 3D objects (traced solids): rainbows of tubes, a brush, a palette,
//! drops, toys. One sheet, nothing is saved: `paint_3d <out.png> [dark]`. ONLY=3,5 draws only those designs.
use memrium_de::icondoc::{Appearance, Background, Blend, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{outlines, Form, Material, Part, Solid};
use std::f32::consts::{PI, TAU};

type V = [f32; 3];
type Model = (Vec<V>, Vec<[u32; 3]>);

const RAINBOW: [u32; 7] = [0xFF3B30, 0xFF9500, 0xFFCC00, 0x34C759, 0x0A84FF, 0x5856D6, 0xAF52DE];

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> V {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
    mul(a, 1.0 / l)
}

/// The line of (radius, height) points turned about the upright axis, `around` steps round.
fn lathe_n(line: &[[f32; 2]], around: usize) -> Model {
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for p in line {
        for i in 0..around {
            let a = TAU * i as f32 / around as f32;
            points.push([p[0] * a.cos(), p[1], p[0] * a.sin()]);
        }
    }
    for (k, w) in line.windows(2).enumerate() {
        for i in 0..around {
            let j = (i + 1) % around;
            let at = |row: usize, c: usize| (row * around + c) as u32;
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

/// The same turned only from angle `a0` to `a1` (radians; z = r sin a, so pi .. 2pi is the half away from the viewer and
/// 0 .. pi the half towards them): a glass cut in two, its back drawn before what is in it and its front after.
#[allow(dead_code)]
fn lathe_part(line: &[[f32; 2]], around: usize, a0: f32, a1: f32) -> Model {
    let mut points = Vec::new();
    let mut faces = Vec::new();
    let w = around + 1;
    for p in line {
        for i in 0..=around {
            let a = a0 + (a1 - a0) * i as f32 / around as f32;
            points.push([p[0] * a.cos(), p[1], p[0] * a.sin()]);
        }
    }
    for k in 0..line.len() - 1 {
        for i in 0..around {
            let at = |row: usize, c: usize| (row * w + c) as u32;
            if line[k][0] > 1e-4 {
                faces.push([at(k, i), at(k + 1, i), at(k, i + 1)]);
            }
            if line[k + 1][0] > 1e-4 {
                faces.push([at(k, i + 1), at(k + 1, i), at(k + 1, i + 1)]);
            }
        }
    }
    (points, faces)
}

/// a clear glass turned from `line` (a closed outline: its outside, then its inside back), holding `inside`: one object,
/// traced as glass with what is in it seen through it
fn glass_round(d: &mut IconDoc, name: &str, line: &[[f32; 2]], look: &Look, inside: Vec<Solid>) {
    let glass = Solid { dispersion: 0.3, fringe: 0.1, density: 0.04, ior: 1.5, inside, ..solid(lathe(line), Material::Crystal, 0xF4F8FF, look) };
    put(d, name, glass, 1.0, [0.0, 0.0]);
}

fn lathe(line: &[[f32; 2]]) -> Model {
    lathe_n(line, 64)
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
            out.push([f(a[0], b[0], c[0], d[0]), f(a[1], b[1], c[1], d[1])]);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

/// A tube of radius `r` along the path, with round ends.
fn tube(path: &[V], r: f32) -> Model {
    const AROUND: usize = 28;
    let n = path.len();
    let tangent = |i: usize| unit(sub(path[(i + 1).min(n - 1)], path[i.saturating_sub(1)]));
    let frame = |t: V| {
        let rf = if t[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let nn = unit(cross(rf, t));
        (nn, cross(t, nn))
    };
    // rings: a cap of 7 rings at the start, the path, a cap at the end
    let mut rings: Vec<(V, V, f32)> = Vec::new();
    let (t0, t1) = (tangent(0), tangent(n - 1));
    for k in (1..=7).rev() {
        let f = k as f32 / 8.0 * PI / 2.0;
        rings.push((sub(path[0], mul(t0, r * f.sin())), t0, r * f.cos()));
    }
    for (i, p) in path.iter().enumerate() {
        rings.push((*p, tangent(i), r));
    }
    for k in 1..=7 {
        let f = k as f32 / 8.0 * PI / 2.0;
        rings.push((add(path[n - 1], mul(t1, r * f.sin())), t1, r * f.cos()));
    }
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for (c, t, rr) in &rings {
        let (nn, b) = frame(*t);
        for i in 0..AROUND {
            let a = TAU * i as f32 / AROUND as f32;
            points.push(add(*c, add(mul(nn, rr * a.cos()), mul(b, rr * a.sin()))));
        }
    }
    let at = |row: usize, c: usize| (row * AROUND + c % AROUND) as u32;
    for k in 0..rings.len() - 1 {
        for i in 0..AROUND {
            faces.push([at(k, i), at(k + 1, i), at(k, i + 1)]);
            faces.push([at(k, i + 1), at(k + 1, i), at(k + 1, i + 1)]);
        }
    }
    // the two tips
    let tip0 = points.len() as u32;
    points.push(sub(path[0], mul(t0, r)));
    let tip1 = points.len() as u32;
    points.push(add(path[n - 1], mul(t1, r)));
    let last = rings.len() - 1;
    for i in 0..AROUND {
        faces.push([tip0, at(0, i + 1), at(0, i)]);
        faces.push([tip1, at(last, i), at(last, i + 1)]);
    }
    (points, faces)
}

fn moved(m: Model, f: impl Fn(V) -> V) -> Model {
    (m.0.into_iter().map(f).collect(), m.1)
}

/// turned `deg` about the z axis (round the view), about the point `o`
fn rot_z(p: V, deg: f32, o: [f32; 2]) -> V {
    let (s, c) = deg.to_radians().sin_cos();
    let (x, y) = (p[0] - o[0], p[1] - o[1]);
    [o[0] + x * c - y * s, o[1] + x * s + y * c, p[2]]
}

/// a half circle of radius `rad` round (cx, cy) in the plane z = 0
fn arc(cx: f32, cy: f32, rad: f32, from: f32, to: f32, steps: usize) -> Vec<V> {
    (0..=steps).map(|i| { let a = from + (to - from) * i as f32 / steps as f32; [cx + rad * a.cos(), cy + rad * a.sin(), 0.0] }).collect()
}

/// seven paths beside each other along a curve in the xy plane, `gap` apart
fn ribbon(curve: &[[f32; 2]], gap: f32) -> Vec<Vec<V>> {
    let n = curve.len();
    (0..7)
        .map(|k| {
            let off = (k as f32 - 3.0) * gap;
            (0..n)
                .map(|i| {
                    let (a, b) = (curve[i.saturating_sub(1)], curve[(i + 1).min(n - 1)]);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let l = (dx * dx + dy * dy).sqrt().max(1e-6);
                    [curve[i][0] - dy / l * off, curve[i][1] + dx / l * off, 0.0]
                })
                .collect()
        })
        .collect()
}

struct Look {
    turn: f32,
    tilt: f32,
}

fn solid(m: Model, material: Material, colour: u32, look: &Look) -> Solid {
    Solid { form: Form::Model, material, colour: hex(colour), points: m.0, faces: m.1, turn: look.turn, tilt: look.tilt, bevel: 0.0, rough: 0.0, fringe: 0.3, density: 0.7, ..Solid::default() }
}

fn new_doc(name: &str, top: u32, bottom: u32) -> IconDoc {
    let mut d = IconDoc::new(name);
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(top), bottom: hex(bottom), glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() } });
    d
}

const WHITE: (u32, u32) = (0xFDFDFD, 0xE2E4E6);
const GRAPHITE: (u32, u32) = (0x4A4C54, 0x16171B);
const SKY: (u32, u32) = (0x6CD0FF, 0x1A84DA);
const ORANGE: (u32, u32) = (0xFFA83A, 0xEB5A10);
const INDIGO: (u32, u32) = (0x7676FA, 0x2E2C9E);
const TEAL: (u32, u32) = (0x34C7B8, 0x0C7F84);

fn put(d: &mut IconDoc, name: &str, s: Solid, scale: f32, offset: [f32; 2]) {
    let id = d.fresh_id();
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (s.to_svg()).into(), props: Variants::new(Props { scale, offset, ..Props::default() }) }) });
}

fn flat(d: &mut IconDoc, name: &str, body: String) {
    let id = d.fresh_id();
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>");
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props { glass: Glass { enabled: false, ..Glass::default() }, blend: Blend::Normal, ..Props::default() }) }) });
}

fn rainbow_arc(d: &mut IconDoc, material: Material, look: &Look, cy: f32, outer: f32, step: f32, r: f32) {
    for k in 0..7 {
        let m = tube(&arc(0.0, cy, outer - k as f32 * step, 0.0, PI, 48), r);
        put(d, &format!("band {k}"), Solid { density: 1.0, ..solid(m, material, RAINBOW[k], look) }, 1.0, [0.0, 0.0]);
    }
}

/// a brush lying along its axis from the bristle tip `tip` at `deg` (0 = pointing down)
fn brush(d: &mut IconDoc, look: &Look, tip: [f32; 2], deg: f32, size: f32, paint: u32, handle: (Material, u32)) {
    let place = |m: Model| moved(m, |p| { let q = rot_z([p[0] * size, (p[1] + 0.55) * size, p[2] * size], deg, [0.0, 0.0]); [q[0] + tip[0], q[1] + tip[1], q[2]] });
    let h = lathe(&{ let mut l = vec![[0.0, 1.0]]; l.extend(spline(&[[0.05, 0.99], [0.075, 0.8], [0.085, 0.4], [0.07, 0.1], [0.075, 0.06]], 6)); l.push([0.0, 0.06]); l });
    let f = lathe(&[[0.0, 0.08], [0.095, 0.08], [0.1, 0.0], [0.1, -0.12], [0.092, -0.14], [0.0, -0.14]]);
    let b = lathe(&{ let mut l = vec![[0.0, -0.1]]; l.extend(spline(&[[0.09, -0.1], [0.105, -0.22], [0.08, -0.4], [0.03, -0.52], [0.0, -0.55]], 8)); l });
    put(d, "bristles", solid(place(b), Material::Plastic, paint, look), 1.0, [0.0, 0.0]);
    put(d, "ferrule", solid(place(f), Material::Metal, 0xD8DCE4, look), 1.0, [0.0, 0.0]);
    put(d, "handle", solid(place(h), handle.0, handle.1, look), 1.0, [0.0, 0.0]);
}

fn drop_line(s: f32) -> Vec<[f32; 2]> {
    let mut l = vec![[0.0, 0.3 * s]];
    l.extend(spline(&[[0.01 * s, 0.29 * s], [0.07 * s, 0.14 * s], [0.135 * s, -0.02 * s], [0.13 * s, -0.13 * s], [0.07 * s, -0.2 * s], [0.0, -0.215 * s]], 8).into_iter().map(|p| [p[0].max(0.0), p[1]]));
    l
}

fn sphere(c: V, r: f32) -> Model {
    let line: Vec<[f32; 2]> = (0..=24).map(|i| { let a = PI * i as f32 / 24.0 - PI / 2.0; [r * a.cos(), r * a.sin()] }).rev().collect();
    moved(lathe_n(&line, 40), |p| add(p, c))
}

fn torus(big: f32, small: f32, y: f32) -> Model {
    let line: Vec<[f32; 2]> = (0..=28).map(|i| { let a = TAU * i as f32 / 28.0; [big + small * a.cos(), y + small * a.sin()] }).collect();
    lathe(&line)
}

fn designs() -> Vec<IconDoc> {
    let mut v = Vec::new();
    // 1 a rainbow of glossy plastic tubes on white
    {
        let mut d = new_doc("plastic arc", WHITE.0, WHITE.1);
        rainbow_arc(&mut d, Material::Plastic, &Look { turn: 0.0, tilt: 14.0 }, -0.36, 0.96, 0.125, 0.064);
        v.push(d);
    }
    // 2 the same of coloured glass, on graphite
    {
        let mut d = new_doc("glass arc", GRAPHITE.0, GRAPHITE.1);
        rainbow_arc(&mut d, Material::Crystal, &Look { turn: 0.0, tilt: 14.0 }, -0.36, 0.96, 0.125, 0.064);
        v.push(d);
    }
    // 3 of jelly
    {
        let mut d = new_doc("jelly arc", WHITE.0, WHITE.1);
        rainbow_arc(&mut d, Material::Jelly, &Look { turn: 0.0, tilt: 14.0 }, -0.36, 0.96, 0.125, 0.064);
        v.push(d);
    }
    // 4 a plastic rainbow with soft clouds at its feet
    {
        let mut d = new_doc("arc and clouds", SKY.0, SKY.1);
        rainbow_arc(&mut d, Material::Plastic, &Look { turn: 0.0, tilt: 14.0 }, -0.28, 0.86, 0.105, 0.054);
        for (i, x) in [-0.32f32, 0.32].iter().enumerate() {
            let cloud = Solid { form: Form::Blobs, material: Material::Plastic, colour: [1.0, 1.0, 1.0], count: 6, merge: 0.6, seed: 3 + i as u32, turn: 0.0, tilt: 0.0, ..Solid::default() };
            put(&mut d, &format!("cloud {i}"), cloud, 0.3, [*x, 0.17]);
        }
        v.push(d);
    }
    // 5 a rainbow ribbon of seven tubes in an S
    {
        let mut d = new_doc("ribbon", WHITE.0, WHITE.1);
        let look = Look { turn: 0.0, tilt: 18.0 };
        let curve = spline(&[[-0.75, -0.45], [-0.4, 0.05], [0.0, -0.05], [0.35, 0.1], [0.7, 0.5]], 10);
        for (k, p) in ribbon(&curve, 0.085).into_iter().enumerate() {
            put(&mut d, &format!("strand {k}"), solid(tube(&p, 0.045), Material::Plastic, RAINBOW[k], &look), 1.0, [0.0, 0.0]);
        }
        v.push(d);
    }
    // 6 a brush painting a rainbow ribbon
    {
        let mut d = new_doc("brush and ribbon", INDIGO.0, INDIGO.1);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let curve = spline(&[[-0.72, 0.3], [-0.55, -0.35], [-0.1, -0.5], [0.2, -0.2], [0.1, 0.12]], 10);
        for (k, p) in ribbon(&curve, 0.075).into_iter().enumerate() {
            put(&mut d, &format!("strand {k}"), solid(tube(&p, 0.042), Material::Plastic, RAINBOW[k], &look), 1.0, [0.0, 0.0]);
        }
        brush(&mut d, &look, [0.1, 0.14], 140.0, 1.1, 0xAF52DE, (Material::Plastic, 0xFFFFFF));
        v.push(d);
    }
    // 7 a white palette with seven blobs of paint
    {
        let mut d = new_doc("palette", ORANGE.0, ORANGE.1);
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\"><path d=\"M256 110C376 110 446 182 446 268C446 334 390 346 356 330C320 314 298 338 310 372C322 404 300 428 252 428C138 428 66 358 66 268C66 182 140 110 256 110ZM160 370A28 28 0 1 0 160 314A28 28 0 1 0 160 370Z\" fill=\"#fff\"/></svg>";
        let (rings, _, _) = outlines(svg).expect("palette outline");
        let spots = [(-0.55, 0.0), (-0.45, 0.38), (-0.12, 0.6), (0.25, 0.58), (0.56, 0.35), (0.62, -0.02), (0.05, 0.15)];
        let parts = spots.iter().enumerate().map(|(k, (x, y))| Part { form: Form::Sphere, size: [0.13, 0.13, 0.07], at: [*x, *y, 0.1], colour: hex(RAINBOW[k]), bevel: 0.5 }).collect();
        let s = Solid { form: Form::Extrude, material: Material::Plastic, colour: [0.98, 0.98, 0.98], rings, depth: 0.14, bevel: 0.8, parts, turn: 0.0, tilt: 28.0, rough: 0.0, ..Solid::default() };
        put(&mut d, "palette", s, 1.0, [0.0, 0.0]);
        v.push(d);
    }
    // 8 seven drops of paint in a ring
    {
        let mut d = new_doc("drops ring", WHITE.0, WHITE.1);
        let look = Look { turn: 0.0, tilt: 8.0 };
        for k in 0..7 {
            let a = PI / 2.0 - k as f32 / 7.0 * TAU;
            let c = [0.58 * a.cos(), 0.58 * a.sin() - 0.02, 0.0];
            put(&mut d, &format!("drop {k}"), solid(moved(lathe(&drop_line(1.25)), |p| add(p, c)), Material::Plastic, RAINBOW[k], &look), 1.0, [0.0, 0.0]);
        }
        v.push(d);
    }
    // 9 seven balls in an arc
    {
        let mut d = new_doc("balls", GRAPHITE.0, GRAPHITE.1);
        let look = Look { turn: 0.0, tilt: 10.0 };
        for k in 0..7 {
            let a = PI - k as f32 / 6.0 * PI;
            put(&mut d, &format!("ball {k}"), solid(sphere([0.72 * a.cos(), 0.72 * a.sin() - 0.3, 0.0], 0.2), Material::Plastic, RAINBOW[k], &look), 1.0, [0.0, 0.0]);
        }
        v.push(d);
    }
    // 10 a rainbow of little cubes (voxels)
    {
        let mut d = new_doc("voxels", SKY.0, SKY.1);
        let cell = 0.1;
        let mut parts = Vec::new();
        for i in -10..=10 {
            for j in 0..10 {
                let (x, y) = (i as f32 * cell, j as f32 * cell);
                let r = (x * x + y * y).sqrt();
                let band = ((0.98 - r) / 0.1).floor();
                if (0.0..7.0).contains(&band) {
                    parts.push(Part { form: Form::Cube, size: [0.046; 3], at: [x, y - 0.42, 0.0], colour: hex(RAINBOW[band as usize]), bevel: 0.3 });
                }
            }
        }
        let s = Solid { form: Form::Cube, material: Material::Plastic, colour: hex(RAINBOW[0]), size: [0.04; 3], parts, turn: 24.0, tilt: 22.0, rough: 0.0, ..Solid::default() };
        put(&mut d, "voxels", s, 1.0, [0.0, 0.0]);
        v.push(d);
    }
    // 11 a glass prism splitting a white beam into a rainbow (the prism traced, the light printed)
    {
        let mut d = new_doc("prism", GRAPHITE.0, GRAPHITE.1);
        let mut fan = String::new();
        for k in 0..7 {
            let (y0, y1) = (230.0 + k as f32 * 6.0, 236.0 + k as f32 * 6.0);
            let (z0, z1) = (236.0 + k as f32 * 28.0, 264.0 + k as f32 * 28.0);
            fan += &format!("<path d=\"M300 {y0}L300 {y1}L470 {z1}L470 {z0}Z\" fill=\"#{:06X}\"/>", RAINBOW[k]);
        }
        flat(&mut d, "rays", fan);
        flat(&mut d, "beam", "<path d=\"M40 304L230 238L230 252L40 322Z\" fill=\"#FFFFFF\"/>".into());
        let s = Solid { form: Form::Extrude, material: Material::Glass, colour: [0.95, 0.97, 1.0], rings: vec![vec![[0.0, 0.62], [-0.58, -0.46], [0.58, -0.46]]], depth: 0.5, bevel: 0.25, ior: 1.7, dispersion: 1.0, turn: 18.0, tilt: 12.0, rough: 0.0, fringe: 0.6, ..Solid::default() };
        put(&mut d, "prism", s, 0.95, [0.0, 0.0]);
        v.push(d);
    }
    // 12 a glass jar of rainbow layers
    {
        let mut d = new_doc("jar", TEAL.0, TEAL.1);
        let look = Look { turn: 0.0, tilt: 16.0 };
        let mut jar = spline(&[[0.44, 0.62], [0.46, 0.5], [0.46, -0.6], [0.4, -0.72], [0.0, -0.73]], 6);
        jar.extend(spline(&[[0.0, -0.66], [0.36, -0.65], [0.41, -0.55], [0.41, 0.5], [0.4, 0.62], [0.44, 0.62]], 6));
        // (all the layers are one object, the lowest the body and the rest parts of it, so the tracer itself hides what one
        // layer covers of another; as separate layers each would be put on over the others and the lowest would show its top)
        let h = 0.135;
        let (top0, bottom0) = (0.3 - 6.0 * h, 0.3 - 7.0 * h);
        let body = lathe(&[[0.0, top0], [0.395, top0], [0.405, top0 - 0.01], [0.405, bottom0 + 0.01], [0.395, bottom0 + 0.002], [0.0, bottom0 + 0.002]]);
        let parts = (0..6).map(|k| Part { form: Form::Cylinder, size: [0.405, h / 2.0 - 0.001, 0.405], at: [0.0, 0.3 - (k as f32 + 0.5) * h, 0.0], colour: hex(RAINBOW[k]), bevel: 0.08 }).collect();
        glass_round(&mut d, "jar", &jar, &look, vec![Solid { parts, ..solid(body, Material::Plastic, RAINBOW[6], &look) }]);
        v.push(d);
    }
    // 13 a toy pyramid of rainbow rings on a pole
    {
        let mut d = new_doc("ring toy", WHITE.0, WHITE.1);
        let look = Look { turn: 0.0, tilt: 24.0 };
        put(&mut d, "base", solid(lathe(&[[0.0, -0.78], [0.5, -0.78], [0.52, -0.72], [0.5, -0.68], [0.0, -0.68]]), Material::Plastic, 0xFFFFFF, &look), 1.0, [0.0, 0.0]);
        put(&mut d, "pole", solid(lathe(&[[0.0, -0.7], [0.06, -0.7], [0.06, 0.62], [0.0, 0.66]]), Material::Plastic, 0xFFFFFF, &look), 1.0, [0.0, 0.0]);
        for k in 0..7 {
            let small = 0.1 - k as f32 * 0.004;
            let big = 0.44 - k as f32 * 0.045;
            put(&mut d, &format!("ring {k}"), solid(torus(big, small, -0.58 + k as f32 * 0.17), Material::Plastic, RAINBOW[k], &look), 1.0, [0.0, 0.0]);
        }
        put(&mut d, "knob", solid(sphere([0.0, 0.7, 0.0], 0.13), Material::Plastic, 0xFFFFFF, &look), 1.0, [0.0, 0.0]);
        v.push(d);
    }
    // 14 a glass marble with a rainbow ribbon inside
    {
        let mut d = new_doc("marble", INDIGO.0, INDIGO.1);
        let look = Look { turn: 0.0, tilt: 14.0 };
        let curve = spline(&[[-0.5, -0.3], [-0.2, 0.12], [0.2, -0.12], [0.5, 0.3]], 10);
        let strands = ribbon(&curve, 0.06).into_iter().enumerate().map(|(k, p)| solid(tube(&p, 0.032), Material::Plastic, RAINBOW[k], &look)).collect();
        put(&mut d, "marble", Solid { dispersion: 0.4, density: 0.04, ior: 1.5, fringe: 0.1, inside: strands, ..solid(sphere([0.0, 0.0, 0.0], 0.86), Material::Crystal, 0xF4F8FF, &look) }, 1.0, [0.0, 0.0]);
        v.push(d);
    }
    // 15 a paint tube squeezing out a rainbow
    {
        let mut d = new_doc("paint tube", ORANGE.0, ORANGE.1);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let curve = spline(&[[0.1, 0.12], [0.35, 0.3], [0.62, 0.12], [0.5, -0.3], [0.1, -0.5]], 10);
        for (k, p) in ribbon(&curve, 0.045).into_iter().enumerate() {
            put(&mut d, &format!("strand {k}"), solid(tube(&p, 0.026), Material::Plastic, RAINBOW[k], &look), 1.0, [0.0, 0.0]);
        }
        let place = |m: Model| moved(m, |p| { let q = rot_z(p, 60.0, [0.0, 0.0]); [q[0] - 0.22, q[1] - 0.02, q[2]] });
        let body = lathe(&{ let mut l = vec![[0.0, -0.62]]; l.extend(spline(&[[0.2, -0.62], [0.2, -0.56], [0.19, -0.1], [0.17, 0.2], [0.1, 0.3]], 6)); l.push([0.0, 0.3]); l });
        let cap = lathe(&[[0.0, 0.28], [0.07, 0.28], [0.07, 0.4], [0.0, 0.4]]);
        put(&mut d, "body", solid(place(body), Material::Metal, 0xE6E9EF, &look), 1.0, [0.0, 0.0]);
        put(&mut d, "neck", solid(place(cap), Material::Metal, 0xC8CCD4, &look), 1.0, [0.0, 0.0]);
        v.push(d);
    }
    // 16 seven pencils standing in a glass
    {
        let mut d = new_doc("pencils", WHITE.0, WHITE.1);
        let look = Look { turn: 0.0, tilt: 12.0 };
        let mut cup = vec![[0.0, -0.85], [0.36, -0.85]];
        cup.extend(spline(&[[0.37, -0.84], [0.4, -0.2], [0.41, -0.12]], 6));
        cup.extend(spline(&[[0.38, -0.12], [0.37, -0.2], [0.34, -0.78], [0.0, -0.79]], 6));
        let pencils = (0..7)
            .map(|k| {
                // (each stands on the bottom of the glass, the seven spread across it and leaning out a little)
                let side = k as f32 - 3.0;
                // (the outer ones touch the rim, none goes through the wall: foot 0.15 + 0.64 x tan 15 < 0.37)
                let (foot, ang) = (side * 0.05, -side * 5.0);
                let line = [[0.0, -0.76], [0.065, -0.76], [0.065, 0.4], [0.012, 0.6], [0.0, 0.61]];
                let m = moved(lathe_n(&line, 6), |p| rot_z([p[0] + foot, p[1], p[2] + (k % 2) as f32 * 0.08 - 0.04], ang, [foot, -0.76]));
                solid(m, Material::Plastic, RAINBOW[k], &look)
            })
            .collect();
        glass_round(&mut d, "glass", &cup, &look, pencils);
        v.push(d);
    }
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let look = if args.iter().skip(2).any(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let only: Option<Vec<usize>> = std::env::var("ONLY").ok().map(|s| s.split(',').filter_map(|v| v.parse().ok()).collect());
    let mut r = Renderer::new();
    r.tune = load_tune();
    // (`CARD=1`: the 3D objects' shadows may go to the dedicated card, as in the editor)
    r.cpu = std::env::var_os("CARD").is_none();
    let docs: Vec<IconDoc> = designs().into_iter().enumerate().filter(|(i, _)| only.as_ref().is_none_or(|o| o.contains(&(i + 1)))).map(|(_, d)| d).collect();
    let n: u32 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    let (gap, cols) = (34u32, 4u32);
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let t = std::time::Instant::now();
        let img = r.render(doc, look, n);
        eprintln!("{} {:.1}s", doc.name, t.elapsed().as_secs_f32());
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        image::imageops::overlay(&mut out, &img, x as i64, y as i64);
    }
    out.save(&args[1]).unwrap();
}
