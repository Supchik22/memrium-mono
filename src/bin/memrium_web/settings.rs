//! The browser's own settings: kept in `web.toml` beside the other programs' settings, changed in a tab of their own
//! (Ctrl+, or the ⋮ menu), with the bookmarks, the history and the sizes of sites beside them.

use crate::look::Colors;
use crate::tabs::Own;
use crate::{cmd, Web, SETTINGS_PAGE};
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::form::Form;
use chebrium::ui::Ui;
use chebrium::widgets::{self, fit, round_button, Round};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The search engines offered: what is kept, the name shown, and where the words go.
const SEARCHES: [(&str, &str, &str); 4] = [
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("google", "Google", "https://www.google.com/search?q="),
    ("brave", "Brave", "https://search.brave.com/search?q="),
    ("startpage", "Startpage", "https://www.startpage.com/sp/search?query="),
];

/// The layouts: what is kept and the name shown.
const LAYOUTS: [(&str, &str); 2] = [("rows", "Two rows"), ("panel", "One panel")];

/// The header's colour: its kinds as the picker names them, and the colours offered for one's own.
const HEADERS: [(&str, &str); 3] = [("default", "Theme"), ("accent", "Accent"), ("page", "From page")];
const OWN: usize = HEADERS.len();
const COLORS: [&str; 8] = ["#2b2d31", "#1f3a5f", "#1e4d3b", "#47306b", "#6b2d45", "#8a4b2a", "#e8dcc8", "#dbe7f6"];
/// The panel's heights.
const HEIGHTS: [(u32, &str); 3] = [(40, "Slim"), (46, "Usual"), (54, "Roomy")];

const HOME: &str = "https://duckduckgo.com/";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// a first part of `SEARCHES`
    pub search: String,
    /// what a new tab and "home" show
    pub home: String,
    /// the tabs of last time come back
    pub restore: bool,
    pub bookmarks_bar: bool,
    /// the same in the single panel, where they are hidden unless asked for
    pub panel_bookmarks: bool,
    /// "rows" (tabs over a toolbar) or "panel" (one row, the front tab being the address field)
    pub layout: String,
    /// "default", "accent", "page" (the colour the page asks for) or `#rrggbb`
    pub header: String,
    /// liquid glass: a see-through header with controls of glass; how see-through, percent
    pub glass: bool,
    pub glass_clear: u32,
    /// the single panel: its height, the front tab's part of the tabs' room (percent), others as icons alone
    pub panel_height: u32,
    pub front_share: u32,
    pub icon_tabs: bool,
    pub history_buttons: bool,
    pub reload_button: bool,
    /// ads and trackers blocked, and the sites left alone
    pub block_ads: bool,
    pub unblocked: Vec<String>,
    /// the size pages are shown at where a site has none of its own, percent
    pub zoom: u32,
    pub round_selection: bool,
    pub moving_selection: bool,
    pub moving_tabs: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { search: SEARCHES[0].0.into(), home: HOME.into(), restore: true, bookmarks_bar: true, panel_bookmarks: false, layout: LAYOUTS[0].0.into(), header: "default".into(), glass: false, glass_clear: 55, panel_height: 46, front_share: 42, icon_tabs: false, history_buttons: true, reload_button: true, block_ads: true, unblocked: Vec::new(), zoom: crate::zoom::USUAL, round_selection: true, moving_selection: true, moving_tabs: true }
    }
}

impl Prefs {
    pub fn path() -> PathBuf {
        memrium_de::theme::config_dir().join("web.toml")
    }

