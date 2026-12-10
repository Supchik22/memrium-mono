//! Wallpapers of long soft curves, in three manners (after the GNOME backgrounds "Curvaturingster", "Curvy" and "Curves"):
//!
//!   tubes  isometric sheets with rounded ends, each a flat colour with a soft turn at the edge, some outlined in dark glass
//!   pills  fine diagonal ridges with two capsules of concentric ridges laid on them, in one colour
//!   wave   a smooth field with a glassy ribbon that curls through it
//!
//!   cargo run -p chebrium --release --example curves_wallpaper -- <out.png> <tubes|pills|wave> [width height] [hue] [seed]
//!   hue: red | pink | orange | wine (the colours of `tubes` stay a family of that hue)

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn hash(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.547;
    s - s.floor()
}

/// The colours of a hue: from the deepest to the lightest.
fn ramp_of(name: &str) -> [[f32; 3]; 5] {
    let c = |r: f32, g: f32, b: f32| [r, g, b];
    match name {
        "pink" => [c(0.10, 0.0, 0.06), c(0.45, 0.04, 0.28), c(0.90, 0.22, 0.58), c(1.0, 0.60, 0.80), c(1.0, 0.92, 0.96)],
        "orange" => [c(0.10, 0.02, 0.0), c(0.45, 0.10, 0.0), c(0.95, 0.38, 0.04), c(1.0, 0.68, 0.30), c(1.0, 0.94, 0.82)],
        "wine" => [c(0.05, 0.0, 0.02), c(0.30, 0.02, 0.10), c(0.62, 0.08, 0.22), c(0.88, 0.40, 0.45), c(1.0, 0.86, 0.86)],
        _ => [c(0.07, 0.0, 0.01), c(0.38, 0.01, 0.05), c(0.84, 0.05, 0.10), c(1.0, 0.36, 0.30), c(1.0, 0.84, 0.78)],
    }
}

fn ramp(r: &[[f32; 3]; 5], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0) * 4.0;
    let i = (t.floor() as usize).min(3);
    mix(r[i], r[i + 1], smooth(0.0, 1.0, t - i as f32))
}

