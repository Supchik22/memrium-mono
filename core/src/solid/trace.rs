//! The ray tracer, drawing objects in the manner of the desktop's flat icons rather than as photographs: faces in clean
//! colours, lighter towards the light, a soft gloss and a light rim; glass as the flat glass layers are, a frosted window
//! onto the plate and the layers under the object, filled with its own colour. The object casts real soft shadows on that
//! ground, and has the red and blue edge of the desktop's glass.

use super::mesh::{self, add, cross, dot, mul, sub, unit, Mesh, V};
use super::shadow::kernel::noise;
use super::{Material, Solid};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

/// A square picture, premultiplied.
#[derive(Clone, PartialEq)]
pub struct Image {
    pub n: usize,
    pub pixels: Vec<[f32; 4]>,
}

impl Image {
    pub fn new(n: usize) -> Image {
        Image { n, pixels: vec![[0.0; 4]; n * n] }
    }
}

/// What the tracer gives: the object, and how much each pixel of the ground under it is darkened (1 is not at all).
pub struct Shot {
    pub image: Image,
    pub shadow: Vec<[f32; 3]>,
    /// it was given up half done (`stop`): not to be shown nor kept
    pub cut: bool,
}

/// how many times the careful pictures being traced were given up (`stop`)
static STOPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Give up the careful pictures being traced now (a rough one, drawn while an object is turned, is never given up): the
/// editor calls it when the object is taken again, so that it does not wait for a picture that is out of date already.
pub fn stop() {
    STOPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// The count of `stop`s: a picture begun at one count and finished at another was given up.
pub fn stops() -> u64 {
    STOPS.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    /// the pictures this thread traces may be given up by `stop` (the editor's preview); others, as the pictures written
    /// into the icon theme, are always finished
    static STOPPABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Let `stop` give up the pictures this thread traces from now on.
pub fn stoppable(on: bool) {
    STOPPABLE.with(|s| s.set(on));
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    let v = v.max(0.0);
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// sRGB (0 .. 1) to OKLab, and back: the space the drawn faces are coloured in, where lighter and darker keep the hue.
fn oklab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(to_linear);
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

fn from_oklab(c: [f32; 3]) -> [f32; 3] {
    let l = (c[0] + 0.396_337_78 * c[1] + 0.215_803_76 * c[2]).powi(3);
    let m = (c[0] - 0.105_561_346 * c[1] - 0.063_854_17 * c[2]).powi(3);
    let s = (c[0] - 0.089_484_18 * c[1] - 1.291_485_5 * c[2]).powi(3);
    [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s].map(|v| to_srgb(v.clamp(0.0, 1.0)))
}

/// A colour moved in lightness, chroma (times) and hue (degrees), in OKLab.
fn shift(lab: [f32; 3], dl: f32, chroma: f32, hue: f32) -> [f32; 3] {
    let (c, h) = (lab[1].hypot(lab[2]) * chroma, lab[2].atan2(lab[1]) + hue.to_radians());
    [lab[0] + dl, c * h.cos(), c * h.sin()]
}

/// The faces of a drawn object, as the icons paint a box: (lightness, chroma, hue) against the object's colour at the top
/// and at the bottom of the face. The colour is the lit side's, at its top.
const LID: [[f32; 3]; 2] = [[0.093, 0.745, 10.7], [0.012, 0.995, 5.0]];
const LIT: [[f32; 3]; 2] = [[0.0, 1.0, 0.0], [-0.097, 1.088, -2.5]];
const SHADE: [[f32; 3]; 2] = [[-0.108, 1.09, -3.5], [-0.249, 1.099, -8.8]];
/// where on the object (from its top, as a part of its height) the lid's paint runs, and the sides'
/// where the lines along the edges are, by how much the rounding faces the viewer: the lid's front edges, its back edge,
/// the upright edge
static EDGE: [f32; 6] = [0.62, 0.74, 0.62, 0.5, 0.55, 0.7];
const LID_SPAN: [f32; 2] = [0.0, 0.51];
const SIDE_SPAN: [f32; 2] = [0.255, 1.0];

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}


/// The picture behind the object in linear light, sharp and blurred (for the rough materials).
pub struct Ground {
    sharp: Image,
    soft: OnceLock<Image>,
    /// the hue of the whole picture (linear, its lightness taken out): what the room is lit with for clear glass
    hue: OnceLock<[f32; 3]>,
}

impl Ground {
    pub fn new(picture: &Image) -> Ground {
        let pixels = picture.pixels.iter().map(|p| {
            let a = p[3];
            if a <= 1e-5 {
                return [0.0; 4];
            }
            [to_linear(p[0] / a) * a, to_linear(p[1] / a) * a, to_linear(p[2] / a) * a, a]
        }).collect();
        Ground { sharp: Image { n: picture.n, pixels }, soft: OnceLock::new(), hue: OnceLock::new() }
    }

    fn hue(&self) -> [f32; 3] {
        *self.hue.get_or_init(|| {
            let mut sum = [0.0f32; 3];
            for p in &self.sharp.pixels {
                sum = [sum[0] + p[0], sum[1] + p[1], sum[2] + p[2]];
            }
            let lum = (0.2126 * sum[0] + 0.7152 * sum[1] + 0.0722 * sum[2]).max(1e-6);
            sum.map(|v| (v / lum).clamp(0.0, 3.0))
        })
    }

    fn soft(&self) -> &Image {
        self.soft.get_or_init(|| {
            // three box blurs along the rows and the columns: near enough a Gaussian
            let n = self.sharp.n;
            let r = (n / 28).max(1) as isize;
            let mut a = self.sharp.pixels.clone();
            let mut b = a.clone();
            for pass in 0..6 {
                let (step, line) = if pass % 2 == 0 { (1, n) } else { (n, 1) };
                for k in 0..n {
                    let at = |i: isize| a[k * line + i.clamp(0, n as isize - 1) as usize * step];
                    let mut sum = [0.0f32; 4];
                    for i in -r..=r {
                        let p = at(i);
                        sum = std::array::from_fn(|c| sum[c] + p[c]);
                    }
                    for i in 0..n as isize {
                        b[k * line + i as usize * step] = sum.map(|v| v / (2 * r + 1) as f32);
                        let (inn, out) = (at(i + r + 1), at(i - r));
                        sum = std::array::from_fn(|c| sum[c] + inn[c] - out[c]);
                    }
                }
                std::mem::swap(&mut a, &mut b);
            }
            Image { n, pixels: a }
        })
    }
}

/// Where the object is in the picture.
#[derive(Clone, Copy)]
pub struct View {
    /// the pixel under the middle of the object
    pub centre: [f32; 2],
    /// pixels to a unit of the world
    pub unit: f32,
    /// rays along each side of a pixel (1 .. 3); 0 draws a rough picture, one ray for four pixels
    pub samples: u32,
    /// nothing of the ground is taken from outside these pixels (the plate)
    pub plate: [f32; 2],
    /// the shadow may be traced on the dedicated graphics card (when the GPU preset keeps it on)
    pub card: bool,
}

// (far: next to no perspective, the parallel edges of an isometric drawing)
const EYE: f32 = 200.0;
const GROUND: f32 = -1.25;

struct Node {
    lo: V,
    hi: V,
    /// a leaf: the first triangle and how many; else the second child (the first follows the node) and 0
    at: u32,
    count: u32,
}

struct Tree {
    mesh: Mesh,
    nodes: Vec<Node>,
    order: Vec<u32>,
}

struct Hit {
    t: f32,
    tri: usize,
    u: f32,
    v: f32,
}

impl Tree {
    fn new(mesh: Mesh) -> Tree {
        let mut tree = Tree { order: (0..mesh.corners.len() as u32).collect(), nodes: Vec::new(), mesh };
        if !tree.order.is_empty() {
            let centres: Vec<V> = tree.mesh.corners.iter().map(|t| mul(add(add(t[0], t[1]), t[2]), 1.0 / 3.0)).collect();
            let n = tree.order.len();
            tree.split(&centres, 0, n);
            // the triangles put in the order of the leaves, so that a leaf's are read one after another
            let order = std::mem::take(&mut tree.order);
            let m = &mut tree.mesh;
            m.corners = order.iter().map(|&i| m.corners[i as usize]).collect();
            m.normals = order.iter().map(|&i| m.normals[i as usize]).collect();
            if !m.part.is_empty() {
                m.part = order.iter().map(|&i| m.part[i as usize]).collect();
            }
        }
        tree
    }

    /// The box round triangles `from..to` (of `order`).
    fn bounds(&self, from: usize, to: usize) -> (V, V) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &i in &self.order[from..to] {
            for p in self.mesh.corners[i as usize] {
                lo = [0, 1, 2].map(|k| lo[k].min(p[k]));
                hi = [0, 1, 2].map(|k| hi[k].max(p[k]));
            }
        }
        (lo, hi)
    }

    /// Split where the two halves are cheapest to look through (by the area of their boxes, the surface area heuristic,
    /// over 12 bins along the longest side of the middles), or in half when no place is better.
    fn split(&mut self, centres: &[V], from: usize, to: usize) {
        let (lo, hi) = self.bounds(from, to);
        let me = self.nodes.len();
        self.nodes.push(Node { lo, hi, at: from as u32, count: (to - from) as u32 });
        let count = to - from;
        if count <= 4 {
            return;
        }
        let (mut clo, mut chi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &i in &self.order[from..to] {
            let c = centres[i as usize];
            clo = [0, 1, 2].map(|k| clo[k].min(c[k]));
            chi = [0, 1, 2].map(|k| chi[k].max(c[k]));
        }
        let size = sub(chi, clo);
        let axis = (0..3).max_by(|&a, &b| size[a].total_cmp(&size[b])).unwrap_or(0);
        let area = |lo: V, hi: V| {
            let e = sub(hi, lo).map(|v| v.max(0.0));
            e[0] * e[1] + e[1] * e[2] + e[2] * e[0]
        };
        const BINS: usize = 12;
        let mut half = (from + to) / 2;
        if size[axis] > 1e-9 {
            let bin_of = |c: V| (((c[axis] - clo[axis]) / size[axis] * BINS as f32) as usize).min(BINS - 1);
            let mut bins = [([f32::MAX; 3], [f32::MIN; 3], 0usize); BINS];
            for &i in &self.order[from..to] {
                let b = &mut bins[bin_of(centres[i as usize])];
                for p in self.mesh.corners[i as usize] {
                    b.0 = [0, 1, 2].map(|k| b.0[k].min(p[k]));
                    b.1 = [0, 1, 2].map(|k| b.1[k].max(p[k]));
                }
                b.2 += 1;
            }
            // the cost of each place between bins: the boxes and counts left of it and right of it
            let mut left = [(0.0f32, 0usize); BINS];
            let (mut l, mut h, mut c) = ([f32::MAX; 3], [f32::MIN; 3], 0);
            for k in 0..BINS - 1 {
                l = [0, 1, 2].map(|j| l[j].min(bins[k].0[j]));
                h = [0, 1, 2].map(|j| h[j].max(bins[k].1[j]));
                c += bins[k].2;
                left[k] = (if c > 0 { area(l, h) } else { 0.0 }, c);
            }
            let (mut l, mut h, mut c) = ([f32::MAX; 3], [f32::MIN; 3], 0);
            let mut best = (f32::MAX, 0usize);
            for k in (1..BINS).rev() {
                l = [0, 1, 2].map(|j| l[j].min(bins[k].0[j]));
                h = [0, 1, 2].map(|j| h[j].max(bins[k].1[j]));
                c += bins[k].2;
                let (la, lc) = left[k - 1];
                if lc == 0 || c == 0 {
                    continue;
                }
                let cost = la * lc as f32 + area(l, h) * c as f32;
                if cost < best.0 {
                    best = (cost, k);
                }
            }
            if best.0 < f32::MAX {
                let at = best.1;
                let slice = &mut self.order[from..to];
                let mut i = 0;
                for j in 0..slice.len() {
                    if bin_of(centres[slice[j] as usize]) < at {
                        slice.swap(i, j);
                        i += 1;
                    }
                }
                if i > 0 && i < count {
                    half = from + i;
                }
            }
        }
        if half == (from + to) / 2 {
            let mid = |i: u32| centres[i as usize][axis];
            self.order[from..to].select_nth_unstable_by(half - from, |&a, &b| mid(a).total_cmp(&mid(b)));
        }
        self.split(centres, from, half);
        self.nodes[me].at = self.nodes.len() as u32;
        self.nodes[me].count = 0;
        self.split(centres, half, to);
    }

    /// The nearest triangle along the ray closer than `far`. The nearer box of two is looked into first, and a box further
    /// than the nearest hit so far is passed by.
    fn hit(&self, o: V, d: V, far: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = d.map(|v| 1.0 / if v.abs() < 1e-9 { 1e-9 } else { v });
        let enter = |node: &Node, far: f32| -> Option<f32> {
            let (mut t0, mut t1) = (0.0f32, far);
            for k in 0..3 {
                let (a, b) = ((node.lo[k] - o[k]) * inv[k], (node.hi[k] - o[k]) * inv[k]);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b) + 1e-5);
            }
            (t0 <= t1).then_some(t0)
        };
        let mut best: Option<Hit> = None;
        let mut far = far;
        let Some(t) = enter(&self.nodes[0], far) else { return None };
        let mut stack = [(0u32, 0.0f32); 64];
        stack[0] = (0, t);
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let (i, t) = stack[top];
            if t > far {
                continue;
            }
            let node = &self.nodes[i as usize];
            if node.count == 0 {
                let (a, b) = (i + 1, node.at);
                match (enter(&self.nodes[a as usize], far), enter(&self.nodes[b as usize], far)) {
                    (Some(ta), Some(tb)) => {
                        // (the nearer one on top, so it is looked into first)
                        let ((n, tn), (f, tf)) = if ta <= tb { ((a, ta), (b, tb)) } else { ((b, tb), (a, ta)) };
                        stack[top] = (f, tf);
                        stack[top + 1] = (n, tn);
                        top += 2;
                    }
                    (Some(ta), None) => {
                        stack[top] = (a, ta);
                        top += 1;
                    }
                    (None, Some(tb)) => {
                        stack[top] = (b, tb);
                        top += 1;
                    }
                    (None, None) => {}
                }
                continue;
            }
            for tri in node.at as usize..(node.at + node.count) as usize {
                let [a, b, c] = self.mesh.corners[tri];
                let (e1, e2) = (sub(b, a), sub(c, a));
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-10 {
                    continue;
                }
                let s = sub(o, a);
                let u = dot(s, p) / det;
                if !(-1e-5..=1.00001).contains(&u) {
                    continue;
                }
                let q = cross(s, e1);
                let v = dot(d, q) / det;
                if v < -1e-5 || u + v > 1.00001 {
                    continue;
                }
                let t = dot(e2, q) / det;
                if t > 2e-4 && t < far {
                    far = t;
                    best = Some(Hit { t, tri, u, v });
                }
            }
        }
        best
    }

    /// The smoothed normal at a hit, turned to face the ray.
    fn normal(&self, h: &Hit, d: V) -> V {
        let [a, b, c] = self.mesh.normals[h.tri];
        let n = unit(add(add(mul(a, 1.0 - h.u - h.v), mul(b, h.u)), mul(c, h.v)));
        let [p, q, r] = self.mesh.corners[h.tri];
        let flat = unit(cross(sub(q, p), sub(r, p)));
        let flat = if dot(flat, d) > 0.0 { mul(flat, -1.0) } else { flat };
        let n = if dot(n, flat) < 0.0 { mul(n, -1.0) } else { n };
        // (a smoothed normal must not look away from the ray where the surface itself does not)
        if dot(n, d) < -0.02 { n } else { flat }
    }
}


