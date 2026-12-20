//! Files being downloaded and downloaded in this run: the button in the toolbar and the list under it (Ctrl+J).

use crate::Web;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::layout::{self, Node};
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, fit, round_button, Round};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ROW: f32 = 54.0;
const SHOWN: usize = 7;

/// What a press in the list asked for.
#[derive(Default)]
struct Asked {
    clear: bool,
    cancel: Option<u32>,
    look: Option<PathBuf>,
    /// the finished file under the pointer (Space looks into it)
    hot: Option<PathBuf>,
}

#[derive(PartialEq)]
enum State {
    Going,
    Done,
    Failed(String),
}

struct One {
    number: u32,
    path: PathBuf,
    part: f32,
    bytes: u64,
    state: State,
}

#[derive(Default)]
pub struct Downloads {
    /// the newest first
    list: Vec<One>,
    pub open: bool,
    rect: [f32; 4],
    button: [f32; 4],
    /// the finished file the pointer is over, as of the last frame
    pub hot: Option<PathBuf>,
}

impl Downloads {
    pub fn any(&self) -> bool {
        !self.list.is_empty()
    }

    pub fn begun(&mut self, number: u32, path: PathBuf) {
        self.list.retain(|d| d.number != number);
        self.list.insert(0, One { number, path, part: 0.0, bytes: 0, state: State::Going });
        self.open = true;
    }

    pub fn advanced(&mut self, number: u32, part: f32, bytes: u64) {
        self.list.iter_mut().filter(|d| d.number == number).for_each(|d| (d.part, d.bytes) = (part.clamp(0.0, 1.0), bytes));
    }

    pub fn ended(&mut self, number: u32, why: Option<String>) {
        self.list.iter_mut().filter(|d| d.number == number).for_each(|d| d.state = why.clone().map_or(State::Done, State::Failed));
    }

    /// How far the downloads going on are, taken together; `None`: none is.
    pub fn progress(&self) -> Option<f32> {
        let (sum, n) = self.list.iter().filter(|d| d.state == State::Going).fold((0.0, 0), |(s, n), d| (s + d.part, n + 1));
        (n > 0).then(|| sum / n as f32)
    }

    /// Whether a point is on the open list.
    pub fn over(&self, p: [f32; 2]) -> bool {
        let r = self.rect;
        self.open && p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
    }
}

fn size(bytes: u64) -> String {
    match bytes {
        0..=999 => format!("{bytes} B"),
        1000..=999_999 => format!("{:.0} kB", bytes as f64 / 1e3),
        1_000_000..=999_999_999 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.2} GB", bytes as f64 / 1e9),
    }
}

/// Starts a program on `what` and leaves it to itself.
fn start(program: PathBuf, what: &Path) {
    match Command::new(&program).arg(what).stdin(Stdio::null()).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("memrium_web: cannot start {}: {e}", program.display()),
    }
}

impl Web {
    /// The button, while there is anything to show, at `at`; returns where what is left of it ends (`end` without it).
    pub(crate) fn downloads_button(&mut self, ui: &mut Ui<'_>, at: [f32; 2], end: f32) -> f32 {
        let d = &mut self.downloads;
        if !d.any() {
            d.button = [0.0; 4];
            return end;
        }
        d.button = [at[0] - 15.0, at[1] - 15.0, 30.0, 30.0];
        if round_button(ui, at[0], at[1], "download", Round::ink(30.0).glyph(16.0)) {
            d.open = !d.open;
        }
        let going: Vec<f32> = d.list.iter().filter(|d| d.state == State::Going).map(|d| d.part).collect();
        if !going.is_empty() {
            let part = going.iter().sum::<f32>() / going.len() as f32;
            let (ink, accent) = (ui.ink, ui.accent);
            ui.fill([at[0] - 9.0, at[1] + 11.0, 18.0, 3.0], 1.5, ink, 0.2);
            ui.fill([at[0] - 9.0, at[1] + 11.0, (18.0 * part).max(3.0), 3.0], 1.5, accent, 1.0);
        }
        at[0]
    }

