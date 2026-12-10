//! A wallpaper of folded silk ribbons fanning out from one corner (in the manner of the "Air" wallpapers): many fins that
//! radiate from a point below the picture, each one folded into petals that stagger along its length, lit from the upper
//! left with a soft sheen.
//!
//!   cargo run -p chebrium --release --example fan_wallpaper -- <out.png> [width height] [hue: red|blue|teal|violet] [seed]

use std::f32::consts::PI;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.547;
    s - s.floor()
}

struct Look {
    /// colour at the darkest, mid, bright and the highlight
    ramp: [[f32; 3]; 5],
}

fn look(name: &str) -> Look {
    let c = |r: f32, g: f32, b: f32| [r, g, b];
    match name {
        "blue" => Look { ramp: [c(0.0, 0.01, 0.05), c(0.02, 0.06, 0.28), c(0.12, 0.32, 0.85), c(0.55, 0.72, 1.0), c(0.92, 0.96, 1.0)] },
        "teal" => Look { ramp: [c(0.0, 0.03, 0.04), c(0.0, 0.16, 0.20), c(0.05, 0.55, 0.60), c(0.40, 0.90, 0.88), c(0.90, 1.0, 0.98)] },
        "pink" => Look { ramp: [c(0.04, 0.0, 0.03), c(0.34, 0.02, 0.22), c(0.92, 0.18, 0.60), c(1.0, 0.55, 0.80), c(1.0, 0.90, 0.95)] },
        "orange" => Look { ramp: [c(0.03, 0.01, 0.0), c(0.30, 0.06, 0.0), c(0.95, 0.38, 0.02), c(1.0, 0.70, 0.22), c(1.0, 0.94, 0.78)] },
        "green" => Look { ramp: [c(0.0, 0.02, 0.01), c(0.0, 0.20, 0.10), c(0.08, 0.70, 0.35), c(0.50, 0.95, 0.65), c(0.92, 1.0, 0.94)] },
        "gold" => Look { ramp: [c(0.03, 0.02, 0.0), c(0.30, 0.18, 0.0), c(0.88, 0.62, 0.05), c(1.0, 0.86, 0.38), c(1.0, 0.97, 0.85)] },
        "graphite" => Look { ramp: [c(0.0, 0.0, 0.01), c(0.10, 0.10, 0.13), c(0.42, 0.44, 0.52), c(0.78, 0.80, 0.88), c(1.0, 1.0, 1.0)] },
        "violet" => Look { ramp: [c(0.02, 0.0, 0.05), c(0.14, 0.03, 0.30), c(0.45, 0.22, 0.85), c(0.78, 0.60, 1.0), c(0.97, 0.92, 1.0)] },
        _ => Look { ramp: [c(0.015, 0.0, 0.005), c(0.30, 0.0, 0.03), c(0.82, 0.02, 0.07), c(1.0, 0.27, 0.22), c(1.0, 0.78, 0.70)] },
    }
}

fn ramp(l: &Look, t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0) * 4.0;
    let i = (t.floor() as usize).min(3);
    let f = smooth(0.0, 1.0, t - i as f32);
    let (a, b) = (l.ramp[i], l.ramp[i + 1]);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// The height of the silk at a point: the apex is at `apex`; `fins` ribbons share the angle between the two edges.
fn height(p: [f32; 2], apex: [f32; 2], scale: f32, fins: f32, seed: f32) -> f32 {
    let d = [p[0] - apex[0], p[1] - apex[1]];
    let r = (d[0] * d[0] + d[1] * d[1]).sqrt() / scale;
    let th = d[1].atan2(d[0]);
    // the fin the point is on, and where across it
    let u = (th + PI) / (PI * 0.5) * fins;
    let id = u.floor();
    // each fin has its own phase, and its crest wanders along its length: the petals
    let ph = hash(id + seed) * 6.28;
    let wob = 0.16 * (r * (3.0 + 1.5 * hash(id * 1.7 + seed)) + ph).sin();
    let s = (u - id + wob * (0.2 + r)).rem_euclid(1.0);
    // petals: each fin is a run of rounded lobes along its length, a lobe as wide across as the fold is open
    let lobe = (r * (6.5 + 2.5 * hash(id * 3.1 + seed)) + ph).sin();
    let wid = 0.52 + 0.46 * smooth(-0.6, 0.7, lobe);
    // a rounded swell across the lobe (steep at the near side, long and soft at the far one)
    let x = (s / wid).clamp(0.0, 1.0);
    let prof = x.powf(0.55) * (1.0 - x).powf(1.1) * 2.6;
    // the ribbons stand higher the further they are from the apex
    let amp = smooth(0.0, 0.55, r) * (0.7 + 0.3 * (r * 2.0 + ph).sin());
    prof * amp * 0.11
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or_else(|| "fan.png".into());
    let w: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1920);
    let h: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1080);
    let hue = a.get(4).cloned().unwrap_or_else(|| "red".into());
    let seed: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let l = look(&hue);
    let (wf, hf) = (w as f32, h as f32);
    let apex = [wf * 0.97, hf * 1.12];
    let scale = hf.max(wf * 0.6);
    let fins = 18.0 + (seed * 7.0) % 14.0;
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
            let l = &l;
            sc.spawn(move || {
                for (ri, row) in chunk.chunks_mut(w as usize * 3).enumerate() {
                    let y = (ti * rows + ri) as f32;
                    for x in 0..w as usize {
                        let p = [x as f32 + 0.5, y + 0.5];
                        let e = 1.0;
                        let hc = height(p, apex, scale, fins, seed);
                        let hx = height([p[0] + e, p[1]], apex, scale, fins, seed);
                        let hy = height([p[0], p[1] + e], apex, scale, fins, seed);
                        // the normal of the silk
                        let k = 22.0;
                        let n = [-(hx - hc) * k * scale / e * 0.02, -(hy - hc) * k * scale / e * 0.02, 1.0];
                        let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        let n = [n[0] / nl, n[1] / nl, n[2] / nl];
                        let diff = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
                        // a sheen: the half vector with a viewer straight on
                        let hv = [light[0], light[1], light[2] + 1.0];
                        let hl = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt();
                        let spec = ((n[0] * hv[0] + n[1] * hv[1] + n[2] * hv[2]) / hl).max(0.0).powf(36.0);
                        let d = [p[0] - apex[0], p[1] - apex[1]];
                        let r = (d[0] * d[0] + d[1] * d[1]).sqrt() / scale;
                        // darker towards the apex (the fins are in shadow there), lit across the middle
                        let occl = smooth(0.05, 0.9, r) * 0.85 + 0.15;
                        let lit = smooth(0.0, 0.02, hc) * 0.9 + 0.1;
                        let t = (diff * 0.80 + spec * 0.9) * occl * lit * 1.25;
                        let t = (t * 1.15 - 0.05).clamp(0.0, 1.0);
                        let c = ramp(l, t.powf(1.1));
                        let o = x * 3;
                        for i in 0..3 {
                            row[o + i] = (c[i].powf(1.0 / 2.2).clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    }
                }
            });
        }
    });
    image::save_buffer(&out, &buf, w, h, image::ColorType::Rgb8).expect("save");
    println!("{out}");
}