    pub fn load(path: &std::path::Path) -> Prefs {
        std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) {
        let Ok(text) = toml::to_string_pretty(self) else { return };
        // written whole, then put in place: a reader never sees half a file
        let tmp = path.with_extension("toml.new");
        let done = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&tmp, text)).and_then(|_| std::fs::rename(&tmp, path));
        if let Err(e) = done {
            eprintln!("memrium_web: cannot save {}: {e}", path.display());
        }
    }

    pub fn compact(&self) -> bool {
        self.layout == LAYOUTS[1].0
    }

    /// Whether the bookmarks bar shows, in the layout in use.
    pub fn marks_bar_mut(&mut self) -> &mut bool {
        if self.compact() {
            &mut self.panel_bookmarks
        } else {
            &mut self.bookmarks_bar
        }
    }

    pub fn panel(&self) -> crate::tabs::Panel {
        crate::tabs::Panel { height: self.panel_height.clamp(38, 58) as f32, share: self.front_share.clamp(30, 70) as f32 / 100.0, icons_only: self.icon_tabs }
    }

    fn header_at(&self) -> usize {
        HEADERS.iter().position(|h| h.0 == self.header).unwrap_or(OWN)
    }

    fn search_at(&self) -> usize {
        SEARCHES.iter().position(|s| s.0 == self.search).unwrap_or(0)
    }

    /// The address that searches, up to the words.
    pub fn search_url(&self) -> &'static str {
        SEARCHES[self.search_at()].2
    }

    pub fn home(&self) -> String {
        crate::address(&self.home, self.search_url()).unwrap_or_else(|| HOME.into())
    }
}

/// The sections of the settings, down the left side.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Section {
    #[default]
    General,
    Look,
    Pages,
    Bookmarks,
    History,
    Privacy,
    About,
}

const SECTIONS: [(Section, &str, &str); 7] = [
    (Section::General, "settings", "General"),
    (Section::Look, "palette", "Look"),
    (Section::Pages, "globe", "Pages"),
    (Section::Bookmarks, "star", "Bookmarks"),
    (Section::History, "history", "History"),
    (Section::Privacy, "lock", "Privacy"),
    (Section::About, "info", "About"),
];

impl Section {
    /// Its part of the address: `memrium://settings/privacy`.
    fn slug(self) -> String {
        SECTIONS.iter().find(|s| s.0 == self).map_or_else(String::new, |s| s.2.to_ascii_lowercase())
    }

    pub fn address(self) -> String {
        match self {
            Section::General => SETTINGS_PAGE.into(),
            other => format!("{SETTINGS_PAGE}/{}", other.slug()),
        }
    }

    /// Whether `url` is one of the browser's own pages, and the section it names (`None`: no particular one). As in
    /// Chromium, history, bookmarks and "about" also have short addresses.
    pub fn of(url: &str) -> Option<Option<Section>> {
        let rest = url.strip_prefix("memrium:")?.trim_start_matches('/').trim_end_matches('/');
        let named = |name: &str| SECTIONS.iter().map(|s| s.0).find(|s| s.slug() == name);
        match rest.strip_prefix("settings") {
            Some("") => Some(None),
            Some(part) => named(part.strip_prefix('/')?).map(Some),
            None => named(rest).filter(|s| matches!(s, Section::History | Section::Bookmarks | Section::About)).map(Some),
        }
    }
}

/// What the settings tab shows.
#[derive(Default)]
pub struct Page {
    pub section: Section,
    scroll: f32,
    /// the home address while it is typed
    home: String,
    /// how tall the section was drawn last
    height: f32,
}

const PITCH: f32 = 42.0;
/// Visits listed in the history.
const SHOWN: usize = 200;

/// A card of `n` rows with a title over it; where the next one starts.
fn card(ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], title: &str, n: usize, rows: impl FnOnce(&mut Ui<'_>, &mut Form)) -> f32 {
    let ink = ui.ink;
    let head = if title.is_empty() { 0.0 } else { 22.0 };
    if head > 0.0 {
        ui.text(x + 4.0, y + 12.0, title, 13.0, true, ink, 0.7, Align::Left);
    }
    let r = [x, y + head, w, n as f32 * PITCH + 12.0];
    ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 15.0, ink, 0.09);
    ui.fill(r, 14.0, c.bar, 1.0);
    let mut f = Form::new(x + 18.0, r[1] + 6.0 + PITCH / 2.0, w - 36.0, PITCH);
    rows(ui, &mut f);
    r[1] + r[3] + 24.0
}

