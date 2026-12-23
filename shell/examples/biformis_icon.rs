//! Icon variants for Biformis, the one-code-for-CPU-and-GPU engine: two forms of one thing, in real glass and metal.
//! One sheet, nothing saved: `biformis_icon <out.png> [dark]`; ONLY=1,4 N=600 GPU=1 DRAFT=1; SAVE=name,... writes documents.
#![allow(dead_code)]
use memrium_de::icondoc::{Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{outlines, Form, Material, Part, Solid};
use std::f32::consts::{PI, TAU};

type V = [f32; 3];
type Model = (Vec<V>, Vec<[u32; 3]>);
type Line = Vec<[f32; 2]>;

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

/// The line of (radius, height) points turned about the upright axis.
fn lathe(line: &[[f32; 2]]) -> Model {
    lathe_n(line, 64)
}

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

/// A smooth curve through the points (Catmull-Rom), `per` steps between two of them.
fn spline(pts: &[[f32; 2]], per: usize) -> Line {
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

/// The outside of a vessel (bottom to top, its radius at each height) as a closed line with a wall: the outside up, then
/// the inside back down. `sealed`: closed at the top too (a bulb, an hourglass), else open (a jar).
fn vessel(outside: &[[f32; 2]], wall: f32, sealed: bool) -> Line {
    let (y0, y1) = (outside[0][1], outside[outside.len() - 1][1]);
    let mut l = vec![[0.0, y0]];
    l.extend_from_slice(outside);
    if sealed {
        l.push([0.0, y1]);
        l.push([0.0, y1 - wall]);
    }
    for p in outside.iter().rev() {
        let y = p[1].max(y0 + wall);
        let y = if sealed { y.min(y1 - wall) } else { y };
        l.push([(p[0] - wall).max(0.004), y]);
    }
    l.push([0.0, y0 + wall]);
    l
}

/// the inner radius of a vessel at height y, less `gap`
fn inner_at(outside: &[[f32; 2]], wall: f32, y: f32, gap: f32) -> f32 {
    let mut r = outside[0][0];
    for w in outside.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a[1] <= y && y <= b[1]) || (b[1] <= y && y <= a[1]) {
            let t = if (b[1] - a[1]).abs() < 1e-6 { 0.0 } else { (y - a[1]) / (b[1] - a[1]) };
            r = a[0] + (b[0] - a[0]) * t;
            break;
        }
    }
    (r - wall - gap).max(0.0)
}

/// what fills a vessel from `from` to `to` (a liquid, sand): the inside's shape, a hair inside the wall
fn filling(outside: &[[f32; 2]], wall: f32, from: f32, to: f32) -> Line {
    let mut l = vec![[0.0, from]];
    for i in 0..=32 {
        let y = from + (to - from) * i as f32 / 32.0;
        l.push([inner_at(outside, wall, y, 0.006), y]);
    }
    l.push([0.0, to]);
    l
}

