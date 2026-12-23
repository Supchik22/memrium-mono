//! Icons of real glass holding things, on different subjects (the way of the paint jar and the pencils in a glass:
//! `Material::Crystal` with `Solid::inside`). One sheet, nothing saved: `glass_things <out.png> [dark]`; ONLY=1,4 N=600.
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

fn designs() -> Vec<IconDoc> {
    let mut v = Vec::new();
    // 1 an hourglass: sand running down between two wooden ends (Clock, Timer)
    {
        let mut d = new_doc("hourglass", INDIGO);
        let look = Look { turn: 0.0, tilt: 12.0 };
        let out = spline(&[[0.3, -0.72], [0.34, -0.55], [0.26, -0.26], [0.07, -0.04], [0.055, 0.0], [0.07, 0.04], [0.26, 0.26], [0.34, 0.55], [0.3, 0.72]], 6);
        let wall = 0.025;
        let sand = 0xF0B45A;
        let bottom = filling(&out, wall, -0.695, -0.48);
        let mut heap = bottom.clone();
        heap.pop();
        heap.extend(spline(&[[inner_at(&out, wall, -0.48, 0.006), -0.48], [0.14, -0.4], [0.0, -0.34]], 6));
        let top = filling(&out, wall, 0.06, 0.36);
        let ends = |y: f32, s: f32| lathe(&[[0.0, y], [0.44, y], [0.47, y + 0.04 * s], [0.47, y + 0.08 * s], [0.44, y + 0.12 * s], [0.0, y + 0.12 * s]]);
        let posts: Vec<Solid> = [-0.39f32, 0.39].iter().map(|x| plastic(tube(&[[*x, -0.72, 0.0], [*x, 0.72, 0.0]], 0.032), 0xB8743A)).collect();
        let mut inside = vec![plastic(lathe(&heap), sand), plastic(lathe(&top), sand), plastic(tube(&[[0.0, 0.06, 0.0], [0.0, -0.36, 0.0]], 0.011), sand), plastic(ends(-0.84, 1.0), 0xC98444), plastic(ends(0.84, -1.0), 0xC98444)];
        inside.extend(posts);
        put(&mut d, "hourglass", glass(lathe(&vessel(&out, wall, true)), &look, inside));
        v.push(d);
    }
    // 2 a flask of green liquid (Science, a calculator of chemistry)
    {
        let mut d = new_doc("flask", WHITE);
        let look = Look { turn: 0.0, tilt: 14.0 };
        let out = spline(&[[0.42, -0.74], [0.46, -0.68], [0.4, -0.38], [0.15, 0.22], [0.12, 0.32], [0.12, 0.66], [0.15, 0.7]], 6);
        let wall = 0.025;
        let bubbles: Vec<Solid> = [([-0.12, -0.45, 0.1], 0.05), ([0.1, -0.3, -0.05], 0.035), ([0.02, -0.55, 0.05], 0.03), ([0.15, -0.6, 0.1], 0.04)].iter().enumerate().map(|(i, (c, r))| Solid { name: format!("Bubble {}", i + 1), density: 0.0, ..glass(sphere(*c, *r), &look, Vec::new()) }).collect();
        let mut inside = vec![liquid(lathe(&filling(&out, wall, -0.715, -0.2)), 0x30D158, 0.3)];
        inside.extend(bubbles);
        put(&mut d, "flask", glass(lathe(&vessel(&out, wall, false)), &look, inside));
        v.push(d);
    }
    // 3 a light bulb with a glowing coil (Ideas, Tips)
    {
        let mut d = new_doc("bulb", GRAPHITE);
        let look = Look { turn: 0.0, tilt: 8.0 };
        let out = spline(&[[0.17, -0.32], [0.19, -0.18], [0.4, 0.12], [0.45, 0.36], [0.36, 0.64], [0.0, 0.78]], 6);
        let mut base = vec![[0.0, -0.32]];
        for i in 0..6 {
            let y = -0.32 - i as f32 * 0.07;
            base.extend([[0.18, y], [0.2, y - 0.02], [0.2, y - 0.045], [0.18, y - 0.07]]);
        }
        base.extend([[0.12, -0.78], [0.06, -0.84], [0.0, -0.84]]);
        let coil: Vec<V> = (0..=160).map(|i| { let t = i as f32 / 160.0; let a = t * TAU * 9.0; [-0.12 + 0.24 * t, 0.22 + 0.035 * a.cos(), 0.035 * a.sin()] }).collect();
        let wires = [vec![[-0.06, -0.3, 0.0], [-0.12, 0.22, 0.0]], vec![[0.06, -0.3, 0.0], [0.12, 0.22, 0.0]]];
        let mut inside = vec![metal(lathe(&base), 0xD8DCE4), plastic(tube(&coil, 0.012), 0xFFB020)];
        inside.extend(wires.iter().map(|w| metal(tube(w, 0.008), 0xB0B4BC)));
        inside.push(Solid { density: 0.0, ..glass(lathe(&[[0.0, -0.32], [0.07, -0.32], [0.05, -0.1], [0.0, -0.08]]), &look, Vec::new()) });
        put(&mut d, "bulb", Solid { colour: hex(0xFFF6E0), ..glass(lathe(&vessel(&out, 0.02, true)), &look, inside) });
        v.push(d);
    }
    // 4 a snow globe with a fir tree (Weather, Winter)
    {
        let mut d = new_doc("snow globe", SKY);
        let look = Look { turn: 0.0, tilt: 12.0 };
        let globe = ball_line(0.6, 0.12);
        let out: Line = globe.iter().skip(4).copied().collect();
        let base = lathe(&spline(&[[0.0, -0.8], [0.56, -0.8], [0.6, -0.74], [0.5, -0.46], [0.42, -0.4], [0.0, -0.4]], 4));
        let snow_floor = lathe(&[[0.0, -0.38], [inner_at(&out, 0.02, -0.3, 0.01), -0.38], [inner_at(&out, 0.02, -0.3, 0.01), -0.3], [0.0, -0.26]]);
        let tree: Vec<Solid> = (0..3).map(|k| { let y = -0.22 + k as f32 * 0.17; let r = 0.3 - k as f32 * 0.07; plastic(lathe(&[[0.0, y], [r, y], [0.0, y + 0.3]]), 0x1FA34A) }).collect();
        let mut next = rng(7);
        let flakes: Vec<(V, f32, u32)> = (0..40).map(|_| { let a = next() * TAU; let r = next().sqrt() * 0.46; ([r * a.cos(), -0.2 + next() * 0.75, r * a.sin()], 0.018, 0xFFFFFF) }).filter(|(p, _, _)| p[0].hypot(p[1] - 0.12).hypot(p[2]) < 0.52).collect();
        let mut inside = vec![plastic(base, 0xD9333F), plastic(snow_floor, 0xFFFFFF), plastic(lathe(&[[0.0, -0.3], [0.05, -0.3], [0.05, -0.2], [0.0, -0.2]]), 0x8A5A2B)];
        inside.extend(tree);
        inside.push(plastic(lathe(&ball_line(0.04, 0.52).into_iter().rev().collect::<Vec<_>>()), 0xFFD60A));
        inside.push(many(Form::Sphere, &flakes, Material::Plastic));
        put(&mut d, "globe", glass(lathe(&vessel(&out, 0.02, true)), &look, inside));
        v.push(d);
    }
    // 5 a message in a bottle (Mail, Messages)
    {
        let mut d = new_doc("bottle", TEAL);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let out = spline(&[[0.3, -0.76], [0.33, -0.7], [0.33, 0.06], [0.28, 0.24], [0.13, 0.4], [0.11, 0.6], [0.13, 0.64]], 6);
        let paper = moved(lathe(&[[0.0, -0.34], [0.085, -0.34], [0.085, 0.34], [0.0, 0.34]]), |p| { let q = rot_z(p, 62.0, [0.0, 0.0]); [q[0], q[1] - 0.28, q[2]] });
        let band = moved(lathe(&[[0.0, -0.03], [0.09, -0.03], [0.09, 0.03], [0.0, 0.03]]), |p| { let q = rot_z(p, 62.0, [0.0, 0.0]); [q[0], q[1] - 0.28, q[2]] });
        let cork = lathe(&[[0.0, 0.52], [0.075, 0.52], [0.095, 0.78], [0.0, 0.78]]);
        let inside = vec![plastic(paper, 0xF5E6C4), plastic(band, 0xD9333F), plastic(cork, 0xB8834A)];
        put(&mut d, "bottle", Solid { colour: hex(0xE8FFF2), density: 0.12, ..glass(lathe(&vessel(&out, 0.025, false)), &look, inside) });
        v.push(d);
    }
    // 6 a gumball machine (Store, Shop)
    {
        let mut d = new_doc("gumballs", RED);
        let look = Look { turn: 0.0, tilt: 12.0 };
        let globe = ball_line(0.5, 0.22);
        let out: Line = globe.iter().skip(3).copied().collect();
        let balls = pile(0.44, -0.18, 0.5, 0.085, &[0xFF3B30, 0xFF9500, 0xFFCC00, 0x34C759, 0x0A84FF, 0xAF52DE, 0xFF2D92, 0xFFFFFF], 3);
        let balls: Vec<(V, f32, u32)> = balls.into_iter().filter(|(p, r, _)| (p[0].powi(2) + (p[1] - 0.22).powi(2) + p[2].powi(2)).sqrt() < 0.46 - r).collect();
        let base = lathe(&spline(&[[0.0, -0.84], [0.42, -0.84], [0.44, -0.78], [0.34, -0.36], [0.26, -0.28], [0.0, -0.28]], 4));
        let cap = lathe(&[[0.0, 0.7], [0.14, 0.7], [0.14, 0.78], [0.0, 0.8]]);
        // (the turning knob on the front of the base: a disc facing the viewer)
        let knob = moved(on_side(lathe(&[[0.0, -0.03], [0.09, -0.03], [0.1, 0.0], [0.09, 0.03], [0.0, 0.03]])), |p| add(p, [0.0, -0.58, 0.4]));
        let inside = vec![plastic(base, 0xE8212D), metal(cap, 0xD8DCE4), metal(knob, 0xE6E9EF), many(Form::Sphere, &balls, Material::Plastic)];
        put(&mut d, "globe", glass(lathe(&vessel(&out, 0.02, true)), &look, inside));
        v.push(d);
    }
    // 7 a glass of lemonade with ice and a straw (Drinks, Summer)
    {
        let mut d = new_doc("lemonade", YELLOW);
        let look = Look { turn: 0.0, tilt: 12.0 };
        let out = spline(&[[0.3, -0.78], [0.33, -0.74], [0.4, 0.5], [0.41, 0.56]], 6);
        let wall = 0.025;
        let straw = tube(&[[0.12, -0.6, 0.0], [0.18, 0.4, 0.0], [0.26, 0.78, 0.0]], 0.035);
        let lemon = moved(on_side(lathe(&[[0.0, -0.025], [0.2, -0.025], [0.21, 0.0], [0.2, 0.025], [0.0, 0.025]])), |p| { let q = rot_z(p, 0.0, [0.0, 0.0]); [q[0] - 0.32, q[1] + 0.5, q[2] + 0.1] });
        let cubes: Vec<Solid> = [[-0.13, 0.3, 0.06], [0.11, 0.22, -0.08], [0.0, 0.08, 0.1]].iter().enumerate().map(|(i, c)| {
            let line = [[0.0, -0.09], [0.09, -0.09], [0.1, -0.08], [0.1, 0.08], [0.09, 0.09], [0.0, 0.09]];
            Solid { density: 0.0, ior: 1.31, ..glass(moved(lathe_n(&line, 4), |p| add(rot_z(p, 20.0 + i as f32 * 25.0, [0.0, 0.0]), *c)), &look, Vec::new()) }
        }).collect();
        let mut inside = vec![liquid(lathe(&filling(&out, wall, -0.755, 0.36)), 0xFFE14D, 0.45), plastic(straw, 0xFF3B6A), plastic(lemon, 0xFFD60A)];
        inside.extend(cubes);
        put(&mut d, "glass", glass(lathe(&vessel(&out, wall, false)), &look, inside));
        v.push(d);
    }
    // 8 three test tubes in a rack (Science, Lab)
    {
        let mut d = new_doc("test tubes", WHITE);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let mut tubes = Vec::new();
        for (k, (x, colour, level)) in [(-0.3f32, 0xFF3B30u32, 0.1f32), (0.0, 0x34C759, -0.15), (0.3, 0x0A84FF, 0.25)].iter().enumerate() {
            let out: Line = { let mut l: Line = (0..=10).map(|i| { let a = -PI / 2.0 + PI / 2.0 * i as f32 / 10.0; [0.1 * a.cos(), -0.55 + 0.1 * a.sin()] }).skip(1).collect(); l.extend([[0.1, 0.62], [0.12, 0.66]]); l };
            let liq = moved(lathe(&filling(&out, 0.018, -0.63, *level)), |p| [p[0] + x, p[1], p[2]]);
            let tube_glass = moved(lathe(&vessel(&out, 0.018, false)), |p| [p[0] + x, p[1], p[2]]);
            let _ = k;
            tubes.push((tube_glass, liq, *colour));
        }
        let rack = Solid { form: Form::Cube, size: [0.56, 0.04, 0.18], bevel: 0.5, parts: vec![Part { form: Form::Cube, size: [0.56, 0.04, 0.18], at: [0.0, -1.08, 0.0], colour: hex(0xFFFFFF), bevel: 0.5 }, Part { form: Form::Cube, size: [0.04, 0.6, 0.04], at: [-0.52, -0.52, -0.14], colour: hex(0xFFFFFF), bevel: 0.4 }, Part { form: Form::Cube, size: [0.04, 0.6, 0.04], at: [0.52, -0.52, -0.14], colour: hex(0xFFFFFF), bevel: 0.4 }], ..solid((Vec::new(), Vec::new()), Material::Plastic, 0xF2F2F5) };
        let rack = Solid { points: Vec::new(), faces: Vec::new(), ..rack };
        let rack = moved_solid(rack, [0.0, 0.42, 0.0]);
        // the first tube holds the scene: the other tubes, the liquids, the rack
        let mut iter = tubes.into_iter();
        let (g0, l0, c0) = iter.next().unwrap();
        let mut inside = vec![liquid(l0, c0, 0.6)];
        for (g, l, c) in iter {
            inside.push(liquid(l, c, 0.6));
            inside.push(Solid { inside: Vec::new(), ..glass(g, &look, Vec::new()) });
        }
        inside.push(rack);
        put(&mut d, "tubes", glass(g0, &look, inside));
        v.push(d);
    }
    // 9 a glass paperweight with a heart in it (Favourites, Love)
    {
        let mut d = new_doc("paperweight", PINK);
        // (the heart is the main object and faces the viewer; the cube round it is turned on its own, its turn put into its
        // corners, as the scene takes the main object's turn for everything in it)
        let look = Look { turn: 0.0, tilt: 6.0 };
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path d=\"M50 88C20 66 6 50 6 32C6 18 17 8 30 8C39 8 46 13 50 20C54 13 61 8 70 8C83 8 94 18 94 32C94 50 80 66 50 88Z\"/></svg>";
        let (rings, _, _) = outlines(svg).unwrap();
        let rings: Vec<Vec<[f32; 2]>> = rings.into_iter().map(|r| r.into_iter().map(|p| [p[0] * 0.42, p[1] * 0.42 + 0.01]).collect()).collect();
        // (seen nearly from the front: through a side face a cube shows the heart a second time, true of glass and
        // confusing in an icon)
        let cube = Solid { dispersion: 0.12, ..glass(moved(boxed([0.66, 0.66, 0.5], 0.7), |p| spin(p, 14.0, 6.0)), &look, Vec::new()) };
        let heart = Solid { name: "Heart".into(), form: Form::Extrude, rings: rings.clone(), depth: 0.2, bevel: 0.9, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0xFF2D55) };
        put(&mut d, "Glass cube", Solid { inside: vec![heart], ..cube });
        v.push(d);
        // 9b the same heart under a glass dome, as a paperweight is: the round top makes it bigger and shows it once
        let mut d = new_doc("paperweight dome", PINK);
        let look = Look { turn: 0.0, tilt: 16.0 };
        let dome: Line = { let mut l = vec![[0.0, -0.5]]; l.extend((0..=40).map(|i| { let a = PI / 2.0 * i as f32 / 40.0; [0.74 * a.cos(), -0.5 + 0.9 * a.sin()] })); l };
        let glass_dome = Solid { dispersion: 0.15, ..glass(lathe(&dome), &look, Vec::new()) };
        let big: Vec<Vec<[f32; 2]>> = rings.iter().map(|r| r.iter().map(|p| [p[0] * 0.72, p[1] * 0.72 - 0.2]).collect()).collect();
        let heart = Solid { name: "Heart".into(), form: Form::Extrude, rings: big, depth: 0.22, bevel: 0.9, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0xFF2D55) };
        put(&mut d, "Glass dome", Solid { inside: vec![heart], ..glass_dome });
        v.push(d);
    }
    // 10 a thermometer (Weather, System monitor)
    {
        let mut d = new_doc("thermometer", ORANGE);
        let look = Look { turn: 0.0, tilt: 6.0 };
        let out = spline(&[[0.04, -0.82], [0.18, -0.78], [0.22, -0.64], [0.18, -0.5], [0.08, -0.42], [0.08, 0.7], [0.04, 0.78]], 6);
        let red = lathe(&spline(&[[0.0, -0.79], [0.15, -0.76], [0.19, -0.64], [0.15, -0.52], [0.04, -0.44], [0.04, 0.3], [0.0, 0.3]], 6));
        let mut ticks: Vec<Part> = (0..9).map(|i| Part { form: Form::Cube, size: [if i % 2 == 0 { 0.07 } else { 0.045 }, 0.008, 0.01], at: [0.22, -0.3 + i as f32 * 0.12, 0.04], colour: hex(0x8E8E93), bevel: 0.2 }).collect();
        ticks.extend((0..9).map(|i| Part { form: Form::Cube, size: [if i % 2 == 0 { 0.07 } else { 0.045 }, 0.008, 0.01], at: [-0.22, -0.3 + i as f32 * 0.12, 0.04], colour: hex(0x8E8E93), bevel: 0.2 }));
        let board = Solid { form: Form::Cube, size: [0.36, 0.86, 0.03], bevel: 0.9, parts: ticks, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0xFFFFFF) };
        let board = moved_solid(board, [0.0, -0.02, -0.14]);
        put(&mut d, "thermometer", glass(lathe(&vessel(&out, 0.02, true)), &look, vec![plastic(red, 0xFF3B30), board]));
        v.push(d);
    }
    // 11 a money jar with gold coins (Finance, Wallet)
    {
        let mut d = new_doc("coin jar", GREEN);
        let look = Look { turn: 0.0, tilt: 18.0 };
        let out = spline(&[[0.4, -0.74], [0.44, -0.66], [0.45, 0.36], [0.36, 0.46], [0.32, 0.5], [0.32, 0.6]], 6);
        let mut next = rng(11);
        let mut coins = Vec::new();
        for layer in 0..9 {
            for _ in 0..5 {
                let a = next() * TAU;
                let r = next().sqrt() * 0.26;
                coins.push(([r * a.cos(), -0.66 + layer as f32 * 0.07 + next() * 0.03, r * a.sin()], 0.1, if next() > 0.3 { 0xF5C542 } else { 0xE0A82E }));
            }
        }
        let lid = lathe(&[[0.0, 0.56], [0.35, 0.56], [0.36, 0.6], [0.36, 0.7], [0.33, 0.73], [0.0, 0.73]]);
        let slot = Solid { form: Form::Cube, size: [0.16, 0.012, 0.03], ..solid((Vec::new(), Vec::new()), Material::Plastic, 0x1C1C1E) };
        let slot = moved_solid(slot, [0.0, 0.735, 0.0]);
        let inside = vec![Solid { parts: coins[1..].iter().map(|(at, r, c)| Part { form: Form::Cylinder, size: [*r, 0.018, *r], at: *at, colour: hex(*c), bevel: 0.6 }).collect(), ..metal(moved(lathe(&[[0.0, -0.018], [0.1, -0.018], [0.1, 0.018], [0.0, 0.018]]), |p| add(p, coins[0].0)), 0xF5C542) }, metal(lid, 0xD8DCE4), slot];
        put(&mut d, "jar", glass(lathe(&vessel(&out, 0.025, false)), &look, inside));
        v.push(d);
    }
    // 12 a glass dome over a chip (Hardware, System)
    {
        let mut d = new_doc("cloche", INDIGO);
        let look = Look { turn: 0.0, tilt: 20.0 };
        // the dome: its outside from the rim up to the top, its inside back down to the rim, the rim closing it
        let quarter = |r: f32, h: f32, up: bool| -> Line { (0..=24).map(|i| { let k = if up { i } else { 24 - i }; let a = PI / 2.0 * k as f32 / 24.0; [r * a.cos(), -0.38 + h * a.sin()] }).collect() };
        let mut rim = quarter(0.62, 0.66, true);
        rim.extend(quarter(0.595, 0.635, false));
        rim.push([0.62, -0.38]);
        let stand = lathe(&spline(&[[0.0, -0.55], [0.72, -0.55], [0.74, -0.47], [0.7, -0.4], [0.0, -0.4]], 4));
        let mut pins = Vec::new();
        for i in 0..5 {
            let o = -0.2 + i as f32 * 0.1;
            for (x, z) in [(o, 0.3), (o, -0.3), (0.3, o), (-0.3, o)] {
                pins.push(Part { form: Form::Cube, size: if x.abs() > 0.29 { [0.05, 0.012, 0.025] } else { [0.025, 0.012, 0.05] }, at: [x, -0.025, z], colour: hex(0xD8DCE4), bevel: 0.3 });
            }
        }
        pins.push(Part { form: Form::Cube, size: [0.14, 0.012, 0.14], at: [0.0, 0.062, 0.0], colour: hex(0x5E5CE6), bevel: 0.4 });
        let chip = Solid { form: Form::Cube, size: [0.27, 0.06, 0.27], bevel: 0.4, parts: pins, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0x2C2C30) };
        let chip = moved_solid(chip, [0.0, -0.34, 0.0]);
        let knob = Solid { density: 0.0, ..glass(sphere([0.0, 0.33, 0.0], 0.07), &look, Vec::new()) };
        put(&mut d, "dome", glass(lathe(&rim), &look, vec![metal(stand, 0xE6E9EF), chip, knob]));
        v.push(d);
    }
    // 13 a lantern jar of fireflies (Night, Do not disturb)
    {
        let mut d = new_doc("fireflies", NIGHT);
        let look = Look { turn: 0.0, tilt: 14.0 };
        let out = spline(&[[0.38, -0.74], [0.42, -0.68], [0.44, 0.3], [0.34, 0.44], [0.3, 0.5], [0.3, 0.58]], 6);
        let mut next = rng(5);
        let flies: Vec<(V, f32, u32)> = (0..16).map(|_| { let a = next() * TAU; let r = next().sqrt() * 0.3; ([r * a.cos(), -0.6 + next() * 0.95, r * a.sin()], 0.025 + next() * 0.025, if next() > 0.5 { 0xFFF27A } else { 0xC8FF5A }) }).collect();
        let lid = lathe(&[[0.0, 0.54], [0.33, 0.54], [0.34, 0.58], [0.34, 0.68], [0.31, 0.7], [0.0, 0.7]]);
        let handle: Vec<V> = (0..=40).map(|i| { let a = PI * i as f32 / 40.0; [0.3 * a.cos(), 0.68 + 0.22 * a.sin(), 0.0] }).collect();
        let grass: Vec<Solid> = (0..9).map(|i| { let x = -0.28 + i as f32 * 0.07; let h = 0.12 + (i * 7 % 5) as f32 * 0.04; plastic(tube(&[[x, -0.7, 0.05], [x + 0.03, -0.7 + h, 0.05]], 0.016), 0x34C759) }).collect();
        let mut inside = vec![many(Form::Sphere, &flies, Material::Plastic), metal(lid, 0xC9A35B), metal(tube(&handle, 0.018), 0xC9A35B)];
        inside.extend(grass);
        put(&mut d, "jar", glass(lathe(&vessel(&out, 0.025, false)), &look, inside));
        v.push(d);
    }
    // 14 a round bowl with a goldfish (Aquarium, Pets)
    {
        let mut d = new_doc("fish bowl", SKY);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let globe = ball_line(0.62, -0.05);
        let out: Line = globe.iter().skip(5).filter(|p| p[1] < 0.42).copied().chain([[0.47, 0.44]]).collect();
        let wall = 0.022;
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 60\"><path d=\"M8 30C20 8 52 6 66 22L88 8C92 24 92 36 88 52L66 38C52 54 20 52 8 30Z\"/></svg>";
        let (rings, _, _) = outlines(svg).unwrap();
        let rings = rings.into_iter().map(|r| r.into_iter().map(|p| [p[0] * 0.34 - 0.04, p[1] * 0.34 + 0.0]).collect()).collect();
        let fish = Solid { form: Form::Extrude, rings, depth: 0.12, bevel: 0.9, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0xFF8A1E) };
        let pebbles = pile(0.42, -0.62, -0.5, 0.05, &[0xFFFFFF, 0x8E8E93, 0xFF9F0A, 0x5E5CE6], 9);
        let water = liquid(lathe(&filling(&out, wall, -0.64, 0.28)), 0x7FD3FF, 0.22);
        put(&mut d, "bowl", glass(lathe(&vessel(&out, wall, false)), &look, vec![water, fish, many(Form::Sphere, &pebbles, Material::Plastic)]));
        v.push(d);
    }
    // 15 a potion flask (Games, Magic)
    {
        let mut d = new_doc("potion", NIGHT);
        let look = Look { turn: 0.0, tilt: 10.0 };
        let globe = ball_line(0.46, -0.3);
        let mut out: Line = globe.iter().skip(2).filter(|p| p[1] < 0.02).copied().collect();
        out.extend(spline(&[[0.14, 0.12], [0.11, 0.2], [0.11, 0.5], [0.15, 0.56]], 4));
        let liq = liquid(lathe(&filling(&out, 0.022, -0.735, -0.12)), 0xBF5AF2, 0.32);
        let cork = lathe(&[[0.0, 0.42], [0.085, 0.42], [0.105, 0.68], [0.0, 0.68]]);
        let bubbles: Vec<Solid> = [([0.12, -0.25, 0.1], 0.06), ([-0.15, -0.4, 0.05], 0.045), ([0.0, 0.0, 0.0], 0.035), ([0.05, 0.25, 0.02], 0.03)].iter().enumerate().map(|(i, (c, r))| Solid { name: format!("Bubble {}", i + 1), density: 0.0, ..glass(sphere(*c, *r), &look, Vec::new()) }).collect();
        let mut inside = vec![liq, plastic(cork, 0xB8834A)];
        inside.extend(bubbles);
        put(&mut d, "flask", glass(lathe(&vessel(&out, 0.022, false)), &look, inside));
        v.push(d);
    }
    // 16 a pill capsule full of grains (Health)
    {
        let mut d = new_doc("capsule", WHITE);
        let look = Look { turn: 0.0, tilt: 0.0 };
        let half = |s: f32| -> Line { (0..=16).map(|i| { let a = PI / 2.0 * i as f32 / 16.0; [0.26 * a.cos(), s * (0.4 + 0.26 * a.sin())] }).collect() };
        let mut out: Line = half(-1.0);
        out.reverse();
        out.extend(half(1.0).into_iter().filter(|p| p[1] > 0.0));
        let out: Line = out.into_iter().filter(|p| p[0] > 0.01).collect();
        let tilt = |m: Model| moved(m, |p| rot_z(p, -40.0, [0.0, 0.0]));
        let shell = lathe(&vessel(&out, 0.02, true));
        let cap = lathe(&{ let mut l: Line = vec![[0.0, -0.68]]; l.extend(half(-1.0).into_iter().rev().map(|p| [p[0] + 0.012, p[1] - 0.006]).filter(|p| p[0] > 0.02)); l.extend([[0.272, 0.0], [0.24, 0.0], [0.0, 0.0]]); l });
        let grains = pile(0.2, -0.0, 0.55, 0.04, &[0xFF3B30, 0xFFCC00, 0xFFFFFF, 0x30D158], 4);
        let grains: Vec<(V, f32, u32)> = grains.into_iter().map(|(p, r, c)| (rot_z(p, -40.0, [0.0, 0.0]), r, c)).collect();
        put(&mut d, "capsule", glass(tilt(shell), &look, vec![plastic(tilt(cap), 0xFF3B30), many(Form::Sphere, &grains, Material::Plastic)]));
        v.push(d);
    }
    // 17-20 an ice cube with a heart frozen in it, seen isometrically: white and cold, not clear (haze inside, a frosted
    // surface), from a little cloudy to nearly milk
    let heart_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><path d=\"M50 88C20 66 6 50 6 32C6 18 17 8 30 8C39 8 46 13 50 20C54 13 61 8 70 8C83 8 94 18 94 32C94 50 80 66 50 88Z\"/></svg>";
    let (heart_rings, _, _) = outlines(heart_svg).unwrap();
    for (name, plate, haze, rough) in [("ice a", (0xE4F6FF, 0x8CCBF2), 0.2, 0.42), ("ice b", (0x3A4F86, 0x101A3A), 0.2, 0.42), ("ice c", (0xFF8CC6, 0xD62F84), 0.2, 0.42), ("ice d", (0xE4F6FF, 0x8CCBF2), 0.3, 0.42)] {
        let mut d = new_doc(name, plate);
        let look = Look { turn: 0.0, tilt: 0.0 };
        // (`rough` here is the heart's size: the frosting of the surface is kept the same for all)
        let size = rough;
        let rough = 0.2;
        let rings: Vec<Vec<[f32; 2]>> = heart_rings.iter().map(|r| r.iter().map(|p| [p[0] * size, p[1] * size + 0.02]).collect()).collect();
        // (the isometric view: turned 45 degrees, tipped by the angle whose tangent is 1 / sqrt 2)
        let iso = |p: V| spin(p, 45.0, 35.26);
        // (a weak bend: ice's own 1.31 splits the heart in two through the two front faces of the corner)
        let ice = Solid { name: "Ice cube".into(), colour: hex(0xEAF6FF), density: 0.12, haze, rough: rough * 0.4, ior: 1.12, dispersion: 0.05, ..glass(moved(boxed([0.56; 3], 0.55), iso), &look, Vec::new()) };
        // a few air bubbles caught in the ice
        let bubbles: Vec<Solid> = [([0.3, -0.25, 0.2], 0.03), ([-0.28, 0.3, 0.1], 0.022), ([0.18, 0.36, -0.2], 0.018), ([-0.2, -0.32, 0.25], 0.026)].iter().enumerate().map(|(i, (c, r))| Solid { name: format!("Bubble {}", i + 1), density: 0.0, haze: 0.0, ior: 1.0 / 1.31 * 1.31, ..glass(sphere(*c, *r), &look, Vec::new()) }).collect();
        // (the ice is the layer, and the heart is held in it with the bubbles)
        let heart = Solid { name: "Heart".into(), form: Form::Extrude, rings, depth: 0.24, bevel: 0.9, ..solid((Vec::new(), Vec::new()), Material::Plastic, 0xFF2D55) };
        let mut inside = vec![heart];
        inside.extend(bubbles);
        put(&mut d, "Ice cube", Solid { inside, ..ice });
        v.push(d);
    }
    v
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // `glass_things name-held <doc>...`: the objects held in the saved documents get names for the editor's list (the
    // rest of each document, perhaps changed in the editor since, stays as it is; a copy of it is kept first)
    // `glass_things glass-holds <doc>...`: the glass round the heart becomes the layer and the heart one of what it holds,
    // kept turned as it was (a copy of each document is kept first)
    if args.get(1).is_some_and(|a| a == "glass-holds") {
        use memrium_de::icondoc::{doc_path, load, save};
        for name in &args[2..] {
            let path = doc_path(name);
            let mut doc = load(&path).unwrap();
            let dir = path.parent().unwrap().with_file_name("icons-backup");
            let backup = dir.join(format!("{name}.before-glass-holds-2026-12-21.memicon"));
            if !backup.exists() {
                std::fs::copy(&path, &backup).unwrap();
            }
            for node in doc.nodes.iter_mut() {
                let Kind::Layer(l) = &mut node.kind else { continue };
                let Some(mut held) = Solid::from_svg(&l.svg) else { continue };
                let Some(k) = held.inside.iter().position(|h| h.material == Material::Crystal && h.ior > 1.05) else { continue };
                if held.material == Material::Crystal {
                    continue;
                }
                let mut glass = held.inside.remove(k);
                let rest = std::mem::take(&mut held.inside);
                (glass.turn, glass.tilt, glass.roll, glass.light) = (held.turn, held.tilt, held.roll, held.light);
                held.name = "Heart".into();
                glass.inside = std::iter::once(held).chain(rest).collect();
                node.name = glass.label();
                l.svg = glass.to_svg().into();
            }
            save(&path, &doc).unwrap();
            eprintln!("{name}: the glass holds the heart now");
        }
        return;
    }
    if args.get(1).is_some_and(|a| a == "name-held") {
        use memrium_de::icondoc::{doc_path, load, save};
        for name in &args[2..] {
            let path = doc_path(name);
            let mut doc = load(&path).unwrap();
            // (beside the icons it would be listed as an icon of its own)
            let dir = path.parent().unwrap().with_file_name("icons-backup");
            std::fs::create_dir_all(&dir).unwrap();
            let backup = dir.join(format!("{name}.before-names-2026-12-21.memicon"));
            // (the first copy is the one worth keeping)
            if !backup.exists() {
                std::fs::copy(&path, &backup).unwrap();
            }
            for node in doc.nodes.iter_mut() {
                if let Kind::Layer(l) = &mut node.kind {
                    if let Some(mut s) = Solid::from_svg(&l.svg) {
                        // (the layer is the main object, the heart: named so, the glass round it is listed under it)
                        if s.form == Form::Extrude && s.material == Material::Plastic {
                            node.name = "Heart".into();
                        }
                        let mut bubble = 0;
                        for h in s.inside.iter_mut().filter(|h| h.name.is_empty()) {
                            h.name = if h.haze > 0.0 { "Ice cube".into() } else if h.material == Material::Crystal && h.ior < 1.05 { bubble += 1; format!("Bubble {bubble}") } else if h.material == Material::Crystal { "Glass".into() } else { h.label() };
                        }
                        l.svg = s.to_svg().into();
                    }
                }
            }
            save(&path, &doc).unwrap();
            eprintln!("{name}: named, the old one kept as {}", backup.display());
        }
        return;
    }
    let look = if args.iter().skip(2).any(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let only: Option<Vec<usize>> = std::env::var("ONLY").ok().map(|s| s.split(',').filter_map(|v| v.parse().ok()).collect());
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = std::env::var_os("GPU").is_none();
    r.draft = std::env::var_os("DRAFT").is_some();
    r.quick = std::env::var_os("QUICK").is_some();
    let docs: Vec<IconDoc> = designs().into_iter().enumerate().filter(|(i, _)| only.as_ref().is_none_or(|o| o.contains(&(i + 1)))).map(|(_, d)| d).collect();
    let n: u32 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(320);
    let (gap, cols) = (34u32, 4u32);
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let t = std::time::Instant::now();
        let mut img = r.render(doc, look, n);
        eprintln!("{} {:.2}s", doc.name, t.elapsed().as_secs_f32());
        // REPEAT=k: drawn k more times turned a little each time, as the editor does while the object is turned
        for k in 0..std::env::var("REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(0u32) {
            let mut d = doc.clone();
            for node in d.nodes.iter_mut() {
                if let Kind::Layer(l) = &mut node.kind {
                    if let Some(mut s) = Solid::from_svg(&l.svg) {
                        s.turn += 3.0 * (k + 1) as f32;
                        l.svg = s.to_svg().into();
                    }
                }
            }
            let t = std::time::Instant::now();
            img = r.render(&d, look, n);
            eprintln!("  turned {:.3}s", t.elapsed().as_secs_f32());
        }
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        image::imageops::overlay(&mut out, &img, x as i64, y as i64);
    }
    out.save(&args[1]).unwrap();
    // SAVE=a,b,...: the chosen designs also written as documents with these names, to be opened in the editor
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
