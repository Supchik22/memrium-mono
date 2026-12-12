//! What Notes has of the page shown: its saved passages are marked on the page, and a corner of the note peeks out at
//! the lower right. A press on it opens the note in Notes; its cross puts it away for this page.

use crate::Web;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::ui::{Cursor, Ui};
use memrium_core::notes::{self, Page};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Noted {
    /// the page looked up: (tab, address, still loading)
    seen: Option<(u32, String, bool)>,
    found: Option<Page>,
    /// the address whose corner was put away
    away: String,
    /// where the corner is, while shown
    rect: Option<[f32; 4]>,
    /// the small windows of Notes this browser opened
    windows: Vec<(PathBuf, Child)>,
}

impl Noted {
    pub fn over(&self, p: [f32; 2]) -> bool {
        self.rect.is_some_and(|r| p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3])
    }

    pub fn look_again(&mut self) {
        self.seen = None;
    }

    /// The small window for one's own words about what was just saved; one for a note at a time.
    pub fn write_into(&mut self, note: &Path) {
        self.windows.retain_mut(|(_, c)| matches!(c.try_wait(), Ok(None)));
        if cfg!(test) || self.windows.iter().any(|(p, _)| p == note) {
            return;
        }
        if let Ok(c) = notes_program().arg("--quick").arg("--into").arg(note).spawn() {
            self.windows.push((note.to_path_buf(), c));
        }
    }
}

/// Notes as built beside this browser, else the installed one.
fn notes_program() -> Command {
    let near = std::env::current_exe().ok().map(|e| e.with_file_name("memrium_notes")).filter(|p| p.is_file());
    let mut c = Command::new(near.unwrap_or_else(|| "memrium_notes".into()));
    c.stdin(Stdio::null());
    c
}

fn cut(s: &str, most: usize) -> (String, &str) {
    if s.chars().count() <= most {
        return (s.to_string(), "");
    }
    let end = s.char_indices().nth(most).map_or(s.len(), |c| c.0);
    // at a blank, when there is one near
    let at = s[..end].rfind(' ').filter(|&i| i > end / 2).unwrap_or(end);
    (s[..at].to_string(), s[at..].trim_start())
}

impl Web {
    pub(crate) fn noted_card(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let now = self.tabs.peek().filter(|t| t.own.is_none()).map(|t| (t.id, t.uri.clone(), t.loading));
        if now != self.noted.seen {
            let had = self.noted.found.as_ref().is_some_and(|f| !f.quotes.is_empty());
            self.noted.found = now.as_ref().and_then(|n| notes::of_page(&n.1));
            // marked once the page is all there
            if now.as_ref().is_some_and(|n| !n.2) {
                let quotes = self.noted.found.as_ref().map(|f| f.quotes.clone()).unwrap_or_default();
                if had || !quotes.is_empty() {
                    if let Ok(list) = serde_json::to_string(&quotes) {
                        self.tell(format_args!("quotes {list}"));
                    }
                }
            }
            self.noted.seen = now.clone();
        }
        self.noted.rect = None;
        let (Some(page), Some((_, url, _))) = (self.noted.found.clone(), now) else { return };
        if self.noted.away == url || self.page_full {
            return;
        }
        let r = [size[0] - 252.0, size[1] - 100.0, 232.0, 84.0];
        self.noted.rect = Some(r);
        let hot = self.noted.over(ui.mouse);
        let r = [r[0], r[1] - if hot { 4.0 } else { 0.0 }, r[2], r[3]];
        let dark = ui.dark;
        let (paper, ink) = if dark { ([0.17, 0.17, 0.19], [0.94, 0.94, 0.95]) } else { ([1.0, 0.995, 0.98], [0.12, 0.12, 0.14]) };
        ui.fill([r[0] - 1.0, r[1] + 3.0, r[2] + 2.0, r[3] + 1.0], 13.0, [0.0; 3], if hot { 0.28 } else { 0.18 });
        ui.fill(r, 12.0, paper, 1.0);
        ui.fill([r[0] + 14.0, r[1] + 11.0, 22.0, 4.0], 2.0, [1.0, 0.77, 0.0], 1.0);
        ui.text(r[0] + 14.0, r[1] + 34.0, &cut(&page.title, 28).0, 13.0, true, ink, 0.95, Align::Left);
        let words = page.quotes.last().map_or("In your notes", String::as_str);
        let (first, rest) = cut(words, 32);
        ui.text(r[0] + 14.0, r[1] + 54.0, &first, 11.5, false, ink, 0.6, Align::Left);
        let (second, more) = cut(rest, 31);
        if !second.is_empty() {
            ui.text(r[0] + 14.0, r[1] + 70.0, &format!("{second}{}", if more.is_empty() { "" } else { "…" }), 11.5, false, ink, 0.6, Align::Left);
        }
        let cross = [r[0] + r[2] - 16.0, r[1] + 15.0];
        let on_cross = (ui.mouse[0] - cross[0]).hypot(ui.mouse[1] - cross[1]) < 10.0;
        if hot {
            ui.fill([cross[0] - 9.0, cross[1] - 9.0, 18.0, 18.0], 9.0, ink, if on_cross { 0.18 } else { 0.08 });
            ui.glyph(cross[0], cross[1], 10.0, "x", ink, 0.8);
            ui.want_cursor(Cursor::Pointer);
        }
        if ui.click && hot {
            ui.click = false;
            if on_cross {
                self.noted.away = url;
            } else if let Err(e) = notes_program().arg("--open").arg(&page.path).spawn() {
                self.notice = Some((format!("Could not open Notes: {e}"), std::time::Instant::now()));
            }
            host.redraw = true;
        }
    }
}
