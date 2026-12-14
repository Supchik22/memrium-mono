//! Watching a part of a page (a price, a timetable): every half an hour the page is loaded unseen and the part read
//! again; when it says something else there is a notification, and the page goes to the phone. The browser has to run.

use crate::Web;
use chebrium::appmenu::Item;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const EVERY: u64 = 30 * 60;
const MOST: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Watch {
    pub number: u32,
    pub url: String,
    pub title: String,
    pub selector: String,
    pub text: String,
    /// when it was last looked at, seconds
    #[serde(default)]
    pub checked: u64,
}

#[derive(Default)]
pub struct Watches {
    pub list: Vec<Watch>,
    file: Option<PathBuf>,
    looked: Option<Instant>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Watches {
    pub fn open(dir: &std::path::Path) -> Watches {
        let file = dir.join("watches.json");
        let list = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Watches { list, file: Some(file), looked: None }
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let done = serde_json::to_vec(&self.list).map_err(std::io::Error::other).and_then(|b| std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(file)?.write_all(&b));
        if let Err(e) = done {
            eprintln!("memrium-web: the watched pages were not saved: {e}");
        }
    }

    /// `picked` is the engine's "selector<tab>text" of what is selected on `url`. False: nothing to watch there.
    pub fn add(&mut self, url: &str, title: &str, picked: &str) -> bool {
        let Some((selector, text)) = picked.split_once('\t').filter(|p| !p.0.is_empty() && !p.1.is_empty()) else { return false };
        self.list.retain(|w| !(w.url == url && w.selector == selector));
        if self.list.len() >= MOST {
            return false;
        }
        let number = self.list.iter().map(|w| w.number).max().unwrap_or(0) + 1;
        self.list.push(Watch { number, url: url.into(), title: title.into(), selector: selector.into(), text: text.into(), checked: now() });
        self.save();
        true
    }

    pub fn remove(&mut self, number: u32) {
        self.list.retain(|w| w.number != number);
        self.save();
    }

    /// Those to look at now, marked as looked at.
    pub fn due(&mut self, at: u64) -> Vec<Watch> {
        let due: Vec<Watch> = self.list.iter_mut().filter(|w| at >= w.checked + EVERY).map(|w| {
            w.checked = at;
            w.clone()
        }).collect();
        if !due.is_empty() {
            self.save();
        }
        due
    }

    /// What was read of watch `number`. The watch, when it is news.
    pub fn read(&mut self, number: u32, text: &str) -> Option<Watch> {
        let w = self.list.iter_mut().find(|w| w.number == number)?;
        // (an empty part is a page that did not fill it in, not news)
        if text.is_empty() || w.text == text {
            return None;
        }
        w.text = text.into();
        let news = w.clone();
        self.save();
        Some(news)
    }
}

fn notify(title: &str, body: &str) {
    let socket = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    memrium_core::fsops::spawn_own("notify-send", &["--app-name=Memrium Web".into(), "--".into(), title.into(), body.into()], &socket);
}

impl Web {
    /// Looks once a minute for the watches whose time has come.
    pub(crate) fn run_watches(&mut self) {
        if self.engine.is_none() || self.watches.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return;
        }
        self.watches.looked = Some(Instant::now());
        for w in self.watches.due(now()) {
            self.tell(format_args!("check {} {} {}", w.number, w.url, w.selector));
        }
    }

    pub(crate) fn watch_picked(&mut self, tab: u32, picked: &str) {
        let Some((url, title)) = self.tabs.get(tab).map(|t| (t.uri.clone(), t.title.clone())) else { return };
        if self.watches.add(&url, &title, picked) {
            notify(&chebrium::i18n::tr("Watching for changes"), &title);
        } else {
            notify(&chebrium::i18n::tr("Select the part of the page to watch first"), &title);
        }
    }

    pub(crate) fn watch_read(&mut self, number: u32, text: &str) {
        let Some(w) = self.watches.read(number, text) else { return };
        let title = chebrium::i18n::trf("Changed: {}", &[w.title.clone()]);
        notify(&title, &w.text);
        if self.phones.on {
            if let Some(desk) = &self.phones.desk {
                desk.send(&w.url, &title, None);
            }
        }
    }

    pub(crate) fn watch_menu(&self) -> Vec<Item> {
        use crate::cmd;
        let mut out = vec![Item::new(cmd::WATCH, "Watch the Selected Part")];
        if !self.watches.list.is_empty() {
            out.push(Item::sep());
            out.extend(self.watches.list.iter().map(|w| {
                let name = crate::named(&w.title, &w.url);
                Item::parent(&name, vec![Item::new(cmd::WATCH_OPEN + w.number, "Open the Page"), Item::new(cmd::WATCH_STOP + w.number, "Stop Watching")])
            }));
        }
        out
    }

    pub(crate) fn watch_command(&mut self, id: u32) -> bool {
        use crate::cmd;
        if id == cmd::WATCH {
            self.tell(format_args!("pick"));
        } else if (cmd::WATCH_OPEN..cmd::WATCH_STOP).contains(&id) {
            if let Some(url) = self.watches.list.iter().find(|w| w.number == id - cmd::WATCH_OPEN).map(|w| w.url.clone()) {
                self.new_tab(&url);
            }
        } else if (cmd::WATCH_STOP..cmd::WATCH_STOP + 10_000).contains(&id) {
            self.watches.remove(id - cmd::WATCH_STOP);
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_is_news() {
        let mut w = Watches::default();
        assert!(!w.add("https://a.org/", "A", ""));
        assert!(!w.add("https://a.org/", "A", "body\t"));
        assert!(w.add("https://a.org/", "A", "#price\t10 грн"));
        assert!(w.due(now()).is_empty());
        assert_eq!(w.due(now() + EVERY + 1).len(), 1);
        assert!(w.read(1, "10 грн").is_none() && w.read(1, "").is_none() && w.read(9, "x").is_none());
        assert_eq!(w.read(1, "8 грн").map(|x| x.text), Some("8 грн".into()));
        w.remove(1);
        assert!(w.list.is_empty());
    }
}