/// What a press in a list of pages asked for.
enum Asked {
    Open(String),
    Remove(usize),
}

/// A row of a list of pages: its name, its address, and a button at the end when `remove` names its glyph.
fn page_row(ui: &mut Ui<'_>, icons: &crate::icons::Icons, f: &mut Form, i: usize, [name, url]: [&str; 2], remove: Option<&str>) -> Option<Asked> {
    let ink = ui.ink;
    let r = [f.x - 10.0, f.y - PITCH / 2.0 + 2.0, f.cw + 20.0, PITCH - 4.0];
    let button = [f.x + f.cw - 22.0, f.y];
    let on_button = remove.is_some() && ui.hit([button[0] - 14.0, button[1] - 14.0, 28.0, 28.0]);
    let over = ui.hit(r);
    if over {
        ui.fill(r, 10.0, ink, 0.07);
    }
    icons.draw(ui, url, [f.x + 8.0, f.y], 16.0, "globe", 0.6);
    let room = f.cw - 70.0;
    let name = fit(ui, if name.is_empty() { url } else { name }, 13.5, false, room * 0.55);
    ui.text_raw(f.x + 28.0, f.y + 4.7, &name, 13.5, false, ink, 0.93, Align::Left);
    let nw = ui.measure_raw(&name, 13.5, false);
    let address = fit(ui, url, 12.0, false, (room - nw - 28.0).max(0.0));
    ui.text_raw(f.x + 40.0 + nw, f.y + 4.7, &address, 12.0, false, ink, 0.45, Align::Left);
    f.y += PITCH;
    if let Some(glyph) = remove {
        if round_button(ui, button[0], button[1], glyph, Round::ink(28.0).glyph(14.0)) {
            return Some(Asked::Remove(i));
        }
    }
    (over && !on_button && ui.click).then(|| Asked::Open(url.to_string()))
}

impl Web {
    /// The tab in front shows a page the browser draws itself.
    pub(crate) fn in_own_page(&self) -> bool {
        self.tabs.peek().is_some_and(|t| t.own.is_some())
    }

    /// Brings the settings tab to the front, making it when there is none, at `section` when one is named.
    pub(crate) fn open_settings(&mut self, section: Option<Section>) {
        match self.tabs.list.iter().position(|t| t.own == Some(Own::Settings)) {
            Some(i) => {
                if i != self.tabs.at {
                    self.tabs.at = i;
                    self.shown_changed();
                }
            }
            None => {
                self.leave_page();
                // (a new tab with nothing in it becomes the settings)
                if self.tabs.peek().is_none_or(|t| t.own != Some(Own::NewTab)) {
                    self.tabs.add();
                }
                let t = self.tabs.current();
                (t.own, t.title) = (Some(Own::Settings), "Settings".into());
                self.settings = Page::default();
                self.typing = false;
                self.new_title = true;
            }
        }
        self.settings.home = self.prefs.home.clone();
        self.held = 0;
        self.show_section(section.unwrap_or(self.settings.section));
    }

    fn show_section(&mut self, section: Section) {
        if self.settings.section != section {
            (self.settings.section, self.settings.scroll) = (section, 0.0);
        }
        self.tabs.current().uri = section.address();
    }

    /// Puts the settings in force and keeps them.
    pub(crate) fn apply_prefs(&mut self) {
        self.show_marks = *self.prefs.marks_bar_mut();
        self.zooms.set_usual(self.prefs.zoom);
        self.tabs.still = !self.prefs.moving_tabs;
        self.tabs.panel = self.prefs.panel();
        // (told again on the next frame)
        self.marks_told = None;
        if let Some(path) = &self.prefs_file {
            self.prefs.save(path);
        }
    }

