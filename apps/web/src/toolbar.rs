//! Under the tabs: back, forward, reload, the address pill, the menu button, and the bookmarks.

use crate::look::Colors;
use crate::tabs::STRIP;
use crate::{address, cmd, Web, ROW};
use chebrium::appmenu::Item;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::popmenu::PopMenu;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, fit, round_button, Round};
use chebrium::app::Host;

const TOOL: f32 = 44.0;
const MARKS: f32 = 32.0;
const WIDEST_MARK: f32 = 170.0;
/// Letters of the address, and of the bookmarks and what is beside the offered pages.
const ADDRESS: f32 = 14.0;
const SMALL: f32 = 12.5;

/// A file's address with its letters as they are written; others as they came.
pub fn readable(url: &str) -> std::borrow::Cow<'_, str> {
    if !url.starts_with("file://") || !url.contains('%') {
        return url.into();
    }
    let b = url.as_bytes();
    let digit = |i: usize| b.get(i).and_then(|&c| (c as char).to_digit(16));
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], digit(i + 1), digit(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_or(url.into(), Into::into)
}

/// The address as it is shown while it is not typed: the host, and what follows it (greyed).
pub fn shown(url: &str) -> (&str, &str) {
    let (rest, web) = match url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) {
        Some(rest) => (rest.strip_prefix("www.").unwrap_or(rest), true),
        None => (url, false),
    };
    if !web {
        return (rest, "");
    }
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    (host, if path == "/" { "" } else { path })
}

impl Web {
    /// The title row of a site's program: the way back, the name, and the window's buttons.
    pub(crate) fn site_bar(&mut self, ui: &mut Ui<'_>, size: [f32; 2], c: Colors, host: &mut Host) -> f32 {
        const BAR: f32 = 38.0;
        let w = size[0];
        c.ground(ui, [0.0, 0.0, w, BAR], c.frame, c.frame_alpha);
        let room = chrome::button_room(host);
        let t = self.tabs.current().clone();
        let back = [room[0].max(8.0) + 14.0, BAR / 2.0];
        let used = t.back && round_button(ui, back[0], back[1], "chevron-left", Round::ink(28.0).glyph(16.0));
        if used {
            self.tell(format_args!("back"));
        }
        let title = fit(ui, crate::siteapp::plain_title(&t.title), 13.0, true, w - room[0] - room[1] - 120.0);
        let ink = ui.ink;
        ui.text_raw(w / 2.0, BAR / 2.0 + 4.5, &title, 13.0, true, ink, 0.9, Align::Center);
        chrome::integrated(ui, host, size, BAR, used);
        BAR
    }

