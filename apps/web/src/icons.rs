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
    /// by host and light or dark ground: the icon as a one-colour shape for a pattern (see `pattern`)
    patterns: RefCell<HashMap<(String, bool), Option<Arc<Pic>>>>,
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

/// The mark of an icon as coverage (0..255) on a `SIDE` × `SIDE` square, by averaging boxes of the picture (premultiplied
/// BGRA). `filled`: the icon has no see-through ground, so the mark is what differs in lightness from its ground.
fn silhouette(data: &[u8], w: u32, h: u32, filled: bool) -> Option<(Vec<u8>, u32)> {
    const SIDE: u32 = 40;
    if w == 0 || h == 0 || data.len() != (w * h * 4) as usize {
        return None;
    }
    let lum = |p: &[u8]| (0.114 * p[0] as f32 + 0.587 * p[1] as f32 + 0.299 * p[2] as f32) / p[3].max(1) as f32 * 255.0;
    // the ground of the icon is the lightness most of it has (not the average: the mark pulls that)
    let mut buckets = [0u32; 16];
    for p in data.chunks_exact(4).filter(|p| p[3] > 200) {
        buckets[(lum(p) as usize / 16).min(15)] += 1;
    }
    let ground = buckets.iter().enumerate().max_by_key(|b| b.1).map_or(0.0, |(i, _)| i as f32 * 16.0 + 8.0);
    let mut out = vec![0u8; (SIDE * SIDE) as usize];
    let mut any = false;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (x0, x1) = (x * w / SIDE, ((x + 1) * w / SIDE).max(x * w / SIDE + 1).min(w));
            let (y0, y1) = (y * h / SIDE, ((y + 1) * h / SIDE).max(y * h / SIDE + 1).min(h));
            let (mut acc, mut count) = (0.0f32, 0.0f32);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let p = &data[((yy * w + xx) * 4) as usize..][..4];
                    let a = p[3] as f32 / 255.0;
                    acc += if filled { (((lum(p) - ground).abs() - 14.0).max(0.0) / 255.0 * 2.6 * a).min(1.0) } else { a };
                    count += 1.0;
                }
            }
            let v = (acc / count).clamp(0.0, 1.0);
            any |= v > 0.2;
            out[(y * SIDE + x) as usize] = (v * 255.0) as u8;
        }
    }
    any.then_some((out, SIDE))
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
        Icons { dir: Some(data_dir.join("icons")), known: Default::default(), big: Default::default(), filled: Default::default(), patterns: Default::default() }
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

    /// The icon as a shape in one colour (white on a dark ground, black on a light one), for laying over a card as a pattern.
    /// An icon with see-through ground gives its outline; one that fills its square gives what is lighter or darker than the
    /// rest of it, which is the mark. `None`: no icon.
    pub fn pattern(&self, url: &str, dark: bool) -> Option<Arc<Pic>> {
        let host = site(url)?.to_string();
        if let Some(known) = self.patterns.borrow().get(&(host.clone(), dark)) {
            return known.clone();
        }
        let filled = self.filled(url);
        let pic = self.get(url).and_then(|p| {
            let (data, w, h) = p.pixels();
            let (mask, side) = silhouette(data, w as u32, h as u32, filled)?;
            let tone: u32 = if dark { 255 } else { 0 };
            let bgra: Vec<u8> = mask.iter().flat_map(|&a| { let v = (tone * a as u32 / 255) as u8; [v, v, v, a] }).collect();
            Some(Arc::new(Pic::from_bgra(side, side, bgra, false, true)))
        });
        self.patterns.borrow_mut().insert((host, dark), pic.clone());
        pic
    }

    /// The colour the icon is known by (its most colourful part, as RGB 0..1), or `None` for an icon with no colour to speak
    /// of (black, white, grey): a card for such a site is better left neutral.
    pub fn colour(&self, url: &str) -> Option<[f32; 3]> {
        let p = self.get(url)?;
        let (data, w, h) = p.pixels();
        let _ = (w, h);
        let (mut acc, mut weight) = ([0.0f32; 3], 0.0f32);
        for px in data.chunks_exact(4).filter(|px| px[3] > 128) {
            let a = px[3] as f32;
            let c = [px[2] as f32 / a, px[1] as f32 / a, px[0] as f32 / a];
            let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
            let weight_here = (hi - lo).powi(2) * (hi.max(0.3));
            for k in 0..3 {
                acc[k] += c[k] * weight_here;
            }
            weight += weight_here;
        }
        let n = (data.len() / 4) as f32;
        (weight > n * 0.02).then(|| acc.map(|v| (v / weight).clamp(0.0, 1.0)))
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
        self.patterns.borrow_mut().retain(|k, _| k.0 != host);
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
    fn an_icon_gives_a_one_colour_shape_for_a_pattern() {
        // a see-through icon with a square mark in the middle: the shape is the mark
        let mut data = vec![0u8; 32 * 32 * 4];
        for y in 8..24 {
            for x in 8..24 {
                data[(y * 32 + x) * 4..][..4].copy_from_slice(&[200, 100, 50, 255]);
            }
        }
        let (mask, side) = silhouette(&data, 32, 32, false).unwrap();
        assert_eq!(mask[(side * side / 2 + side / 2) as usize], 255);
        assert_eq!(mask[0], 0);
        // a filled white square with a dark mark: the mark shows, the rest does not
        let mut filled = vec![255u8; 32 * 32 * 4];
        for y in 10..22 {
            for x in 10..22 {
                filled[(y * 32 + x) * 4..][..4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        let (mask, side) = silhouette(&filled, 32, 32, true).unwrap();
        assert!(mask[(side * side / 2 + side / 2) as usize] > 200 && mask[0] < 40);
        // nothing to show: no pattern
        assert!(silhouette(&vec![0u8; 32 * 32 * 4], 32, 32, false).is_none());
        let dir = std::env::temp_dir().join(format!("memrium-web-pattern-{}", std::process::id()));
        let icons = Icons::open(&dir);
        icons.put("https://a.org/", 32, 32, data);
        assert!(icons.pattern("https://a.org/", true).is_some() && icons.pattern("https://nobody.org/", true).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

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