// ------------------------------------------------------------------------------------------------------------ the studio

/// A soft box: a lit rectangle seen from the object, brightest in its middle. `w` and `h` are its half sides as tangents of
/// the angle, `right` and `up` the way they lie; the light is linear.
struct Lamp {
    dir: V,
    right: V,
    up: V,
    w: f32,
    h: f32,
    rgb: [f32; 3],
}

impl Lamp {
    fn new(dir: V, w: f32, h: f32, rgb: [f32; 3]) -> Lamp {
        let dir = unit(dir);
        let refer = if dir[1].abs() > 0.8 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] };
        let right = unit(cross(refer, dir));
        Lamp { dir, right, up: cross(dir, right), w, h, rgb }
    }
}

/// The room the object stands in, as a photographer lights a product: a big soft box at the light, a wide one overhead,
/// two narrow strips behind for the rims, a faint fill from the front; the walls fade from a light ceiling to a dark floor.
struct Studio {
    lamps: Vec<Lamp>,
    /// the light falling on a surface facing each way (latitude and longitude), for the matte materials
    irradiance: Vec<[f32; 3]>,
    /// where the key and top boxes are, for the shadows
    key: V,
    top: V,
}

const IRR_W: usize = 32;
const IRR_H: usize = 16;

impl Studio {
    fn new(light: V) -> Studio {
        let top = unit([0.0, 1.0, 0.35]);
        let lamps = vec![
            // the key: a big box where the light is
            Lamp::new(light, 0.62, 0.42, [3.6, 3.5, 3.3]),
            // a wide one over the object
            Lamp::new(top, 1.0, 0.45, [2.2, 2.25, 2.4]),
            // two tall strips behind it, one each side: the bright lines along its edges
            Lamp::new([-0.95, 0.15, -0.3], 0.07, 1.1, [4.6, 4.8, 5.2]),
            Lamp::new([0.95, 0.05, -0.4], 0.05, 1.0, [3.2, 3.1, 3.0]),
            // a faint fill from the front, low
            Lamp::new([-light[0] * 0.6, -0.3, 1.0], 0.9, 0.5, [0.4, 0.42, 0.45]),
        ];
        let mut s = Studio { lamps, irradiance: Vec::new(), key: light, top };
        // the cosine-weighted light over each half of the sphere, from a spread of directions
        let dirs: Vec<V> = (0..900).map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 900.0;
            let r = (1.0 - y * y).sqrt();
            let a = i as f32 * 2.399_963;
            [r * a.cos(), y, r * a.sin()]
        }).collect();
        let seen: Vec<[f32; 3]> = dirs.iter().map(|d| s.radiance(*d, 0.35)).collect();
        s.irradiance = (0..IRR_W * IRR_H).map(|i| {
            let n = Self::dir_of(i % IRR_W, i / IRR_W);
            let mut sum = [0.0f32; 3];
            for (d, l) in dirs.iter().zip(&seen) {
                let c = dot(*d, n);
                if c > 0.0 {
                    sum = [sum[0] + l[0] * c, sum[1] + l[1] * c, sum[2] + l[2] * c];
                }
            }
            sum.map(|v| v * 2.0 / dirs.len() as f32 * 2.0)
        }).collect();
        s
    }

    fn dir_of(x: usize, y: usize) -> V {
        let (lon, lat) = ((x as f32 + 0.5) / IRR_W as f32 * std::f32::consts::TAU, (y as f32 + 0.5) / IRR_H as f32 * std::f32::consts::PI);
        [lat.sin() * lon.cos(), lat.cos(), lat.sin() * lon.sin()]
    }

    /// What is seen along `d` (in the world). A rough surface sees the boxes larger and dimmer.
    fn radiance(&self, d: V, rough: f32) -> [f32; 3] {
        let y = d[1];
        let (ceiling, horizon, floor) = ([0.62, 0.65, 0.71], [0.33, 0.33, 0.35], [0.07, 0.07, 0.08]);
        let mut c = if y >= 0.0 {
            let t = y.powf(0.6);
            [0, 1, 2].map(|i| horizon[i] + (ceiling[i] - horizon[i]) * t)
        } else {
            let t = (-y).powf(0.45);
            [0, 1, 2].map(|i| horizon[i] + (floor[i] - horizon[i]) * t)
        };
        let soft = 0.03 + rough * rough * 0.9;
        for l in &self.lamps {
            let a = dot(d, l.dir);
            if a <= 0.05 {
                continue;
            }
            let (u, v) = (dot(d, l.right) / a, dot(d, l.up) / a);
            // the distance out of the rectangle, softened at its edge
            let out = (u.abs() - l.w).max(v.abs() - l.h);
            let inside = 1.0 - smooth(-soft, soft, out);
            if inside <= 0.0 {
                continue;
            }
            // brightest in the middle, as a diffuser is
            let middle = 1.0 - 0.45 * ((u / (l.w + soft)).powi(2) + (v / (l.h + soft)).powi(2)).min(1.0);
            let keep = l.w * l.h / ((l.w + soft * 0.8) * (l.h + soft * 0.8));
            let k = inside * middle * keep;
            c = [c[0] + l.rgb[0] * k, c[1] + l.rgb[1] * k, c[2] + l.rgb[2] * k];
        }
        c
    }
}

