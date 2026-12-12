//! Two ways to move round Settings without a sidebar, drawn with Memrium Design: a floating dock of categories, and a
//! command bar. `cargo run -p chebrium --release --example settings_nav -- out_dir`  (dock.png, command.png)
use chebrium::canvas::Canvas;
use chebrium::design::{self, radius, space, text, Tonal};
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::{State, Ui};

const W: usize = 1100;
const H: usize = 720;
const ACCENT: [f32; 3] = [0.23, 0.55, 1.0];
const CATS: [(&str, &str); 6] = [("settings", "System"), ("palette", "Appearance"), ("wifi", "Network"), ("monitor", "Devices"), ("shield", "Privacy"), ("layers", "Apps")];

fn row(ui: &mut Ui<'_>, t: &Tonal, x: f32, y: f32, w: f32, name: &str, sub: &str) {
    ui.text(x, y + 20.0, name, text::BODY.0, false, t.on_surface, 1.0, Align::Left);
    ui.text(x, y + 38.0, sub, text::CAPTION.0, false, t.on_surface_variant, 1.0, Align::Left);
    ui.fill([x, y + 54.0, w, 1.0], 0.0, t.outline_variant, 1.0);
}

fn dock(ui: &mut Ui<'_>, t: &Tonal, st: &mut [bool; 3], vol: &mut f32) {
    ui.fill([0.0, 0.0, W as f32, H as f32], 0.0, t.surface, 1.0);
    // the page fills the window
    let (x, w) = (56.0, W as f32 - 112.0);
    ui.text(x, 84.0, "Appearance", text::DISPLAY.0, true, t.on_surface, 1.0, Align::Left);
    ui.text(x, 112.0, "Theme, glass, wallpaper and the look of controls", text::BODY.0, false, t.on_surface_variant, 1.0, Align::Left);
    design::container(ui, t, [x, 140.0, w, 400.0], radius::L);
    let (cx, cw) = (x + space::XL, w - 2.0 * space::XL);
    row(ui, t, cx, 160.0, cw, "Dark theme", "Follows the sun at night");
    ui.toggle(cx + cw - 44.0, 172.0, &mut st[0]);
    row(ui, t, cx, 230.0, cw, "Glass on panels", "Blur and refraction behind the shell");
    ui.toggle(cx + cw - 44.0, 242.0, &mut st[1]);
    row(ui, t, cx, 300.0, cw, "Night colours", "Warmer from 22:00");
    ui.toggle(cx + cw - 44.0, 312.0, &mut st[2]);
    row(ui, t, cx, 370.0, cw, "Brightness", "Built-in display");
    ui.slider([cx + cw - 300.0, 382.0, 250.0, design::KNOB], vol, 0.0, 100.0, "%");
    ui.text(cx, 450.0, "Wallpaper", text::BODY.0, false, t.on_surface, 1.0, Align::Left);
    for i in 0..4 {
        let c = [[0.35, 0.45, 0.8], [0.7, 0.4, 0.6], [0.3, 0.65, 0.6], [0.8, 0.55, 0.3]][i];
        let r = [cx + i as f32 * 128.0, 462.0, 116.0, 62.0];
        ui.fill(r, radius::S, c, 1.0);
    }
    // the dock: a floating pill, the open one tells its name
    let (h, item, open) = (64.0, 52.0, 1usize);
    let total: f32 = CATS.iter().enumerate().map(|(i, _)| if i == open { 170.0 } else { item }).sum::<f32>() + (CATS.len() as f32 - 1.0) * space::S + 2.0 * space::S;
    let mut dx = (W as f32 - total) / 2.0;
    let dy = H as f32 - h - 28.0;
    ui.fill([dx - 1.0, dy - 1.0, total + 2.0, h + 2.0], h / 2.0 + 1.0, t.outline_variant, 1.0);
    ui.fill([dx, dy, total, h], h / 2.0, t.container_high, 1.0);
    dx += space::S;
    for (i, (icon, name)) in CATS.iter().enumerate() {
        let iw = if i == open { 170.0 } else { item };
        let r = [dx, dy + 6.0, iw, h - 12.0];
        if i == open {
            ui.fill(r, r[3] / 2.0, t.primary_container, 1.0);
            ui.glyph(r[0] + 27.0, r[1] + r[3] / 2.0, 20.0, icon, t.on_primary_container, 1.0);
            ui.text(r[0] + 50.0, r[1] + r[3] / 2.0 + 5.0, name, text::BODY.0, true, t.on_primary_container, 1.0, Align::Left);
        } else {
            ui.glyph(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, 20.0, icon, t.on_surface_variant, 1.0);
        }
        dx += iw + space::S;
    }
}

