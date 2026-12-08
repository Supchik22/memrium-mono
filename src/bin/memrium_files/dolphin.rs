//! The Dolphin layout (KDE's file manager) in Finder's clothes. The contents are Dolphin's: a toolbar with the way
//! up/back/forward, the view modes, a location bar of breadcrumbs that turns into a field on a click, search, the
//! Information panel; Places with their sections and the disks with how full they are; a status bar with the zoom slider
//! and the free space; the Information panel (F11) with a preview and the details of the selection. The skeleton is
//! Finder's: the Places card runs the whole height with the window's buttons on it, and the toolbar is the top row of the
//! paper sheet beside it, so the buttons are part of the title bar. The ≡ menu is only drawn when the desktop has no menu
//! bar to hold it: with a menu bar the same entries are its File/Edit/View/Go menus, and the toolbar frees the room.

use crate::view::{SIDE_GAP, SIDE_HEAD, SIDE_ICON, SIDE_ROW, SIDE_STEP, SIDE_TEXT};
use crate::view::Lay;
use crate::FilesApp;
use chebrium::app::Host;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, fit};
use memrium_core::files::{cmd, ViewMode};
use memrium_core::fsops;
use std::path::PathBuf;

pub const TOOL_H: f32 = 52.0;
/// The header bar above the toolbar (the window's buttons and the menus), when it is a row of its own.
pub const HEADER_H: f32 = 38.0;
pub const STATUS_H: f32 = 32.0;
pub const INFO_W: f32 = 260.0;
pub const FIND_H: f32 = 42.0;

/// The paper the list lies on (the window's glass shows around it), as in the glass look.
pub fn paper(dark: bool) -> ([f32; 3], f32) {
    if dark {
        ([0.0; 3], 0.32)
    } else {
        ([1.0; 3], 0.78)
    }
}

pub fn backgrounds(ui: &mut Ui<'_>, l: &Lay) {
    let (ink, dark) = (ui.ink, ui.dark);
    let (rgb, a) = paper(dark);
    // one sheet of paper from the Places card to the window's edges, full height: the toolbar row, the tabs, the list and
    // the status bar all lie on it (the window's glass shows around the card)
    let x0 = l.side[2];
    ui.fill([x0, 0.0, l.w - x0, l.h], 0.0, rgb, a);
    // the header bar is a band of its own over the paper, with a hairline under it
    if l.header[3] > 0.0 {
        ui.fill(l.header, 0.0, ink, if dark { 0.05 } else { 0.035 });
        ui.fill([l.header[0], l.header[1] + l.header[3] - 1.0, l.header[2], 1.0], 0.0, ink, 0.08);
    }
    if l.info[2] > 0.0 {
        ui.fill([l.info[0], l.info[1] + 12.0, 1.0, l.info[3] - 24.0], 0.0, ink, 0.08);
    }
    // the floating glass card of the Places panel
    if l.side[2] > 0.0 {
        let card = [8.0, 8.0, l.side[2] - 16.0, l.h - 16.0];
        ui.fill(card, 18.0, rgb, if dark { 0.06 } else { 0.42 });
        ui.fill([card[0], card[1], card[2], 1.0], 0.0, [1.0; 3], if dark { 0.05 } else { 0.5 });
    }
}

/// An entry's or a place's box: the toolkit's rounded row (accent when selected, an eased wash under the pointer).
pub fn row(ui: &mut Ui<'_>, r: [f32; 4], key: u64, hov: bool, selected: bool, _cursor: bool) {
    widgets::list_row(ui, r, 9.0, key, hov, selected);
}

/// A pill behind a group of toolbar buttons.
fn pill(ui: &mut Ui<'_>, r: [f32; 4]) {
    let ink = ui.ink;
    ui.fill(r, r[3] / 2.0, ink, 0.065);
}

/// A round toolbar button inside a pill: a wash under the pointer, the accent when `on`.
fn tool(ui: &mut Ui<'_>, r: [f32; 4], glyph: &str, enabled: bool, on: bool, key: u64) -> bool {
    let (ink, accent) = (ui.ink, ui.accent);
    let hov = enabled && ui.hit(r);
    let wash = ui.ease(key, if hov { 1.0 } else { 0.0 }, 24.0);
    if on {
        widgets::on_plate(ui, r, r[3] / 2.0, 0.22, 1.0);
    } else if wash > 0.01 {
        ui.fill(r, r[3] / 2.0, ink, 0.08 * wash);
    }
    ui.glyph(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, 16.0, glyph, if on { accent } else { ink }, if enabled { 0.85 } else { 0.25 });
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    hov && ui.click
}

