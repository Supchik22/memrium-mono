//! Picture in picture: one small window of the program that stays over everything, for a video, a call, a map, a timer.
//!
//! The program says it wants one ([`App::pip`]), paints it ([`App::draw_pip`]) and is told when the user shuts it
//! ([`App::pip_closed`]). On a desktop with layer-shell (Plasma, Hyprland, Sway and other wlroots) it is an overlay at a
//! corner of the screen; elsewhere it is a window whose app id ends in `.pip`, which the Memrium compositor keeps on top
//! (on a desktop that does neither the user pins it by hand). It is dragged by any empty part and sized by its top-left
//! corner, keeping its proportions. [`controls`] paints the usual buttons.
//!
//! While it is open [`App::tick`] runs before each of its frames too: a hidden main window gets no frames of its own.
//!
//! ```ignore
//! fn pip(&mut self) -> Option<PipSpec> { self.playing.then(|| PipSpec::new("Video", (384, 216))) }
//! fn draw_pip(&mut self, ui: &mut Ui, size: [f32; 2], host: &mut Host) {
//!     ui.picture([0.0, 0.0, size[0], size[1]], &self.frame, [0.0, 0.0, self.frame.w as f32, self.frame.h as f32], 1.0);
//!     match app::pip_controls(ui, size, host, !self.paused) { Some(PipAction::Close) => self.playing = false, _ => {} }
//! }
//! ```

use super::*;
use crate::widgets::{round_button, Round};

/// The picture-in-picture window a program wants: its title and first size, whose proportions are then kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipSpec {
    pub title: String,
    pub size: (u32, u32),
}

impl PipSpec {
    pub fn new(title: impl Into<String>, size: (u32, u32)) -> PipSpec {
        PipSpec { title: title.into(), size }
    }
}

/// A button of [`controls`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipAction {
    Close,
    /// back into the program's window
    Return,
    Back,
    PlayPause,
    Forward,
}

/// The buttons over a picture-in-picture while the pointer is on it, the dragging by the rest and the sizing by the
/// top-left corner. `playing`: what the middle button shows.
pub fn controls(ui: &mut Ui, size: [f32; 2], host: &mut Host, playing: bool) -> Option<PipAction> {
    let [w, h] = size;
    if !ui.hit([0.0, 0.0, w, h]) {
        return None;
    }
    let corner = [0.0, 0.0, 28.0, 28.0];
    let mut used = false;
    let mut pressed = None;
    let (mid, low) = (w / 2.0, h - 26.0);
    let buttons = [
        (w - 22.0, 22.0, "x", PipAction::Close),
        (w - 56.0, 22.0, "maximize-2", PipAction::Return),
        (mid - 40.0, low, "skip-back", PipAction::Back),
        (mid, low, if playing { "pause" } else { "play" }, PipAction::PlayPause),
        (mid + 40.0, low, "skip-forward", PipAction::Forward),
    ];
    for (x, y, glyph, action) in buttons {
        ui.fill([x - 15.0, y - 15.0, 30.0, 30.0], 15.0, [0.0; 3], 0.55);
        if round_button(ui, x, y, glyph, Round::ink(30.0).glyph(15.0)) {
            pressed = Some(action);
        }
        used |= ui.hit([x - 15.0, y - 15.0, 30.0, 30.0]);
    }
    for (x, y, long, tall) in [(6.0, 6.0, 12.0, 2.5), (6.0, 6.0, 2.5, 12.0)] {
        ui.fill([x, y, long, tall], 1.0, ui.ink, 0.7);
    }
    if ui.click && ui.hit(corner) {
        host.resize = Some(Edge::TopLeft);
    } else if ui.click && !used {
        host.drag = true;
    }
    pressed
}

/// The dialog number the picture-in-picture goes by.
pub(super) const PIP: u32 = u32::MAX;
pub(super) const MARGIN: i32 = 24;

/// A press being followed on an overlay: it moves it or sizes it.
#[derive(Clone, Copy)]
pub(super) enum Grab {
    Move([f32; 2]),
    Size([f32; 2]),
}
