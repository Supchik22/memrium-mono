//! Fonts: telling a package of fonts from a program about fonts (FontForge, a font manager, a rasteriser), and
//! showing a font in itself. The font's file is needed for that: an installed font package has it in the system
//! already; any other is fetched from the binary cache when asked (the card says how big it is first). Its glyphs are
//! drawn with `ttf-parser` and `tiny-skia` into a small sample for the list ("Aa") and a bigger one for the card
//! (`AaBbCc АаБбВв`, pangrams, digits), kept in `~/.cache/memrium/font-previews` so they stay after the files go.

use crate::source::{installable, Msg};
use chebrium::app::Waker;
use chebrium::picture::Pic;
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::Arc;

pub const ICON: u32 = 128;
pub const CARD_W: u32 = 760;
pub const CARD_H: u32 = 300;

/// Words that make a font-related package a program rather than fonts.
const APP_WORDS: [&str; 26] = ["editor", "manager", "management", "viewer", "previewer", "browser", "tool", "tools", "library", "converter", "renderer", "rendering", "rasterizer", "rasteriser", "rasterization", "utility", "utilities", "engine", "program", "application", "generator", "configuration", "subsetter", "compiler", "installer", "server"];

/// Is this a package of fonts (not a program about fonts)?
pub fn is_font_package(attr: &str, name: &str, desc: &str) -> bool {
    let n = name.to_lowercase();
    let d = desc.to_lowercase();
    if attr.starts_with("nerd-fonts.") {
        return true;
    }
    let named = n.ends_with("-fonts") || n.ends_with("-font") || n.ends_with("fonts") || n.starts_with("font-") || n.starts_with("fonts-") || n.contains("-fonts-");
    let said = ["typeface", "font family", "fonts", "font", "typefaces"].iter().any(|w| d.contains(w));
    // (whole words: "programming ligatures" is about a font)
    let app = d.split(|c: char| !c.is_alphanumeric()).chain(n.split(|c: char| !c.is_alphanumeric())).any(|w| APP_WORDS.contains(&w));
    (named || said) && !app
}

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    base.join("memrium/font-previews")
}

/// The files of a preview: the icon and the card's sample, each for a light and a dark window, and the font's name.
pub fn files(key: &str) -> [PathBuf; 5] {
    let d = cache_dir();
    let safe: String = key.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
    [d.join(format!("{safe}-icon-light.png")), d.join(format!("{safe}-icon-dark.png")), d.join(format!("{safe}-card-light.png")), d.join(format!("{safe}-card-dark.png")), d.join(format!("{safe}.txt"))]
}

/// A preview made before.
pub fn have(key: &str) -> bool {
    files(key)[4].is_file()
}

/// The font files of a package's output, the regular one first (the samples are drawn with it).
pub fn font_files(out: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    fn walk(d: &Path, v: &mut Vec<PathBuf>, depth: u32) {
        if depth > 6 {
            return;
        }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, v, depth + 1);
            } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc")) {
                v.push(p);
            }
        }
    }
    walk(&out.join("share/fonts"), &mut v, 0);
    let score = |p: &PathBuf| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let weighted = ["bold", "italic", "light", "thin", "black", "medium", "oblique", "retina", "condensed", "semi", "extra", "heavy", "math", "symbol", "music", "emoji", "sign", "display"].iter().any(|w| n.contains(w));
        // "Regular" first, then a file of no weight at all, then the rest
        let rank = if n.contains("regular") && !weighted { 0 } else if !weighted { 1 } else { 2 };
        (rank, n.contains("mono"), n.len())
    };
    v.sort_by_key(score);
    v
}

struct Pen<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    s: f32,
}

impl ttf_parser::OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(self.x + x1 * self.s, self.y - y1 * self.s, self.x + x * self.s, self.y - y * self.s);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(self.x + x1 * self.s, self.y - y1 * self.s, self.x + x2 * self.s, self.y - y2 * self.s, self.x + x * self.s, self.y - y * self.s);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

/// How wide `text` is at `px` (the characters the font has; the others are left out).
fn width(face: &ttf_parser::Face, text: &str, px: f32) -> f32 {
    let s = px / face.units_per_em() as f32;
    text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(if c == ' ' { px * 0.3 } else { 0.0 }, |a| a as f32 * s)).sum()
}

