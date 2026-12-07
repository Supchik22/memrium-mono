//! What a page waits for from the user: the answer to a script's alert, confirm or prompt (drawn over the page), and the
//! files for an upload (asked of the file manager's dialog).

use crate::engine::escape;
use crate::look::Colors;
use crate::Web;
use chebrium::app::{Host, Waker};
use chebrium::draw::Align;
use chebrium::ui::Ui;
use chebrium::widgets::fit;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

const FIELD: &str = "web-prompt";

struct Question {
    tab: u32,
    number: u32,
    kind: String,
    text: String,
    /// what a prompt's field holds
    answer: String,
}

#[derive(Default)]
pub struct Asked {
    list: Vec<Question>,
    defaults: Vec<(u32, String)>,
    /// Enter or Esc, waiting for the next frame
    pub key: Option<bool>,
    /// the prompt whose field has been given the keyboard
    focused: u32,
    /// files wanted (several, of these types), and the dialog under way
    wanted: Option<(bool, Vec<String>)>,
    dialog: Option<Receiver<Vec<PathBuf>>>,
    pub waker: Option<Waker>,
}

impl Asked {
    pub fn starts_with(&mut self, number: u32, text: String) {
        self.defaults.push((number, text));
    }

    pub fn put(&mut self, tab: u32, number: u32, kind: &str, text: String) {
        let answer = self.defaults.iter().position(|d| d.0 == number).map(|i| self.defaults.remove(i).1).unwrap_or_default();
        self.list.push(Question { tab, number, kind: kind.into(), text, answer });
    }

    /// The questions of a tab are gone; returns their numbers.
    pub fn forget(&mut self, tab: u32) -> Vec<u32> {
        let gone = self.list.iter().filter(|q| q.tab == tab).map(|q| q.number).collect();
        self.list.retain(|q| q.tab != tab);
        gone
    }

    pub fn files(&mut self, _tab: u32, multiple: bool, types: Vec<String>) {
        self.wanted = Some((multiple, types));
    }

    /// Starts the file dialog for what is wanted, one at a time.
    pub fn open_chooser(&mut self) {
        if self.dialog.is_some() {
            // (the engine keeps the newest request only: the dialog on the screen answers it)
            self.wanted = None;
            return;
        }
        let (Some((multiple, types)), Some(waker)) = (self.wanted.take(), self.waker.clone()) else { return };
        let (tx, rx) = channel();
        let args = chooser_args(multiple, &types);
        std::thread::spawn(move || {
            let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("memrium_files"))).filter(|p| p.is_file());
            let run = Command::new(near.unwrap_or_else(|| "memrium_files".into())).args(args).stdin(Stdio::null()).stderr(Stdio::inherit()).output();
            let paths = match run {
                Ok(out) => chosen_paths(&String::from_utf8_lossy(&out.stdout)),
                Err(e) => {
                    eprintln!("memrium_web: no file dialog: {e}");
                    Vec::new()
                }
            };
            let _ = tx.send(paths);
            waker.wake();
        });
        self.dialog = Some(rx);
    }

    /// The line for the engine, once the file dialog is done.
    pub fn chosen(&mut self) -> Option<String> {
        let paths = match self.dialog.as_ref()?.try_recv() {
            Ok(p) => p,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.dialog = None;
        let mut line = "chosen".to_string();
        for p in paths.iter().filter_map(|p| p.to_str()).filter(|p| !p.contains(['\t', '\n'])) {
            line.push('\t');
            line.push_str(p);
        }
        Some(line)
    }
}

fn chooser_args(multiple: bool, types: &[String]) -> Vec<String> {
    let mut args: Vec<String> = ["--choose", "open", "--title", if multiple { "Choose Files" } else { "Choose a File" }].map(String::from).to_vec();
    if multiple {
        args.push("--multiple".into());
    }
    if !types.is_empty() {
        let wanted: String = types.iter().map(|t| format!("\x1fm:{t}")).collect();
        args.extend(["--filter".into(), format!("Accepted by the page{wanted}"), "--filter".into(), "All files\x1fg:*".into()]);
    }
    args
}

/// The dialog answers with one line of JSON: `{"paths": […]}`.
fn chosen_paths(said: &str) -> Vec<PathBuf> {
    let json: Option<serde_json::Value> = said.lines().rev().find(|l| l.starts_with('{')).and_then(|l| serde_json::from_str(l).ok());
    json.as_ref().and_then(|j| j["paths"].as_array()).map_or_else(Vec::new, |a| a.iter().filter_map(|p| p.as_str().map(PathBuf::from)).collect())
}

