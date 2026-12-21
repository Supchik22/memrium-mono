//! The soft shadow under a 3D object: how much of the studio's light reaches each point of the ground. Light through
//! glass is dimmed and takes its colour; past anything solid none gets through. It is one kernel in plain Rust
//! (Biformis): the processor runs it on all its cores, and the dedicated graphics card runs the same code, translated to
//! WGSL while the crate builds.

use biformis::Device;
use std::sync::OnceLock;

#[biformis::module]
pub mod kernel {
    use biformis::{v3, V3};

    /// deeper than any tree of an icon's object goes (each step down keeps one box for later)
    pub const STACK: usize = 64;

    /// A box of the tree: a leaf holds `count` triangles from `at`; else `count` is 0, the first child is the next node
    /// and `at` is the second. Every index counts from the start of all the scene's nodes and triangles.
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    #[repr(C)]
    pub struct Node {
        pub lo: V3,
        pub hi: V3,
        pub at: u32,
        pub count: u32,
    }

    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    #[repr(C)]
    pub struct Tri {
        pub a: V3,
        pub b: V3,
        pub c: V3,
    }

    /// One object of the scene: the first node of its tree (`u32::MAX` when it has none) and how much light gets
    /// through it, per colour.
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    #[repr(C)]
    pub struct Object {
        pub root: u32,
        pub pass: V3,
    }

    /// The scene and the grid of ground points, the same for every point.
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    #[repr(C)]
    pub struct Setup {
        /// the rows of the matrix that takes the world to the object
        pub turn_x: V3,
        pub turn_y: V3,
        pub turn_z: V3,
        /// where the studio's key box and top box are
        pub key: V3,
        pub top: V3,
        /// the pixel under the middle of the object, pixels to a unit of the world, and how much larger the ground is
        /// than the picture's plane (the eye's perspective)
        pub centre_x: f32,
        pub centre_y: f32,
        pub unit: f32,
        pub k: f32,
        /// the height of the ground in the world
        pub ground: f32,
        /// the picture's side; the first point of the grid, its columns and the pixels between two points
        pub n: u32,
        pub x0: u32,
        pub y0: u32,
        pub cols: u32,
        pub step: u32,
        /// rays toward each of the three lights; how many objects
        pub rays: u32,
        pub objects: u32,
    }

