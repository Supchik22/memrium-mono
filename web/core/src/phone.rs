//! The phone browser's store: the same history and bookmark records as on the computer, the open tabs, and its side of
//! the sync. The Android screens ask it through [`Phone::call`] (JSON in, JSON out); the Link service asks
//! [`Phone::answer`]. Both live in one process and share one `Phone`.
//!
//! Sync is off until switched on in the browser's settings: the file `sync-on` is that switch, looked at on every
//! exchange, so turning it off counts at once.

use crate::files::{read, read_or_keep_aside, write};
use crate::merge;
use crate::model::{acceptable, clean_title, now, random_id, Bookmark, Saved, Sent, Session, Visited};
use crate::wire::{Known, Message, BUDGET, MAX_SENDS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

const SEEN: usize = 500;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct SyncState {
    /// the computer's name and open tabs, as last heard
    computer: String,
    tabs: Vec<Saved>,
    heard: u64,
    /// pages waiting to be taken by the computer
    outbox: Vec<Sent>,
    /// pages the computer sent that the browser has not opened yet
    arrived: Vec<Sent>,
    seen: Vec<String>,
    /// when the history was last cleared here
    cleared: u64,
}

#[derive(Default)]
struct Inner {
    history: Vec<Visited>,
    bookmarks: Vec<Bookmark>,
    session: Session,
    sync: SyncState,
    unsaved: bool,
    /// counts the changes made here, for whoever waits to tell the computer
    changes: u64,
}

pub struct Phone {
    dir: PathBuf,
    inner: Mutex<Inner>,
    changed: Condvar,
}

/// What an exchange brought that someone should be told about.
pub struct Answer {
    pub bytes: Vec<u8>,
    pub arrived: Vec<Sent>,
}

fn kept(url: &str) -> bool {
    acceptable(url)
}

impl Phone {
    pub fn open(dir: &Path) -> Phone {
        let _ = std::fs::create_dir_all(dir);
        let inner = Inner {
            history: read_or_keep_aside(&dir.join("history.json")),
            bookmarks: read_or_keep_aside(&dir.join("bookmarks.json")),
            session: read(&dir.join("session.json")),
            sync: read(&dir.join("sync.json")),
            unsaved: false,
            changes: 0,
        };
        Phone { dir: dir.to_path_buf(), inner: Mutex::new(inner), changed: Condvar::new() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // (a panic elsewhere must not take the browser's data with it)
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save<T: Serialize>(&self, name: &str, value: &T) {
        if let Err(e) = write(&self.dir.join(name), value) {
            eprintln!("memrium web: cannot save {name}: {e}");
        }
    }

    fn note(&self, inner: &mut Inner) {
        inner.changes += 1;
        self.changed.notify_all();
    }

    pub fn sync_on(&self) -> bool {
        self.dir.join("sync-on").exists()
    }

    pub fn set_sync(&self, on: bool) {
        let mut i = self.lock();
        if on {
            let _ = std::fs::File::create(self.dir.join("sync-on"));
        } else {
            let _ = std::fs::remove_file(self.dir.join("sync-on"));
            // the computer's tabs and what waited either way are dropped; the history cleared stays cleared
            i.sync = SyncState { cleared: i.sync.cleared, seen: std::mem::take(&mut i.sync.seen), arrived: std::mem::take(&mut i.sync.arrived), ..Default::default() };
            self.save("sync.json", &i.sync);
        }
        self.note(&mut i);
    }

    pub fn visit(&self, url: &str) {
        if !kept(url) {
            return;
        }
        let mut i = self.lock();
        match i.history.iter_mut().find(|v| v.url == url) {
            Some(v) => {
                v.visits += 1;
                v.last = now();
            }
            None => i.history.push(Visited { url: url.into(), title: String::new(), last: now(), visits: 1 }),
        }
        merge::trim(&mut i.history);
        i.unsaved = true;
        self.note(&mut i);
    }

    pub fn titled(&self, url: &str, title: &str) {
        let title = clean_title(title);
        let mut i = self.lock();
        if let Some(v) = i.history.iter_mut().find(|v| v.url == url && v.title != title && !title.is_empty()) {
            v.title = title;
            i.unsaved = true;
            self.note(&mut i);
        }
    }

    pub fn bookmarked(&self, url: &str) -> bool {
        self.lock().bookmarks.iter().any(|b| !b.removed && b.url == url)
    }

    /// Keeps or lets go of a page; whether it is kept now.
    pub fn toggle_bookmark(&self, url: &str, title: &str) -> bool {
        if !kept(url) {
            return false;
        }
        let mut i = self.lock();
        let title = clean_title(title);
        let on = match i.bookmarks.iter_mut().find(|b| b.url == url) {
            Some(b) => {
                b.removed = !b.removed;
                b.changed = merge::change_time(now(), b.changed);
                b.title = title;
                !b.removed
            }
            None => {
                i.bookmarks.push(Bookmark { url: url.into(), title, changed: now(), removed: false });
                true
            }
        };
        self.save("bookmarks.json", &i.bookmarks);
        self.note(&mut i);
        on
    }

    pub fn clear_history(&self) {
        let mut i = self.lock();
        i.history.clear();
        i.sync.cleared = now();
        self.save("history.json", &i.history);
        self.save("sync.json", &i.sync);
        i.unsaved = false;
        self.note(&mut i);
    }

    pub fn keep_session(&self, session: Session) {
        let mut i = self.lock();
        if i.session == session {
            return;
        }
        i.session = session;
        self.save("session.json", &i.session);
        self.note(&mut i);
    }

    pub fn flush(&self) {
        let mut i = self.lock();
        if std::mem::take(&mut i.unsaved) {
            self.save("history.json", &i.history);
        }
    }

    /// The pages visited last, newest first, that have every word of `filter` in their address or title.
    pub fn history(&self, filter: &str, n: usize) -> Vec<Visited> {
        let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
        let i = self.lock();
        let mut out: Vec<&Visited> = i.history.iter().filter(|v| fits(&words, &v.url, &v.title)).collect();
        out.sort_by_key(|v| std::cmp::Reverse(v.last));
        out.into_iter().take(n).cloned().collect()
    }

    /// The bookmarks there are, newest first.
    pub fn bookmarks(&self) -> Vec<Bookmark> {
        let i = self.lock();
        let mut out: Vec<Bookmark> = i.bookmarks.iter().filter(|b| !b.removed).cloned().collect();
        out.sort_by_key(|b| std::cmp::Reverse(b.changed));
        out
    }

    /// Pages for what is being typed, as the desktop offers them: bookmarks first, then the most visited.
    pub fn suggest(&self, typed: &str, n: usize) -> Vec<(String, String, bool)> {
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let i = self.lock();
        let mut out: Vec<(String, String, bool)> = i.bookmarks.iter().filter(|b| !b.removed && fits(&words, &b.url, &b.title)).take(n).map(|b| (b.url.clone(), b.title.clone(), true)).collect();
        let kept: std::collections::HashSet<&str> = i.bookmarks.iter().filter(|b| !b.removed).map(|b| b.url.as_str()).collect();
        let mut seen: Vec<&Visited> = i.history.iter().filter(|v| !kept.contains(v.url.as_str()) && fits(&words, &v.url, &v.title)).collect();
        seen.sort_by_key(|v| std::cmp::Reverse((v.visits, v.last)));
        let room = n - out.len();
        out.extend(seen.into_iter().take(room).map(|v| (v.url.clone(), v.title.clone(), false)));
        out
    }

    /// The tiles of a new tab, as (address, name): bookmarks, then sites by how often they were visited, one per host.
    pub fn offered(&self, n: usize) -> Vec<(String, String)> {
        use crate::address::host;
        let i = self.lock();
        let mut out: Vec<(String, String)> = i.bookmarks.iter().filter(|b| !b.removed).take(n).map(|b| (b.url.clone(), if b.title.is_empty() { host(&b.url).to_string() } else { b.title.clone() })).collect();
        let mut taken: Vec<String> = out.iter().map(|o| host(&o.0).to_string()).collect();
        // per host: all visits, and the most visited page
        let mut sites: std::collections::HashMap<&str, (u32, &Visited)> = Default::default();
        for v in &i.history {
            let s = sites.entry(host(&v.url)).or_insert((0, v));
            s.0 += v.visits;
            if v.visits > s.1.visits {
                s.1 = v;
            }
        }
        let mut sites: Vec<_> = sites.into_iter().collect();
        sites.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then_with(|| a.0.cmp(b.0)));
        for (h, (_, v)) in sites {
            if out.len() >= n {
                break;
            }
            if !taken.iter().any(|t| t == h) {
                out.push((v.url.clone(), h.to_string()));
                taken.push(h.to_string());
            }
        }
        out
    }

    /// Puts a page in line for the computer; false when it cannot be sent (not a web page, or sync is off).
    pub fn send(&self, url: &str, title: &str) -> bool {
        if !acceptable(url) || !self.sync_on() {
            return false;
        }
        let mut i = self.lock();
        i.sync.outbox.push(Sent { id: random_id(), url: url.into(), title: clean_title(title), at: now(), ..Default::default() });
        let over = i.sync.outbox.len().saturating_sub(MAX_SENDS);
        i.sync.outbox.drain(..over);
        self.save("sync.json", &i.sync);
        self.note(&mut i);
        true
    }

    /// The pages the computer sent, handed out once.
    pub fn take_arrived(&self) -> Vec<Sent> {
        let mut i = self.lock();
        if i.sync.arrived.is_empty() {
            return Vec::new();
        }
        let out = std::mem::take(&mut i.sync.arrived);
        self.save("sync.json", &i.sync);
        out
    }

    pub fn changes(&self) -> u64 {
        self.lock().changes
    }

    /// Waits up to `timeout` for a change made here after number `after`, and then until `quiet` passes without
    /// another (but no longer than `timeout` again). The number of the last one, or `None` when there was none.
    pub fn wait_change(&self, after: u64, timeout: Duration, quiet: Duration) -> Option<u64> {
        let i = self.lock();
        let (mut i, _) = self.changed.wait_timeout_while(i, timeout, |i| i.changes == after).unwrap_or_else(|e| e.into_inner());
        if i.changes == after {
            return None;
        }
        let began = Instant::now();
        while began.elapsed() < timeout {
            let seen = i.changes;
            let (next, waited) = self.changed.wait_timeout_while(i, quiet, |i| i.changes == seen).unwrap_or_else(|e| e.into_inner());
            i = next;
            if waited.timed_out() {
                break;
            }
        }
        Some(i.changes)
    }

    /// Tells whoever follows this phone when to ask for an exchange: `tell(true)` at the start and after changes made
    /// here (while sync is on), `tell(false)` after a quiet stretch of `alive`. Ends when `tell` says false.
    pub fn follow(&self, alive: Duration, quiet: Duration, mut tell: impl FnMut(bool) -> bool) {
        let mut seen = u64::MAX;
        loop {
            let news = self.wait_change(seen, alive, quiet).map(|n| seen = n).is_some();
            if !tell(news && self.sync_on()) {
                return;
            }
        }
    }

    /// One exchange asked for by the computer named `computer`; `None` when sync is off here (or the message cannot be
    /// read): then nothing is taken and nothing is told.
    pub fn answer(&self, computer: &str, known: &mut Known, request: &[u8]) -> Option<Answer> {
        if !self.sync_on() {
            *known = Known::default();
            return None;
        }
        let m = Message::decode(request)?;
        let mut i = self.lock();
        known.heard(&m);
        let cleared = i.sync.cleared;
        if merge::bookmarks(&mut i.bookmarks, &m.bookmarks) {
            self.save("bookmarks.json", &i.bookmarks);
        }
        if merge::history(&mut i.history, &m.history, cleared) {
            self.save("history.json", &i.history);
            i.unsaved = false;
        }
        let before = (i.sync.computer.clone(), i.sync.tabs.clone(), i.sync.outbox.len(), i.sync.seen.len());
        i.sync.computer = clean_title(computer);
        if let Some(tabs) = &m.tabs {
            i.sync.tabs = tabs.clone();
        }
        i.sync.heard = now();
        i.sync.outbox.retain(|s| !m.got.contains(&s.id));
        let mut arrived = Vec::new();
        for s in &m.sends {
            if !i.sync.seen.contains(&s.id) {
                i.sync.seen.push(s.id.clone());
                let s = Sent { from: i.sync.computer.clone(), ..s.clone() };
                i.sync.arrived.push(s.clone());
                arrived.push(s);
            }
        }
        let over = i.sync.seen.len().saturating_sub(SEEN);
        i.sync.seen.drain(..over);
        if !arrived.is_empty() || before != (i.sync.computer.clone(), i.sync.tabs.clone(), i.sync.outbox.len(), i.sync.seen.len()) {
            self.save("sync.json", &i.sync);
        }
        let mut out = known.news(&i.bookmarks, &i.history, &i.session.tabs, BUDGET);
        out.sends = i.sync.outbox.clone();
        out.got = m.sends.iter().map(|s| s.id.clone()).collect();
        Some(Answer { bytes: out.encode(), arrived })
    }

    /// The screens' questions: `{"op": ..., ...}`.
    pub fn call(&self, request: &str) -> String {
        let r: Value = serde_json::from_str(request).unwrap_or(Value::Null);
        let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("");
        let n = |k: &str| r.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
        let answer = match s("op") {
            "visit" => {
                self.visit(s("url"));
                Value::Null
            }
            "title" => {
                self.titled(s("url"), s("title"));
                Value::Null
            }
            "bookmarked" => json!(self.bookmarked(s("url"))),
            "toggle" => json!(self.toggle_bookmark(s("url"), s("title"))),
            "bookmarks" => json!(self.bookmarks()),
            "history" => json!(self.history(s("filter"), n("n"))),
            "clear_history" => {
                self.clear_history();
                Value::Null
            }
            "suggest" => json!(self.suggest(s("typed"), n("n")).into_iter().map(|(url, title, kept)| json!({"url": url, "title": title, "bookmark": kept})).collect::<Vec<_>>()),
            "offered" => json!(self.offered(n("n")).into_iter().map(|(url, title)| json!({"url": url, "title": title})).collect::<Vec<_>>()),
            "session" => json!(self.lock().session),
            "keep_session" => {
                if let Some(session) = r.get("session").and_then(|v| serde_json::from_value(v.clone()).ok()) {
                    self.keep_session(session);
                }
                Value::Null
            }
            "address" => json!(crate::address::of(s("typed"), crate::address::search_url(s("search")))),
            "searches" => json!(crate::address::SEARCHES.map(|(id, name, _)| json!({"id": id, "name": name}))),
            "flush" => {
                self.flush();
                Value::Null
            }
            "sync" => {
                let on = self.sync_on();
                let i = self.lock();
                json!({"on": on, "computer": i.sync.computer, "tabs": i.sync.tabs, "heard": i.sync.heard, "waiting": i.sync.outbox.len()})
            }
            "set_sync" => {
                self.set_sync(r.get("on").and_then(Value::as_bool).unwrap_or(false));
                Value::Null
            }
            "send" => json!(self.send(s("url"), s("title"))),
            "arrived" => json!(self.take_arrived()),
            other => {
                eprintln!("memrium web: unknown question {other:?}");
                Value::Null
            }
        };
        answer.to_string()
    }
}

fn fits(words: &[String], url: &str, title: &str) -> bool {
    if words.is_empty() {
        return true;
    }
    let (u, t) = (url.to_lowercase(), title.to_lowercase());
    words.iter().all(|w| u.contains(w) || t.contains(w))
}
