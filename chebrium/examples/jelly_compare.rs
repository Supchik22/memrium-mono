//! How close chebrium's Jelly is to the icon renderer's plate: draws a jelly disc the size and place of the disc in
//! REF.png (a round plate rendered by the icon renderer) and compares the pixels inside both.
//!   cargo run -p chebrium --release --example jelly_compare -- REF.png OUT_DIR
use chebrium::canvas::Canvas;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::{ControlKind, Controls, Style};
use chebrium::ui::{State, Ui};

fn main() {
    let reference = image::open(std::env::args().nth(1).expect("REF.png")).unwrap().to_rgba8();
    let out = std::path::PathBuf::from(std::env::args().nth(2).expect("OUT_DIR"));
    let (w, h) = (reference.width() as usize, reference.height() as usize);
    // the reference disc: where it is opaque, and the colours at its top and bottom
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for (x, y, p) in reference.enumerate_pixels() {
        if p[3] > 127 {
            let (x, y) = (x as usize, y as usize);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
    }
    let (cx, cy) = ((x0 + x1) as f32 / 2.0 + 0.5, (y0 + y1) as f32 / 2.0 + 0.5);
    // its size from its area (the pixels on its edge count as much as they cover), the shadow below left out
    let area: f32 = reference.enumerate_pixels().filter(|(_, y, p)| (*y as usize) <= (y0 + y1) / 2 && p[3] > 0).map(|(_, _, p)| p[3] as f32 / 255.0).sum();
    let d = 2.0 * (2.0 * area / std::f32::consts::PI).sqrt();
    // the one colour jelly takes: the reference's in the middle (its gradient runs over the whole height)
    let mid = reference.get_pixel(cx as u32, cy as u32).0;
    let colour = [0, 1, 2].map(|i| mid[i] as f32 / 255.0);
    eprintln!("disc {d} px at ({cx}, {cy}); jelly colour {colour:?}");

    let (mut st, mut gfx) = (State::default(), Gfx::new());
    let mut buf = vec![0u8; w * h * 4];
    for _ in 0..3 {
        buf.iter_mut().for_each(|b| *b = 0);
        let mut canvas = Canvas::new(&mut buf, w, h);
        let mut painter = SoftDraw::new(&mut canvas, &mut gfx);
        let dt = st.begin_frame();
        let style = Style::new(false, colour).with_controls(Controls { kind: ControlKind::Jelly, ..Controls::default() });
        let mut ui = Ui::new(&mut painter, &mut st, style, dt);
        ui.mouse = [-100.0, -100.0];
        chebrium::widgets::jelly_button(&mut ui, cx, cy, d, "", Some(colour), 1.0);
        st.end_frame(false);
    }
    let mut ours = image::RgbaImage::new(w as u32, h as u32);
    for (i, p) in buf.chunks_exact(4).enumerate() {
        let a = p[3] as f32 / 255.0;
        let un = |c: u8| if a > 0.0 { (c as f32 / a).round().min(255.0) as u8 } else { 0 };
        ours.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba([un(p[2]), un(p[1]), un(p[0]), p[3]]));
    }
    // compare inside both discs
    let (mut n, mut sum, mut sq, mut within5, mut within10, mut worst) = (0u64, 0f64, 0f64, 0u64, 0u64, 0u8);
    let mut diff = image::RgbaImage::new(w as u32, h as u32);
    for (x, y, r) in reference.enumerate_pixels() {
        let o = ours.get_pixel(x, y);
        if r[3] < 250 || o[3] < 250 {
            continue;
        }
        let e = (0..3).map(|i| (r[i] as i32 - o[i] as i32).unsigned_abs() as u8).max().unwrap();
        for i in 0..3 {
            let v = r[i] as f64 - o[i] as f64;
            sum += v.abs();
            sq += v * v;
        }
        n += 1;
        within5 += u64::from(e <= 5);
        within10 += u64::from(e <= 10);
        worst = worst.max(e);
        let k = (e as f32 * 6.0).min(255.0) as u8;
        diff.put_pixel(x, y, image::Rgba([k, k, k, 255]));
    }
    let mae = sum / (3 * n) as f64;
    let rmse = (sq / (3 * n) as f64).sqrt();
    let psnr = 20.0 * (255.0 / rmse).log10();
    println!("pixels compared: {n}");
    println!("mean difference: {mae:.1} of 255 per channel ({:.1} %)", mae / 2.55);
    println!("RMSE {rmse:.1}, PSNR {psnr:.1} dB");
    println!("within 5 levels: {:.1} %, within 10: {:.1} %, worst: {worst}", 100.0 * within5 as f64 / n as f64, 100.0 * within10 as f64 / n as f64);
    // side by side: the icon renderer's, chebrium's, the difference (x6)
    let mut side = image::RgbaImage::from_pixel(w as u32 * 3, h as u32, image::Rgba([30, 30, 34, 255]));
    for (k, img) in [&reference, &ours, &diff].into_iter().enumerate() {
        for (x, y, p) in img.enumerate_pixels() {
            let a = p[3] as f32 / 255.0;
            let mixc = |c: u8, b: u8| (c as f32 * a + b as f32 * (1.0 - a)) as u8;
            side.put_pixel(x + k as u32 * w as u32, y, image::Rgba([mixc(p[0], 30), mixc(p[1], 30), mixc(p[2], 34), 255]));
        }
    }
    side.save(out.join("jelly_compare.png")).unwrap();
}
