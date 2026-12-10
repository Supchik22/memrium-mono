//! A wallpaper with a rose of folded silk: rings of petals, each lobed and cupped, each ring turned by the golden angle from
//! the one outside it, lit from the upper left with a soft sheen, on a dark ground.
//!
//!   cargo run -p chebrium --release --example rose_wallpaper -- <out.png> [width height] [hue] [seed]
//!   hue: red | pink | white | gold | blue | violet | orange | teal

use std::f32::consts::PI;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.547;
    s - s.floor()
}

fn ramp_of(name: &str) -> [[f32; 3]; 5] {
    let c = |r: f32, g: f32, b: f32| [r, g, b];
    match name {
        "pink" => [c(0.04, 0.0, 0.03), c(0.34, 0.02, 0.22), c(0.92, 0.18, 0.60), c(1.0, 0.55, 0.80), c(1.0, 0.92, 0.96)],
        "white" => [c(0.02, 0.02, 0.03), c(0.30, 0.30, 0.36), c(0.80, 0.80, 0.86), c(0.97, 0.97, 1.0), c(1.0, 1.0, 1.0)],
        "gold" => [c(0.03, 0.02, 0.0), c(0.30, 0.18, 0.0), c(0.88, 0.62, 0.05), c(1.0, 0.86, 0.38), c(1.0, 0.97, 0.85)],
        "blue" => [c(0.0, 0.01, 0.05), c(0.02, 0.06, 0.28), c(0.12, 0.32, 0.85), c(0.55, 0.72, 1.0), c(0.92, 0.96, 1.0)],
        "violet" => [c(0.02, 0.0, 0.05), c(0.14, 0.03, 0.30), c(0.45, 0.22, 0.85), c(0.78, 0.60, 1.0), c(0.97, 0.92, 1.0)],
        "orange" => [c(0.03, 0.01, 0.0), c(0.30, 0.06, 0.0), c(0.95, 0.38, 0.02), c(1.0, 0.70, 0.22), c(1.0, 0.94, 0.78)],
        "teal" => [c(0.0, 0.03, 0.04), c(0.0, 0.16, 0.20), c(0.05, 0.55, 0.60), c(0.40, 0.90, 0.88), c(0.90, 1.0, 0.98)],
        _ => [c(0.015, 0.0, 0.005), c(0.30, 0.0, 0.03), c(0.82, 0.02, 0.07), c(1.0, 0.27, 0.22), c(1.0, 0.78, 0.70)],
    }
}

fn ramp(r: &[[f32; 3]; 5], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0) * 4.0;
    let i = (t.floor() as usize).min(3);
    let f = smooth(0.0, 1.0, t - i as f32);
    let (a, b) = (r[i], r[i + 1]);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

const LAYERS: usize = 11;

/// The reach of petal ring `k` at angle `phi` (1 = the outer edge of the rose): lobed, each lobe a petal.
fn reach(k: usize, phi: f32, seed: f32) -> f32 {
    let kf = k as f32;
    let n = if k < 3 { 5.0 } else if k < 7 { 4.0 } else { 3.0 };
    let a = kf * 2.399 + hash(kf + seed) * 0.6;
    let w = 0.5 + 0.5 * (n * (phi - a)).cos();
    let size = 1.0 - 0.092 * kf;
    size * (0.70 + 0.30 * w.powf(0.55))
}