// --------------------------------------------------------------------------------------------------------------- shading

/// One object of a scene: the main one, or one held in it.
struct Obj<'a> {
    tree: Arc<Tree>,
    solid: &'a Solid,
    /// how far the object reaches on the screen (world x and y): left, right, bottom, top
    ext: [f32; 4],
}

struct Scene<'a> {
    /// the main object first, then what it holds
    objects: Vec<Obj<'a>>,
    /// the main object: its light is the scene's
    solid: &'a Solid,
    ground: &'a Ground,
    studio: &'a Studio,
    view: View,
    /// the rows of the matrix that takes the world to the object
    turn: [V; 3],
}

/// how many surfaces a ray goes through in clear glass before what is left of it is taken from what lies beyond
const BOUNCES: usize = 10;

impl Scene<'_> {
    fn to_object(&self, v: V) -> V {
        [dot(self.turn[0], v), dot(self.turn[1], v), dot(self.turn[2], v)]
    }
    fn to_world(&self, v: V) -> V {
        add(add(mul(self.turn[0], v[0]), mul(self.turn[1], v[1])), mul(self.turn[2], v[2]))
    }

    /// What lies at `o` along `d` (both in the object's space) once the ray is out of the object.
    fn beyond(&self, o: V, d: V, rough: f32) -> [f32; 3] {
        self.beyond_in(o, d, rough, false)
    }

    /// The room as clear glass sees it: lit by the plate it stands on, so a glass on a pink plate shows a pink room
    /// through its sides, not the studio's grey walls (the lamps keep most of their white).
    fn room_for_glass(&self, d_world: V, rough: f32) -> [f32; 3] {
        let r = self.studio.radiance(d_world, rough);
        let hue = self.ground.hue();
        let lum = 0.2126 * r[0] + 0.7152 * r[1] + 0.0722 * r[2];
        // (how much of it is wall: the walls are under 0.7, the lamps far over it)
        let wall = 1.0 - smooth(0.7, 2.0, lum);
        let k = 0.75 * wall + 0.2;
        [0, 1, 2].map(|c| r[c] * (1.0 + (hue[c] - 1.0) * k))
    }

    /// `beyond`; `glass`: the room tinted by the plate, as clear glass sees it
    fn beyond_in(&self, o: V, d: V, rough: f32, glass: bool) -> [f32; 3] {
        let (o, d) = (self.to_world(o), self.to_world(d));
        let room = if glass { self.room_for_glass(d, rough) } else { self.studio.radiance(d, rough) };
        if d[2] > -0.05 {
            return room;
        }
        let t = (GROUND - o[2]) / d[2];
        let (x, y) = (o[0] + d[0] * t, o[1] + d[1] * t);
        // (the same pixel as the eye sees there: a ray that goes straight through lands where it started)
        let k = self.view.unit * EYE / (EYE - GROUND);
        let [lo, hi] = self.view.plate;
        let px = (self.view.centre[0] + x * k).clamp(lo, hi - 1.0);
        let py = (self.view.centre[1] - y * k).clamp(lo, hi - 1.0);
        let img = if rough > 0.02 { self.ground.soft() } else { &self.ground.sharp };
        let mut p = sample(img, px, py);
        if rough > 0.02 && rough < 0.5 {
            let s = sample(&self.ground.sharp, px, py);
            let m = (rough / 0.5).sqrt();
            p = std::array::from_fn(|i| s[i] + (p[i] - s[i]) * m);
        }
        // (grazing rays fade into the room, so that there is no hard line between the two)
        let w = (-d[2] / 0.45).clamp(0.0, 1.0);
        [0, 1, 2].map(|i| room[i] + (p[i] + room[i] * (1.0 - p[3]) - room[i]) * w)
    }

    /// The nearest object along a ray (in the object's space), and where.
    fn hit(&self, o: V, d: V) -> Option<(usize, Hit)> {
        // (each object is looked into only nearer than the nearest hit on the others so far)
        let mut best: Option<(usize, Hit)> = None;
        for (k, ob) in self.objects.iter().enumerate() {
            let far = best.as_ref().map_or(f32::MAX, |b| b.1.t);
            if let Some(h) = ob.tree.hit(o, d, far) {
                best = Some((k, h));
            }
        }
        best
    }

    /// The colour seen along a ray (in the object's space, linear light), if it meets an object.
    fn shade(&self, o: V, d: V, salt: u32) -> Option<[f32; 3]> {
        let (k, h) = self.hit(o, d)?;
        Some(self.surface(k, &h, o, d, salt))
    }

    /// The colour of object `k` where the ray meets it, linear. Drawn as the desktop's flat icons are, not as a photograph:
    /// clean faces in the object's colour, lighter towards the light and deeper away from it, one soft gloss, a light rim
    /// along the edge; the drawn glass is a frosted, tinted window onto the plate; clear glass is traced as glass is.
    fn surface(&self, k: usize, h: &Hit, o: V, d: V, salt: u32) -> [f32; 3] {
        let ob = &self.objects[k];
        if ob.solid.material == Material::Crystal {
            return self.crystal(k, h, o, d, salt);
        }
        let tree = &ob.tree;
        let s = ob.solid;
        let n = tree.normal(h, d);
        let at = add(o, mul(d, h.t));
        let facing = (-dot(n, d)).clamp(0.0, 1.0);
        // the light, the normal and the eye in the world, where "up" and "towards the light" mean what they look like
        let nw = self.to_world(n);
        // (the light of the drawing: from the side and above more than from the front, so that the sides differ)
        let key = { let a = s.light.to_radians(); unit([a.cos(), a.sin() * 0.55 + 0.15, 0.4]) };
        let eye = self.to_world(mul(d, -1.0));
        let half = unit(add(key, eye));
        let col = match tree.mesh.part.get(h.tri) {
            Some(&k) if k > 0 => s.parts.get(k as usize - 1).map_or(s.colour, |p| p.colour),
            _ => s.colour,
        };
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t);
        let white = [1.0; 3];
        // how a face turns to the light, wrapped round so that the side away from it is shaded, not black; faces looking up
        // are a little lighter, as the boxes and records of the icons have their tops lit
        let turn = (dot(nw, key) * 0.5 + 0.5 + nw[1].max(0.0) * 0.22).clamp(0.0, 1.0);
        // and every face deepens towards the bottom, as a drawn one does
        let low = smooth(0.75, -0.75, self.to_world(at)[1]);
        let raw = smooth(0.05, 0.92, turn);
        // (mostly on the shaded side: the lit one stays clean)
        let low = low * (1.0 - raw * 0.75);
        let tone = (raw + 0.15 - 0.45 * low).clamp(0.0, 1.0);
        // a tightly rounded edge catches the light as a bright line, as the edges of the drawn boxes do: how sharply the
        // surface turns across the triangle hit (a narrow bevel turns fast, a ball slowly)
        let crease = {
            let (c, m) = (&tree.mesh.corners[h.tri], &tree.mesh.normals[h.tri]);
            let mut k = 0.0f32;
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let far = sub(c[a], c[b]);
                k = k.max(dot(m[a], m[b]).clamp(-1.0, 1.0).acos() / dot(far, far).sqrt().max(1e-4));
            }
            smooth(5.0, 14.0, k)
        };
        let line = crease * smooth(-0.1, 0.6, dot(nw, unit(add(key, [0.0, 1.2, 0.6]))));
        let edge = smooth(0.45, 0.97, 1.0 - facing);
        // the rim catches the light on the side facing it
        let rim = edge * (0.45 + 0.55 * (nw[0] * key[0] + nw[1] * key[1]).max(0.0) / (key[0].hypot(key[1]) + 1e-3));
        let gloss = |sharp: f32| smooth(1.0 - 0.14 / sharp, 1.0 - 0.02 / sharp, dot(nw, half));
        let srgb = match s.material {
            Material::Plastic => {
                // painted as the icons paint: three faces (the lid, the side in the light, the side away from it), each
                // with its own run of colour from its top to its bottom, blended by the way the surface faces
                let w = self.to_world(at);
                let [l, r, b, t] = ob.ext;
                let down = ((t - w[1]) / (t - b).max(1e-4)).clamp(0.0, 1.0);
                let across = ((w[0] - l) / (r - l).max(1e-4)).clamp(0.0, 1.0);
                let lab = oklab(col);
                let paint = |face: &[[f32; 3]; 2], span: [f32; 2]| {
                    let k = ((down - span[0]) / (span[1] - span[0])).clamp(0.0, 1.0);
                    let d = [0, 1, 2].map(|i| face[0][i] + (face[1][i] - face[0][i]) * k);
                    shift(lab, d[0], d[1], d[2])
                };
                let a2 = s.light.to_radians();
                let side = smooth(-0.45, 0.25, nw[0] * a2.cos() + nw[1] * a2.sin());
                // (the lid's paint runs over the upper half of its rounded edges, as the drawn lid's stroke covers them, and
                // over the rounding behind it)
                let up = smooth(-0.25, 0.0, nw[1]).max(smooth(0.45, 0.2, nw[2]) * smooth(0.0, 0.3, nw[1]));
                let lerp = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
                let mut c = from_oklab(lerp(lerp(paint(&SHADE, SIDE_SPAN), paint(&LIT, SIDE_SPAN), side), paint(&LID, LID_SPAN), up));
                // a gloss over the lid, from its far corner on the side away from the light
                let gx = if a2.cos() >= 0.0 { 0.35 } else { 0.65 };
                let gy = LID_SPAN[1] * 0.25;
                let reach = (((across - gx) / 0.6).powi(2) + ((down - gy) / (LID_SPAN[1] * 0.6)).powi(2)).sqrt();
                // (only on the flat of the lid, and short of its rim by a band, as the drawn gloss stops at the lid's outline)
                let inset = if s.form == super::Form::Cube {
                    let r = s.bevel.clamp(0.0, 1.0) * 0.45 * s.size.iter().fold(f32::MAX, |a, b| a.min(*b)) / 0.62;
                    smooth(0.0, r * 1.2, (s.size[0] - at[0].abs()).min(s.size[2] - at[2].abs()) - r)
                } else {
                    1.0
                };
                c = mix(c, white, 0.55 * (1.0 - reach).max(0.0) * smooth(0.97, 0.995, n[1]) * inset);
                // light along the rounded edges: the lid's front edges brightest, its back edge on the side of the light
                // less, the upright edge towards the viewer a warm line; none at the bottom
                let own_up = n[1];
                let front = smooth(EDGE[0], EDGE[1], nw[2]);
                let back = smooth(EDGE[2], EDGE[3], nw[2]) * smooth(-0.05, 0.2, nw[0] * a2.cos().signum());
                let lid_edge = smooth(0.15, 0.35, own_up) * (0.8 * front + 0.5 * back);
                let upright = (1.0 - smooth(0.12, 0.3, own_up.abs())) * smooth(EDGE[4], EDGE[5], nw[2]);
                c = mix(c, white, crease * lid_edge);
                mix(c, [1.0, 0.894, 0.722], crease * upright * 0.45)
            }
            Material::Metal => {
                // a drawn metal: bands of a bright sky, a dark horizon and a lighter floor in the reflection
                let r = sub(mul(nw, 2.0 * dot(eye, nw)), eye);
                let sky = mix(col, white, 0.55);
                let horizon = col.map(|c| c * 0.32);
                let floor = mix(col.map(|c| c * 0.85), white, 0.1);
                let soft = 0.06 + s.rough * 0.3;
                let up = smooth(0.05 - soft, 0.12 + soft, r[1]);
                let down = smooth(-0.02 + soft, -0.35 - soft, r[1]);
                let mut c = mix(mix(horizon, floor, down), sky, up);
                c = c.map(|v| v * (0.85 + 0.15 * tone));
                c = mix(c, white, gloss(2.5 + (1.0 - s.rough) * 3.0) * 0.8);
                c = mix(c, white, rim * 0.3);
                mix(c, white, line * 0.8)
            }
            Material::Glass | Material::Jelly | Material::Crystal => {
                let jelly = s.material == Material::Jelly;
                // what is behind, a little moved at the curves and frosted, as the flat glass shows it; the colours part a
                // little where it bends
                let frost = if jelly { 0.55 } else { 0.18 } + s.rough * 0.4;
                let bend = (s.ior - 1.0) * 0.9;
                let part = s.dispersion * 0.12;
                let seen = [0usize, 1, 2].map(|c| {
                    let k = bend * (1.0 + part * (1.0 - c as f32));
                    let through = unit(add(d, mul(n, -k * (1.0 - facing * 0.6))));
                    self.beyond(at, through, frost)[c]
                }).map(to_srgb);
                // the glass's own colour: it tints what is seen, and glows a little of itself
                let body = if jelly { 0.55 } else { 0.25 } + s.density * 0.4;
                let tinted = [0, 1, 2].map(|c| seen[c] * (1.0 - body + body * col[c]));
                // filled with its own colour as a flat glass layer is, so that it stays light on a dark plate: frosted milk
                // for clear glass, more of the colour for jelly
                let fill = if jelly { 0.62 } else { 0.34 } + s.density * 0.2;
                let mut c = mix(tinted, mix(col, white, 0.12), fill * (0.75 + 0.25 * tone));
                // lit from above as the flat glass is: a soft white sheen over the upper faces, deeper below
                c = mix(c, white, (smooth(0.55, 1.0, turn) * 0.16).max(0.0));
                c = c.map(|v| v * (0.86 + 0.14 * tone));
                // and a rainbow over its curve, as a hologram has
                let k = (s.dispersion * 0.35).min(0.35);
                if k > 0.0 {
                    let hue = (facing * 1.4 + nw[0] * 0.45 + nw[1] * 0.3 + 4.0).fract();
                    let h = [0.0, 2.0 / 3.0, 1.0 / 3.0].map(|shift: f32| (((hue + shift).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0));
                    c = mix(c, mix(c, h, 0.6), k * (0.4 + 0.6 * edge));
                }
                c = mix(c, white, gloss(1.6) * 0.5);
                c = mix(c, white, line * 0.7);
                mix(c, white, rim * 0.75)
            }
        };
        srgb.map(|v| to_linear(v.clamp(0.0, 1.0)))
    }

    /// Clear glass, traced: at every surface part of the light is mirrored (Schlick's Fresnel, all of it past the critical
    /// angle) and the rest bent through (Snell); inside, the glass takes its colour by the way travelled (Beer). What the
    /// ray meets that is not clear glass is drawn as it is drawn anywhere; what is left at the end is the plate behind.
    /// With dispersion the three colours are traced each with its own index.
    /// A rough clear glass (frosted, ice) tips its surface a little every way at random, a different way for every ray of
    /// a pixel, so that what is seen through it is blurred; a hazy one fills with a cold white inside.
    fn crystal(&self, k: usize, h: &Hit, o: V, d: V, salt: u32) -> [f32; 3] {
        let s = self.objects[k].solid;
        let part = s.dispersion.clamp(0.0, 1.0) * 0.035;
        // (a rough picture, drawn while the object is turned, goes without the rainbow: one ray, not three; and so does a
        // rainbow too faint to be seen, under a tenth)
        if s.dispersion < 0.1 || self.view.samples == 0 {
            return self.crystal_ray(k, h, o, d, s.ior, salt);
        }
        let [r, _, _] = self.crystal_ray(k, h, o, d, s.ior * (1.0 - part), salt);
        let [_, g, _] = self.crystal_ray(k, h, o, d, s.ior, salt);
        let [_, _, b] = self.crystal_ray(k, h, o, d, s.ior * (1.0 + part), salt);
        [r, g, b]
    }

    fn crystal_ray(&self, k0: usize, h0: &Hit, o: V, d: V, ior: f32, salt: u32) -> [f32; 3] {
        let mut acc = [0.0f32; 3];
        let mut thr = [1.0f32; 3];
        let (mut o, mut d) = (o, d);
        let mut cur = Some((k0, Hit { t: h0.t, tri: h0.tri, u: h0.u, v: h0.v }));
        // the clear objects the ray is in now (a ray goes in and out of a closed surface by turns)
        let mut within: Vec<usize> = Vec::new();
        let mut rough = 0.0f32;
        // how much light the haze takes up inside: by the face the ray went in through (a lit top, a shaded side)
        let mut haze_lit = 1.0f32;
        // how many times the ray was mirrored whole inside (in a corner of a cube it goes round three faces and
        // brings back the held thing in many small broken copies, a kaleidoscope: true, and ugly in an icon)
        let mut mirrored = 0u32;
        let bounces = if self.view.samples == 0 { BOUNCES / 2 } else { BOUNCES };
        for bounce in 0..bounces as u32 {
            let Some((k, h)) = cur.take() else {
                let g = self.beyond_in(o, d, rough, true);
                return [0, 1, 2].map(|c| acc[c] + thr[c] * g[c]);
            };
            // what the glass the ray is in took of the light on the way since the last surface (the innermost one: a
            // liquid in a jar), whatever the ray has come to now: the glass's own other side, or a thing held in it
            if let Some(&m) = within.last() {
                let ms = self.objects[m].solid;
                let col = ms.colour.map(to_linear);
                // (by the square: a hint of colour stays nearly clear, a full one is deep even in a thin rod)
                let depth = ms.density.clamp(0.0, 1.0).powi(2) * 30.0;
                thr = [0, 1, 2].map(|c| thr[c] * (-(1.0 - col[c]) * depth * h.t).exp());
                // the haze: on the way, part of what goes on is replaced by the glass's own cold, lit white
                let haze = ms.haze.clamp(0.0, 1.0);
                if haze > 0.0 {
                    let f = 1.0 - (-haze * haze * 14.0 * h.t).exp();
                    let white = [0.80, 0.88, 0.97].map(|v| v * 0.9 * haze_lit);
                    acc = [0, 1, 2].map(|c| acc[c] + thr[c] * f * white[c] * (0.35 + 0.65 * col[c]));
                    thr = thr.map(|v| v * (1.0 - f));
                }
            }
            let ob = &self.objects[k];
            let s = ob.solid;
            if s.material != Material::Crystal {
                let c = self.surface(k, &h, o, d, 0);
                return [0, 1, 2].map(|i| acc[i] + thr[i] * c[i]);
            }
            let at = add(o, mul(d, h.t));
            rough = rough.max(s.rough);
            let mut n0 = ob.tree.normal(&h, d);
            if s.haze > 0.0 {
                // a cloudy glass is ice: its faces are not flat but a little melted, in slow waves, so the lamps run
                // over them in long soft streaks instead of lighting a whole face at once
                let at = add(o, mul(d, h.t));
                let wave = |a: f32, b: f32, c: f32, ph: f32| (at[0] * a + at[1] * b + at[2] * c + ph).sin();
                let bump = [
                    wave(2.1, 4.3, 1.7, 0.4) + 0.6 * wave(5.3, -2.2, 3.9, 2.1),
                    wave(-3.7, 1.9, 4.1, 1.3) + 0.6 * wave(2.8, 5.6, -1.4, 0.2),
                    wave(4.6, -1.3, 2.4, 2.7) + 0.6 * wave(-1.9, 3.2, 5.1, 1.8),
                ];
                let tipped = unit(add(n0, mul(bump, 0.11)));
                if dot(tipped, d) < -0.05 {
                    n0 = tipped;
                }
            }
            let mut n = n0;
            if s.rough > 0.01 {
                let jitter = [noise(salt, bounce, 21) - 0.5, noise(salt, bounce, 22) - 0.5, noise(salt, bounce, 23) - 0.5];
                let tipped = unit(add(n, mul(jitter, s.rough.min(1.0) * 1.2)));
                if dot(tipped, d) < -0.05 {
                    n = tipped;
                }
            }
            let cosi = (-dot(n, d)).clamp(0.0, 1.0);
            let going_in = !within.contains(&k);
            let eta = if going_in { 1.0 / ior.max(1.0) } else { ior.max(1.0) };
            let f0 = ((ior - 1.0) / (ior + 1.0)).powi(2);
            let fresnel = f0 + (1.0 - f0) * (1.0 - cosi).powi(5);
            let mirror = add(d, mul(n, 2.0 * cosi));
            let k2 = 1.0 - eta * eta * (1.0 - cosi * cosi);
            if going_in {
                // the room mirrored on the outside of the glass (the soft boxes as bright windows on it): on the smooth
                // surface, not the tipped one (ice is frosted inside and wet outside), and never weaker than glass's own
                // reflection, however little the glass is made to bend; a cloudy glass, seen as a lit body, more
                let c0 = (-dot(n0, d)).clamp(0.0, 1.0);
                let f0c = f0.max(0.04);
                let coat = ((f0c + (1.0 - f0c) * (1.0 - c0).powi(5)) * (1.0 + 2.5 * s.haze.clamp(0.0, 1.0))).min(1.0);
                let room = self.room_for_glass(self.to_world(add(d, mul(n0, 2.0 * c0))), s.rough * 0.3);
                acc = [0, 1, 2].map(|c| acc[c] + thr[c] * coat * room[c]);
                if s.haze > 0.0 {
                    // a cloudy glass is lit as a drawn face is: lighter where it faces the light and above, deeper away
                    let nw = self.to_world(n);
                    let lit = (dot(nw, self.studio.key) * 0.5 + 0.5 + nw[1].max(0.0) * 0.35).clamp(0.0, 1.3);
                    haze_lit = 0.5 + 0.55 * lit;
                    // and a light rim along its rounded edges
                    let rim = smooth(0.55, 0.98, 1.0 - cosi) * 0.45 * s.haze.min(1.0);
                    acc = [0, 1, 2].map(|c| acc[c] + thr[c] * rim);
                }
            }
            if k2 < 0.0 {
                // all of it mirrored back inside; the second time round it is let out to the room as a plain glint
                d = unit(mirror);
                mirrored += 1;
                if mirrored >= 2 {
                    let g = self.beyond_in(at, d, rough.max(0.2), true);
                    return [0, 1, 2].map(|c| acc[c] + thr[c] * g[c]);
                }
            } else {
                thr = thr.map(|v| v * (1.0 - fresnel));
                d = unit(add(mul(d, eta), mul(n, eta * cosi - k2.sqrt())));
                if going_in {
                    within.push(k);
                } else {
                    within.retain(|&w| w != k);
                }
            }
            o = at;
            cur = self.hit(o, d);
            if thr.iter().all(|v| *v < 0.01) {
                break;
            }
        }
        // (a ray still caught in the glass after all its turns: the plate behind it, as near as can be said)
        let g = self.beyond_in(o, d, rough.max(0.3), true);
        [0, 1, 2].map(|c| acc[c] + thr[c] * g[c])
    }

    /// How much light from the studio reaches the ground under the object, per colour (1 is all of it), on a grid of points
    /// `step` pixels apart over `x0..x1, y0..y1`; each point fills its `step` by `step` square of `out`. The scene goes to
    /// the kernel in `shadow.rs` as flat lists: every object's tree and triangles one after another.
    /// `device`: where to trace it, else as `shadow::device` decides.
    fn shadow(&self, out: &mut [[f32; 3]], (x0, x1, y0, y1): (usize, usize, usize, usize), step: usize, rays: u32, device: Option<&biformis::Device>) {
        use super::shadow::kernel::{light, Node, Object, Setup, Tri};
        use biformis::v3;
        let n = self.ground.sharp.n;
        let v = |p: V| v3(p[0], p[1], p[2]);
        let (mut nodes, mut tris, mut objects) = (Vec::new(), Vec::new(), Vec::new());
        for ob in &self.objects {
            let t = &ob.tree;
            let (first_node, first_tri) = (nodes.len() as u32, tris.len() as u32);
            // light through glass is only a little dimmed, and takes its colour (clear glass less)
            let s = ob.solid;
            let c = s.colour.map(to_linear);
            let pass = match s.material {
                Material::Crystal => c.map(|c| 0.7 + 0.25 * c),
                m if m.clear() => c.map(|c| 0.35 + 0.5 * c),
                _ => [0.0; 3],
            };
            objects.push(Object { root: if t.nodes.is_empty() { u32::MAX } else { first_node }, pass: v(pass) });
            nodes.extend(t.nodes.iter().map(|nd| Node { lo: v(nd.lo), hi: v(nd.hi), at: nd.at + if nd.count == 0 { first_node } else { first_tri }, count: nd.count }));
            tris.extend(t.mesh.corners.iter().map(|c| Tri { a: v(c[0]), b: v(c[1]), c: v(c[2]) }));
        }
        let (gx, gy) = (x0 / step * step, y0 / step * step);
        let (cols, rows) = ((x1 - gx).div_ceil(step), (y1 - gy).div_ceil(step));
        let setup = Setup {
            turn_x: v(self.turn[0]),
            turn_y: v(self.turn[1]),
            turn_z: v(self.turn[2]),
            key: v(self.studio.key),
            top: v(self.studio.top),
            centre_x: self.view.centre[0],
            centre_y: self.view.centre[1],
            unit: self.view.unit,
            k: (EYE - GROUND) / EYE,
            ground: GROUND,
            n: n as u32,
            x0: gx as u32,
            y0: gy as u32,
            cols: cols as u32,
            step: step as u32,
            rays,
            objects: objects.len() as u32,
        };
        let count = (cols * rows) as u32;
        let device = device.unwrap_or_else(|| super::shadow::device(self.view.card, count as u64 * rays as u64 * 3));
        let got = light::run(device, count, &nodes, &tris, &objects, &[setup]);
        for (i, l) in got.into_iter().enumerate() {
            let (x, y) = (gx + (i % cols) * step, gy + (i / cols) * step);
            for dy in 0..step.min(n - y) {
                for dx in 0..step.min(n - x) {
                    out[(y + dy) * n + x + dx] = l;
                }
            }
        }
    }
}