    /// The single panel: back, forward and reload, the tabs with the one in front as the address field, the menu, and
    /// the bookmarks when asked for; where the page starts, and what of the tabs was pressed.
    pub(crate) fn panel(&mut self, ui: &mut Ui<'_>, size: [f32; 2], c: Colors, host: &mut Host) -> f32 {
        let (w, ink) = (size[0], ui.ink);
        let marks = self.show_marks && self.store.bookmarks.iter().any(|b| !b.removed);
        let tall = self.tabs.panel.height;
        let bottom = tall + if marks { MARKS } else { 0.0 };
        c.ground(ui, [0.0, 0.0, w, bottom], c.bar, 1.0);
        let cy = tall / 2.0;
        let room = chrome::button_room(host);
        let t = self.tabs.current().clone();
        let mut x = room[0].max(8.0);
        let nav = x;
        let buttons = self.nav_buttons(&t);
        if !buttons.is_empty() {
            c.capsule(ui, [x - 2.0, cy - 16.0, buttons.len() as f32 * 32.0 + 2.0, 32.0], 0.85);
        }
        for (id, glyph, on) in buttons {
            if round_button(ui, x + 15.0, cy, glyph, Round::ink(30.0).glyph(16.0).enabled(on)) {
                self.command(id, host);
            }
            x += 32.0;
        }
        let dots = [w - room[1].max(8.0) - 16.0, cy];
        let after_downloads = if self.downloads.any() { dots[0] - 34.0 } else { dots[0] };
        // (the pinned buttons move by a drag: the window does not)
        let pins = self.pinned((after_downloads - x - 320.0).max(0.0));
        let on_pins = ui.hit([after_downloads - pins.len() as f32 * 34.0 - 16.0, cy - 16.0, pins.len() as f32 * 34.0, 32.0]);
        let on_button = on_pins || ui.hit([nav, cy - 15.0, x - nav, 30.0]) || ui.hit([dots[0] - 16.0, cy - 16.0, 32.0, 32.0]) || self.downloads.any() && ui.hit([dots[0] - 50.0, cy - 16.0, 32.0, 32.0]);
        c.capsule(ui, [dots[0] - 16.0, cy - 16.0, 32.0, 32.0], 0.85);
        if round_button(ui, dots[0], dots[1], "ellipsis-vertical", Round::ink(30.0).glyph(17.0)) {
            self.look_at_sound();
            let items = self.main_menu();
            self.menu = Some(PopMenu::new([w - 6.0 - 270.0, cy + 19.0], items));
        }
        let right = self.downloads_button(ui, [dots[0] - 34.0, cy], dots[0]);
        let right = self.pinned_buttons(ui, pins, right, cy, c, host);
        let (drawn, place) = self.tabs.draw_compact(ui, [x + 8.0, right - 22.0], &self.icons);
        let used = drawn.used || on_button;
        self.pressed_tab(ui, drawn, host);
        // (a tab that has only begun to grow has no room for a field yet)
        if place[2] > 60.0 {
            // its close button, before the field hears of the press
            let close = [place[0] + place[2] - 27.0, cy - 10.0, 20.0, 20.0];
            let on_close = ui.hit(close);
            if on_close && ui.click {
                ui.click = false;
                ui.end_edit();
                let id = self.tabs.current().id;
                host.quit |= self.close_tab(id);
                host.redraw = true;
            }
            ui.push_clip([place[0] - 3.0, place[1] - 3.0, place[2] + 6.0, place[3] + 6.0]);
            self.address_pill(ui, place, 24.0, c, host);
            widgets::list_row(ui, close, 10.0, 0x7eb0_c105, on_close, false);
            ui.glyph(close[0] + 10.0, cy, 12.0, "x", ink, if on_close { 0.95 } else { 0.6 });
            ui.pop_clip();
            // the offered pages are not as narrow as a tab may be
            if !self.offered.is_empty() {
                let wide = self.list[2].max(520.0).min(w - 16.0);
                self.list[0] = self.list[0].min(w - 8.0 - wide).max(8.0);
                self.list[2] = wide;
            }
        } else {
            host.redraw = true;
        }
        if marks {
            self.marks_bar(ui, [8.0, tall - 3.0, w - 16.0, 28.0], host);
        }
        chebrium::widgets::hline(ui, [0.0, bottom - 1.0, w, 1.0]);
        if t.loading {
            let accent = ui.accent;
            ui.fill([0.0, bottom - 2.0, w * t.progress.clamp(0.05, 1.0), 2.0], 0.0, accent, 1.0);
        }
        chrome::integrated(ui, host, size, tall, used || ui.hit(place));
        bottom
    }

    /// The buttons before the address: what each does, its glyph and whether it can be pressed.
    fn nav_buttons(&self, t: &crate::tabs::Tab) -> Vec<(u32, &'static str, bool)> {
        let mut out = Vec::new();
        if self.prefs.history_buttons {
            out.extend([(cmd::BACK, "arrow-left", t.back), (cmd::FORWARD, "arrow-right", t.forward)]);
        }
        if self.prefs.reload_button {
            out.push((cmd::RELOAD, if t.loading { "x" } else { "rotate-cw" }, true));
        }
        out
    }

