//! The Keys style in light and dark side by side: `keys_compare <out.png> [theme]` (default `keys`).
use chebrium::canvas::Canvas;
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::stylesheet;
use chebrium::ui::{State, Ui};

const W: usize = 1000;
const H: usize = 470;

fn panel(ui: &mut Ui<'_>, x: f32, dark: bool, volume: &mut f32, on: &mut bool, seg: &mut usize, name: &mut String) {
    let ink = ui.ink;
    ui.text(x + 24.0, 38.0, if dark { "Dark" } else { "Light" }, 15.0, true, ink, 1.0, Align::Left);
    ui.card([x + 16.0, 56.0, 468.0, 396.0], 18.0);
    let (mut y, x0) = (76.0, x + 36.0);
    ui.button([x0, y, 130.0, 34.0], "Button", false);
    ui.button([x0 + 144.0, y, 130.0, 34.0], "Primary", true);
    ui.danger_button([x0 + 288.0, y, 130.0, 34.0], "Delete");
    y += 56.0;
    ui.slider([x0, y, 400.0, 30.0], volume, 0.0, 100.0, "%");
    y += 48.0;
    ui.toggle(x0, y, on);
    ui.text(x0 + 60.0, y + 18.0, "A switch", 13.0, false, ink, 1.0, Align::Left);
    y += 52.0;
    ui.segmented([x0, y, 400.0, 34.0], &["One", "Two", "Three"], seg);
    y += 54.0;
    ui.text_field([x0, y, 400.0, 34.0], if dark { "dk" } else { "lt" }, name);
    y += 54.0;
    ui.icon_button([x0, y, 34.0, 34.0], "settings", "", false);
    ui.icon_button([x0 + 44.0, y, 34.0, 34.0], "plus", "", true);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sheet = stylesheet::theme(args.get(2).map_or("keys", |s| s.as_str()));
    let mut gfx = Gfx::new();
    let mut buf = vec![0u8; W * H * 4];
    let mut state = State::default();
    let (mut v, mut on, mut seg, mut name) = (62.0, true, 1usize, "Hello".to_string());
    for (i, dark) in [false, true].into_iter().enumerate() {
        let mut half = vec![0u8; W / 2 * H * 4];
        for px in half.chunks_exact_mut(4) {
            px.copy_from_slice(if dark { &[40, 32, 30, 255] } else { &[243, 238, 236, 255] });
        }
        {
            let mut canvas = Canvas::new(&mut half, W / 2, H);
            let mut painter = SoftDraw::new(&mut canvas, &mut gfx);
            let dt = state.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut state, Style::new(dark, [0.24, 0.68, 0.91]).with_controls(sheet.apply(Default::default())), dt);
            panel(&mut ui, 0.0, dark, &mut v, &mut on, &mut seg, &mut name);
            let seen = ui.edit_seen;
            state.end_frame(seen);
        }
        for y in 0..H {
            let (a, b) = (y * W * 4 + i * W / 2 * 4, y * (W / 2) * 4);
            buf[a..a + W / 2 * 4].copy_from_slice(&half[b..b + W / 2 * 4]);
        }
    }
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    image::save_buffer(&args[1], &buf, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
}
