//! A real 3D render (a ray marcher on the CPU): tall rounded slabs and hollow stadium tubes standing in a row, seen from a
//! corner above, lit by a soft key light and the sky, with ambient occlusion and soft shadows (after the GNOME background
//! "Curvaturingster").
//!
//!   cargo run -p chebrium --release --example tubes3d_wallpaper -- <out.png> [width height] [palette] [seed]
//!   palette: red | pink | wine | sunset

type V = [f32; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V) -> V {
    mul(a, 1.0 / len(a).max(1e-9))
}
fn mix(a: V, b: V, t: f32) -> V {
    add(mul(a, 1.0 - t), mul(b, t))
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn hash(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.547;
    s - s.floor()
}

#[derive(Clone, Copy)]
enum Shape {
    /// a rounded slab: half sizes, corner radius
    Slab { half: V, r: f32 },
    /// the wall of a stadium (a rounded oblong) as a tube: half length of the straight part, outer radius, wall, half height
    Tube { hl: f32, rad: f32, wall: f32, hh: f32 },
}

#[derive(Clone, Copy)]
struct Obj {
    shape: Shape,
    at: V,
    yaw: f32,
    colour: V,
    /// 0 matte, 1 dark glass
    glass: f32,
}

fn sd(o: &Obj, p: V) -> f32 {
    let q = sub(p, o.at);
    let (s, c) = o.yaw.sin_cos();
    let q = [c * q[0] + s * q[2], q[1], -s * q[0] + c * q[2]];
    match o.shape {
        Shape::Slab { half, r } => {
            let d = [q[0].abs() - half[0] + r, q[1].abs() - half[1] + r, q[2].abs() - half[2] + r];
            let out = len([d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)]);
            out + d[0].max(d[1]).max(d[2]).min(0.0) - r
        }
        Shape::Tube { hl, rad, wall, hh } => {
            let dx = q[0] - q[0].clamp(-hl, hl);
            let ring = (dx * dx + q[2] * q[2]).sqrt() - rad;
            let ring = ring.abs() - wall * 0.5;
            let h = q[1].abs() - hh;
            let d = [ring, h];
            let r = 0.02;
            ((d[0] + r).max(0.0).powi(2) + (d[1] + r).max(0.0).powi(2)).sqrt() + (d[0].max(d[1])).min(0.0) - r
        }
    }
}

struct Scene {
    objs: Vec<Obj>,
}

impl Scene {
    fn map(&self, p: V) -> (f32, usize) {
        // the floor is a very low plane under everything
        let mut best = (p[1] + 0.0, usize::MAX);
        for (i, o) in self.objs.iter().enumerate() {
            let d = sd(o, p);
            if d < best.0 {
                best = (d, i);
            }
        }
        best
    }
    fn dist(&self, p: V) -> f32 {
        self.map(p).0
    }
    fn normal(&self, p: V) -> V {
        let e = 0.0015;
        norm([
            self.dist([p[0] + e, p[1], p[2]]) - self.dist([p[0] - e, p[1], p[2]]),
            self.dist([p[0], p[1] + e, p[2]]) - self.dist([p[0], p[1] - e, p[2]]),
            self.dist([p[0], p[1], p[2] + e]) - self.dist([p[0], p[1], p[2] - e]),
        ])
    }
    fn shadow(&self, p: V, l: V, k: f32) -> f32 {
        let mut res = 1.0f32;
        let mut t = 0.02;
        for _ in 0..48 {
            let h = self.dist(add(p, mul(l, t)));
            res = res.min(k * h / t);
            if res < 0.002 {
                return 0.0;
            }
            t += h.clamp(0.015, 0.4);
            if t > 8.0 {
                break;
            }
        }
        res.clamp(0.0, 1.0)
    }
    fn trace(&self, o: V, dir: V, tmax: f32) -> Option<(V, usize)> {
        let mut t = 0.01;
        for _ in 0..56 {
            let p = add(o, mul(dir, t));
            let (dd, id) = self.map(p);
            if dd < 0.004 * (1.0 + t) {
                return Some((p, id));
            }
            t += dd.max(0.01);
            if t > tmax {
                break;
            }
        }
        None
    }
    fn ao(&self, p: V, n: V) -> f32 {
        let mut occ = 0.0;
        let mut sca = 1.0;
        for i in 0..6 {
            let h = 0.02 + 0.13 * i as f32;
            let d = self.dist(add(p, mul(n, h)));
            occ += (h - d).max(0.0) * sca;
            sca *= 0.8;
        }
        (1.0 - 1.9 * occ).clamp(0.0, 1.0)
    }
}

/// The light of the studio all round: a bright soft box overhead, warm, falling to a dark floor.
fn env(d: V) -> V {
    let t = smooth(-0.2, 0.9, d[1]).powf(1.4);
    mix([0.06, 0.05, 0.07], [1.05, 0.90, 0.92], t)
}

