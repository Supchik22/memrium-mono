//! Eight looks for a slider, with no window: slider-variants-light.png and slider-variants-dark.png.
//!   cargo run -p chebrium --release --example slider_variants -- out_dir
use chebrium::canvas::Canvas;
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::{ControlKind, Controls, Style};
use chebrium::ui::{State, Ui};

const W: usize = 560;
const ROW: f32 = 74.0;
const V: f32 = 0.62;

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn variant(ui: &mut Ui<'_>, n: usize, x: f32, y: f32, w: f32) {
    let (dark, ink, acc) = (ui.dark, ui.ink, ui.accent);
    let white = [1.0; 3];
    let bed = if dark { [0.20, 0.21, 0.26] } else { [0.86, 0.87, 0.91] };
    let kx = x + w * V;
    match n {
        0 => {
            // hairline: a thin rail, a small ring
            ui.fill([x, y - 1.0, w, 2.0], 1.0, ink, 0.18);
            ui.fill([x, y - 1.0, w * V, 2.0], 1.0, acc, 1.0);
            ui.fill([kx - 8.0, y - 8.0, 16.0, 16.0], 8.0, acc, 1.0);
            ui.fill([kx - 5.5, y - 5.5, 11.0, 11.0], 5.5, if dark { [0.12, 0.13, 0.16] } else { white }, 1.0);
        }
        1 => {
            // volume bar: a fat pill filled from the left, no knob
            ui.fill([x, y - 11.0, w, 22.0], 11.0, bed, 1.0);
            ui.fill([x, y - 11.0, w * V, 22.0], 11.0, acc, 1.0);
            ui.fill([x + 6.0, y - 8.0, w * V - 12.0, 5.0], 2.5, white, 0.22);
        }
        2 => {
            // jelly: a flat well with the chromatic rim, jelly fill, a white jelly bead
            chebrium::widgets::well(ui, [x, y - 8.0, w, 16.0], 8.0);
            ui.grad([x + 2.0, y - 6.0, w * V, 12.0], 6.0, mix(acc, white, 0.25), mix(acc, [0.0; 3], 0.15), 1.0);
            chebrium::widgets::jelly_button(ui, kx, y, 24.0, "", Some(if dark { [0.34, 0.35, 0.42] } else { white }), 1.0);
        }
        3 => {
            // bead: a slim grey rail and a big white ball with a shadow
            ui.fill([x, y - 2.5, w, 5.0], 2.5, ink, 0.14);
            ui.fill([x, y - 2.5, w * V, 5.0], 2.5, acc, 1.0);
            ui.fill([kx - 13.0, y - 10.0, 26.0, 26.0], 13.0, [0.0; 3], 0.14);
            ui.fill([kx - 13.0, y - 13.0, 26.0, 26.0], 13.0, if dark { [0.88, 0.89, 0.93] } else { white }, 1.0);
            ui.fill([kx - 13.0, y - 13.0, 26.0, 26.0], 13.0, ink, 0.05);
        }
        4 => {
            // notches: ten steps, the lit ones in the accent
            for i in 0..10 {
                let on = (i as f32 + 0.5) / 10.0 <= V;
                let bx = x + i as f32 * (w / 10.0);
                let hgt = 10.0 + 14.0 * (i as f32 / 9.0);
                ui.fill([bx, y + 12.0 - hgt, w / 10.0 - 4.0, hgt], 3.0, if on { acc } else { ink }, if on { 1.0 } else { 0.14 });
            }
        }
        5 => {
            // glow: the fill fades from a pale accent into the full one and the knob glows
            ui.fill([x, y - 4.0, w, 8.0], 4.0, ink, 0.12);
            ui.grad([x, y - 4.0, w * V, 8.0], 4.0, mix(acc, white, 0.55), acc, 1.0);
            for (g, a) in [(18.0, 0.10), (12.0, 0.16), (6.0, 0.26)] {
                ui.fill([kx - g / 2.0 - 6.0, y - g / 2.0 - 6.0, g + 12.0, g + 12.0], (g + 12.0) / 2.0, acc, a);
            }
            ui.fill([kx - 8.0, y - 8.0, 16.0, 16.0], 8.0, white, 1.0);
        }
        6 => {
            // handle: a tall pill thumb with a gap round it (as in Material 3 and iOS 26)
            let gap = 6.0;
            ui.fill([x, y - 7.0, (kx - gap - 3.0 - x).max(0.0), 14.0], 7.0, acc, 1.0);
            ui.fill([kx + gap + 3.0, y - 7.0, (x + w - kx - gap - 3.0).max(0.0), 14.0], 7.0, bed, 1.0);
            ui.fill([kx - 3.0, y - 16.0, 6.0, 32.0], 3.0, acc, 1.0);
        }
        _ => {
            // dots: a row of dots, a ring on the one chosen
            for i in 0..=14 {
                let on = i as f32 / 14.0 <= V;
                let dx = x + i as f32 * (w / 14.0);
                ui.fill([dx - 2.5, y - 2.5, 5.0, 5.0], 2.5, if on { acc } else { ink }, if on { 1.0 } else { 0.22 });
            }
            let at = x + (V * 14.0).round() * (w / 14.0);
            ui.fill([at - 10.0, y - 10.0, 20.0, 20.0], 10.0, acc, 0.22);
            ui.fill([at - 6.0, y - 6.0, 12.0, 12.0], 6.0, acc, 1.0);
            ui.fill([at - 2.5, y - 2.5, 5.0, 5.0], 2.5, white, 1.0);
        }
    }
}

