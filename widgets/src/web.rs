//! The Web widget: a piece of the web on the desktop, as a picture that is taken now and then. A desktop widget that is a
//! program of its own (see `disk.rs`), on Plumule's session: the engine runs for the few seconds a picture takes, is
//! frozen after it, and is ended when the widget has been left alone for long.
//!
//! The address and the time between pictures are in `~/.config/memrium/widgets/web.toml`:
//!
//! ```toml
//! url = "https://example.com"
//! minutes = 15
//! ```
//!
//! (`MEMRIUM_WIDGET_WEB_URL` overrides the address.) Clicking the widget takes a new picture at once.

use chebrium::app::{self, App, Config, Decorations, Host, Waker};
use chebrium::draw::Align;
use chebrium::picture::Pic;
use chebrium::theme::Appearance;
use chebrium::ui::Ui;
use plumule::session::Session;
use serde::Deserialize;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SIZE: (u32, u32) = (360, 240);
/// The page is drawn this many times larger than the widget, so that it stays sharp.
const SCALE: f64 = 2.0;
const INSET: f32 = 6.0;

#[derive(Deserialize, Default)]
struct Settings {
    url: Option<String>,
    minutes: Option<u64>,
}

fn settings() -> (Option<String>, Duration) {
    let path = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("memrium/widgets/web.toml");
    let file: Settings = std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    let url = std::env::var("MEMRIUM_WIDGET_WEB_URL").ok().or(file.url).filter(|u| u.starts_with("http://") || u.starts_with("https://") || u.starts_with("file://"));
    (url, Duration::from_secs(file.minutes.unwrap_or(15).clamp(1, 24 * 60) * 60))
}

enum Answer {
    Picture(Arc<Pic>),
    Failed(String),
}

enum Ask {
    Now,
}

struct Web {
    url: Option<String>,
    every: Duration,
    picture: Option<Arc<Pic>>,
    failed: Option<String>,
    answers: Option<Receiver<Answer>>,
    asks: Option<Sender<Ask>>,
}

impl Web {
    fn new() -> Web {
        let (url, every) = settings();
        Web { url, every, picture: None, failed: None, answers: None, asks: None }
    }
}

impl App for Web {
    fn start(&mut self, waker: Waker) {
        let Some(url) = self.url.clone() else { return };
        let every = self.every;
        let (answer, answers) = channel();
        let (ask, asks) = channel();
        self.answers = Some(answers);
        self.asks = Some(ask);
        std::thread::spawn(move || {
            let mut session = Session::new("widget-web");
            let mut next = Instant::now();
            loop {
                if Instant::now() >= next {
                    let said = match session.take(&url, SIZE.0 - 2 * INSET as u32, SIZE.1 - 2 * INSET as u32, SCALE, Duration::from_secs(40)) {
                        Ok(s) => Answer::Picture(Arc::new(Pic::from_bgra(s.w, s.h, s.bgra, false, true))),
                        Err(e) => Answer::Failed(e),
                    };
                    next = Instant::now() + every;
                    if answer.send(said).is_err() {
                        return;
                    }
                    waker.wake();
                }
                // (a second at a time: it is also how long a click waits, and the session rests in between)
                session.rest();
                match asks.recv_timeout(Duration::from_secs(1)) {
                    Ok(Ask::Now) => next = Instant::now(),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => return,
                }
            }
        });
    }

    fn tick(&mut self, host: &mut Host) {
        while let Some(a) = self.answers.as_ref().and_then(|r| r.try_recv().ok()) {
            match a {
                Answer::Picture(p) => {
                    self.picture = Some(p);
                    self.failed = None;
                }
                Answer::Failed(e) => self.failed = Some(e),
            }
            host.redraw = true;
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], _host: &mut Host) {
        let ink = ui.ink;
        let area = [INSET, INSET, size[0] - 2.0 * INSET, size[1] - 2.0 * INSET];
        if let Some(p) = &self.picture {
            ui.push_clip(area);
            ui.picture(area, p, [0.0, 0.0, p.pixels().1 as f32, p.pixels().2 as f32], 1.0);
            ui.pop_clip();
        } else {
            let line = match (&self.url, &self.failed) {
                (None, _) => "Set url in ~/.config/memrium/widgets/web.toml".to_string(),
                (_, Some(e)) => e.clone(),
                _ => "Loading…".to_string(),
            };
            ui.text_raw(size[0] / 2.0, size[1] / 2.0, &line, 12.0, false, ink, 0.6, Align::Center);
        }
        if ui.click && ui.hit(area) {
            if let Some(ask) = &self.asks {
                let _ = ask.send(Ask::Now);
            }
        }
    }

    fn background(&self, _look: &Appearance) -> ([f32; 3], f32) {
        ([0.0; 3], 0.0)
    }
}

fn main() {
    app::run(Config::new("Web", "memrium.widget.web").size(SIZE.0, SIZE.1).resizable(false).decorations(Decorations::None), Web::new());
}