fn command(ui: &mut Ui<'_>, t: &Tonal, vol: &mut f32, flag: &mut bool) {
    ui.fill([0.0, 0.0, W as f32, H as f32], 0.0, t.surface, 1.0);
    let (w, x, y) = (720.0, (W as f32 - 720.0) / 2.0, 90.0);
    design::container(ui, t, [x, y, w, 410.0], radius::L);
    // the field
    let f = [x + space::L, y + space::L, w - 2.0 * space::L, 56.0];
    ui.fill(f, 28.0, t.container_high, 1.0);
    ui.glyph(f[0] + 28.0, f[1] + 28.0, 20.0, "search", t.on_surface_variant, 1.0);
    ui.text(f[0] + 54.0, f[1] + 35.0, "make the screen darker", text::TITLE.0, false, t.on_surface, 1.0, Align::Left);
    ui.fill([f[0] + 54.0 + 196.0, f[1] + 16.0, 2.0, 24.0], 1.0, t.primary, 1.0);
    // answers, live controls in place
    let items = [("Brightness", "The screen is bright for the evening"), ("Night colours", "Warmer from 22:00"), ("Dark theme", "Follows the sun")];
    for (i, (name, sub)) in items.iter().enumerate() {
        let r = [x + space::L, y + 96.0 + i as f32 * 78.0, w - 2.0 * space::L, 70.0];
        if i == 0 {
            ui.fill(r, radius::M, t.primary_container, 1.0);
        }
        let ink = if i == 0 { t.on_primary_container } else { t.on_surface };
        ui.text(r[0] + space::L, r[1] + 30.0, name, text::BODY.0, true, ink, 1.0, Align::Left);
        ui.text(r[0] + space::L, r[1] + 50.0, sub, text::CAPTION.0, false, if i == 0 { t.on_primary_container } else { t.on_surface_variant }, 0.85, Align::Left);
        if i == 0 {
            ui.slider([r[0] + r[2] - 270.0, r[1] + 22.0, 210.0, design::KNOB], vol, 0.0, 100.0, "%");
        } else {
            ui.toggle(r[0] + r[2] - 64.0, r[1] + 24.0, flag);
        }
    }
    ui.text(x + space::L, y + 96.0 + 3.0 * 78.0 + 24.0, "Try", text::CAPTION.0, true, t.on_surface_variant, 1.0, Align::Left);
    for (i, c) in ["wi-fi off", "quieter", "privacy", "new wallpaper"].iter().enumerate() {
        let cw = ui.measure(c, text::LABEL.0, false) + 28.0;
        let px = x + space::L + 36.0 + [0.0, 106.0, 200.0, 296.0][i];
        let r = [px, y + 96.0 + 3.0 * 78.0 + 8.0, cw, 30.0];
        ui.fill(r, 15.0, t.container_high, 1.0);
        ui.text(r[0] + cw / 2.0, r[1] + 20.0, c, text::LABEL.0, false, t.on_surface, 1.0, Align::Center);
    }
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&dir).unwrap();
    for (tag, dark) in [("dock", false), ("command", false), ("dock-dark", true), ("command-dark", true)] {
        let (mut st, mut gfx) = (State::default(), Gfx::new());
        let (mut flags, mut vol, mut flag) = ([true, true, false], 38.0f32, true);
        let mut buf = vec![0u8; W * H * 4];
        for _ in 0..30 {
            buf.iter_mut().for_each(|b| *b = 0);
            {
                let mut canvas = Canvas::new(&mut buf, W, H);
                let mut painter = SoftDraw::new(&mut canvas, &mut gfx);
                let dt = st.begin_frame();
                let mut ui = Ui::new(&mut painter, &mut st, Style::new(dark, ACCENT), dt);
                ui.dark = dark;
                ui.accent = ACCENT;
                ui.controls = design::controls();
                let t = Tonal::new(ACCENT, dark);
                ui.ink = t.on_surface;
                if tag.starts_with("dock") { dock(&mut ui, &t, &mut flags, &mut vol) } else { command(&mut ui, &t, &mut vol, &mut flag) }
                let seen = ui.edit_seen;
                st.end_frame(seen);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        buf.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        let path = dir.join(format!("{tag}.png"));
        image::save_buffer(&path, &buf, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
        println!("{}", path.display());
    }
}