const NAMES: [&str; 8] = ["1  Hairline", "2  Volume bar", "3  Jelly", "4  Bead", "5  Notches", "6  Glow", "7  Handle", "8  Dots"];

fn render(dark: bool, accent: [f32; 3], path: &std::path::Path) {
    let scale = 2.0f32;
    let h = (ROW * 8.0 + 30.0) as usize;
    let (pw, ph) = ((W as f32 * scale) as usize, (h as f32 * scale) as usize);
    let (mut st, mut gfx) = (State::default(), Gfx::new());
    let mut buf = vec![0u8; pw * ph * 4];
    for _ in 0..12 {
        buf.iter_mut().for_each(|b| *b = 0);
        let mut canvas = Canvas::new(&mut buf, pw, ph);
        let mut painter = SoftDraw::new(&mut canvas, &mut gfx).scaled(scale);
        let dt = st.begin_frame();
        let style = Style::new(dark, accent).with_controls(Controls { kind: ControlKind::Jelly, ..Controls::default() });
        let mut ui = Ui::new(&mut painter, &mut st, style, dt);
        let (bg, ink) = (if dark { [0.10, 0.105, 0.13] } else { [0.975, 0.977, 0.985] }, ui.ink);
        ui.fill([0.0, 0.0, W as f32, h as f32], 0.0, bg, 1.0);
        for i in 0..8 {
            let y = 15.0 + i as f32 * ROW;
            ui.text_raw(30.0, y + 14.0, NAMES[i], 12.0, true, ink, 0.6, Align::Left);
            variant(&mut ui, i, 30.0, y + 46.0, W as f32 - 110.0);
            ui.text_raw(W as f32 - 30.0, y + 51.0, "62%", 12.5, false, ink, 0.6, Align::Right);
        }
        let seen = ui.edit_seen;
        st.end_frame(seen);
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    let mut rgba = buf.clone();
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as f32 / 255.0;
        if a > 0.0 {
            for c in 0..3 {
                p[c] = (p[c] as f32 / a).round().min(255.0) as u8;
            }
        }
        p.swap(0, 2);
    }
    image::save_buffer(path, &rgba, pw as u32, ph as u32, image::ColorType::Rgba8).expect("write");
    println!("{}", path.display());
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let accent = [0.93, 0.27, 0.55];
    render(false, accent, &dir.join("slider-variants-light.png"));
    render(true, accent, &dir.join("slider-variants-dark.png"));
}
