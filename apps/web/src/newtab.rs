//! `memrium://new-tab`: what a new tab shows, drawn by the browser itself: a place to type, and the pages one goes to
//! (the bookmarks first, then the sites visited most).

use crate::look::Colors;
use crate::store::Store;
use crate::toolbar::shown;
use crate::Web;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::ui::{Cursor, Ui};
use chebrium::picture::Pic;
use chebrium::widgets::{self, fit};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub const ADDRESS: &str = "memrium://new-tab";

pub fn is(url: &str) -> bool {
    url.strip_prefix("memrium:").is_some_and(|r| matches!(r.trim_matches('/'), "new-tab" | "newtab"))
}

const TILE: [f32; 2] = [112.0, 108.0];
const COLUMNS: usize = 5;

/// What is offered under the search box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shortcuts {
    /// the bookmarks, then the sites visited most
    Both,
    Visited,
    Bookmarks,
    None,
}

/// The size of the tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    fn factor(self) -> f32 {
        match self {
            Size::Small => 0.82,
            Size::Medium => 1.0,
            Size::Large => 1.25,
        }
    }
}

/// How a shortcut is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tiles {
    /// the icon on a round plate
    Round,
    /// the icon on a rounded square, as an app's
    Square,
    /// a card of its own for each, the icon and its name on it
    Card,
    /// the icon alone, large
    Bare,
    /// a picture of the page as it was last seen, as in Vivaldi
    Preview,
}

/// What is behind everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ground {
    /// the browser's own
    Default,
    Colour,
    Image,
}

/// How the page of a new tab looks (`[newtab]` in the settings file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewTab {
    pub title: String,
    pub show_title: bool,
    pub search: bool,
    pub clock: bool,
    pub shortcuts: Shortcuts,
    /// rows of tiles, 1 to 4
    pub rows: u32,
    pub size: Size,
    pub tiles: Tiles,
    pub ground: Ground,
    /// `#rrggbb`, for `Ground::Colour`
    pub colour: String,
    /// a picture's file, for `Ground::Image`, and how dark it is made (percent) so that the writing reads
    pub image: String,
    pub dim: u32,
    /// on a card that has no picture of its page yet: the site's icon laid over it as a pattern
    pub pattern: bool,
}

impl Default for NewTab {
    fn default() -> NewTab {
        NewTab { title: "Memrium".into(), show_title: true, search: true, clock: false, shortcuts: Shortcuts::Both, rows: 2, size: Size::Medium, tiles: Tiles::Square, ground: Ground::Default, colour: "#101010".into(), image: String::new(), dim: 35, pattern: true }
    }
}

/// `#rrggbb` (or without the `#`) as colours 0..1.
pub fn parse_colour(text: &str) -> Option<[f32; 3]> {
    let t = text.trim().trim_start_matches('#');
    (t.len() == 6 && t.is_ascii()).then(|| u32::from_str_radix(t, 16).ok()).flatten().map(|c| [16, 8, 0].map(|s| ((c >> s) & 255) as f32 / 255.0))
}

/// The picture behind a new tab, read from its file in the background (a photograph takes a moment to decode).
#[derive(Default)]
pub struct Wallpaper {
    path: String,
    pic: Option<Arc<Pic>>,
    reading: Option<Receiver<Option<Pic>>>,
}

impl Wallpaper {
    /// The picture of `path` once it is read (`None` before, and when it cannot be); the program is woken when it is.
    fn get(&mut self, path: &str, waker: Option<chebrium::app::Waker>) -> Option<Arc<Pic>> {
        if path != self.path {
            self.path = path.to_string();
            self.pic = None;
            self.reading = None;
            if !path.is_empty() {
                let (tx, rx) = std::sync::mpsc::channel();
                let file = path.to_string();
                std::thread::spawn(move || {
                    let _ = tx.send(read_picture(&file));
                    if let Some(w) = waker {
                        w.wake();
                    }
                });
                self.reading = Some(rx);
            }
        }
        self.pic.clone()
    }

    /// Takes in a picture that has been read; true when there is one (a frame is wanted).
    pub fn poll(&mut self) -> bool {
        let Some(read) = self.reading.as_ref().and_then(|r| r.try_recv().ok()) else { return false };
        self.reading = None;
        self.pic = read.map(Arc::new);
        true
    }
}

