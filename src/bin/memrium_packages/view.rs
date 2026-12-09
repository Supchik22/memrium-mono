//! Drawing the window: the floating glass sidebar of categories and collections, the paper sheet with the toolbar row
//! (title, refresh, search), the list of packages, the details card and the note at the bottom.

use crate::catalog::{self, Cat, Set, View};
use crate::{cmd, PackagesApp, Status};
use chebrium::app::Host;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::picture::Pic;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, fit, round_button, Round};
use std::sync::Arc;

pub const SIDE_W: f32 = 228.0;
pub const TOP_H: f32 = 52.0;
pub const ROW_H: f32 = 60.0;
const TILE_MIN: f32 = 150.0;
const TILE_H: f32 = 142.0;
const DETAIL_W: f32 = 352.0;
const SIDE_PITCH: f32 = 32.0;
/// the list's rows start this far down the content
const PAD: f32 = 4.0;
const TOAST_S: f32 = 1.8;

pub(crate) fn paper(ui: &Ui<'_>) -> [f32; 3] {
    if ui.dark {
        [0.0; 3]
    } else {
        [1.0; 3]
    }
}

/// A package's icon: the theme's picture, or a tile of the accent with the glyph of its kind.
fn paint_icon(ui: &mut Ui<'_>, pic: Option<Arc<Pic>>, glyph: &str, cx: f32, cy: f32, side: f32) {
    match pic {
        Some(pic) => {
            let (pw, ph) = (pic.w as f32, pic.h as f32);
            ui.picture([cx - side / 2.0, cy - side / 2.0, side, side], &pic, [0.0, 0.0, pw, ph], 1.0);
        }
        None => {
            let s = side * 0.86;
            let r = [cx - s / 2.0, cy - s / 2.0, s, s];
            let accent = ui.accent;
            ui.fill(r, s * 0.27, accent, if ui.dark { 0.24 } else { 0.14 });
            ui.fill([r[0] + s * 0.2, r[1], s * 0.6, 1.0], 0.5, [1.0; 3], if ui.dark { 0.10 } else { 0.5 });
            ui.glyph(cx, cy, s * 0.52, glyph, accent, 0.95);
        }
    }
}

/// A small pill with a word in it, its right edge at `right`; returns its left edge.
pub(crate) fn badge(ui: &mut Ui<'_>, right: f32, cy: f32, text: &str, colour: [f32; 3]) -> f32 {
    let tw = ui.measure(text, 10.5, true);
    let r = [right - tw - 16.0, cy - 9.0, tw + 16.0, 18.0];
    ui.fill(r, 9.0, colour, if ui.dark { 0.24 } else { 0.14 });
    ui.text(r[0] + 8.0, cy + 3.8, text, 10.5, true, colour, 1.0, Align::Left);
    r[0]
}

/// Lines of at most `max_w`, at most `max_lines` of them (the last cut with an ellipsis).
pub(crate) fn wrap(ui: &mut Ui<'_>, text: &str, size: f32, bold: bool, max_w: f32, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let next = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if ui.measure_raw(&next, size, bold) <= max_w || cur.is_empty() {
            cur = next;
            i += 1;
        } else {
            lines.push(std::mem::take(&mut cur));
            if lines.len() == max_lines {
                break;
            }
        }
    }
    if !cur.is_empty() && lines.len() < max_lines {
        lines.push(cur);
    } else if i < words.len() || !cur.is_empty() {
        // more than fits: the last line ends with an ellipsis
        if let Some(last) = lines.last_mut() {
            let mut s = format!("{last} {}", words.get(i).copied().unwrap_or(""));
            s = fit(ui, &format!("{s} …"), size, bold, max_w);
            *last = s;
        }
    }
    for l in lines.iter_mut() {
        if ui.measure_raw(l, size, bold) > max_w {
            *l = fit(ui, l, size, bold, max_w);
        }
    }
    lines
}

/// A ring of dots that turns: something is being made.
fn spinner(ui: &mut Ui<'_>, cx: f32, cy: f32, radius: f32, t: f32, colour: [f32; 3]) {
    let n = 10;
    let head = (t * 1.1).fract() * n as f32;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let behind = (head - i as f32).rem_euclid(n as f32) / n as f32;
        let d = (radius * 0.32).max(2.5);
        let (x, y) = (cx + a.cos() * radius, cy + a.sin() * radius);
        ui.fill([x - d / 2.0, y - d / 2.0, d, d], d / 2.0, colour, 0.15 + 0.75 * (1.0 - behind));
    }
}

/// Glide a highlight's springs to `target` (snapping when it is the first time or far away); returns where it is.
pub(crate) fn glide(springs: &mut [chebrium::spring::Spring; 5], init: &mut bool, target: Option<[f32; 4]>, dt: f32, far: f32, host: &mut Host) -> ([f32; 4], f32) {
    match target {
        Some(t) => {
            let jump = !*init || (springs[1].x - t[1]).abs() > far;
            for (s, v) in springs.iter_mut().zip(t) {
                s.target = v;
            }
            springs[4].target = 1.0;
            if jump {
                for s in springs.iter_mut().take(4) {
                    s.snap();
                }
                if !*init {
                    springs[4].x = 0.0;
                }
                *init = true;
            }
        }
        None => springs[4].target = 0.0,
    }
    for s in springs.iter_mut() {
        s.update(dt);
    }
    host.redraw |= springs.iter().any(|s| !s.at_rest());
    ([springs[0].x, springs[1].x, springs[2].x.max(0.0), springs[3].x.max(0.0)], springs[4].x.clamp(0.0, 1.0))
}

impl PackagesApp {
    pub fn draw_window(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        chrome::resize_borders(ui, host, size);
        let [w, h] = size;
        let held = self.menu.is_some().then(|| chebrium::popmenu::shield(ui));
        self.icons.begin_frame();
        let paper = paper(ui);
        ui.fill([SIDE_W, 0.0, w - SIDE_W, h], 0.0, paper, if ui.dark { 0.32 } else { 0.78 });
        // (no list yet: the note about it takes the whole sheet, there is nothing to detail)
        let detail_w = if self.pkgs.is_empty() { 0.0 } else { DETAIL_W.min((w - SIDE_W) * 0.44) };
        let list = [SIDE_W, TOP_H, w - SIDE_W - detail_w, h - TOP_H];
        // the toolbar first: its field takes the keyboard before the list reads it
        let used = if self.view == View::Flakes {
            // (a page of its own: toolbar, list and card)
            self.draw_flakes(ui, [SIDE_W, 0.0, w - SIDE_W, h], host)
        } else {
            let used = self.draw_toolbar(ui, [SIDE_W, 0.0, w - SIDE_W, TOP_H], host);
            self.draw_list(ui, list, host);
            if detail_w > 0.0 {
                self.draw_detail(ui, [w - detail_w, TOP_H, detail_w - 12.0, h - TOP_H - 12.0], host);
            }
            used
        };
        self.draw_sidebar(ui, h, host);
        self.draw_toast(ui, list, host);
        chrome::integrated(ui, host, size, TOP_H, used);
        self.icons.end_frame();
        if let (Some(m), Some(held)) = (self.menu.as_mut(), held) {
            let out = m.draw(ui, held, size);
            host.redraw = true;
            match out {
                chebrium::popmenu::Outcome::Open => {}
                chebrium::popmenu::Outcome::Chosen(id) => {
                    self.menu = None;
                    if let Some(s) = catalog::Sort::ALL.get(id as usize) {
                        self.sort = *s;
                        self.refilter();
                    }
                }
                chebrium::popmenu::Outcome::Closed => self.menu = None,
            }
        }
    }

    // ---------------------------------------------------------------- toolbar

