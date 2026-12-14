//! What goes over Memrium Link (as JSON inside the "web" service's `Exchange`), and what a connection remembers so
//! that only changes are sent. The first exchange of a connection carries everything; the memory is dropped with the
//! connection, or after any failure, and then everything goes again (merging makes that harmless).

use crate::model::{acceptable, clean_title, Bookmark, Saved, Sent, Visited, KEPT};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// About how much goes in one message; the rest follows in the next. (Link refuses messages over 8 MiB.)
pub const BUDGET: usize = 2 << 20;
const MAX_TABS: usize = 200;
pub const MAX_SENDS: usize = 50;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Message {
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<Visited>,
    /// the sender's open tabs, when they changed
    pub tabs: Option<Vec<Saved>>,
    /// pages to open, repeated until acknowledged
    pub sends: Vec<Sent>,
    /// sent pages received
    pub got: Vec<String>,
    /// there is more than fitted in this one
    pub more: bool,
}

impl Message {
    pub fn is_empty(&self) -> bool {
        self.bookmarks.is_empty() && self.history.is_empty() && self.tabs.is_none() && self.sends.is_empty() && self.got.is_empty()
    }

    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Reads a message of the other device, which is believed no further than this.
    pub fn decode(bytes: &[u8]) -> Option<Message> {
        let mut m: Message = serde_json::from_slice(bytes).ok()?;
        m.clean();
        Some(m)
    }

    fn clean(&mut self) {
        self.bookmarks.truncate(4 * KEPT);
        self.bookmarks.retain_mut(|b| {
            b.title = clean_title(&b.title);
            acceptable(&b.url)
        });
        self.history.truncate(KEPT);
        self.history.retain_mut(|v| {
            v.title = clean_title(&v.title);
            acceptable(&v.url)
        });
        if let Some(tabs) = &mut self.tabs {
            tabs.retain_mut(|t| {
                t.title = clean_title(&t.title);
                acceptable(&t.url)
            });
            tabs.truncate(MAX_TABS);
        }
        let named = |id: &str| !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
        self.sends.retain_mut(|s| {
            s.title = clean_title(&s.title);
            // (those two are the computer's own notes)
            s.to = None;
            s.from.clear();
            named(&s.id) && acceptable(&s.url)
        });
        self.sends.truncate(MAX_SENDS);
        self.got.retain(|id| named(id));
        self.got.truncate(4 * MAX_SENDS);
    }
}

