//! A photo developed (exposure, white balance, contrast) and its histogram counted by the same kernel: a result for each
//! index and a slice of atomics all of them write into. Run: `cargo run --release -p biformis --example histogram`.
//! Env: `MP` (megapixels, 24), `RUNS` (5).

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;

#[biformis::module]
mod photo {
    use biformis::{v3, V3};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    fn light(c: u32) -> f32 {
        let x = c as f32 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    }

    fn sign(x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
    }

    fn developed(p: u32, gain: f32, warm: f32, contrast: f32) -> u32 {
        let c = v3(light(p & 255), light((p >> 8) & 255), light((p >> 16) & 255)) * gain * v3(1.0 + warm, 1.0, 1.0 - warm);
        let s = (v3(sign(c.x), sign(c.y), sign(c.z)) - V3::splat(0.5)) * contrast + V3::splat(0.5);
        let s = s.max(V3::splat(0.0)).min(V3::splat(1.0)) * 255.0 + V3::splat(0.5);
        (s.x as u32) | ((s.y as u32) << 8) | ((s.z as u32) << 16) | (p & 0xff000000)
    }

    /// the picture, and its red, green and blue counted in 3 x 256 bins
    #[kernel]
    pub fn develop(i: u32, px: &[u32], bins: &[AtomicU32], gain: f32, warm: f32, contrast: f32) -> u32 {
        let q = developed(px[i as usize], gain, warm, contrast);
        bins[(q & 255) as usize].fetch_add(1, Relaxed);
        bins[(256 + ((q >> 8) & 255)) as usize].fetch_add(1, Relaxed);
        bins[(512 + ((q >> 16) & 255)) as usize].fetch_add(1, Relaxed);
        q
    }

    /// the picture alone, to see what the counting costs
    #[kernel]
    pub fn only(i: u32, px: &[u32], gain: f32, warm: f32, contrast: f32) -> u32 {
        developed(px[i as usize], gain, warm, contrast)
    }

    /// `develop` with a look at what the counters hold: the processor's threads can no longer count on their own
    #[kernel]
    pub fn crowded(i: u32, px: &[u32], bins: &[AtomicU32], gain: f32, warm: f32, contrast: f32) -> u32 {
        let q = developed(px[i as usize], gain, warm, contrast);
        let _ = bins[(q & 255) as usize].fetch_add(1, Relaxed);
        let _ = bins[(256 + ((q >> 8) & 255)) as usize].fetch_add(1, Relaxed);
        let _ = bins[(512 + ((q >> 16) & 255)) as usize].fetch_add(1, Relaxed);
        q
    }
}

fn main() {
    let env = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (n, runs) = (env("MP", 24) * 1_000_000, env("RUNS", 5));
    // (a smooth picture with some noise: neighbours fall into the same few bins, as in a photo)
    let px: Vec<u32> = (0..n)
        .map(|i| {
            let (x, y) = ((i % 6000) as f32 / 6000.0, (i / 6000) as f32 * 6000.0 / n as f32);
            let noise = (i.wrapping_mul(2654435761) >> 29) as f32;
            let c = |v: f32| (v * 200.0 + 20.0 + noise) as u32;
            c(x * y) | (c(1.0 - x) << 8) | (c(y) << 16) | 0xff000000
        })
        .collect();
    let mut want: Option<Vec<u32>> = None;
    for d in std::iter::once(biformis::Device::cpu()).chain(biformis::Device::gpus()) {
        println!("{}", d.name());
        for (name, k) in [("picture alone", 0), ("picture and histogram", 1), ("the same, one set of counters", 2)] {
            let mut best = f64::MAX;
            for _ in 0..runs {
                let bins: Vec<AtomicU32> = (0..768).map(|_| AtomicU32::new(0)).collect();
                let t = Instant::now();
                let out = match k {
                    0 => photo::only::run(&d, n, &px, 1.4, 0.05, 1.1),
                    1 => photo::develop::run(&d, n, &px, &bins, 1.4, 0.05, 1.1),
                    _ => photo::crowded::run(&d, n, &px, &bins, 1.4, 0.05, 1.1),
                };
                best = best.min(t.elapsed().as_secs_f64() * 1e3);
                if k > 0 {
                    let bins: Vec<u32> = bins.iter().map(|b| b.load(Relaxed)).collect();
                    // the counts are those of the very picture that came back
                    let mut count = vec![0u32; 768];
                    out.iter().for_each(|q| (0..3).for_each(|c| count[c * 256 + (q >> (8 * c) & 255) as usize] += 1));
                    assert_eq!(bins, count);
                }
                if let Some(w) = &want {
                    let off = w.iter().zip(&out).filter(|(a, b)| (0..3).any(|c| (**a >> (8 * c) & 255).abs_diff(**b >> (8 * c) & 255) > 1)).count();
                    assert_eq!(off, 0, "no pixel is off by more than one step of 255");
                } else {
                    want = Some(out);
                }
            }
            // (of the last call: where its time went)
            let parts = if let biformis::Device::Gpu(g) = &d { format!("{:.1?}", *g.last.lock().unwrap()) } else { String::new() };
            println!("  {name:32} {best:7.1} ms  {parts}");
        }
    }
}
