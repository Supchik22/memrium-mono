//! What the browser keeps: visited pages, bookmarks and the open tabs, as JSON in the data folder. Every record carries
//! the time of its last change, and a removed bookmark stays as removed, so that two devices can merge their copies.

// (the records are shared with the phone browser and the Link daemon)
pub use memrium_web_core::{Bookmark, Saved, Sent, Session, Visited};
use memrium_web_core::{desk::Desk, merge, KEPT};
use serde::Serialize;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A page that renames itself all the time is not a reason to write all the time.
const REST: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Store {
    dir: Option<PathBuf>,
    pub history: Vec<Visited>,
    pub bookmarks: Vec<Bookmark>,
    /// the tabs as on disk
    pub session: Session,
    /// held while this is the window that keeps the tabs (a second window leaves them alone)
    lock: Option<std::fs::File>,
    unsaved: bool,
    written: Option<Instant>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = std::fs::read(path) else { return T::default() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        // kept aside rather than written over
        eprintln!("memrium_web: {}: {e}", path.display());
        let _ = std::fs::rename(path, path.with_extension("broken"));
        T::default()
    })
}

/// False when it could not be saved.
fn write<T: Serialize>(path: &Path, value: &T) -> bool {
    let tmp = path.with_extension("new");
    let done = serde_json::to_vec(value).map_err(std::io::Error::other).and_then(|bytes| {
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?.write_all(&bytes)?;
        std::fs::rename(&tmp, path)
    });
    if let Err(e) = &done {
        eprintln!("memrium_web: cannot save {}: {e}", path.display());
    }
    done.is_ok()
}

/// Pages worth remembering.
fn kept(url: &str) -> bool {
    ["http://", "https://", "file://"].iter().any(|s| url.starts_with(s))
}

impl Store {
    pub fn open(dir: &Path) -> Store {
        let _ = std::fs::create_dir_all(dir);
        let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(dir.join("session.lock")).ok().filter(|f| {
            // SAFETY: a descriptor we hold open
            unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
        });
        let session = if lock.is_some() { read(&dir.join("session.json")) } else { Session::default() };
        Store { dir: Some(dir.to_path_buf()), history: read(&dir.join("history.json")), bookmarks: read(&dir.join("bookmarks.json")), session, lock, ..Default::default() }
    }

    /// The first window: the one whose tabs are kept.
    pub fn keeps_session(&self) -> bool {
        self.lock.is_some()
    }

    pub fn visit(&mut self, url: &str) {
        if !kept(url) {
            return;
        }
        match self.history.iter_mut().find(|v| v.url == url) {
            Some(v) => {
                v.visits += 1;
                v.last = now();
            }
            None => self.history.push(Visited { url: url.into(), title: String::new(), last: now(), visits: 1 }),
        }
        if self.history.len() > KEPT {
            self.history.sort_by_key(|v| std::cmp::Reverse(v.last));
            self.history.truncate(KEPT * 9 / 10);
        }
        self.unsaved = true;
    }