    /// The toolbar and the bookmarks; where the page starts.
    pub(crate) fn toolbar(&mut self, ui: &mut Ui<'_>, w: f32, c: Colors, host: &mut Host) -> f32 {
        let marks = self.show_marks && self.store.bookmarks.iter().any(|b| !b.removed);
        let bottom = STRIP + TOOL + if marks { MARKS } else { 0.0 };
        c.ground(ui, [0.0, STRIP, w, bottom - STRIP], c.bar, 1.0);
        let cy = STRIP + TOOL / 2.0 - 1.0;
        let t = self.tabs.current().clone();
        let mut x = 8.0;
        let buttons = self.nav_buttons(&t);
        if !buttons.is_empty() {
            c.capsule(ui, [x - 1.0, cy - 17.0, buttons.len() as f32 * 34.0, 34.0], 0.85);
        }
        for (id, glyph, on) in buttons {
            if round_button(ui, x + 16.0, cy, glyph, Round::ink(30.0).glyph(16.0).enabled(on)) {
                self.command(id, host);
            }
            x += 34.0;
        }
        let dots = [w - 24.0, cy];
        c.capsule(ui, [dots[0] - 17.0, cy - 17.0, 34.0, 34.0], 0.85);
        let right = self.downloads_button(ui, [dots[0] - 34.0, cy], dots[0]);
        let pins = self.pinned((right - x - 320.0).max(0.0));
        let right = self.pinned_buttons(ui, pins, right, cy, c, host);
        let pill = [x + 6.0, cy - 17.0, (right - 24.0 - x - 6.0).max(80.0), 34.0];
        self.address_pill(ui, pill, 0.0, c, host);
        if round_button(ui, dots[0], dots[1], "ellipsis-vertical", Round::ink(30.0).glyph(17.0)) {
            self.look_at_sound();
            let items = self.main_menu();
            self.menu = Some(PopMenu::new([w - 6.0 - 270.0, cy + 19.0], items));
        }
        if marks {
            self.marks_bar(ui, [8.0, STRIP + TOOL - 3.0, w - 16.0, 28.0], host);
        }
        chebrium::widgets::hline(ui, [0.0, bottom - 1.0, w, 1.0]);
        if t.loading {
            let accent = ui.accent;
            ui.fill([0.0, bottom - 2.0, w * t.progress.clamp(0.05, 1.0), 2.0], 0.0, accent, 1.0);
        }
        bottom
    }

