//! A program's README, from its GitHub page, shown in its card (drawn by `chebrium::markdown`).
//!
//! Nothing is fetched until the person opens it: the card shows a row, and GitHub is asked only after a press on it.
//! The text comes from `raw.githubusercontent.com`; pictures it names are fetched like screenshots (a badge in an
//! SVG is not drawn; its description is shown).

use crate::source::Msg;
use crate::PackagesApp;
use chebrium::app::{Host, Waker};
use chebrium::draw::Align;
use chebrium::markdown::MarkdownView;
use chebrium::ui::{Cursor, Ui};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

/// Where a README is in its life.
pub enum State {
    Loading,
    Ready(Box<MarkdownView>),
    Missing,
}

#[derive(Default)]
pub struct Readmes {
    pub states: HashMap<String, State>,
    /// the repositories whose README is opened in their card
    pub open: HashSet<String>,
}

/// `owner/repo` of a GitHub address (`https://github.com/owner/repo/…`, `github:owner/repo`).
pub fn repo_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("github:").or_else(|| {
        let u = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
        u.strip_prefix("www.").unwrap_or(u).strip_prefix("github.com/")
    })?;
    let mut parts = rest.split(['/', '?', '#']);
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (word(owner) && word(name) && !matches!(owner, "sponsors" | "orgs" | "topics" | "marketplace")).then(|| format!("{owner}/{name}"))
}

fn raw_base(repo: &str) -> String {
    format!("https://raw.githubusercontent.com/{repo}/HEAD/")
}

/// The address of a picture a README names: full ones as they are, others from the repository.
pub fn resolve(repo: &str, url: &str) -> Option<String> {
    let url = url.trim();
    if url.starts_with("https://") || url.starts_with("http://") {
        return Some(url.to_string());
    }
    if url.starts_with("//") {
        return Some(format!("https:{url}"));
    }
    if url.is_empty() || url.starts_with("data:") || url.starts_with('#') || url.contains(':') {
        return None;
    }
    let path = url.trim_start_matches("./").trim_start_matches('/');
    Some(format!("{}{}", raw_base(repo), path.split(['?', '#']).next().unwrap_or(path)))
}

/// Not worth fetching: vector badges and counters that a picture of cannot be made here.
fn skippable(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.split(['?', '#']).next().is_some_and(|p| p.ends_with(".svg")) || u.contains("shields.io") || u.contains("badge") || u.contains("github.com/") && u.contains("/workflows/")
}

/// Fetches the README of `repo` on a thread: `Msg::Readme(repo, text)`, None when there is none.
pub fn fetch(repo: String, tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let mut found = None;
        for name in ["README.md", "readme.md", "Readme.md", "README.markdown", "README"] {
            let out = Command::new("curl").args(["-sSfL", "--max-time", "20", "--max-filesize", "600000", "-A", "MemriumPackages/0.1"]).arg(format!("{}{name}", raw_base(&repo))).stdin(Stdio::null()).stderr(Stdio::null()).output();
            if let Some(o) = out.ok().filter(|o| o.status.success() && !o.stdout.is_empty()) {
                found = Some(String::from_utf8_lossy(&o.stdout).into_owned());
                break;
            }
        }
        let _ = tx.send(Msg::Readme(repo, found));
        if let Some(w) = waker {
            w.wake();
        }
    });
}

impl PackagesApp {
    /// What came of a fetch.
    pub fn readme_arrived(&mut self, repo: String, text: Option<String>) {
        let state = match text {
            Some(t) => {
                let mut view = MarkdownView::new(&t);
                view.set_size(13.0);
                State::Ready(Box::new(view))
            }
            None => State::Missing,
        };
        self.readmes.states.insert(repo, state);
    }

