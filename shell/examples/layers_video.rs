//! A film of icons being put together on a slab: the plates fall first, then the layers, wave by wave; the stacks come
//! apart in the air once and close again, and the camera climbs to look from above.
//! `layers_video <out.mp4> [--still <seconds> <out.png>]` (needs ffmpeg). The layer pictures are drawn by the icon
//! renderer; the camera, the slab, the shadows and the motion blur are done here, on the processor.
use image::RgbaImage;
use memrium_de::icondoc::{self, Appearance, IconDoc, Kind, Node};
use memrium_de::iconrender::{effective_props, GlassTune, Renderer};
use std::io::Write;

const W: usize = 1920;
const H: usize = 1080;
const FPS: usize = 25;
const LENGTH: f32 = 19.0;
/// the pictures of the layers, in pixels
const TEX: u32 = 512;
const COLS: usize = 5;
const STEP: f32 = 1.36;
const PLATE_THICK: f32 = 0.085;
const LAYER_THICK: f32 = 0.035;
const WAVES: usize = 4;
const ICONS: [&str; 15] = [
    "memrium-files", "memrium-pictures", "preferences-desktop-theme-windowdecorations", "memrium-secrets", "memrium-blink",
    "kate", "memrium-packages", "memrium-endorphin", "brave-browser-beta", "memrium-icons",
    "preferences-system-services", "memrium-archive", "org.telegram.desktop", "preferences-desktop-gestures-touch", "utilities-system-monitor",
];

type V3 = [f32; 3];
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt())
}
fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}
fn smooth(v: f32) -> f32 {
    let v = clamp01(v);
    v * v * (3.0 - 2.0 * v)
}
fn span(t: f32, a: f32, b: f32) -> f32 {
    clamp01((t - a) / (b - a))
}

/// A picture with premultiplied colour and its smaller copies.
struct Tex {
    levels: Vec<(usize, Vec<[f32; 4]>)>,
}

impl Tex {
    fn new(img: &RgbaImage) -> Tex {
        let mut n = img.width() as usize;
        let mut cur: Vec<[f32; 4]> = img.pixels().map(|p| {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
        }).collect();
        let mut levels = Vec::new();
        while n >= 8 {
            let m = n / 2;
            let small = (0..m * m).map(|i| {
                let (x, y) = (i % m * 2, i / m * 2);
                let mut s = [0.0; 4];
                for k in [y * n + x, y * n + x + 1, (y + 1) * n + x, (y + 1) * n + x + 1] {
                    for c in 0..4 {
                        s[c] += cur[k][c] * 0.25;
                    }
                }
                s
            }).collect();
            levels.push((n, std::mem::replace(&mut cur, small)));
            n = m;
        }
        Tex { levels }
    }

    fn at(&self, level: usize, u: f32, v: f32) -> [f32; 4] {
        let (n, d) = &self.levels[level];
        let (x, y) = (u * *n as f32 - 0.5, v * *n as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let get = |x: i32, y: i32| if x < 0 || y < 0 || x >= *n as i32 || y >= *n as i32 { [0.0; 4] } else { d[y as usize * n + x as usize] };
        let (x0, y0) = (x0 as i32, y0 as i32);
        let (a, b, c, e) = (get(x0, y0), get(x0 + 1, y0), get(x0, y0 + 1), get(x0 + 1, y0 + 1));
        std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + e[i] * fx) * fy)
    }

    /// `lod` 0 is the full picture, each step halves it; between steps the two are mixed.
    fn sample(&self, lod: f32, u: f32, v: f32) -> [f32; 4] {
        if !(-0.02..=1.02).contains(&u) || !(-0.02..=1.02).contains(&v) {
            return [0.0; 4];
        }
        let lod = lod.clamp(0.0, (self.levels.len() - 1) as f32);
        let l = lod as usize;
        let k = lod - l as f32;
        let a = self.at(l, u, v);
        if k < 0.01 {
            return a;
        }
        let b = self.at(l + 1, u, v);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
    }
}

struct Icon {
    /// the plate alone, without its own shadow: what falls first
    plate: Tex,
    /// the icon after 0, 1, 2 ... layers, as the renderer really draws it
    stages: Vec<Tex>,
    /// each layer on nothing
    layers: Vec<Tex>,
    at: [f32; 2],
}

fn visible(n: &Node) -> bool {
    let p = effective_props(n, Appearance::Default);
    p.visible && p.opacity > 0.01
}

