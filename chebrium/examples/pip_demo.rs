//! A window with a picture-in-picture of a moving stripe: `cargo run -p chebrium --example pip_demo`.

use chebrium::app::{self, App, Config, Host, PipAction, PipSpec};
use chebrium::draw::Align;
use chebrium::ui::Ui;

struct Demo {
    out: bool,
    playing: bool,
    at: f32,
}

impl App for Demo {
    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], _: &mut Host) {
        let (w, h, ink) = (size[0], size[1], ui.ink);
        if ui.button([w / 2.0 - 90.0, h / 2.0 - 17.0, 180.0, 34.0], if self.out { "Close the picture" } else { "Picture in Picture" }, true) {
            self.out = !self.out;
        }
        ui.text_raw(w / 2.0, h / 2.0 + 44.0, "Drag it by any place, size it by its top-left corner", 12.5, false, ink, 0.6, Align::Center);
    }

    fn pip(&mut self) -> Option<PipSpec> {
        self.out.then(|| PipSpec::new("Stripe", (420, 236)))
    }

    fn draw_pip(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        if self.playing {
            self.at = (self.at + 1.5) % w;
            host.redraw = true;
        }
        ui.fill([0.0, 0.0, w, h], 0.0, [0.05; 3], 1.0);
        ui.fill([self.at, 0.0, 40.0, h], 0.0, ui.accent, 1.0);
        match app::pip_controls(ui, size, host, self.playing) {
            Some(PipAction::Close | PipAction::Return) => self.out = false,
            Some(PipAction::PlayPause) => self.playing = !self.playing,
            Some(PipAction::Back) => self.at = (self.at - 60.0).max(0.0),
            Some(PipAction::Forward) => self.at += 60.0,
            None => {}
        }
    }

    fn pip_closed(&mut self) {
        self.out = false;
    }
}

fn main() {
    let out = std::env::var_os("PIP_DEMO_OUT").is_some();
    app::run(Config::new("Picture in Picture", "chebrium-pip-demo").size(520, 320), Demo { out, playing: true, at: 0.0 });
}