fn basis(n: V) -> (V, V) {
    let a = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let t = norm([n[1] * a[2] - n[2] * a[1], n[2] * a[0] - n[0] * a[2], n[0] * a[1] - n[1] * a[0]]);
    let b = [n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]];
    (t, b)
}

fn palette(name: &str) -> Vec<V> {
    match name {
        "pink" => vec![[0.93, 0.28, 0.55], [0.99, 0.55, 0.72], [0.74, 0.16, 0.45], [0.98, 0.72, 0.80], [0.55, 0.10, 0.34], [0.99, 0.42, 0.48]],
        "wine" => vec![[0.55, 0.07, 0.16], [0.78, 0.18, 0.28], [0.36, 0.04, 0.12], [0.90, 0.40, 0.42], [0.66, 0.12, 0.22], [0.28, 0.03, 0.09]],
        "sunset" => vec![[0.92, 0.22, 0.24], [0.98, 0.50, 0.28], [0.80, 0.15, 0.42], [0.99, 0.68, 0.38], [0.56, 0.08, 0.30], [0.95, 0.36, 0.34]],
        _ => vec![[0.82, 0.12, 0.20], [0.97, 0.40, 0.32], [0.62, 0.07, 0.16], [0.93, 0.28, 0.40], [0.99, 0.58, 0.46], [0.45, 0.05, 0.14]],
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or_else(|| "tubes3d.png".into());
    let w: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1920);
    let h: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1080);
    let pal = palette(a.get(4).map(|s| s.as_str()).unwrap_or("red"));
    let seed: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let j = |k: f32| (hash(k * 3.7 + seed) - 0.5);
    let col = |i: usize| pal[i % pal.len()];
    // rows of long upright sheets with rounded ends, each row a little higher or lower; some rows are a stadium of dark glass
    let mut objs = Vec::new();
    for k in 0..13 {
        let f = k as f32;
        let z = (f - 6.0) * 0.98 + 0.15 * j(f + 7.0);
        let hl = 1.8 + 2.6 * hash(f * 2.3 + seed);
        let x = (hash(f * 5.1 + seed) - 0.5) * 5.5;
        let hh = 0.9 + 2.0 * hash(f * 1.7 + seed + 3.0);
        let t = 0.26 + 0.12 * hash(f + 60.0);
        if k % 3 == 1 {
            let rad = 0.52 + 0.1 * hash(f + 9.0);
            objs.push(Obj { shape: Shape::Tube { hl: hl * 0.8, rad, wall: 0.08, hh: hh * 0.9 }, at: [x, hh * 0.9, z], yaw: 0.0, colour: [0.06, 0.06, 0.08], glass: 1.0 });
            objs.push(Obj { shape: Shape::Slab { half: [hl * 0.8 + rad * 0.7, hh * 0.45, rad * 0.5], r: rad * 0.5 }, at: [x, hh * 0.45, z], yaw: 0.0, colour: col(k + 1), glass: 0.0 });
        } else {
            objs.push(Obj { shape: Shape::Slab { half: [hl, hh, t], r: t * 0.98 }, at: [x, hh, z], yaw: 0.0, colour: col(k), glass: 0.0 });
        }
    }
    let scene = Scene { objs };
    // an isometric camera: looks along `d`, the picture plane has `right` and `up`
    let d = norm([-0.62, -0.62, -0.48]);
    let right = norm([d[2], 0.0, -d[0]]);
    let up = norm([
        right[1] * d[2] - right[2] * d[1],
        right[2] * d[0] - right[0] * d[2],
        right[0] * d[1] - right[1] * d[0],
    ]);
    let up = if up[1] < 0.0 { mul(up, -1.0) } else { up };
    let key = norm([-0.45, 0.85, 0.38]);
    let zoom = 10.5f32;
    let centre = [0.0f32, 0.9, 0.0];
    let (wf, hf) = (w as f32, h as f32);
    let mut buf = vec![0u8; (w * h * 3) as usize];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let rows = (h as usize).div_ceil(threads);
    std::thread::scope(|sc| {
        for (ti, chunk) in buf.chunks_mut(rows * w as usize * 3).enumerate() {
            let scene = &scene;
            sc.spawn(move || {
                for (ri, row) in chunk.chunks_mut(w as usize * 3).enumerate() {
                    let y = (ti * rows + ri) as f32;
                    for xp in 0..w as usize {
                        let u = ((xp as f32 + 0.5) / wf - 0.5) * zoom * (wf / hf);
                        let v = (0.5 - (y + 0.5) / hf) * zoom;
                        let origin = add(add(centre, add(mul(right, u), mul(up, v))), mul(d, -14.0));
                        // march
                        let mut t = 0.0;
                        let mut hit = None;
                        for _ in 0..140 {
                            let p = add(origin, mul(d, t));
                            let (dd, id) = scene.map(p);
                            if dd < 0.0008 {
                                hit = Some((p, id));
                                break;
                            }
                            t += dd.max(0.002);
                            if t > 30.0 {
                                break;
                            }
                        }
                        // the ground: the floor colour with a soft vignette
                        let bg = |u: f32, v: f32| mix([0.07, 0.06, 0.08], [0.15, 0.12, 0.15], smooth(-3.0, 3.0, v * 0.8 - u * 0.2));
                        let c = match hit {
                            None => bg(u, v),
                            Some((p, id)) => {
                                let n = scene.normal(p);
                                let (alb, glass) = if id == usize::MAX { ([0.10, 0.08, 0.10], 0.0) } else { (scene.objs[id].colour, scene.objs[id].glass) };
                                let diff = dot(n, key).max(0.0);
                                let sh = scene.shadow(add(p, mul(n, 0.01)), key, 5.0);
                                let sky = 0.5 + 0.5 * n[1];
                                // one bounce of light: rays over the hemisphere, each bringing the colour of what it lands on
                                let (tx, ty) = basis(n);
                                let rot = hash(xp as f32 * 0.37 + y * 1.93 + seed);
                                let mut gi = [0.0f32; 3];
                                let ns = 20;
                                for k in 0..ns {
                                    let u1 = (k as f32 + 0.5) / ns as f32;
                                    let u2 = (k as f32 * 0.618034 + rot).fract();
                                    let r = u1.sqrt();
                                    let ph = 6.2831853 * u2;
                                    let dir = norm(add(add(mul(tx, r * ph.cos()), mul(ty, r * ph.sin())), mul(n, (1.0 - u1).sqrt())));
                                    let rad = match scene.trace(add(p, mul(n, 0.02)), dir, 7.0) {
                                        None => env(dir),
                                        Some((q, id2)) => {
                                            let n2 = scene.normal(q);
                                            let a2 = if id2 == usize::MAX { [0.10, 0.08, 0.10] } else if scene.objs[id2].glass > 0.5 { [0.05, 0.05, 0.06] } else { scene.objs[id2].colour };
                                            let l2 = dot(n2, key).max(0.0) * 0.8 + 0.25 * (0.5 + 0.5 * n2[1]);
                                            [a2[0] * l2 * 1.1, a2[1] * l2 * 1.1, a2[2] * l2 * 1.1]
                                        }
                                    };
                                    gi = add(gi, rad);
                                }
                                let gi = mul(gi, 1.0 / ns as f32);
                                let _ = sky;
                                let lit = add(mul([1.0, 0.94, 0.88], diff * sh * 1.05), mul(gi, 0.95));
                                let mut c = [alb[0] * lit[0], alb[1] * lit[1], alb[2] * lit[2]];
                                // a soft gradient up the face: lighter at the top, as if light came through
                                if id != usize::MAX && glass < 0.5 {
                                    let top = smooth(0.0, 3.4, p[1]);
                                    c = mix(c, mul(add(alb, [0.35, 0.28, 0.28]), 0.95 * (0.5 + 0.5 * diff)), top * 0.25);
                                }
                                if glass > 0.5 {
                                    // dark glass: nearly black, a pale rim where the surface turns from the eye
                                    let fres = (1.0 - dot(n, mul(d, -1.0)).abs()).powf(3.0);
                                    c = add(mul(c, 0.5), mul([0.55, 0.50, 0.58], fres * 0.9 * sh.max(0.4)));
                                    let spec = dot(n, norm(add(key, mul(d, -1.0)))).max(0.0).powf(60.0);
                                    c = add(c, mul([1.0; 3], spec * 0.6));
                                } else {
                                    // a clear coat: the studio reflected, strongest where the surface turns away
                                    let vd = mul(d, -1.0);
                                    let refl = sub(mul(n, 2.0 * dot(n, vd)), vd);
                                    let fr = 0.04 + 0.96 * (1.0 - dot(n, vd).max(0.0)).powf(5.0);
                                    c = add(c, mul(env(refl), fr * 0.85));
                                    let spec = dot(n, norm(add(key, vd))).max(0.0).powf(90.0);
                                    c = add(c, mul([1.0, 0.95, 0.9], spec * 0.35 * sh));
                                }
                                c
                            }
                        };
                        let o = xp * 3;
                        for i in 0..3 {
                            let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                            let sat = l + (c[i] - l) * 1.35;
                            let v = if sat.is_finite() { sat.max(0.0) } else { 0.0 };
                            // a gentle filmic curve, then sRGB
                            let m = v * (1.0 + v / 4.0) / (1.0 + v);
                            row[o + i] = (m.powf(1.0 / 2.2).clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    }
                }
            });
        }
    });
    image::save_buffer(&out, &buf, w, h, image::ColorType::Rgb8).expect("save");
    println!("{out}");
}
