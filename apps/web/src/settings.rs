//! The browser's own settings: kept in `web.toml` beside the other programs' settings, changed in a tab of their own
//! (Ctrl+, or the ⋮ menu), with the bookmarks, the history and the sizes of sites beside them.

use crate::language::{BROWSER, SITES};
use crate::look::Colors;
use crate::tabs::Own;
use crate::{cmd, Web, SETTINGS_PAGE};
use chebrium::app::Host;
use chebrium::design::space;
use chebrium::draw::Align;
use chebrium::find::Finder;
use chebrium::glide;
use chebrium::layout::{self, Node};
use chebrium::ui::{Cursor, Ui};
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

fn language_at(code: &str) -> usize {
    BROWSER.iter().position(|l| l.0 == code).unwrap_or(0)
}

fn page_language_at(code: &str) -> usize {
    SITES.iter().position(|l| l.0 == code).unwrap_or(0)
}

const LIMITS: [(u32, &str); 4] = [(1024, "1 GB"), (2048, "2 GB"), (4096, "4 GB"), (0, "No limit")];

/// How long a tab may be left alone before it is put to sleep, minutes.
const IDLES: [(u32, &str); 6] = [(0, "Never"), (10, "10 minutes"), (30, "30 minutes"), (60, "1 hour"), (180, "3 hours"), (720, "12 hours")];

fn idle_at(minutes: u32) -> usize {
    IDLES.iter().position(|l| l.0 == minutes).unwrap_or(3)
}

fn limit_at(mb: u32) -> usize {
    LIMITS.iter().position(|l| l.0 == mb).unwrap_or(1)
}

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
    /// menu entries put beside the menu's button, by their names in `pinned`, in order
    pub tools: Vec<String>,
    /// ads and trackers blocked, and the sites left alone
    pub block_ads: bool,
    pub unblocked: Vec<String>,
    /// the size pages are shown at where a site has none of its own, percent
    pub zoom: u32,
    pub round_selection: bool,
    pub moving_selection: bool,
    pub moving_tabs: bool,
    /// the browser's words and what sites are asked for: first parts of `language::BROWSER` and `SITES` (empty: the
    /// system's)
    pub language: String,
    pub page_language: String,
    /// a tab behind the front one taking more memory than this (MB) is put to sleep, the front one past twice as
    /// much; 0: no limit
    pub tab_memory: u32,
    /// a tab left alone this many minutes is put to sleep (it keeps its name and address); 0: never
    pub tab_idle: u32,
    /// each desktop has its own tabs
    pub tabs_per_desktop: bool,
    /// with the header following the page: the tabs behind the front one are in the colours of their own pages
    pub page_tabs: bool,
    /// the empty part of the tab row has the icon of the page in front laid over it as a pattern
    pub header_pattern: bool,
    /// the accent (selections, switches, the highlighted menu row) is the page's own colour, not the system's
    pub page_accent: bool,
    /// the context menu is in the colours of the header, as the window is, not of the theme
    pub menu_follows: bool,
    /// how the page of a new tab looks (a table in the file)
    pub newtab: crate::newtab::NewTab,
    /// what is turned on for single sites (kept last: a table in the file)
    pub sites: std::collections::BTreeMap<String, crate::sites::SiteRules>,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { search: SEARCHES[0].0.into(), home: HOME.into(), restore: true, bookmarks_bar: true, panel_bookmarks: false, layout: LAYOUTS[0].0.into(), header: "default".into(), glass: false, glass_clear: 55, panel_height: 46, front_share: 42, icon_tabs: false, history_buttons: true, reload_button: true, tools: Vec::new(), block_ads: true, unblocked: Vec::new(), zoom: crate::zoom::USUAL, round_selection: true, moving_selection: true, moving_tabs: true, language: String::new(), page_language: String::new(), tab_memory: 2048, tab_idle: 60, tabs_per_desktop: false, page_tabs: false, header_pattern: true, page_accent: false, menu_follows: false, newtab: Default::default(), sites: Default::default() }
    }
}