/// Distance from `p` to the segment `a`..`b`.
fn seg(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (pa, ba) = ([p[0] - a[0], p[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
    let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-9)).clamp(0.0, 1.0);
    let d = [pa[0] - ba[0] * h, pa[1] - ba[1] * h];
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

/// A sheet with rounded ends: a thick segment, in unit coordinates (x across 0..aspect, y 0..1).
struct Sheet {
    a: [f32; 2],
    b: [f32; 2],
    r: f32,
    /// 0 deepest .. 1 lightest of the ramp
    tone: f32,
    /// an outline of dark glass round the edge
    outline: bool,
}

fn tubes(p: [f32; 2], sheets: &[Sheet], rp: &[[f32; 3]; 5]) -> [f32; 3] {
    // the sheets lie in order: the first is on top
    let ground = ramp(rp, 0.10);
    let mut shade = 1.0f32;
    // a shadow from each sheet over those below it: seen as a soft darkening beside its edge
    for (i, s) in sheets.iter().enumerate() {
        let d = seg(p, s.a, s.b) - s.r;
        if d < 0.0 {
            // inside this sheet: a soft turn towards the edge (a roll), light from the upper left
            let depth = -d;
            let roll = smooth(0.0, s.r * 0.55, depth);
            let dir = [p[0] - s.a[0], p[1] - s.a[1]];
            let side = (dir[0] * -0.6 + dir[1] * -0.8) * 0.0;
            let _ = side;
            let lit = 0.78 + 0.22 * roll;
            let c = ramp(rp, (s.tone * lit * shade).clamp(0.0, 1.0));
            let mut col = mix(ground, c, 1.0);
            if s.outline {
                // the dark glass edge: a band just inside the border, with a pale hairline
                let band = 1.0 - smooth(0.0, 0.012, depth);
                col = mix(col, [0.07, 0.08, 0.10], band * 0.92);
                let hair = smooth(0.012, 0.016, depth) * (1.0 - smooth(0.016, 0.022, depth));
                col = mix(col, [0.40, 0.42, 0.48], hair * 0.5);
            }
            let _ = i;
            return col;
        }
        // a shadow cast on what is below: the nearer to this sheet, the darker
        let sh = 1.0 - 0.55 * (1.0 - smooth(0.0, 0.07, d));
        shade = shade.min(sh.max(0.45));
    }
    mix([0.0; 3], ground, shade)
}

fn pills(p: [f32; 2], rp: &[[f32; 3]; 5]) -> [f32; 3] {
    // diagonal ridges: the coordinate across them
    let ang = 0.62f32;
    let (s, c) = ang.sin_cos();
    let v = p[0] * s + p[1] * c;
    let period = 0.0185;
    // two capsules: concentric ridges round a segment
    let caps = [([0.12f32, 0.80f32], [0.52f32, 0.38f32], 0.19f32), ([0.50, 0.72], [0.90, 0.30], 0.17)];
    let mut d_in = None;
    for (k, (a, b, r)) in caps.iter().enumerate() {
        let d = seg(p, *a, *b);
        if d < *r {
            d_in = Some((k, d, *r));
        }
    }
    let (frac, plate) = match d_in {
        Some((_, d, r)) => (((r - d) / period * 0.8).rem_euclid(1.0), 1.0),
        None => ((v / period).rem_euclid(1.0), 0.0),
    };
    // a ridge: a rounded top and a narrow dark groove
    let top = smooth(0.0, 0.18, frac) * (1.0 - smooth(0.80, 1.0, frac));
    // the ridge's own slope for the light from upper left: slope sign follows the side of the ridge
    let slope = if frac < 0.5 { 0.5 + 0.5 * (1.0 - frac * 2.0) } else { 0.5 - 0.35 * (frac - 0.5) * 2.0 };
    let big = 0.35 + 0.30 * (p[0] * -0.55 + p[1] * -0.55 + 1.0) * 0.5;
    let t = (top * (0.55 * slope + 0.45) * (0.75 + 0.35 * plate) + big * 0.35) * 0.95;
    ramp(rp, t.clamp(0.0, 1.0).powf(1.15) * 0.82 + 0.06)
}

fn wave(p: [f32; 2], rp: &[[f32; 3]; 5], pts: &[[f32; 2]]) -> [f32; 3] {
    // the field: a calm gradient
    let base = 0.36 + 0.18 * (1.0 - p[1]) + 0.10 * (1.0 - p[0]);
    let mut dmin = 9.0f32;
    let mut at = 0usize;
    for (i, q) in pts.iter().enumerate() {
        let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        if d < dmin {
            dmin = d;
            at = i;
        }
    }
    // the ribbon is thicker in the middle of its run
    let u = at as f32 / (pts.len() - 1) as f32;
    let width = 0.012 + 0.058 * (std::f32::consts::PI * u).sin().max(0.0).powf(0.6);
    let inside = 1.0 - smooth(width * 0.92, width, dmin);
    // the glass: darker inside (it bends the dark below), a bright line along the lower rim and a soft one at the upper
    let rim = smooth(width * 0.70, width * 0.97, dmin) * (1.0 - smooth(width * 0.97, width * 1.02, dmin));
    let shadow = (1.0 - smooth(width, width * 3.2, dmin)) * 0.22;
    let n = [(p[0] - pts[at][0]), (p[1] - pts[at][1])];
    let facing = (n[0] * 0.5 + n[1] * 0.8) / (dmin + 1e-6);
    let mut t = base - shadow;
    t = t * (1.0 - inside) + (base * 0.62 + 0.04 * (1.0 - dmin / width.max(1e-4))) * inside;
    let mut col = ramp(rp, t.clamp(0.0, 1.0));
    col = mix(col, [1.0, 0.96, 0.96], rim * (0.35 + 0.55 * facing.max(0.0)));
    col
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or_else(|| "curves.png".into());
    let mode = a.get(2).cloned().unwrap_or_else(|| "tubes".into());
    let w: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1920);
    let h: u32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(1080);
    let hue = a.get(5).cloned().unwrap_or_else(|| "red".into());
    let seed: f32 = a.get(6).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let rp = ramp_of(&hue);
    let (wf, hf) = (w as f32, h as f32);
    let _aspect = wf / hf;
    // the sheets of `tubes`: long diagonal slabs, laid in order
    let jit = |k: f32| (hash(k + seed) - 0.5) * 0.08;
    let sheets = vec![
        Sheet { a: [0.20 + jit(1.0), 1.10], b: [0.62 + jit(2.0), 0.20], r: 0.24, tone: 0.78, outline: false },
        Sheet { a: [0.55 + jit(3.0), 0.95], b: [1.05, 0.45], r: 0.075, tone: 0.30, outline: true },
        Sheet { a: [0.75 + jit(4.0), 0.55], b: [1.35, 0.05], r: 0.12, tone: 0.60, outline: false },
        Sheet { a: [0.05, 0.30], b: [0.55 + jit(5.0), -0.25], r: 0.10, tone: 0.47, outline: true },
        Sheet { a: [-0.05, 0.65], b: [0.60, 0.05], r: 0.17, tone: 0.92, outline: false },
        Sheet { a: [0.90, 1.2], b: [1.55, 0.55], r: 0.20, tone: 0.40, outline: false },
    ];
    // the ribbon of `wave`: an S through the picture
    let pts: Vec<[f32; 2]> = (0..400)
        .map(|i| {
            let t = i as f32 / 399.0;
            let x = -0.5 + 2.0 * t;
            let y = 0.55 + 0.30 * (t * 5.6 + seed).sin() * (1.0 - 0.3 * t) - 0.25 * (t - 0.5);
            [x, y]
        })
        .collect();
    let mut buf = vec![0u8; (w * h * 3) as usize];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let rows = (h as usize).div_ceil(threads);
    std::thread::scope(|sc| {
        for (ti, chunk) in buf.chunks_mut(rows * w as usize * 3).enumerate() {
            let (rp, sheets, pts, mode) = (&rp, &sheets, &pts, &mode);
            sc.spawn(move || {
                for (ri, row) in chunk.chunks_mut(w as usize * 3).enumerate() {
                    let y = (ti * rows + ri) as f32;
                    for x in 0..w as usize {
                        // unit coordinates: y from 0 to 1, x scaled the same
                        let p = [(x as f32 + 0.5 - (wf - hf) / 2.0) / hf, (y + 0.5) / hf];
                        let col = match mode.as_str() {
                            "pills" => pills(p, rp),
                            "wave" => wave(p, rp, pts),
                            _ => tubes(p, sheets, rp),
                        };
                        let o = x * 3;
                        for i in 0..3 {
                            let v = if col[i].is_finite() { col[i].max(0.0) } else { 0.5 };
                            row[o + i] = (v.powf(1.0 / 2.2).clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    }
                }
            });
        }
    });
    image::save_buffer(&out, &buf, w, h, image::ColorType::Rgb8).expect("save");
    println!("{out}");
}