/// Size of a toolbar button and of the pill around a group of them.
const BTN: f32 = 30.0;

/// The width of a pill holding `n` buttons.
fn pill_w(n: usize) -> f32 {
    n as f32 * (BTN + 1.0) + 1.0
}

/// The narrowest the location bar may get before the toolbar drops a button.
const LOC_MIN: f32 = 150.0;

const GAP: f32 = 10.0;

/// What a toolbar `avail` px wide (between its two ends) shows besides the navigation and the location bar, from the most
/// to the least: (the menu names in the header, the number of view-mode buttons (all four, or one that opens a menu),
/// whether the Information button fits). `names_w` is the width of the menu names (0: none to show, a menu bar holds
/// them); without room for the names the ≡ button holds the menus. The location bar gets what is left, at least
/// `LOC_MIN` unless nothing more can go.
fn toolbar_plan(avail: f32, names_w: f32, bar: bool) -> (bool, usize, bool) {
    let fixed = |names: bool, views: usize, info: bool| {
        // the ≡ button is only there with no menu bar and no names
        let menu = !bar && !names;
        let n = if names { names_w + GAP } else { 0.0 };
        n + pill_w(3) + GAP + pill_w(views) + 2.0 * GAP + pill_w(1 + info as usize + menu as usize)
    };
    let have = names_w > 0.0;
    [(have, 4, true), (have, 1, true), (have, 1, false), (false, 4, true), (false, 1, true), (false, 1, false)]
        .into_iter()
        .find(|&(n, v, i)| avail - fixed(n, v, i) >= LOC_MIN)
        .unwrap_or((false, 1, false))
}

struct Tool {
    glyph: &'static str,
    enabled: bool,
    on: bool,
    key: u64,
}

impl Tool {
    fn new(glyph: &'static str, enabled: bool, on: bool, key: u64) -> Tool {
        Tool { glyph, enabled, on, key }
    }
}

/// A pill of round buttons whose first one is at `x`; the index of the one pressed. `used` is set when the pointer is on
/// the pill (a press there must not move the window).
fn tool_pill(ui: &mut Ui<'_>, x: f32, by: f32, tools: &[Tool], used: &mut bool) -> Option<usize> {
    let r = [x - 1.0, by - 1.0, pill_w(tools.len()), BTN + 2.0];
    pill(ui, r);
    *used |= ui.hit(r);
    let mut pressed = None;
    for (i, t) in tools.iter().enumerate() {
        let b = [x + i as f32 * (BTN + 1.0), by, BTN, BTN];
        if tool(ui, b, t.glyph, t.enabled, t.on, t.key) {
            pressed = Some(i);
        }
    }
    pressed
}