    pub(crate) fn settings_page(&mut self, ui: &mut Ui<'_>, area: [f32; 4], c: Colors, host: &mut Host) {
        let ink = ui.ink;
        ui.fill(area, 0.0, c.field, 1.0);
        // the sections: names beside, or glyphs alone in a narrow window
        let narrow = area[2] < 760.0;
        let side = if narrow { 56.0 } else { 210.0 };
        if !narrow {
            ui.text(area[0] + 24.0, area[1] + 40.0, "Settings", 20.0, true, ink, 0.95, Align::Left);
        }
        let mut y = area[1] + if narrow { 12.0 } else { 62.0 };
        for (section, glyph, name) in SECTIONS {
            let r = [area[0] + 8.0, y, side - 16.0, 36.0];
            let on = self.settings.section == section;
            let over = ui.hit(r);
            if on {
                let accent = ui.accent;
                ui.fill(r, 18.0, accent, 0.22);
            } else if over {
                ui.fill(r, 18.0, ink, 0.08);
            }
            ui.glyph(r[0] + 20.0, y + 18.0, 15.0, glyph, ink, if on { 0.95 } else { 0.7 });
            if !narrow {
                ui.text(r[0] + 40.0, y + 22.7, name, 13.5, on, ink, if on { 0.97 } else { 0.8 }, Align::Left);
            }
            if over && ui.click && !on {
                ui.end_edit();
                self.show_section(section);
                ui.click = false;
                host.redraw = true;
            }
            y += 40.0;
        }
        let rest = [area[0] + side, area[1], (area[2] - side).max(1.0), area[3]];
        let w = (rest[2] - 48.0).clamp(300.0, 680.0);
        let x = (rest[0] + (rest[2] - w) / 2.0).round();
        let s = widgets::scroll_area(ui, rest, self.settings.height, &mut self.settings.scroll).fence(ui);
        let top = s.y(24.0);
        let (_, _, title) = SECTIONS[SECTIONS.iter().position(|s| s.0 == self.settings.section).unwrap_or(0)];
        ui.text(x + 4.0, top + 20.0, title, 20.0, true, ink, 0.95, Align::Left);
        let at = [x, top + 44.0, w];
        let end = match self.settings.section {
            Section::General => self.general(ui, c, at, host),
            Section::Look => self.look_section(ui, c, at, host),
            Section::Pages => self.pages(ui, c, at, host),
            Section::Bookmarks => self.bookmarks_section(ui, c, at, host),
            Section::History => self.history_section(ui, c, at, host),
            Section::Privacy => self.privacy(ui, c, at, host),
            Section::About => self.about(ui, c, at),
        };
        s.end(ui);
        let height = end - top + 24.0;
        if (height - self.settings.height).abs() > 0.5 {
            self.settings.height = height;
            host.redraw = true;
        }
    }

    fn changed(&mut self, p: Prefs, host: &mut Host) {
        if p != self.prefs {
            self.prefs = p;
            self.apply_prefs();
            host.redraw = true;
        }
    }