fn load(name: &str, docs: &[IconDoc], at: [f32; 2]) -> Icon {
    let doc = docs.iter().find(|d| d.name == name).unwrap_or_else(|| panic!("no icon {name}"));
    let mut r = Renderer::new();
    r.cpu = true;
    r.tune = GlassTune::load();
    let mut doc = doc.clone();
    doc.icon_tint = Some(r.icon_colour(&doc));
    let mut nodes: Vec<Node> = doc.nodes.iter().filter(|n| visible(n)).cloned().collect();
    if nodes.len() == 1 && matches!(nodes[0].kind, Kind::Group(_)) {
        let inner: Vec<Node> = nodes[0].children().iter().filter(|n| visible(n)).cloned().collect();
        if inner.len() > 1 {
            nodes = inner;
        }
    }
    // at most `WAVES` pieces: neighbouring layers fall together
    let count = nodes.len().min(WAVES);
    let pieces: Vec<Vec<Node>> = (0..count).map(|i| nodes[i * nodes.len() / count..(i + 1) * nodes.len() / count].to_vec()).collect();
    println!("{name}: {} layers in {count} waves", nodes.len());
    let with = |nodes: Vec<Node>| IconDoc { nodes, ..doc.clone() };
    let stages = (0..=count).map(|k| {
        let part = if k == count { doc.clone() } else { with(pieces[..k].concat()) };
        Tex::new(&r.render(&part, Appearance::Default, TEX))
    }).collect();
    let mut s = Renderer::new();
    s.cpu = true;
    s.tune = GlassTune { shadow: 0.0, ..GlassTune::load() };
    let plate = Tex::new(&s.render(&with(Vec::new()), Appearance::Default, TEX));
    s.bare = true;
    let layers = pieces.iter().map(|p| Tex::new(&s.render(&with(p.clone()), Appearance::Default, TEX))).collect();
    Icon { plate, stages, layers, at }
}

struct Cam {
    pos: V3,
    f: V3,
    right: V3,
    up: V3,
    focal: f32,
}

/// Keys of the camera: time, turn (degrees), height above the slab (degrees), distance, the point looked at (y).
const KEYS: [[f32; 5]; 8] = [
    [0.0, -38.0, 19.0, 13.5, 0.2],
    [2.6, -31.0, 27.0, 11.6, 0.3],
    [6.0, -17.0, 33.0, 10.4, 0.25],
    [9.4, 3.0, 36.0, 10.6, 0.2],
    [11.4, 22.0, 23.0, 12.0, 0.0],
    [13.4, 31.0, 28.0, 11.2, 0.0],
    [16.4, 0.0, 87.0, 13.7, 0.40],
    [19.0, 0.0, 87.5, 13.25, 0.40],
];

fn camera(t: f32) -> Cam {
    let i = (0..KEYS.len() - 1).rfind(|&i| t >= KEYS[i][0]).unwrap_or(0);
    let k = |i: isize| KEYS[i.clamp(0, KEYS.len() as isize - 1) as usize];
    let (p0, p1, p2, p3) = (k(i as isize - 1), k(i as isize), k(i as isize + 1), k(i as isize + 2));
    let dt = p2[0] - p1[0];
    let u = clamp01((t - p1[0]) / dt);
    // a Hermite curve through the keys, without overshoot at the turning points
    let v: [f32; 5] = std::array::from_fn(|c| {
        let slope = |a: [f32; 5], b: [f32; 5], d: [f32; 5]| {
            if (b[c] - a[c]) * (d[c] - b[c]) <= 0.0 { 0.0 } else { (d[c] - a[c]) / (d[0] - a[0]) }
        };
        let (m1, m2) = (slope(p0, p1, p2) * dt, slope(p1, p2, p3) * dt);
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * p1[c] + (u3 - 2.0 * u2 + u) * m1 + (-2.0 * u3 + 3.0 * u2) * p2[c] + (u3 - u2) * m2
    });
    let (yaw, pitch) = (v[1].to_radians(), v[2].min(88.0).to_radians());
    let target = [0.0, v[4], 0.0];
    let pos = add(target, mul([yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin()], v[3]));
    let f = norm(sub(target, pos));
    let right = norm(cross([0.0, 0.0, 1.0], f));
    let up = cross(f, right);
    Cam { pos, f, right, up, focal: W as f32 * 1.32 }
}

impl Cam {
    fn project(&self, p: V3) -> Option<[f32; 2]> {
        let d = sub(p, self.pos);
        let z = dot(d, self.f);
        (z > 0.2).then(|| [W as f32 / 2.0 + self.focal * dot(d, self.right) / z, H as f32 / 2.0 - self.focal * dot(d, self.up) / z])
    }

