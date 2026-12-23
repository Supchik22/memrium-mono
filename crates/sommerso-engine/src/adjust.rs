//! The light and the colour of a layer changed as in a darkroom: exposure, contrast, highlights, shadows, white balance and
//! saturation. Only the settings are kept; the photo stays as it was, and they are put on it each time it is drawn.
//!
//! All but the saturation change each of the three colours by itself, and a photo has 256 steps of each: they are worked out
//! once for every step (`tables`), and a pixel only looks its colours up.

use biformis::Device;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicU32;

/// What is done to the light and the colour of a layer. All zero: nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Adjust {
    /// in stops: one more is twice the light
    #[serde(skip_serializing_if = "none")]
    pub exposure: f32,
    /// the others from -1 to 1
    #[serde(skip_serializing_if = "none")]
    pub contrast: f32,
    /// the light parts darker (which brings back what the exposure has made too bright) or lighter
    #[serde(skip_serializing_if = "none")]
    pub highlights: f32,
    /// the dark parts darker or lighter
    #[serde(skip_serializing_if = "none")]
    pub shadows: f32,
    /// from blue to yellow
    #[serde(skip_serializing_if = "none")]
    pub warmth: f32,
    /// from green to magenta
    #[serde(skip_serializing_if = "none")]
    pub tint: f32,
    /// from grey to twice as colourful
    #[serde(skip_serializing_if = "none")]
    pub saturation: f32,
}

fn none(v: &f32) -> bool {
    *v == 0.0
}

/// How many pixels have each of the 256 steps: of red, of green, of blue.
pub type Histogram = [u32; 768];