/// A tube of radius `r` along the path, with round ends.
fn tube(path: &[V], r: f32) -> Model {
    const AROUND: usize = 24;
    let n = path.len();
    let tangent = |i: usize| unit(sub(path[(i + 1).min(n - 1)], path[i.saturating_sub(1)]));
    let frame = |t: V| {
        let rf = if t[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let nn = unit(cross(rf, t));
        (nn, cross(t, nn))
    };
    let mut rings: Vec<(V, V, f32)> = Vec::new();
    let (t0, t1) = (tangent(0), tangent(n - 1));
    for k in (1..=6).rev() {
        let f = k as f32 / 7.0 * PI / 2.0;
        rings.push((sub(path[0], mul(t0, r * f.sin())), t0, r * f.cos()));
    }
    for (i, p) in path.iter().enumerate() {
        rings.push((*p, tangent(i), r));
    }
    for k in 1..=6 {
        let f = k as f32 / 7.0 * PI / 2.0;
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

fn rot_z(p: V, deg: f32, o: [f32; 2]) -> V {
    let (s, c) = deg.to_radians().sin_cos();
    let (x, y) = (p[0] - o[0], p[1] - o[1]);
    [o[0] + x * c - y * s, o[1] + x * s + y * c, p[2]]
}

/// a ball's outline, bottom to top, round (0, cy)
fn ball_line(r: f32, cy: f32) -> Line {
    (0..=32).map(|i| { let a = -PI / 2.0 + PI * i as f32 / 32.0; [r * a.cos(), cy + r * a.sin()] }).collect()
}

fn sphere(c: V, r: f32) -> Model {
    let mut line = ball_line(r, 0.0);
    line.reverse();
    moved(lathe_n(&line, 40), |p| add(p, c))
}

/// a disc standing (its face to the viewer), as a lathe turned onto its side
fn on_side(m: Model) -> Model {
    moved(m, |p| [p[0], p[2], p[1]])
}

struct Look {
    turn: f32,
    tilt: f32,
}

fn solid(m: Model, material: Material, colour: u32) -> Solid {
    Solid { form: Form::Model, material, colour: hex(colour), points: m.0, faces: m.1, turn: 0.0, tilt: 0.0, bevel: 0.0, rough: 0.0, fringe: 0.1, density: 0.5, ..Solid::default() }
}

/// clear glass (a hint of blue), holding `inside`, seen from `look`
fn glass(m: Model, look: &Look, inside: Vec<Solid>) -> Solid {
    Solid { dispersion: 0.3, density: 0.04, ior: 1.5, turn: look.turn, tilt: look.tilt, inside, ..solid(m, Material::Crystal, 0xF4F8FF) }
}

/// a coloured liquid (traced as glass too, so it bends what is in it)
fn liquid(m: Model, colour: u32, density: f32) -> Solid {
    Solid { ior: 1.33, dispersion: 0.0, density, ..solid(m, Material::Crystal, colour) }
}

fn plastic(m: Model, colour: u32) -> Solid {
    solid(m, Material::Plastic, colour)
}

fn metal(m: Model, colour: u32) -> Solid {
    solid(m, Material::Metal, colour)
}

/// a solid of many balls or boxes of their own colours: the first a ball, the rest parts of it
fn many(form: Form, items: &[(V, f32, u32)], material: Material) -> Solid {
    let (c0, r0, k0) = items[0];
    let parts = items[1..].iter().map(|(at, r, c)| Part { form, size: if form == Form::Cylinder { [*r, r * 0.22, *r] } else { [*r; 3] }, at: *at, colour: hex(*c), bevel: 0.5 }).collect();
    Solid { parts, ..solid(sphere(c0, r0), material, k0) }
}

fn new_doc(name: &str, (top, bottom): (u32, u32)) -> IconDoc {
    let mut d = IconDoc::new(name);
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(top), bottom: hex(bottom), glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() } });
    d
}

fn put(d: &mut IconDoc, name: &str, s: Solid) {
    let id = d.fresh_id();
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (s.to_svg()).into(), props: Variants::new(Props::default()) }) });
}

const WHITE: (u32, u32) = (0xFDFDFD, 0xE2E4E6);
const GRAPHITE: (u32, u32) = (0x4A4C54, 0x16171B);
const SKY: (u32, u32) = (0x6CD0FF, 0x1A84DA);
const ORANGE: (u32, u32) = (0xFFA83A, 0xEB5A10);
const INDIGO: (u32, u32) = (0x7676FA, 0x2E2C9E);
const TEAL: (u32, u32) = (0x34C7B8, 0x0C7F84);
const PINK: (u32, u32) = (0xFF8CC6, 0xD62F84);
const GREEN: (u32, u32) = (0x72D962, 0x1F9433);
const NIGHT: (u32, u32) = (0x2B2F66, 0x0B0C24);
const RED: (u32, u32) = (0xFF6A66, 0xC41A24);
const YELLOW: (u32, u32) = (0xFFD84A, 0xEE940E);

/// a little xorshift, for scattering
fn rng(seed: u32) -> impl FnMut() -> f32 {
    let mut s = seed.wrapping_mul(2654435761).wrapping_add(1);
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f32 / u32::MAX as f32
    }
}