/// A picture's file as a picture that fits a screen: larger ones are made smaller.
fn read_picture(file: &str) -> Option<Pic> {
    let img = image::ImageReader::open(file).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let img = if img.width() > 2560 || img.height() > 1600 { img.thumbnail(2560, 1600) } else { img };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut bgra = Vec::with_capacity(rgba.len());
    for p in rgba.pixels() {
        // (opaque: the colours are as they are)
        bgra.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    Some(Pic::from_bgra(w, h, bgra, true, true))
}

/// A colour for a site that has no icon: the same one each time, from its name, deep enough for white writing.
fn letter_colour(name: &str) -> [f32; 3] {
    tone(name, 0.5, 0.42)
}

/// `rgb` pulled to a quiet tone for the ground of a card: its hue, less of its saturation, dark or light.
fn soft(rgb: [f32; 3], dark: bool) -> [f32; 3] {
    let (hi, lo) = (rgb[0].max(rgb[1]).max(rgb[2]), rgb[0].min(rgb[1]).min(rgb[2]));
    let d = hi - lo;
    if d < 1e-4 {
        return if dark { [0.16; 3] } else { [0.9; 3] };
    }
    let hue = if hi == rgb[0] { ((rgb[1] - rgb[2]) / d).rem_euclid(6.0) } else if hi == rgb[1] { (rgb[2] - rgb[0]) / d + 2.0 } else { (rgb[0] - rgb[1]) / d + 4.0 };
    let (s, l) = if dark { (0.34, 0.2) } else { (0.5, 0.88) };
    let c = (1.0 - (2.0 * l - 1.0f32).abs()) * s;
    let x = c * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m]
}

/// The colour of a name at a saturation and lightness (0..1): the hue is the name's own.
fn tone(name: &str, s: f32, l: f32) -> [f32; 3] {
    let hash = name.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    let hue = (hash % 360) as f32 / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m]
}

/// The first letter of a site's name, in capitals.
fn letter_of(name: &str) -> String {
    name.trim_start_matches("www.").chars().find(|c| c.is_alphanumeric()).map_or_else(|| "?".to_string(), |c| c.to_uppercase().collect())
}

/// (hours, minutes) and the date in local time.
fn now() -> (u32, u32, String) {
    // SAFETY: localtime_r fills the zeroed struct from a valid time_t
    let t = unsafe {
        let at = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&at, &mut tm);
        tm
    };
    (t.tm_hour as u32, t.tm_min as u32, format!("{:02}.{:02}.{}", t.tm_mday, t.tm_mon + 1, t.tm_year + 1900))
}

/// The pages offered, as (address, name): bookmarks, then sites by how often they were visited, one for each host.
pub fn offered(store: &Store, n: usize) -> Vec<(String, String)> {
    offered_by(store, n, Shortcuts::Both)
}

/// The same, from the bookmarks alone, the visits alone, or both.
pub fn offered_by(store: &Store, n: usize, kind: Shortcuts) -> Vec<(String, String)> {
    if kind == Shortcuts::None {
        return Vec::new();
    }
    let host = |url: &str| shown(url).0.to_string();
    let marks = if kind == Shortcuts::Visited { 0 } else { n };
    let mut out: Vec<(String, String)> = store.bookmarks.iter().filter(|b| !b.removed).take(marks).map(|b| (b.url.clone(), if b.title.is_empty() { host(&b.url) } else { b.title.clone() })).collect();
    let mut taken: Vec<String> = out.iter().map(|o| host(&o.0)).collect();
    // visits of each site together; a site is opened at its most visited page
    let mut sites: Vec<(String, u32, &str, u32)> = Vec::new();
    for v in store.history.iter().filter(|v| v.url.starts_with("http")) {
        let h = host(&v.url);
        match sites.iter_mut().find(|s| s.0 == h) {
            Some(s) => {
                s.1 += v.visits;
                if v.visits > s.3 {
                    (s.2, s.3) = (&v.url, v.visits);
                }
            }
            None => sites.push((h, v.visits, &v.url, v.visits)),
        }
    }
    sites.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (h, _, url, _) in sites {
        if kind == Shortcuts::Bookmarks || out.len() >= n {
            break;
        }
        if !taken.contains(&h) {
            out.push((url.to_string(), h.clone()));
            taken.push(h);
        }
    }
    out
}