    /// The README of `repo` in a card: a row that opens it, then the text. `y` is where it starts on the screen,
    /// `view` the part of the screen that shows (top, bottom). Gives how tall it came out, and where inside the card's
    /// content a `#link` of the README leads (from `y`), if one was pressed.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_readme(&mut self, ui: &mut Ui<'_>, repo: &str, x: f32, cw: f32, y: f32, view: [f32; 2], host: &mut Host) -> (f32, Option<f32>) {
        let (ink, accent) = (ui.ink, ui.accent);
        let open = self.readmes.open.contains(repo);
        let head = [x, y, cw, 40.0];
        let hov = ui.hit(head);
        let wash = ui.ease(0x7d00_0010, if hov { 1.0 } else { 0.0 }, 22.0);
        ui.fill(head, 12.0, accent, 0.10 + 0.08 * wash);
        ui.glyph(head[0] + 20.0, head[1] + 20.0, 16.0, "file-text", accent, 1.0);
        ui.text_raw(head[0] + 40.0, head[1] + 18.0, "README", 13.0, true, ink, 0.95, Align::Left);
        let sub = match self.readmes.states.get(repo) {
            _ if !open => chebrium::i18n::tr("Fetched from GitHub when you open it").into_owned(),
            Some(State::Loading) => chebrium::i18n::tr("Fetching…").into_owned(),
            Some(State::Missing) => chebrium::i18n::tr("This repository has none").into_owned(),
            _ => format!("github.com/{repo}"),
        };
        ui.text_raw(head[0] + 40.0, head[1] + 33.0, &sub, 11.0, false, ink, 0.55, Align::Left);
        ui.glyph(head[0] + head[2] - 18.0, head[1] + 20.0, 14.0, if open { "chevron-up" } else { "chevron-down" }, ink, 0.6);
        if hov {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                if open {
                    self.readmes.open.remove(repo);
                } else {
                    self.readmes.open.insert(repo.to_string());
                    if !self.readmes.states.contains_key(repo) {
                        self.readmes.states.insert(repo.to_string(), State::Loading);
                        fetch(repo.to_string(), self.tx.clone(), self.waker.clone());
                    }
                }
                host.redraw = true;
            }
        }
        let mut h = 40.0;
        if !open {
            return (h, None);
        }
        let shots = &mut self.shots;
        let Some(state) = self.readmes.states.get_mut(repo) else { return (h, None) };
        match state {
            State::Loading => host.redraw = true,
            State::Missing => {}
            State::Ready(md) => {
                for url in md.images_wanted() {
                    if let Some(full) = resolve(repo, &url).filter(|u| !skippable(u)) {
                        if let Some(pic) = shots.get(&full) {
                            md.set_image(&url, pic);
                        }
                    }
                }
                h += 14.0;
                let height = md.height(ui, cw);
                let clicked = md.draw(ui, x, y + h, cw, view);
                h += height;
                let mut jump = None;
                match clicked {
                    Some(url) => match url.strip_prefix('#') {
                        Some(name) => jump = md.anchor(name).map(|a| h - height + a),
                        None if url.starts_with("http://") || url.starts_with("https://") => {
                            let _ = Command::new("xdg-open").arg(&url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
                        }
                        None => {}
                    },
                    None => {}
                }
                return (h + 8.0, jump.map(|j| j + 0.0));
            }
        }
        (h, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repositories_are_read_from_addresses() {
        assert_eq!(repo_of("https://github.com/Owner/Repo").as_deref(), Some("Owner/Repo"));
        assert_eq!(repo_of("http://www.github.com/o/r.git").as_deref(), Some("o/r"));
        assert_eq!(repo_of("https://github.com/o/r/tree/main/docs#x").as_deref(), Some("o/r"));
        assert_eq!(repo_of("github:o/r").as_deref(), Some("o/r"));
        assert_eq!(repo_of("https://github.com/sponsors/x"), None);
        assert_eq!(repo_of("https://github.com/o"), None);
        assert_eq!(repo_of("https://example.com/o/r"), None);
        assert_eq!(repo_of("https://github.com/o/r r"), None);
    }

    #[test]
    fn pictures_are_found_in_the_repository() {
        assert_eq!(resolve("o/r", "docs/a.png").as_deref(), Some("https://raw.githubusercontent.com/o/r/HEAD/docs/a.png"));
        assert_eq!(resolve("o/r", "./a.png?raw=true").as_deref(), Some("https://raw.githubusercontent.com/o/r/HEAD/a.png"));
        assert_eq!(resolve("o/r", "https://x.org/a.png").as_deref(), Some("https://x.org/a.png"));
        assert_eq!(resolve("o/r", "data:image/png;base64,AA"), None);
        assert!(skippable("https://img.shields.io/x.png") && skippable("https://x.org/a.SVG?x=1") && !skippable("https://x.org/a.png"));
    }
}