/// balls packed loosely inside a round of radius `rad` from `y0` to `y1`
fn pile(rad: f32, y0: f32, y1: f32, r: f32, colours: &[u32], seed: u32) -> Vec<(V, f32, u32)> {
    let mut next = rng(seed);
    let mut out: Vec<(V, f32, u32)> = Vec::new();
    let mut tries = 0;
    while out.len() < 220 && tries < 6000 {
        tries += 1;
        let p = [(next() * 2.0 - 1.0) * rad, y0 + next() * (y1 - y0), (next() * 2.0 - 1.0) * rad];
        if p[0].hypot(p[2]) > rad - r || out.iter().any(|(q, qr, _)| (sub(p, *q)[0].powi(2) + sub(p, *q)[1].powi(2) + sub(p, *q)[2].powi(2)).sqrt() < qr + r * 0.98) {
            continue;
        }
        out.push((p, r, colours[out.len() % colours.len()]));
    }
    out
}

/// turned `turn` degrees about the upright axis, then tipped `tilt` towards the viewer (as the tracer turns an object)
fn spin(v: V, turn: f32, tilt: f32) -> V {
    let (t, p) = (turn.to_radians(), tilt.to_radians());
    let v = [v[0] * t.cos() + v[2] * t.sin(), v[1], -v[0] * t.sin() + v[2] * t.cos()];
    [v[0], v[1] * p.cos() - v[2] * p.sin(), v[1] * p.sin() + v[2] * p.cos()]
}

/// a solid of a built-in form moved by `by` (its parts with it): made a model, so that it can sit anywhere in a scene
fn moved_solid(s: Solid, by: V) -> Solid {
    let mut parts = s.parts.clone();
    for p in &mut parts {
        p.at = add(p.at, by);
    }
    // (the main form of a built-in solid is centred: a box is drawn as its corners, a model is moved point by point)
    let (pts, faces) = boxed(s.size, s.bevel);
    Solid { form: Form::Model, points: pts.into_iter().map(|p| add(p, by)).collect(), faces, parts, ..s }
}

/// a rounded box as a model: a lathe of four sides round, its corners rounded by `bevel`
fn boxed(size: [f32; 3], bevel: f32) -> Model {
    // (steps round a corner: a few make facets that a clear glass shows as grain)
    const SEG: usize = 14;
    let r = bevel.clamp(0.0, 1.0) * 0.45 * size.iter().fold(f32::MAX, |a, b| a.min(*b));
    let (w, h, dz) = (size[0], size[1], size[2]);
    // a rounded rectangle in x-z, swept up with rounded top and bottom edges: built as the superellipse of sides
    let ring = |inset: f32, y: f32| -> Vec<V> {
        let mut out = Vec::new();
        for (cx, cz, a0) in [(w - r, dz - r, 0.0f32), (-(w - r), dz - r, 90.0), (-(w - r), -(dz - r), 180.0), (w - r, -(dz - r), 270.0)] {
            for k in 0..=SEG {
                let a = (a0 + 90.0 * k as f32 / SEG as f32).to_radians();
                let rr = (r - inset).max(0.0);
                out.push([cx + rr * a.cos(), y, cz + rr * a.sin()]);
            }
        }
        out
    };
    let mut rings = Vec::new();
    for k in 0..=SEG {
        let a = -PI / 2.0 + PI / 2.0 * k as f32 / SEG as f32;
        rings.push(ring(r * (1.0 - a.cos()), -h + r * (1.0 + a.sin())));
    }
    for k in 0..=SEG {
        let a = PI / 2.0 * k as f32 / SEG as f32;
        rings.push(ring(r * (1.0 - a.cos()), h - r + r * a.sin()));
    }
    let m = rings[0].len();
    let mut points: Vec<V> = rings.concat();
    let mut faces = Vec::new();
    for k in 0..rings.len() - 1 {
        for i in 0..m {
            let j = (i + 1) % m;
            let at = |row: usize, c: usize| (row * m + c) as u32;
            faces.push([at(k, i), at(k + 1, i), at(k, j)]);
            faces.push([at(k, j), at(k + 1, i), at(k + 1, j)]);
        }
    }
    let (bot, top) = (points.len() as u32, points.len() as u32 + 1);
    points.push([0.0, -h, 0.0]);
    points.push([0.0, h, 0.0]);
    let last = rings.len() - 1;
    for i in 0..m {
        let j = (i + 1) % m;
        faces.push([bot, j as u32, i as u32]);
        faces.push([top, (last * m + i) as u32, (last * m + j) as u32]);
    }
    (points, faces)
}

