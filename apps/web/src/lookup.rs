//! Quick Look in the browser: a finished download is looked into without opening it (the eye in the list of downloads, or
//! Space over a row), by the same card the file manager has (memrium-quicklook). Esc or a press outside puts it away.

use crate::Web;
use chebrium::app::Host;
use chebrium::ui::Ui;
use memrium_quicklook::{Action, Previews, Source};

#[derive(Default)]
pub struct Look {
    /// what is being looked at; none: the card is away
    pub src: Option<Source>,
    previews: Previews,
    scroll: f32,
    /// (zoom, the wheel's leftovers towards the next step)
    zoom: [f32; 2],
    /// opened in this frame: the press that opened it is not one that puts it away
    fresh: bool,
}

impl Look {
    pub fn start(&mut self, waker: chebrium::app::Waker) {
        self.previews.start(waker);
    }

    pub fn show(&mut self, src: Source) {
        self.src = Some(src);
        (self.scroll, self.zoom, self.fresh) = (0.0, [1.0, 0.0], true);
    }

    pub fn is_open(&self) -> bool {
        self.src.is_some()
    }
}

impl Web {
    pub(crate) fn look_card(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let Some(src) = self.look.src.clone() else { return };
        let Some(entry) = src.entry() else {
            self.look.src = None;
            return;
        };
        let preview = self.look.previews.get_source(&src);
        let look = &mut self.look;
        let act = memrium_quicklook::draw(ui, size, &entry, preview.as_ref(), None, &mut look.scroll, &mut look.zoom);
        // (the press that opened the card was outside it)
        let act = if look.fresh && matches!(act, Action::Close) { Action::None } else { act };
        look.fresh = false;
        match act {
            Action::Close => self.look.src = None,
            Action::Open => {
                self.look.src = None;
                if let Source::Entry(_) | Source::Path(_) = &src {
                    let _ = std::process::Command::new("xdg-open").arg(&entry.path).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
                }
            }
            Action::None => {}
        }
        host.redraw = true;
    }
}
