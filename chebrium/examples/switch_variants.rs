//! Eight looks for a switch, with no window: switch-variants-light.png and switch-variants-dark.png.
//!   cargo run -p chebrium --release --example switch_variants -- out_dir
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

fn variant(ui: &mut Ui<'_>, n: usize, x: f32, y: f32, on: bool) {
    let (dark, ink, acc) = (ui.dark, ui.ink, ui.accent);
    let white = [1.0; 3];
    let off = if dark { [0.26, 0.27, 0.33] } else { [0.84, 0.85, 0.89] };
    let (w, h) = (52.0, 30.0);
    let t = if on { 1.0 } else { 0.0 };
    let col = if on { acc } else { off };
    match n {
        0 => {
            // classic: a pill, a white round knob with a shadow
            ui.fill([x, y, w, h], h / 2.0, col, 1.0);
            let kx = x + 3.0 + t * (w - h);
            ui.fill([kx, y + 4.0, 24.0, 24.0], 12.0, [0.0; 3], 0.16);
            ui.fill([kx, y + 3.0, 24.0, 24.0], 12.0, white, 1.0);
        }
        1 => {
            // handle: as in the slider, a tall pill with a gap round it; accent on its left, a pale bed on its right
            let kx = x + 7.0 + t * (w - 14.0);
            let (l, r) = ((kx - 3.0 - 5.0 - x).max(0.0), (x + w - kx - 3.0 - 5.0).max(0.0));
            if l > 0.5 {
                ui.fill([x, y + 6.0, l, 18.0], 9.0, acc, 1.0);
            }
            if r > 0.5 {
                ui.fill([x + w - r, y + 6.0, r, 18.0], 9.0, off, 1.0);
            }
            ui.fill([kx - 3.0, y + 1.0, 6.0, 28.0], 3.0, acc, 1.0);
        }
        2 => {
            // ring: an outline, a ring that fills when on
            ui.fill([x, y, w, h], h / 2.0, if on { acc } else { ink }, if on { 1.0 } else { 0.35 });
            ui.fill([x + 2.5, y + 2.5, w - 5.0, h - 5.0], (h - 5.0) / 2.0, if dark { [0.10, 0.105, 0.13] } else { white }, if on { 0.0 } else { 1.0 });
            let kx = x + 7.0 + t * (w - 14.0 - 10.0);
            ui.fill([kx, y + 10.0, 10.0, 10.0], 5.0, if on { white } else { ink }, if on { 1.0 } else { 0.45 });
        }
        3 => {
            // jelly: a flat well with the chromatic rim, a jelly bead
            chebrium::widgets::well(ui, [x, y + 2.0, w, h - 4.0], (h - 4.0) / 2.0);
            if on {
                ui.grad([x + 2.0, y + 4.0, w - 4.0, h - 8.0], (h - 8.0) / 2.0, mix(acc, white, 0.25), mix(acc, [0.0; 3], 0.12), 1.0);
            }
            chebrium::widgets::jelly_button(ui, x + 15.0 + t * (w - 30.0), y + h / 2.0, 26.0, "", Some(if dark { [0.34, 0.35, 0.42] } else { white }), 1.0);
        }
        4 => {
            // squircle: a rounded square with a square knob
            ui.fill([x, y, w, h], 9.0, col, 1.0);
            let kx = x + 3.0 + t * (w - 26.0 - 3.0 + 3.0 - 3.0);
            ui.fill([kx, y + 3.0, 24.0, 24.0], 7.0, white, 1.0);
        }
        5 => {
            // tick: the knob carries a mark that says the state
            ui.fill([x, y, w, h], h / 2.0, col, 1.0);
            let kx = x + 3.0 + t * (w - h);
            ui.fill([kx, y + 3.0, 24.0, 24.0], 12.0, white, 1.0);
            ui.glyph(kx + 12.0, y + 15.0, 13.0, if on { "check" } else { "x" }, if on { acc } else { ink }, if on { 1.0 } else { 0.45 });
        }
        6 => {
            // slim: a thin rail and a big knob that sticks out
            ui.fill([x + 4.0, y + 11.0, w - 8.0, 8.0], 4.0, col, if on { 0.55 } else { 1.0 });
            let kx = x + t * (w - 26.0);
            ui.fill([kx, y + 2.0, 26.0, 26.0], 13.0, [0.0; 3], 0.14);
            ui.fill([kx, y + 1.0, 26.0, 26.0], 13.0, if on { acc } else { if dark { [0.8, 0.82, 0.88] } else { white } }, 1.0);
        }
        _ => {
            // glow: when on the knob glows in the accent
            ui.fill([x, y, w, h], h / 2.0, if on { mix(acc, [0.0; 3], 0.35) } else { off }, 1.0);
            let kx = x + 3.0 + t * (w - h);
            if on {
                for (g, a) in [(14.0, 0.10), (9.0, 0.16), (4.0, 0.26)] {
                    ui.fill([kx - g / 2.0, y + 3.0 - g / 2.0, 24.0 + g, 24.0 + g], 12.0 + g / 2.0, acc, a);
                }
            }
            ui.fill([kx, y + 3.0, 24.0, 24.0], 12.0, if on { white } else { if dark { [0.7, 0.72, 0.78] } else { white } }, 1.0);
        }
    }
}

const NAMES: [&str; 8] = ["1  Classic", "2  Handle", "3  Ring", "4  Jelly", "5  Squircle", "6  Tick", "7  Slim", "8  Glow"];

fn render(dark: bool, accent: [f32; 3], path: &std::path::Path) {
    let scale = 2.0f32;
    let h = 4 * 96 + 30;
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
            let (cx, cy) = (30.0 + (i % 2) as f32 * 270.0, 20.0 + (i / 2) as f32 * 96.0);
            ui.text_raw(cx, cy + 12.0, NAMES[i], 12.0, true, ink, 0.6, Align::Left);
            variant(&mut ui, i, cx, cy + 28.0, true);
            variant(&mut ui, i, cx + 90.0, cy + 28.0, false);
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
    render(false, accent, &dir.join("switch-variants-light.png"));
    render(true, accent, &dir.join("switch-variants-dark.png"));
}