    /// Calls `paint` for every pixel that looks at the rectangle `half` round `centre` on the level plane `centre[2]`,
    /// with the point of the plane it looks at.
    fn plane(&self, centre: V3, half: [f32; 2], out: &mut [[f32; 3]], mut paint: impl FnMut(&mut [f32; 3], f32, f32)) {
        let (mut x0, mut y0, mut x1, mut y1) = (W as f32, H as f32, 0.0f32, 0.0f32);
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let Some(p) = self.project([centre[0] + sx * half[0], centre[1] + sy * half[1], centre[2]]) else { return };
            (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
        }
        let (x0, y0) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
        let (x1, y1) = ((x1.ceil().max(0.0) as usize).min(W), (y1.ceil().max(0.0) as usize).min(H));
        for y in y0..y1 {
            let row = add(mul(self.f, self.focal), mul(self.up, H as f32 / 2.0 - y as f32 - 0.5));
            for x in x0..x1 {
                let dir = add(row, mul(self.right, x as f32 + 0.5 - W as f32 / 2.0));
                let t = (centre[2] - self.pos[2]) / dir[2];
                if t <= 0.0 {
                    continue;
                }
                let (px, py) = (self.pos[0] + dir[0] * t, self.pos[1] + dir[1] * t);
                paint(&mut out[y * W + x], px, py);
            }
        }
    }

    /// The level of a picture of `tex` pixels, one unit wide, seen at `p`.
    fn lod(&self, p: V3, tex: f32) -> f32 {
        let d = sub(p, self.pos);
        let steep = (self.pos[2] - p[2]).abs() / dot(d, d).sqrt();
        (tex * dot(d, self.f) / self.focal / steep.max(0.2).sqrt()).log2() - 0.35
    }
}

fn over(dst: &mut [f32; 3], src: [f32; 4], alpha: f32) {
    let a = src[3] * alpha;
    for c in 0..3 {
        dst[c] = src[c] * alpha + dst[c] * (1.0 - a);
    }
}

/// How high above its resting place a piece is that starts falling at `start` and takes `dur`, and how solid it looks.
/// It lands with two small bounces.
fn fall(t: f32, start: f32, dur: f32, from: f32) -> Option<(f32, f32)> {
    if t < start {
        return None;
    }
    let u = (t - start) / dur;
    if u < 1.0 {
        return Some((from * (1.0 - u * u), smooth(u * 3.0)));
    }
    let b = t - start - dur;
    let h = if b < 0.16 { 0.11 * (b / 0.16 * std::f32::consts::PI).sin() } else if b < 0.26 { 0.025 * ((b - 0.16) / 0.10 * std::f32::consts::PI).sin() } else { 0.0 };
    Some((h, 1.0))
}

/// What one icon looks like at a moment.
struct State {
    /// the plate: height of its underside, solidity (None: not there yet)
    plate: Option<(f32, f32)>,
    /// which stage is on the plate, and how far the next one has been taken in
    base: (usize, f32),
    /// the layers in the air: which, height above the plate, solidity
    air: Vec<(usize, f32, f32)>,
}

const EXPLODE: f32 = 10.0;
const CLOSE: f32 = 13.2;

fn state(icon: &Icon, i: usize, t: f32) -> State {
    let (col, row) = ((i % COLS) as f32, (i / COLS) as f32);
    let jitter = ((i * 7 + 3) % 11) as f32 / 11.0;
    let plate = fall(t, 0.9 + (col + row) * 0.13 + jitter * 0.1, 0.72, 6.0);
    let n = icon.layers.len();
    let mut s = State { plate, base: (0, 0.0), air: Vec::new() };
    let landed = |start: f32, dur: f32| smooth((t - start - dur) / 0.22);
    for k in 0..n {
        let start = 3.05 + k as f32 * 1.55 + (col * 0.11 + row * 0.07) + jitter * 0.06;
        let Some((h, a)) = fall(t, start, 0.72, 4.2) else { break };
        let done = landed(start, 0.72);
        if done >= 1.0 {
            s.base = (k + 1, 0.0);
        } else {
            s.base = (k, done);
            s.air.push((k, h, a));
        }
    }
    // the stacks come apart and close again
    let wait = (col * 0.06 + row * 0.05) + jitter * 0.04;
    let up = smooth(span(t, EXPLODE + wait, EXPLODE + wait + 1.0));
    let down = span(t, CLOSE + wait, CLOSE + wait + 0.55);
    if up > 0.0 {
        let k_open = up * (1.0 - down * down);
        let closed = smooth((t - CLOSE - wait - 0.55) / 0.22);
        if closed < 1.0 {
            // the plate shows bare under the lifted layers (taken in over the first moment of the lift, and back at the end)
            let bare = smooth(span(t, EXPLODE + wait, EXPLODE + wait + 0.15)) * (1.0 - closed);
            s.base = (n, -bare);
            s.air = (0..n).map(|k| (k, (k as f32 + 1.0) * 0.38 * k_open + 0.006 * (t * 2.2 + i as f32 + k as f32).sin() * k_open, 1.0 - closed)).collect();
        }
    }
    s
}