    pub(crate) fn downloads_list(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, host: &mut Host) {
        if !self.downloads.open {
            self.downloads.rect = [0.0; 4];
            return;
        }
        let width = 360.0f32.min(w - 16.0);
        let ended = self.downloads.list.iter().any(|d| d.state != State::Going);
        let mut head: Vec<Node<Asked>> = vec![layout::name("Downloads").fill()];
        if ended {
            head.push(layout::button("Clear", |a: &mut Asked| a.clear = true));
        }
        let mut body = vec![layout::row(head).height(30.0)];
        if self.downloads.list.is_empty() {
            body.push(layout::note("Nothing downloaded yet"));
        }
        body.extend(self.downloads.list.iter().take(SHOWN).map(|d| layout::custom(0.0, ROW - 4.0, move |ui, row, a: &mut Asked| one(ui, row, d, a))));
        let mut page = layout::column(body).gap(4.0).pad(8.0);
        let r = [w - width - 10.0, top + 6.0, width, page.measure(width, ui)];
        // a press elsewhere puts the list away (one that opened it this frame came from the menu, drawn after)
        if ui.click && !self.downloads.over(ui.mouse) && self.downloads.rect[2] > 0.0 && !ui.hit(self.downloads.button) {
            self.downloads.open = false;
            host.redraw = true;
            return;
        }
        ui.sheet(r, 14.0);
        let mut asked = Asked::default();
        page.show(ui, r[0], r[1], r[2], &mut asked);
        drop(page);
        self.downloads.rect = r;
        self.downloads.hot = asked.hot.take();
        if asked.clear {
            self.downloads.list.retain(|d| d.state == State::Going);
            host.redraw = true;
        }
        if let Some(p) = asked.look {
            self.look.show(memrium_quicklook::Source::path(p));
            host.redraw = true;
        }
        if let Some(n) = asked.cancel {
            self.tell(format_args!("cancel {n}"));
        }
    }
}

/// One file: its name, how far it is, and the button at its end.
fn one(ui: &mut Ui<'_>, row: [f32; 4], d: &One, a: &mut Asked) {
    let (ink, accent) = (ui.ink, ui.accent);
    let side = [row[0] + row[2] - 20.0, row[1] + row[3] / 2.0];
    let on_side = ui.hit([side[0] - 15.0, side[1] - 15.0, 30.0, 30.0]);
    let done = d.state == State::Done;
    let hov = done && ui.hit(row);
    widgets::list_row(ui, row, ui.corner(10.0), 0x7eb0_d000 + d.number as u64, hov, false);
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = fit(ui, &name, 13.0, false, row[2] - 60.0);
    ui.text_raw(row[0] + 10.0, row[1] + 21.0, &name, 13.0, false, ink, 0.95, Align::Left);
    let said = match &d.state {
        State::Going if d.part > 0.0 && d.part < 1.0 => format!("{:.0}% · {}", d.part * 100.0, size(d.bytes)),
        State::Going => chebrium::i18n::trf("Downloading · {}", &[size(d.bytes)]),
        State::Done => chebrium::i18n::trf("Done · {}", &[size(d.bytes)]),
        State::Failed(why) => why.clone(),
    };
    let said = fit(ui, &said, 11.5, false, row[2] - 60.0);
    ui.text_raw(row[0] + 10.0, row[1] + 39.0, &said, 11.5, false, ink, 0.55, Align::Left);
    if d.state == State::Going {
        ui.fill([row[0] + 10.0, row[1] + row[3] - 4.0, row[2] - 60.0, 3.0], 1.5, ink, 0.14);
        ui.fill([row[0] + 10.0, row[1] + row[3] - 4.0, ((row[2] - 60.0) * d.part).max(3.0), 3.0], 1.5, accent, 1.0);
        if round_button(ui, side[0], side[1], "x", Round::ink(28.0).glyph(14.0)) {
            a.cancel = Some(d.number);
        }
    } else if done {
        // (the eye, left of the folder: Quick Look; Space does it for the row under the pointer)
        if hov {
            a.hot = Some(d.path.clone());
        }
        if round_button(ui, side[0] - 30.0, side[1], "eye", Round::ink(28.0).glyph(15.0)) {
            a.look = Some(d.path.clone());
        } else if round_button(ui, side[0], side[1], "folder-open", Round::ink(28.0).glyph(15.0)) {
            let files = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("memrium_files"))).filter(|p| p.is_file()).unwrap_or_else(|| "memrium_files".into());
            d.path.parent().into_iter().for_each(|dir| start(files.clone(), dir));
        } else if hov && !on_side && !ui.hit([side[0] - 45.0, side[1] - 15.0, 30.0, 30.0]) && ui.click {
            start("xdg-open".into(), &d.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_from_start_to_end() {
        let mut d = Downloads::default();
        d.begun(1, "/tmp/a".into());
        d.begun(2, "/tmp/b".into());
        d.advanced(1, 0.5, 10);
        d.ended(1, None);
        d.ended(2, Some("no".into()));
        assert!(d.open && d.list[0].number == 2 && d.list[1].state == State::Done && d.list[1].bytes == 10);
        assert_eq!(size(1_500_000), "1.5 MB");
    }
}