    /// `after`: room at the pill's end that something else takes (the close button, in the single panel).
    fn address_pill(&mut self, ui: &mut Ui<'_>, pill: [f32; 4], after: f32, c: Colors, host: &mut Host) {
        let ink = ui.ink;
        if std::mem::take(&mut self.want_address) {
            ui.begin_edit("address", &self.tabs.current().uri);
        }
        // an offered page taken, by a press or with Enter: the field lets go without applying what was typed
        let pressed = (self.typing && ui.click && ui.hit(self.list)).then(|| ((ui.mouse[1] - self.list[1] - 5.0) / ROW).max(0.0) as usize);
        let entered = if std::mem::take(&mut self.take_chosen) { self.chosen } else { None };
        if let Some((url, ..)) = pressed.or(entered).and_then(|i| self.offered.get(i)).cloned() {
            ui.end_edit();
            ui.click = false;
            self.offered.clear();
            self.typing = false;
            self.go(&url);
        }
        let star = [pill[0] + pill[2] - 19.0 - after, pill[1] + pill[3] / 2.0];
        let star_r = [star[0] - 14.0, star[1] - 14.0, 28.0, 28.0];
        // a page at another size says so beside the star; a press puts it back
        let percent = self.zooms.of(&self.tabs.current().uri);
        let chip = if percent == self.zooms.usual() { 0.0 } else { 54.0 };
        // the shield, for pages from the net
        let here = self.tabs.peek().filter(|t| t.own.is_none()).and_then(|t| crate::shield::site(&t.uri)).filter(|_| pill[2] > 150.0);
        let guard = if here.is_some() { 28.0 } else { 0.0 };
        let guard_at = [star[0] - 28.0, star[1]];
        self.shield.button = if here.is_some() { [guard_at[0] - 14.0, guard_at[1] - 14.0, 28.0, 28.0] } else { [0.0; 4] };
        if here.is_some() && ui.click && ui.hit(self.shield.button) {
            self.shield.open = !self.shield.open;
            self.downloads.open = false;
            ui.click = false;
        }
        // the site is told it has the whole screen while the window stays: said here, a press takes the screen back
        let lied = !self.page_full && self.tabs.peek().is_some_and(|t| t.own.is_none() && t.full);
        let told = if lied { 28.0 } else { 0.0 };
        let told_at = [star[0] - 28.0 - guard, star[1]];
        let told_r = [told_at[0] - 14.0, told_at[1] - 14.0, told, 28.0];
        let chip_r = [star_r[0] - guard - told - chip, star[1] - 12.0, (chip - 4.0).max(0.0), 24.0];
        let text = [pill[0] + 27.0, pill[1], (pill[2] - 27.0 - 36.0 - guard - told - chip - after).max(20.0), pill[3]];
        // Alt+Enter: what is typed, in a tab of its own
        if std::mem::take(&mut self.in_new_tab) {
            if let Some(a) = ui.edit_text("address").and_then(|t| address(t, self.prefs.search_url())) {
                ui.end_edit();
                self.typing = false;
                self.new_tab(&a);
            }
        }
        let mut editing = ui.edit_text("address").is_some();
        // a press elsewhere leaves the field without going anywhere
        if editing && ui.click && !ui.hit(pill) {
            ui.end_edit();
            editing = false;
        }
        // the first press selects the whole address
        if !editing && ui.click && ui.hit(pill) && !ui.hit(star_r) && !(chip > 0.0 && ui.hit(chip_r)) && !(lied && ui.hit(told_r)) {
            ui.begin_edit("address", &self.tabs.current().uri);
            ui.click = false;
            editing = true;
        }
        let over = ui.hit(pill);
        let radius = pill[3] / 2.0;
        c.capsule(ui, pill, 1.0);
        let state = if editing { "focus" } else if over { "hover" } else { "" };
        let round = ui.corner(radius);
        ui.boxed("field", state, pill, round, 1.0);
        if over && !editing {
            ui.want_cursor(Cursor::Text);
        }
        let uri = self.tabs.current().uri.clone();
        let lead = if !editing && crate::settings::Section::of(&uri).is_some() { "settings" } else if editing || uri.is_empty() { "search" } else if uri.starts_with("https://") { "lock" } else { "info" };
        ui.glyph(pill[0] + 18.0, pill[1] + radius, 14.0, lead, ink, 0.65);
        let base = pill[1] + radius + 5.0;
        ui.push_clip(text);
        if editing {
            if !self.typing {
                self.field = uri.clone();
            }
            let before = self.field.clone();
            let committed = ui.text_field_bare_sized(text, "address", &mut self.field, ADDRESS);
            if committed && self.field != before {
                if let Some(a) = address(&self.field, self.prefs.search_url()) {
                    self.go(&a);
                }
            }
        } else if uri.is_empty() || uri == "about:blank" {
            ui.text(text[0] + 9.0, base, "Search or type an address", ADDRESS, false, ink, 0.5, Align::Left);
        } else {
            let uri = readable(&uri);
            let (name, path) = shown(&uri);
            let name = fit(ui, name, ADDRESS, false, text[2] - 12.0);
            ui.text_raw(text[0] + 9.0, base, &name, ADDRESS, false, ink, 0.95, Align::Left);
            let nw = ui.measure_raw(&name, ADDRESS, false);
            if !path.is_empty() && text[2] - nw > 30.0 {
                let path = fit(ui, path, ADDRESS, false, text[2] - nw - 12.0);
                ui.text_raw(text[0] + 9.0 + nw, base, &path, ADDRESS, false, ink, 0.5, Align::Left);
            }
        }
        ui.pop_clip();
        if chip > 0.0 {
            let over = ui.hit(chip_r);
            ui.plate(chip_r, 12.0, false, over);
            ui.text_raw(chip_r[0] + chip_r[2] / 2.0, star[1] + 4.3, &format!("{percent}%"), 12.0, false, ink, 0.85, Align::Center);
            if over && ui.click {
                self.command(cmd::ZOOM_USUAL, host);
            }
        }
        if lied {
            let over = ui.hit(told_r);
            widgets::list_row(ui, told_r, 14.0, 0x7eb0_f511, over, false);
            let accent = ui.accent;
            ui.glyph(told_at[0], told_at[1], 15.0, "fullscreen", accent, 1.0);
            if over {
                // (in words, below the field)
                let said = chebrium::i18n::tr("The site thinks it is full screen. Press to leave.");
                let width = ui.measure_raw(&said, 12.0, false) + 20.0;
                // (under the icon, but no further right than the field: the icon is near the window's edge)
                let at = [(told_at[0] - width / 2.0).min(pill[0] + pill[2] - width).max(8.0).round(), pill[1] + pill[3] + 6.0, width, 26.0];
                ui.want_cursor(Cursor::Pointer);
                self.hint = Some((at, said.into_owned()));
                if ui.click {
                    self.tell(format_args!("unfullscreen"));
                    ui.click = false;
                }
            }
        }
        if let Some(here) = &here {
            let over = ui.hit(self.shield.button);
            widgets::list_row(ui, self.shield.button, 14.0, 0x7eb0_5415, over, false);
            let on = self.prefs.block_ads && !crate::shield::left_alone(&self.prefs.unblocked, here);
            let accent = ui.accent;
            ui.glyph(guard_at[0], guard_at[1], 15.0, if on { "shield-check" } else { "shield-off" }, if on { accent } else { ink }, if on { 1.0 } else { 0.55 });
        }
        let kept = self.store.bookmarked(&self.tabs.current().uri);
        let on_star = ui.hit(star_r);
        widgets::list_row(ui, star_r, 14.0, 0x7eb0_57a4, on_star, false);
        if on_star && ui.click {
            self.command(cmd::BOOKMARK, host);
        }
        let accent = ui.accent;
        ui.glyph(star[0], star[1], 15.0, "star", if kept { accent } else { ink }, if kept { 1.0 } else { 0.65 });
        if kept {
            ui.fill([star[0] - 5.0, star[1] + 10.0, 10.0, 2.0], 1.0, accent, 1.0);
        }
        self.typing = ui.edit_text("address").is_some();
        // pages offered for what is typed (not while the field still shows the page's own address)
        let typed = ui.edit_text("address").filter(|t| *t != self.tabs.current().uri).map(str::to_string);
        let offered = typed.map_or_else(Vec::new, |t| self.store.suggest(&t, crate::OFFERED));
        if offered != self.offered {
            self.offered = offered;
            self.chosen = None;
        }
        self.list = if self.offered.is_empty() { [0.0; 4] } else { [pill[0], pill[1] + pill[3] + 4.0, pill[2], self.offered.len() as f32 * ROW + 10.0] };
    }

