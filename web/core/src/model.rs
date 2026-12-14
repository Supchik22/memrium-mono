//! The records, as the desktop browser has them on disk, and what is accepted from the other device.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most visits remembered.
pub const KEPT: usize = 5000;
/// A longer address is not sent.
pub const MAX_URL: usize = 4096;
const MAX_TITLE: usize = 300;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Visited {
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// milliseconds since 1970
    pub last: u64,
    pub visits: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub url: String,
    #[serde(default)]
    pub title: String,
    pub changed: u64,
    #[serde(default)]
    pub removed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Saved {
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// the desktop it belongs to, when tabs are kept by desktop
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desk: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Session {
    pub current: usize,
    pub tabs: Vec<Saved>,
}

/// A page one device sends the other to open.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Sent {
    /// random, so that a page sent again after a lost answer opens once
    pub id: String,
    pub url: String,
    pub title: String,
    /// milliseconds since 1970
    pub at: u64,
    /// the computer's side only: the device it is for (`None`: whichever comes), and who sent an arrived one
    pub to: Option<String>,
    pub from: String,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// An address that may go to the other device and be opened there: a web page, written without blanks or control
/// characters (the desktop engine is told addresses on a line of their own). Files, scripts and the browser's own
/// pages stay where they are.
pub fn acceptable(url: &str) -> bool {
    let scheme = |s: &str| url.len() > s.len() && url.as_bytes()[..s.len()].eq_ignore_ascii_case(s.as_bytes());
    (scheme("http://") || scheme("https://")) && url.len() <= MAX_URL && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

pub fn clean_title(title: &str) -> String {
    title.chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_TITLE).collect()
}

/// A new random name for a sent page.
pub fn random_id() -> String {
    use std::io::Read;
    let mut b = [0u8; 12];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        b[..8].copy_from_slice(&now().to_le_bytes());
    }
    b.iter().map(|v| format!("{v:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_travel() {
        for ok in ["http://a.org/", "HTTPS://a.org/b?c#d", "https://uk.wikipedia.org/wiki/%D0%9A"] {
            assert!(acceptable(ok), "{ok}");
        }
        for no in ["file:///etc/passwd", "javascript:alert(1)", "data:text/html,x", "memrium://settings", "intent://x", "http://", "https://a.org/\nload file:///x", "https://a.org/ b", "", "ht"] {
            assert!(!acceptable(no), "{no}");
        }
        assert!(!acceptable(&format!("https://a.org/{}", "a".repeat(MAX_URL))));
        // (a letter of several bytes where a scheme would end)
        assert!(!acceptable("httpsї"));
        assert_eq!(clean_title("a\nb\u{7}"), "a b ");
    }
}