fn sample(img: &Image, x: f32, y: f32) -> [f32; 4] {
    let n = img.n;
    let (x, y) = (x.clamp(0.0, (n - 1) as f32), y.clamp(0.0, (n - 1) as f32));
    let (x0, y0, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
    let at = |dx: usize, dy: usize| img.pixels[(y0 + dy).min(n - 1) * n + (x0 + dx).min(n - 1)];
    let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        top + (c[i] + (d[i] - c[i]) * fx - top) * fy
    })
}

/// The triangles of an object and the tree over them, kept for the objects drawn last (turning and lighting them does not
/// change their shape).
fn tree_of(s: &Solid) -> Arc<Tree> {
    static KEPT: Mutex<Vec<(u64, Arc<Tree>)>> = Mutex::new(Vec::new());
    let mut h = DefaultHasher::new();
    (s.form as u8, s.depth.to_bits(), s.bevel.to_bits(), s.count, s.merge.to_bits(), s.seed).hash(&mut h);
    s.size.map(f32::to_bits).hash(&mut h);
    (s.at.map(f32::to_bits), s.scale.to_bits(), s.spin.map(f32::to_bits)).hash(&mut h);
    for p in &s.parts {
        (p.form as u8, p.size.map(f32::to_bits), p.at.map(f32::to_bits), p.bevel.to_bits()).hash(&mut h);
    }
    for r in &s.rings {
        r.len().hash(&mut h);
        r.iter().for_each(|p| p.map(f32::to_bits).hash(&mut h));
    }
    s.points.iter().for_each(|p| p.map(f32::to_bits).hash(&mut h));
    s.faces.hash(&mut h);
    let key = h.finish();
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, t)) = kept.iter().find(|k| k.0 == key) {
        return t.clone();
    }
    let tree = Arc::new(Tree::new(mesh::build(s)));
    // (enough for a scene: a jar and what is in it)
    if kept.len() >= 32 {
        kept.remove(0);
    }
    kept.push((key, tree.clone()));
    tree
}