    /// The list under the address pill (drawn after the page, to lie over it).
    pub(crate) fn offered_list(&self, ui: &mut Ui<'_>) {
        if self.offered.is_empty() {
            return;
        }
        let ink = ui.ink;
        let l = self.list;
        ui.sheet(l, 16.0);
        for (i, (url, title, kept)) in self.offered.iter().enumerate() {
            let r = [l[0] + 5.0, l[1] + 5.0 + i as f32 * ROW, l[2] - 10.0, ROW];
            let over = ui.hit(r);
            widgets::list_row(ui, r, ui.corner(12.0), 0x7eb0_0ff0 + i as u64, over, self.chosen == Some(i));
            self.icons.draw(ui, url, [r[0] + 15.0, r[1] + ROW / 2.0], 14.0, if *kept { "star" } else { "history" }, 0.55);
            let name = fit(ui, if title.is_empty() { url } else { title }, ADDRESS, false, r[2] * 0.5);
            ui.text_raw(r[0] + 32.0, r[1] + ROW / 2.0 + 4.8, &name, ADDRESS, false, ink, 0.92, Align::Left);
            let nw = ui.measure_raw(&name, ADDRESS, false);
            let url = fit(ui, url, SMALL, false, (r[2] - nw - 54.0).max(0.0));
            ui.text_raw(r[0] + 46.0 + nw, r[1] + ROW / 2.0 + 4.8, &url, SMALL, false, ink, 0.45, Align::Left);
        }
    }