    /// A number in 0 .. 1 that looks random, from a few others.
    pub fn noise(a: u32, b: u32, c: u32) -> f32 {
        let mut h = a.wrapping_mul(0x9E3779B1) ^ b.wrapping_mul(0x85EBCA77) ^ c.wrapping_mul(0xC2B2AE3D);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A2D39);
        h ^= h >> 15;
        (h >> 8) as f32 / (1u32 << 24) as f32
    }

    fn unit(a: V3) -> V3 {
        a * (1.0 / a.dot(a).sqrt().max(1e-12))
    }

    fn to_object(s: Setup, v: V3) -> V3 {
        v3(s.turn_x.dot(v), s.turn_y.dot(v), s.turn_z.dot(v))
    }

    /// `1 / v`, with a direction along an axis kept a (huge) number
    fn inverse(v: f32) -> f32 {
        1.0 / if v.abs() < 1e-9 { 1e-9 } else { v }
    }

    /// Where the ray enters the box, if it does nearer than `far` (else infinity).
    fn enter(n: Node, o: V3, inv: V3, far: f32) -> f32 {
        let a = (n.lo - o) * inv;
        let b = (n.hi - o) * inv;
        let near = a.min(b);
        let leave = a.max(b);
        let t0 = 0.0f32.max(near.x).max(near.y).max(near.z);
        let t1 = far.min(leave.x + 1e-5).min(leave.y + 1e-5).min(leave.z + 1e-5);
        if t0 <= t1 {
            t0
        } else {
            f32::INFINITY
        }
    }

    /// Whether one object's tree has a triangle along the ray nearer than `far`; `far` becomes the nearest one's
    /// distance. The nearer box of two is looked into first, and a box further than the nearest hit so far is passed by.
    fn walk(nodes: &[Node], tris: &[Tri], root: u32, o: V3, d: V3, inv: V3, far: &mut f32) -> bool {
        let t = enter(nodes[root as usize], o, inv, *far);
        if t == f32::INFINITY {
            return false;
        }
        let mut at = [0u32; STACK];
        let mut near = [0.0f32; STACK];
        at[0] = root;
        near[0] = t;
        let mut top: u32 = 1;
        let mut found = false;
        while top > 0 {
            top -= 1;
            let i = at[top as usize];
            if near[top as usize] > *far {
                continue;
            }
            let node = nodes[i as usize];
            if node.count == 0 {
                let (a, b) = (i + 1, node.at);
                let ta = enter(nodes[a as usize], o, inv, *far);
                let tb = enter(nodes[b as usize], o, inv, *far);
                let (ha, hb) = (ta != f32::INFINITY, tb != f32::INFINITY);
                if ha && hb {
                    // (the nearer one on top, so it is looked into first)
                    if ta <= tb {
                        at[top as usize] = b;
                        near[top as usize] = tb;
                        at[(top + 1) as usize] = a;
                        near[(top + 1) as usize] = ta;
                    } else {
                        at[top as usize] = a;
                        near[top as usize] = ta;
                        at[(top + 1) as usize] = b;
                        near[(top + 1) as usize] = tb;
                    }
                    top += 2;
                } else if ha {
                    at[top as usize] = a;
                    near[top as usize] = ta;
                    top += 1;
                } else if hb {
                    at[top as usize] = b;
                    near[top as usize] = tb;
                    top += 1;
                }
                continue;
            }
            for k in node.at..node.at + node.count {
                let tri = tris[k as usize];
                let e1 = tri.b - tri.a;
                let e2 = tri.c - tri.a;
                let p = d.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-10 {
                    continue;
                }
                let s = o - tri.a;
                let u = s.dot(p) / det;
                if !(u >= -1e-5 && u <= 1.00001) {
                    continue;
                }
                let q = s.cross(e1);
                let v = d.dot(q) / det;
                if v < -1e-5 || u + v > 1.00001 {
                    continue;
                }
                let t = e2.dot(q) / det;
                if t > 2e-4 && t < *far {
                    *far = t;
                    found = true;
                }
            }
        }
        found
    }

    /// The nearest object along a ray (in the object's space), or `u32::MAX`. Each object is looked into only nearer than
    /// the nearest hit on the others so far.
    fn nearest(nodes: &[Node], tris: &[Tri], objects: &[Object], count: u32, o: V3, d: V3) -> u32 {
        let inv = v3(inverse(d.x), inverse(d.y), inverse(d.z));
        let mut far = f32::MAX;
        let mut best = u32::MAX;
        for k in 0..count {
            let root = objects[k as usize].root;
            if root != u32::MAX && walk(nodes, tris, root, o, d, inv, &mut far) {
                best = k;
            }
        }
        best
    }

    /// How much light from the studio reaches ground point `i` of the grid, per colour (1 is all of it): rays toward the
    /// two big boxes and the open sky over the plate (what makes a contact shadow).
    #[kernel]
    pub fn light(i: u32, nodes: &[Node], tris: &[Tri], objects: &[Object], setup: &[Setup]) -> [f32; 3] {
        let s = setup[0];
        let x = s.x0 + (i % s.cols) * s.step;
        let y = s.y0 + (i / s.cols) * s.step;
        let g = v3((x as f32 + 0.5 - s.centre_x) / s.unit * s.k, (s.centre_y - y as f32 - 0.5) / s.unit * s.k, s.ground);
        let salt = y * s.n + x;
        let o = to_object(s, g);
        let mut through = V3::splat(0.0);
        let mut weight: f32 = 0.0;
        for j in 0..3u32 {
            let dir = if j == 0 { s.key } else if j == 1 { s.top } else { v3(0.0, 0.0, 1.0) };
            let spread = if j == 0 { 0.38 } else if j == 1 { 0.5 } else { 0.9 };
            let w = if j == 0 { 0.4 } else { 0.3 };
            let side = unit(dir.cross(if dir.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) }));
            let up = side.cross(dir);
            for ray in 0..s.rays {
                // (an even spread of rays, turned by another angle at every point: no steps, and the grain is blurred away)
                let r = ((ray as f32 + noise(salt, 3, 5)) / s.rays as f32).sqrt() * spread;
                let a = ray as f32 * 2.399_963 + noise(salt, 0, 9) * std::f32::consts::TAU;
                let d = unit(dir + (side * (r * a.cos()) + up * (r * a.sin())));
                let k = nearest(nodes, tris, objects, s.objects, o, to_object(s, d));
                let got = if k == u32::MAX { V3::splat(1.0) } else { objects[k as usize].pass };
                through += got * w;
                weight += w;
            }
        }
        let t = through / weight;
        [t.x, t.y, t.z]
    }
}

/// Fewer rays than this in a shadow are quicker on the processor than the trip to the card and back.
const CARD_FROM: u64 = 150_000;

/// Where a shadow of `rays` rays in all is traced: the dedicated card when `card` allows it, the preset keeps the card on
/// now and the work is worth the trip (the same rules as the icons drawn on the card), else the processor.
pub fn device(card: bool, rays: u64) -> &'static Device {
    static CPU: OnceLock<Device> = OnceLock::new();
    static CARD: OnceLock<Option<Device>> = OnceLock::new();
    let cpu = || CPU.get_or_init(Device::cpu);
    if !card || rays < CARD_FROM {
        return cpu();
    }
    let got = CARD.get_or_init(|| {
        if std::env::var_os("MEMRIUM_ICONS_CPU").is_some() {
            return None;
        }
        // (`MEMRIUM_ICONS_ANY_GPU=1`: any real card, the integrated one too, to compare it with the processor)
        if std::env::var_os("MEMRIUM_ICONS_ANY_GPU").is_some() {
            return Device::gpus().into_iter().find(|d| matches!(d, Device::Gpu(g) if !g.software()));
        }
        if !crate::gpu::wants_discrete(crate::gpu::load_mode(), None, crate::gpu::on_ac()) {
            return None;
        }
        Device::dedicated()
    });
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| eprintln!("[icons] 3D shadows on {}", got.as_ref().map_or("the processor".to_string(), |d| d.name())));
    got.as_ref().unwrap_or_else(cpu)
}