impl Prefs {
    pub fn path() -> PathBuf {
        chebrium::paths::config_dir().join("web.toml")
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
    /// the name of a profile that is being made, while it is typed
    new_profile: String,
    /// what is looked for among the bookmarks or in the history
    search: String,
    /// the plate under the chosen section, gliding
    hl: glide::Highlight,
}

/// Visits listed in the history.
const SHOWN: usize = 200;

/// What a frame of the page edits and asks for.
struct Edit {
    limit_at: usize,
    idle_at: usize,
    language_at: usize,
    page_language_at: usize,
    p: Prefs,
    search_at: usize,
    layout_at: usize,
    header_at: usize,
    clear: f32,
    dim: f32,
    share: f32,
    home: String,
    colour: String,
    sync: bool,
    /// the usual zoom a step up or down
    step: i32,
    forget: Option<String>,
    open: Option<String>,
    remove: Option<(String, String)>,
    unblock: Option<String>,
    /// a profile to open in a window of its own (`Some(None)`: the main one)
    profile: Option<Option<String>>,
    new_profile: String,
    update: bool,
    clear_history: bool,
}

/// A row of a list of pages: its name, its address, and for a bookmark a button that removes it.
fn page_row<'a>(icons: &'a crate::icons::Icons, key: u64, title: &'a str, url: &'a str, removable: bool) -> Node<'a, Edit> {
    layout::custom(0.0, 34.0, move |ui, r, e: &mut Edit| {
        let ink = ui.ink;
        let cy = r[1] + r[3] / 2.0;
        let button = [r[0] + r[2] - 16.0, cy];
        let on_button = removable && ui.hit([button[0] - 14.0, button[1] - 14.0, 28.0, 28.0]);
        let over = ui.hit(r);
        widgets::list_row(ui, r, ui.corner(10.0), 0x7eb0_a000 + key, over, false);
        icons.draw(ui, url, [r[0] + 14.0, cy], 16.0, "globe", 0.6);
        let room = r[2] - if removable { 72.0 } else { 40.0 };
        let name = fit(ui, if title.is_empty() { url } else { title }, 13.5, false, room * 0.55);
        ui.text_raw(r[0] + 34.0, cy + 4.7, &name, 13.5, false, ink, 0.93, Align::Left);
        let nw = ui.measure_raw(&name, 13.5, false);
        let address = fit(ui, url, 12.0, false, (room - nw - 16.0).max(0.0));
        ui.text_raw(r[0] + 46.0 + nw, cy + 4.7, &address, 12.0, false, ink, 0.45, Align::Left);
        if over && !on_button {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                e.open = Some(url.to_string());
            }
        }
        if removable && round_button(ui, button[0], button[1], "x", Round::ink(28.0).glyph(14.0)) {
            e.remove = Some((url.to_string(), title.to_string()));
        }
    })
}

/// The ready header colours as dots to pick from.
fn swatches<'a>() -> Node<'a, Edit> {
    layout::custom(COLORS.len() as f32 * 34.0, 30.0, |ui, r, e: &mut Edit| {
        for (i, hex) in COLORS.iter().enumerate() {
            let at = [r[0] + 13.0 + i as f32 * 34.0, r[1] + r[3] / 2.0];
            let dot = [at[0] - 13.0, at[1] - 13.0, 26.0, 26.0];
            if e.p.header.eq_ignore_ascii_case(hex) {
                let accent = ui.accent;
                ui.fill([dot[0] - 3.0, dot[1] - 3.0, 32.0, 32.0], 16.0, accent, 1.0);
            } else {
                let ink = ui.ink;
                ui.fill([dot[0] - 1.0, dot[1] - 1.0, 28.0, 28.0], 14.0, ink, 0.25);
            }
            ui.fill(dot, 13.0, crate::look::parse_color(hex).unwrap_or_default(), 1.0);
            if ui.hit(dot) {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    e.p.header = (*hex).into();
                }
            }
        }
    })
}

/// The switch of the bookmarks bar, in the layout chosen.
fn marks_of(e: &mut Edit) -> &mut bool {
    if e.layout_at == 1 {
        &mut e.p.panel_bookmarks
    } else {
        &mut e.p.bookmarks_bar
    }
}

