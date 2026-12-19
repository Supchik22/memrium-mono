//! The sites' icons: kept by host, in memory and as small files in the data folder, so that bookmarks, offered pages and
//! sleeping tabs have theirs before anything is loaded.

use chebrium::picture::Pic;
use chebrium::ui::Ui;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// The host (with its port) of a web address: what an icon belongs to.
pub fn site(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    let plain = host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:[]_%".contains(&b));
    (!host.is_empty() && !host.starts_with('.') && host.len() < 200 && plain).then_some(host)
}

#[derive(Default)]
pub struct Icons {
    dir: Option<PathBuf>,
    /// by host; `None`: looked for on disk and not there
    known: RefCell<HashMap<String, Option<Arc<Pic>>>>,
    /// the hosts whose icon is a big one
    big: RefCell<std::collections::HashSet<String>>,
}

/// The top bit of the height in a file: the icon is a big one of the site's (an apple-touch-icon), which a favicon
/// does not replace.
const BIG: u32 = 1 << 31;

/// A file: width and height (little-endian u32; the height's top bit is [`BIG`]), then the pixels.
fn read(bytes: &[u8]) -> Option<(u32, u32, bool, &[u8])> {
    let w = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
    let h = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
    let (h, big) = (h & !BIG, h & BIG != 0);
    let data = &bytes[8..];
    (w > 0 && h > 0 && w <= 256 && h <= 256 && data.len() == (w * h * 4) as usize).then_some((w, h, big, data))
}

impl Icons {
    pub fn open(data_dir: &std::path::Path) -> Icons {
        Icons { dir: Some(data_dir.join("icons")), known: Default::default(), big: Default::default() }
    }

    /// A favicon, as the engine tells it: it does not replace a big icon the site has.
    pub fn put(&self, url: &str, w: u32, h: u32, data: Vec<u8>) {
        if self.is_big(url) {
            return;
        }
        self.store(url, w, h, data, false);
    }

    /// A big icon of the site (an apple-touch-icon): drawn larger, and kept over the favicon.
    pub fn put_big(&self, url: &str, w: u32, h: u32, data: Vec<u8>) {
        self.store(url, w, h, data, true);
    }

    /// Whether the site of `url` has a big icon.
    pub fn is_big(&self, url: &str) -> bool {
        // (reading it from the disk is what tells)
        let _ = self.get(url);
        site(url).is_some_and(|h| self.big.borrow().contains(h))
    }

    fn store(&self, url: &str, w: u32, h: u32, data: Vec<u8>, big: bool) {
        let Some(host) = site(url) else { return };
        if let Some(dir) = &self.dir {
            let mut bytes = Vec::with_capacity(8 + data.len());
            bytes.extend(w.to_le_bytes());
            bytes.extend((h | if big { BIG } else { 0 }).to_le_bytes());
            bytes.extend(&data);
            if std::fs::create_dir_all(dir).is_ok() && std::fs::read(dir.join(host)).ok().as_ref() != Some(&bytes) {
                if let Err(e) = std::fs::write(dir.join(host), bytes) {
                    eprintln!("memrium-web: an icon was not kept: {e}");
                }
            }
        }
        if big {
            self.big.borrow_mut().insert(host.to_string());
        }
        self.known.borrow_mut().insert(host.to_string(), Some(Arc::new(Pic::from_bgra(w, h, data, false, true))));
    }

    pub fn get(&self, url: &str) -> Option<Arc<Pic>> {
        let host = site(url)?;
        if let Some(known) = self.known.borrow().get(host) {
            return known.clone();
        }
        let found = self.dir.as_ref().and_then(|d| std::fs::read(d.join(host)).ok()).and_then(|b| read(&b).map(|(w, h, big, d)| (big, Arc::new(Pic::from_bgra(w, h, d.to_vec(), false, true)))));
        if found.as_ref().is_some_and(|f| f.0) {
            self.big.borrow_mut().insert(host.to_string());
        }
        let pic = found.map(|f| f.1);
        self.known.borrow_mut().insert(host.to_string(), pic.clone());
        pic
    }

    /// Forgets the icons of every site but those of `kept` (the files tell where one has been).
    pub fn forget_all_but<'a>(&self, kept: impl Iterator<Item = &'a str>) {
        let kept: Vec<&str> = kept.filter_map(site).collect();
        self.known.borrow_mut().retain(|host, _| kept.contains(&host.as_str()));
        let Some(files) = self.dir.as_ref().and_then(|d| std::fs::read_dir(d).ok()) else { return };
        for f in files.flatten() {
            if !f.file_name().to_str().is_some_and(|n| kept.contains(&n)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    /// The icon of the site of `url` centred at `at`, `side` across; `glyph` when it has none.
    pub fn draw(&self, ui: &mut Ui<'_>, url: &str, at: [f32; 2], side: f32, glyph: &str, alpha: f32) {
        match self.get(url) {
            Some(p) => ui.picture([at[0] - side / 2.0, at[1] - side / 2.0, side, side], &p, [0.0, 0.0, p.w as f32, p.h as f32], 1.0),
            None => {
                let ink = ui.ink;
                ui.glyph(at[0], at[1], side, glyph, ink, alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_belong_to_hosts_and_are_kept() {
        assert_eq!(site("https://a.org:8/x?y"), Some("a.org:8"));
        assert_eq!(site("file:///etc/passwd"), None);
        assert_eq!(site("https://../x"), None);
        let dir = std::env::temp_dir().join(format!("memrium-web-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Icons::open(&dir).put("https://a.org/", 1, 1, vec![1, 2, 3, 255]);
        Icons::open(&dir).put("https://b.org/", 1, 1, vec![1, 2, 3, 255]);
        let again = Icons::open(&dir);
        assert!(again.get("https://a.org/page").is_some());
        again.forget_all_but(["https://b.org/x"].into_iter());
        assert!(again.get("https://a.org/").is_none() && Icons::open(&dir).get("https://b.org/").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