    fn draw_toolbar(&mut self, ui: &mut Ui<'_>, bar: [f32; 4], host: &mut Host) -> bool {
        let ink = ui.ink;
        let cy = TOP_H / 2.0;
        let busy = matches!(self.status, Status::Evaluating { .. } | Status::Updating { .. } | Status::Starting);
        // the search field at the right end, the refresh pill before it
        let sw = 290.0f32.min(bar[2] * 0.4);
        let fr = [bar[0] + bar[2] - 16.0 - sw, cy - 15.0, sw, 30.0];
        let pill = [fr[0] - 12.0 - 36.0, cy - 16.0, 36.0, 32.0];
        ui.fill(pill, 16.0, ink, 0.065);
        if round_button(ui, pill[0] + 18.0, cy, "refresh-cw", Round::ink(30.0).glyph(16.0).enabled(!busy)) {
            self.command(cmd::REFRESH, host);
        }

        let mut buf = self.query.clone();
        let mut fake = None;
        if let Some((text, select_all)) = self.want_search.take() {
            if select_all {
                ui.begin_edit("search", &text);
            } else {
                // typing on the list: the field starts with the letter and the caret after it (a click does that)
                buf = text;
                fake = Some((ui.mouse, ui.click));
                ui.mouse = [fr[0] + fr[2] / 2.0, cy];
                ui.click = true;
                if ui.editing() {
                    ui.end_edit();
                }
            }
        }
        let typed_before = buf.clone();
        ui.text_field(fr, "search", &mut buf);
        if let Some((m, c)) = fake {
            ui.mouse = m;
            ui.click = c;
            host.redraw = true;
        }
        let live = ui.edit_text("search").map(str::to_string).unwrap_or(buf);
        let _ = typed_before;
        if live != self.query {
            self.query = live;
            self.refilter();
        }
        self.editing = ui.editing();
        let empty = ui.edit_text("search").map_or(self.query.is_empty(), str::is_empty);
        if empty {
            ui.text(fr[0] + 10.0, cy + 4.5, "Search packages", 12.5, false, ink, 0.4, Align::Left);
        }
        let xr = [fr[0] + fr[2] - 28.0, fr[1], 28.0, fr[3]];
        if empty {
            ui.glyph(xr[0] + 13.0, cy, 14.0, "search", ink, 0.45);
        } else {
            let hov = ui.hit(xr);
            ui.glyph(xr[0] + 13.0, cy, 13.0, "x", ink, if hov { 0.85 } else { 0.5 });
            if hov && ui.click {
                self.query.clear();
                if ui.editing() {
                    ui.begin_edit("search", "");
                }
                self.refilter();
            }
        }

        // the sort pill and the "graphical only" switch before the refresh pill
        let (ink2, accent) = (ui.ink, ui.accent);
        let sort_label = chebrium::i18n::tr(self.sort.label()).into_owned();
        let sw2 = ui.measure_raw(&sort_label, 12.5, false) + 44.0;
        let sort_r = [pill[0] - 10.0 - sw2, cy - 15.0, sw2, 30.0];
        let shov = ui.hit(sort_r);
        let swash = ui.ease(0x7c00_0001, if shov || self.menu.is_some() { 1.0 } else { 0.0 }, 22.0);
        ui.fill(sort_r, 15.0, ink2, 0.065 + 0.05 * swash);
        ui.glyph(sort_r[0] + 15.0, cy, 13.0, "arrow-up-down", ink2, 0.6);
        ui.text_raw(sort_r[0] + 28.0, cy + 4.5, &sort_label, 12.5, false, ink2, 0.9, Align::Left);
        if shov && ui.click && self.menu.is_none() {
            let items = catalog::Sort::ALL.iter().enumerate().map(|(i, s)| chebrium::appmenu::Item::new(i as u32, chebrium::i18n::tr(s.label()).into_owned()).checked(*s == self.sort)).collect();
            self.menu = Some(chebrium::popmenu::PopMenu::new([sort_r[0], sort_r[1] + sort_r[3] + 4.0], items));
        }
        let gui_n = self.counts.get(&View::Gui).copied().unwrap_or(0);
        let gui_label = chebrium::i18n::tr("Graphical only").into_owned();
        let gw = ui.measure_raw(&gui_label, 12.5, false) + 44.0;
        let gui_r = [sort_r[0] - 8.0 - gw, cy - 15.0, gw, 30.0];
        let ghov = ui.hit(gui_r);
        let on = self.gui_only;
        let gwash = ui.ease(0x7c00_0002, if ghov { 1.0 } else { 0.0 }, 22.0);
        ui.fill(gui_r, 15.0, if on { accent } else { ink2 }, if on { 0.22 + 0.06 * gwash } else { 0.065 + 0.05 * gwash });
        // a little box with a tick when on
        let bx = [gui_r[0] + 9.0, cy - 7.0, 14.0, 14.0];
        if on {
            ui.fill(bx, 4.0, accent, 1.0);
            ui.glyph(bx[0] + 7.0, cy, 11.0, "check", [1.0; 3], 1.0);
        } else {
            ui.fill(bx, 4.0, ink2, 0.25);
            ui.fill([bx[0] + 1.5, bx[1] + 1.5, bx[2] - 3.0, bx[3] - 3.0], 3.0, paper(ui), 1.0);
        }
        ui.text_raw(gui_r[0] + 30.0, cy + 4.5, &gui_label, 12.5, on, ink2, 0.9, Align::Left);
        if ghov {
            ui.want_cursor(Cursor::Pointer);
            if ui.click && gui_n > 0 {
                self.gui_only = !self.gui_only;
                self.refilter();
            }
        }

        // rows or tiles
        let tog = [gui_r[0] - 8.0 - 32.0, cy - 15.0, 32.0, 30.0];
        let thov = ui.hit(tog);
        let twash = ui.ease(0x7c00_0003, if thov { 1.0 } else { 0.0 }, 22.0);
        ui.fill(tog, 15.0, if self.tiles { accent } else { ink2 }, if self.tiles { 0.22 + 0.06 * twash } else { 0.065 + 0.05 * twash });
        ui.glyph(tog[0] + 16.0, cy, 15.0, if self.tiles { "layout-grid" } else { "list" }, if self.tiles { accent } else { ink2 }, 0.9);
        if thov {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                self.command(cmd::TILES, host);
            }
        }