#[biformis::module]
pub(crate) mod kernel {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// one pixel, its four bytes in a word
    #[kernel]
    pub fn develop(i: u32, px: &[u32], tables: &[f32], saturation: f32) -> u32 {
        let p = px[i as usize];
        let r = tables[(p & 255) as usize];
        let g = tables[(256 + ((p >> 8) & 255)) as usize];
        let b = tables[(512 + ((p >> 16) & 255)) as usize];
        let grey = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let k = 1.0 + saturation;
        let r = ((grey + (r - grey) * k).clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let g = ((grey + (g - grey) * k).clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let b = ((grey + (b - grey) * k).clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        r | (g << 8) | (b << 16) | (p & 0xff000000)
    }

    /// what is wholly clear is not counted
    #[kernel]
    pub fn count(i: u32, px: &[u32], bins: &[AtomicU32]) {
        let p = px[i as usize];
        if (p >> 24) != 0 {
            bins[(p & 255) as usize].fetch_add(1, Relaxed);
            bins[(256 + ((p >> 8) & 255)) as usize].fetch_add(1, Relaxed);
            bins[(512 + ((p >> 16) & 255)) as usize].fetch_add(1, Relaxed);
        }
    }
}

impl Adjust {
    /// Whether it changes nothing.
    pub fn is_none(&self) -> bool {
        *self == Adjust::default()
    }

    /// What `v` (0 to 1, more where the exposure has made it so) becomes by the contrast, the highlights and the shadows.
    fn curve(&self, v: f32) -> f32 {
        let mut v = v;
        if self.contrast > 0.0 {
            // (an S whose ends stay where they are; what is over white stays over it, for the highlights to bring back)
            let s = |v: f32| if v < 1.0 { v * v * (3.0 - 2.0 * v) } else { v };
            v += (s(s(v)) - v) * self.contrast;
        } else {
            v = 0.5 + (v - 0.5) * (1.0 + 0.7 * self.contrast);
        }
        let low = v.clamp(0.0, 1.0);
        v += self.shadows * if self.shadows > 0.0 { 2.0 } else { 0.9 } * low * (1.0 - low).powi(3);
        if self.highlights > 0.0 {
            let high = v.clamp(0.0, 1.0);
            v += self.highlights * 0.9 * (1.0 - high) * high.powi(3);
        } else if v > 0.5 {
            v = 0.5 + (v - 0.5) / (1.0 - 0.8 * self.highlights * (v - 0.5));
        }
        v.clamp(0.0, 1.0)
    }

    /// What each step of red, green and blue becomes, before the saturation.
    pub(crate) fn tables(&self) -> Vec<f32> {
        let light = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let shown = |v: f32| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        // (the white balance makes nothing lighter or darker on the whole)
        let gains = [0.5 * self.warmth, -0.35 * self.tint, -0.5 * self.warmth].map(f32::exp2);
        let all = 0.2126 * gains[0] + 0.7152 * gains[1] + 0.0722 * gains[2];
        gains.iter().flat_map(|g| (0..256).map(move |i| (i, g / all * self.exposure.exp2()))).map(|(i, k)| self.curve(shown(light(i as f32 / 255.0) * k))).collect()
    }

    /// Puts it on a picture.
    pub fn apply(&self, img: &mut RgbaImage) {
        if self.is_none() {
            return;
        }
        // (in place, by the kernel as the processor has it: sending a picture of a window's size to the card and back takes
        // longer than this, see `times`)
        let (tables, row) = (self.tables(), img.width() as usize * 4);
        crate::photo::rows(img.as_mut(), row, |_, row| {
            for p in row.chunks_exact_mut(4) {
                let q = kernel::develop(0, &[u32::from_le_bytes([p[0], p[1], p[2], p[3]])], &tables, self.saturation);
                p.copy_from_slice(&q.to_le_bytes());
            }
        });
    }
}

/// The colours of a picture counted.
pub fn histogram(img: &RgbaImage) -> Histogram {
    let bins: Vec<AtomicU32> = (0..768).map(|_| AtomicU32::new(0)).collect();
    let px: Vec<u32> = bytemuck::pod_collect_to_vec(img.as_raw());
    kernel::count::run(&Device::cpu(), px.len() as u32, &px, &bins);
    let mut out = [0; 768];
    out.iter_mut().zip(bins).for_each(|(o, b)| *o = b.into_inner());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [fn(&mut Adjust) -> &mut f32; 7] = [|a| &mut a.exposure, |a| &mut a.contrast, |a| &mut a.highlights, |a| &mut a.shadows, |a| &mut a.warmth, |a| &mut a.tint, |a| &mut a.saturation];

    fn with(set: &[(usize, f32)]) -> Adjust {
        let mut a = Adjust::default();
        set.iter().for_each(|(k, v)| *ALL[*k](&mut a) = *v);
        a
    }

    fn on(a: Adjust, c: [u8; 3]) -> [u8; 3] {
        let mut img = RgbaImage::from_pixel(1, 1, image::Rgba([c[0], c[1], c[2], 77]));
        a.apply(&mut img);
        let p = img.get_pixel(0, 0).0;
        assert_eq!(p[3], 77, "the alpha stays");
        [p[0], p[1], p[2]]
    }

    #[test]
    fn nothing_set_is_nothing_done() {
        let t = Adjust::default().tables();
        (0..768).for_each(|i| assert_eq!((t[i] * 255.0).round() as usize, i % 256));
    }

    #[test]
    fn a_lighter_step_never_becomes_the_darker_one() {
        for k in 0..6 {
            for v in [-1.0, -0.4, 0.4, 1.0] {
                for more in [None, Some((0, 2.0)), Some((1, 1.0)), Some((1, -1.0)), Some((2, -1.0)), Some((3, 1.0))] {
                    let a = with(&[Some((k, v)), more].into_iter().flatten().collect::<Vec<_>>());
                    for c in a.tables().chunks(256) {
                        assert!(c.windows(2).all(|w| w[1] >= w[0] - 1e-6) && c.iter().all(|v| (0.0..=1.0).contains(v)), "{a:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_setting_does_what_its_name_says() {
        let grey = |a, v: u8| on(a, [v; 3])[1];
        // a stop more is twice the light: 0.2140 of it is 0.4281, which is shown as 175
        assert_eq!(grey(with(&[(0, 1.0)]), 127), 174);
        assert!(grey(with(&[(0, -1.0)]), 127) < 95);
        let more = with(&[(1, 0.6)]);
        assert!(grey(more, 60) < 50 && grey(more, 200) > 210 && grey(more, 0) == 0 && grey(more, 255) == 255);
        let less = with(&[(1, -0.6)]);
        assert!(grey(less, 60) > 70 && grey(less, 200) < 190);
        // the shadows leave the light parts alone, the highlights the dark ones
        let (s, h) = (with(&[(3, 1.0)]), with(&[(2, -1.0)]));
        assert!(grey(s, 50) > 80 && grey(s, 230).abs_diff(230) <= 1 && grey(s, 0) == 0);
        assert!(grey(h, 230) < 210 && grey(h, 60) == 60);
        // what the exposure has made white has its steps again
        let (burnt, back) = (with(&[(0, 1.0)]), with(&[(0, 1.0), (2, -1.0)]));
        assert_eq!((grey(burnt, 200), grey(burnt, 230)), (255, 255));
        assert!(grey(back, 230) > grey(back, 200) + 5);
        let [r, _, b] = on(with(&[(4, 0.5)]), [128; 3]);
        assert!(r > 135 && b < 120);
        let [r, g, b] = on(with(&[(5, 0.5)]), [128; 3]);
        assert!(r > g + 5 && b > g + 5);
        let [r, g, b] = on(with(&[(6, -1.0)]), [200, 100, 50]);
        assert!(r == g && g == b);
        let [r, _, b] = on(with(&[(6, 0.5)]), [180, 128, 90]);
        assert!(r > 190 && b < 80);
    }

    #[test]
    fn every_card_does_what_the_processor_does() {
        let a = with(&[(0, 0.7), (1, 0.3), (2, -0.5), (3, 0.4), (4, 0.2), (5, -0.1), (6, 0.35)]);
        let img = RgbaImage::from_fn(500, 400, |x, y| image::Rgba([(x * 7 + y) as u8, (y * 3) as u8, (x / 2) as u8, if x < 20 { 0 } else { 255 }]));
        let px: Vec<u32> = bytemuck::pod_collect_to_vec(img.as_raw());
        let mut want = img.clone();
        a.apply(&mut want);
        let bins = histogram(&want);
        for k in 0..3 {
            assert_eq!(bins[k * 256..][..256].iter().sum::<u32>(), 480 * 400);
        }
        let want: Vec<u32> = bytemuck::pod_collect_to_vec(want.as_raw());
        for d in std::iter::once(Device::cpu()).chain(Device::gpus()) {
            let got = kernel::develop::run(&d, px.len() as u32, &px, &a.tables(), a.saturation);
            let off = got.iter().zip(&want).flat_map(|(g, w)| (0..4).map(move |k| (g >> (8 * k) & 255).abs_diff(w >> (8 * k) & 255))).max();
            assert!(off <= Some(1), "{}: {off:?}", d.name());
        }
    }

    /// `cargo test --release -p sommerso-engine adjust::tests::times -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn times() {
        let a = with(&[(0, 0.7), (1, 0.3), (2, -0.5), (4, 0.2), (6, 0.35)]);
        for (w, h) in [(1024, 768), (2000, 1500), (8192, 6144)] {
            let mut img = RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x * 7 + y) as u8, (y * 3) as u8, (x / 2) as u8, 255]));
            let best = |f: &mut dyn FnMut()| {
                let t = (0..5).map(|_| {
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed()
                });
                t.min().unwrap().as_secs_f64() * 1e3
            };
            eprintln!("{w} x {h}: in place {:.1} ms, counted {:.1} ms", best(&mut || a.apply(&mut img)), best(&mut || {
                std::hint::black_box(histogram(&img));
            }));
            for d in std::iter::once(Device::cpu()).chain(Device::dedicated()) {
                let t = best(&mut || {
                    let px: Vec<u32> = bytemuck::pod_collect_to_vec(img.as_raw());
                    let out = kernel::develop::run(&d, px.len() as u32, &px, &a.tables(), a.saturation);
                    img.as_mut().copy_from_slice(bytemuck::cast_slice(&out));
                });
                eprintln!("  {}: {t:.1} ms", d.name());
            }
        }
    }
}