fn studio_for(light: f32) -> Arc<Studio> {
    static KEPT: Mutex<Option<(u32, Arc<Studio>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if let Some((k, s)) = kept.as_ref() {
        if *k == light.to_bits() {
            return s.clone();
        }
    }
    let a = light.to_radians();
    let s = Arc::new(Studio::new(unit([a.cos(), a.sin(), 0.9])));
    *kept = Some((light.to_bits(), s.clone()));
    s
}

fn rotation(s: &Solid) -> [V; 3] {
    let (t, p, r) = (s.turn.to_radians(), s.tilt.to_radians(), s.roll.to_radians());
    // the object's axes as the world sees them: rolled about z, then turned about y, then tipped about x
    let spin = |v: V| {
        let v = [v[0] * r.cos() - v[1] * r.sin(), v[0] * r.sin() + v[1] * r.cos(), v[2]];
        let v = [v[0] * t.cos() + v[2] * t.sin(), v[1], -v[0] * t.sin() + v[2] * t.cos()];
        [v[0], v[1] * p.cos() - v[2] * p.sin(), v[1] * p.sin() + v[2] * p.cos()]
    };
    [spin([1.0, 0.0, 0.0]), spin([0.0, 1.0, 0.0]), spin([0.0, 0.0, 1.0])]
}

/// Work through rows `y0..y1` of an `n` wide picture on every thread, `step` rows at a time.
fn each_row<T: Send>(out: &mut [T], n: usize, y0: usize, y1: usize, step: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let rows: Mutex<Vec<(usize, &mut [T])>> = Mutex::new(out.chunks_mut(n * step).enumerate().map(|(i, r)| (i * step, r)).filter(|(y, _)| y + step > y0 && *y < y1).collect());
    let threads = std::thread::available_parallelism().map_or(4, |p| p.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let Some((y, row)) = rows.lock().unwrap().pop() else { break };
                work(y, row);
            });
        }
    });
}

