//! Big icons of sites: an apple-touch-icon, or the biggest of the icons in a site's manifest. WebKit loads favicons only,
//! so the engine tells where the big one is (`Said::TouchIcon`) and it is fetched here, in the background.

use std::process::{Command, Stdio};

/// The sharpest side kept: tiles show icons at 50 px or so, on screens up to twice as dense.
const SIDE: u32 = 128;

/// What the engine says is where the page's big icon is: `icon:URL`, or `manifest:URL` of the manifest that lists them.
pub fn find(told: &str) -> Option<String> {
    if let Some(url) = told.strip_prefix("icon:") {
        return Some(url.to_string());
    }
    let manifest = told.strip_prefix("manifest:")?;
    let text = download(manifest, 500_000).and_then(|b| String::from_utf8(b).ok())?;
    best_of_manifest(&text, manifest)
}

/// The address of the biggest icon (up to 512 px, from 96 px) in a manifest's text, `manifest` being where it was got.
fn best_of_manifest(text: &str, manifest: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    let side = |i: &serde_json::Value| i["sizes"].as_str().and_then(|s| s.split(' ').filter_map(|p| p.split('x').next()?.parse::<u32>().ok()).max()).unwrap_or(0);
    json["icons"]
        .as_array()?
        .iter()
        .filter(|i| i["src"].is_string() && !i["purpose"].as_str().is_some_and(|p| p.contains("monochrome")))
        .map(|i| (side(i), i["src"].as_str().unwrap_or("")))
        .filter(|&(s, _)| (96..=512).contains(&s))
        .max_by_key(|&(s, _)| s)
        .and_then(|(_, src)| join(manifest, src))
}

/// `reference` as an address, seen from the page at `base`.
fn join(base: &str, reference: &str) -> Option<String> {
    if reference.starts_with("https://") || reference.starts_with("http://") {
        return Some(reference.to_string());
    }
    let (scheme, rest) = base.split_once("://")?;
    let origin_end = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(origin_end);
    if let Some(r) = reference.strip_prefix("//") {
        return Some(format!("{scheme}://{r}"));
    }
    if reference.starts_with('/') {
        return Some(format!("{scheme}://{host}{reference}"));
    }
    let dir = path.split(['?', '#']).next().unwrap_or("").rsplit_once('/').map_or("", |d| d.0);
    Some(format!("{scheme}://{host}{dir}/{reference}"))
}

/// The icon at `url` as premultiplied BGRA, made smaller than `SIDE` when it is bigger. `None`: it could not be had, is not
/// a picture, or is too small to be better than a favicon.
pub fn fetch(url: &str) -> Option<(u32, u32, Vec<u8>)> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    decode(&download(url, 3_000_000)?)
}

/// What is at `url`, up to `max` bytes (curl: its own, outside the engine, with no cookies of the browser).
fn download(url: &str, max: u32) -> Option<Vec<u8>> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let file = dir.join(format!("memrium-web-touch-{}-{}", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let got = Command::new("curl")
        .args(["--silent", "--fail", "--location", "--max-time", "20", "--max-filesize", &max.to_string(), "--proto", "=http,https", "--output"])
        .arg(&file)
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let bytes = got.then(|| std::fs::read(&file).ok()).flatten();
    let _ = std::fs::remove_file(&file);
    bytes
}

/// A picture's bytes as the icon of a tile.
fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?;
    if img.width().min(img.height()) < 48 {
        return None;
    }
    let img = if img.width().max(img.height()) > SIDE { img.thumbnail(SIDE, SIDE) } else { img };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = Vec::with_capacity(rgba.len());
    for p in rgba.pixels() {
        let a = p[3] as u32;
        let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        out.extend_from_slice(&[m(p[2]), m(p[1]), m(p[0]), p[3]]);
    }
    Some((w, h, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, pixel: [u8; 4]) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba(pixel));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_big_icon_is_made_smaller_and_premultiplied() {
        let (w, h, data) = decode(&png(512, 512, [255, 0, 0, 128])).unwrap();
        assert_eq!((w, h), (128, 128));
        // BGRA, premultiplied: red at half alpha
        assert_eq!(&data[..4], [0, 0, 128, 128]);
    }

    #[test]
    fn the_biggest_manifest_icon_is_found_and_addresses_are_joined() {
        let text = r#"{"icons":[{"src":"/s.png","sizes":"48x48"},{"src":"i/192.png","sizes":"192x192"},{"src":"m.png","sizes":"512x512","purpose":"monochrome"},{"src":"//cdn.x.org/big.png","sizes":"96x96 384x384"}]}"#;
        assert_eq!(best_of_manifest(text, "https://a.org/app/site.webmanifest").as_deref(), Some("https://cdn.x.org/big.png"));
        assert_eq!(join("https://a.org/app/m.json", "i/1.png").as_deref(), Some("https://a.org/app/i/1.png"));
        assert_eq!(join("https://a.org/app/m.json", "/1.png").as_deref(), Some("https://a.org/1.png"));
        assert_eq!(join("https://a.org", "1.png").as_deref(), Some("https://a.org/1.png"));
        assert_eq!(best_of_manifest("{}", "https://a.org/m"), None);
    }

    #[test]
    fn a_small_picture_or_a_non_picture_is_no_better_than_a_favicon() {
        assert!(decode(&png(32, 32, [1, 2, 3, 255])).is_none());
        assert!(decode(b"<html>not an icon</html>").is_none());
        assert!(fetch("file:///etc/passwd").is_none());
    }
}