/// The sides of a flat piece: its own shape drawn many times under its face, darker the lower.
fn sides(cam: &Cam, tex: &Tex, at: [f32; 2], bottom: f32, thick: f32, alpha: f32, out: &mut [[f32; 3]]) {
    const N: usize = 22;
    for s in 0..N {
        let z = bottom + thick * s as f32 / N as f32;
        let shade = 0.42 + 0.34 * s as f32 / N as f32;
        let lod = cam.lod([at[0], at[1], z], TEX as f32);
        cam.plane([at[0], at[1], z], [0.5, 0.5], out, |px, x, y| {
            let q = tex.sample(lod, x - at[0] + 0.5, y - at[1] + 0.5);
            if q[3] > 0.04 {
                // (the faint and the see-through parts stay faint when the slices add up)
                let a = if q[3] > 0.9 { 1.0 } else { 1.0 - (1.0 - q[3] * 0.6).powf(1.0 / 4.0) };
                over(px, [q[0] / q[3] * shade * a, q[1] / q[3] * shade * a, q[2] / q[3] * shade * a, a], alpha);
            }
        });
    }
}

fn face(cam: &Cam, tex: &Tex, at: [f32; 2], z: f32, alpha: f32, sheen: f32, out: &mut [[f32; 3]]) {
    let lod = cam.lod([at[0], at[1], z], TEX as f32);
    cam.plane([at[0], at[1], z], [0.5, 0.5], out, |px, x, y| {
        let mut q = tex.sample(lod, x - at[0] + 0.5, y - at[1] + 0.5);
        if q[3] <= 0.0 {
            return;
        }
        // a band of light going over the finished icons
        let d = x + y * 0.55 - sheen;
        if d.abs() < 0.6 {
            let k = (1.0 - d.abs() / 0.6).powi(2) * 0.3 * q[3];
            for c in 0..3 {
                q[c] += (q[3] - q[c]).max(0.0) * k;
            }
        }
        over(px, q, alpha);
    });
}

/// The shadow of a piece `gap` above the plane `z`: its shape, moved away from the light and softer the higher it is.
fn shadow(cam: &Cam, tex: &Tex, at: [f32; 2], z: f32, gap: f32, strength: f32, on: Option<([f32; 2], &Tex)>, out: &mut [[f32; 3]]) {
    let centre = [at[0] + gap * 0.22, at[1] + gap * 0.16, z];
    let grow = 1.0 + gap * 0.05;
    // (a smaller copy of the picture is a blurred one)
    let lod = (3.6 + (gap * 2.4).max(0.0)).min(6.0);
    let k = strength / (1.0 + gap * 0.75);
    cam.plane(centre, [0.62 * grow, 0.62 * grow], out, |px, x, y| {
        let mut a = tex.sample(lod, (x - centre[0]) / grow + 0.5, (y - centre[1]) / grow + 0.5)[3] * k;
        if let Some((p, plate)) = on {
            a *= plate.sample(1.0, x - p[0] + 0.5, y - p[1] + 0.5)[3];
        }
        if a > 0.002 {
            for c in px.iter_mut() {
                *c *= 1.0 - a;
            }
        }
    });
}

