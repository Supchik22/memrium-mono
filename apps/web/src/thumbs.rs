//! Previews of pages for the new tab's shortcuts, as in Vivaldi's speed dial: a small picture of how a site looked when it
//! was last seen. They are taken from the page in front, a moment after it has loaded, and only while the new tab shows
//! previews; they are kept by host, as lossless WebP files in the data folder, and cleared with the history.

use chebrium::picture::Pic;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The size a preview is kept at: 16 : 10, sharp enough for a tile twice as dense as the screen's.
pub const W: u32 = 400;
pub const H: u32 = 250;

/// A host's preview is made again no sooner than this.
const FRESH: Duration = Duration::from_secs(6 * 3600);

#[derive(Default)]
pub struct Thumbs {
    dir: Option<PathBuf>,
    known: RefCell<HashMap<String, Option<Arc<Pic>>>>,
}

impl Thumbs {
    pub fn open(data_dir: &std::path::Path) -> Thumbs {
        Thumbs { dir: Some(data_dir.join("previews")), known: Default::default() }
    }

    fn file(&self, host: &str) -> Option<PathBuf> {
        // (a host is a plain word with dots: nothing that leaves the folder)
        (!host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:".contains(&b)) && !host.starts_with('.')).then(|| self.dir.as_ref().map(|d| d.join(format!("{}.webp", host.replace(':', "_"))))).flatten()
    }

    /// Whether the host has a preview that is new enough.
    pub fn fresh(&self, host: &str) -> bool {
        self.file(host).and_then(|f| std::fs::metadata(f).ok()).and_then(|m| m.modified().ok()).is_some_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age < FRESH))
    }

    /// The preview of the host of `url`, with round corners.
    pub fn get(&self, url: &str) -> Option<Arc<Pic>> {
        let host = crate::icons::site(url)?;
        if let Some(known) = self.known.borrow().get(host) {
            return known.clone();
        }
        let pic = self.file(host).and_then(|f| std::fs::read(f).ok()).and_then(|b| image::load_from_memory(&b).ok()).map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut bgra: Vec<u8> = rgba.pixels().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            crate::icons::round_rect(w, h, &mut bgra, w as f32 * 0.05);
            Arc::new(Pic::from_bgra(w, h, bgra, false, true))
        });
        self.known.borrow_mut().insert(host.to_string(), pic.clone());
        pic
    }

    /// Keeps the picture of a page (premultiplied BGRA, `w` × `h`) as the host's preview: the top of the page, made to fit.
    pub fn put(&self, host: &str, bgra: &[u8], w: u32, h: u32) {
        let (Some(file), Some(small)) = (self.file(host), fit(bgra, w, h)) else { return };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut out = Vec::new();
        let encoded = image::codecs::webp::WebPEncoder::new_lossless(&mut out).encode(small.as_raw(), W, H, image::ExtendedColorType::Rgba8).is_ok();
        if encoded && std::fs::write(&file, out).is_ok() {
            self.known.borrow_mut().remove(host);
        }
    }

    /// Forgets every preview (the history that told where one had been is gone).
    pub fn clear(&self) {
        self.known.borrow_mut().clear();
        let Some(files) = self.dir.as_ref().and_then(|d| std::fs::read_dir(d).ok()) else { return };
        for f in files.flatten() {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// The page's picture made `W` × `H`: scaled to cover it and cut from the top left, where a page says what it is.
fn fit(bgra: &[u8], w: u32, h: u32) -> Option<image::RgbaImage> {
    if w < 64 || h < 64 || bgra.len() != (w * h * 4) as usize {
        return None;
    }
    // (a page that is one colour all over has not drawn yet, or draws nothing: no use)
    let first = &bgra[..4];
    if bgra.chunks_exact(4).step_by(97).all(|p| p == first) {
        return None;
    }
    let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let img = image::RgbaImage::from_raw(w, h, rgba)?;
    let scale = (W as f32 / w as f32).max(H as f32 / h as f32);
    let (sw, sh) = (((w as f32 * scale).ceil() as u32).max(W), ((h as f32 * scale).ceil() as u32).max(H));
    let big = image::imageops::resize(&img, sw, sh, image::imageops::FilterType::Triangle);
    Some(image::imageops::crop_imm(&big, 0, 0, W, H).to_image())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_cut_to_a_preview_from_the_top_and_blank_ones_are_refused() {
        // a page 1000 × 500: red on top, blue below
        let mut page = Vec::new();
        for y in 0..500 {
            for _ in 0..1000 {
                page.extend_from_slice(if y < 250 { &[0, 0, 255, 255] } else { &[255, 0, 0, 255] });
            }
        }
        let small = fit(&page, 1000, 500).unwrap();
        assert_eq!(small.dimensions(), (W, H));
        // (RGBA now: the top is red)
        assert_eq!(small.get_pixel(10, 10).0, [255, 0, 0, 255]);
        assert!(fit(&vec![255u8; 1000 * 500 * 4], 1000, 500).is_none());
        assert!(fit(&page[..100], 1000, 500).is_none());
    }

    #[test]
    fn a_preview_is_kept_by_host_and_read_back_with_round_corners() {
        let dir = std::env::temp_dir().join(format!("memrium-web-previews-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Thumbs::open(&dir);
        let mut page = Vec::new();
        for y in 0..400u32 {
            for x in 0..640u32 {
                page.extend_from_slice(&[(x % 251) as u8, (y % 241) as u8, 90, 255]);
            }
        }
        assert!(!t.fresh("a.org"));
        t.put("a.org", &page, 640, 400);
        assert!(t.fresh("a.org") && !t.fresh("b.org"));
        let pic = Thumbs::open(&dir).get("https://a.org/x").expect("read back");
        let (data, w, h) = pic.pixels();
        assert_eq!((w, h), (W as usize, H as usize));
        // the corner is cut, the middle is there
        assert_eq!(data[3], 0);
        assert_eq!(data[(125 * W as usize + 200) * 4 + 3], 255);
        t.put("../evil", &page, 640, 400);
        assert!(!dir.join("../evil.webp").exists());
        t.clear();
        assert!(Thumbs::open(&dir).get("https://a.org/").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