/// several models as one
fn merge(ms: Vec<Model>) -> Model {
    let mut out: Model = (Vec::new(), Vec::new());
    for (p, f) in ms {
        let base = out.0.len() as u32;
        out.0.extend(p);
        out.1.extend(f.into_iter().map(|t| t.map(|i| i + base)));
    }
    out
}

fn volume(m: &Model) -> f32 {
    m.1.iter().map(|t| { let (a, b, c) = (m.0[t[0] as usize], m.0[t[1] as usize], m.0[t[2] as usize]); let x = cross(b, c); a[0] * x[0] + a[1] * x[1] + a[2] * x[2] }).sum::<f32>() / 6.0
}

/// the faces wound as the other models are (so that the glass knows its inside from its outside)
fn outward(mut m: Model) -> Model {
    let sign = volume(&sphere([0.0; 3], 0.5)).signum();
    if volume(&m).signum() != sign {
        for t in &mut m.1 {
            t.swap(1, 2);
        }
    }
    m
}

/// a closed ring of a section swept round a circle about `c` in the plane of `e1`, `e2`; the section (a, b) turned by
/// `twist(u)` as it goes (a half turn makes a Möbius band) and points `shift` places on where the ends meet
fn sweep(c: V, e1: V, e2: V, rad: f32, section: &[[f32; 2]], twist: impl Fn(f32) -> f32, shift: usize) -> Model {
    const STEPS: usize = 160;
    let n = unit(cross(e1, e2));
    let m = section.len();
    let mut points = Vec::new();
    for k in 0..STEPS {
        let u = TAU * k as f32 / STEPS as f32;
        let out = add(mul(e1, u.cos()), mul(e2, u.sin()));
        let (s, co) = twist(u).sin_cos();
        for p in section {
            let (a, b) = (p[0] * co - p[1] * s, p[0] * s + p[1] * co);
            points.push(add(c, add(mul(out, rad + a), mul(n, b))));
        }
    }
    let mut faces = Vec::new();
    for k in 0..STEPS {
        let (row, next) = (k * m, ((k + 1) % STEPS) * m);
        let skip = if k + 1 == STEPS { shift } else { 0 };
        for i in 0..m {
            let j = (i + 1) % m;
            let (a, b, c2, d) = (row + i, row + j, next + (i + skip) % m, next + (j + skip) % m);
            faces.push([a as u32, c2 as u32, b as u32]);
            faces.push([b as u32, c2 as u32, d as u32]);
        }
    }
    outward((points, faces))
}

/// a rounded rectangle of half sizes w, t as a section, its points symmetric about the middle
fn section(w: f32, t: f32, n: usize) -> Vec<[f32; 2]> {
    (0..n).map(|i| { let a = TAU * i as f32 / n as f32; let (s, c) = a.sin_cos(); [w * c.signum() * c.abs().powf(0.35), t * s.signum() * s.abs().powf(0.35)] }).collect()
}

fn circle_section(r: f32) -> Vec<[f32; 2]> {
    (0..24).map(|i| { let a = TAU * i as f32 / 24.0; [r * a.cos(), r * a.sin()] }).collect()
}

fn torus(c: V, e1: V, e2: V, rad: f32, r: f32) -> Model {
    sweep(c, e1, e2, rad, &circle_section(r), |_| 0.0, 0)
}

/// a thick Möbius band lying flat (in x-z)
fn mobius(rad: f32, w: f32, t: f32) -> Model {
    sweep([0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], rad, &section(w, t, 32), |u| u / 2.0 - PI / 4.0, 16)
}

