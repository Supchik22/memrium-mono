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
    /// by host: whether the icon fills its square (see `filled`)
    filled: RefCell<HashMap<String, bool>>,
}

/// Round corners (a fifth of the side) on an icon that is a plain opaque square, as an app icon is; the others (they have
/// a shape of their own, or are see-through at the corners) are left as they are. Pixels are premultiplied BGRA.
pub fn round_square(w: u32, h: u32, data: &mut [u8]) {
    let at = |x: u32, y: u32| (y * w + x) as usize * 4 + 3;
    if w < 8 || h < 8 || data.len() != (w * h * 4) as usize || [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().any(|&(x, y)| data[at(x, y)] < 250) {
        return;
    }
    round_rect(w, h, data, (w.min(h) as f32 * 0.22).max(2.0));
}

/// Corners of radius `r` pixels, cut with a soft edge, on any picture (premultiplied BGRA).
pub fn round_rect(w: u32, h: u32, data: &mut [u8], r: f32) {
    if data.len() != (w * h * 4) as usize {
        return;
    }
    let (wf, hf) = (w as f32, h as f32);
    for y in 0..h {
        for x in 0..w {
            // the distance outside a rounded rectangle, from the middle of the pixel
            let (px, py) = (x as f32 + 0.5 - wf / 2.0, y as f32 + 0.5 - hf / 2.0);
            let (dx, dy) = (px.abs() - (wf / 2.0 - r), py.abs() - (hf / 2.0 - r));
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r;
            let cover = (0.5 - outside).clamp(0.0, 1.0);
            if cover < 1.0 {
                let i = (y * w + x) as usize * 4;
                for c in &mut data[i..i + 4] {
                    *c = (*c as f32 * cover).round() as u8;
                }
            }
        }
    }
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
        Icons { dir: Some(data_dir.join("icons")), known: Default::default(), big: Default::default(), filled: Default::default() }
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

    /// Whether the icon fills its square (most of it is opaque, as an app's icon): such an icon is shown as it is, any other
    /// (a logo with see-through ground, a round one) needs a plate behind it. No icon: `false`.
    pub fn filled(&self, url: &str) -> bool {
        let Some(host) = site(url) else { return false };
        if let Some(&known) = self.filled.borrow().get(host) {
            return known;
        }
        let Some(pic) = self.get(url) else { return false };
        let (data, w, h) = pic.pixels();
        let opaque = data.chunks_exact(4).filter(|p| p[3] >= 250).count();
        let result = w > 0 && h > 0 && opaque * 100 >= w * h * 82;
        self.filled.borrow_mut().insert(host.to_string(), result);
        result
    }

    /// Whether the site of `url` has a big icon.
    pub fn is_big(&self, url: &str) -> bool {
        // (reading it from the disk is what tells)
        let _ = self.get(url);
        site(url).is_some_and(|h| self.big.borrow().contains(h))
    }

    fn store(&self, url: &str, w: u32, h: u32, mut data: Vec<u8>, big: bool) {
        let Some(host) = site(url) else { return };
        // (an icon that is a plain square gets round corners, so that it sits well on a tile of any shape)
        round_square(w, h, &mut data);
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
        self.filled.borrow_mut().remove(host);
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
        // (the icon of a site is told under the address it was visited at: `www.` before the name or not, it is one site)
        let found = [Some(host.to_string()), host.strip_prefix("www.").map(String::from), (!host.starts_with("www.")).then(|| format!("www.{host}"))]
            .into_iter()
            .flatten()
            .find_map(|h| self.read_file(&h));
        if found.as_ref().is_some_and(|f| f.0) {
            self.big.borrow_mut().insert(host.to_string());
        }
        let pic = found.map(|f| f.1);
        self.known.borrow_mut().insert(host.to_string(), pic.clone());
        pic
    }

    /// The icon kept for exactly this host, and whether it is a big one.
    fn read_file(&self, host: &str) -> Option<(bool, Arc<Pic>)> {
        let bytes = std::fs::read(self.dir.as_ref()?.join(host)).ok()?;
        let (w, h, big, d) = read(&bytes)?;
        let mut d = d.to_vec();
        round_square(w, h, &mut d);
        Some((big, Arc::new(Pic::from_bgra(w, h, d, false, true))))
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
    fn a_site_with_or_without_www_has_the_same_icon() {
        let dir = std::env::temp_dir().join(format!("memrium-web-www-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Icons::open(&dir).put("https://www.a.org/", 1, 1, vec![1, 2, 3, 255]);
        Icons::open(&dir).put("https://b.org/", 1, 1, vec![1, 2, 3, 255]);
        let icons = Icons::open(&dir);
        assert!(icons.get("https://a.org/x").is_some() && icons.get("https://www.b.org/").is_some());
        assert!(icons.get("https://c.org/").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_square_gets_round_corners_and_a_shaped_icon_is_left() {
        let square = vec![255u8; 32 * 32 * 4];
        let mut a = square.clone();
        round_square(32, 32, &mut a);
        // the corner is gone, the middle is as it was, the edge's middle too
        assert_eq!(a[3], 0);
        assert_eq!(&a[(16 * 32 + 16) * 4..][..4], [255; 4]);
        assert_eq!(a[(16 * 32) * 4 + 3], 255);
        // a corner that is see-through: not a plain square
        let mut b = square.clone();
        b[3] = 0;
        let before = b.clone();
        round_square(32, 32, &mut b);
        assert_eq!(b, before);
    }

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