/// Distance outside a rounded rectangle (negative inside).
fn rounded(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

const SLAB: [f32; 3] = [3.85, 2.45, 0.55];
const SLAB_THICK: f32 = 0.28;

fn slab(cam: &Cam, out: &mut [[f32; 3]]) {
    let [hw, hh, r] = SLAB;
    // its shadow on the floor far under it
    let z = -SLAB_THICK - 0.5;
    cam.plane([0.2, 0.25, z], [hw + 1.0, hh + 1.0], out, |px, x, y| {
        let a = 0.75 * (1.0 - smooth((rounded(x - 0.2, y - 0.25, hw, hh, r) + 0.45) / 1.3));
        for c in px.iter_mut() {
            *c *= 1.0 - a;
        }
    });
    let soft = 0.006;
    const N: usize = 28;
    for s in 0..=N {
        let z = -SLAB_THICK + SLAB_THICK * s as f32 / N as f32;
        let top = s == N;
        cam.plane([0.0, 0.0, z], [hw + 0.02, hh + 0.02], out, |px, x, y| {
            let d = rounded(x, y, hw, hh, r);
            let a = clamp01(0.5 - d / soft);
            if a <= 0.0 || (!top && d < -0.4) {
                return;
            }
            let c = if top {
                let lit = 1.0 - smooth(((x + 2.0).powi(2) * 0.35 + (y + 1.6).powi(2)).sqrt() / 6.0);
                let rim = (1.0 - smooth((-d) / 0.035)) * (0.16 + 0.14 * lit);
                [0.135 + 0.085 * lit + rim, 0.142 + 0.088 * lit + rim, 0.165 + 0.098 * lit + rim]
            } else {
                let k = s as f32 / N as f32;
                let along = 0.7 + 0.3 * clamp01(0.5 - x / (2.0 * hw));
                [(0.055 + 0.07 * k) * along, (0.058 + 0.072 * k) * along, (0.07 + 0.085 * k) * along]
            };
            for i in 0..3 {
                px[i] = c[i] * a + px[i] * (1.0 - a);
            }
        });
    }
}

/// The dark room and the slab: the same for all the moments of one frame.
fn backdrop(cam: &Cam) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; W * H];
    for y in 0..H {
        for x in 0..W {
            let (u, v) = (x as f32 / W as f32 - 0.5, y as f32 / H as f32 - 0.45);
            let glow = (1.0 - (u * u * 1.6 + v * v * 2.6).sqrt()).max(0.0).powi(2);
            out[y * W + x] = [0.030 + 0.085 * glow, 0.033 + 0.090 * glow, 0.048 + 0.135 * glow];
        }
    }
    slab(cam, &mut out);
    out
}

fn scene(icons: &[Icon], cam: &Cam, back: &[[f32; 3]], t: f32) -> Vec<[f32; 3]> {
    let mut out = back.to_vec();
    let states: Vec<State> = icons.iter().enumerate().map(|(i, c)| state(c, i, t)).collect();
    // far icons first
    let mut order: Vec<usize> = (0..icons.len()).collect();
    let depth = |i: usize| dot(sub([icons[i].at[0], icons[i].at[1], 0.0], cam.pos), cam.f);
    order.sort_by(|&a, &b| depth(b).total_cmp(&depth(a)));
    let sheen = -6.0 + 12.0 * span(t, 16.3, 18.1);

    // shadows on the slab
    for &i in &order {
        let (c, s) = (&icons[i], &states[i]);
        if let Some((h, a)) = s.plate {
            shadow(cam, &c.plate, c.at, 0.002, h + PLATE_THICK, 0.62 * a, None, &mut out);
        }
    }
    for &i in &order {
        let (c, s) = (&icons[i], &states[i]);
        let Some((h, a)) = s.plate else { continue };
        let top = h + PLATE_THICK;
        sides(cam, &c.plate, c.at, h, PLATE_THICK, a, &mut out);
        let (stage, next) = s.base;
        if next < 0.0 {
            face(cam, &c.stages[stage], c.at, top, a, sheen, &mut out);
            face(cam, &c.plate, c.at, top + 0.001, -next, sheen, &mut out);
        } else {
            face(cam, &c.stages[stage], c.at, top, a, sheen, &mut out);
            if next > 0.0 {
                face(cam, &c.stages[stage + 1], c.at, top + 0.001, next, sheen, &mut out);
            }
        }
        let gone = if next > 0.0 { 1.0 - next } else { 1.0 };
        for &(k, gap, la) in &s.air {
            shadow(cam, &c.layers[k], c.at, top + 0.002, gap, 0.28 * la * gone, Some((c.at, &c.plate)), &mut out);
        }
    }
    // the layers in the air, the low ones first
    let mut air: Vec<(f32, usize, usize, f32)> = Vec::new();
    for (i, s) in states.iter().enumerate() {
        let taken = s.base.1.max(0.0);
        for &(k, gap, a) in &s.air {
            air.push((gap + k as f32 * 0.001, i, k, a * (1.0 - taken)));
        }
    }
    air.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| depth(b.1).total_cmp(&depth(a.1))));
    for (gap, i, k, a) in air {
        let c = &icons[i];
        let top = states[i].plate.map_or(0.0, |p| p.0) + PLATE_THICK;
        let lift = LAYER_THICK * clamp01(gap * 6.0);
        sides(cam, &c.layers[k], c.at, top + gap, lift, a, &mut out);
        face(cam, &c.layers[k], c.at, top + gap + lift + 0.002, a, sheen, &mut out);
    }
    out
}