/// `text` in lines no wider than `width`, `most` of them at most.
fn wrap(ui: &mut Ui<'_>, text: &str, size: f32, width: f32, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && ui.measure_raw(&longer, size, false) > width {
                out.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = longer;
            }
            if out.len() > most {
                break;
            }
        }
        out.push(line);
        if out.len() > most {
            break;
        }
    }
    if out.len() > most {
        out.truncate(most);
        out.last_mut().into_iter().for_each(|l| l.push('…'));
    }
    out.into_iter().map(|l| fit(ui, &l, size, false, width)).collect()
}

fn site(url: &str) -> &str {
    match url.split_once("://") {
        Some(("file", _)) | None => "This page",
        Some((_, rest)) => rest.split(['/', '?', '#']).next().filter(|h| !h.is_empty()).unwrap_or("This page"),
    }
}

impl Web {
    /// Whether the page in front waits for an answer (`true`: it wants a text typed).
    pub(crate) fn asked_here(&self) -> Option<bool> {
        let t = self.tabs.peek().filter(|t| t.own.is_none())?;
        self.asked.list.iter().find(|q| q.tab == t.id).map(|q| q.kind == "prompt")
    }

    pub(crate) fn script_question(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, c: Colors, host: &mut Host) {
        let key = self.asked.key.take();
        let Some((tab, from)) = self.tabs.peek().filter(|t| t.own.is_none()).map(|t| (t.id, site(&t.uri).to_string())) else { return };
        let Some(at) = self.asked.list.iter().position(|q| q.tab == tab) else { return };
        let ink = ui.ink;
        let width = 440.0f32.min(w - 24.0);
        let (kind, number, text) = (self.asked.list[at].kind.clone(), self.asked.list[at].number, self.asked.list[at].text.clone());
        let (leave, prompt) = (kind == "leave", kind == "prompt");
        let lines = wrap(ui, &text, 13.5, width - 40.0, 8);
        let height = 54.0 + lines.len() as f32 * 20.0 + if prompt { 46.0 } else { 0.0 } + 58.0;
        let r = [((w - width) / 2.0).round(), top + 24.0, width, height];
        ui.fill(self.page, 0.0, [0.0; 3], 0.35);
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 17.0, ink, 0.2);
        ui.fill(r, 16.0, c.bar, 1.0);
        let title = if leave { "Leave this page?".to_string() } else { format!("{from} says") };
        let title = fit(ui, &title, 15.0, true, width - 40.0);
        ui.text_raw(r[0] + 20.0, r[1] + 32.0, &title, 15.0, true, ink, 0.95, Align::Left);
        let mut y = r[1] + 62.0;
        for line in &lines {
            ui.text_raw(r[0] + 20.0, y, line, 13.5, false, ink, 0.82, Align::Left);
            y += 20.0;
        }
        if prompt {
            if self.asked.focused != number {
                self.asked.focused = number;
                ui.begin_edit(FIELD, &self.asked.list[at].answer);
            }
            let mut value = self.asked.list[at].answer.clone();
            ui.text_field([r[0] + 20.0, y - 4.0, width - 40.0, 34.0], FIELD, &mut value);
            if let Some(typed) = ui.edit_text(FIELD) {
                value = typed.to_string();
            }
            self.asked.list[at].answer = value;
        }
        let by = r[1] + r[3] - 46.0;
        let mut decided = key;
        if ui.button([r[0] + width - 112.0, by, 92.0, 32.0], if leave { "Leave" } else { "OK" }, true) {
            decided = Some(true);
        }
        if kind != "alert" && ui.button([r[0] + width - 212.0, by, 92.0, 32.0], if leave { "Stay" } else { "Cancel" }, false) {
            decided = Some(false);
        }
        if let Some(yes) = decided {
            let q = self.asked.list.remove(at);
            if prompt {
                ui.end_edit();
            }
            self.tell(format_args!("answer {} {} {}", q.number, u8::from(yes), escape(&q.answer)));
            ui.click = false;
            host.redraw = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_dialog_is_asked_and_heard() {
        assert_eq!(chooser_args(false, &[]), ["--choose", "open", "--title", "Choose a File"]);
        assert!(chooser_args(true, &["image/*".into()]).contains(&"Accepted by the page\x1fm:image/*".into()));
        assert_eq!(chosen_paths("noise\n{\"paths\":[\"/a b\"],\"filter\":0}\n"), [PathBuf::from("/a b")]);
        assert!(chosen_paths("").is_empty());
    }

    #[test]
    fn who_asks() {
        assert_eq!(site("https://example.com/a?b"), "example.com");
        assert_eq!(site("file:///tmp/x.html"), "This page");
    }
}