/// The object alone (premultiplied, its alpha the part of each pixel it covers) as it looks in front of `ground`, and the
/// shadow it casts on that ground.
pub fn render(solid: &Solid, ground: &Ground, view: &View) -> Shot {
    let n = ground.sharp.n;
    let studio = studio_for(solid.light);
    let objects = std::iter::once(solid).chain(solid.inside.iter()).map(|s| Obj { tree: tree_of(s), solid: s, ext: [0.0; 4] }).collect();
    let mut scene = Scene { objects, solid, ground, studio: &studio, view: *view, turn: rotation(solid) };
    for k in 0..scene.objects.len() {
        let mut e = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for t in &scene.objects[k].tree.mesh.corners {
            for p in t {
                let w = scene.to_world(*p);
                e = [e[0].min(w[0]), e[1].max(w[0]), e[2].min(w[1]), e[3].max(w[1])];
            }
        }
        scene.objects[k].ext = e;
    }
    // the box the object can reach: its ball, seen with the eye's perspective
    let reach = view.unit * EYE / (EYE - 1.1) * 1.1;
    let span = |c: f32, r: f32| (((c - r).floor().max(0.0)) as usize, ((c + r).ceil().max(0.0) as usize).min(n));
    let ((x0, x1), (y0, y1)) = (span(view.centre[0], reach), span(view.centre[1], reach));
    let mut image = Image::new(n);
    let mut shadow = vec![[1.0f32; 3]; n * n];
    if x0 >= x1 || y0 >= y1 {
        return Shot { image, shadow, cut: false };
    }
    let rough = view.samples == 0;
    let side = view.samples.clamp(1, 3);
    // (a rough picture of clear glass, slow to trace, is worked out on a coarser grid still)
    let glassy = scene.objects.iter().any(|o| o.solid.material == Material::Crystal);
    let step = if !rough { 1 } else if glassy { 4 } else { 2 };
    let eye = [0.0, 0.0, EYE];
    let pixel = |x: usize, y: usize| -> [f32; 4] {
        let mut sum = [0.0f32; 4];
        for sy in 0..side {
            for sx in 0..side {
                let salt = (y * n + x) as u32 * 9 + sy * 3 + sx;
                // a jittered spot in each part of the pixel: smooth edges with no pattern
                let jitter = |k: u32, j: u32| (k as f32 + if rough { 0.5 } else { noise(salt, j, 11) }) / side as f32;
                let (px, py) = if rough { (x as f32 + 1.0, y as f32 + 1.0) } else { (x as f32 + jitter(sx, 1), y as f32 + jitter(sy, 2)) };
                let (wx, wy) = ((px - view.centre[0]) / view.unit, (view.centre[1] - py) / view.unit);
                let d = unit(sub([wx, wy, 0.0], eye));
                if let Some(c) = scene.shade(scene.to_object(eye), scene.to_object(d), salt) {
                    let c = c.map(to_srgb);
                    sum = [sum[0] + c[0].clamp(0.0, 1.0), sum[1] + c[1].clamp(0.0, 1.0), sum[2] + c[2].clamp(0.0, 1.0), sum[3] + 1.0];
                }
            }
        }
        sum.map(|v| v / (side * side) as f32)
    };
    let begun = stops();
    let stoppable = STOPPABLE.with(|s| s.get());
    let given_up = || stoppable && !rough && stops() != begun;
    each_row(&mut image.pixels, n, y0, y1, step, |y, row| {
        if given_up() {
            return;
        }
        for x in (x0 / step * step..x1).step_by(step) {
            let p = pixel(x, y);
            for dy in 0..row.len() / n {
                for dx in 0..step.min(n - x) {
                    row[dy * n + x + dx] = p;
                }
            }
        }
    });
    // the shadow reaches further than the object, down and away from the light
    let far = reach * 1.45;
    let ((sx0, sx1), (sy0, sy1)) = (span(view.centre[0], far), span(view.centre[1], far));
    let rays = if rough { 3 } else if view.samples == 1 { 12 } else { 32 };
    let sstep = if rough && glassy { 8 } else if rough || n >= 256 { 4 } else { 2 };
    if !given_up() {
        scene.shadow(&mut shadow, (sx0, sx1, sy0, sy1), sstep, rays, None);
    }
    // (a few rays a pixel are grainy, and the shadow was worked out on a coarser grid: smoothed)
    let r = (n as f32 / 60.0).ceil().max(sstep as f32 * 1.5) as isize;
    // (a running sum along each line: the same box as adding up the 2r+1 pixels round each one, in a fraction of the time)
    for pass in 0..4 {
        let copy = shadow.clone();
        let rows = pass % 2 == 0;
        let (lines, (a0, a1)) = if rows { ((sy0, sy1), (sx0, sx1)) } else { ((sx0, sx1), (sy0, sy1)) };
        for line in lines.0..lines.1 {
            let at = |j: isize| if rows { line * n + j as usize } else { j as usize * n + line };
            let (mut sum, mut count) = ([0.0f32; 3], 0.0f32);
            let first = a0 as isize;
            for j in (first - r).max(0)..(first + r + 1).min(n as isize) {
                let p = copy[at(j)];
                sum = [sum[0] + p[0], sum[1] + p[1], sum[2] + p[2]];
                count += 1.0;
            }
            for x in a0..a1 {
                shadow[at(x as isize)] = sum.map(|v| v / count);
                let (gone, come) = (x as isize - r, x as isize + r + 1);
                if gone >= 0 {
                    let p = copy[at(gone)];
                    sum = [sum[0] - p[0], sum[1] - p[1], sum[2] - p[2]];
                    count -= 1.0;
                }
                if come < n as isize {
                    let p = copy[at(come)];
                    sum = [sum[0] + p[0], sum[1] + p[1], sum[2] + p[2]];
                    count += 1.0;
                }
            }
        }
    }
    if !rough {
        // (the edge is the glass's: matte and metal things get only a hint of it)
        let edge = if solid.material.clear() { 1.0 } else { 0.35 };
        fringe(&mut image, solid.fringe * edge, (x0, x1, y0, y1));
        // the shadow parts a little, red one way and blue the other, as the glass's shadows do
        let off = ((n as f32 / 110.0) * solid.fringe).round() as isize;
        if off > 0 {
            let copy = shadow.clone();
            for y in sy0..sy1 {
                for x in sx0..sx1 {
                    let at = |dx: isize| copy[((y as isize + dx).clamp(0, n as isize - 1) as usize) * n + (x as isize + dx).clamp(0, n as isize - 1) as usize];
                    shadow[y * n + x] = [at(-off)[0], copy[y * n + x][1], at(off)[2]];
                }
            }
        }
    }
    Shot { image, shadow, cut: given_up() }
}

