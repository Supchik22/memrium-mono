//! UI text for the shell: a line rasteriser on top of the glyph engine (`glyphs`). The renderer packs the results into a
//! glyph-line atlas and the glass shader draws them as quads (see `Label` in renderer.rs).

use crate::glyphs::{Font, Metrics};
use std::process::Command;

/// The bundled Inter faces, for programs that lay their own text out (a terminal).
pub const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.otf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.otf");

pub struct TextFonts {
    regular: Font,
    bold: Font,
    /// The monospace face of code, found when first needed (see `mono_font`).
    mono: std::sync::OnceLock<Font>,
    /// Rasterised glyphs by (character, pixel size, weight). A glyph's bitmap does not depend on where on the line it
    /// sits, so a new line (a file name scrolled into view, a clock's next second) is put together from glyphs already
    /// drawn instead of filling every outline again. A mutex rather than a cell: the shell's renderer keeps its fonts
    /// in a struct that must stay shareable.
    glyphs: std::sync::Mutex<std::collections::HashMap<u64, (Metrics, Vec<u8>), std::hash::BuildHasherDefault<crate::soft::Prehashed>>>,
}

/// The glyph cache's key: character, size and weight packed into one number (no two glyphs share one) and spread over
/// all bits by an odd multiplier, so the map needs no hashing of its own.
fn glyph_key(c: char, size: u32, bold: bool, mono: bool, phase: u32) -> u64 {
    ((mono as u64) << 58 | (c as u64) << 35 | (phase as u64) << 33 | (bold as u64) << 32 | size as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// How many places between two whole pixels a glyph can sit at.
const PHASES: u32 = 4;

/// The coverage curve: a little more weight in the mid-tones, because plain linear coverage of dark-on-light text looks
/// thin and pale on screens (`CHEBRIUM_TEXT_CONTRAST`, 1 = none, lower = bolder; default 0.82).
fn contrast() -> &'static [u8; 256] {
    static LUT: std::sync::OnceLock<[u8; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| {
        let g: f32 = std::env::var("CHEBRIUM_TEXT_CONTRAST").ok().and_then(|v| v.parse().ok()).unwrap_or(0.82f32).clamp(0.4, 1.5);
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = ((i as f32 / 255.0).powf(g) * 255.0 + 0.5).min(255.0) as u8;
        }
        t
    })
}

/// Glyphs kept at most; a program that cycles through many sizes or scripts starts over rather than grow (about a
/// megabyte at UI sizes).
const GLYPHS_KEPT: usize = 4096;

/// The font fontconfig gives for `pattern`, at `weight` when it is a variable one.
fn load_font(pattern: &str, weight: f32) -> Option<Font> {
    let out = Command::new("fc-match").args(["-f", "%{file}\n%{index}", pattern]).output().ok()?;
    let said = String::from_utf8(out.stdout).ok()?;
    let (path, index) = said.split_once('\n')?;
    // (the upper half of fontconfig's index names an instance of a variable font)
    let index = index.trim().parse::<u32>().unwrap_or(0) & 0xffff;
    Font::from_face(std::fs::read(path).ok()?, index, weight)
}

/// The family of a font as GTK writes it: `Noto Sans,  10` or `Cantarell 11`.
fn family(setting: &str) -> Option<&str> {
    let name = match setting.split_once(',') {
        Some((name, _)) => name,
        None => setting.trim_end().trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'),
    };
    Some(name.trim()).filter(|n| !n.is_empty())
}

/// The desktop's interface font: what GTK's settings name, or else fontconfig's `system-ui`. `CHEBRIUM_FONT` names
/// another.
fn desktop_family() -> String {
    if let Ok(name) = std::env::var("CHEBRIUM_FONT") {
        return name;
    }
    // a style file may name the font of the interface
    if let Some(font) = crate::stylesheet::active().map(|s| s.rules(false).font.clone()).filter(|f| !f.is_empty()) {
        return font;
    }
    crate::sysicons::setting("gtk-3.0/settings.ini", "[Settings]", "gtk-font-name").and_then(|s| family(&s).map(str::to_string)).unwrap_or_else(|| "system-ui".into())
}

