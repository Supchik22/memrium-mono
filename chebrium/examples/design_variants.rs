//! The playful looks of sliders and switches, as the toolkit draws them (`Controls::parts[0]` and `Controls::switch`).
//!   cargo run -p chebrium --release --example design_variants               # a window
//!   cargo run -p chebrium --release --example design_variants -- out_dir    # variants-light.png, variants-dark.png

use chebrium::app::{self, App, Config, Host};
use chebrium::canvas::Canvas;
use chebrium::design::{self, radius, space, Tonal};
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::{part_look, Style, SwitchLook};
use chebrium::ui::{State, Ui};

const W: usize = 1176;
const H: usize = 500;
const CARD: f32 = 360.0;
const ACCENT: [f32; 3] = [0.23, 0.55, 1.0];
const LOOKS: [(&str, &str, SwitchLook); 6] = [
    ("Drop", "drop", SwitchLook::Drop),
    ("Wave", "wave", SwitchLook::Wave),
    ("Comb", "comb", SwitchLook::Comb),
    ("Beads", "beads", SwitchLook::Beads),
    ("Arc", "arc", SwitchLook::Orbit),
    ("Ink", "ink", SwitchLook::Ink),
];

struct Demo {
    dark: usize,
    values: [f32; 6],
    on: [[bool; 2]; 6],
}

impl Demo {
    fn new() -> Demo {
        Demo { dark: std::env::var_os("DEMO_DARK").is_some() as usize, values: [64.0; 6], on: [[true, false]; 6] }
    }
}

fn page(ui: &mut Ui<'_>, v: &mut Demo) {
    ui.dark = v.dark == 1;
    ui.accent = ACCENT;
    ui.controls = design::controls();
    let t = Tonal::new(ui.accent, ui.dark);
    ui.ink = t.on_surface;

    ui.fill([0.0, 0.0, W as f32, H as f32], 0.0, t.surface, 1.0);
    ui.text(space::XL, 44.0, "Slider and switch", 24.0, true, t.on_surface, 1.0, Align::Left);
    ui.segmented([W as f32 - space::XL - 190.0, 22.0, 190.0, design::CONTROL], &["Light", "Dark"], &mut v.dark);

    for (i, (name, slider, switch)) in LOOKS.iter().enumerate() {
        let (x, y) = (space::XL + (i % 3) as f32 * (CARD + space::XL), 76.0 + (i / 3) as f32 * 208.0);
        ui.controls = design::controls();
        ui.controls.parts[0] = part_look(0, slider);
        ui.controls.switch = *switch;
        ui.fill([x, y, CARD, 192.0], radius::L, t.container, 1.0);
        ui.text(x + space::XL, y + 32.0, name, 17.0, true, t.on_surface, 1.0, Align::Left);
        ui.slider([x + space::XL, y + 74.0, 250.0, 20.0], &mut v.values[i], 0.0, 100.0, "%");
        for (k, label) in ["Wi-Fi", "Night light"].iter().enumerate() {
            let row = y + 116.0 + k as f32 * 36.0;
            ui.text(x + space::XL, row + 17.0, label, 13.5, false, t.on_surface, 1.0, Align::Left);
            ui.toggle(x + CARD - space::XL - 44.0, row, &mut v.on[i][k]);
        }
    }
}

impl App for Demo {
    fn draw(&mut self, ui: &mut Ui<'_>, _size: [f32; 2], host: &mut Host) {
        let dark = self.dark;
        page(ui, self);
        host.redraw |= dark != self.dark;
    }
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        let mut cfg = Config::new("Slider and switch", "chebrium-design-variants");
        cfg.size = (W as u32, H as u32);
        app::run(cfg, Demo::new());
        return;
    };
    let dir = std::path::PathBuf::from(arg);
    std::fs::create_dir_all(&dir).expect("output folder");
    for (dark, tag) in [(0, "light"), (1, "dark")] {
        let (mut st, mut gfx) = (State::default(), Gfx::new());
        let mut v = Demo::new();
        v.dark = dark;
        let mut buf = vec![0u8; W * H * 4];
        for _ in 0..40 {
            buf.iter_mut().for_each(|b| *b = 0);
            {
                let mut canvas = Canvas::new(&mut buf, W, H);
                let mut painter = SoftDraw::new(&mut canvas, &mut gfx);
                let dt = st.begin_frame();
                let mut ui = Ui::new(&mut painter, &mut st, Style::new(dark == 1, ACCENT), dt);
                page(&mut ui, &mut v);
                let seen = ui.edit_seen;
                st.end_frame(seen);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        buf.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        let path = dir.join(format!("variants-{tag}.png"));
        image::save_buffer(&path, &buf, W as u32, H as u32, image::ColorType::Rgba8).expect("write the picture");
        println!("{}", path.display());
    }
}