/// a chip lying flat, its die of `die`'s colour: pins round it, `s` its size, at `at`
fn chip(die: u32, at: V, s: f32) -> Solid {
    let mut pins = Vec::new();
    for i in 0..5 {
        let o = (-0.2 + i as f32 * 0.1) * s;
        for (x, z) in [(o, 0.3 * s), (o, -0.3 * s), (0.3 * s, o), (-0.3 * s, o)] {
            pins.push(Part { form: Form::Cube, size: if x.abs() > 0.29 * s { [0.05 * s, 0.012 * s, 0.025 * s] } else { [0.025 * s, 0.012 * s, 0.05 * s] }, at: [x, -0.025 * s, z], colour: hex(0xD8DCE4), bevel: 0.3 });
        }
    }
    pins.push(Part { form: Form::Cube, size: [0.15 * s, 0.014 * s, 0.15 * s], at: [0.0, 0.062 * s, 0.0], colour: hex(die), bevel: 0.4 });
    let body = Solid { form: Form::Cube, size: [0.27 * s, 0.06 * s, 0.27 * s], bevel: 0.4, parts: pins, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0x2C2C30) };
    moved_solid(body, at)
}

fn turned(s: Solid, look: &Look) -> Solid {
    Solid { turn: look.turn, tilt: look.tilt, ..s }
}

const CPU: u32 = 0x0A84FF;
const GPU: u32 = 0x30D158;