fn mark(parts: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

fn bookmark_mark(b: &Bookmark) -> u64 {
    mark((&b.title, b.changed, b.removed))
}

fn visit_mark(v: &Visited) -> u64 {
    mark((&v.title, v.last, v.visits))
}

fn tabs_mark(tabs: &[Saved]) -> u64 {
    let mut h = DefaultHasher::new();
    for t in tabs {
        (&t.url, &t.title).hash(&mut h);
    }
    tabs.len().hash(&mut h);
    h.finish()
}

/// What the other side is known to have, over one connection.
#[derive(Default)]
pub struct Known {
    bookmarks: HashMap<String, u64>,
    history: HashMap<String, u64>,
    tabs: Option<u64>,
}

impl Known {
    /// What it does not have yet, up to about `budget` bytes, and from now on counted as had. Only web pages.
    pub fn news(&mut self, bookmarks: &[Bookmark], history: &[Visited], tabs: &[Saved], budget: usize) -> Message {
        let mut m = Message::default();
        let mut size = 0;
        let open: Vec<Saved> = tabs.iter().filter(|t| acceptable(&t.url)).take(MAX_TABS).map(|t| Saved { url: t.url.clone(), title: clean_title(&t.title), desk: None }).collect();
        let now = tabs_mark(&open);
        if self.tabs != Some(now) {
            self.tabs = Some(now);
            size += open.iter().map(|t| t.url.len() + t.title.len() + 32).sum::<usize>();
            m.tabs = Some(open);
        }
        for b in bookmarks.iter().filter(|b| acceptable(&b.url)) {
            let now = bookmark_mark(b);
            if self.bookmarks.get(&b.url) == Some(&now) {
                continue;
            }
            if size >= budget {
                m.more = true;
                return m;
            }
            // (JSON may write a byte as several)
            size += 2 * (b.url.len() + b.title.len()) + 64;
            self.bookmarks.insert(b.url.clone(), now);
            m.bookmarks.push(b.clone());
        }
        for v in history.iter().filter(|v| acceptable(&v.url)) {
            let now = visit_mark(v);
            if self.history.get(&v.url) == Some(&now) {
                continue;
            }
            if size >= budget {
                m.more = true;
                return m;
            }
            size += 2 * (v.url.len() + v.title.len()) + 64;
            self.history.insert(v.url.clone(), now);
            m.history.push(v.clone());
        }
        m
    }

    /// What arrived from it need not go back.
    pub fn heard(&mut self, m: &Message) {
        for b in &m.bookmarks {
            self.bookmarks.insert(b.url.clone(), bookmark_mark(b));
        }
        for v in &m.history {
            self.history.insert(v.url.clone(), visit_mark(v));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(url: &str, last: u64) -> Visited {
        Visited { url: url.into(), title: "t".into(), last, visits: 1 }
    }

    #[test]
    fn only_changes_are_sent_and_never_local_things() {
        let mut k = Known::default();
        let mut history = vec![page("https://a.org/", 1), page("file:///home/x", 2)];
        let tabs = vec![Saved { url: "memrium://settings".into(), title: String::new(), desk: None }, Saved { url: "https://a.org/".into(), title: "A".into(), desk: None }];
        let first = k.news(&[], &history, &tabs, BUDGET);
        assert_eq!(first.history.len(), 1);
        assert_eq!(first.tabs.as_ref().unwrap().len(), 1);
        assert!(k.news(&[], &history, &tabs, BUDGET).is_empty());
        history[0].last = 9;
        let next = k.news(&[], &history, &tabs, BUDGET);
        assert!(next.history.len() == 1 && next.tabs.is_none());
        // closing the last tab is news too
        assert_eq!(k.news(&[], &history, &[], BUDGET).tabs, Some(Vec::new()));
    }

    #[test]
    fn a_long_history_goes_in_parts() {
        let history: Vec<Visited> = (0..100).map(|i| page(&format!("https://a.org/{i}"), i)).collect();
        let mut k = Known::default();
        let (mut got, mut parts) = (0, 0);
        loop {
            let m = k.news(&[], &history, &[], 2000);
            got += m.history.len();
            parts += 1;
            if !m.more {
                break;
            }
        }
        assert!(got == 100 && parts > 2, "{got} in {parts}");
    }

    #[test]
    fn the_other_side_is_not_believed_blindly() {
        let m = Message {
            history: vec![page("file:///etc/passwd", 1), page("https://ok.org/", 1)],
            tabs: Some(vec![Saved { url: "javascript:alert(1)".into(), title: String::new(), desk: None }]),
            sends: vec![
                Sent { id: "../../x".into(), url: "https://a.org/".into(), ..Default::default() },
                Sent { id: "ab12".into(), url: "https://a.org/\nload file:///".into(), ..Default::default() },
                Sent { id: "cd34".into(), url: "https://b.org/".into(), from: "bank".into(), ..Default::default() },
            ],
            got: vec!["zz".into(), "0f".into()],
            ..Default::default()
        };
        let m = Message::decode(&m.encode()).unwrap();
        assert_eq!(m.history.len(), 1);
        assert!(m.tabs.unwrap().is_empty());
        assert_eq!(m.sends.len(), 1);
        assert!(m.sends[0].from.is_empty());
        assert_eq!(m.got, ["0f"]);
        assert!(Message::decode(b"{garbage").is_none());
    }
}
