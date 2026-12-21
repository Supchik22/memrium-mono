//! Every part of the Rust a kernel may use, run on the processor and on every graphics card found, and compared.
//! (With no graphics card, only the processor runs and the tests still check that the kernels build: naga has
//! already accepted their WGSL while this file compiled.)

#[biformis::module]
mod k {
    use biformis::{v3, V3};

    pub const N: usize = 8;
    const SCALE: f32 = 0.5;

    #[derive(Clone, Copy)]
    pub struct Pair {
        pub a: u32,
        pub b: f32,
    }

    fn pair(i: u32) -> Pair {
        if i % 2 == 0 {
            Pair { a: i, b: 1.0 }
        } else {
            Pair { a: i * 3, b: -1.0 }
        }
    }

    fn grow(mut x: u32, times: u32) -> u32 {
        for _k in 0..times {
            x = x * 2 + 1;
        }
        x
    }

    /// shadowing, `let mut`, loops of every kind, `break`, `continue`, a mutable argument, a struct from a function
    #[kernel]
    pub fn ints(i: u32, xs: &[u32], add: u32) -> u32 {
        let x = xs[i as usize];
        let x = x + add;
        let mut s: u32 = 0;
        for j in 0..=3u32 {
            if j == 2 {
                continue;
            }
            s += j;
        }
        let mut w: u32 = 0;
        while w < 5 {
            w += 1;
        }
        let mut n: u32 = 0;
        loop {
            n += 1;
            if n >= 7 {
                break;
            }
        }
        let p = pair(i);
        let bits = !x & 0xff;
        let mut arr = [0u32; N];
        arr[(i % 8) as usize] = 9;
        let shift = (x << 3) >> 1;
        x * 10 + s + w + n + p.a + bits + arr[(i % 8) as usize] + grow(i % 4, 3) + shift + (i.count_ones() ^ 5) + i.wrapping_mul(2654435761)
    }

    /// float maths and the methods whose meaning differs between Rust and WGSL (fract, signum)
    #[kernel]
    pub fn floats(i: u32, xs: &[f32], k: f32) -> f32 {
        let x = xs[i as usize] * k;
        let a = x.fract() + x.signum() + x.abs().sqrt() + x.floor() + x.max(0.25).min(4.0) + x.clamp(-1.0, 1.0);
        let b = if x > 0.0 { x * SCALE } else { -x };
        let v = v3(x, 1.0, 2.0) + V3::splat(0.5) * 2.0;
        let c = v.dot(v3(1.0, 0.0, 1.0)) + v.length() + v.normalize().y + v.cross(v3(0.0, 1.0, 0.0)).x;
        let d = (x as i32) as f32 + (x.to_bits() >> 31) as f32 + f32::from_bits(0x3f800000);
        let e = x.mul_add(2.0, 1.0) + x.abs().powf(1.5) + x.sin() * x.cos() + (x * 0.1).exp() + x.atan2(1.0);
        let t = Pair { b: 2.0, a: 3 };
        a + b + c + d + e + t.b + t.a as f32 + pair(i).b
    }

    /// a fixed-size result per index
    #[kernel]
    pub fn rgba(i: u32, w: u32) -> [f32; 4] {
        let x = (i % w) as f32;
        let y = (i / w) as f32;
        [x / w as f32, y, 0.5, 1.0]
    }
}

use biformis::Device;

fn devices() -> Vec<Device> {
    let mut d = vec![Device::cpu()];
    d.extend(Device::gpus());
    d
}

#[test]
fn integer_kernels_agree_exactly_on_every_device() {
    let xs: Vec<u32> = (0..5000u32).map(|i| i.wrapping_mul(2654435761) >> 7).collect();
    let all = devices();
    let want = k::ints::run(&all[0], xs.len() as u32, &xs, 17);
    assert_eq!(want[3], {
        let x = xs[3] + 17;
        let p = 3 * 3;
        x * 10 + 4 + 5 + 7 + p + (!x & 0xff) + 9 + 31 + ((x << 3) >> 1) + (3u32.count_ones() ^ 5) + 3u32.wrapping_mul(2654435761)
    });
    for d in &all[1..] {
        assert_eq!(k::ints::run(d, xs.len() as u32, &xs, 17), want, "{}", d.name());
    }
}

#[test]
fn float_kernels_agree_closely_on_every_device() {
    let xs: Vec<f32> = (0..4096).map(|i| (i as f32 - 2048.0) * 0.0137).collect();
    let all = devices();
    let want = k::floats::run(&all[0], xs.len() as u32, &xs, 1.3);
    assert!(want.iter().all(|v| v.is_finite()));
    for d in &all[1..] {
        let got = k::floats::run(d, xs.len() as u32, &xs, 1.3);
        for (j, (a, b)) in want.iter().zip(&got).enumerate() {
            assert!((a - b).abs() <= 1e-3 * a.abs().max(1.0), "{}: index {j}: processor {a}, card {b}", d.name());
        }
    }
}

#[test]
fn arrays_come_back_whole_and_in_order() {
    for d in devices() {
        let px = k::rgba::run(&d, 12, 4);
        assert_eq!(px[6], [0.5, 1.0, 0.5, 1.0], "{}", d.name());
    }
}

#[test]
fn the_wgsl_is_there_to_read() {
    assert!(k::ints::KERNEL.wgsl.contains("fn biformis_main"));
    assert_eq!(k::floats::KERNEL.inputs, 1);
}