fn designs() -> Vec<IconDoc> {
    let mut v = Vec::new();
    // 1 two chips in one glass slab: the same code on the processor and on the graphics card
    {
        let mut d = new_doc("twin chips", GRAPHITE);
        let look = Look { turn: -18.0, tilt: 30.0 };
        let slab = glass(boxed([0.74, 0.2, 0.46], 0.6), &look, vec![chip(CPU, [-0.34, 0.0, 0.0], 1.0), chip(GPU, [0.34, 0.0, 0.0], 1.0)]);
        put(&mut d, "Glass slab", Solid { dispersion: 0.25, ..slab });
        v.push(d);
    }
    // 2 a glass Möbius band: one surface that has two sides
    {
        let mut d = new_doc("mobius glass", INDIGO);
        let look = Look { turn: 30.0, tilt: 42.0 };
        put(&mut d, "Möbius band", Solid { dispersion: 0.7, ..glass(mobius(0.52, 0.17, 0.035), &look, Vec::new()) });
        v.push(d);
    }
    // 3 the band in gold
    {
        let mut d = new_doc("mobius gold", NIGHT);
        let look = Look { turn: 30.0, tilt: 42.0 };
        put(&mut d, "Möbius band", turned(metal(mobius(0.52, 0.17, 0.035), 0xF5C542), &look));
        v.push(d);
    }
    // 4 two rings through each other, silver and green (the processor, the card)
    let rings = || (torus([-0.24, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.42, 0.09), torus([0.24, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.42, 0.09));
    {
        let mut d = new_doc("rings", WHITE);
        let look = Look { turn: -25.0, tilt: 20.0 };
        let (a, b) = rings();
        put(&mut d, "Rings", Solid { inside: vec![plastic(b, GPU)], ..turned(metal(a, 0xD8DCE4), &look) });
        v.push(d);
    }
    // 5 the rings in tinted glass, blue and green
    {
        let mut d = new_doc("glass rings", GRAPHITE);
        let look = Look { turn: -25.0, tilt: 20.0 };
        let (a, b) = rings();
        let green = Solid { colour: hex(GPU), density: 0.6, ..glass(b, &look, Vec::new()) };
        put(&mut d, "Rings", Solid { colour: hex(CPU), density: 0.6, ..glass(a, &look, vec![green]) });
        v.push(d);
    }
    // 6 gold and silver rings
    {
        let mut d = new_doc("gold rings", RED);
        let look = Look { turn: -25.0, tilt: 20.0 };
        let (a, b) = rings();
        put(&mut d, "Rings", Solid { inside: vec![metal(b, 0xE6E9EF)], ..turned(metal(a, 0xF5C542), &look) });
        v.push(d);
    }
    // 7 two halves of a round, glass and dark metal, each with a dot of the other
    {
        let mut d = new_doc("halves", TEAL);
        let look = Look { turn: -16.0, tilt: 14.0 };
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path d=\"M50 5A45 45 0 0 1 50 95A22.5 22.5 0 0 1 50 50A22.5 22.5 0 0 0 50 5Z\"/><path d=\"M50 5A45 45 0 0 0 50 95A22.5 22.5 0 0 1 50 50A22.5 22.5 0 0 0 50 5Z\"/><circle cx=\"50\" cy=\"72.5\" r=\"7\"/><circle cx=\"50\" cy=\"27.5\" r=\"7\"/></svg>";
        let (r, _, _) = outlines(svg).unwrap();
        eprintln!("halves: {} rings", r.len());
        let r: Vec<Line> = r.into_iter().map(|l| l.into_iter().map(|p| [p[0] * 0.8, p[1] * 0.8]).collect()).collect();
        let ext = |rings: Vec<Line>, m: Material, c: u32| Solid { form: Form::Extrude, rings, depth: 0.18, bevel: 0.9, ..solid((Vec::new(), Vec::new()), m, c) };
        let dark = ext(vec![r[1].clone(), r[2].clone(), r[3].clone()], Material::Metal, 0x3A3C44);
        let light = Solid { inside: vec![dark], ..turned(ext(vec![r[0].clone(), r[2].clone(), r[3].clone()], Material::Plastic, 0xF7F7FA), &look) };
        put(&mut d, "Halves", light);
        v.push(d);
    }
    // 8, 9 a B in rainbow glass, and in silver
    let b_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path d=\"M24 8H58C76 8 85 18 85 31C85 40 80 46 73 49C83 52 89 60 89 71C89 84 79 92 62 92H24ZM40 22V43H56C64 43 68 39 68 32.5C68 26 64 22 56 22ZM40 56V78H59C67 78 72 74 72 67C72 60 67 56 59 56Z\"/></svg>";
    let (b_rings, _, _) = outlines(b_svg).unwrap();
    let b_rings: Vec<Line> = b_rings.into_iter().map(|l| l.into_iter().map(|p| [p[0] * 0.78, p[1] * 0.78]).collect()).collect();
    let letter = |m: Material, c: u32| Solid { form: Form::Extrude, rings: b_rings.clone(), depth: 0.24, bevel: 0.9, ..solid((Vec::new(), Vec::new()), m, c) };
    {
        let mut d = new_doc("b glass", INDIGO);
        let look = Look { turn: -22.0, tilt: 14.0 };
        put(&mut d, "B", Solid { dispersion: 0.8, density: 0.04, ior: 1.5, ..turned(letter(Material::Crystal, 0xF4F8FF), &look) });
        v.push(d);
    }
    {
        let mut d = new_doc("b silver", ORANGE);
        let look = Look { turn: -22.0, tilt: 14.0 };
        put(&mut d, "B", turned(letter(Material::Metal, 0xE6E9EF), &look));
        v.push(d);
    }
    // 10 a glass ball holding a chip
    {
        let mut d = new_doc("orb chip", NIGHT);
        let look = Look { turn: -20.0, tilt: 40.0 };
        put(&mut d, "Glass ball", Solid { dispersion: 0.3, ..glass(sphere([0.0; 3], 0.66), &look, vec![chip(GPU, [0.0; 3], 1.15)]) });
        v.push(d);
    }
    // 11 two strands round each other, blue and green, joined by rungs
    {
        let mut d = new_doc("helix", WHITE);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let strand = |phase: f32| -> Vec<V> { (0..=120).map(|i| { let t = i as f32 / 120.0; let a = phase + t * TAU * 1.25; [0.3 * a.cos(), -0.72 + 1.44 * t, 0.3 * a.sin()] }).collect() };
        let rungs: Vec<Model> = (1..12).map(|k| { let t = k as f32 / 12.0; let a = t * TAU * 1.25; let y = -0.72 + 1.44 * t; tube(&[[0.27 * a.cos(), y, 0.27 * a.sin()], [-0.27 * a.cos(), y, -0.27 * a.sin()]], 0.028) }).collect();
        let inside = vec![plastic(tube(&strand(PI), 0.06), GPU), plastic(merge(rungs), 0xE5E5EA)];
        put(&mut d, "Helix", Solid { inside, ..turned(plastic(tube(&strand(0.0), 0.06), CPU), &look) });
        v.push(d);
    }
    // 12 a glass of two bulbs: a liquid below, a solid ball above (one stuff, two forms)
    {
        let mut d = new_doc("two bulbs", SKY);
        let look = Look { turn: 0.0, tilt: 12.0 };
        let out = spline(&[[0.1, -0.8], [0.3, -0.7], [0.38, -0.44], [0.3, -0.16], [0.1, -0.02], [0.26, 0.12], [0.33, 0.36], [0.26, 0.6], [0.1, 0.72]], 6);
        let wall = 0.025;
        let inside = vec![liquid(lathe(&filling(&out, wall, -0.78, -0.36)), GPU, 0.35), plastic(sphere([0.0, 0.34, 0.0], 0.16), CPU)];
        put(&mut d, "Two bulbs", glass(lathe(&vessel(&out, wall, true)), &look, inside));
        v.push(d);
    }
    // 13 a ball of two halves, the top glass, the bottom dark metal, rolled
    {
        let mut d = new_doc("janus ball", PINK);
        let look = Look { turn: 0.0, tilt: 18.0 };
        let half = |up: bool| -> Model {
            let arc = |a0: f32| -> Line { (0..=64).map(|i| { let a = a0 + PI / 2.0 * i as f32 / 64.0; [0.62 * a.cos(), 0.62 * a.sin()] }).collect() };
            let mut l: Line = if up { vec![[0.0, 0.0]] } else { Vec::new() };
            l.extend(arc(if up { 0.0 } else { -PI / 2.0 }));
            if !up {
                l.push([0.0, 0.0]);
            }
            outward(lathe_n(&l, 128))
        };
        let dark = metal(half(false), 0x3A3C44);
        put(&mut d, "Janus ball", Solid { roll: -30.0, dispersion: 0.4, ..glass(half(true), &look, vec![dark]) });
        v.push(d);
    }
    // 14 an isometric glass cube with the two chips one over the other
    {
        let mut d = new_doc("chip cube", SKY);
        let look = Look { turn: 0.0, tilt: 0.0 };
        let iso = |p: V| spin(p, 45.0, 35.26);
        // (held objects are turned on their own by `spin`, their parts with them)
        let flat = |die: u32, y: f32| Solid { spin: [45.0, 35.26, 0.0], at: iso([0.0, y, 0.0]), ..chip(die, [0.0; 3], 1.15) };
        let cube = Solid { dispersion: 0.3, ..glass(moved(boxed([0.56; 3], 0.4), iso), &look, vec![flat(CPU, 0.2), flat(GPU, -0.2)]) };
        put(&mut d, "Glass cube", cube);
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
    r.cpu = std::env::var_os("GPU").is_none();
    r.draft = std::env::var_os("DRAFT").is_some();
    let docs: Vec<IconDoc> = designs().into_iter().enumerate().filter(|(i, _)| only.as_ref().is_none_or(|o| o.contains(&(i + 1)))).map(|(_, d)| d).collect();
    let n: u32 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(320);
    let (gap, cols) = (34u32, 4u32);
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let t = std::time::Instant::now();
        let img = r.render(doc, look, n);
        eprintln!("{} {:.2}s", doc.name, t.elapsed().as_secs_f32());
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        image::imageops::overlay(&mut out, &img, x as i64, y as i64);
    }
    out.save(&args[1]).unwrap();
    // SAVE=a,b,...: the chosen designs also written as documents with these names (an existing one is kept)
    if let Ok(names) = std::env::var("SAVE") {
        for (doc, name) in docs.iter().zip(names.split(',')) {
            let mut doc = doc.clone();
            doc.name = name.to_string();
            let path = memrium_de::icondoc::doc_path(name);
            if path.exists() {
                eprintln!("{name}: there is a document already, kept");
                continue;
            }
            memrium_de::icondoc::save(&path, &doc).unwrap();
            eprintln!("saved {}", path.display());
        }
    }
}