        // the title and what the list holds
        let tx = bar[0] + 20.0;
        let tw = (tog[0] - 14.0 - tx).max(40.0);
        let title = fit(ui, &chebrium::i18n::tr(self.view.label()), 15.0, true, tw);
        ui.text_raw(tx, cy - 1.5, &title, 15.0, true, ink, 0.95, Align::Left);
        let sub = match &self.status {
            Status::Starting if self.pkgs.is_empty() => chebrium::i18n::tr("Reading the list…").into_owned(),
            Status::Evaluating { .. } => chebrium::i18n::tr("Reading nixpkgs…").into_owned(),
            Status::Failed(_) => chebrium::i18n::tr("No list").into_owned(),
            _ if !self.query.trim().is_empty() => chebrium::i18n::trf("{} found", &[catalog::grouped(self.shown.len())]),
            _ if self.view == View::Installed => chebrium::i18n::trf("{} installed", &[catalog::grouped(self.shown.len())]),
            _ => chebrium::i18n::trf("{} packages", &[catalog::grouped(self.shown.len())]),
        };
        let mut sx = tx;
        if let Status::Updating { .. } = self.status {
            spinner(ui, sx + 5.0, cy + 9.0, 4.5, self.t0.elapsed().as_secs_f32(), ink);
            sx += 15.0;
            host.redraw = true;
            let s = fit(ui, &format!("{sub} · {}", chebrium::i18n::tr("updating")), 11.0, false, tw - 15.0);
            ui.text_raw(sx, cy + 13.0, &s, 11.0, false, ink, 0.5, Align::Left);
        } else {
            let s = fit(ui, &sub, 11.0, false, tw);
            ui.text_raw(sx, cy + 13.0, &s, 11.0, false, ink, 0.5, Align::Left);
        }
        ui.hit(fr) || ui.hit(pill) || ui.hit(sort_r) || ui.hit(gui_r) || ui.hit(tog)
    }

    // ---------------------------------------------------------------- the list

    fn draw_list(&mut self, ui: &mut Ui<'_>, list: [f32; 4], host: &mut Host) {
        self.list_rect = list;
        self.rows.clear();
        if self.pkgs.is_empty() {
            return self.draw_waiting(ui, list, host);
        }
        if self.tiles {
            return self.draw_tiles(ui, list, host);
        }
        let (ink, accent) = (ui.ink, ui.accent);
        let n = self.shown.len();
        let cursor = self.cursor();
        if std::mem::take(&mut self.reveal) {
            if let Some(c) = cursor {
                widgets::reveal(&mut self.scroll, PAD + c as f32 * ROW_H, PAD + (c + 1) as f32 * ROW_H + 6.0, list[3]);
            }
        }
        let area = widgets::scroll_area(ui, list, n as f32 * ROW_H + PAD * 2.0 + 6.0, &mut self.scroll);
        let (rx, rw) = (list[0] + 10.0, list[2] - 20.0);
        // one highlight glides to the selected row
        let target = cursor.map(|c| [rx, PAD + c as f32 * ROW_H, rw, ROW_H - 4.0]);
        let (hl, ha) = glide(&mut self.list_hl, &mut self.hl_init[1], target, ui.dt(), ROW_H * 8.0, host);
        if ha > 0.01 {
            ui.fill([hl[0], area.y(hl[1]), hl[2], hl[3]], 12.0, accent, ha * if ui.dark { 0.34 } else { 0.22 });
        }
        let mut chosen = None;
        let mut copy = false;
        for i in area.rows(ROW_H, n) {
            let idx = self.shown[i];
            let r = [rx, area.y(PAD + i as f32 * ROW_H), rw, ROW_H - 4.0];
            let hov = area.hit(ui, r);
            let selected = self.sel == Some(idx);
            widgets::list_row(ui, r, 12.0, 0x7a00_0000 + i as u64, hov && !selected, false);
            self.rows.push((idx, r));
            let p = &self.pkgs[idx as usize];
            let main = self.metas.get(&p.attr).and_then(|m| m.as_ref().ok()).and_then(|m| m.main_program.clone());
            let font_key = (p.cat == Cat::Fonts && p.set != Set::Flathub).then(|| crate::fonts::key_of(&p.pname, &p.version));
            let pic = self.icons.get(p, main.as_deref());
            let cy = r[1] + r[3] / 2.0;
            let dark = ui.dark;
            match font_key.and_then(|k| self.font_prev.get(&k).and_then(|(pics, _)| pics[if dark { 1 } else { 0 }].clone())) {
                Some(f) => {
                    ui.fill([r[0] + 11.0, cy - 19.0, 38.0, 38.0], 10.0, ink, 0.06);
                    ui.picture([r[0] + 13.0, cy - 17.0, 34.0, 34.0], &f, [0.0, 0.0, f.w as f32, f.h as f32], 1.0);
                }
                None => paint_icon(ui, pic, p.glyph(), r[0] + 30.0, cy, 38.0),
            }
            // the right end: installed, and the set it is in
            let mut right = r[0] + r[2] - 14.0;
            if p.installed || p.flat_installed {
                let label = if !p.installed { "Installed · Flathub" } else { "Installed" };
                right = badge(ui, right, cy - 8.0, label, accent) - 8.0;
            }
            // on Flathub as well (one entry, two sources), or only there
            if p.linked || p.set == Set::Flathub {
                right = badge(ui, right, cy - 8.0, if p.linked { "+ Flathub" } else { "Flathub" }, ink) - 8.0;
            }
            // a program with plugins of its own: a little stack of boxes and how many
            if let Some(list) = self.plugin_map.get(&idx) {
                let t = list.len().to_string();
                let tw = ui.measure_raw(&t, 11.0, true);
                let pr = [right - tw - 30.0, cy - 17.0, tw + 30.0, 18.0];
                ui.fill(pr, 9.0, accent, 0.16);
                ui.glyph(pr[0] + 11.0, pr[1] + 9.0, 11.0, "boxes", accent, 1.0);
                ui.text_raw(pr[0] + 21.0, pr[1] + 13.0, &t, 11.0, true, accent, 1.0, Align::Left);
                right = pr[0] - 8.0;
            }
            let prefix = p.prefix();
            if !prefix.is_empty() {
                let t = fit(ui, prefix, 11.0, false, 140.0);
                let tw = ui.measure_raw(&t, 11.0, false);
                ui.text_raw(right, cy - 4.0, &t, 11.0, false, ink, 0.42, Align::Right);
                right -= tw + 10.0;
            }
            let nx = r[0] + 60.0;
            let name = fit(ui, p.name(), 13.5, true, (right - nx - 8.0).max(40.0));
            ui.text_raw(nx, cy - 3.0, &name, 13.5, true, ink, 0.95, Align::Left);
            let name_w = ui.measure_raw(&name, 13.5, true);
            if !p.version.is_empty() && nx + name_w + 8.0 + 30.0 < right {
                let v = fit(ui, &p.version, 11.5, false, right - nx - name_w - 8.0);
                ui.text_raw(nx + name_w + 7.0, cy - 3.0, &v, 11.5, false, ink, 0.45, Align::Left);
            }
            let desc = if p.desc.is_empty() { chebrium::i18n::tr("No description").into_owned() } else { p.desc.to_string() };
            let d = fit(ui, &desc, 12.0, false, r[0] + r[2] - 14.0 - nx);
            ui.text_raw(nx, cy + 14.0, &d, 12.0, false, ink, if p.desc.is_empty() { 0.35 } else { 0.6 }, Align::Left);
            if hov && ui.click {
                chosen = Some(idx);
                copy = ui.double;
            }
        }
        area.end(ui);
        if let Some(i) = chosen {
            self.sel = Some(i);
            if copy {
                self.command(cmd::COPY_SHELL, host);
            }
        }
        if n == 0 {
            let (cx, cy) = (list[0] + list[2] / 2.0, list[1] + list[3] * 0.36);
            ui.glyph(cx, cy, 40.0, "search", ink, 0.22);
            let msg = if self.query.trim().is_empty() { chebrium::i18n::tr("Nothing here").into_owned() } else { chebrium::i18n::trf("No packages match “{}”", &[self.query.trim().to_string()]) };
            let msg = fit(ui, &msg, 14.0, true, list[2] - 40.0);
            ui.text_raw(cx, cy + 46.0, &msg, 14.0, true, ink, 0.6, Align::Center);
            if self.view != View::All {
                ui.text(cx, cy + 68.0, "Try All Packages in the sidebar", 12.0, false, ink, 0.45, Align::Center);
            }
        }
    }

    // ---------------------------------------------------------------- the tiles

    /// The same packages as a grid: a big icon, the name and a line under it.
    fn draw_tiles(&mut self, ui: &mut Ui<'_>, list: [f32; 4], host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let n = self.shown.len();
        let gap = 8.0;
        let inner = list[2] - 20.0;
        let cols = (((inner + gap) / (TILE_MIN + gap)).floor() as usize).max(1);
        self.cols = cols;
        let tw = (inner - gap * (cols as f32 - 1.0)) / cols as f32;
        let pitch = TILE_H + gap;
        let nrows = n.div_ceil(cols);
        if std::mem::take(&mut self.reveal) {
            if let Some(c) = self.cursor() {
                let r = (c / cols) as f32;
                widgets::reveal(&mut self.scroll, PAD + r * pitch, PAD + r * pitch + TILE_H + 6.0, list[3]);
            }
        }
        let area = widgets::scroll_area(ui, list, nrows as f32 * pitch + PAD * 2.0 + 6.0, &mut self.scroll);
        let mut chosen = None;
        let mut copy = false;
        for row in area.rows(pitch, nrows) {
            for col in 0..cols {
                let i = row * cols + col;
                if i >= n {
                    break;
                }
                let idx = self.shown[i];
                let r = [list[0] + 10.0 + col as f32 * (tw + gap), area.y(PAD + row as f32 * pitch), tw, TILE_H];
                let hov = area.hit(ui, r);
                let selected = self.sel == Some(idx);
                widgets::list_row(ui, r, 16.0, 0x7b00_0000 + i as u64, hov && !selected, false);
                if selected {
                    ui.fill(r, 16.0, accent, if ui.dark { 0.34 } else { 0.22 });
                }
                self.rows.push((idx, r));
                let p = &self.pkgs[idx as usize];
                let main = self.metas.get(&p.attr).and_then(|m| m.as_ref().ok()).and_then(|m| m.main_program.clone());
                let font_key = (p.cat == Cat::Fonts && p.set != Set::Flathub).then(|| crate::fonts::key_of(&p.pname, &p.version));
                let pic = self.icons.get(p, main.as_deref());
                let dark = ui.dark;
                let cx = r[0] + r[2] / 2.0;
                let icy = r[1] + 14.0 + 28.0;
                match font_key.and_then(|k| self.font_prev.get(&k).and_then(|(pics, _)| pics[if dark { 1 } else { 0 }].clone())) {
                    Some(f) => {
                        ui.fill([cx - 28.0, icy - 28.0, 56.0, 56.0], 14.0, ink, 0.06);
                        ui.picture([cx - 26.0, icy - 26.0, 52.0, 52.0], &f, [0.0, 0.0, f.w as f32, f.h as f32], 1.0);
                    }
                    None => paint_icon(ui, pic, p.glyph(), cx, icy, 56.0),
                }
                // installed: a tick on the corner of the tile
                if p.installed || p.flat_installed {
                    ui.fill([r[0] + r[2] - 24.0, r[1] + 8.0, 16.0, 16.0], 8.0, accent, 1.0);
                    ui.glyph(r[0] + r[2] - 16.0, r[1] + 16.0, 11.0, "check", [1.0; 3], 1.0);
                }
                let name = fit(ui, p.name(), 13.0, true, r[2] - 16.0);
                ui.text_raw(cx, r[1] + 94.0, &name, 13.0, true, ink, 0.95, Align::Center);
                let desc = if p.desc.is_empty() { chebrium::i18n::tr("No description").into_owned() } else { p.desc.to_string() };
                for (k, line) in wrap(ui, &desc, 11.5, false, r[2] - 20.0, 2).iter().enumerate() {
                    ui.text_raw(cx, r[1] + 111.0 + k as f32 * 14.0, line, 11.5, false, ink, if p.desc.is_empty() { 0.35 } else { 0.55 }, Align::Center);
                }
                if hov && ui.click {
                    chosen = Some(idx);
                    copy = ui.double;
                }
            }
        }
        area.end(ui);
        if let Some(i) = chosen {
            self.sel = Some(i);
            if copy {
                self.command(cmd::COPY_SHELL, host);
            }
        }
        if n == 0 {
            let (cx, cy) = (list[0] + list[2] / 2.0, list[1] + list[3] * 0.36);
            ui.glyph(cx, cy, 40.0, "search", ink, 0.22);
            let msg = if self.query.trim().is_empty() { chebrium::i18n::tr("Nothing here").into_owned() } else { chebrium::i18n::trf("No packages match “{}”", &[self.query.trim().to_string()]) };
            let msg = fit(ui, &msg, 14.0, true, list[2] - 40.0);
            ui.text_raw(cx, cy + 46.0, &msg, 14.0, true, ink, 0.6, Align::Center);
        }
    }

    /// No list yet: nix is making it (the first time), or it could not.
    fn draw_waiting(&mut self, ui: &mut Ui<'_>, list: [f32; 4], host: &mut Host) {
        let ink = ui.ink;
        let (cx, cy) = (list[0] + list[2] / 2.0, list[1] + list[3] * 0.36);
        let width = list[2] - 60.0;
        match self.status.clone() {
            Status::Failed(e) => {
                ui.glyph(cx, cy, 40.0, "triangle-alert", ink, 0.3);
                ui.text(cx, cy + 46.0, "Could not read the packages", 14.0, true, ink, 0.8, Align::Center);
                let lines = wrap(ui, &e, 12.0, false, width, 4);
                for (k, l) in lines.iter().enumerate() {
                    ui.text_raw(cx, cy + 68.0 + k as f32 * 17.0, l, 12.0, false, ink, 0.55, Align::Center);
                }
                let by = cy + 84.0 + lines.len() as f32 * 17.0;
                if ui.button([cx - 60.0, by, 120.0, 32.0], "Try Again", true) {
                    self.reload(true);
                }
            }
            s => {
                let t = self.t0.elapsed().as_secs_f32();
                spinner(ui, cx, cy, 15.0, t, ui.accent);
                host.redraw = true;
                ui.text(cx, cy + 46.0, "Reading the packages of nixpkgs", 14.0, true, ink, 0.85, Align::Center);
                let (at, secs) = match &s {
                    Status::Evaluating { since, at } => (at.clone(), Some(since.elapsed().as_secs())),
                    _ => (String::new(), None),
                };
                for (k, l) in wrap(ui, &chebrium::i18n::tr("The first time takes a minute or two. After that the list opens at once and is brought up to date in the background."), 12.0, false, width.min(380.0), 3).iter().enumerate() {
                    ui.text_raw(cx, cy + 68.0 + k as f32 * 17.0, l, 12.0, false, ink, 0.55, Align::Center);
                }
                if let Some(secs) = secs {
                    let line = if at.is_empty() { format!("{secs} s") } else { format!("{at} · {secs} s") };
                    let line = fit(ui, &line, 11.0, false, width);
                    ui.text_raw(cx, cy + 130.0, &line, 11.0, false, ink, 0.4, Align::Center);
                }
            }
        }
    }

    // ---------------------------------------------------------------- details

    fn draw_detail(&mut self, ui: &mut Ui<'_>, card: [f32; 4], host: &mut Host) {
        let (ink, accent, dark) = (ui.ink, ui.accent, ui.dark);
        ui.fill(card, 18.0, ink, if dark { 0.05 } else { 0.035 });
        if self.plugins_for.is_some() && self.plugins_for != self.sel {
            self.plugins_for = None;
        }
        if let Some(prog) = self.plugins_for {
            return self.draw_plugins(ui, card, prog, host);
        }
        let Some(p) = self.selected() else {
            if !self.pkgs.is_empty() {
                let (cx, cy) = (card[0] + card[2] / 2.0, card[1] + card[3] * 0.4);
                ui.glyph(cx, cy, 36.0, "package", ink, 0.18);
                ui.text(cx, cy + 40.0, "Select a package", 13.0, false, ink, 0.45, Align::Center);
            }
            return;
        };
        let (name, version, attr, desc, installed, prefix, glyph, set) = (p.name().to_string(), p.version.to_string(), p.attr.to_string(), p.desc.to_string(), p.installed, p.prefix().to_string(), p.glyph(), p.set);
        let cat = p.cat;
        let fa = self.flat_app(p).cloned();
        let linked = p.linked;
        let (nix_installed, flat_installed) = (p.installed, p.flat_installed);
        if self.detail_for != self.sel {
            // a program installed only from Flathub opens on that side
            self.use_flat = linked && flat_installed && !nix_installed;
        }
        let is_flat = set == Set::Flathub || (linked && self.use_flat);
        // the Flathub side shows the app's own name, version and whether it is installed
        let (name, version, installed) = match fa.as_ref().filter(|_| linked && self.use_flat) {
            Some(a) => (a.name.clone(), a.version.clone(), flat_installed),
            None => (name, version, installed),
        };
        let meta = if is_flat { None } else { self.meta().cloned() };
        let main = meta.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| m.main_program.clone());
        let pic = {
            let p = &self.pkgs[self.sel.unwrap_or(0) as usize];
            self.icons.get(p, main.as_deref())
        };
        let x = card[0] + 20.0;
        let cw = card[2] - 40.0;

        // the code lines follow the facts, but never lower than the card's bottom: above them the card scrolls
        // (a line too long for one row of the box takes two)
        let code_h = if is_flat { 18.0 + 36.0 + 12.0 + 48.0 } else { 2.0 * 18.0 + 36.0 + 54.0 + 12.0 + 48.0 };
        let code_floor = (card[1] + card[3] - 18.0 - code_h).max(card[1] + 150.0);
        if self.detail_for != self.sel {
            self.detail_for = self.sel;
            self.detail_scroll = 0.0;
            self.shot_at = 0;
        }
        let mut ds = self.detail_scroll;
        let area = widgets::scroll_area(ui, [card[0], card[1] + 4.0, card[2], code_floor - card[1] - 14.0], self.detail_h, &mut ds).fence(ui);
        let top = area.y(0.0);
        let mut y = top + 16.0;

        // the icon, the name, the version and the badges
        paint_icon(ui, pic, glyph, x + 34.0, y + 34.0, 68.0);
        let tx = x + 84.0;
        let tw = cw - 84.0;
        let nm = fit(ui, &name, 19.0, true, tw);
        ui.text_raw(tx, y + 24.0, &nm, 19.0, true, ink, 0.95, Align::Left);
        let vline = if version.is_empty() { chebrium::i18n::tr("No version").into_owned() } else { chebrium::i18n::trf("Version {}", &[version.clone()]) };
        let vline = fit(ui, &vline, 12.0, false, tw);
        ui.text_raw(tx, y + 43.0, &vline, 12.0, false, ink, 0.55, Align::Left);
        // badges from the left: installed, the category or set, unfree, broken
        let mut bx = tx;
        let mut chips: Vec<(String, [f32; 3])> = Vec::new();
        if installed {
            chips.push((chebrium::i18n::tr("Installed").into_owned(), accent));
        }
        if is_flat && set != Set::Flathub {
            chips.push((chebrium::i18n::tr("Flathub").into_owned(), ink));
        } else if set != Set::Top {
            chips.push((chebrium::i18n::tr(set.label()).into_owned(), ink));
        } else if cat != Cat::Other {
            chips.push((chebrium::i18n::tr(cat.label()).into_owned(), ink));
        }
        if let Some(Ok(m)) = &meta {
            if !m.free {
                chips.push((chebrium::i18n::tr("Unfree").into_owned(), [0.90, 0.55, 0.15]));
            }
            if m.broken {
                chips.push((chebrium::i18n::tr("Broken").into_owned(), [0.92, 0.30, 0.27]));
            }
        }
        for (label, colour) in chips {
            let lw = ui.measure_raw(&label, 10.5, true) + 16.0;
            if bx + lw > tx + tw {
                break;
            }
            badge(ui, bx + lw, y + 60.0, &label, colour);
            bx += lw + 6.0;
        }
        y += 68.0 + 22.0;

        // one program, two sources: which one the card is about
        if linked {
            let mut side = if self.use_flat { 1 } else { 0 };
            let l0 = if nix_installed { "nixpkgs ✓" } else { "nixpkgs" };
            let l1 = if flat_installed { "Flathub ✓" } else { "Flathub" };
            if ui.segmented([x, y - 6.0, cw, 30.0], &[l0, l1], &mut side) {
                self.use_flat = side == 1;
                self.detail_scroll = 0.0;
                host.redraw = true;
            }
            y += 40.0;
        }

        // what it is
        let desc = match fa.as_ref().filter(|_| is_flat) {
            Some(a) if !a.summary.is_empty() => a.summary.clone(),
            _ => desc,
        };
        let text = if desc.is_empty() { chebrium::i18n::tr("No description").into_owned() } else { desc.clone() };
        for l in wrap(ui, &text, 13.0, false, cw, 4) {
            ui.text_raw(x, y, &l, 13.0, false, ink, 0.88, Align::Left);
            y += 18.5;
        }
        // a font: shown in itself (an installed one at once, another once it is fetched)
        if cat == Cat::Fonts && set != Set::Flathub {
            let (key, attr_s) = {
                let p = &self.pkgs[self.sel.unwrap_or(0) as usize];
                (crate::fonts::key_of(&p.pname, &p.version), p.attr.to_string())
            };
            y += 10.0;
            let dark = ui.dark;
            let prev = self.font_prev.get(&key).map(|(pics, n)| (pics[if dark { 3 } else { 2 }].clone(), n.clone()));
            match prev {
                Some((Some(card_pic), fname)) => {
                    if !fname.is_empty() {
                        let t = fit(ui, &chebrium::i18n::trf("Font: {}", &[fname]), 11.0, true, cw);
                        ui.text_raw(x + 2.0, y + 4.0, &t, 11.0, true, ink, 0.5, Align::Left);
                        y += 12.0;
                    }
                    let (pw, ph) = (card_pic.w as f32, card_pic.h as f32);
                    let k = cw / pw;
                    let r = [x, y, cw, ph * k];
                    ui.fill([r[0] - 6.0, r[1] - 4.0, r[2] + 12.0, r[3] + 8.0], 12.0, ink, 0.04);
                    ui.picture(r, &card_pic, [0.0, 0.0, pw, ph], 1.0);
                    y += r[3] + 10.0;
                }
                _ => {
                    self.want_font_size();
                    let busy = self.font_busy.contains(&key);
                    let size = self.font_sizes.get(&attr_s).cloned().flatten();
                    let label = match size {
                        Some(n) => chebrium::i18n::trf("Show the font ({})", &[human(n)]),
                        None => chebrium::i18n::tr("Show the font").into_owned(),
                    };
                    let br = [x, y, cw, 54.0];
                    let hov = !busy && ui.hit(br);
                    let wash = ui.ease(0x7d00_0002, if hov { 1.0 } else { 0.0 }, 22.0);
                    ui.fill(br, 12.0, accent, 0.10 + 0.08 * wash);
                    if busy {
                        spinner(ui, br[0] + 22.0, br[1] + 27.0, 6.0, self.t0.elapsed().as_secs_f32(), accent);
                        ui.text(br[0] + 42.0, br[1] + 25.0, "Fetching the font…", 13.0, true, ink, 0.9, Align::Left);
                        host.redraw = true;
                    } else {
                        ui.text_raw(br[0] + 16.0, br[1] + 22.0, "AaBbCc АаБбВв", 18.0, true, accent, 0.9, Align::Left);
                        ui.text_raw(br[0] + br[2] - 14.0, br[1] + 22.0, &label, 12.0, true, ink, 0.85, Align::Right);
                    }
                    let sub = match self.font_err.get(&key) {
                        Some(e) => e.clone(),
                        None => chebrium::i18n::tr("Fetched from the binary cache, not installed").into_owned(),
                    };
                    let sub = fit(ui, &sub, 11.0, false, cw - 30.0);
                    ui.text_raw(br[0] + 16.0, br[1] + 42.0, &sub, 11.0, false, if self.font_err.contains_key(&key) { [0.9, 0.3, 0.27] } else { ink }, 0.6, Align::Left);
                    if hov {
                        ui.want_cursor(Cursor::Pointer);
                        if ui.click {
                            self.fetch_font();
                            host.redraw = true;
                        }
                    }
                    y += 54.0 + 8.0;
                }
            }
        }
        // screenshots (Flathub's, also for the nixpkgs package of the same program)
        if let Some(a) = fa.as_ref().filter(|a| !a.shots.is_empty()) {
            let n = a.shots.len();
            let i = self.shot_at.min(n - 1);
            let (url, caption) = &a.shots[i];
            y += 10.0;
            if !is_flat {
                ui.text_raw(x + 2.0, y + 4.0, &chebrium::i18n::trf("Screenshots from Flathub · {}", &[a.id.clone()]), 11.0, true, ink, 0.5, Align::Left);
                y += 12.0;
            }
            let sh = (cw * 0.62).min(230.0);
            let r = [x, y, cw, sh];
            ui.fill(r, 12.0, ink, 0.06);
            match self.shots.get(url) {
                Some(pic) => {
                    let (pw, ph) = (pic.w as f32, pic.h as f32);
                    let k = (r[2] / pw).min(r[3] / ph);
                    let (dw, dh) = (pw * k, ph * k);
                    ui.picture([r[0] + (r[2] - dw) / 2.0, r[1] + (r[3] - dh) / 2.0, dw, dh], &pic, [0.0, 0.0, pw, ph], 1.0);
                }
                None if self.shots.waiting(url) => {
                    spinner(ui, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, 7.0, self.t0.elapsed().as_secs_f32(), ink);
                    host.redraw = true;
                }
                None => ui.glyph(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, 28.0, "image", ink, 0.25),
            }
            if n > 1 {
                let hov = ui.hit(r);
                let a2 = if hov { 1.0 } else { 0.0 };
                let shown = ui.ease(0x7f00_0001, a2, 18.0);
                if shown > 0.05 {
                    if round_button(ui, r[0] + 22.0, r[1] + r[3] / 2.0, "chevron-left", Round::light(30.0).glyph(16.0).alpha(shown)) {
                        self.shot_at = (i + n - 1) % n;
                    }
                    if round_button(ui, r[0] + r[2] - 22.0, r[1] + r[3] / 2.0, "chevron-right", Round::light(30.0).glyph(16.0).alpha(shown)) {
                        self.shot_at = (i + 1) % n;
                    }
                }
                // the dots: which one of how many
                let dw = n.min(12) as f32 * 10.0;
                for k in 0..n.min(12) {
                    ui.fill([r[0] + (r[2] - dw) / 2.0 + k as f32 * 10.0 + 2.0, r[1] + r[3] + 7.0, 6.0, 6.0], 3.0, if k == i { accent } else { ink }, if k == i { 1.0 } else { 0.25 });
                }
                y += 14.0;
            }
            y += sh + 6.0;
            if !caption.is_empty() {
                let c = fit(ui, caption, 11.5, false, cw);
                ui.text_raw(x + cw / 2.0, y + 10.0, &c, 11.5, false, ink, 0.55, Align::Center);
                y += 26.0;
            }
        }
        // a Flathub app's own description
        if let Some(a) = fa.as_ref().filter(|_| is_flat) {
            let mut left = 12;
            for para in &a.desc {
                if left == 0 {
                    break;
                }
                y += 4.0;
                for l in wrap(ui, para, 12.0, false, cw, left) {
                    ui.text_raw(x, y, &l, 12.0, false, ink, 0.62, Align::Left);
                    y += 16.5;
                    left = left.saturating_sub(1);
                }
            }
        }
        if let Some(long) = meta.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| m.long.clone()).filter(|l| l.trim() != desc.trim()) {
            y += 4.0;
            for l in wrap(ui, &long, 12.0, false, cw, 5) {
                ui.text_raw(x, y, &l, 12.0, false, ink, 0.58, Align::Left);
                y += 16.5;
            }
        }
        // a program with plugins: a button that shows them
        let sel_idx = self.sel.unwrap_or(0);
        if let Some(list) = self.plugin_map.get(&sel_idx) {
            let n_all = list.len();
            let n_in = list.iter().filter(|i| self.pkgs[**i as usize].installed).count();
            let label = crate::plugins::host_for(&attr).map(|h| h.label).unwrap_or("Plugins");
            y += 8.0;
            let br = [x, y, cw, 40.0];
            let hov = ui.hit(br);
            let wash = ui.ease(0x7d00_0001, if hov { 1.0 } else { 0.0 }, 22.0);
            ui.fill(br, 12.0, accent, 0.12 + 0.08 * wash);
            ui.glyph(br[0] + 20.0, br[1] + 20.0, 16.0, "boxes", accent, 1.0);
            let t = format!("{} · {}", chebrium::i18n::tr(label), n_all);
            ui.text_raw(br[0] + 40.0, br[1] + 18.0, &t, 13.0, true, ink, 0.95, Align::Left);
            let sub = if n_in > 0 { chebrium::i18n::trf("{} installed", &[n_in.to_string()]) } else { chebrium::i18n::tr("Choose which to add").into_owned() };
            ui.text_raw(br[0] + 40.0, br[1] + 33.0, &sub, 11.0, false, ink, 0.55, Align::Left);
            ui.glyph(br[0] + br[2] - 18.0, br[1] + 20.0, 14.0, "chevron-right", ink, 0.6);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    self.toggle_plugins();
                    host.redraw = true;
                }
            }
            y += 40.0 + 6.0;
        }
        y += 12.0;
        chebrium::widgets::hline(ui, [x, y - 6.0, cw, 1.0]);
        y += 12.0;

        // the facts
        let (m, wait, err) = match &meta {
            Some(Ok(m)) => (Some(m.clone()), false, None),
            Some(Err(e)) => (None, false, Some(e.clone())),
            None => (None, true, None),
        };
        let (wait, err) = if is_flat { (false, None) } else { (wait, err) };
        let dots = if wait { "…".to_string() } else { "—".to_string() };
        let short = |h: &str| h.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
        let mut facts: Vec<(&str, String, bool)> = Vec::new();
        if let Some(a) = fa.as_ref().filter(|_| is_flat) {
            let or_dash = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
            facts.push(("Flatpak ID", a.id.clone(), false));
            facts.push(("License", or_dash(&a.license), false));
            facts.push(("Developer", or_dash(&a.developer), false));
            facts.push(("Homepage", if a.homepage.is_empty() { "—".into() } else { short(&a.homepage) }, !a.homepage.is_empty()));
        } else {
            facts.push(("Attribute", attr.clone(), false));
            if !prefix.is_empty() {
                facts.push(("Set", prefix.clone(), false));
            }
            let lic = m.as_ref().map(|m| if m.license.is_empty() { "—".to_string() } else { m.license.join(", ") }).unwrap_or_else(|| dots.clone());
            facts.push(("License", lic, false));
            let home = m.as_ref().and_then(|m| m.homepage.clone());
            facts.push(("Homepage", home.clone().map(|h| short(&h)).unwrap_or_else(|| dots.clone()), home.is_some()));
            facts.push(("Program", m.as_ref().map(|m| m.main_program.clone().unwrap_or_else(|| "—".into())).unwrap_or_else(|| dots.clone()), false));
            facts.push(("Source", m.as_ref().and_then(|m| m.source_file()).unwrap_or_else(|| dots.clone()), false));
            if let Some(a) = &fa {
                facts.push(("On Flathub", a.id.clone(), false));
            }
        }
        let label_w = 78.0;
        let mut open_home = false;
        for (k, v, link) in facts {
            ui.text(x, y, k, 11.5, true, ink, 0.45, Align::Left);
            let vw = cw - label_w;
            let shown = if v.contains('/') && !link { widgets::fit_start(ui, &v, 12.0, false, vw) } else { fit(ui, &v, 12.0, false, vw) };
            let r = [x + label_w - 2.0, y - 13.0, ui.measure_raw(&shown, 12.0, false) + 4.0, 18.0];
            let hov = link && ui.hit(r);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                ui.fill([r[0] + 2.0, y + 3.0, r[2] - 4.0, 1.0], 0.0, accent, 0.8);
                open_home |= ui.click;
            }
            ui.text_raw(x + label_w, y, &shown, 12.0, false, if link { accent } else { ink }, if link || v != dots { 0.92 } else { 0.4 }, Align::Left);
            y += 22.0;
        }
        if wait && self.meta_pending() {
            spinner(ui, x + 6.0, y + 2.0, 4.5, self.t0.elapsed().as_secs_f32(), ink);
            ui.text(x + 18.0, y + 6.0, "Reading the details…", 11.5, false, ink, 0.45, Align::Left);
            host.redraw = true;
        } else if let Some(e) = err {
            let e = fit(ui, &e, 11.5, false, cw);
            ui.text_raw(x, y + 6.0, &e, 11.5, false, ink, 0.45, Align::Left);
        }
        // (room for the line about the details is kept, so nothing moves when they come)
        let off = area.offset;
        self.detail_h = y - top + 30.0;
        area.end(ui);
        self.detail_scroll = ds;
        let code_top = (y + off + 30.0).min(code_floor);
        if open_home {
            self.open_homepage();
        }

        if is_flat {
            return self.flat_actions(ui, x, cw, code_top, fa.as_ref(), installed, host);
        }
        // try it: fetched and started without installing (a font has nothing to start: its sample is above)
        let mut y = code_top;
        let font = cat == Cat::Fonts;
        let attr_now: Box<str> = self.pkgs[self.sel.unwrap_or(0) as usize].attr.clone();
        // install into the profile (or take it out again); a font stays with `fonts.packages`
        if !font {
            let ik = crate::install::key(&attr_now);
            let st = self.trials.get(ik.as_str()).cloned();
            let in_profile = self.profile.contains(&*attr_now);
            let system_wide = installed && !in_profile;
            let ir = [x, y, 128.0, 34.0];
            if matches!(st, Some(crate::trial::Trial::Fetching { .. })) {
                ui.fill(ir, 10.0, accent, 0.18);
                spinner(ui, ir[0] + 20.0, ir[1] + 17.0, 5.0, self.t0.elapsed().as_secs_f32(), accent);
                ui.text(ir[0] + 34.0, ir[1] + 21.5, "Working…", 12.5, true, ink, 0.85, Align::Left);
                host.redraw = true;
            } else if system_wide {
                ui.fill(ir, 10.0, ink, 0.06);
                ui.text(ir[0] + 64.0, ir[1] + 21.5, "Installed", 12.5, true, ink, 0.6, Align::Center);
            } else if ui.button(ir, if in_profile { "Remove" } else { "⤓  Install" }, !in_profile) {
                self.install_selected();
                host.redraw = true;
            }
            let text = match &st {
                Some(crate::trial::Trial::Fetching { since, line }) => {
                    let secs = since.elapsed().as_secs();
                    if line.is_empty() { chebrium::i18n::trf("{} s", &[secs.to_string()]) } else { format!("{line} · {secs} s") }
                }
                Some(crate::trial::Trial::Started(s)) => s.clone(),
                Some(crate::trial::Trial::Failed(e)) => e.clone(),
                None if system_wide => chebrium::i18n::tr("Part of the system").into_owned(),
                None if in_profile => chebrium::i18n::tr("In your profile").into_owned(),
                None => chebrium::i18n::tr("Into your profile, no root needed").into_owned(),
            };
            let failed = matches!(st, Some(crate::trial::Trial::Failed(_)));
            let ls = wrap(ui, &text, 11.5, false, cw - 140.0, 2);
            for (j, l) in ls.iter().enumerate() {
                let ty = ir[1] + if ls.len() > 1 { 14.0 + j as f32 * 15.0 } else { 21.5 };
                ui.text_raw(ir[0] + 140.0, ty, l, 11.5, false, if failed { [0.9, 0.3, 0.27] } else { ink }, if failed { 0.95 } else { 0.55 }, Align::Left);
            }
            y += 44.0;
        }
        let trial = self.trials.get(&attr_now).cloned();
        let fetching = matches!(trial, Some(crate::trial::Trial::Fetching { .. }));
        let br = [x, y, 128.0, 34.0];
        if font {
            // (no button)
        } else if fetching {
            ui.fill(br, 10.0, accent, 0.18);
            spinner(ui, br[0] + 20.0, br[1] + 17.0, 5.0, self.t0.elapsed().as_secs_f32(), accent);
            ui.text(br[0] + 34.0, br[1] + 21.5, "Fetching…", 12.5, true, ink, 0.85, Align::Left);
            host.redraw = true;
        } else if ui.button(br, "▶  Try it", true) {
            self.try_selected();
            host.redraw = true;
        }
        let state = match &trial {
            Some(crate::trial::Trial::Fetching { since, line }) => {
                let secs = since.elapsed().as_secs();
                if line.is_empty() { chebrium::i18n::trf("{} s", &[secs.to_string()]) } else { format!("{line} · {secs} s") }
            }
            Some(crate::trial::Trial::Started(s)) => s.clone(),
            Some(crate::trial::Trial::Failed(e)) => e.clone(),
            None => chebrium::i18n::tr("Runs it without installing").into_owned(),
        };
        let state = if font { String::new() } else { state };
        let lines2 = wrap(ui, &state, 11.5, false, cw - 140.0, 2);
        let failed = matches!(trial, Some(crate::trial::Trial::Failed(_)));
        for (j, l) in lines2.iter().enumerate() {
            let ty = br[1] + if lines2.len() > 1 { 14.0 + j as f32 * 15.0 } else { 21.5 };
            ui.text_raw(br[0] + 140.0, ty, l, 11.5, false, if failed { [0.9, 0.3, 0.27] } else { ink }, if failed { 0.95 } else { 0.55 }, Align::Left);
        }
        if !font {
            y += 48.0;
        }

        // the lines to copy
        let p = &self.pkgs[self.sel.unwrap_or(0) as usize];
        let lines = [("Try it without installing", Self::shell_line(p), "terminal"), ("Add to configuration.nix", self.config_line(p), "copy")];
        let mut copy = None;
        for (k, (label, line, _glyph)) in lines.into_iter().enumerate() {
            ui.text(x + 2.0, y + 11.0, label, 11.0, true, ink, 0.5, Align::Left);
            y += 18.0;
            // a list that does not fit breaks after its bracket, as it would be written in the file
            let rows = match line.split_once("[ ") {
                Some((head, tail)) if ui.measure_raw(&line, 12.0, false) > cw - 48.0 => vec![format!("{head}["), fit(ui, tail, 12.0, false, cw - 62.0)],
                _ => wrap(ui, &line, 12.0, false, cw - 48.0, 2),
            };
            let bh = if rows.len() > 1 { 54.0 } else { 36.0 };
            let r = [x, y, cw, bh];
            let hov = ui.hit(r);
            let wash = ui.ease(0x7b00_0000 + k as u64, if hov { 1.0 } else { 0.0 }, 22.0);
            ui.fill(r, 10.0, ink, 0.06 + 0.05 * wash);
            for (j, t) in rows.iter().enumerate() {
                // the second row is indented, the way it would be written in the file
                let ix = if j > 0 { 26.0 } else { 12.0 };
                ui.text_raw(x + ix, y + 22.5 + j as f32 * 18.0, t, 12.0, false, ink, 0.9, Align::Left);
            }
            ui.glyph(x + cw - 20.0, y + bh / 2.0, 15.0, "copy", if hov { accent } else { ink }, if hov { 1.0 } else { 0.55 });
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    copy = Some(line.clone());
                }
            }
            y += bh + 12.0;
        }
        if let Some(line) = copy {
            self.copy(line, host);
        }
    }

    /// The buttons of a Flathub app: install it, or open and remove it, how that goes, and the command for a terminal.
    #[allow(clippy::too_many_arguments)]
    fn flat_actions(&mut self, ui: &mut Ui<'_>, x: f32, cw: f32, top: f32, fa: Option<&crate::flathub::FlatApp>, installed: bool, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let Some(a) = fa else { return };
        let mut y = top;
        let key: Box<str> = format!("flathub:{}", a.id).into();
        let state = self.trials.get(&key).cloned();
        let busy = matches!(state, Some(crate::trial::Trial::Fetching { .. }));
        let mut act = None;
        let b1 = [x, y, 120.0, 34.0];
        if busy {
            ui.fill(b1, 10.0, accent, 0.18);
            spinner(ui, b1[0] + 20.0, b1[1] + 17.0, 5.0, self.t0.elapsed().as_secs_f32(), accent);
            ui.text(b1[0] + 34.0, b1[1] + 21.5, "Working…", 12.5, true, ink, 0.85, Align::Left);
            host.redraw = true;
        } else if installed {
            if ui.button(b1, "▶  Open", true) {
                act = Some(crate::flathub::Act::Run);
            }
            if ui.button([x + 128.0, y, 100.0, 34.0], "Remove", false) {
                act = Some(crate::flathub::Act::Remove);
            }
        } else if ui.button(b1, "Install", true) {
            act = Some(crate::flathub::Act::Install);
        }
        let text_x = if installed && !busy { x + 240.0 } else { x + 132.0 };
        let note = match &state {
            Some(crate::trial::Trial::Fetching { since, line }) => {
                let secs = since.elapsed().as_secs();
                if line.is_empty() { chebrium::i18n::trf("{} s", &[secs.to_string()]) } else { format!("{line} · {secs} s") }
            }
            Some(crate::trial::Trial::Started(s)) => s.clone(),
            Some(crate::trial::Trial::Failed(e)) => e.clone(),
            None if installed => String::new(),
            None => chebrium::i18n::tr("For you only, from Flathub").into_owned(),
        };
        let failed = matches!(state, Some(crate::trial::Trial::Failed(_)));
        let lines = wrap(ui, &note, 11.5, false, (x + cw - text_x).max(60.0), 2);
        for (j, l) in lines.iter().enumerate() {
            let ty = y + if lines.len() > 1 { 14.0 + j as f32 * 15.0 } else { 21.5 };
            ui.text_raw(text_x, ty, l, 11.5, false, if failed { [0.9, 0.3, 0.27] } else { ink }, if failed { 0.95 } else { 0.55 }, Align::Left);
        }
        y += 48.0;
        let line = format!("flatpak install flathub {}", a.id);
        ui.text(x + 2.0, y + 11.0, "Install from a terminal", 11.0, true, ink, 0.5, Align::Left);
        y += 18.0;
        let r = [x, y, cw, 36.0];
        let hov = ui.hit(r);
        let wash = ui.ease(0x7b10_0000, if hov { 1.0 } else { 0.0 }, 22.0);
        ui.fill(r, 10.0, ink, 0.06 + 0.05 * wash);
        let shown = fit(ui, &line, 12.0, false, cw - 48.0);
        ui.text_raw(x + 12.0, y + 22.5, &shown, 12.0, false, ink, 0.9, Align::Left);
        ui.glyph(x + cw - 20.0, y + 18.0, 15.0, "copy", if hov { accent } else { ink }, if hov { 1.0 } else { 0.55 });
        if hov {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                self.copy(line, host);
            }
        }
        if let Some(w) = act {
            self.flat_act(w);
            host.redraw = true;
        }
    }

    /// The plugins of a program in the card: each with a box to pick it (the installed ones are ticked and stay), a
    /// press on the arrow shows that plugin; under them the line that gives the program all the ticked ones.
    fn draw_plugins(&mut self, ui: &mut Ui<'_>, card: [f32; 4], prog: u32, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let Some(list) = self.plugin_map.get(&prog).cloned() else {
            self.plugins_for = None;
            return;
        };
        let attr = self.pkgs[prog as usize].attr.to_string();
        let label = crate::plugins::host_for(&attr).map(|h| h.label).unwrap_or("Plugins");
        let x = card[0] + 16.0;
        let cw = card[2] - 32.0;
        let mut y = card[1] + 16.0;
        // the header: back, the title, how many are there and installed
        if round_button(ui, x + 14.0, y + 14.0, "chevron-left", Round::ink(28.0).glyph(15.0)) {
            self.plugins_for = None;
            host.redraw = true;
            return;
        }
        let title = fit(ui, &chebrium::i18n::tr(label), 16.0, true, cw - 40.0);
        ui.text_raw(x + 38.0, y + 13.0, &title, 16.0, true, ink, 0.95, Align::Left);
        let n_in = list.iter().filter(|i| self.pkgs[**i as usize].installed).count();
        let sub = chebrium::i18n::trf("{} for {}, {} installed", &[list.len().to_string(), self.pkgs[prog as usize].name().to_string(), n_in.to_string()]);
        let sub = fit(ui, &sub, 11.5, false, cw - 40.0);
        ui.text_raw(x + 38.0, y + 29.0, &sub, 11.5, false, ink, 0.55, Align::Left);
        y += 46.0;
        // the line at the bottom (its box takes two rows when long)
        let line = self.plugins_line(prog);
        let foot_h = 18.0 + 72.0 + 12.0;
        let area_r = [card[0] + 6.0, y, card[2] - 12.0, card[1] + card[3] - foot_h - y - 4.0];
        // installed first, then by name
        let mut order = list.clone();
        order.sort_by_key(|i| (!self.pkgs[*i as usize].installed, self.pkgs[*i as usize].name().to_lowercase()));
        let row_h = 46.0;
        let mut scroll = self.plugin_scroll;
        let area = widgets::scroll_area(ui, area_r, order.len() as f32 * row_h + 6.0, &mut scroll);
        let mut toggle = None;
        let mut go = None;
        for k in area.rows(row_h, order.len()) {
            let idx = order[k];
            let p = &self.pkgs[idx as usize];
            let r = [area_r[0] + 4.0, area.y(3.0 + k as f32 * row_h), area_r[2] - 8.0 - widgets::BAR_ZONE, row_h - 4.0];
            let hov = area.hit(ui, r);
            let on = p.installed || self.picked.contains(&idx);
            widgets::list_row(ui, r, 10.0, 0x7e00_0000 + k as u64, hov, false);
            // the box
            let bx = [r[0] + 10.0, r[1] + r[3] / 2.0 - 8.0, 16.0, 16.0];
            if on {
                ui.fill(bx, 5.0, accent, if p.installed { 0.55 } else { 1.0 });
                ui.glyph(bx[0] + 8.0, bx[1] + 8.0, 11.0, "check", [1.0; 3], 1.0);
            } else {
                ui.fill(bx, 5.0, ink, 0.28);
                ui.fill([bx[0] + 1.5, bx[1] + 1.5, bx[2] - 3.0, bx[3] - 3.0], 4.0, paper(ui), 1.0);
            }
            let nx = r[0] + 36.0;
            let go_r = [r[0] + r[2] - 30.0, r[1] + 7.0, 26.0, r[3] - 14.0];
            let mut right = go_r[0] - 6.0;
            if p.installed {
                right = badge(ui, right, r[1] + 14.0, "Installed", accent) - 6.0;
            }
            let name = fit(ui, p.name(), 13.0, true, (right - nx).max(40.0));
            ui.text_raw(nx, r[1] + 18.0, &name, 13.0, true, ink, 0.95, Align::Left);
            let desc = if p.desc.is_empty() { p.version.to_string() } else { p.desc.to_string() };
            let d = fit(ui, &desc, 11.5, false, go_r[0] - nx - 6.0);
            ui.text_raw(nx, r[1] + 34.0, &d, 11.5, false, ink, 0.55, Align::Left);
            let ghov = ui.hit(go_r);
            if ghov {
                ui.fill(go_r, 8.0, ink, 0.08);
            }
            ui.glyph(go_r[0] + 13.0, go_r[1] + go_r[3] / 2.0, 13.0, "chevron-right", ink, if ghov { 0.9 } else { 0.45 });
            if hov && ui.click {
                if ghov {
                    go = Some(idx);
                } else if !p.installed {
                    toggle = Some(idx);
                }
            }
        }
        area.end(ui);
        self.plugin_scroll = scroll;
        if let Some(i) = toggle {
            match self.picked.iter().position(|p| *p == i) {
                Some(at) => {
                    self.picked.remove(at);
                }
                None => self.picked.push(i),
            }
            host.redraw = true;
        }
        // the line with all the ticked ones
        let fy = card[1] + card[3] - foot_h;
        chebrium::widgets::hline(ui, [x, fy - 4.0, cw, 1.0]);
        let what = if self.picked.is_empty() { "Your plugins in configuration.nix" } else { "configuration.nix with the ones picked" };
        ui.text(x + 2.0, fy + 13.0, what, 11.0, true, ink, 0.5, Align::Left);
        let r = [x, fy + 20.0, cw, 72.0];
        let hov = ui.hit(r) && line.is_some();
        let wash = ui.ease(0x7e10_0000, if hov { 1.0 } else { 0.0 }, 22.0);
        ui.fill(r, 10.0, ink, 0.06 + 0.05 * wash);
        match &line {
            Some(l) => {
                for (j, t) in wrap(ui, l, 11.5, false, cw - 48.0, 4).iter().enumerate() {
                    ui.text_raw(x + 12.0, r[1] + 18.0 + j as f32 * 15.0, t, 11.5, false, ink, 0.9, Align::Left);
                }
                ui.glyph(x + cw - 20.0, r[1] + r[3] / 2.0, 15.0, "copy", if hov { accent } else { ink }, if hov { 1.0 } else { 0.55 });
            }
            None => {
                ui.text(x + 12.0, r[1] + 40.0, "Tick plugins to make the line", 12.0, false, ink, 0.45, Align::Left);
            }
        }
        if hov {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                if let Some(l) = line {
                    self.copy(l, host);
                }
            }
        }
        if let Some(i) = go {
            self.go_to(i);
            host.redraw = true;
        }
    }

    // ---------------------------------------------------------------- sidebar

    fn draw_sidebar(&mut self, ui: &mut Ui<'_>, h: f32, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let paper = paper(ui);
        let panel = [8.0, 8.0, SIDE_W - 16.0, h - 16.0];
        ui.fill(panel, 18.0, paper, if ui.dark { 0.06 } else { 0.42 });
        ui.fill([panel[0] + 14.0, panel[1], panel[2] - 28.0, 1.0], 0.0, [1.0; 3], if ui.dark { 0.05 } else { 0.5 });

        // the entries in groups, each with a small header (none over the first)
        let mut entries: Vec<(View, f32)> = Vec::new();
        let mut headers: Vec<(&str, f32)> = Vec::new();
        let mut y = 12.0;
        let groups: [(&str, Vec<View>); 5] = [
            ("", vec![View::All, View::Installed]),
            ("CATEGORIES", Cat::ALL.iter().map(|c| View::Cat(*c)).collect()),
            ("COLLECTIONS", Set::LISTED.iter().map(|s| View::Set(*s)).collect()),
            ("FLATHUB", vec![View::Set(Set::Flathub)]),
            ("THIRD PARTY", vec![View::Flakes]),
        ];
        for (title, views) in groups {
            if !title.is_empty() {
                headers.push((title, y + 14.0));
                y += 24.0;
            }
            for v in views {
                entries.push((v, y));
                y += SIDE_PITCH;
            }
            y += 6.0;
        }
        let area_r = [8.0, 44.0, SIDE_W - 16.0, h - 52.0];
        let area = widgets::scroll_area(ui, area_r, y + 8.0, &mut self.side_scroll);
        let rx = 16.0;
        let rw = SIDE_W - 32.0;
        let target = entries.iter().find(|(v, _)| *v == self.view).map(|(_, y)| [rx, *y, rw, SIDE_PITCH - 2.0]);
        let (hl, ha) = glide(&mut self.side_hl, &mut self.hl_init[0], target, ui.dt(), 1e9, host);
        if ha > 0.01 {
            ui.fill([hl[0], area.y(hl[1]), hl[2], hl[3]], 10.0, ink, 0.09 * ha);
        }
        for (t, ty) in headers {
            ui.text(26.0, area.y(ty), t, 10.5, true, ink, 0.4, Align::Left);
        }
        self.side_rows.clear();
        let mut go = None;
        for (k, (v, ey)) in entries.iter().enumerate() {
            let r = [rx, area.y(*ey), rw, SIDE_PITCH - 2.0];
            self.side_rows.push((*v, r));
            let here = *v == self.view;
            let hov = area.hit(ui, r);
            let wash = ui.ease(0x7c00_0000 + k as u64, if hov && !here { 1.0 } else { 0.0 }, 22.0);
            if wash > 0.01 {
                ui.fill(r, 10.0, ink, 0.06 * wash);
            }
            let cy = r[1] + r[3] / 2.0;
            ui.glyph(r[0] + 17.0, cy, 16.0, v.glyph(), accent, 1.0);
            let count = self.counts.get(v).copied().unwrap_or(0);
            let ctext = if self.pkgs.is_empty() || *v == View::Flakes { String::new() } else { catalog::short_count(count) };
            let cwid = ui.measure_raw(&ctext, 11.0, false);
            let label = fit(ui, &chebrium::i18n::tr(v.label()), 13.5, here, r[2] - 50.0 - cwid);
            ui.text_raw(r[0] + 36.0, cy + 4.8, &label, 13.5, here, ink, 0.95, Align::Left);
            ui.text_raw(r[0] + r[2] - 10.0, cy + 4.0, &ctext, 11.0, false, ink, 0.4, Align::Right);
            if hov && ui.click {
                go = Some(*v);
            }
        }
        area.end(ui);
        if let Some(v) = go {
            self.set_view(v);
        }
    }

    // ---------------------------------------------------------------- the note

    fn draw_toast(&mut self, ui: &mut Ui<'_>, list: [f32; 4], host: &mut Host) {
        let Some((text, since)) = self.toast.clone() else { return };
        let age = since.elapsed().as_secs_f32();
        if age > TOAST_S {
            self.toast = None;
            host.redraw = true;
            return;
        }
        host.redraw = true;
        let a = (age * 8.0).min(1.0) * ((TOAST_S - age) * 4.0).min(1.0);
        let rise = (1.0 - (age * 8.0).min(1.0)) * 8.0;
        let ink = ui.ink;
        let paper = paper(ui);
        let shown = fit(ui, &chebrium::i18n::tr(&text), 12.5, true, list[2] - 60.0);
        let tw = ui.measure_raw(&shown, 12.5, true);
        let r = [list[0] + (list[2] - tw - 44.0) / 2.0, list[1] + list[3] - 52.0 + rise, tw + 44.0, 32.0];
        ui.fill([r[0], r[1] + 2.0, r[2], r[3]], 16.0, [0.0; 3], 0.10 * a);
        ui.fill(r, 16.0, ink, 0.88 * a);
        ui.glyph(r[0] + 18.0, r[1] + 16.0, 13.0, "check", paper, a);
        ui.text_raw(r[0] + 30.0, r[1] + 20.5, &shown, 12.5, true, paper, a, Align::Left);
    }
}

/// 12.3 MB.
fn human(n: u64) -> String {
    let mb = n as f64 / 1_000_000.0;
    if mb >= 1000.0 {
        format!("{:.1} GB", mb / 1000.0)
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}
