//! Picture in picture: the video of one tab in a little window over everything (chebrium's). It is the page itself, its
//! video filling a small view of the engine's, so it works wherever the page does.

use crate::Web;
use chebrium::app::{self, Host, PipAction};
use chebrium::picture::Pic;
use chebrium::ui::Ui;
use std::sync::Arc;

/// How wide it opens.
const WIDTH: u32 = 420;

pub struct Pip {
    pub tab: u32,
    pub pic: Option<Arc<Pic>>,
    pub playing: bool,
    /// its first size, and the one the engine was told last
    pub size: (u32, u32),
    told: (u32, u32),
}

impl Web {
    /// The front tab's video goes out into the little window, or comes back from it.
    pub(crate) fn toggle_pip(&mut self) {
        let Some(tab) = self.tabs.peek().filter(|t| t.own.is_none()).map(|t| t.id) else { return };
        let again = self.pip.as_ref().is_some_and(|p| p.tab == tab);
        self.end_pip();
        if !again {
            // (the window opens when the engine has found a video and said its shape)
            self.pip_asked = Some(tab);
            self.tell(format_args!("pip {tab} {WIDTH} {}", WIDTH * 9 / 16));
        }
    }

    pub(crate) fn end_pip(&mut self) {
        if self.pip.take().is_some() || self.pip_asked.take().is_some() {
            self.tell(format_args!("pip 0"));
        }
    }

    pub(crate) fn pip_plays(&mut self, tab: u32, playing: bool, video: Option<(u32, u32)>) {
        if let Some(p) = self.pip.as_mut().filter(|p| p.tab == tab) {
            p.playing = playing;
        } else if self.pip_asked == Some(tab) {
            self.pip_asked = None;
            let (vw, vh) = video.unwrap_or((16, 9));
            let size = (WIDTH, (WIDTH * vh / vw.max(1)).clamp(120, 720));
            self.pip = Some(Pip { tab, pic: None, playing, size, told: size });
            self.tell(format_args!("pip {tab} {} {}", size.0, size.1));
        }
    }

    pub(crate) fn pip_over(&mut self, tab: u32) {
        if self.pip_asked == Some(tab) {
            self.notice = Some(("No video on this page".into(), std::time::Instant::now()));
            self.pip_asked = None;
        }
        if self.pip.as_ref().is_some_and(|p| p.tab == tab) {
            self.pip = None;
        }
    }

    /// The tab in front is out in the little window: there is no page to press in the big one.
    pub(crate) fn out_in_pip(&self) -> bool {
        self.pip.as_ref().is_some_and(|p| self.tabs.peek().is_some_and(|t| t.id == p.tab && t.own.is_none()))
    }

    pub(crate) fn draw_pip_window(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let Some(p) = &mut self.pip else { return };
        let [w, h] = size;
        ui.fill([0.0, 0.0, w, h], 0.0, [0.0; 3], 1.0);
        if let Some(f) = &p.pic {
            let fit = (w / f.w as f32).min(h / f.h as f32);
            let (pw, ph) = (f.w as f32 * fit, f.h as f32 * fit);
            ui.picture([(w - pw) / 2.0, (h - ph) / 2.0, pw, ph], f, [0.0, 0.0, f.w as f32, f.h as f32], 1.0);
        }
        // the page is drawn for the size the window has now
        let now = (w.round() as u32, h.round() as u32);
        let (tab, resized, playing) = (p.tab, now != p.told, p.playing);
        p.told = now;
        if resized {
            self.tell(format_args!("pip {tab} {} {}", now.0, now.1));
        }
        (ui.ink, ui.dark) = ([1.0; 3], true);
        match app::pip_controls(ui, size, host, playing) {
            Some(PipAction::Close) => self.end_pip(),
            Some(PipAction::Return) => {
                self.end_pip();
                if let Some(at) = self.tabs.list.iter().position(|t| t.id == tab) {
                    self.tabs.at = at;
                    self.shown_changed();
                }
            }
            Some(PipAction::PlayPause) => self.tell(format_args!("pipdo toggle")),
            Some(PipAction::Back) => self.tell(format_args!("pipdo back")),
            Some(PipAction::Forward) => self.tell(format_args!("pipdo forward")),
            None => {}
        }
    }
}