    pub fn titled(&mut self, url: &str, title: &str) {
        if let Some(v) = self.history.iter_mut().find(|v| v.url == url && v.title != title && !title.is_empty()) {
            v.title = title.into();
            self.unsaved = true;
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.unsaved = true;
        self.written = None;
        self.flush(false);
    }

    /// The places in `history` of the pages visited last, newest first.
    pub fn recent(&self, n: usize) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.history.len()).collect();
        all.sort_by_key(|&i| std::cmp::Reverse(self.history[i].last));
        all.truncate(n);
        all
    }

    pub fn bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| !b.removed && b.url == url)
    }

    pub fn toggle_bookmark(&mut self, url: &str, title: &str) {
        if !kept(url) {
            return;
        }
        match self.bookmarks.iter_mut().find(|b| b.url == url) {
            Some(b) => {
                b.removed = !b.removed;
                b.changed = merge::change_time(now(), b.changed);
                b.title = title.into();
            }
            None => self.bookmarks.push(Bookmark { url: url.into(), title: title.into(), changed: now(), removed: false }),
        }
        if let Some(dir) = &self.dir {
            write(&dir.join("bookmarks.json"), &self.bookmarks);
        }
    }

    /// Takes in what the Link daemon brought from the phone (only the window that keeps the tabs does, so that a
    /// page sent here opens once); the pages to open.
    pub fn absorb(&mut self, desk: &Desk) -> Vec<Sent> {
        if self.lock.is_none() {
            return Vec::new();
        }
        let mut sends = Vec::new();
        let taken = desk.take_inbox(|inbox| {
            let mut saved = true;
            if merge::bookmarks(&mut self.bookmarks, &inbox.bookmarks) {
                saved = self.dir.as_ref().is_some_and(|d| write(&d.join("bookmarks.json"), &self.bookmarks));
            }
            if merge::history(&mut self.history, &inbox.history, desk.cleared()) {
                saved &= self.dir.as_ref().is_some_and(|d| write(&d.join("history.json"), &self.history));
            }
            if saved {
                sends = inbox.sends.clone();
            }
            saved
        });
        if let Err(e) = taken {
            eprintln!("memrium_web: sync: {e}");
        }
        sends
    }

    pub fn keep_session(&mut self, session: Session) {
        if self.lock.is_none() || session == self.session {
            return;
        }
        self.session = session;
        if let Some(dir) = &self.dir {
            write(&dir.join("session.json"), &self.session);
        }
    }

    /// Writes the history if it changed; `rested`: only when the last writing was a while ago.
    pub fn flush(&mut self, rested: bool) {
        if !self.unsaved || rested && self.written.is_some_and(|t| t.elapsed() < REST) {
            return;
        }
        if let Some(dir) = &self.dir {
            write(&dir.join("history.json"), &self.history);
        }
        self.unsaved = false;
        self.written = Some(Instant::now());
    }

    /// Pages for what is being typed: every word in the address or the title; bookmarks first, then the most visited.
    pub fn suggest(&self, typed: &str, n: usize) -> Vec<(String, String, bool)> {
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let fits = |url: &str, title: &str| {
            let (u, t) = (url.to_lowercase(), title.to_lowercase());
            words.iter().all(|w| u.contains(w) || t.contains(w))
        };
        let mut out: Vec<(String, String, bool)> = self.bookmarks.iter().filter(|b| !b.removed && fits(&b.url, &b.title)).take(n).map(|b| (b.url.clone(), b.title.clone(), true)).collect();
        let mut seen: Vec<&Visited> = self.history.iter().filter(|v| fits(&v.url, &v.title) && !self.bookmarked(&v.url)).collect();
        seen.sort_by_key(|v| std::cmp::Reverse((v.visits, v.last)));
        out.extend(seen.into_iter().take(n - out.len()).map(|v| (v.url.clone(), v.title.clone(), false)));
        out
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.flush(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_found_again() {
        let dir = std::env::temp_dir().join(format!("memrium-web-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        {
            let mut s = Store::open(&dir);
            s.visit("about:blank");
            s.visit("https://nixos.org/");
            s.visit("https://example.com/");
            s.visit("https://example.com/");
            s.titled("https://nixos.org/", "NixOS");
            s.toggle_bookmark("https://nixos.org/", "NixOS");
            s.keep_session(Session { current: 0, tabs: vec![Saved { url: "https://nixos.org/".into(), title: "NixOS".into(), desk: None }] });
            // a second window has no say about the tabs
            let mut other = Store::open(&dir);
            assert!(other.session.tabs.is_empty());
            other.keep_session(Session::default());
        }
        let mut s = Store::open(&dir);
        assert_eq!(s.history.len(), 2);
        assert_eq!(s.session.tabs[0].title, "NixOS");
        assert!(s.bookmarked("https://nixos.org/"));
        assert_eq!(s.suggest("o", 6)[0], ("https://nixos.org/".into(), "NixOS".into(), true));
        assert_eq!(s.suggest("exam com", 6).len(), 1);
        s.toggle_bookmark("https://nixos.org/", "NixOS");
        assert!(!s.bookmarked("https://nixos.org/") && s.bookmarks.len() == 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_phone_sent_is_taken_in_once_by_the_first_window() {
        let dir = std::env::temp_dir().join(format!("memrium-web-absorb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let desk = Desk::new(&dir);
        desk.set_on(true).unwrap();
        std::fs::write(
            dir.join("sync/inbox.json"),
            r#"{"bookmarks":[{"url":"https://m.example/","title":"M","changed":5}],"history":[{"url":"https://h.example/","last":5,"visits":2}],"sends":[{"id":"ab","url":"https://s.example/"}]}"#,
        )
        .unwrap();
        let mut first = Store::open(&dir);
        let mut second = Store::open(&dir);
        assert!(second.absorb(&desk).is_empty() && second.history.is_empty());
        assert_eq!(first.absorb(&desk)[0].url, "https://s.example/");
        assert!(first.bookmarked("https://m.example/") && first.history.len() == 1);
        assert!(first.absorb(&desk).is_empty() && !dir.join("sync/inbox.json").exists());
        drop((first, second));
        assert_eq!(Store::open(&dir).history[0].visits, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