impl FilesApp {
    /// The toolbar: the top row of the paper sheet, which is also the window's title bar (its buttons are drawn over it
    /// and its bare parts move the window). Left to right: the menus (File Edit View Go Settings), up/back/forward, the
    /// view modes, the location bar, and search, the Information panel and the ≡ menu. A narrow window drops the view
    /// modes to one button with a menu, then the Information button, then the menu names (the ≡ takes the menus); a desktop
    /// with a menu bar has neither the names nor the ≡.
    pub fn dolphin_toolbar(&mut self, ui: &mut Ui<'_>, l: &Lay, host: &mut Host) {
        let room = chrome::button_room(host);
        let hdr = l.header[3];
        let by = hdr + (TOOL_H - BTN) / 2.0;
        // the ends: right of the Places card (the window's buttons sit on it), or clear of them when it is hidden
        let left = if l.side[2] > 0.0 { l.side[2] + 14.0 } else { room[0] + 12.0 };
        let right = l.w - room[1] - 14.0;
        // the menus: the desktop's bar shows them (the shell's, Plasma's global menu), else their names sit in this header
        // (a file dialog has none), else the ≡ button below holds them
        let elsewhere = host.menu_bar || self.global_menu;
        let menus = if self.chooser.is_none() && !elsewhere { crate::actions::bar_menus(self) } else { Vec::new() };
        // with a header bar of its own the menus are there; the toolbar has none to place, and no ≡ either
        let names_w = if hdr > 0.0 { 0.0 } else { chrome::menu_names_width(ui, &menus) };
        let (names, views, info) = toolbar_plan(right - left, names_w, elsewhere || hdr > 0.0);
        let menu = !elsewhere && !names && hdr == 0.0;
        let mut used = false;
        let mut head_used = false;
        let mut x = left;
        if hdr > 0.0 {
            let w = chrome::header_menus(ui, host, &menus, left, hdr / 2.0, (right - left).max(0.0));
            head_used = ui.hit([left, 0.0, w, hdr]);
        } else if names {
            let w = chrome::header_menus(ui, host, &menus, x, TOOL_H / 2.0, names_w + 1.0);
            used |= ui.hit([x, 0.0, w, TOOL_H]);
            x += w + GAP;
        } else {
            // (this also closes a menu left open when the window got too narrow for the names)
            chrome::header_menus(ui, host, &[], x, TOOL_H / 2.0, 0.0);
        }

        // up, back, forward
        let nav = [Tool::new("arrow-up", self.can_up(), false, 47_000), Tool::new("arrow-left", self.can_back(), false, 47_001), Tool::new("arrow-right", self.can_forward(), false, 47_002)];
        match tool_pill(ui, x, by, &nav, &mut used) {
            Some(0) => self.go_up(),
            Some(1) => self.go_back(),
            Some(2) => self.go_forward(),
            _ => {}
        }
        x += pill_w(3) + GAP;

        // the view modes side by side, or one button that opens them
        let modes = [(ViewMode::Icons, "layout-grid", cmd::VIEW_ICONS), (ViewMode::Compact, "columns-2", cmd::VIEW_COMPACT), (ViewMode::Details, "list", cmd::VIEW_DETAILS), (ViewMode::Gallery, "image", cmd::VIEW_GALLERY)];
        let mut chosen = None;
        if views == 4 {
            let tools: Vec<Tool> = modes.iter().enumerate().map(|(i, (m, g, _))| Tool::new(g, true, self.prefs.view == *m, 47_010 + i as u64)).collect();
            if let Some(i) = tool_pill(ui, x, by, &tools, &mut used) {
                chosen = Some(modes[i].2);
            }
        } else {
            let (_, glyph, _) = modes.iter().find(|(m, _, _)| *m == self.prefs.view).copied().unwrap_or(modes[0]);
            if tool_pill(ui, x, by, &[Tool::new(glyph, true, self.menu.is_some(), 47_013)], &mut used).is_some() {
                self.last_pointer = [x, by + BTN + 6.0];
                self.view_modes_menu([x, by + BTN + 6.0]);
            }
        }
        x += pill_w(views) + GAP;

        // the right end: search, the Information panel, the ≡ menu
        let mut right_tools = vec![Tool::new("search", true, self.filter_open || !self.filter.is_empty(), 47_022)];
        if info {
            right_tools.push(Tool::new("panel-right", true, self.prefs.info_panel, 47_021));
        }
        if menu {
            right_tools.push(Tool::new("menu", true, self.menu.is_some(), 47_020));
        }
        let rx = right - pill_w(right_tools.len()) + 1.0;
        let pressed = tool_pill(ui, rx, by, &right_tools, &mut used);
        let pressed = pressed.map(|i| right_tools[i].key);

        // the location bar between them
        let bar = [x, by - 1.0, (rx - GAP - 1.0 - x).max(80.0), BTN + 2.0];
        used |= ui.hit(bar);
        self.location_bar(ui, bar, host);

        if let Some(id) = chosen {
            self.command(id, host);
        }
        match pressed {
            Some(47_022) => {
                if self.filter_open || !self.filter.is_empty() {
                    self.filter_open = false;
                    self.set_query(String::new());
                } else {
                    self.command(crate::actions::FIND, host);
                }
            }
            Some(47_021) => self.command(crate::actions::INFO_PANEL, host),
            Some(47_020) => {
                let at = [right - 6.0, by + BTN + 6.0];
                self.last_pointer = at;
                self.hamburger(at);
            }
            _ => {}
        }
        self.editing = ui.editing();
        // the window's buttons and the drag area: the header bar's row, or the toolbar's when it is the header
        if hdr > 0.0 {
            chrome::integrated(ui, host, [l.w, l.h], hdr, head_used);
        } else {
            chrome::integrated(ui, host, [l.w, l.h], TOOL_H, used);
        }
    }