/// The coloured edge of the desktop's glass along the inside of the object's outline: red to one side, blue to the other,
/// a little light between.
fn fringe(img: &mut Image, amount: f32, (x0, x1, y0, y1): (usize, usize, usize, usize)) {
    if amount <= 0.0 {
        return;
    }
    let n = img.n;
    let alpha: Vec<f32> = img.pixels.iter().map(|p| p[3]).collect();
    // a pixel near the edge is one whose neighbourhood is part empty
    let r = (n as f32 / 70.0).max(1.0) as isize;
    let mut soft = alpha.clone();
    for pass in 0..2 {
        let copy = soft.clone();
        for y in y0..y1 {
            for x in x0..x1 {
                let mut sum = 0.0;
                for k in -r..=r {
                    let (xx, yy) = if pass == 0 { (x as isize + k, y as isize) } else { (x as isize, y as isize + k) };
                    if xx >= 0 && yy >= 0 && (xx as usize) < n && (yy as usize) < n {
                        sum += copy[yy as usize * n + xx as usize];
                    }
                }
                soft[y * n + x] = sum / (2 * r + 1) as f32;
            }
        }
    }
    let band = |x: isize, y: isize| -> f32 {
        if x < 0 || y < 0 || x as usize >= n || y as usize >= n {
            return 0.0;
        }
        let i = y as usize * n + x as usize;
        ((alpha[i] - soft[i]) * 2.6).clamp(0.0, 1.0)
    };
    let off = (n as f32 / 128.0).max(1.0).round() as isize;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * n + x;
            let a = alpha[i];
            if a <= 0.0 {
                continue;
            }
            let (xi, yi) = (x as isize, y as isize);
            let (red, blue, mid) = (band(xi - off, yi - off), band(xi + off, yi + off), band(xi, yi));
            if red + blue + mid <= 0.0 {
                continue;
            }
            let add = [red * 1.0 + blue * 0.16 + mid * 0.3, red * 0.2 + blue * 0.58 + mid * 0.3, red * 0.36 + blue * 1.0 + mid * 0.3];
            let p = &mut img.pixels[i];
            for c in 0..3 {
                p[c] = (p[c] * (1.0 - 0.25 * amount * (red + blue).min(1.0)) + add[c] * amount * 1.1 * a).min(a);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shadow of a tinted glass jar with a ball in it: there, coloured by the glass, and the same on every real card
    /// as on the processor (the one kernel in `shadow.rs`).
    #[test]
    fn the_shadow_is_the_same_on_the_processor_and_every_card() {
        let n = 256;
        let mut img = Image::new(n);
        for p in img.pixels.iter_mut() {
            *p = [0.8, 0.7, 0.6, 1.0];
        }
        let ground = Ground::new(&img);
        let ball = Solid { colour: [0.1, 0.9, 0.2], at: [0.3, 0.0, 0.0], ..Solid::held(super::super::Form::Sphere) };
        let solid = Solid { material: Material::Crystal, colour: [0.9, 0.5, 0.3], inside: vec![ball], ..Solid::of(super::super::Form::Cube) };
        let view = View { centre: [128.0, 128.0], unit: 90.0, samples: 2, plate: [0.0, 256.0], card: false };
        let studio = studio_for(solid.light);
        let objects = std::iter::once(&solid).chain(solid.inside.iter()).map(|s| Obj { tree: tree_of(s), solid: s, ext: [0.0; 4] }).collect();
        let scene = Scene { objects, solid: &solid, ground: &ground, studio: &studio, view, turn: rotation(&solid) };
        let (area, step, rays) = ((20, 236, 30, 250), 2, 12);
        let mut want = vec![[1.0f32; 3]; n * n];
        scene.shadow(&mut want, area, step, rays, Some(&biformis::Device::cpu()));
        let shaded = want.iter().filter(|p| p[0] < 0.95).count();
        assert!(shaded > 2000, "there is a shadow: {shaded}");
        // (the glass lets the light through in its own colour: red more than blue; the ball stops it)
        assert!(want.iter().any(|p| p[0] > p[2] + 0.05 && p[0] < 0.95), "coloured by the glass");
        // (glass lets most of the light through: its shadow is light, a little deeper where the ball is too)
        let darkest = want.iter().map(|p| p[0] + p[1] + p[2]).fold(3.0, f32::min);
        assert!(darkest > 2.0 && darkest < 2.8, "a glass's shadow is light: {darkest}");
        for d in biformis::Device::gpus().into_iter().filter(|d| matches!(d, biformis::Device::Gpu(g) if !g.software())) {
            let mut got = vec![[1.0f32; 3]; n * n];
            scene.shadow(&mut got, area, step, rays, Some(&d));
            let off = want.iter().zip(&got).filter(|(a, b)| (0..3).any(|c| (a[c] - b[c]).abs() > 0.02)).count();
            assert!(off * 1000 < n * n, "{}: {off} pixels differ", d.name());
        }
    }
}
