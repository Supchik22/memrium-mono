//! The computer's side. The browser owns `history.json`, `bookmarks.json` and `session.json` and holds them in memory,
//! so the Link daemon never writes them. The two meet in `<data>/memrium/web/sync/`:
//!
//! | file | written by | holds |
//! |---|---|---|
//! | `on` | browser (Settings) | its presence is the computer's switch; without it the daemon asks the phone nothing |
//! | `inbox.json` | daemon | what came and the browser has not yet taken in (the browser removes it) |
//! | `outbox.json` | both | pages to send; the daemon removes those the phone acknowledged |
//! | `peers/<key>.json` | daemon | a phone's name and open tabs |
//! | `seen.json` | daemon | sent pages already received |
//! | `cleared` | browser | when the history was last cleared here: nothing older is taken back |
//!
//! Every read and change of these is made under the lock file `lock`.

use crate::files::{read, write};
use crate::merge;
use crate::model::{acceptable, clean_title, now, random_id, Bookmark, Saved, Sent, Session, Visited};
use crate::wire::{Known, Message, BUDGET, MAX_SENDS};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const SEEN: usize = 500;
/// Rounds of one exchange: a bound, should the other side say "more" for ever.
const ROUNDS: usize = 40;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Inbox {
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<Visited>,
    pub sends: Vec<Sent>,
}