    /// The menu under the single view-mode button of a narrow toolbar.
    fn view_modes_menu(&mut self, at: [f32; 2]) {
        use chebrium::appmenu::Item;
        let v = self.prefs.view;
        let items = vec![
            Item::new(cmd::VIEW_ICONS, "Icons").key("Ctrl+1").icon("layout-grid").checked(v == ViewMode::Icons),
            Item::new(cmd::VIEW_COMPACT, "Compact").key("Ctrl+3").icon("columns-2").checked(v == ViewMode::Compact),
            Item::new(cmd::VIEW_DETAILS, "Details").key("Ctrl+2").icon("list").checked(v == ViewMode::Details),
            Item::new(cmd::VIEW_GALLERY, "Gallery").key("Ctrl+4").icon("image").checked(v == ViewMode::Gallery),
        ];
        self.menu = Some(chebrium::popmenu::PopMenu::new(at, items));
    }

    /// Dolphin's location bar: Home › Documents › … in a field; a press on its free part types a location.
    fn location_bar(&mut self, ui: &mut Ui<'_>, r: [f32; 4], host: &mut Host) {
        let (ink, dark) = (ui.ink, ui.dark);
        if let Some(text) = self.want_location.take() {
            ui.begin_edit("location", &text);
            self.locating = true;
        }
        if self.locating {
            let mut buf = self.location_text();
            if let Some(t) = ui.edit_text("location") {
                buf = t.to_string();
            }
            if ui.text_field(r, "location", &mut buf) {
                self.locating = false;
                self.go_typed(&buf);
            } else if !ui.editing() {
                self.locating = false;
            }
            return;
        }
        let _ = dark;
        ui.fill(r, r[3] / 2.0, ink, 0.065);
        ui.push_clip(r);
        let cy = r[1] + r[3] / 2.0;
        let mut x = r[0] + 12.0;
        let mut go = None;
        if self.pseudo() {
            let glyph = if self.computer() { "laptop" } else { "history" };
            ui.glyph(x + 8.0, cy, 15.0, glyph, ui.accent, 1.0);
            ui.text_raw(x + 24.0, cy + 4.5, &crate::place_title(&self.cwd), 13.0, false, ink, 0.9, Align::Left);
        } else {
            let mut parts = self.crumbs();
            let size = 13.0;
            let sep = 16.0;
            let max_w = r[2] - 40.0;
            // the folder's own name may be longer than the bar: its end is cut
            if let Some((n, _)) = parts.last_mut() {
                *n = fit(ui, n, size, true, max_w - 24.0);
            }
            let widths: Vec<f32> = parts.iter().map(|(n, _)| ui.measure_raw(n, size, false) + 16.0).collect();
            let mut start = 0;
            while start + 1 < parts.len() && widths[start..].iter().sum::<f32>() + sep * (parts.len() - start) as f32 > max_w {
                start += 1;
            }
            if start > 0 {
                ui.text_raw(x, cy + 4.5, "…", size, false, ink, 0.5, Align::Left);
                x += 18.0;
            }
            for (i, (name, path)) in parts.iter().enumerate().skip(start) {
                let last = i + 1 == parts.len();
                let cr = [x, r[1] + 4.0, widths[i], r[3] - 8.0];
                let hov = ui.hit(cr);
                if hov {
                    ui.fill(cr, cr[3] / 2.0, ink, 0.09);
                }
                if i == 0 && *path == fsops::home() {
                    ui.glyph(x + 10.0, cy, 14.0, "house", ink, 0.7);
                    ui.text_raw(x + 20.0, cy + 4.5, name, size, last, ink, 0.9, Align::Left);
                    x += 12.0;
                } else {
                    ui.text_raw(x + 8.0, cy + 4.5, name, size, last, ink, if last { 0.95 } else { 0.75 }, Align::Left);
                }
                if hov && ui.click {
                    go = Some(path.clone());
                }
                x += widths[i];
                if !last {
                    ui.glyph(x + 4.0, cy, 11.0, "chevron-right", ink, 0.4);
                    x += sep;
                }
            }
        }
        ui.pop_clip();
        // the free part types a location
        let free = [x + 4.0, r[1], (r[0] + r[2] - x - 4.0).max(0.0), r[3]];
        if ui.hit(free) {
            ui.want_cursor(Cursor::Text);
            if ui.click {
                self.want_location = Some(self.location_text());
                host.redraw = true;
            }
        }
        if let Some(p) = go {
            if p != self.cwd {
                self.go(p);
            }
        }
    }