/// Draw `text` from `x` on the baseline `y`.
fn line(pm: &mut Pixmap, face: &ttf_parser::Face, text: &str, px: f32, mut x: f32, y: f32, rgb: [u8; 3], alpha: u8) {
    let s = px / face.units_per_em() as f32;
    let mut paint = Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], alpha);
    paint.anti_alias = true;
    for c in text.chars() {
        let Some(g) = face.glyph_index(c) else {
            if c == ' ' {
                x += px * 0.3;
            }
            continue;
        };
        let mut pb = PathBuilder::new();
        face.outline_glyph(g, &mut Pen { pb: &mut pb, x, y, s });
        if let Some(path) = pb.finish() {
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
        x += face.glyph_hor_advance(g).unwrap_or(0) as f32 * s;
    }
}

/// The lines a font can show: Latin and Cyrillic letters, pangrams, digits, or CJK when that is what it has.
fn samples(face: &ttf_parser::Face) -> (String, Vec<String>) {
    let has = |t: &str| t.chars().filter(|c| !c.is_whitespace()).all(|c| face.glyph_index(c).is_some());
    let latin = has("AaBbCc");
    let cyr = has("АаБбВв");
    let mut head = Vec::new();
    if latin {
        head.push("AaBbCc");
    }
    if cyr {
        head.push("АаБбВв");
    }
    let mut lines = Vec::new();
    if latin {
        lines.push("The quick brown fox jumps over the lazy dog".to_string());
    }
    if cyr {
        lines.push("Чуєш їх, доцю, га? Кумедна ж ти, прощайся без ґольфів!".to_string());
    }
    if has("0123456789") {
        lines.push("0123456789 !?&@ (){}[]".to_string());
    }
    if head.is_empty() {
        for t in ["永字八法 漢字", "かなカナ", "한글", "Aa"] {
            if has(t) {
                head.push(t);
                break;
            }
        }
    }
    (head.join("  "), lines)
}

/// Keep the top `h` rows of the picture as a PNG.
fn save(pm: &Pixmap, path: &Path, h: u32) -> std::io::Result<()> {
    let h = h.clamp(1, pm.height());
    let rgba: Vec<u8> = pm.pixels()[..(pm.width() * h) as usize].iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    image::save_buffer(path, &rgba, pm.width(), h, image::ColorType::Rgba8).map_err(std::io::Error::other)
}