impl Web {
    pub(crate) fn new_tab_page(&mut self, ui: &mut Ui<'_>, area: [f32; 4], c: Colors, host: &mut Host) {
        let look = self.prefs.newtab.clone();
        // the page comes up when the tab is new: what is on it rises a little and shows, the shortcuts one after another
        let tab_id = self.tabs.peek().map_or(0, |t| t.id);
        let come = self.arrival(tab_id, host);
        let rise = (1.0 - come) * 18.0;
        // behind everything
        let picture = (look.ground == Ground::Image).then(|| self.wallpaper.get(&look.image, self.asked.waker.clone())).flatten();
        let ground = match look.ground {
            Ground::Colour => parse_colour(&look.colour).unwrap_or(c.bar),
            _ => c.bar,
        };
        ui.fill(area, 0.0, ground, 1.0);
        let mut ink = if chebrium_light(ground) { [0.08; 3] } else { [0.96; 3] };
        if let Some(p) = &picture {
            let (iw, ih) = (p.pixels().1 as f32, p.pixels().2 as f32);
            // (the picture covers the page, as much of it as fits, from the middle)
            let scale = (area[2] / iw).max(area[3] / ih);
            let (sw, sh) = (area[2] / scale, area[3] / scale);
            ui.picture(area, p, [(iw - sw) / 2.0, (ih - sh) / 2.0, sw, sh], 1.0);
            ui.fill(area, 0.0, [0.0; 3], look.dim.min(90) as f32 / 100.0);
            ink = [1.0; 3];
        } else if look.ground == Ground::Image {
            // (not read yet, or not a picture: say so, plainly)
            let line = if self.wallpaper.reading.is_some() { "Reading the picture…" } else if look.image.is_empty() { "Choose a picture in the settings" } else { "The picture could not be read" };
            ui.text(area[0] + area[2] / 2.0, area[1] + area[3] - 24.0, line, 12.0, false, ink, 0.5, Align::Center);
        }
        let f = look.size.factor();
        let preview = look.tiles == Tiles::Preview;
        let tile = if preview { [212.0 * f, 164.0 * f] } else { [TILE[0] * f, TILE[1] * f] };
        let mid = area[0] + area[2] / 2.0;
        let columns = (((area[2] - 40.0) / tile[0]) as usize).clamp(2, if preview { COLUMNS } else { COLUMNS + 1 });
        let rows_wanted = look.rows.clamp(1, 4) as usize;
        let pages = offered_by(&self.store, columns * rows_wanted, look.shortcuts);
        let rows = pages.len().div_ceil(columns);
        // from the top down: the time, the name, the place to type, the tiles
        let (clock_h, title_h, search_h) = (if look.clock { 120.0 } else { 0.0 }, if look.show_title { 64.0 } else { 0.0 }, if look.search { 64.0 } else { 0.0 });
        let height = clock_h + title_h + search_h + rows as f32 * tile[1];
        let top = area[1] + ((area[3] - height) * 0.38).max(20.0) + rise;
        ui.push_clip(area);
        let mut y = top;
        if look.clock {
            let (h, m, date) = now();
            ui.text_raw(mid, y + 62.0, &format!("{h:02}:{m:02}"), 72.0, true, ink, 0.95 * come, Align::Center);
            ui.text_raw(mid, y + 96.0, &date, 15.0, false, ink, 0.6 * come, Align::Center);
            y += clock_h;
        }
        if look.show_title {
            ui.text_raw(mid, y + 34.0, &look.title, 34.0, true, ink, 0.92 * come, Align::Center);
            y += title_h;
        }
        if look.search {
            // the place to type is the address field: pressing here puts the keyboard there
            let w = (area[2] - 48.0).clamp(240.0, 540.0);
            let pill = [mid - w / 2.0, y + 2.0, w, 44.0];
            let over = ui.hit(pill);
            let round = ui.corner(22.0);
            ui.boxed("field", if over { "hover" } else { "" }, pill, round, 1.0);
            ui.glyph(pill[0] + 22.0, pill[1] + 22.0, 16.0, "search", ink, 0.6);
            ui.text(pill[0] + 42.0, pill[1] + 27.0, "Search or type an address", 14.0, false, ink, 0.5, Align::Left);
            if over {
                ui.want_cursor(Cursor::Text);
                if ui.click {
                    self.want_address = true;
                    host.redraw = true;
                }
            }
            y += search_h;
        }
        let mut taken = None;
        for (i, (url, name)) in pages.iter().enumerate() {
            let (row, column) = (i / columns, i % columns);
            // (a last row that is not full stands in the middle too)
            let here = (pages.len() - row * columns).min(columns);
            let r = [mid - here as f32 * tile[0] / 2.0 + column as f32 * tile[0], y + 4.0 + row as f32 * tile[1], tile[0], tile[1]];
            let over = ui.hit(r);
            if look.tiles != Tiles::Card {
                widgets::list_row(ui, [r[0] + 4.0, r[1] + 2.0, r[2] - 8.0, r[3] - 8.0], ui.corner(16.0), 0x7eb0_9e00 + i as u64, over, false);
            }
            if over {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    taken = Some(url.clone());
                }
            }
            if preview {
                self.preview_tile(ui, r, url, name, over, ink);
                continue;
            }
            let cx = r[0] + r[2] / 2.0;
            // the plate's side and corner, where the icon is, and where the name
            let (plate, corner, at, name_y) = match look.tiles {
                Tiles::Round => (50.0 * f, 25.0 * f, [cx, r[1] + 36.0 * f], 82.0 * f),
                Tiles::Square => (54.0 * f, 15.0 * f, [cx, r[1] + 37.0 * f], 82.0 * f),
                Tiles::Card => (46.0 * f, 13.0 * f, [cx, r[1] + 38.0 * f], 82.0 * f),
                Tiles::Bare | Tiles::Preview => (58.0 * f, 16.0 * f, [cx, r[1] + 38.0 * f], 86.0 * f),
            };
            if look.tiles == Tiles::Card {
                ui.plate([r[0] + 4.0, r[1] + 2.0, r[2] - 8.0, r[3] - 8.0], ui.corner(18.0), false, over);
            }
            let box_ = [at[0] - plate / 2.0, at[1] - plate / 2.0, plate, plate];
            if self.icons.get(url).is_none() {
                // no icon: the first letter, on a colour that is the site's own
                let name_host = shown(url).0.to_string();
                ui.fill(box_, corner, letter_colour(&name_host), 1.0);
                ui.text_raw(at[0], at[1] + plate * 0.17, &letter_of(&name_host), plate * 0.48, true, [1.0; 3], 0.95, Align::Center);
            } else if self.icons.filled(url) {
                // an icon that fills its square stands as it is (its corners are round already)
                self.icons.draw(ui, url, at, plate * if look.tiles == Tiles::Round { 0.84 } else { 1.0 }, "globe", 1.0);
            } else {
                // any other is put on white, so that its colours are the ones it was drawn for
                let white = if over { 0.92 } else { 1.0 };
                ui.fill(box_, corner, [white; 3], 1.0);
                self.icons.draw(ui, url, at, plate * 0.6, "globe", 1.0);
            }
            let name = fit(ui, name, 12.5, false, r[2] - 16.0);
            ui.text_raw(cx, r[1] + name_y, &name, 12.5, false, ink, 0.85, Align::Center);
        }
        ui.pop_clip();
        if let Some(url) = taken {
            if ui.mods.ctrl {
                self.new_tab(&url);
            } else {
                self.go(&url);
            }
            host.redraw = true;
        }
    }

    /// Whether the minute on the clock of a new tab has gone by since it was drawn.
    /// A shortcut as a card with the page's picture on it and its name below; without a picture, the site's colour and
    /// its icon (or first letter) stand in until the page is seen.
    fn preview_tile(&mut self, ui: &mut Ui<'_>, r: [f32; 4], url: &str, name: &str, over: bool, ink: [f32; 3]) {
        let card = [r[0] + 5.0, r[1] + 3.0, r[2] - 10.0, r[3] - 8.0];
        // (a quiet card: a veil of the ink, a little more under the pointer)
        let dark = ink[0] > 0.5;
        let corner = ui.corner(16.0);
        ui.fill(card, corner, ink, if over { 0.14 } else { 0.07 });
        let pad = 6.0;
        let pic = [card[0] + pad, card[1] + pad, card[2] - 2.0 * pad, (card[2] - 2.0 * pad) * 0.625];
        match self.thumbs.get(url) {
            Some(p) => {
                let (w, h) = (p.pixels().1 as f32, p.pixels().2 as f32);
                ui.picture(pic, &p, [0.0, 0.0, w, h], 1.0);
            }
            None => {
                let site = shown(url).0.to_string();
                // (a soft tone of the site's own colour, dark or light as the page is)
                // (the icon's own colour when it has one; a quiet grey when it has none, and the name's hue with no icon at all)
                let c = match (self.icons.colour(url), self.icons.get(url).is_some()) {
                    (Some(rgb), _) => soft(rgb, dark),
                    (None, true) => if dark { [0.15, 0.155, 0.165] } else { [0.9, 0.9, 0.91] },
                    (None, false) => if dark { tone(&site, 0.32, 0.24) } else { tone(&site, 0.45, 0.86) },
                };
                ui.fill(pic, ui.corner(11.0), c, 1.0);
                // the site's icon as a pattern over the tone: rows shifted by half, one colour, faint
                if self.prefs.newtab.pattern {
                    if let Some(mark) = self.icons.pattern(url, dark) {
                        ui.push_clip(pic);
                        let (cell, size) = (36.0, 22.0);
                        let (columns, rows) = ((pic[2] / cell) as i32 + 2, (pic[3] / cell) as i32 + 2);
                        for row in 0..rows {
                            for column in 0..columns {
                                let (x, y) = (pic[0] + column as f32 * cell + (row % 2) as f32 * cell / 2.0 - cell / 2.0, pic[1] + row as f32 * cell - cell / 3.0);
                                ui.picture([x, y, size, size], &mark, [0.0, 0.0, mark.pixels().1 as f32, mark.pixels().2 as f32], 0.13);
                            }
                        }
                        ui.pop_clip();
                    }
                }
                let letter = if dark { [1.0; 3] } else { [0.15; 3] };
                let at = [pic[0] + pic[2] / 2.0, pic[1] + pic[3] / 2.0];
                if self.icons.get(url).is_some() {
                    let side = if self.icons.is_big(url) { 52.0 } else { 34.0 };
                    self.icons.draw(ui, url, at, side, "globe", 0.9);
                } else {
                    ui.text_raw(at[0], at[1] + 14.0, &letter_of(&site), 42.0, true, letter, 0.8, Align::Center);
                }
            }
        }
        // the name, with the site's small icon before it
        let icon = 14.0;
        let label_x = card[0] + pad + icon + 6.0;
        let name = fit(ui, name, 12.5, false, card[2] - 2.0 * pad - icon - 6.0);
        self.icons.draw(ui, url, [card[0] + pad + icon / 2.0, card[1] + card[3] - 16.0], icon, "globe", 0.7);
        ui.text_raw(label_x, card[1] + card[3] - 11.5, &name, 12.5, false, ink, 0.85, Align::Left);
    }

    pub(crate) fn clock_stale(&mut self) -> bool {
        let minute = unsafe { libc::time(std::ptr::null_mut()) } / 60;
        std::mem::replace(&mut self.clock_minute, minute) != minute
    }
}