    /// The search bar under the toolbar: the field, what is searched, how far it got.
    pub fn dolphin_find(&mut self, ui: &mut Ui<'_>, l: &Lay) {
        let ink = ui.ink;
        let r = l.find;
        ui.fill([r[0], r[1] + r[3] - 1.0, r[2], 1.0], 0.0, ink, 0.08);
        let fw = (r[2] - 240.0).clamp(160.0, 520.0);
        let fr = [r[0] + 12.0, r[1] + 7.0, fw, r[3] - 14.0];
        self.query_field(ui, fr);
        let what = if self.pseudo() {
            chebrium::i18n::trf("in {}", &[crate::place_title(&self.cwd)])
        } else {
            chebrium::i18n::trf("in {} and its folders", &[crate::place_title(&self.cwd)])
        };
        let what = fit(ui, &what, 12.0, false, r[2] - fw - 40.0);
        ui.text_raw(fr[0] + fw + 14.0, r[1] + r[3] / 2.0 + 4.0, &what, 12.0, false, ink, 0.55, Align::Left);
    }

    pub fn dolphin_status(&mut self, ui: &mut Ui<'_>, l: &Lay, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let r = l.status;
        let cy = r[1] + r[3] / 2.0 + 0.5;
        let mut status = self.status();
        if let Some(c) = self.chooser.as_ref().filter(|c| c.replace) {
            status = chebrium::i18n::trf("“{}” already exists. Replace it?", &[c.name.trim().to_string()]);
        }
        // right: the free space of the disk, then the zoom
        let mut rx = r[0] + r[2] - 12.0;
        if let Some((free, total)) = self.space.filter(|_| r[2] > 520.0) {
            let sw = 150.0;
            let sr = [rx - sw, cy - 9.0, sw, 18.0];
            rx -= sw + 14.0;
            let used = if total > 0 { 1.0 - free as f32 / total as f32 } else { 0.0 };
            ui.fill(sr, 9.0, ink, 0.08);
            let col = if used > 0.9 { [0.86, 0.27, 0.24] } else { accent };
            ui.fill([sr[0], sr[1], (sr[2] * used).max(18.0), sr[3]], 9.0, col, 0.40);
            let t = chebrium::i18n::trf("{} free", &[fsops::human_size(free)]);
            ui.text_raw(sr[0] + sr[2] / 2.0, cy + 4.0, &t, 11.0, false, ink, 0.85, Align::Center);
        }
        if r[2] > 420.0 {
            let zw = 110.0;
            let zr = [rx - zw, cy - 4.0, zw, 8.0];
            rx -= zw + 34.0;
            ui.glyph(zr[0] - 14.0, cy, 13.0, "zoom-in", ink, 0.55);
            if self.prefs.view == ViewMode::Gallery {
                // the knob to the right: bigger tiles, fewer of them a row
                let sum = (crate::gallery::MIN_COLS + crate::gallery::MAX_COLS) as f32;
                let mut v = sum - self.prefs.gallery_cols as f32;
                ui.slider_bare(zr, &mut v, crate::gallery::MIN_COLS as f32, crate::gallery::MAX_COLS as f32);
                let cols = (sum - v.round()) as u32;
                if cols != self.prefs.gallery_cols {
                    self.prefs.gallery_cols = cols;
                    self.save_prefs();
                    host.redraw = true;
                }
            } else {
            let icons = self.prefs.view == ViewMode::Icons;
            let (lo, hi) = if icons { (40.0, 128.0) } else { (24.0, 44.0) };
            let mut v = if icons { self.prefs.icon_size } else { self.prefs.row_h };
            let dragging = ui.slider_bare(zr, &mut v, lo, hi);
            let v = v.round();
            let old = if icons { self.prefs.icon_size } else { self.prefs.row_h };
            if (v - old).abs() >= 1.0 {
                if icons {
                    self.prefs.icon_size = v;
                } else {
                    self.prefs.row_h = v;
                }
                host.redraw = true;
            }
            if !dragging && (v - old).abs() >= 1.0 {
                self.save_prefs();
            }
            }
        }
        let status = fit(ui, &status, 12.0, false, (rx - r[0] - 24.0).max(60.0));
        ui.text_raw(r[0] + 14.0, cy + 4.2, &status, 12.0, false, ink, 0.75, Align::Left);
    }