/// A card of lines under its heading (none: the card alone).
fn group<'a>(heading: &str, lines: Vec<Node<'a, Edit>>) -> Node<'a, Edit> {
    if heading.is_empty() {
        layout::card(layout::column(lines).gap(2.0)).pad(8.0)
    } else {
        layout::group(heading, lines)
    }
}

/// A list of pages with a field on top that narrows it.
fn found<'a>(search: &'a mut String, hint: &'a str, rows: Vec<Node<'a, Edit>>, nothing: &str) -> Vec<Node<'a, Edit>> {
    let field = layout::custom(0.0, 36.0, move |ui, r, _: &mut Edit| {
        ui.search_field(r, "web-settings-search", search, hint);
    });
    let list = if rows.is_empty() { vec![layout::note(nothing)] } else { rows };
    vec![field, group("", list)]
}

impl Web {
    /// How the page of a new tab looks: what is on it, and what is behind.
    fn new_tab_group(&self) -> Node<'static, Edit> {
        use crate::newtab::{Ground, Shortcuts, Size, Tiles};
        let n = &self.prefs.newtab;
        let mut lines: Vec<Node<Edit>> = vec![
            layout::switch_row("Show the name", |e: &mut Edit| &mut e.p.newtab.show_title),
        ];
        if n.show_title {
            lines.push(layout::form_row("Name", layout::field("web-nt-title", None, "Memrium", |e: &mut Edit| &mut e.p.newtab.title)));
        }
        lines.push(layout::switch_row("Show the search box", |e: &mut Edit| &mut e.p.newtab.search));
        lines.push(layout::switch_row("Show the time", |e: &mut Edit| &mut e.p.newtab.clock));
        lines.push(layout::form_row("Shortcuts", layout::pick(&[(Shortcuts::Both, "Bookmarks and visited"), (Shortcuts::Visited, "Visited"), (Shortcuts::Bookmarks, "Bookmarks"), (Shortcuts::None, "None")], |e: &mut Edit| &mut e.p.newtab.shortcuts)));
        if n.shortcuts != Shortcuts::None {
            lines.push(layout::form_row("Rows", layout::pick(&[(1u32, "1"), (2, "2"), (3, "3"), (4, "4")], |e: &mut Edit| &mut e.p.newtab.rows)));
            lines.push(layout::form_row("Look of a shortcut", layout::pick(&[(Tiles::Square, "App icon"), (Tiles::Round, "Round"), (Tiles::Card, "Card"), (Tiles::Bare, "Icon alone"), (Tiles::Preview, "Page preview")], |e: &mut Edit| &mut e.p.newtab.tiles)));
            lines.push(layout::form_row("Size", layout::pick(&[(Size::Small, "Small"), (Size::Medium, "Medium"), (Size::Large, "Large")], |e: &mut Edit| &mut e.p.newtab.size)));
        }
        if n.tiles == Tiles::Preview {
            lines.push(layout::switch_row("Icon pattern on cards without a picture", |e: &mut Edit| &mut e.p.newtab.pattern));
            lines.push(layout::note("Previews are small pictures of the pages you look at, kept on this computer; clearing the history deletes them. They fill in as you visit sites."));
        }
        lines.push(layout::form_row("Background", layout::pick(&[(Ground::Default, "Usual"), (Ground::Colour, "Colour"), (Ground::Image, "Picture")], |e: &mut Edit| &mut e.p.newtab.ground)));
        match n.ground {
            Ground::Colour => lines.push(layout::form_row("Colour", layout::field("web-nt-colour", None, "#rrggbb", |e: &mut Edit| &mut e.p.newtab.colour))),
            Ground::Image => {
                lines.push(layout::form_row("Picture file", layout::field("web-nt-image", None, "/home/you/Pictures/wallpaper.jpg", |e: &mut Edit| &mut e.p.newtab.image)));
                lines.push(layout::form_row("Darken", layout::slider_unit(0.0..=80.0, "%", |e: &mut Edit| &mut e.dim)));
            }
            Ground::Default => {}
        }
        group("New tab page", lines)
    }

    /// The browser's profiles: the main one and the named, which one this window is, and a name to make another.
    fn profiles_group(&self) -> Node<'static, Edit> {
        let here = crate::engine::profile_name().map(String::from);
        let mut lines: Vec<Node<Edit>> = Vec::new();
        let mut all: Vec<Option<String>> = vec![None];
        all.extend(crate::engine::browser_profiles().into_iter().map(Some));
        for name in all {
            let label = name.clone().unwrap_or_else(|| chebrium::i18n::tr("Main").to_string());
            let mut row = vec![layout::name(label).fill()];
            if name == here {
                row.push(layout::hint(chebrium::i18n::tr("this window").to_string()));
            } else {
                row.push(layout::button("Open", move |e: &mut Edit| e.profile = Some(name.clone())));
            }
            lines.push(layout::row(row));
        }
        lines.push(layout::form_row("New profile", layout::field("web-new-profile", None, "work", |e: &mut Edit| &mut e.new_profile)));
        lines.push(layout::row(vec![layout::hint(String::new()).fill(), layout::button("Create and open", |e: &mut Edit| {
            let name = e.new_profile.trim().to_string();
            if crate::engine::valid_name(&name) {
                e.profile = Some(Some(name));
                e.new_profile.clear();
            }
        })]));
        group("Profiles", lines)
    }

    /// A window of the browser on another profile: a program of its own, so nothing is shared with this one.
    pub(crate) fn open_profile(&mut self, name: Option<&str>) {
        let Ok(program) = std::env::current_exe() else { return };
        let mut command = std::process::Command::new(program);
        if let Some(name) = name.filter(|n| crate::engine::valid_name(n)) {
            command.arg("--profile").arg(name);
        }
        match command.stdin(std::process::Stdio::null()).spawn() {
            // (waited for in the background, so that it does not stay a zombie when it ends)
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => eprintln!("memrium-web: the profile did not open: {e}"),
        }
    }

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
            self.settings.search.clear();
        }
        self.tabs.current().uri = section.address();
    }

    /// Puts the settings in force and keeps them.
    pub(crate) fn apply_prefs(&mut self) {
        self.show_marks = *self.prefs.marks_bar_mut();
        self.zooms.set_usual(self.prefs.zoom);
        self.tabs.still = !self.prefs.moving_tabs;
        self.tabs.page_colours = self.prefs.page_tabs && self.prefs.header == "page";
        self.tabs.panel = self.prefs.panel();
        // (told again on the next frame)
        self.marks_told = None;
        if let Some(path) = &self.prefs_file {
            self.prefs.save(path);
        }
    }

    /// The sections down the left: names beside their glyphs, glyphs alone in a narrow window.
    fn sections(&mut self, ui: &mut Ui<'_>, area: [f32; 4], narrow: bool, host: &mut Host) {
        let width = if narrow { 40.0 } else { 194.0 };
        let mut chosen = None;
        let now = self.settings.section;
        let mut lines: Vec<Node<Option<Section>>> = Vec::new();
        if !narrow {
            lines.push(layout::custom(0.0, 40.0, |ui, r, _| {
                let ink = ui.ink;
                ui.text(r[0] + 16.0, r[1] + 24.0, "Settings", 20.0, true, ink, 0.95, Align::Left);
            }));
        }
        let above = lines.len() as f32 * 44.0;
        lines.extend(SECTIONS.iter().map(|&(section, glyph, name)| {
            layout::custom(0.0, 36.0, move |ui, r, pick: &mut Option<Section>| {
                let ink = ui.ink;
                let on = section == now;
                let over = ui.hit(r);
                if !on {
                    widgets::list_row(ui, r, ui.corner(18.0), 0x7eb0_5ec0 + section as u64, over, false);
                }
                ui.glyph(r[0] + 20.0, r[1] + 18.0, 15.0, glyph, ink, if on { 0.95 } else { 0.7 });
                if !narrow {
                    ui.text(r[0] + 40.0, r[1] + 22.7, name, 13.5, on, ink, if on { 0.97 } else { 0.8 }, Align::Left);
                }
                if over && !on {
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        *pick = Some(section);
                    }
                }
            })
        }));
        let at = [area[0] + 8.0, area[1] + 12.0];
        let i = SECTIONS.iter().position(|s| s.0 == now).unwrap_or(0) as f32;
        host.redraw |= self.settings.hl.follow(Some([at[0], at[1] + above + i * 40.0, width, 36.0]), ui.dt(), f32::MAX);
        let (colour, alpha) = ui.style_colour(&ui.style_rules().row_selected);
        self.settings.hl.paint(ui, ui.corner(18.0), colour, alpha);
        layout::column(lines).gap(4.0).show(ui, at[0], at[1], width, &mut chosen);
        if let Some(section) = chosen {
            ui.end_edit();
            self.show_section(section);
            ui.click = false;
            host.redraw = true;
        }
    }

    pub(crate) fn settings_page(&mut self, ui: &mut Ui<'_>, area: [f32; 4], c: Colors, host: &mut Host) {
        ui.fill(area, 0.0, c.bar, 1.0);
        let narrow = area[2] < 760.0;
        let side = if narrow { 56.0 } else { 210.0 };
        self.sections(ui, area, narrow, host);
        let rest = [area[0] + side, area[1], (area[2] - side).max(1.0), area[3]];
        let w = (rest[2] - 48.0).clamp(300.0, 680.0);
        let x = (rest[0] + (rest[2] - w) / 2.0).round();

        let section = self.settings.section;
        let searching = ui.edit_text("web-settings-search").map(str::to_string);
        if let Some(typed) = &searching {
            self.settings.search = typed.clone();
        }
        let finder = Finder::new(&self.settings.search);
        let prefs = &self.prefs;
        let mut e = Edit {
            search_at: prefs.search_at(),
            language_at: language_at(&prefs.language),
            page_language_at: page_language_at(&prefs.page_language),
            limit_at: limit_at(prefs.tab_memory),
            idle_at: idle_at(prefs.tab_idle),
            layout_at: usize::from(prefs.compact()),
            header_at: prefs.header_at(),
            clear: prefs.glass_clear as f32,
            dim: prefs.newtab.dim as f32,
            share: prefs.front_share as f32,
            home: self.settings.home.clone(),
            colour: prefs.header.clone(),
            sync: self.phones.on,
            p: prefs.clone(),
            step: 0,
            forget: None,
            open: None,
            remove: None,
            unblock: None,
            profile: None,
            new_profile: self.settings.new_profile.clone(),
            update: false,
            clear_history: false,
        };
        let title = SECTIONS.iter().find(|s| s.0 == section).map_or("", |s| s.2);
        let mut body: Vec<Node<Edit>> = vec![layout::custom(0.0, 28.0, move |ui, r, _: &mut Edit| {
            let ink = ui.ink;
            ui.text(r[0] + 4.0, r[1] + 20.0, title, 20.0, true, ink, 0.95, Align::Left);
        })];
        let (store, icons) = (&self.store, &self.icons);
        match section {
            Section::General => {
                let own: Vec<(usize, &str)> = BROWSER.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
                let asked: Vec<(usize, &str)> = SITES.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
                body.push(group("Language", vec![
                    layout::form_row("Browser", layout::pick(&own, |e: &mut Edit| &mut e.language_at)),
                    layout::form_row("Websites", layout::pick(&asked, |e: &mut Edit| &mut e.page_language_at)),
                ]));
                let names: Vec<(usize, &str)> = SEARCHES.iter().enumerate().map(|(i, s)| (i, s.1)).collect();
                body.push(group("Search", vec![layout::form_row("Search with", layout::pick(&names, |e: &mut Edit| &mut e.search_at))]));
                let limits: Vec<(usize, &str)> = LIMITS.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
                let idles: Vec<(usize, &str)> = IDLES.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
                body.push(group("Memory", vec![
                    layout::form_row("A tab may take", layout::pick(&limits, |e: &mut Edit| &mut e.limit_at)),
                    layout::form_row("Put a tab to sleep after it is left for", layout::pick(&idles, |e: &mut Edit| &mut e.idle_at)),
                ]));
                body.push(group("Start", vec![
                    layout::form_row("Home page", layout::field("web-home", None, "", |e: &mut Edit| &mut e.home)),
                    layout::switch_row("Bring back last tabs", |e: &mut Edit| &mut e.p.restore),
                    layout::switch_row("Each desktop has its own tabs", |e: &mut Edit| &mut e.p.tabs_per_desktop),
                ]));
                body.push(self.profiles_group());
                body.push(layout::note("A profile keeps its own logins, history, bookmarks and tabs: nothing of one is seen by another. Each opens in a window of its own."));
                body.push(group("Phone", vec![layout::switch_row("Sync with the paired phone", |e: &mut Edit| &mut e.sync), layout::hint(self.phones.status())]));
                body.push(layout::note("Bookmarks, history and open tabs, over Memrium Link. The phone has a switch of its own."));
            }
            Section::Look => {
                let layouts: Vec<(usize, &str)> = LAYOUTS.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
                body.push(group("Window", vec![
                    layout::form_row("Layout", layout::pick(&layouts, |e: &mut Edit| &mut e.layout_at)),
                    layout::switch_row("Show the bookmarks bar", marks_of),
                    layout::switch_row("Tabs move smoothly", |e: &mut Edit| &mut e.p.moving_tabs),
                    layout::switch_row("Accent from the page instead of the system's", |e: &mut Edit| &mut e.p.page_accent),
                    layout::switch_row("Page icon as a pattern in the empty part of the tab row", |e: &mut Edit| &mut e.p.header_pattern),
                ]));
                let headers: Vec<(usize, &str)> = HEADERS.iter().map(|h| h.1).chain(["Own"]).enumerate().collect();
                let mut colour = vec![layout::form_row("Colour", layout::pick(&headers, |e: &mut Edit| &mut e.header_at))];
                if prefs.header_at() == OWN {
                    colour.push(layout::form_row("Ready ones", swatches()));
                    colour.push(layout::form_row("Or type it", layout::field("web-header", None, "#rrggbb", |e: &mut Edit| &mut e.colour)));
                }
                if prefs.header != "default" {
                    colour.push(layout::switch_row("Menus in the header's colours", |e: &mut Edit| &mut e.p.menu_follows));
                }
                if prefs.header == "page" {
                    colour.push(layout::switch_row("Tabs behind in the colours of their pages", |e: &mut Edit| &mut e.p.page_tabs));
                }
                body.push(group("Header colour", colour));
                let mut glass = vec![layout::switch_row("Header of liquid glass", |e: &mut Edit| &mut e.p.glass)];
                if prefs.glass {
                    glass.push(layout::form_row("See-through", layout::slider_unit(10.0..=90.0, "%", |e: &mut Edit| &mut e.clear)));
                }
                body.push(group("Liquid glass", glass));
                body.push(self.new_tab_group());
                body.push(group("Buttons", vec![
                    layout::switch_row("Back and forward", |e: &mut Edit| &mut e.p.history_buttons),
                    layout::switch_row("Reload", |e: &mut Edit| &mut e.p.reload_button),
                ]));
                if prefs.compact() {
                    body.push(group("One panel", vec![
                        layout::form_row("Height", layout::pick(&HEIGHTS, |e: &mut Edit| &mut e.p.panel_height)),
                        layout::form_row("Front tab width", layout::slider_unit(30.0..=70.0, "%", |e: &mut Edit| &mut e.share)),
                        layout::switch_row("Other tabs as icons only", |e: &mut Edit| &mut e.p.icon_tabs),
                    ]));
                }
                body.push(group("Selected text", vec![
                    layout::switch_row("Rounded selection", |e: &mut Edit| &mut e.p.round_selection),
                    layout::switch_row("Selection changes shape smoothly", |e: &mut Edit| &mut e.p.moving_selection),
                ]));
            }
            Section::Pages => {
                let zoom = format!("{}%", prefs.zoom);
                let value = layout::custom(64.0, 30.0, move |ui, r, _: &mut Edit| {
                    let ink = ui.ink;
                    ui.text_raw(r[0] + r[2] / 2.0, r[1] + 19.5, &zoom, 12.5, false, ink, 0.95, Align::Center);
                });
                body.push(group("Size", vec![layout::row(vec![
                    layout::label("Usual zoom").fill(),
                    layout::button("‹", |e: &mut Edit| e.step = -1),
                    value,
                    layout::button("›", |e: &mut Edit| e.step = 1),
                ])]));
                let mut sites: Vec<Node<Edit>> = Vec::new();
                for (site, percent) in self.zooms.sites() {
                    let gone = site.clone();
                    let remove = layout::custom(28.0, 30.0, move |ui, r, e: &mut Edit| {
                        if round_button(ui, r[0] + 14.0, r[1] + 15.0, "x", Round::ink(28.0).glyph(14.0)) {
                            e.forget = Some(gone.clone());
                        }
                    });
                    sites.push(layout::row(vec![layout::name(site).fill(), layout::hint(format!("{percent}%")), remove]));
                }
                if sites.is_empty() {
                    sites.push(layout::note("None. Ctrl + and Ctrl − on a page set one."));
                }
                body.push(group("Sites with a size of their own", sites));
            }
            Section::Bookmarks => {
                let kept: Vec<Node<Edit>> = (0..store.bookmarks.len())
                    .rev()
                    .map(|i| (i, &store.bookmarks[i]))
                    .filter(|(_, b)| !b.removed && finder.matches(&format!("{} {}", b.title, b.url)))
                    .map(|(i, b)| page_row(icons, i as u64, &b.title, &b.url, true))
                    .collect();
                let nothing = if finder.is_empty() { "No bookmarks yet. Ctrl+D keeps the page in front." } else { "No Results" };
                body.extend(found(&mut self.settings.search, "Search bookmarks…", kept, nothing));
            }
            Section::History => {
                // (the whole history is looked through, the newest matches shown)
                let recent = store.recent(if finder.is_empty() { SHOWN } else { store.history.len() });
                let rows: Vec<Node<Edit>> = recent
                    .into_iter()
                    .map(|i| (i, &store.history[i]))
                    .filter(|(_, v)| finder.matches(&format!("{} {}", v.title, v.url)))
                    .take(SHOWN)
                    .map(|(i, v)| page_row(icons, i as u64, &v.title, &v.url, false))
                    .collect();
                let nothing = if finder.is_empty() { "Nothing visited yet." } else { "No Results" };
                body.extend(found(&mut self.settings.search, "Search the history…", rows, nothing));
            }
            Section::Privacy => {
                let mut shield = vec![layout::hint(self.shield.status()).fill()];
                if !self.shield.busy() {
                    shield.push(layout::button("Update lists", |e: &mut Edit| e.update = true));
                }
                body.push(group("Shield", vec![layout::switch_row("Block ads and trackers", |e: &mut Edit| &mut e.p.block_ads), layout::row(shield)]));
                body.push(layout::note(chebrium::i18n::trf("Rules from {}, fetched from their authors every few days.", &[crate::shield::Shield::names().to_string()])));
                if !prefs.unblocked.is_empty() {
                    let lines = prefs.unblocked.iter().map(|site| {
                        let gone = site.clone();
                        layout::row(vec![layout::name(site.clone()).fill(), layout::danger_button("Remove", move |e: &mut Edit| e.unblock = Some(gone.clone()))])
                    });
                    body.push(group("Nothing is blocked on", lines.collect()));
                }
                body.push(group("History", vec![layout::row(vec![
                    layout::hint(chebrium::i18n::trf("{} pages remembered", &[store.history.len().to_string()])).fill(),
                    layout::danger_button("Clear history", |e: &mut Edit| e.clear_history = true),
                ])]));
                body.push(layout::note("Clearing also forgets the sizes of sites, and icons of pages neither kept nor open."));
            }
            Section::About => {
                let data = crate::engine::data_dir().display().to_string();
                let file = self.prefs_file.as_ref().map_or_else(String::new, |p| p.display().to_string());
                let lines = [("Pages drawn by", "WPE WebKit".to_string()), ("Data", data), ("Settings", file)].map(|(name, value)| {
                    layout::form_row(name, layout::custom(0.0, 30.0, move |ui, r, _: &mut Edit| {
                        let ink = ui.ink;
                        let value = widgets::fit_start(ui, &value, 12.5, false, r[2]);
                        ui.text_raw(r[0] + r[2], r[1] + 19.5, &value, 12.5, false, ink, 0.7, Align::Right);
                    }))
                });
                body.push(group("Memrium Web (prototype)", lines.into()));
            }
        }

        let mut page = layout::column(body).gap(space::L);
        let content = page.measure(w, ui) + 48.0;
        let s = widgets::scroll_area(ui, rest, content, &mut self.settings.scroll).fence(ui);
        page.show(ui, x, s.y(24.0), w, &mut e);
        s.end(ui);
        drop(page);
        // (what was typed this frame narrows the list in the next)
        host.redraw |= ui.edit_text("web-settings-search").map(str::to_string) != searching;
        self.apply_edit(e, host);
    }

    /// What was changed or asked for on the page.
    fn apply_edit(&mut self, mut e: Edit, host: &mut Host) {
        let before = &self.prefs;
        if e.language_at != language_at(&before.language) {
            e.p.language = BROWSER[e.language_at].0.into();
        }
        if e.page_language_at != page_language_at(&before.page_language) {
            e.p.page_language = SITES[e.page_language_at].0.into();
        }
        let (words, asked) = (e.p.language != before.language, e.p.page_language != before.page_language);
        if e.limit_at != limit_at(before.tab_memory) {
            e.p.tab_memory = LIMITS[e.limit_at].0;
        }
        if e.idle_at != idle_at(before.tab_idle) {
            e.p.tab_idle = IDLES[e.idle_at].0;
        }
        if e.search_at != before.search_at() {
            e.p.search = SEARCHES[e.search_at].0.into();
        }
        if e.layout_at != usize::from(before.compact()) {
            e.p.layout = LAYOUTS[e.layout_at].0.into();
        }
        if e.header_at != before.header_at() {
            e.p.header = HEADERS.get(e.header_at).map_or(COLORS[1], |h| h.0).into();
        } else if e.colour != before.header && crate::look::parse_color(&e.colour).is_some() {
            e.p.header = e.colour.trim().to_string();
        }
        if e.clear != before.glass_clear as f32 {
            e.p.glass_clear = e.clear.round() as u32;
        }
        if e.dim != before.newtab.dim as f32 {
            e.p.newtab.dim = e.dim.round() as u32;
        }
        if e.share != before.front_share as f32 {
            e.p.front_share = e.share.round() as u32;
        }
        if e.home != self.settings.home {
            e.p.home = e.home.trim().to_string();
        }
        self.settings.home = e.home;
        if e.step != 0 {
            e.p.zoom = crate::zoom::step(e.p.zoom, e.step > 0);
        }
        // (the shield's switch has more to do than to be kept)
        let block = std::mem::replace(&mut e.p.block_ads, before.block_ads);
        if e.p != self.prefs {
            self.prefs = e.p;
            self.apply_prefs();
            if words {
                self.speak();
            }
            if asked {
                self.tell_language();
            }
            host.redraw = true;
        }
        if block != self.prefs.block_ads {
            self.set_shield(None, block);
            host.redraw = true;
        }
        if e.sync != self.phones.on {
            self.phones.switch(e.sync);
            host.redraw = true;
        }
        self.settings.new_profile = e.new_profile.clone();
        if let Some(name) = e.profile {
            self.open_profile(name.as_deref());
            host.redraw = true;
        }
        if let Some(site) = e.unblock {
            self.set_shield(Some(&site), true);
            host.redraw = true;
        }
        if e.update {
            self.shield.refresh(true);
        }
        if let Some(site) = e.forget {
            self.zooms.forget(&site);
            host.redraw = true;
        }
        if let Some((url, title)) = e.remove {
            self.ask = Some(crate::Ask::Bookmark { url, title });
            host.redraw = true;
        }
        if e.clear_history {
            self.command(cmd::CLEAR_HISTORY, host);
        }
        if let Some(url) = e.open {
            self.new_tab(&url);
            host.redraw = true;
        }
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
