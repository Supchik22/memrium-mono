//! `memrium_notes --quick`: a small window to jot something down (Super+Shift+N). What is typed is a note like any
//! other, saved as it is written; Esc or Ctrl+Enter closes the window. A window left empty makes no note.
//! With `--into <note>` (after something was saved from the browser) what is typed goes onto the end of that note.

use crate::editor::{Editor, KeyDone};
use crate::pics::Pics;
use crate::store::Store;
use chebrium::app::{App, Host, KeyEvent, Keysym, Modifiers, Waker};
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::input::{Key, KeyMods};
use chebrium::ui::Ui;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Quick {
    store: Store,
    pub ed: Editor,
    pub path: Option<PathBuf>,
    pics: Pics,
    /// when the unsaved text was last seen to change
    changed: Option<(Instant, String)>,
    /// the note added to, instead of a new one
    into: Option<Into_>,
}

struct Into_ {
    path: PathBuf,
    title: String,
    /// the last thing quoted there, shown above what is written
    quote: String,
    /// what this window has put at the end so far
    written: String,
}

impl Quick {
    pub fn new(root: PathBuf) -> Quick {
        let ed = Editor::new("", root.clone());
        Quick { store: Store::open(root), ed, path: None, pics: Pics::new(), changed: None, into: None }
    }

    /// A window that writes onto the end of a note.
    pub fn into(root: PathBuf, path: PathBuf) -> Quick {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let title = crate::store::title_and_preview(&text).0;
        let quote = text.lines().rev().filter_map(|l| l.strip_prefix('>')).map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string();
        let mut quick = Quick::new(root);
        quick.path = Some(path.clone());
        quick.into = Some(Into_ { path, title, quote, written: String::new() });
        quick
    }

    pub fn save(&mut self) {
        if !self.ed.dirty {
            return;
        }
        let text = self.ed.text();
        if let Some(into) = &mut self.into {
            // (read anew each time: more may have been quoted meanwhile)
            let Ok(old) = std::fs::read_to_string(&into.path) else { return };
            let new = if text.trim().is_empty() { String::new() } else { format!("\n\n{}", text.trim_end()) };
            let whole = if !into.written.is_empty() && old.contains(&into.written) {
                old.replacen(&into.written, &new, 1)
            } else {
                format!("{}{new}\n", old.trim_end())
            };
            if std::fs::write(&into.path, whole).is_ok() {
                into.written = new;
                self.ed.dirty = false;
            }
            return;
        }
        if self.path.is_none() {
            if text.trim().is_empty() {
                return;
            }
            self.path = self.store.create("").ok();
        }
        let Some(path) = &self.path else { return };
        if let Ok(p) = self.store.save(path, &text) {
            self.path = Some(p);
            self.ed.dirty = false;
        }
    }
}

/// A line cut to about the width it has.
fn short(s: &str, width: f32) -> String {
    let most = (width / 7.0).max(8.0) as usize;
    if s.chars().count() <= most {
        s.to_string()
    } else {
        s.chars().take(most - 1).collect::<String>() + "…"
    }
}

impl App for Quick {
    fn start(&mut self, waker: Waker) {
        self.pics.connect(waker);
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        chrome::resize_borders(ui, host, size);
        let [w, h] = size;
        let (ink, dark) = (ui.ink, ui.dark);
        ui.fill([0.0, 0.0, w, h], 0.0, if dark { [0.13, 0.13, 0.14] } else { [0.915, 0.918, 0.928] }, 1.0);
        let mut top = chrome::titlebar(ui, host, w, "Quick Note");
        let _ = self.pics.poll();
        let mut hint = "Write something. Esc closes.";
        if let Some(into) = &self.into {
            hint = "Saved. Add your own words, or press Esc.";
            let accent = ui.accent;
            ui.text(18.0, top + 18.0, &short(&into.title, w - 36.0), 13.0, true, ink, 0.85, Align::Left);
            top += 28.0;
            if !into.quote.is_empty() {
                ui.fill([18.0, top + 3.0, 3.0, 18.0], 1.5, accent, 1.0);
                ui.text(28.0, top + 17.0, &short(&into.quote, w - 46.0), 12.0, false, ink, 0.6, Align::Left);
                top += 28.0;
            }
        }
        let area = [0.0, top, w, h - top];
        if self.ed.text().is_empty() {
            ui.text(w / 2.0, top + (h - top) / 2.0, hint, 13.0, false, ink, 0.4, Align::Center);
        }
        let _ = self.ed.draw(ui, area, &mut self.pics, true, "");
        // written after a short pause, and when the window goes
        if self.ed.dirty {
            let text = self.ed.text();
            match &self.changed {
                Some((at, seen)) if *seen == text => {
                    if at.elapsed() > Duration::from_millis(700) {
                        self.save();
                    }
                }
                _ => self.changed = Some((Instant::now(), text)),
            }
            host.redraw = true;
        }
        if host.quit {
            self.ed.settle_reminder();
            self.save();
        }
    }

    fn raw_key(&mut self, ev: &KeyEvent, m: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        host.redraw = true;
        if ev.keysym == Keysym::Escape || m.ctrl && matches!(ev.keysym, Keysym::Return | Keysym::KP_Enter) {
            self.ed.settle_reminder();
            self.save();
            host.quit = true;
            return true;
        }
        match self.ed.key(ev, m) {
            KeyDone::Done => true,
            KeyDone::Copy(t) => {
                host.copy = Some(t);
                true
            }
            KeyDone::Paste => {
                let got = std::process::Command::new("timeout").args(["1", "wl-paste", "-n", "-t", "text"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
                if let Ok(o) = got {
                    self.ed.insert(&String::from_utf8_lossy(&o.stdout));
                }
                true
            }
            KeyDone::Ignored => false,
        }
    }

    fn key(&mut self, _key: Key, _mods: KeyMods, _host: &mut Host) {}
}