/// One rasterised line: R8 coverage, with the baseline `ascent` pixels below the top.
pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub ascent: f32,
    /// the line's advance width, so it need not be measured again
    pub width: f32,
    pub bitmap: Vec<u8>,
}

impl TextFonts {
    /// The desktop's interface font through fontconfig; the bundled Inter where there is none (or when
    /// `CHEBRIUM_FONT=bundled`, and in tests, which measure the same on every machine).
    pub fn load() -> TextFonts {
        let name = desktop_family();
        if !cfg!(test) && name != "bundled" {
            let regular = load_font(&format!("{name}:weight=regular"), 400.0);
            if let Some(regular) = regular {
                let bold = load_font(&format!("{name}:weight=semibold"), 600.0).unwrap_or_else(|| regular.clone());
                return TextFonts { regular, bold, mono: Default::default(), glyphs: Default::default() };
            }
        }
        let bundled = |b| Font::from_static(b).expect("the bundled font");
        TextFonts { regular: bundled(INTER_REGULAR), bold: bundled(INTER_SEMIBOLD), mono: Default::default(), glyphs: Default::default() }
    }

    /// The face of code: `CHEBRIUM_CODE_FONT`, else what fontconfig gives for `monospace` (the desktop's own). Chebrium
    /// carries no monospace font of its own, so where the system has none the interface font stands in. Found on first
    /// use: a program that shows no code does not parse one.
    fn mono_font(&self) -> &Font {
        self.mono.get_or_init(|| {
            let wanted = std::env::var("CHEBRIUM_CODE_FONT").ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "monospace".into());
            load_font(&format!("{wanted}:weight=regular"), 400.0).unwrap_or_else(|| self.regular.clone())
        })
    }

    fn face(&self, bold: bool, mono: bool) -> &Font {
        if mono {
            self.mono_font()
        } else if bold {
            &self.bold
        } else {
            &self.regular
        }
    }

    pub fn width(&self, text: &str, px: f32, bold: bool) -> f32 {
        self.width_in(text, px, bold, false)
    }

    pub fn width_in(&self, text: &str, px: f32, bold: bool, mono: bool) -> f32 {
        let f = self.face(bold, mono);
        let mut total = 0.0;
        let mut it = text.chars().peekable();
        while let Some(c) = it.next() {
            total += f.advance(c, px) + it.peek().map_or(0.0, |&n| f.kern(c, n, px));
        }
        total
    }

    pub fn rasterize(&self, text: &str, px: f32, bold: bool) -> Raster {
        self.rasterize_in(text, px, bold, false)
    }

    /// `mono`: in the face of code (never bold: it has the one weight).
    pub fn rasterize_in(&self, text: &str, px: f32, bold: bool, mono: bool) -> Raster {
        let f = self.face(bold, mono);
        let bold = bold && !mono;
        let lm = f.horizontal_line_metrics(px).expect("font has no horizontal metrics");
        let (asc, desc) = (lm.ascent.ceil(), (-lm.descent).ceil());
        let mut cache = self.glyphs.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() > GLYPHS_KEPT {
            cache.clear();
        }
        let size = px.to_bits();
        let chars: Vec<char> = text.chars().collect();
        // where each glyph's origin falls (pen, with the pair adjustments), and the cached bitmap for its place between pixels
        let mut at: Vec<(f32, u32)> = Vec::with_capacity(chars.len());
        let mut pen = 1.0f32;
        for (i, &c) in chars.iter().enumerate() {
            let phase = (((pen - pen.floor()) * PHASES as f32).round() as u32).min(PHASES);
            // (the last phase is the next pixel's first)
            let (whole, phase) = if phase == PHASES { (pen.floor() + 1.0, 0) } else { (pen.floor(), phase) };
            at.push((whole, phase));
            cache.entry(glyph_key(c, size, bold, mono, phase)).or_insert_with(|| {
                let (m, mut bm) = f.rasterize_at(c, px, phase as f32 / PHASES as f32);
                let lut = contrast();
                for v in bm.iter_mut() {
                    *v = lut[*v as usize];
                }
                (m, bm)
            });
            pen += f.advance(c, px) + chars.get(i + 1).map_or(0.0, |&n| f.kern(c, n, px));
        }
        let w = pen.ceil() as usize + 3;
        let h = (asc + desc) as usize + 2;
        let mut bitmap = vec![0u8; w * h];
        for (&c, &(whole, phase)) in chars.iter().zip(&at) {
            let (m, bm) = &cache[&glyph_key(c, size, bold, mono, phase)];
            let m = *m;
            let x0 = whole as i32 + m.xmin;
            let y0 = asc as i32 + 1 - m.ymin - m.height as i32;
            for row in 0..m.height {
                for col in 0..m.width {
                    let (x, y) = (x0 + col as i32, y0 + row as i32);
                    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                        let d = &mut bitmap[y as usize * w + x as usize];
                        *d = d.saturating_add(bm[row * m.width + col]);
                    }
                }
            }
        }
        Raster { w, h, ascent: asc + 1.0, width: pen - 1.0, bitmap }
    }
}