impl Inbox {
    pub fn is_empty(&self) -> bool {
        self.bookmarks.is_empty() && self.history.is_empty() && self.sends.is_empty()
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Peer {
    /// the device's key, in hex
    pub key: String,
    pub name: String,
    pub tabs: Vec<Saved>,
    /// when it was last heard from, milliseconds since 1970
    pub at: u64,
}

#[derive(Clone)]
pub struct Desk {
    web: PathBuf,
}

/// When the things the daemon sends last changed.
pub type Stamp = [Option<SystemTime>; 5];

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

fn key_name(key: &str) -> bool {
    !key.is_empty() && key.len() <= 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Desk {
    /// `web`: the browser's data folder.
    pub fn new(web: &Path) -> Desk {
        Desk { web: web.to_path_buf() }
    }

    fn dir(&self) -> PathBuf {
        self.web.join("sync")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir().join(name)
    }

    /// Held while the folder's files are read or changed; released when dropped.
    fn lock(&self) -> std::io::Result<File> {
        std::fs::create_dir_all(self.file("peers"))?;
        let f = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(self.file("lock"))?;
        f.lock()?;
        Ok(f)
    }

    pub fn on(&self) -> bool {
        self.file("on").exists()
    }

    pub fn set_on(&self, on: bool) -> std::io::Result<()> {
        let _held = self.lock()?;
        if on {
            File::create(self.file("on")).map(drop)
        } else {
            // what waited for the other device waits no longer
            let _ = std::fs::remove_file(self.file("outbox.json"));
            match std::fs::remove_file(self.file("on")) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        }
    }

    pub fn cleared(&self) -> u64 {
        read(&self.file("cleared"))
    }

    /// The history was cleared here: what waits in the inbox goes with it, and nothing as old comes back.
    pub fn clear_history(&self) -> std::io::Result<()> {
        let _held = self.lock()?;
        write(&self.file("cleared"), &now())?;
        let mut inbox: Inbox = read(&self.file("inbox.json"));
        if !inbox.history.is_empty() {
            inbox.history.clear();
            write(&self.file("inbox.json"), &inbox)?;
        }
        Ok(())
    }

    /// Everything the computer has: the browser's files together with what it has yet to take in.
    fn mine(&self) -> (Vec<Bookmark>, Vec<Visited>, Vec<Saved>) {
        let mut bookmarks: Vec<Bookmark> = read(&self.web.join("bookmarks.json"));
        let mut history: Vec<Visited> = read(&self.web.join("history.json"));
        let session: Session = read(&self.web.join("session.json"));
        let inbox: Inbox = read(&self.file("inbox.json"));
        merge::bookmarks(&mut bookmarks, &inbox.bookmarks);
        merge::history(&mut history, &inbox.history, self.cleared());
        (bookmarks, history, session.tabs)
    }

    pub fn stamp(&self) -> Stamp {
        [modified(&self.web.join("history.json")), modified(&self.web.join("bookmarks.json")), modified(&self.web.join("session.json")), modified(&self.file("outbox.json")), modified(&self.file("on"))]
    }

    /// When the browser has something new to look at.
    pub fn news_stamp(&self) -> [Option<SystemTime>; 3] {
        [modified(&self.file("inbox.json")), modified(&self.file("peers")), modified(&self.file("on"))]
    }

    fn outgoing(&self, device: &str, known: &mut Known, got: Vec<String>) -> std::io::Result<Message> {
        let _held = self.lock()?;
        let (bookmarks, history, tabs) = self.mine();
        let mut m = known.news(&bookmarks, &history, &tabs, BUDGET);
        let outbox: Vec<Sent> = read(&self.file("outbox.json"));
        m.sends = outbox.into_iter().filter(|s| s.to.as_deref().is_none_or(|t| t == device)).collect();
        m.got = got;
        Ok(m)
    }

    /// Puts what a phone said where the browser will find it; the pages it sent that were not here before.
    fn incoming(&self, device: &str, name: &str, m: &Message) -> std::io::Result<Vec<Sent>> {
        let _held = self.lock()?;
        let (mut bookmarks, mut history, _) = self.mine();
        let mut inbox: Inbox = read(&self.file("inbox.json"));
        let before = (inbox.bookmarks.len(), inbox.history.len(), inbox.sends.len());
        let cleared = self.cleared();
        // only what changes something here goes into the inbox
        let news_marks: Vec<Bookmark> = m.bookmarks.iter().filter(|b| merge::bookmarks(&mut bookmarks, std::slice::from_ref(*b))).cloned().collect();
        let had: std::collections::HashMap<&str, &Visited> = history.iter().map(|v| (v.url.as_str(), v)).collect();
        let news_pages: Vec<Visited> = m
            .history
            .iter()
            .filter(|v| {
                let mut one: Vec<Visited> = had.get(v.url.as_str()).map(|v| (*v).clone()).into_iter().collect();
                merge::history(&mut one, std::slice::from_ref(*v), cleared)
            })
            .cloned()
            .collect();
        drop(had);
        history.clear();
        merge::bookmarks(&mut inbox.bookmarks, &news_marks);
        merge::history(&mut inbox.history, &news_pages, cleared);

        let mut seen: Vec<String> = read(&self.file("seen.json"));
        let mut fresh = Vec::new();
        for s in &m.sends {
            if !seen.contains(&s.id) {
                seen.push(s.id.clone());
                let s = Sent { from: clean_title(name), ..s.clone() };
                inbox.sends.push(s.clone());
                fresh.push(s);
            }
        }
        // the inbox first: a page counted as seen but written nowhere would be lost
        if !news_marks.is_empty() || !news_pages.is_empty() || before.2 != inbox.sends.len() || before.0 != inbox.bookmarks.len() || before.1 != inbox.history.len() {
            write(&self.file("inbox.json"), &inbox)?;
        }
        if !fresh.is_empty() {
            let over = seen.len().saturating_sub(SEEN);
            seen.drain(..over);
            write(&self.file("seen.json"), &seen)?;
        }
        if !m.got.is_empty() {
            let mut outbox: Vec<Sent> = read(&self.file("outbox.json"));
            let n = outbox.len();
            outbox.retain(|s| !m.got.contains(&s.id));
            if outbox.len() != n {
                write(&self.file("outbox.json"), &outbox)?;
            }
        }
        if key_name(device) {
            let path = self.file("peers").join(format!("{device}.json"));
            let mut peer: Peer = read(&path);
            let tabs = m.tabs.clone().unwrap_or_else(|| peer.tabs.clone());
            if peer.key != device || peer.name != name || peer.tabs != tabs {
                peer = Peer { key: device.into(), name: clean_title(name), tabs, at: now() };
                write(&path, &peer)?;
            }
        }
        Ok(fresh)
    }

    /// The browser takes in what waits. `take` must have written it down when it returns true; the inbox is removed
    /// only then.
    pub fn take_inbox(&self, take: impl FnOnce(&Inbox) -> bool) -> std::io::Result<()> {
        if !self.file("inbox.json").exists() {
            return Ok(());
        }
        let _held = self.lock()?;
        let inbox: Inbox = read(&self.file("inbox.json"));
        if inbox.is_empty() || take(&inbox) {
            std::fs::remove_file(self.file("inbox.json"))?;
        }
        Ok(())
    }

    /// The phones heard from, by name.
    pub fn peers(&self) -> Vec<Peer> {
        let Ok(dir) = std::fs::read_dir(self.file("peers")) else { return Vec::new() };
        let mut out: Vec<Peer> = dir.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).map(|e| read::<Peer>(&e.path())).filter(|p| key_name(&p.key)).collect();
        for p in &mut out {
            p.tabs.retain(|t| acceptable(&t.url));
        }
        out.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
        out
    }

    /// A phone is forgotten: its tabs and what waited for it go.
    pub fn forget(&self, device: &str) -> std::io::Result<()> {
        if !self.dir().exists() || !key_name(device) {
            return Ok(());
        }
        let _held = self.lock()?;
        let _ = std::fs::remove_file(self.file("peers").join(format!("{device}.json")));
        let mut outbox: Vec<Sent> = read(&self.file("outbox.json"));
        outbox.retain(|s| s.to.as_deref() != Some(device));
        write(&self.file("outbox.json"), &outbox)
    }

    /// Puts a page in line for a phone; false when it is not one that can be sent, or sync is off.
    pub fn send(&self, url: &str, title: &str, to: Option<&str>) -> bool {
        if !acceptable(url) || !self.on() {
            return false;
        }
        let Ok(_held) = self.lock() else { return false };
        let mut outbox: Vec<Sent> = read(&self.file("outbox.json"));
        outbox.push(Sent { id: random_id(), url: url.into(), title: clean_title(title), at: now(), to: to.map(Into::into), from: String::new() });
        let over = outbox.len().saturating_sub(MAX_SENDS);
        outbox.drain(..over);
        write(&self.file("outbox.json"), &outbox).is_ok()
    }

    pub fn waiting(&self) -> usize {
        read::<Vec<Sent>>(&self.file("outbox.json")).len()
    }
}

/// The daemon's talk with one connected phone.
pub struct Talk {
    device: String,
    name: String,
    known: Known,
    /// received pages still to be acknowledged
    owed: Vec<String>,
    /// the phone answered, so its switch is on: only then is it told anything
    open: bool,
}

impl Talk {
    pub fn new(device: &str, name: &str) -> Talk {
        Talk { device: device.into(), name: name.into(), known: Known::default(), owed: Vec::new(), open: false }
    }

    /// Exchanges until neither side has more. `asked`: the phone said something changed, so ask even with nothing to
    /// tell. `call` carries a message there and brings the answer, `None` when the phone's switch is off. Returns the
    /// pages the phone sent that are new.
    pub fn sync<E>(&mut self, desk: &Desk, asked: bool, mut call: impl FnMut(Vec<u8>) -> Result<Option<Vec<u8>>, E>) -> Result<Vec<Sent>, SyncError<E>> {
        let mut fresh = Vec::new();
        if !desk.on() {
            return Ok(fresh);
        }
        let mut asked = asked;
        for _ in 0..ROUNDS {
            // before the phone has shown that its switch is on, it is asked with an empty message
            let probe = !self.open;
            let out = if probe {
                if !asked {
                    break;
                }
                Message::default()
            } else {
                let owed = std::mem::take(&mut self.owed);
                desk.outgoing(&self.device, &mut self.known, owed).map_err(|e| self.failed(SyncError::Disk(e)))?
            };
            if !asked && out.is_empty() {
                break;
            }
            let answer = match call(out.encode()) {
                Ok(a) => a,
                Err(e) => return Err(self.failed(SyncError::Link(e))),
            };
            let Some(bytes) = answer else {
                // switched off there: it may have thrown everything away, so everything goes again next time
                self.forget();
                break;
            };
            let Some(m) = Message::decode(&bytes) else { return Err(self.failed(SyncError::Garbled)) };
            self.known.heard(&m);
            match desk.incoming(&self.device, &self.name, &m) {
                Ok(new) => fresh.extend(new),
                Err(e) => return Err(self.failed(SyncError::Disk(e))),
            }
            self.owed = m.sends.iter().map(|s| s.id.clone()).collect();
            self.open = true;
            // after the probe, our turn
            asked = m.more || probe;
            if !asked && !out.more && self.owed.is_empty() {
                break;
            }
        }
        Ok(fresh)
    }

    fn forget(&mut self) {
        (self.known, self.open) = (Known::default(), false);
    }

    fn failed<E>(&mut self, e: E) -> E {
        self.forget();
        e
    }
}

#[derive(Debug)]
pub enum SyncError<E> {
    Disk(std::io::Error),
    Link(E),
    Garbled,
}

impl<E: std::fmt::Display> std::fmt::Display for SyncError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SyncError::Disk(e) => write!(f, "{e}"),
            SyncError::Link(e) => write!(f, "{e}"),
            SyncError::Garbled => write!(f, "the phone's answer cannot be read"),
        }
    }
}