/// The height of the rose and which ring it is on: the highest ring that covers the point wins.
fn rose(q: [f32; 2], seed: f32) -> (f32, Option<usize>) {
    let rho = (q[0] * q[0] + q[1] * q[1]).sqrt();
    let phi = q[1].atan2(q[0]);
    let mut best = (0.0f32, None);
    for k in 0..LAYERS {
        let rk = reach(k, phi, seed);
        if rho < rk {
            let x = rho / rk;
            // cupped: low at the centre of the ring, curling up to the rim, a lip at the very edge
            let base = 0.075 * k as f32;
            let cup = 0.16 * smooth(0.0, 0.8, x) + 0.10 * smooth(0.8, 1.0, x);
            let z = base + cup * (1.0 - 0.04 * k as f32);
            // the rings lie one over the other, the inner on top, whatever the rim of the outer one does
            best = (z, Some(k));
        }
    }
    best
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or_else(|| "rose.png".into());
    let w: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1920);
    let h: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1080);
    let hue = a.get(4).cloned().unwrap_or_else(|| "red".into());
    let seed: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let rp = ramp_of(&hue);
    let (wf, hf) = (w as f32, h as f32);
    let centre = [wf * (0.5 + 0.12 * (hash(seed) - 0.5)), hf * 0.52];
    let scale = hf.min(wf) * 0.46;
    let light = {
        let v = [-0.55f32, -0.65, 0.52];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    };
    let mut buf = vec![0u8; (w * h * 3) as usize];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let rows = (h as usize).div_ceil(threads);
    std::thread::scope(|sc| {
        for (ti, chunk) in buf.chunks_mut(rows * w as usize * 3).enumerate() {
            let rp = &rp;
            sc.spawn(move || {
                for (ri, row) in chunk.chunks_mut(w as usize * 3).enumerate() {
                    let y = (ti * rows + ri) as f32;
                    for x in 0..w as usize {
                        let p = [x as f32 + 0.5, y + 0.5];
                        let q = |p: [f32; 2]| [(p[0] - centre[0]) / scale, (p[1] - centre[1]) / scale];
                        let (hc, layer) = rose(q(p), seed);
                        // the ground: a dark glow behind the rose
                        let qq = q(p);
                        let rho = (qq[0] * qq[0] + qq[1] * qq[1]).sqrt();
                        let col = match layer {
                            None => {
                                let g = (1.0 - smooth(0.7, 2.2, rho)) * 0.075;
                                let c = ramp(rp, g);
                                [c[0], c[1], c[2]]
                            }
                            Some(k) => {
                                let e = 1.2;
                                let (hx, _) = rose(q([p[0] + e, p[1]]), seed);
                                let (hy, _) = rose(q([p[0], p[1] + e]), seed);
                                let kk = 3.0;
                                let g = |d: f32| (d * kk * scale / e * 0.012).clamp(-0.9, 0.9);
                                let n = [-g(hx - hc), -g(hy - hc), 1.0];
                                let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                                let n = [n[0] / nl, n[1] / nl, n[2] / nl];
                                let diff = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
                                let hv = [light[0], light[1], light[2] + 1.0];
                                let hl = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt();
                                let spec = ((n[0] * hv[0] + n[1] * hv[1] + n[2] * hv[2]) / hl).max(0.0).powf(30.0);
                                // the ring above lays a shadow on this one, just outside its edge
                                let phi = qq[1].atan2(qq[0]);
                                let above = if k + 1 < LAYERS { reach(k + 1, phi, seed) } else { 0.0 };
                                let ao = 0.35 + 0.65 * smooth(0.0, 0.09, rho - above);
                                // darker towards the heart, where the rings pack together
                                let heart = 0.55 + 0.45 * smooth(0.0, 0.35, rho);
                                // each petal is lit along its rim and falls into shade towards the ring's heart
                                let rk = reach(k, phi, seed);
                                let along = smooth(0.30, 1.0, rho / rk);
                                let sheen = 0.40 + 0.85 * along;
                                let t = (diff * 0.60 * sheen + spec * 0.95 * (0.4 + along)) * ao * heart * 1.35;
                                ramp(rp, (t * 1.1 - 0.04).clamp(0.0, 1.0).powf(1.05))
                            }
                        };
                        let o = x * 3;
                        for i in 0..3 {
                            row[o + i] = (col[i].powf(1.0 / 2.2).clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    }
                }
            });
        }
    });
    let _ = PI;
    image::save_buffer(&out, &buf, w, h, image::ColorType::Rgb8).expect("save");
    println!("{out}");
}