    fn general(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], host: &mut Host) -> f32 {
        let mut p = self.prefs.clone();
        let home = &mut self.settings.home;
        let y = card(ui, c, [x, y, w], "Search", 1, |ui, f| {
            let mut at = p.search_at();
            let names: Vec<(usize, &str)> = SEARCHES.iter().enumerate().map(|(i, s)| (i, s.1)).collect();
            if f.pick(ui, "Search with", &mut at, &names) {
                p.search = SEARCHES[at].0.into();
            }
        });
        let y = card(ui, c, [x, y, w], "Start", 2, |ui, f| {
            if f.text(ui, "Home page", "web-home", home, None) {
                p.home = home.trim().to_string();
            }
            f.toggle(ui, "Bring back last tabs", &mut p.restore);
        });
        self.changed(p, host);
        let mut sync = self.phones.on;
        let status = self.phones.status();
        let y = card(ui, c, [x, y, w], "Phone", 2, |ui, f| {
            f.toggle(ui, "Sync with the paired phone", &mut sync);
            let status = fit(ui, &status, 12.5, false, f.cw);
            ui.text_raw(f.x, f.y + 4.5, &status, 12.5, false, ui.ink, 0.65, Align::Left);
        });
        ui.text(x + 4.0, y - 8.0, "Bookmarks, history and open tabs, over Memrium Link. The phone has a switch of its own.", 12.0, false, ui.ink, 0.55, Align::Left);
        if sync != self.phones.on {
            self.phones.switch(sync);
            host.redraw = true;
        }
        y + 22.0
    }

    fn look_section(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], host: &mut Host) -> f32 {
        let mut p = self.prefs.clone();
        let y = card(ui, c, [x, y, w], "Window", 3, |ui, f| {
            let mut at = usize::from(p.compact());
            let names: Vec<(usize, &str)> = LAYOUTS.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
            if f.pick(ui, "Layout", &mut at, &names) {
                p.layout = LAYOUTS[at].0.into();
            }
            f.toggle(ui, "Show the bookmarks bar", p.marks_bar_mut());
            f.toggle(ui, "Tabs move smoothly", &mut p.moving_tabs);
        });
        let at = p.header_at();
        let y = card(ui, c, [x, y, w], "Header colour", if at == OWN { 3 } else { 1 }, |ui, f| {
            let mut at = at;
            let names: Vec<(usize, &str)> = HEADERS.iter().map(|h| h.1).chain(["Own"]).enumerate().collect();
            if f.pick(ui, "Colour", &mut at, &names) {
                p.header = HEADERS.get(at).map_or(COLORS[1], |h| h.0).into();
            }
            if p.header_at() != OWN {
                return;
            }
            ui.row(f.x, f.y, "Ready ones");
            for (i, hex) in COLORS.iter().enumerate() {
                let at = [f.x + 164.0 + i as f32 * 34.0, f.y];
                let r = [at[0] - 13.0, at[1] - 13.0, 26.0, 26.0];
                if p.header.eq_ignore_ascii_case(hex) {
                    let accent = ui.accent;
                    ui.fill([r[0] - 3.0, r[1] - 3.0, 32.0, 32.0], 16.0, accent, 1.0);
                } else {
                    ui.fill([r[0] - 1.0, r[1] - 1.0, 28.0, 28.0], 14.0, ui.ink, 0.25);
                }
                ui.fill(r, 13.0, crate::look::parse_color(hex).unwrap_or_default(), 1.0);
                if ui.hit(r) && ui.click {
                    p.header = (*hex).into();
                }
            }
            f.y += PITCH;
            let mut typed = p.header.clone();
            if f.text(ui, "Or type it", "web-header", &mut typed, Some("#rrggbb")) && crate::look::parse_color(&typed).is_some() {
                p.header = typed.trim().to_string();
            }
        });
        let y = card(ui, c, [x, y, w], "Liquid glass", if p.glass { 2 } else { 1 }, |ui, f| {
            f.toggle(ui, "Header of liquid glass", &mut p.glass);
            if p.glass {
                let mut clear = p.glass_clear as f32;
                f.slider_text(ui, "See-through", &mut clear, 10.0, 90.0, &|v| format!("{v:.0}%"));
                p.glass_clear = clear.round() as u32;
            }
        });
        let y = card(ui, c, [x, y, w], "Buttons", 2, |ui, f| {
            f.toggle(ui, "Back and forward", &mut p.history_buttons);
            f.toggle(ui, "Reload", &mut p.reload_button);
        });
        let y = if !p.compact() {
            y
        } else {
            card(ui, c, [x, y, w], "One panel", 3, |ui, f| {
                f.pick(ui, "Height", &mut p.panel_height, &HEIGHTS);
                let mut share = p.front_share as f32;
                f.slider_text(ui, "Front tab width", &mut share, 30.0, 70.0, &|v| format!("{v:.0}%"));
                p.front_share = share.round() as u32;
                f.toggle(ui, "Other tabs as icons only", &mut p.icon_tabs);
            })
        };
        let y = card(ui, c, [x, y, w], "Selected text", 2, |ui, f| {
            f.toggle(ui, "Rounded selection", &mut p.round_selection);
            f.toggle(ui, "Selection changes shape smoothly", &mut p.moving_selection);
        });
        self.changed(p, host);
        y
    }

    fn pages(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], host: &mut Host) -> f32 {
        let mut p = self.prefs.clone();
        let mut step = 0;
        let mut y = card(ui, c, [x, y, w], "Size", 1, |ui, f| step = f.stepper(ui, "Usual zoom", &format!("{}%", p.zoom)));
        if step != 0 {
            p.zoom = crate::zoom::step(p.zoom, step > 0);
        }
        self.changed(p, host);
        let sites = self.zooms.sites();
        let mut forget = None;
        y = card(ui, c, [x, y, w], "Sites with a size of their own", sites.len().max(1), |ui, f| {
            if sites.is_empty() {
                ui.text(f.x, f.y + 4.5, "None. Ctrl + and Ctrl − on a page set one.", 13.0, false, ui.ink, 0.55, Align::Left);
            }
            for (site, percent) in &sites {
                ui.text_raw(f.x, f.y + 4.5, site, 13.0, false, ui.ink, 0.92, Align::Left);
                ui.text_raw(f.x + f.cw - 48.0, f.y + 4.5, &format!("{percent}%"), 13.0, false, ui.ink, 0.7, Align::Right);
                if round_button(ui, f.x + f.cw - 16.0, f.y, "x", Round::ink(28.0).glyph(14.0)) {
                    forget = Some(site.clone());
                }
                f.y += PITCH;
            }
        });
        if let Some(site) = forget {
            self.zooms.forget(&site);
            host.redraw = true;
        }
        y
    }

    fn bookmarks_section(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], host: &mut Host) -> f32 {
        let kept: Vec<usize> = (0..self.store.bookmarks.len()).rev().filter(|&i| !self.store.bookmarks[i].removed).collect();
        let mut asked = None;
        let (store, icons) = (&self.store, &self.icons);
        let y = card(ui, c, [x, y, w], "", kept.len().max(1), |ui, f| {
            if kept.is_empty() {
                ui.text(f.x, f.y + 4.5, "No bookmarks yet. Ctrl+D keeps the page in front.", 13.0, false, ui.ink, 0.55, Align::Left);
            }
            for &i in &kept {
                let b = &store.bookmarks[i];
                asked = page_row(ui, icons, f, i, [&b.title, &b.url], Some("x")).or(asked.take());
            }
        });
        match asked {
            Some(Asked::Open(url)) => self.new_tab(&url),
            Some(Asked::Remove(i)) => {
                let b = &self.store.bookmarks[i];
                let (url, title) = (b.url.clone(), b.title.clone());
                self.store.toggle_bookmark(&url, &title);
            }
            None => return y,
        }
        host.redraw = true;
        y
    }

    fn history_section(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], host: &mut Host) -> f32 {
        let recent = self.store.recent(SHOWN);
        let mut asked = None;
        let (store, icons) = (&self.store, &self.icons);
        let y = card(ui, c, [x, y, w], "", recent.len().max(1), |ui, f| {
            if recent.is_empty() {
                ui.text(f.x, f.y + 4.5, "Nothing visited yet.", 13.0, false, ui.ink, 0.55, Align::Left);
            }
            for &i in &recent {
                let v = &store.history[i];
                asked = page_row(ui, icons, f, i, [&v.title, &v.url], None).or(asked.take());
            }
        });
        if let Some(Asked::Open(url)) = asked {
            self.new_tab(&url);
            host.redraw = true;
        }
        y
    }

    fn privacy(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3], host: &mut Host) -> f32 {
        let (mut block, mut update, mut remove) = (self.prefs.block_ads, false, None);
        let (status, busy) = (self.shield.status(), self.shield.busy());
        let y = card(ui, c, [x, y, w], "Shield", 2, |ui, f| {
            f.toggle(ui, "Block ads and trackers", &mut block);
            ui.row(f.x, f.y, &status);
            update = !busy && ui.button([f.x + f.cw - 130.0, f.y - 14.0, 130.0, 28.0], "Update lists", false);
        });
        ui.text(x + 4.0, y - 8.0, &format!("Rules from {}, fetched from their authors every few days.", crate::shield::Shield::names()), 12.0, false, ui.ink, 0.55, Align::Left);
        let mut y = y + 22.0;
        if !self.prefs.unblocked.is_empty() {
            let sites = self.prefs.unblocked.clone();
            y = card(ui, c, [x, y, w], "Nothing is blocked on", sites.len(), |ui, f| {
                for site in &sites {
                    ui.row(f.x, f.y, site);
                    if ui.button([f.x + f.cw - 90.0, f.y - 14.0, 90.0, 28.0], "Remove", false) {
                        remove = Some(site.clone());
                    }
                    f.y += PITCH;
                }
            });
        }
        if block != self.prefs.block_ads {
            self.set_shield(None, block);
        }
        if let Some(site) = remove {
            self.set_shield(Some(&site), true);
        }
        if update {
            self.shield.refresh(true);
        }
        let visits = self.store.history.len();
        let mut clear = false;
        let y = card(ui, c, [x, y, w], "History", 1, |ui, f| {
            ui.row(f.x, f.y, &format!("{visits} pages remembered"));
            clear = ui.button([f.x + f.cw - 130.0, f.y - 14.0, 130.0, 28.0], "Clear history", false);
        });
        ui.text(x + 4.0, y, "Clearing also forgets the sizes of sites, and icons of pages neither kept nor open.", 12.0, false, ui.ink, 0.55, Align::Left);
        if clear {
            self.command(cmd::CLEAR_HISTORY, host);
        }
        y + 20.0
    }

    fn about(&mut self, ui: &mut Ui<'_>, c: Colors, [x, y, w]: [f32; 3]) -> f32 {
        let data = crate::engine::data_dir().display().to_string();
        let file = self.prefs_file.as_ref().map_or_else(String::new, |p| p.display().to_string());
        card(ui, c, [x, y, w], "Memrium Web (prototype)", 3, |ui, f| {
            for (name, value) in [("Pages drawn by", "WPE WebKit"), ("Data", data.as_str()), ("Settings", file.as_str())] {
                ui.row(f.x, f.y, name);
                let value = widgets::fit_start(ui, value, 12.5, false, f.cw - 130.0);
                ui.text_raw(f.x + f.cw, f.y + 4.5, &value, 12.5, false, ui.ink, 0.7, Align::Right);
                f.y += PITCH;
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept_and_missing_ones_are_the_usual() {
        let path = std::env::temp_dir().join(format!("memrium-web-prefs-{}.toml", std::process::id()));
        let p = Prefs { search: "google".into(), zoom: 125, restore: false, ..Default::default() };
        p.save(&path);
        assert_eq!(Prefs::load(&path), p);
        std::fs::write(&path, "search = \"nothing known\"\nhome = \"example.com\"").unwrap();
        let p = Prefs::load(&path);
        assert!(p.restore && p.search_url().starts_with("https://duckduckgo.com"));
        assert_eq!(p.home(), "https://example.com");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn own_addresses_name_sections() {
        assert!(Section::of("memrium://settings") == Some(None) && Section::of("memrium:settings/") == Some(None));
        assert!(Section::of("memrium://settings/privacy") == Some(Some(Section::Privacy)));
        assert!(Section::of("memrium://history") == Some(Some(Section::History)));
        assert!(Section::of("memrium://privacy").is_none() && Section::of("memrium://settings/x").is_none() && Section::of("https://settings").is_none());
        assert_eq!(Section::Look.address(), "memrium://settings/look");
    }
}