    /// The Places card: Dolphin's sections (Places, Recent, System, Devices) in the Finder card that runs the whole height.
    /// The window's buttons sit on its top, so the rows start below them; a short window scrolls them.
    pub fn dolphin_places(&mut self, ui: &mut Ui<'_>, side: [f32; 4], drop_hot: Option<&PathBuf>, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let card = [8.0, 8.0, side[2] - 16.0, side[3] - 16.0];
        let (x, w, row_h) = (14.0, side[2] - 28.0, SIDE_ROW);
        let headers = self.prefs.sidebar_headers;
        // the rows with their rectangles as if not scrolled
        let mut rows: Vec<(String, &'static str, PathBuf, [f32; 4], bool)> = Vec::new();
        let mut heads: Vec<(String, f32)> = Vec::new();
        // the rows start below the window's buttons when they sit on this card (a Mac-style desktop), else near its top
        let bar = if self.header_row { HEADER_H } else { TOOL_H };
        let top = if chrome::button_room(host)[0] > 0.0 { bar / 2.0 + 30.0 } else { 20.0 };
        let clip_y = top - 12.0;
        let mut y = top;
        for (title, group) in self.side_groups() {
            if group.is_empty() {
                continue;
            }
            if headers {
                heads.push((chebrium::i18n::tr(title).to_uppercase(), y + 6.0));
                y += SIDE_HEAD;
            }
            for (name, glyph, path) in group {
                rows.push((name, glyph, path, [x, y, w, row_h], false));
                y += SIDE_STEP;
            }
            y += SIDE_GAP;
        }
        // the disks: rows like the places, each with a thin line of how full it is under its name
        if !self.devices.is_empty() {
            if headers {
                heads.push((chebrium::i18n::tr("Devices").to_uppercase(), y + 6.0));
                y += SIDE_HEAD;
            }
            for d in &self.devices {
                rows.push((d.label.clone(), memrium_core::fsops::device_glyph(&d.path), d.path.clone(), [x, y, w, row_h + 4.0], true));
                y += SIDE_STEP + 4.0;
            }
        }
        // scrolling: the wheel over the card moves the rows under the buttons
        let max = (y + 8.0 - (card[1] + card[3])).max(0.0);
        if ui.scroll != 0.0 && max > 0.0 && ui.hit(card) {
            self.side_scroll += ui.scroll;
            ui.scroll = 0.0;
        }
        self.side_scroll = self.side_scroll.clamp(0.0, max);
        let off = self.side_scroll;
        for (_, _, _, r, _) in rows.iter_mut() {
            r[1] -= off;
        }
        for (_, hy) in heads.iter_mut() {
            *hy -= off;
        }
        self.place_rects = rows.iter().map(|(_, _, p, r, _)| (p.clone(), *r)).collect();
        // (a phone does not say how full it is: no line)
        let devices: Vec<Option<f32>> = self.devices.iter().map(|d| (d.total > 0).then(|| (1.0 - d.free as f32 / d.total as f32).clamp(0.0, 1.0))).collect();
        let first_dev = rows.iter().position(|r| r.4).unwrap_or(rows.len());
        // everything is cut off above the buttons' row and at the card's bottom
        ui.push_clip([card[0], clip_y, card[2], (card[1] + card[3] - clip_y).max(0.0)]);
        let here = rows.iter().find(|r| r.2 == self.cwd).map(|r| r.3);
        self.glide_highlight(ui, host, here);
        for (t, ty) in &heads {
            ui.text_raw(23.0, ty + 4.0, t, 10.0, true, ink, 0.4, Align::Left);
        }
        let mut go = None;
        for (i, (name, glyph, path, r, dev)) in rows.iter().enumerate() {
            let here = self.cwd == *path;
            let hov = ui.hit(*r) && ui.hit([card[0], clip_y, card[2], (card[1] + card[3] - clip_y).max(0.0)]);
            if drop_hot == Some(path) {
                ui.fill(*r, 8.0, accent, 0.4);
            } else if !here {
                let wash = ui.ease(48_000 + i as u64, if hov { 1.0 } else { 0.0 }, 22.0);
                ui.fill(*r, 8.0, ink, 0.07 * wash);
            }
            let used = if *dev { devices.get(i - first_dev).copied().flatten() } else { None };
            // the name moves up a little to leave room for the line
            let icy = r[1] + r[3] / 2.0 - if used.is_some() { 2.0 } else { 0.0 };
            if *dev {
                ui.glyph(r[0] + 15.0, icy, SIDE_ICON, glyph, accent, 1.0);
            } else {
                crate::view::side_glyph(ui, r[0] + 15.0, icy, SIDE_ICON, glyph, name, accent);
            }
            let label = fit(ui, name, SIDE_TEXT, here, r[2] - 38.0);
            ui.text_raw(r[0] + 31.0, icy + 4.4, &label, SIDE_TEXT, here, ink, 0.95, Align::Left);
            if let Some(used) = used {
                let bar = [r[0] + 31.0, r[1] + r[3] - 4.0, r[2] - 41.0, 2.0];
                ui.fill(bar, 1.25, ink, 0.12);
                if used > 0.0 {
                    let col = if used > 0.9 { [0.92, 0.3, 0.27] } else { accent };
                    ui.fill([bar[0], bar[1], (bar[2] * used).max(2.5), bar[3]], 1.25, col, 1.0);
                }
            }
            if hov && ui.click {
                go = Some(path.clone());
            }
        }
        ui.pop_clip();
        if let Some(p) = go {
            self.go(p);
        }
    }

    /// The Information panel: a big picture of the selection (or the folder) and what is known about it.
    pub fn info_panel(&mut self, ui: &mut Ui<'_>, r: [f32; 4], host: &mut Host) {
        let ink = ui.ink;
        let sel = self.selected_entries().into_iter().cloned().collect::<Vec<_>>();
        let e = match sel.as_slice() {
            [one] => Some(one.clone()),
            [] if !self.pseudo() => crate::places::entry_of(&self.cwd),
            _ => None,
        };
        let cx = r[0] + r[2] / 2.0;
        let mut y = r[1] + 20.0;
        let Some(e) = e else {
            if !sel.is_empty() {
                ui.glyph(cx, y + 70.0, 64.0, "copy", ui.accent, 0.8);
                let size: u64 = sel.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
                ui.text_raw(cx, y + 150.0, &chebrium::i18n::trf("{} items", &[sel.len().to_string()]), 14.0, true, ink, 0.95, Align::Center);
                ui.text_raw(cx, y + 172.0, &fsops::human_size(size), 12.0, false, ink, 0.6, Align::Center);
            }
            return;
        };
        let pw = r[2] - 32.0;
        let ph = 170.0;
        let preview = if e.is_dir { None } else { self.previews.get(&e) };
        let pic = preview.as_ref().and_then(|p| p.pic.clone()).or_else(|| self.icons.get(&e, true).map(|i| i.pic.clone()));
        match pic {
            Some(p) => {
                let (w0, h0) = (p.w as f32, p.h as f32);
                let k = (pw / w0).min(ph / h0).min(if preview.as_ref().is_some_and(|x| x.pic.is_some()) { 4.0 } else { 1.2 });
                let (dw, dh) = (w0 * k, h0 * k);
                ui.picture([cx - dw / 2.0, y + (ph - dh) / 2.0, dw, dh], &p, [0.0, 0.0, w0, h0], 1.0);
            }
            None => ui.glyph(cx, y + ph / 2.0, 72.0, e.kind.icon(), e.kind.tint(ui.accent), 1.0),
        }
        y += ph + 22.0;
        let name = fit(ui, e.title(), 14.0, true, r[2] - 24.0);
        ui.text_raw(cx, y, &name, 14.0, true, ink, 0.95, Align::Center);
        y += 26.0;
        let mut facts: Vec<(String, String)> = Vec::new();
        if e.is_dir {
            let p = self.previews.get(&e);
            facts.push(("Type".into(), chebrium::i18n::tr("Folder").into_owned()));
            if let Some(p) = p {
                facts.extend(p.facts.clone());
            }
        } else {
            facts.push(("Type".into(), memrium_core::mimeapps::describe(&memrium_core::mimeapps::mime_of(&e.path))));
            facts.push(("Size".into(), fsops::human_size(e.size)));
            if let Some(p) = &preview {
                facts.extend(p.facts.iter().filter(|(k, _)| k != "Size" && k != "Type").cloned());
            }
        }
        facts.push(("Modified".into(), fsops::format_time(e.modified)));
        if self.mixed() {
            facts.push(("Location".into(), e.path.parent().map(|p| p.display().to_string()).unwrap_or_default()));
        }
        let kx = r[0] + r[2] * 0.42;
        for (k, v) in facts {
            let key = chebrium::i18n::tr(&k).into_owned() + ":";
            ui.text_raw(kx - 8.0, y, &key, 12.0, false, ink, 0.55, Align::Right);
            let v = widgets::fit_start(ui, &v, 12.0, false, r[0] + r[2] - kx - 12.0);
            ui.text_raw(kx, y, &v, 12.0, false, ink, 0.9, Align::Left);
            y += 20.0;
            if y > r[1] + r[3] - 10.0 {
                break;
            }
        }
        let _ = host;
    }

    /// The menu behind the ≡ button: the view, the panels, the look.
    fn hamburger(&mut self, at: [f32; 2]) {
        use chebrium::appmenu::Item;
        let mut v = vec![
            Item::new(crate::actions::NEW_TAB, "New Tab").key("Ctrl+T").icon("plus"),
            Item::new(crate::actions::NEW_WINDOW, "New Window").key("Ctrl+N").icon("folder"),
            Item::new(cmd::NEW_FOLDER, "New Folder").key("Ctrl+Shift+N").icon("folder-plus").enabled(!self.pseudo()),
            Item::sep(),
            Item::new(cmd::UNDO, "Undo").key("Ctrl+Z").icon("undo-2").enabled(self.fm.can_undo()),
            Item::new(cmd::PASTE, "Paste").key("Ctrl+V").icon("clipboard-paste").enabled(!self.pseudo() && self.fm.can_paste()),
            Item::sep(),
        ];
        v.extend(crate::actions::view_menu(self));
        v.push(Item::sep());
        v.push(Item::new(cmd::SIDEBAR, "Show Places Panel").checked(self.prefs.sidebar));
        v.push(Item::new(cmd::STATUSBAR, "Show Status Bar").checked(self.prefs.status_bar));
        v.push(Item::parent("Settings", crate::actions::settings_menu(self)).icon("settings"));
        v.push(Item::sep());
        v.push(Item::new(cmd::TERMINAL, "Open Terminal here").icon("terminal").enabled(!self.pseudo()));
        self.menu = Some(chebrium::popmenu::PopMenu::new(at, v));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbar_drops_what_does_not_fit() {
        const NAMES: f32 = 230.0;
        // a roomy window shows everything, the menu names too
        assert_eq!(toolbar_plan(900.0, NAMES, false), (true, 3, true));
        // a narrower one folds the view modes into one button
        assert_eq!(toolbar_plan(640.0, NAMES, false), (true, 1, true));
        // then the Information button goes
        assert_eq!(toolbar_plan(600.0, NAMES, false), (true, 1, false));
        // then the names give way to the ≡ button
        let (names, _, _) = toolbar_plan(480.0, NAMES, false);
        assert!(!names);
        // with the desktop's menu bar there are no names and no ≡: the same width has room for more
        assert_eq!(toolbar_plan(440.0, 0.0, true), (false, 3, true));
        assert_ne!(toolbar_plan(440.0, 0.0, false), (false, 3, true));
        // a hopeless width still gives the smallest set
        assert_eq!(toolbar_plan(10.0, NAMES, false), (false, 1, false));
    }
}