    /// As many bookmarks as fit, the oldest first.
    fn marks_bar(&mut self, ui: &mut Ui<'_>, area: [f32; 4], host: &mut Host) {
        let ink = ui.ink;
        let mut x = area[0];
        let mut taken = None;
        for (i, b) in self.store.bookmarks.iter().enumerate().filter(|(_, b)| !b.removed) {
            let name = fit(ui, if b.title.is_empty() { shown(&b.url).0 } else { &b.title }, SMALL, false, WIDEST_MARK - 34.0);
            let width = ui.measure_raw(&name, SMALL, false) + 34.0;
            if x + width > area[0] + area[2] {
                break;
            }
            let r = [x, area[1] + 2.0, width, area[3] - 4.0];
            let over = ui.hit(r);
            widgets::list_row(ui, r, ui.corner(12.0), 0x7eb0_3a00 + i as u64, over, false);
            if over && ui.click {
                taken = Some(i);
            }
            let mid = r[1] + r[3] / 2.0;
            self.icons.draw(ui, &b.url, [r[0] + 13.0, mid], 14.0, "globe", 0.6);
            ui.text_raw(r[0] + 25.0, mid + 4.5, &name, SMALL, false, ink, 0.88, Align::Left);
            x += width + 2.0;
        }
        if let Some(i) = taken {
            if ui.mods.ctrl {
                let url = self.store.bookmarks[i].url.clone();
                self.new_tab(&url);
            } else {
                self.command(cmd::BOOKMARKS + i as u32, host);
            }
        }
    }

    /// What the button with three dots opens.
    pub(crate) fn main_menu(&self) -> Vec<Item> {
        let mut bookmarks = self.bookmark_menu();
        bookmarks.insert(1, Item::new(cmd::MARKS_BAR, "Show Bookmarks Bar").key("Ctrl+Shift+B").checked(self.show_marks));
        let mut items = vec![
            Item::new(cmd::NEW_TAB, "New Tab").key("Ctrl+T").icon("plus"),
            Item::new(cmd::REOPEN, "Reopen Closed Tab").key("Ctrl+Shift+T").enabled(!self.closed.is_empty()),
            Item::sep(),
            Item::parent("History", self.history_menu()),
            Item::parent("Bookmarks", bookmarks),
            self.phone_menu(),
            Item::sep(),
            Item::new(cmd::RELOAD, "Reload").key("Ctrl+R"),
            Item::new(cmd::FIND, "Find in Page…").key("Ctrl+F"),
            Item::parent("Zoom", vec![Item::new(cmd::ZOOM_IN, "Zoom In").key("Ctrl++"), Item::new(cmd::ZOOM_OUT, "Zoom Out").key("Ctrl+-"), Item::new(cmd::ZOOM_USUAL, "Actual Size").key("Ctrl+0")]),
            Item::new(cmd::FULLSCREEN, "Full Screen").key("F11"),
            Item::sep(),
            Item::new(cmd::PIP, "Picture in Picture").key("Ctrl+Shift+P").checked(self.pip.is_some()).enabled(self.site_here().is_some()),
            Item::parent("Video", Web::video_menu()),
            Item::parent("Sound of This Tab", self.sound_menu()),
            Item::parent("Watch for Changes", self.watch_menu()),
            Item::new(cmd::READ_AREA, "Read Text or QR Code…").enabled(self.site_here().is_some()),
            Item::new(cmd::CUT_OBJECT, "Cut Out an Object (Alt+click)").enabled(self.site_here().is_some()),
            Item::new(cmd::INSTALL, "Install This Site as a Program").enabled(self.site_here().is_some()),
            Item::new(cmd::UNCLUTTER, "Clear What Covers the Page").key("Ctrl+Shift+X").enabled(self.site_here().is_some()),
            Item::sep(),
            Item::new(cmd::DOWNLOADS, "Downloads").key("Ctrl+J").icon("download"),
            Item::new(cmd::SETTINGS, "Settings").key("Ctrl+,").icon("settings"),
            Item::sep(),
            Item::new(cmd::QUIT, "Quit").key("Ctrl+Q"),
        ];
        // what extensions add stands before "Install This Site"
        let at = items.iter().position(|i| i.id == cmd::INSTALL).unwrap_or(items.len());
        items.splice(at..at, self.extension_items());
        self.dress(&mut items);
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_shortened_for_show() {
        assert_eq!(shown("https://www.example.com/"), ("example.com", ""));
        assert_eq!(shown("http://a.org/b?c"), ("a.org", "/b?c"));
        assert_eq!(shown("file:///tmp/x"), ("file:///tmp/x", ""));
        assert_eq!(readable("file:///a%20%D0%B9%zz"), "file:///a й%zz");
        assert_eq!(readable("https://a.org/%20"), "https://a.org/%20");
    }
}