/// One frame: a few moments inside the shutter's time added up (motion blur), a soft vignette, dithered to bytes.
fn frame(icons: &[Icon], n: usize) -> Vec<u8> {
    const SUB: usize = 5;
    let mut sum = vec![[0.0f32; 3]; W * H];
    let t = n as f32 / FPS as f32;
    // (nothing falls in the last seconds: one moment is enough)
    let subs = if t > 14.6 { 1 } else { SUB };
    let cam = camera(t);
    let back = backdrop(&cam);
    for s in 0..subs {
        let img = scene(icons, &cam, &back, t + s as f32 / subs as f32 * 0.55 / FPS as f32);
        for (a, b) in sum.iter_mut().zip(img) {
            for c in 0..3 {
                a[c] += b[c] / subs as f32;
            }
        }
    }
    let fade = smooth(t / 0.7) * (1.0 - smooth((t - (LENGTH - 0.45)) / 0.45));
    let mut out = Vec::with_capacity(W * H * 3);
    for (i, p) in sum.iter().enumerate() {
        let (x, y) = (i % W, i / W);
        let (u, v) = (x as f32 / W as f32 - 0.5, y as f32 / H as f32 - 0.5);
        let vig = 1.0 - 0.45 * smooth((u * u + v * v - 0.12) / 0.38);
        let noise = ((x.wrapping_mul(1973) ^ y.wrapping_mul(9277) ^ n.wrapping_mul(26699)).wrapping_mul(0x2545f491) >> 16 & 255) as f32 / 255.0 - 0.5;
        for c in p {
            out.push((c * vig * fade * 255.0 + noise).clamp(0.0, 255.0).round() as u8);
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let docs = icondoc::saved_docs();
    let rows = ICONS.len().div_ceil(COLS);
    let icons: Vec<Icon> = ICONS.iter().enumerate().map(|(i, name)| {
        let at = [((i % COLS) as f32 - (COLS - 1) as f32 / 2.0) * STEP, ((i / COLS) as f32 - (rows - 1) as f32 / 2.0) * STEP];
        load(name, &docs, at)
    }).collect();

    if args.get(1).map(String::as_str) == Some("--still") {
        let n = (args[2].parse::<f32>().unwrap() * FPS as f32) as usize;
        image::RgbImage::from_raw(W as u32, H as u32, frame(&icons, n)).unwrap().save(&args[3]).unwrap();
        return;
    }

    let font = std::process::Command::new("fc-match").args(["-f", "%{file}", "Inter:semibold"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let title = format!("drawtext=fontfile='{font}':text='Memrium Icons':fontcolor=white:fontsize=52:x=(w-text_w)/2:y=h-108:alpha='clip((t-16.4)/0.8\\,0\\,1)*clip((19-t)/0.45\\,0\\,1)'");
    let mut ffmpeg = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{W}x{H}"), "-r", &FPS.to_string(), "-i", "-"])
        .args(["-vf", &format!("{title},scale=out_color_matrix=bt709:out_range=tv,format=yuv420p")])
        .args(["-c:v", "libx264", "-preset", "slow", "-crf", "16", "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart", &args[0]])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ffmpeg.stdin.take().unwrap();
    let total = (LENGTH * FPS as f32) as usize;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).max(1);
    let start = std::time::Instant::now();
    for first in (0..total).step_by(threads) {
        let frames: Vec<Vec<u8>> = std::thread::scope(|s| {
            let jobs: Vec<_> = (first..(first + threads).min(total)).map(|n| {
                let icons = &icons;
                s.spawn(move || frame(icons, n))
            }).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for f in frames {
            pipe.write_all(&f).unwrap();
        }
        if first % (threads * 10) == 0 {
            println!("frame {first}/{total}, {:.0} s", start.elapsed().as_secs_f32());
        }
    }
    drop(pipe);
    assert!(ffmpeg.wait().unwrap().success(), "ffmpeg failed");
    println!("done in {:.0} s", start.elapsed().as_secs_f32());
}