fn chebrium_light(c: [f32; 3]) -> bool {
    crate::look::light(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_first_then_sites_once_each() {
        let mut s = Store::default();
        for url in ["https://a.org/one", "https://b.org/", "https://a.org/two", "https://a.org/two", "file:///tmp/x", "https://c.org/"] {
            s.visit(url);
        }
        s.toggle_bookmark("https://c.org/", "Sea");
        let got = offered(&s, 8);
        assert_eq!(got, [("https://c.org/".into(), "Sea".into()), ("https://a.org/two".into(), "a.org".into()), ("https://b.org/".into(), "b.org".into())]);
        assert_eq!(offered(&s, 1).len(), 1);
        assert!(is("memrium://new-tab") && is("memrium:newtab/") && !is("memrium://settings"));
    }

    #[test]
    fn shortcuts_can_be_bookmarks_alone_visits_alone_or_none() {
        let mut s = Store::default();
        for url in ["https://a.org/", "https://b.org/"] {
            s.visit(url);
        }
        s.toggle_bookmark("https://c.org/", "Sea");
        assert_eq!(offered_by(&s, 8, Shortcuts::Bookmarks), [("https://c.org/".to_string(), "Sea".to_string())]);
        assert_eq!(offered_by(&s, 8, Shortcuts::Visited).len(), 2);
        assert!(offered_by(&s, 8, Shortcuts::None).is_empty());
    }

    #[test]
    fn a_colour_is_read_and_the_settings_come_back_from_a_file() {
        assert_eq!(parse_colour("#ff0000"), Some([1.0, 0.0, 0.0]));
        assert_eq!(parse_colour("00ff00"), Some([0.0, 1.0, 0.0]));
        assert_eq!(parse_colour("#fff"), None);
        assert_eq!(parse_colour("#gg0000"), None);
        let n: NewTab = toml::from_str("title = \"Home\"\nclock = true\nshortcuts = \"visited\"\nsize = \"large\"\nground = \"image\"").unwrap();
        assert_eq!((n.title.as_str(), n.clock, n.shortcuts, n.size, n.ground, n.rows), ("Home", true, Shortcuts::Visited, Size::Large, Ground::Image, 2));
        let back: NewTab = toml::from_str(&toml::to_string(&n).unwrap()).unwrap();
        assert_eq!(back, n);
    }
}