/// Draw the previews of the font in `file` and keep them under `key`. Returns the font's name.
pub fn make(file: &Path, key: &str) -> Result<String, String> {
    let data = std::fs::read(file).map_err(|e| e.to_string())?;
    let face = ttf_parser::Face::parse(&data, 0).map_err(|e| e.to_string())?;
    let name = face.names().into_iter().filter(|n| n.name_id == ttf_parser::name_id::FULL_NAME || n.name_id == ttf_parser::name_id::FAMILY).find_map(|n| n.to_string()).unwrap_or_default();
    let (head, lines) = samples(&face);
    let f = files(key);
    std::fs::create_dir_all(cache_dir()).map_err(|e| e.to_string())?;
    for (dark, (icon_file, card_file)) in [(false, (&f[0], &f[2])), (true, (&f[1], &f[3]))] {
        let ink = if dark { [235, 238, 245] } else { [28, 30, 36] };
        // the icon: "Aa" as big as it goes
        let mut pm = Pixmap::new(ICON, ICON).ok_or("pixmap")?;
        let aa = if head.starts_with("Aa") || head.is_empty() { "Aa" } else { head.split_whitespace().next().unwrap_or("Aa") };
        let aa: String = aa.chars().take(2).collect();
        let w100 = width(&face, &aa, 100.0).max(1.0);
        let px = (100.0 * (ICON as f32 * 0.86) / w100).min(ICON as f32 * 0.72);
        let w = width(&face, &aa, px);
        line(&mut pm, &face, &aa, px, (ICON as f32 - w) / 2.0, ICON as f32 * 0.5 + px * 0.36, ink, 255);
        // a font of pictures (colour emoji) or of bitmaps has no outlines to draw
        if !pm.pixels().iter().any(|p| p.alpha() > 0) {
            return Err(chebrium::i18n::tr("This font has no outlines to draw (colour or bitmap glyphs)").into_owned());
        }
        save(&pm, icon_file, ICON).map_err(|e| e.to_string())?;
        // the card: the letters big, then the lines, each made to fit the width
        let mut pm = Pixmap::new(CARD_W, CARD_H).ok_or("pixmap")?;
        let fit = |t: &str, want: f32| -> f32 { let w = width(&face, t, want); if w > CARD_W as f32 - 8.0 { want * (CARD_W as f32 - 8.0) / w } else { want } };
        let mut y = 0.0;
        let mut bottom = 0.0f32;
        let hp = fit(&head, 72.0);
        y += hp * 1.05;
        line(&mut pm, &face, &head, hp, 2.0, y, ink, 255);
        bottom = bottom.max(y + hp * 0.3);
        for (i, t) in lines.iter().enumerate() {
            let p = fit(t, if i == 0 { 34.0 } else { 26.0 });
            y += p * 1.45;
            if y > CARD_H as f32 - 4.0 {
                break;
            }
            line(&mut pm, &face, t, p, 2.0, y, ink, 230);
            bottom = bottom.max(y + p * 0.3);
        }
        save(&pm, card_file, bottom.ceil() as u32 + 2).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::write(&f[4], &name);
    Ok(name)
}

/// Make the preview of a package from its output in the store: the first font file that can be read.
pub fn make_from(out: &Path, key: &str) -> Result<String, String> {
    let list = font_files(out);
    if list.is_empty() {
        return Err(chebrium::i18n::tr("No font files that can be shown (bitmap or Type 1 fonts)").into_owned());
    }
    // the file that has the most of the sample's letters (Latin, then Cyrillic) first: a family of many scripts
    // (Noto) is shown by its Latin face, not by its music symbols
    let cover = |f: &PathBuf| -> u8 {
        let Ok(data) = std::fs::read(f) else { return 0 };
        let Ok(face) = ttf_parser::Face::parse(&data, 0) else { return 0 };
        face.glyph_index('A').is_some() as u8 * 2 + face.glyph_index('Б').is_some() as u8
    };
    let mut ranked: Vec<(u8, usize, &PathBuf)> = list.iter().take(600).enumerate().map(|(i, f)| (cover(f), i, f)).collect();
    ranked.sort_by_key(|(c, i, _)| (std::cmp::Reverse(*c), *i));
    let mut last = String::new();
    for f in ranked.iter().map(|(_, _, f)| *f).take(12) {
        match make(f, key) {
            Ok(n) => return Ok(n),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn nix() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]).env("NIXPKGS_ALLOW_UNFREE", "1");
    c
}

/// How big the package is to fetch (its output in the binary cache), on a thread.
pub fn ask_size(system: String, attr: String, tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let inst = installable(&system, &attr);
        // the output's store path first (evaluated here, nothing built), then only that path is asked of the cache:
        // `path-info --store <cache> <installable>` would try to copy the package there
        let path = nix().args(["eval", "--impure", "--raw", &format!("{inst}.outPath")]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|p| p.starts_with("/nix/store/"));
        let out = path.and_then(|p| nix().args(["path-info", "--json", "--store", "https://cache.nixos.org", &p]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok());
        let size = out.filter(|o| o.status.success()).and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok()).and_then(|v| {
            // (an object by store path, or a list, by the version of nix)
            let first = match &v {
                serde_json::Value::Object(m) => m.values().next().cloned(),
                serde_json::Value::Array(a) => a.first().cloned(),
                _ => None,
            }?;
            // what is downloaded (compressed), else the unpacked size
            first.get("downloadSize").or_else(|| first.get("narSize")).and_then(|n| n.as_u64())
        });
        let _ = tx.send(Msg::FontSize(attr, size));
        if let Some(w) = waker {
            w.wake();
        }
    });
}

/// Fetch the package and make its preview, on a thread.
pub fn fetch(system: String, attr: String, key: String, tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let inst = installable(&system, &attr);
        let out = nix().args(["build", "--impure", "--no-link", "--print-out-paths", &inst]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        let r = match out {
            Ok(o) if o.status.success() => {
                let paths: Vec<PathBuf> = String::from_utf8_lossy(&o.stdout).lines().map(PathBuf::from).collect();
                paths.iter().find_map(|p| make_from(p, &key).ok()).ok_or_else(|| chebrium::i18n::tr("No font files that can be shown (bitmap or Type 1 fonts)").into_owned())
            }
            Ok(o) => Err(String::from_utf8_lossy(&o.stderr).lines().rev().find(|l| l.contains("error")).unwrap_or("nix build failed").to_string()),
            Err(e) => Err(e.to_string()),
        };
        let _ = tx.send(Msg::FontReady(key, r));
        if let Some(w) = waker {
            w.wake();
        }
    });
}