#[cfg(test)]
mod code_tests {
    #[test]
    fn code_is_in_a_face_where_every_character_is_as_wide() {
        let f = super::TextFonts::load();
        let (narrow, wide) = (f.width_in("iiiiiiii", 13.0, false, true), f.width_in("WWWWWWWW", 13.0, false, true));
        if (narrow - wide).abs() > 0.5 {
            eprintln!("skipped: this machine has no monospace font ({narrow} against {wide})");
            return;
        }
        // (and the interface font is not monospace, so the two are told apart)
        assert!((f.width_in("iiiiiiii", 13.0, false, false) - f.width_in("WWWWWWWW", 13.0, false, false)).abs() > 1.0);
    }
}

#[cfg(test)]
mod family_tests {
    #[test]
    fn gtk_names_its_font_two_ways() {
        assert_eq!(super::family("Noto Sans,  10"), Some("Noto Sans"));
        assert_eq!(super::family("Cantarell 11"), Some("Cantarell"));
        assert_eq!(super::family(" 10"), None);
    }
}

#[cfg(test)]
mod look {
    /// `TEXT_OUT=<png>`: a few lines as the shell draws them, dark on light, enlarged 4x so the spacing can be judged.
    #[test]
    fn lines_to_png() {
        let Ok(out) = std::env::var("TEXT_OUT") else { return };
        let f = super::TextFonts::load();
        let lines = [("Settings  AVATAR To Wa Ty — Memrium 12:34", 13.0), ("The quick brown fox jumps over the lazy dog", 11.0), ("Налаштування та Файли: Швидкий перегляд", 13.0)];
        let (w, h) = (420usize, 3 * 26);
        let mut img = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([246, 246, 248, 255]));
        for (i, (t, px)) in lines.iter().enumerate() {
            let r = f.rasterize(t, *px, false);
            for y in 0..r.h {
                for x in 0..r.w {
                    let a = r.bitmap[y * r.w + x] as f32 / 255.0;
                    let (px_, py_) = (8 + x, 4 + i * 26 + y);
                    if px_ < w && py_ < h {
                        let v = (246.0 * (1.0 - a) + 25.0 * a) as u8;
                        img.put_pixel(px_ as u32, py_ as u32, image::Rgba([v, v, v, 255]));
                    }
                }
            }
        }
        image::imageops::resize(&img, w as u32 * 3, h as u32 * 3, image::imageops::FilterType::Nearest).save(out).unwrap();
    }
}