/// The installed font packages (of the system and the profiles): make the previews they do not have yet.
pub fn installed(tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let user = std::env::var("USER").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        let roots: Vec<String> = ["/run/current-system/sw".to_string(), format!("/etc/profiles/per-user/{user}"), format!("{home}/.nix-profile")]
            .iter()
            .filter_map(|p| std::fs::canonicalize(p).ok())
            .filter(|p| p.starts_with("/nix/store"))
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        let out = Command::new("nix-store").arg("-q").arg("--references").args(&roots).stderr(Stdio::null()).output();
        let mut text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        // the fonts of `fonts.packages` are not in the system's packages: fontconfig knows where they are
        if let Ok(o) = Command::new("fc-list").args([":", "file"]).stdin(Stdio::null()).stderr(Stdio::null()).output() {
            let mut roots: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.strip_prefix("/nix/store/")).filter_map(|r| r.split('/').next()).map(|r| format!("/nix/store/{r}")).collect();
            roots.sort();
            roots.dedup();
            for r in roots {
                text.push('\n');
                text.push_str(&r);
            }
        }
        let mut done = std::collections::HashSet::new();
        for p in text.lines() {
            if !done.insert(p.trim().to_string()) {
                continue;
            }
            let path = Path::new(p.trim());
            if !path.join("share/fonts").is_dir() {
                continue;
            }
            // the key is the store name without its hash: `fira-code-6.2`
            let Some(key) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.get(33..)).map(str::to_string) else { continue };
            if have(&key) {
                continue;
            }
            let r = make_from(path, &key);
            let _ = tx.send(Msg::FontReady(key, r));
            if let Some(w) = &waker {
                w.wake();
            }
        }
    });
}

/// The previews made, loaded when first drawn.
#[derive(Default)]
pub struct Previews {
    /// key -> ([icon light, icon dark, card light, card dark], the font's name)
    loaded: HashMap<String, Option<([Option<Arc<Pic>>; 4], String)>>,
}

fn pic(path: &Path) -> Option<Arc<Pic>> {
    let img = image::open(path).ok()?.to_rgba8();
    Some(Arc::new(Pic::from_rgba(img.width(), img.height(), img.as_raw())))
}

impl Previews {
    /// The preview of `key` (None when there is none yet).
    pub fn get(&mut self, key: &str) -> Option<&([Option<Arc<Pic>>; 4], String)> {
        if !self.loaded.contains_key(key) {
            let v = have(key).then(|| {
                let f = files(key);
                ([pic(&f[0]), pic(&f[1]), pic(&f[2]), pic(&f[3])], std::fs::read_to_string(&f[4]).unwrap_or_default())
            });
            self.loaded.insert(key.to_string(), v);
        }
        self.loaded.get(key).and_then(|v| v.as_ref())
    }

    /// A preview was made: it is read again.
    pub fn forget(&mut self, key: &str) {
        self.loaded.remove(key);
    }
}

/// The key of a package's preview: its name and version as the store names it.
pub fn key_of(pname: &str, version: &str) -> String {
    if version.is_empty() {
        pname.to_string()
    } else {
        format!("{pname}-{version}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_are_told_from_font_programs() {
        assert!(is_font_package("fira-code", "fira-code", "Monospace font with programming ligatures"));
        assert!(is_font_package("nerd-fonts.jetbrains-mono", "jetbrains-mono", "Nerd Fonts: patched"));
        assert!(is_font_package("noto-fonts", "noto-fonts", "Beautiful and free fonts for many languages"));
        assert!(!is_font_package("fontforge", "fontforge", "Font editor"));
        assert!(!is_font_package("font-manager", "font-manager", "Simple font management for GTK desktop environments"));
        assert!(!is_font_package("freetype", "freetype", "Font rendering engine"));
    }

    #[test]
    fn a_font_is_drawn_in_itself() {
        // any font of the machine will do
        let file = ["/run/current-system/sw/share/fonts/truetype", "/run/current-system/sw/share/X11/fonts"].iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "ttf"));
        let Some(file) = file else { return };
        let key = format!("test-{}", std::process::id());
        let name = make(&file, &key).unwrap();
        assert!(!name.is_empty());
        let f = files(&key);
        assert!(f.iter().all(|p| p.is_file()));
        let img = image::open(&f[0]).unwrap().to_rgba8();
        assert!(img.pixels().any(|p| p[3] > 200), "letters were drawn");
        if let Ok(dir) = std::env::var("FONT_SHOT") {
            let _ = std::fs::copy(&f[2], format!("{dir}/font-card.png"));
        }
        for p in f {
            let _ = std::fs::remove_file(p);
        }
    }
}

