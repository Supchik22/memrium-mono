//! Memrium Web (prototype): pages of WPE WebKit in a chebrium window. See `web/WEB.md`.

mod extensions;
mod capture;
mod desks;
mod phonecode;
mod dialogs;
mod downloads;
mod lookup;
mod icons;
mod language;
mod look;
mod newtab;
mod thumbs;
mod touch;
mod noted;
mod page;
mod pip;
mod settings;
mod siteapp;
mod shared;
mod shield;
mod sites;
mod sound;
mod store;
mod sync;
mod tabs;
mod pinned;
mod toolbar;
mod watch;
mod zoom;

use chebrium::input::Key;
use chebrium::app::{self, App, Config, Decorations, Host, KeyEvent, Keysym, Modifiers, PipSpec, PointerEvt, PointerKind, Waker};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::design;
use chebrium::dmabuf::Foreign;
use chebrium::draw::Align;
use chebrium::i18n::tr;
use chebrium::picture::Pic;
use chebrium::popmenu::{self, Outcome, PopMenu};
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::fit;
pub(crate) use plumule::engine;
use engine::{Engine, Said};
use store::{Saved, Session, Store};
use std::sync::Arc;

/// The address of the tab with the settings (drawn by the browser itself).
const SETTINGS_PAGE: &str = "memrium://settings";
/// Rows of pages offered under the address field, and entries of the menus.
const OFFERED: usize = 6;
const ROW: f32 = 34.0;
const LISTED: usize = 20;

mod cmd {
    pub const BACK: u32 = 1;
    pub const FORWARD: u32 = 2;
    pub const RELOAD: u32 = 3;
    pub const ADDRESS: u32 = 4;
    pub const QUIT: u32 = 5;
    pub const NEW_TAB: u32 = 6;
    pub const CLOSE_TAB: u32 = 7;
    pub const NEXT_TAB: u32 = 8;
    pub const PREVIOUS_TAB: u32 = 9;
    pub const BOOKMARK: u32 = 10;
    pub const REOPEN: u32 = 11;
    pub const CLEAR_HISTORY: u32 = 12;
    pub const MARKS_BAR: u32 = 13;
    pub const FIND: u32 = 14;
    pub const ZOOM_IN: u32 = 15;
    pub const ZOOM_OUT: u32 = 16;
    pub const ZOOM_USUAL: u32 = 17;
    pub const HARD_RELOAD: u32 = 18;
    pub const FULLSCREEN: u32 = 19;
    pub const UNCLUTTER: u32 = 50;
    pub const PIP: u32 = 51;
    pub const WATCH: u32 = 54;
    pub const READ_AREA: u32 = 55;
    pub const CUT_OBJECT: u32 = 56;
    pub const EXTENSION: u32 = 300;
    pub const WATCH_OPEN: u32 = 30_000;
    pub const WATCH_STOP: u32 = 40_000;
    pub const INSTALL: u32 = 53;
    pub const MIXER: u32 = 52;
    pub const OUTPUT: u32 = 200;
    pub const SWITCH: u32 = 60;
    pub const AGENT: u32 = 70;
    pub const PLACE: u32 = 80;
    pub const VIDEO: u32 = 100;
    pub const SEARCH: u32 = 20;
    pub const HOME: u32 = 21;
    pub const OPEN_LINK: u32 = 22;
    pub const COPY_LINK: u32 = 23;
    pub const OPEN_IMAGE: u32 = 24;
    pub const COPY_IMAGE: u32 = 25;
    pub const COPY_ADDRESS: u32 = 26;
    pub const UNDO: u32 = 27;
    pub const CUT: u32 = 28;
    pub const COPY: u32 = 29;
    pub const PASTE: u32 = 30;
    pub const SELECT_ALL: u32 = 31;
    pub const SETTINGS: u32 = 32;
    pub const DOWNLOADS: u32 = 33;
    pub const PHONE_SETTINGS: u32 = 40;
    pub const TO_NOTES: u32 = 41;
    pub const LINK_TO_NOTES: u32 = 42;
    /// "send to the phone", plus one and the phone's place when there are several
    pub const SEND_TO_PHONE: u32 = 200_000;
    /// plus the place in the list of the phones' tabs
    pub const PHONE_TABS: u32 = 201_000;
    /// plus the place in the store's list
    pub const BOOKMARKS: u32 = 1000;
    pub const VISITED: u32 = 100_000;
}

/// A file or folder of this computer as an address.
pub fn file_address(path: &std::path::Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// What cannot be taken back, asked about first.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    History,
    Bookmark { url: String, title: String },
}

/// What was typed into the address field, as an address: a page, or a search for it.
pub fn address(typed: &str, search: &str) -> Option<String> {
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    if settings::Section::of(t).is_some() || newtab::is(t) {
        return Some(t.to_string());
    }
    // a path of this computer
    if t.starts_with('/') {
        return Some(file_address(std::path::Path::new(t)));
    }
    if let (Some(rest), Some(home)) = (t.strip_prefix("~/"), std::env::var_os("HOME")) {
        return Some(file_address(&std::path::Path::new(&home).join(rest)));
    }
    if ["http://", "https://", "file://", "about:", "data:"].iter().any(|s| t.starts_with(s)) {
        return Some(t.to_string());
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or(t);
    if !t.contains(' ') && (host.starts_with("localhost") || host.contains('.') && !host.ends_with('.') && !host.starts_with('.')) {
        let scheme = if host.starts_with("localhost") || host.starts_with("127.") { "http" } else { "https" };
        return Some(format!("{scheme}://{t}"));
    }
    let mut q = String::new();
    for b in t.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => q.push(b as char),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    Some(format!("{search}{q}"))
}

enum Pasting {
    /// by a key: its code, symbol and modifiers
    Key(u32, u32, u8),
    /// from the menu
    Menu,
}

fn mods(m: &Modifiers) -> u8 {
    u8::from(m.ctrl) | u8::from(m.shift) << 1 | u8::from(m.alt) << 2 | u8::from(m.logo) << 3
}

struct Web {
    /// when the new tab page of each tab first came up (it rises into place then)
    nt_born: std::collections::HashMap<u32, std::time::Instant>,
    /// previews of pages for the new tab: kept, the one being taken, and when a loaded page is to be taken
    thumbs: thumbs::Thumbs,
    thumb_pending: Option<String>,
    thumb_due: Option<(u32, std::time::Instant)>,
    /// big icons being fetched, by the address of the page they are of; and what came
    touch_asked: std::collections::HashSet<String>,
    touch: Option<(std::sync::mpsc::Sender<(String, u32, u32, Vec<u8>)>, std::sync::mpsc::Receiver<(String, u32, u32, Vec<u8>)>)>,
    /// the picture behind a new tab, and the minute its clock showed
    wallpaper: newtab::Wallpaper,
    clock_minute: i64,
    engine: Option<Engine>,
    /// when the engine last had to be started again after it died (a few in a short while is a loop: it is given up)
    engine_restarts: Vec<std::time::Instant>,
    failed: Option<String>,
    open: String,
    tabs: tabs::Tabs,
    /// the page's place in the window, and the size and scale the engine was told
    page: [f32; 4],
    told: (u32, u32, f32),
    /// the address field has the keyboard; it should take it on the next frame
    typing: bool,
    want_address: bool,
    field: String,
    /// buttons whose press went to the page
    held: u8,
    new_title: bool,
    store: Store,
    /// pages offered under the address field (address, title, bookmarked), the one chosen with the arrows, and where the
    /// list is
    offered: Vec<(String, String, bool)>,
    chosen: Option<usize>,
    list: [f32; 4],
    /// an offered page taken with Enter
    take_chosen: bool,
    closed: Vec<String>,
    /// the menu of the button with three dots, while open
    menu: Option<PopMenu>,
    /// the button of the toolbar's own that is held
    tool_held: Option<pinned::Held>,
    show_marks: bool,
    icons: icons::Icons,
    /// text a page put on the clipboard, to be handed to the system
    copied: Option<String>,
    /// the page whose selection was asked for, to go into Notes instead of the clipboard: (name, address, since)
    clipping: Option<(String, String, std::time::Instant)>,
    /// what Notes has of the page shown
    noted: noted::Noted,
    /// a few words at the bottom for a moment
    notice: Option<(String, std::time::Instant)>,
    /// words about the thing under the pointer, drawn over the page
    hint: Option<([f32; 4], String)>,
    sound: sound::Sound,
    /// the tab whose video is out in the little window, and the one the engine was asked for and has not answered
    pip: Option<pip::Pip>,
    pip_asked: Option<u32>,
    watches: watch::Watches,
    capture: capture::Capture,
    /// what browser extensions add: commands, their card, what they have the browser do
    extensions: extensions::Extensions,
    phone_code: phonecode::PhoneCode,
    /// the desktop shown, and the tab that was in front on each
    desk: u8,
    front_of: std::collections::HashMap<u8, u32>,
    /// the downloads' progress as last told to the Dock
    told_progress: Option<f32>,
    /// this window is one site's program: no tabs row, nothing of the browser's kept
    site: bool,
    /// what other programs of the desktop say (`memrium_core::webtabs`); only the window that keeps the tabs hears
    outside: Option<std::sync::mpsc::Receiver<String>>,
    /// the tabs as last told to them
    told_tabs: Vec<memrium_core::webtabs::Tab>,
    /// the window is covered: buffers wait here, so that the engine stops drawing pages nobody sees
    covered: bool,
    held_back: Vec<u32>,
    /// a paste on the page that waits for the system's clipboard
    pasting: Option<Pasting>,
    /// the key whose release is already told
    pasted: Option<u32>,
    /// the accent the engine was told, for selected text
    accent: Option<[u8; 3]>,
    /// the theme's ground, ink and accent, as the engine was last told
    palette: Option<[u8; 9]>,
    zooms: zoom::Zooms,
    /// wheel turned with Ctrl, not yet a step of zoom
    wheel: f32,
    /// the context menu: what it is over, that it should open, and where the right button was pressed
    target: page::Target,
    menu_wanted: bool,
    right_at: [f32; 2],
    find: Option<page::Find>,
    /// the page (a video) has the whole window, or F11 gave it
    page_full: bool,
    window_full: bool,
    full_changed: bool,
    /// Alt+Enter in the address field: open what is typed in a new tab
    in_new_tab: bool,
    buffers: shared::Buffers,
    prefs: settings::Prefs,
    /// where they are kept (nowhere in tests)
    prefs_file: Option<std::path::PathBuf>,
    settings: settings::Page,
    /// how the engine was told to mark selected text
    marks_told: Option<(bool, bool)>,
    /// the header's colour as it is now, on its way to the one wanted
    tint: Option<[f32; 3]>,
    /// what scripts of the pages wait to be told
    asked: dialogs::Asked,
    downloads: downloads::Downloads,
    look: lookup::Look,
    shield: shield::Shield,
    phones: sync::Phones,
    ask: Option<Ask>,
}

impl Default for Web {
    fn default() -> Web {
        Web { nt_born: Default::default(), thumbs: Default::default(), thumb_pending: None, thumb_due: None, touch_asked: Default::default(), touch: None, wallpaper: Default::default(), clock_minute: 0, phone_code: Default::default(), desk: 0, front_of: Default::default(), capture: Default::default(), extensions: Default::default(), watches: Default::default(), told_progress: None, site: false, outside: None, told_tabs: Vec::new(), covered: false, held_back: Vec::new(), ask: None, phones: Default::default(), shield: Default::default(), asked: Default::default(), downloads: Default::default(), look: Default::default(), tint: None, prefs: Default::default(), prefs_file: None, settings: Default::default(), marks_told: None, buffers: Default::default(), engine: None, engine_restarts: Vec::new(), failed: None, open: String::new(), tabs: Default::default(), page: [0.0; 4], told: (0, 0, 0.0), typing: false, want_address: false, field: String::new(), held: 0, new_title: false, store: Default::default(), offered: Vec::new(), chosen: None, list: [0.0; 4], take_chosen: false, closed: Vec::new(), menu: None, tool_held: None, show_marks: true, icons: Default::default(), copied: None, clipping: None, noted: Default::default(), notice: None, hint: None, sound: Default::default(), pip: None, pip_asked: None, pasting: None, pasted: None, accent: None, palette: None, zooms: Default::default(), wheel: 0.0, target: Default::default(), menu_wanted: false, right_at: [0.0; 2], find: None, page_full: false, window_full: false, full_changed: false, in_new_tab: false }
    }
}

impl Web {
    fn tell(&mut self, line: std::fmt::Arguments<'_>) {
        if let Some(e) = &mut self.engine {
            e.tell(line);
        }
    }

    fn release(&mut self, buffer: u32) {
        if self.covered {
            return self.held_back.push(buffer);
        }
        self.tell(format_args!("release {buffer}"));
    }

    /// The tab's shared picture is its picture no more.
    fn drop_shared(&mut self, tab: u32) {
        if let Some((buffer, _)) = self.tabs.get(tab).and_then(|t| t.shared.take()) {
            if self.buffers.retire(buffer) {
                self.release(buffer);
            }
        }
    }

    /// Asks the engine for its buffers once the window can show them.
    fn ask_for_buffers(&mut self, host: &Host) {
        if host.dmabuf && !self.buffers.asked && !self.buffers.refused && self.engine.is_some() {
            self.buffers.asked = true;
            let formats = shared::formats(&host.dmabuf_formats);
            if !formats.is_empty() {
                self.tell(format_args!("share 1{formats}"));
            }
        }
    }

    /// Makes the current tab the one the engine draws and listens to.
    fn shown_changed(&mut self) {
        self.leave_page();
        // (the tab left behind may take more than one behind may)
        self.keep_memory();
        // (the settings are no page of the engine's: it goes on showing the one it had, unseen)
        if self.in_own_page() {
            (self.typing, self.held, self.new_title) = (false, 0, true);
            return;
        }
        let t = self.tabs.current();
        t.heavy = false;
        let (id, wake) = (t.id, std::mem::take(&mut t.asleep).then(|| t.uri.clone()));
        match wake {
            Some(url) => {
                self.tell(format_args!("open {id}"));
                self.tell(format_args!("load {url}"));
            }
            None => self.tell(format_args!("show {id}")),
        }
        self.typing = false;
        self.held = 0;
        self.new_title = true;
    }

    /// A page took the whole screen or gave it back. The window follows, unless the site is one that is only told so.
    fn page_says_full(&mut self, tab: u32, on: bool) {
        if let Some(t) = self.tabs.get(tab) {
            t.full = on;
        }
        if self.tabs.peek().is_some_and(|t| t.id == tab) {
            let window = on && !self.rules_here().tab_fullscreen;
            self.full_changed |= self.page_full != window;
            self.page_full = window;
        }
    }

    /// Before another page is shown: what was open over this one ends.
    fn leave_page(&mut self) {
        self.close_find();
        self.menu_wanted = false;
        if std::mem::take(&mut self.page_full) {
            self.tell(format_args!("unfullscreen"));
            self.full_changed = true;
        }
    }

    fn new_tab(&mut self, url: &str) {
        if let Some(section) = settings::Section::of(url) {
            return self.open_settings(section);
        }
        self.leave_page();
        let id = self.tabs.add();
        if newtab::is(url) {
            let t = self.tabs.current();
            (t.own, t.title) = (Some(tabs::Own::NewTab), "New Tab".into());
            (self.typing, self.new_title) = (false, true);
            return;
        }
        self.tell(format_args!("open {id}"));
        self.tell(format_args!("load {url}"));
        self.typing = false;
        self.new_title = true;
    }

    /// True when that was the last tab.
    fn close_tab(&mut self, id: u32) -> bool {
        if self.tabs.list.len() == 1 && !self.tabs.away.is_empty() {
            // (other desktops still have tabs: the window stays, with an empty one here)
            self.new_tab(newtab::ADDRESS);
        }
        if self.tabs.list.len() == 1 {
            return true;
        }
        // (the engine answers "no" for a page it closes)
        self.asked.forget(id);
        if self.pip.as_ref().is_some_and(|p| p.tab == id) || self.pip_asked == Some(id) {
            self.end_pip();
        }
        if let Some(t) = self.tabs.get(id).filter(|t| !t.uri.is_empty() && t.own.is_none()) {
            let url = t.uri.clone();
            self.closed.push(url);
        }
        self.drop_shared(id);
        self.tell(format_args!("close {id}"));
        self.tabs.remove(id);
        self.shown_changed();
        false
    }

    /// What is open now, as it will be brought back.
    fn session(&self) -> Session {
        let mut out = Session::default();
        for (i, t) in self.tabs.list.iter().enumerate() {
            if t.id != 0 && t.own.is_none() && !t.uri.is_empty() && t.uri != "about:blank" {
                if i <= self.tabs.at {
                    out.current = out.tabs.len();
                }
                out.tabs.push(Saved { url: t.uri.clone(), title: t.title.clone(), desk: self.prefs.tabs_per_desktop.then_some(self.desk) });
            }
        }
        out.tabs.extend(self.tabs.away.iter().filter(|t| !t.uri.is_empty() && t.own.is_none() && t.uri != "about:blank").map(|t| Saved { url: t.uri.clone(), title: t.title.clone(), desk: Some(t.desk) }));
        out
    }

    fn save(&mut self) {
        // (before the engine started there is nothing to say, and saying it would forget last time's tabs)
        if self.tabs.list.iter().any(|t| t.id != 0) {
            let now = self.session();
            self.store.keep_session(now);
        }
        self.store.flush(true);
    }

    /// The tabs of last time, and the page asked for (in a tab of its own after them).
    fn first_tabs(&mut self) {
        let last = self.store.session.clone();
        let last = if self.prefs.restore { last } else { Session::default() };
        let by_desk = self.prefs.tabs_per_desktop;
        for t in &last.tabs {
            self.tabs.restore(&t.url, &t.title);
            // another desktop's waits there
            if let Some(desk) = t.desk.filter(|d| by_desk && *d != self.desk) {
                if let Some(mut tab) = self.tabs.list.pop() {
                    tab.desk = desk;
                    self.tabs.away.push(tab);
                }
            }
        }
        match (std::mem::take(&mut self.open), last.tabs.is_empty()) {
            (url, _) if !url.is_empty() => self.new_tab(&url),
            (_, true) => self.new_tab(newtab::ADDRESS),
            (_, false) if !self.tabs.list.is_empty() => {
                self.tabs.at = last.current.min(self.tabs.list.len() - 1);
                self.shown_changed();
            }
            // (all of last time's are on other desktops)
            (_, false) => self.new_tab(newtab::ADDRESS),
        }
    }

    /// The engine died (WebKit itself may fall, for one on reload): it is started again and every page is left asleep, so
    /// that the one in front, and each other when shown, loads again from its address. Three deaths in a minute are given up.
    fn restart_engine(&mut self) {
        let now = std::time::Instant::now();
        self.engine_restarts.retain(|t| now.duration_since(*t).as_secs() < 60);
        let waker = self.asked.waker.clone();
        let Some(waker) = waker.filter(|_| self.engine_restarts.len() < 3) else {
            self.failed = Some("The engine stopped".into());
            return;
        };
        self.engine_restarts.push(now);
        // (the new engine knows nothing: the size of the page, the zoom and the marks are told again)
        (self.told, self.marks_told, self.told_progress) = ((0, 0, 0.0), None, None);
        let ids: Vec<u32> = self.tabs.all().filter(|t| t.own.is_none() && !t.uri.is_empty()).map(|t| t.id).collect();
        for id in ids {
            self.asked.forget(id);
            self.drop_shared(id);
            if let Some(t) = self.tabs.get(id) {
                (t.asleep, t.memory, t.loading, t.frame, t.full) = (true, 0, false, None, false);
            }
        }
        match Engine::start(waker) {
            Ok(e) => {
                self.engine = Some(e);
                self.failed = None;
                self.tell_shield();
                self.tell_sites();
                self.tell_language();
                self.shown_changed();
            }
            Err(why) => self.failed = Some(why),
        }
    }

    /// Lets the tab's page go: its address and name stay, and it is loaded again when shown.
    pub(crate) fn sleep_tab(&mut self, id: u32, heavy: bool) {
        let front = self.tabs.peek().is_some_and(|t| t.id == id);
        // (one that is only asked for is not taken from under one's eyes, nor one that plays in its own little window)
        if (front && !heavy) || self.pip.as_ref().is_some_and(|p| p.tab == id) {
            return;
        }
        if !self.tabs.get(id).is_some_and(|t| !t.asleep && t.own.is_none() && !t.uri.is_empty()) {
            return;
        }
        self.asked.forget(id);
        self.drop_shared(id);
        self.tell(format_args!("close {id}"));
        if let Some(t) = self.tabs.get(id) {
            (t.asleep, t.heavy, t.memory, t.loading, t.frame, t.full) = (true, heavy, 0, false, None, false);
        }
    }

    /// Puts to sleep the tabs that take more than they may.
    fn keep_memory(&mut self) {
        let limit = self.prefs.tab_memory;
        if limit == 0 {
            return;
        }
        let front = self.tabs.peek().map(|t| t.id);
        let over: Vec<u32> = self.tabs.all().filter(|t| t.memory > if Some(t.id) == front { limit.saturating_mul(2) } else { limit }).map(|t| t.id).collect();
        for id in over {
            self.sleep_tab(id, true);
        }
    }

    /// Puts to sleep the tabs that have been left alone for long, and, when the system is short of memory, the biggest
    /// one left behind. The front tab, one that sounds, one in the little window and the browser's own pages are kept.
    fn sleep_idle(&mut self) {
        let now = std::time::Instant::now();
        let front = self.tabs.peek().map(|t| t.id);
        for t in self.tabs.all_mut() {
            t.idle_since = if Some(t.id) == front { None } else { t.idle_since.or(Some(now)) };
        }
        let pip = self.pip.as_ref().map(|p| p.tab);
        let after = std::time::Duration::from_secs(u64::from(self.prefs.tab_idle) * 60);
        let can = |t: &tabs::Tab| !t.asleep && t.own.is_none() && !t.uri.is_empty() && !t.audible && Some(t.id) != front && Some(t.id) != pip;
        let mut sleepy: Vec<u32> = if self.prefs.tab_idle == 0 {
            Vec::new()
        } else {
            self.tabs.all().filter(|t| can(t) && t.idle_since.is_some_and(|s| now.duration_since(s) >= after)).map(|t| t.id).collect()
        };
        // (short of memory: the biggest of those left alone for a minute goes, one at a time, as the next look will see)
        if sleepy.is_empty() && short_of_memory() {
            let minute = std::time::Duration::from_secs(60);
            let biggest = self.tabs.all().filter(|t| can(t) && t.idle_since.is_some_and(|s| now.duration_since(s) >= minute)).max_by_key(|t| t.memory).map(|t| t.id);
            sleepy.extend(biggest);
        }
        for id in sleepy {
            self.sleep_tab(id, false);
        }
    }

    /// What another program asked for: a tab to the front, or a page.
    fn hear_outside(&mut self) -> bool {
        let lines: Vec<String> = self.outside.iter().flat_map(|r| r.try_iter()).collect();
        for line in &lines {
            match line.split_once(' ') {
                Some(("tab", id)) => {
                    if let Some(desk) = self.tabs.away.iter().find(|t| id.parse() == Ok(t.id)).map(|t| t.desk) {
                        self.go_desk(desk);
                    }
                    if let Some(i) = self.tabs.list.iter().position(|t| id.parse() == Ok(t.id)) {
                        self.tabs.at = i;
                        self.shown_changed();
                    }
                }
                None if line == "code" => self.hear_code(),
                Some(("desk", n)) => {
                    if let Ok(n) = n.parse() {
                        self.go_desk(n);
                    }
                }
                Some(("move", rest)) => {
                    if let Some((Ok(id), Ok(n))) = rest.split_once(' ').map(|(a, b)| (a.parse(), b.parse())) {
                        self.move_to_desk(id, n);
                    }
                }
                Some(("sleep", id)) => {
                    if let Ok(id) = id.parse() {
                        self.sleep_tab(id, false);
                    }
                }
                Some(("open", url)) if !url.is_empty() => self.new_tab(url),
                _ => {}
            }
        }
        !lines.is_empty()
    }

    fn tell_tabs(&mut self) {
        if self.outside.is_none() {
            return;
        }
        let front = self.tabs.peek().map(|t| t.id);
        let now: Vec<_> = self.tabs.list.iter().chain(&self.tabs.away).filter(|t| t.id != 0 && t.own.is_none()).map(|t| memrium_core::webtabs::Tab { id: t.id, title: t.title.clone(), url: t.uri.clone(), front: Some(t.id) == front, memory: t.memory, asleep: t.asleep, desk: self.prefs.tabs_per_desktop.then(|| if self.tabs.away.iter().any(|a| a.id == t.id) { t.desk } else { self.desk }) }).collect();
        if now != self.told_tabs {
            memrium_core::webtabs::publish(&now);
            self.told_tabs = now;
        }
    }

    fn go(&mut self, url: &str) {
        if let Some(section) = settings::Section::of(url) {
            return self.open_settings(section);
        }
        if newtab::is(url) {
            return self.new_tab(url);
        }
        // an address typed over a page of the browser's own: the tab becomes a page
        if self.in_own_page() {
            let t = self.tabs.current();
            (t.own, t.title) = (None, String::new());
            let id = t.id;
            self.tell(format_args!("open {id}"));
            self.new_title = true;
        }
        // going elsewhere is "no" to whatever the page was asking
        let asking = self.tabs.current().id;
        for n in self.asked.forget(asking) {
            self.tell(format_args!("answer {n} 0 "));
        }
        self.tell(format_args!("load {url}"));
        self.tabs.current().uri = url.to_string();
    }

    /// What was pressed in the tabs.
    fn pressed_tab(&mut self, ui: &mut Ui<'_>, drawn: tabs::Drawn, host: &mut Host) {
        host.redraw |= drawn.moving;
        match drawn.clicked {
            Some(tabs::Click::Show(i)) => {
                self.tabs.at = i;
                // what was being typed belongs to the tab left behind
                ui.end_edit();
                self.shown_changed();
                host.redraw = true;
            }
            Some(tabs::Click::Close(id)) => {
                ui.end_edit();
                host.quit |= self.close_tab(id);
                host.redraw = true;
            }
            Some(tabs::Click::New) => {
                ui.end_edit();
                // (spent: seen again by the address field it would take the keyboard away from it)
                ui.click = false;
                self.command(cmd::NEW_TAB, host);
            }
            None => {}
        }
    }

    /// The header's colours in this frame, `ui` set to write on them; true while the colour is still changing.
    fn header_colors(&mut self, ui: &mut Ui<'_>, usual: look::Colors) -> (look::Colors, bool) {
        let wanted = match self.prefs.header.as_str() {
            "accent" => Some(ui.accent),
            "page" => self.tabs.peek().and_then(|t| t.theme).map(|c| c.map(|v| v as f32 / 255.0)),
            own => look::parse_color(own),
        };
        if wanted.is_none() && self.tint.is_none() {
            look::follow_ground(ui, usual.bar);
            return (usual, false);
        }
        // it flows from one colour to the next, and back to the usual one
        let goal = wanted.unwrap_or(usual.bar);
        let from = self.tint.unwrap_or(usual.bar);
        let part = 1.0 - (-14.0 * ui.dt().min(1.0 / 30.0)).exp();
        let mut now = [0, 1, 2].map(|i| from[i] + (goal[i] - from[i]) * part);
        let moving = (0..3).any(|i| (goal[i] - now[i]).abs() > 0.004);
        if !moving {
            now = goal;
        }
        self.tint = (wanted.is_some() || moving).then_some(now);
        if self.tint.is_none() {
            look::follow_ground(ui, usual.bar);
            return (usual, false);
        }
        let (colors, ink) = look::tinted(now);
        (ui.ink, ui.dark) = (ink, !look::light(now));
        (colors, moving)
    }

    /// True when the engine said anything.
    /// The icon of the page in front, in one colour, over the free part of the tab row (`span`: from where the tabs and the
    /// plus end to where the window's buttons begin), as a pattern with every other row shifted by half.
    fn header_pattern(&self, ui: &mut Ui<'_>, ground: [f32; 3], span: [f32; 2]) {
        if !self.prefs.header_pattern || span[1] - span[0] < 30.0 {
            return;
        }
        let Some(mark) = self.tabs.peek().and_then(|t| self.icons.pattern(&t.uri, !look::light(ground))) else { return };
        let area = [span[0], 3.0, span[1] - span[0], tabs::STRIP - 6.0];
        ui.push_clip(area);
        let (cell, size) = (30.0, 18.0);
        let src = [0.0, 0.0, mark.pixels().1 as f32, mark.pixels().2 as f32];
        // (anchored to the window's left edge: the pattern stays where it is as the tabs come and go)
        let first = (area[0] / cell).floor() as i32 - 1;
        let last = ((area[0] + area[2]) / cell).ceil() as i32 + 1;
        for row in 0..2 {
            for column in first..=last {
                let x = column as f32 * cell + (row % 2) as f32 * cell / 2.0;
                ui.picture([x, 3.0 + row as f32 * cell / 2.0 + 2.0, size, size], &mark, src, 0.12);
            }
        }
        ui.pop_clip();
    }

    /// How far a browser page of tab `id` has come up (0 to 1) since it was first drawn: a tab that was just opened has it
    /// rise into place; a frame is asked for while it does. With "Tabs move smoothly" off it is always there.
    pub(crate) fn arrival(&mut self, id: u32, host: &mut Host) -> f32 {
        if !self.prefs.moving_tabs {
            return 1.0;
        }
        let t = self.nt_born.entry(id).or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() / 0.45;
        if t < 1.0 {
            host.redraw = true;
        }
        1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
    }

    /// A page that has loaded and been looked at for a moment is asked for, once, as the preview of its site: only while the
    /// new tab shows previews, for pages in front and not covered, and for a site not done in the last hours.
    fn ask_for_preview(&mut self, host: &Host) {
        let Some((tab, due)) = self.thumb_due else { return };
        if std::time::Instant::now() < due {
            return;
        }
        self.thumb_due = None;
        let front = self.tabs.peek().filter(|t| t.id == tab && !t.asleep && !t.loading && t.own.is_none());
        let site = front.and_then(|t| icons::site(&t.uri).map(String::from));
        let busy = self.thumb_pending.is_some() || self.capture.asked.is_some() || self.page_full || host.covered;
        if let Some(site) = site.filter(|s| !busy && self.prefs.newtab.tiles == newtab::Tiles::Preview && !self.thumbs.fresh(s)) {
            self.thumb_pending = Some(site);
            self.tell(format_args!("snap"));
        }
    }

    fn take(&mut self) -> bool {
        let Some(e) = &mut self.engine else { return false };
        let mut heard = false;
        let (mut ended, mut show, mut closed) = (false, false, Vec::new());
        // buffers to give back to the engine, once it is not borrowed
        let mut free = Vec::new();
        let mut clips = Vec::new();
        let mut weighed = false;
        let mut snapped = None;
        let (mut picks, mut checks) = (Vec::new(), Vec::new());
        let (mut fulls, mut pips, mut sounds, mut page_texts, mut marked) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        while let Ok(s) = e.said.try_recv() {
            heard = true;
            match s {
                Said::Frame { tab, slot, w, h } => {
                    // (taken even for a tab since closed: the engine waits for it)
                    let data = e.take_frame(slot, w, h);
                    if let (Some(data), Some(t)) = (data, self.tabs.get(tab)) {
                        t.frame = Some(Arc::new(Pic::from_bgra(w, h, data, true, false)));
                        if let Some((old, _)) = t.shared.take() {
                            free.extend(self.buffers.retire(old).then_some(old));
                        }
                    }
                }
                Said::NewBuffer { .. } => {}
                Said::Buffer(n, buffer) => self.buffers.add(n, buffer),
                Said::Gone(n) => self.buffers.gone(n),
                Said::Dmabuf { tab, buffer } => match self.tabs.get(tab) {
                    Some(t) if !self.buffers.refused => {
                        t.frame = None;
                        if let Some((old, _)) = t.shared.replace((buffer, self.buffers.picture())).filter(|o| o.0 != buffer) {
                            free.extend(self.buffers.retire(old).then_some(old));
                        }
                    }
                    _ => free.push(buffer),
                },
                Said::Title(id, v) => {
                    if let Some(t) = self.tabs.get(id) {
                        // (an empty title comes first, while the page of before is still named)
                        self.store.titled(&t.uri, &v);
                        t.title = v;
                        self.new_title = true;
                    }
                }
                Said::Uri(id, v) => {
                    if let Some(t) = self.tabs.get(id) {
                        if !v.is_empty() && v != t.visited {
                            self.store.visit(&v);
                            t.visited = v.clone();
                        }
                        t.uri = v;
                    }
                }
                Said::Progress(id, v) => self.tabs.get(id).into_iter().for_each(|t| t.progress = v),
                Said::Loading(id, v) => {
                    self.tabs.get(id).into_iter().for_each(|t| t.loading = v);
                    // (a page that has loaded is looked at again in a moment, for its preview)
                    if !v && self.prefs.newtab.tiles == newtab::Tiles::Preview {
                        self.thumb_due = Some((id, std::time::Instant::now() + std::time::Duration::from_millis(2500)));
                        if let Some(w) = self.asked.waker.clone() {
                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_millis(2600));
                                w.wake();
                            });
                        }
                    }
                }
                Said::History { tab, back, forward } => self.tabs.get(tab).into_iter().for_each(|t| (t.back, t.forward) = (back, forward)),
                Said::Pointer(id, v) => self.tabs.get(id).into_iter().for_each(|t| t.over = v.clone()),
                Said::Status(id, v) => self.tabs.get(id).into_iter().for_each(|t| t.status = v.clone()),
                Said::Opened(id, behind) => {
                    self.tabs.insert(id, behind);
                    show |= !behind;
                }
                Said::Closed(id) => closed.push(id),
                Said::Icon { tab, w, h, data } => {
                    if let Some(t) = self.tabs.get(tab) {
                        self.icons.put(&t.uri, w, h, data);
                    }
                }
                Said::TouchIcon(tab, url) => {
                    let page = self.tabs.get(tab).map(|t| t.uri.clone()).unwrap_or_default();
                    let host = icons::site(&page).map(String::from);
                    // (once for a site in a run, and not for one that has its big icon already)
                    if let Some(host) = host.filter(|h| !self.icons.is_big(&page) && self.touch_asked.insert(h.clone())) {
                        let tx = self.touch.get_or_insert_with(std::sync::mpsc::channel).0.clone();
                        let wake = self.asked.waker.clone();
                        std::thread::spawn(move || {
                            if let Some((w, h, data)) = touch::find(&url).and_then(|u| touch::fetch(&u)) {
                                let _ = tx.send((format!("https://{host}/"), w, h, data));
                                if let Some(wake) = wake {
                                    wake.wake();
                                }
                            }
                        });
                    }
                }
                Said::Copy(text) => match self.clipping.take().filter(|c| c.2.elapsed().as_secs() < 3) {
                    Some((title, url, _)) => clips.push((title, url, text)),
                    None => self.copied = Some(text),
                },
                Said::Theme(id, v) => self.tabs.get(id).into_iter().for_each(|t| t.theme = v),
                Said::Link(_, v) => self.target.link = v,
                Said::Image(_, v) => self.target.image = v,
                Said::Menu { tab, editable, selection } => {
                    if self.tabs.peek().is_some_and(|t| t.id == tab) {
                        (self.target.editable, self.target.selection) = (editable, selection);
                        self.menu_wanted = true;
                    }
                }
                Said::Found(tab, n) => {
                    if self.tabs.peek().is_some_and(|t| t.id == tab) {
                        self.find.iter_mut().for_each(|f| f.count = Some(n));
                    }
                }
                Said::Fullscreen(tab, on) => fulls.push((tab, on)),
                Said::PageText(_, text) => page_texts.push(text),
                Said::Marked(_, n) => marked.push(n),
                Said::PipFrame { tab, w, h } => {
                    let data = e.take_pip_frame(w, h);
                    if let (Some(data), Some(p)) = (data, self.pip.as_mut().filter(|p| p.tab == tab)) {
                        p.pic = Some(Arc::new(Pic::from_bgra(w, h, data, true, false)));
                    }
                }
                Said::PipPlays(tab, playing, video) => pips.push((tab, Some((playing, video)))),
                Said::PipEnd(tab) => pips.push((tab, None)),
                Said::Audio(tab, on) => sounds.push((tab, on)),
                Said::Snapped(w, h) => snapped = Some((e.snapshot(), w, h)),
                Said::Picked(tab, picked) => picks.push((tab, picked)),
                Said::Checked(n, text) => checks.push((n, text)),
                Said::Memory(tab, mb) => {
                    if let Some(t) = self.tabs.get(tab) {
                        t.memory = mb;
                        weighed = true;
                    }
                }
                Said::DialogDefault(n, text) => self.asked.starts_with(n, text),
                Said::Dialog { tab, number, kind, text } => self.asked.put(tab, number, &kind, text),
                Said::Choose { tab, multiple, types } => self.asked.files(tab, multiple, types),
                Said::Download(n, path) => self.downloads.begun(n, path.into()),
                Said::Downloading(n, part, bytes) => self.downloads.advanced(n, part, bytes),
                Said::Downloaded(n) => self.downloads.ended(n, None),
                Said::DownloadFailed(n, why) => self.downloads.ended(n, Some(why)),
                Said::Rules(list, why) => self.shield.taken(&list, why.as_deref()),
                Said::Ended => ended = true,
            }
        }
        for n in free {
            self.release(n);
        }
        for (tab, picked) in picks {
            self.watch_picked(tab, &picked);
        }
        for (n, text) in checks {
            self.watch_read(n, &text);
        }
        for text in page_texts {
            self.extension_page_text(text);
        }
        for n in marked {
            self.extension_marked(n);
        }
        if let Some((data, w, h)) = snapped {
            if let Some(host) = self.thumb_pending.take() {
                // (the picture asked for the new tab's preview, not for a capture)
                if let Some(data) = data {
                    self.thumbs.put(&host, &data, w, h);
                }
            } else {
                self.snapped(data, w, h);
            }
        }
        if weighed {
            self.keep_memory();
        }
        for (tab, on) in fulls {
            self.page_says_full(tab, on);
        }
        for (tab, on) in sounds {
            self.tab_sounds(tab, on);
        }
        for (tab, plays) in pips {
            match plays {
                Some((playing, video)) => self.pip_plays(tab, playing, video),
                None => self.pip_over(tab),
            }
        }
        for (title, url, text) in clips {
            self.clip(&title, &url, &text);
        }
        self.asked.open_chooser();
        if show {
            self.shown_changed();
        }
        for id in closed {
            // (a page that closes itself does not close the browser)
            if self.tabs.get(id).is_some() && self.close_tab(id) {
                self.tell(format_args!("load about:blank"));
            }
        }
        if ended {
            self.engine = None;
            self.restart_engine();
        }
        heard
    }

    fn command(&mut self, id: u32, host: &mut Host) {
        // what is about the page in front is not about the settings (the engine still holds another)
        use cmd::*;
        if self.in_own_page() && matches!(id, BACK | FORWARD | RELOAD | HARD_RELOAD | UNCLUTTER | PIP | INSTALL | VIDEO..=199 | FIND | ZOOM_IN | ZOOM_OUT | ZOOM_USUAL | UNDO | CUT | COPY | PASTE | SELECT_ALL | BOOKMARK) {
            return;
        }
        if self.phone_command(id, host) {
            return;
        }
        match id {
            cmd::NEW_TAB => {
                self.new_tab(newtab::ADDRESS);
                self.want_address = true;
            }
            cmd::CLOSE_TAB => {
                let id = self.tabs.current().id;
                host.quit |= self.close_tab(id);
            }
            cmd::NEXT_TAB | cmd::PREVIOUS_TAB => {
                self.tabs.step(id == cmd::NEXT_TAB);
                self.shown_changed();
            }
            cmd::BACK => self.tell(format_args!("back")),
            cmd::FORWARD => self.tell(format_args!("forward")),
            cmd::RELOAD => {
                let what = if self.tabs.current().loading { "stop" } else { "reload" };
                self.tell(format_args!("{what}"));
            }
            cmd::ADDRESS => self.want_address = true,
            cmd::QUIT => host.quit = true,
            cmd::HARD_RELOAD => self.tell(format_args!("hardreload")),
            cmd::SEARCH => {
                self.tabs.current().uri.clear();
                self.want_address = true;
            }
            cmd::HOME => self.go(&self.prefs.home()),
            cmd::SETTINGS => self.open_settings(None),
            cmd::DOWNLOADS => self.downloads.open = !self.downloads.open,
            cmd::FIND => {
                let find = self.find.get_or_insert_with(Default::default);
                find.focus = true;
            }
            cmd::ZOOM_IN | cmd::ZOOM_OUT | cmd::ZOOM_USUAL => {
                let url = self.tabs.current().uri.clone();
                self.zooms.change(&url, (id != cmd::ZOOM_USUAL).then_some(id == cmd::ZOOM_IN));
            }
            cmd::FULLSCREEN => {
                self.window_full = !self.window_full;
                self.full_changed = true;
            }
            cmd::PIP => self.toggle_pip(),
            cmd::INSTALL => {
                if let Some(t) = self.tabs.peek() {
                    match siteapp::install(&t.uri, &t.title) {
                        Ok(name) => memrium_core::fsops::spawn_own("notify-send", &["--app-name=Memrium Web".into(), name, chebrium::i18n::tr("Added to your programs").into_owned()], &std::env::var("WAYLAND_DISPLAY").unwrap_or_default()),
                        Err(e) => eprintln!("memrium-web: not installed: {e}"),
                    }
                }
            }
            id if self.sound_command(id) => {}
            id if self.watch_command(id) => {}
            cmd::READ_AREA => self.aim(capture::Kind::Text),
            cmd::CUT_OBJECT => self.aim(capture::Kind::Object),
            id if (cmd::EXTENSION..cmd::EXTENSION + 100).contains(&id) => self.extension_command((id - cmd::EXTENSION) as usize),
            id if self.site_command(id) => {}
            cmd::OPEN_LINK | cmd::OPEN_IMAGE => {
                let url = if id == cmd::OPEN_LINK { self.target.link.clone() } else { self.target.image.clone() };
                self.new_tab(&url);
            }
            cmd::COPY_LINK => self.copied = Some(self.target.link.clone()),
            cmd::TO_NOTES => self.to_notes(),
            cmd::LINK_TO_NOTES => {
                let link = self.target.link.clone();
                self.clip("", &link, "");
            }
            cmd::COPY_IMAGE => self.copied = Some(self.target.image.clone()),
            cmd::COPY_ADDRESS => self.copied = Some(self.tabs.current().uri.clone()),
            cmd::UNDO => self.tell(format_args!("edit Undo")),
            cmd::CUT => self.tell(format_args!("edit Cut")),
            cmd::COPY => self.tell(format_args!("edit Copy")),
            cmd::SELECT_ALL => self.tell(format_args!("edit SelectAll")),
            cmd::PASTE => {
                self.pasting = Some(Pasting::Menu);
                host.paste = true;
            }
            cmd::BOOKMARK => {
                let t = self.tabs.current();
                let (url, title) = (t.uri.clone(), t.title.clone());
                self.store.toggle_bookmark(&url, &title);
            }
            cmd::REOPEN => {
                if let Some(url) = self.closed.pop() {
                    self.new_tab(&url);
                }
            }
            cmd::CLEAR_HISTORY => self.ask = Some(Ask::History),
            cmd::MARKS_BAR => {
                *self.prefs.marks_bar_mut() = !self.show_marks;
                self.apply_prefs();
            }
            id if id >= cmd::VISITED => {
                if let Some(url) = self.store.history.get((id - cmd::VISITED) as usize).map(|v| v.url.clone()) {
                    self.go(&url);
                }
            }
            id if id >= cmd::BOOKMARKS => {
                if let Some(url) = self.store.bookmarks.get((id - cmd::BOOKMARKS) as usize).map(|b| b.url.clone()) {
                    self.go(&url);
                }
            }
            _ => {}
        }
        host.redraw = true;
    }

    /// The question was answered with yes.
    fn agreed(&mut self, ask: Ask) {
        match ask {
            Ask::History => {
                self.store.clear_history();
                self.phones.cleared();
                self.zooms.clear();
                // (the icons would tell where one has been)
                let marked = self.store.bookmarks.iter().filter(|b| !b.removed).map(|b| b.url.as_str());
                self.icons.forget_all_but(marked.chain(self.tabs.all().map(|t| t.uri.as_str())));
                self.thumbs.clear();
            }
            Ask::Bookmark { url, title } => {
                if self.store.bookmarked(&url) {
                    self.store.toggle_bookmark(&url, &title);
                }
            }
        }
    }

    fn draw_ask(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let Some(ask) = self.ask.clone() else { return };
        let (title, message, action) = match &ask {
            Ask::History => ("Clear the history?", "The pages visited, the sizes of sites and their icons are forgotten.".to_string(), "Clear"),
            Ask::Bookmark { url, title } => ("Remove this bookmark?", named(title, url), "Remove"),
        };
        if let Some(yes) = design::confirm(ui, [0.0, 0.0, size[0], size[1]], title, &message, action) {
            self.ask = None;
            if yes {
                self.agreed(ask);
            }
            host.redraw = true;
        }
    }

    fn hand_over(&mut self, host: &mut Host) {
        if std::mem::take(&mut self.full_changed) {
            host.fullscreen = Some(self.page_full || self.window_full);
            host.redraw = true;
        }
        // the page shown is at the size its site was left at
        let want = self.tabs.peek().map(|t| (t.id, self.zooms.of(&t.uri), t.zoom));
        if let Some((id, want, told)) = want {
            if id != 0 && !self.tabs.current().asleep && self.tabs.current().own.is_none() && want != if told == 0 { zoom::USUAL } else { told } {
                self.tabs.current().zoom = want;
                self.tell(format_args!("zoom {}", want as f32 / 100.0));
            }
        }
        if let Some(text) = self.copied.take() {
            host.copy = Some(text);
        }
    }

    fn inside(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        // the browser's own pages stand where the engine's would
        if self.in_own_page() || self.out_in_pip() {
            return None;
        }
        let [x, y, w, h] = self.page;
        (p[0] >= x && p[1] >= y && p[0] < x + w && p[1] < y + h).then_some([p[0] - x, p[1] - y])
    }
}

/// The symbol of a key as the page is told it: the editing shortcuts go by the key's place, so that they work on a
/// Ukrainian layout too.
fn page_symbol(event: &KeyEvent, m: &Modifiers) -> u32 {
    let letter = match event.raw_code {
        30 => b'a',
        44 => b'z',
        45 => b'x',
        46 => b'c',
        47 => b'v',
        _ => 0,
    };
    if m.ctrl && !m.alt && letter != 0 {
        u32::from(if m.shift { letter.to_ascii_uppercase() } else { letter })
    } else {
        event.keysym.raw()
    }
}

/// A title for a menu entry: the address when there is none, and not too long.
fn named(title: &str, url: &str) -> String {
    let t = if title.is_empty() { url } else { title };
    if t.chars().count() <= 60 {
        t.to_string()
    } else {
        t.chars().take(59).chain(['…']).collect()
    }
}

impl Web {
    fn bookmark_menu(&self) -> Vec<Item> {
        let t = self.tabs.peek();
        let on = t.is_some_and(|t| self.store.bookmarked(&t.uri));
        let mut out = vec![Item::new(cmd::BOOKMARK, "Bookmark This Page").key("Ctrl+D").checked(on).enabled(t.is_some_and(|t| !t.uri.is_empty()))];
        let kept: Vec<Item> = self.store.bookmarks.iter().enumerate().rev().filter(|(_, b)| !b.removed).take(LISTED).map(|(i, b)| Item::new(cmd::BOOKMARKS + i as u32, named(&b.title, &b.url))).collect();
        if !kept.is_empty() {
            out.push(Item::sep());
            out.extend(kept);
        }
        out
    }

    fn history_menu(&self) -> Vec<Item> {
        let t = self.tabs.peek();
        let mut out = vec![Item::new(cmd::BACK, "Back").key("Alt+Left").enabled(t.is_some_and(|t| t.back)).icon("arrow-left"), Item::new(cmd::FORWARD, "Forward").key("Alt+Right").enabled(t.is_some_and(|t| t.forward)).icon("arrow-right")];
        let recent = self.store.recent(LISTED);
        if !recent.is_empty() {
            out.push(Item::sep());
            out.extend(recent.into_iter().map(|i| Item::new(cmd::VISITED + i as u32, named(&self.store.history[i].title, &self.store.history[i].url))));
            out.push(Item::sep());
            out.push(Item::new(cmd::CLEAR_HISTORY, "Clear History"));
        }
        out
    }
}

impl App for Web {
    fn start(&mut self, waker: Waker) {
        self.speak();
        self.desk = memrium_core::webtabs::desk();
        self.capture.waker = Some(waker.clone());
        self.look.start(waker.clone());
        self.extensions.waker = Some(waker.clone());
        self.extensions.load();
        // (nothing else may wake the program when a watched page's time comes)
        let minute = waker.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(61));
            minute.wake();
        });
        // (only the main profile answers to other programs asking for tabs: they ask one place)
        if self.store.keeps_session() && crate::engine::profile_name().is_none() {
            let (say, heard) = std::sync::mpsc::channel();
            let wake = waker.clone();
            match memrium_core::webtabs::listen(move |line| {
                let _ = say.send(line);
                wake.wake();
            }) {
                Ok(()) => self.outside = Some(heard),
                Err(e) => eprintln!("memrium-web: other programs cannot ask for tabs: {e}"),
            }
        }
        self.asked.waker = Some(waker.clone());
        self.shield.waker = Some(waker.clone());
        self.shield.sync(self.prefs.block_ads, &self.prefs.unblocked);
        match Engine::start(waker.clone()) {
            Ok(e) => {
                self.engine = Some(e);
                // (before the first page is asked for)
                self.tell_shield();
                self.tell_sites();
                self.tell_language();
                self.first_tabs();
                if self.prefs.block_ads {
                    self.shield.refresh(false);
                }
            }
            Err(why) => self.failed = Some(why),
        }
        self.start_sync(waker);
    }

    /// Files dropped on the window open in tabs of their own; a dropped address too.
    fn dropped(&mut self, files: Vec<std::path::PathBuf>, text: String, host: &mut Host) {
        if self.engine.is_none() {
            return;
        }
        for f in &files {
            self.new_tab(&file_address(f));
        }
        if files.is_empty() {
            if let Some(url) = address(&text, self.prefs.search_url()) {
                self.new_tab(&url);
            }
        }
        host.redraw = true;
    }

    fn foreign_released(&mut self, id: u64) {
        if let Some(n) = self.buffers.back(id) {
            self.release(n);
        }
    }

    fn foreign_failed(&mut self, _: u64) {
        eprintln!("memrium_web: the compositor takes none of the engine's buffers; pictures are copied instead");
        self.buffers.refused = true;
        for t in self.tabs.list.iter_mut().chain(&mut self.tabs.away) {
            t.shared = None;
        }
        self.tell(format_args!("share 0"));
    }

    fn background(&self, look: &chebrium::theme::Appearance) -> ([f32; 3], f32) {
        let (color, alpha) = look.background();
        // with a header of glass the window itself is only a faint veil: the header paints its own tint
        (color, if self.prefs.glass { alpha.min(0.12) } else { alpha })
    }

    fn pip(&mut self) -> Option<PipSpec> {
        self.pip.as_ref().map(|p| PipSpec::new("Picture in Picture", p.size))
    }

    fn draw_pip(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        self.draw_pip_window(ui, size, host);
    }

    fn pip_closed(&mut self) {
        self.end_pip();
    }

    fn tick(&mut self, host: &mut Host) {
        self.covered = host.covered;
        if !self.covered {
            for n in std::mem::take(&mut self.held_back) {
                self.release(n);
            }
        }
        self.ask_for_buffers(host);
        host.redraw |= self.take();
        host.redraw |= self.wallpaper.poll();
        self.ask_for_preview(host);
        if let Some((_, rx)) = &self.touch {
            for (url, w, h, data) in rx.try_iter() {
                self.icons.put_big(&url, w, h, data);
                host.redraw = true;
            }
        }
        // (the clock of a new tab moves at the minute: the program is woken for it every minute)
        if self.prefs.newtab.clock && self.tabs.peek().is_some_and(|t| t.own == Some(tabs::Own::NewTab)) {
            host.redraw |= self.clock_stale();
        }
        host.redraw |= self.hear_outside();
        self.sleep_idle();
        self.take_capture(host);
        host.redraw |= self.shield.take();
        host.redraw |= self.take_phone();
        self.shield.sync(self.prefs.block_ads, &self.prefs.unblocked);
        self.tell_shield();
        if let Some(line) = self.asked.chosen() {
            self.tell(format_args!("{line}"));
        }
        self.hand_over(host);
        self.tell_sound();
        self.gather_desks();
        self.tell_tabs();
        self.run_watches();
        // (to a hundredth: every advance would be many signals a second)
        let progress = self.downloads.progress().map(|p| (p * 100.0).round() / 100.0);
        if progress != self.told_progress {
            self.told_progress = progress;
            memrium_core::launcher_entry::tell("memrium-web", progress, 0);
        }
        self.save();
        if std::mem::take(&mut self.new_title) {
            let title = &self.tabs.current().title;
            // (a site's program says the page's own title: the number in it is the Dock's badge)
            host.title = Some(if title.is_empty() { "Memrium Web".into() } else if self.site { title.clone() } else { format!("{title} — Memrium Web") });
            host.redraw = true;
        }
    }

    fn raw_key(&mut self, event: &KeyEvent, m: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        // a question takes the keyboard until it is answered
        if self.ask.is_some() {
            if event.keysym == Keysym::Escape {
                self.ask = None;
            }
            host.redraw = true;
            return true;
        }
        // an open menu has the keyboard
        if let Some(menu) = &mut self.menu {
            let key = match event.keysym {
                Keysym::Up => Some(Key::Up),
                Keysym::Down => Some(Key::Down),
                Keysym::Left => Some(Key::Left),
                Keysym::Right => Some(Key::Right),
                Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
                Keysym::Escape => Some(Key::Esc),
                _ => None,
            };
            if let Some(k) = key {
                menu.key(k);
            }
            host.redraw = true;
            return true;
        }
        // by the key's place, whatever the layout
        let ctrl = m.ctrl && !m.alt;
        let chosen = match (ctrl, m.alt, event.raw_code, event.keysym) {
            (true, _, 38, _) => Some(cmd::ADDRESS),
            (true, _, 51, _) => Some(cmd::SETTINGS),
            (true, _, 44, _) => Some(cmd::DOWNLOADS),
            (true, _, 19, _) if m.shift => Some(cmd::HARD_RELOAD),
            (true, _, _, Keysym::F5) => Some(cmd::HARD_RELOAD),
            (true, _, 19, _) | (_, _, _, Keysym::F5) => Some(cmd::RELOAD),
            (true, _, 16, _) => Some(cmd::QUIT),
            (true, _, 17, _) => Some(cmd::CLOSE_TAB),
            (true, _, 20, _) => Some(if m.shift { cmd::REOPEN } else { cmd::NEW_TAB }),
            (true, _, 40, _) => Some(cmd::BOOKMARK),
            (true, _, 31, _) if m.shift => Some(cmd::TO_NOTES),
            (true, _, 45, _) if m.shift => Some(cmd::UNCLUTTER),
            (true, _, 25, _) if m.shift => Some(cmd::PIP),
            (true, _, 33, _) => Some(cmd::FIND),
            (true, _, 13 | 78, _) => Some(cmd::ZOOM_IN),
            (true, _, 12 | 74, _) => Some(cmd::ZOOM_OUT),
            (true, _, 11 | 82, _) => Some(cmd::ZOOM_USUAL),
            (true, _, 37 | 18, _) => Some(cmd::SEARCH),
            (_, _, _, Keysym::F11) => Some(cmd::FULLSCREEN),
            (_, _, _, Keysym::F6) | (false, true, 32, _) => Some(cmd::ADDRESS),
            (false, true, _, Keysym::Home) => Some(cmd::HOME),
            (true, _, 56, _) if m.shift => Some(cmd::MARKS_BAR),
            (true, _, _, Keysym::Tab | Keysym::ISO_Left_Tab) => Some(if m.shift { cmd::PREVIOUS_TAB } else { cmd::NEXT_TAB }),
            (true, _, _, Keysym::Page_Down) => Some(cmd::NEXT_TAB),
            (true, _, _, Keysym::Page_Up) => Some(cmd::PREVIOUS_TAB),
            (false, true, _, Keysym::Left) => Some(cmd::BACK),
            (false, true, _, Keysym::Right) => Some(cmd::FORWARD),
            _ => None,
        };
        let chosen = chosen.or_else(|| {
            let enter = matches!(event.keysym, Keysym::Return | Keysym::KP_Enter);
            let n = self.extensions.commands.iter().position(|c| c.key.as_deref().is_some_and(|k| extensions::key_is(k, m.ctrl, m.shift, m.alt, event.raw_code, enter)))?;
            Some(cmd::EXTENSION + n as u32)
        });
        if let Some(c) = chosen {
            self.command(c, host);
            return true;
        }
        // a script's question has the keyboard of its page: Enter says yes, Esc no
        if let Some(prompt) = self.asked_here().filter(|_| !self.typing && !self.want_address) {
            match event.keysym {
                Keysym::Return | Keysym::KP_Enter => self.asked.key = Some(true),
                Keysym::Escape => self.asked.key = Some(false),
                _ => return !prompt,
            }
            host.redraw = true;
            return true;
        }
        if event.keysym == Keysym::space && !self.look.is_open() && self.downloads.open && !self.typing {
            if let Some(p) = self.downloads.hot.clone() {
                self.look.show(memrium_quicklook::Source::path(p));
                host.redraw = true;
                return true;
            }
        }
        if self.look.is_open() && event.keysym == Keysym::Escape {
            self.look.src = None;
            host.redraw = true;
            return true;
        }
        if (self.downloads.open || self.shield.open) && event.keysym == Keysym::Escape {
            (self.downloads.open, self.shield.open) = (false, false);
            host.redraw = true;
            return true;
        }
        // on the browser's own pages the keys are the widgets'
        if self.in_own_page() && !self.typing && !ctrl {
            return false;
        }
        // the find bar: Enter and F3 / Ctrl+G go through the matches, Esc closes it
        if self.find.is_some() {
            let next = matches!(event.keysym, Keysym::F3) || ctrl && event.raw_code == 34;
            let entered = matches!(event.keysym, Keysym::Return | Keysym::KP_Enter) && self.find.as_ref().is_some_and(|f| f.typing);
            if next || entered {
                self.tell(format_args!("{}", if m.shift { "findprev" } else { "findnext" }));
                return true;
            }
            if event.keysym == Keysym::Escape {
                self.close_find();
                host.redraw = true;
                return true;
            }
        }
        // an extension's card: Enter sends what was typed, Esc puts it away
        if self.extensions.typing() {
            match event.keysym {
                Keysym::Return | Keysym::KP_Enter => {
                    self.extension_submit();
                    host.redraw = true;
                    return true;
                }
                Keysym::Escape => {
                    self.extension_close();
                    host.redraw = true;
                    return true;
                }
                _ => {}
            }
        }
        if self.typing && m.alt && matches!(event.keysym, Keysym::Return | Keysym::KP_Enter) {
            self.in_new_tab = true;
            host.redraw = true;
            return true;
        }
        if event.keysym == Keysym::Escape && !self.typing {
            if self.page_full || self.tabs.peek().is_some_and(|t| t.full) {
                self.tell(format_args!("unfullscreen"));
            } else if self.tabs.current().loading {
                self.tell(format_args!("stop"));
            }
        }
        // Ctrl+1…8 by place, Ctrl+9 the last
        if ctrl && (2..=10).contains(&event.raw_code) {
            let n = event.raw_code as usize - 2;
            let n = if n == 8 { self.tabs.list.len() - 1 } else { n };
            if n < self.tabs.list.len() {
                self.tabs.at = n;
                self.shown_changed();
                host.redraw = true;
            }
            return true;
        }
        if self.typing && !self.offered.is_empty() {
            let n = self.offered.len();
            match event.keysym {
                Keysym::Down => self.chosen = Some(self.chosen.map_or(0, |i| (i + 1) % n)),
                Keysym::Up => self.chosen = Some(self.chosen.map_or(n - 1, |i| (i + n - 1) % n)),
                Keysym::Return | Keysym::KP_Enter if self.chosen.is_some() => self.take_chosen = true,
                _ => {
                    self.chosen = None;
                    return false;
                }
            }
            host.redraw = true;
            return true;
        }
        if self.typing || self.in_own_page() || self.want_address || self.find.as_ref().is_some_and(|f| f.typing || f.focus) || self.extensions.typing() {
            return false;
        }
        // the engine has a clipboard of its own: before a paste it is given what the system's holds
        let (code, sym) = (event.raw_code + 8, page_symbol(event, m));
        if (ctrl && event.raw_code == 47) || (m.shift && event.keysym == Keysym::Insert) {
            self.pasting = Some(Pasting::Key(code, sym, mods(m)));
            self.pasted = Some(code);
            host.paste = true;
            return true;
        }
        self.pasting = None;
        self.tell(format_args!("key 1 {code} {sym} {}", mods(m)));
        true
    }

    fn clipboard(&mut self, text: String, _host: &mut Host) {
        let Some(pasting) = self.pasting.take() else { return };
        self.tell(format_args!("clip {}", engine::escape(&text)));
        match pasting {
            Pasting::Key(code, sym, m) => {
                self.tell(format_args!("key 1 {code} {sym} {m}"));
                self.tell(format_args!("key 0 {code} {sym} {m}"));
            }
            Pasting::Menu => self.tell(format_args!("edit Paste")),
        }
    }

    fn raw_key_release(&mut self, event: &KeyEvent, m: &Modifiers) {
        if self.ask.is_some() {
        } else if self.pasted == Some(event.raw_code + 8) {
            self.pasted = None;
        } else if !self.typing && !self.in_own_page() && !self.find.as_ref().is_some_and(|f| f.typing) && !self.extensions.typing() {
            self.tell(format_args!("key 0 {} {} {}", event.raw_code + 8, page_symbol(event, m), mods(m)));
        }
    }

    fn raw_pointer(&mut self, ev: &PointerEvt, m: &Modifiers, host: &mut Host) -> bool {
        // (nothing reaches the page while a question is open)
        if self.ask.is_some() && !matches!(ev.kind, PointerKind::Release { .. }) {
            return false;
        }
        let ctrl = m.ctrl;
        let alt = m.alt;
        let m = mods(m);
        let at = self.inside(ev.pos);
        // a drag that began on the page stays the page's
        let p = at.unwrap_or([ev.pos[0] - self.page[0], ev.pos[1] - self.page[1]]);
        let button = |b: u32| match b {
            0x110 => 1u8,
            0x112 => 2,
            0x111 => 3,
            0x113 => 8,
            0x114 => 9,
            _ => 0,
        };
        // an open menu keeps the pointer from the page (a release still ends what was held there)
        if (self.menu.is_some() || self.look.is_open() || at.is_some() && (self.asked_here().is_some() || self.downloads.over(ev.pos) || self.shield.over(ev.pos) || self.noted.over(ev.pos) || self.phone_code.over(ev.pos))) && !matches!(ev.kind, PointerKind::Release { .. }) {
            return false;
        }
        if let Some(r) = self.find.as_ref().map(|f| f.rect) {
            if !matches!(ev.kind, PointerKind::Release { .. }) && ev.pos[0] >= r[0] && ev.pos[0] < r[0] + r[2] && ev.pos[1] >= r[1] && ev.pos[1] < r[1] + r[3] {
                return false;
            }
        }
        if let Some(r) = self.extensions.panel.as_ref().map(|p| p.rect) {
            if !matches!(ev.kind, PointerKind::Release { .. }) && ev.pos[0] >= r[0] && ev.pos[0] < r[0] + r[2] && ev.pos[1] >= r[1] && ev.pos[1] < r[1] + r[3] {
                return false;
            }
        }
        // taking something out of the picture: the page hears nothing of it
        let left = matches!(ev.kind, PointerKind::Press { button: 0x110, .. });
        if left && alt && at.is_some() && self.capture.aim.is_none() {
            self.aim(capture::Kind::Object);
        }
        if self.capture.aim.is_some() && (at.is_some() || matches!(ev.kind, PointerKind::Release { .. })) {
            let released = matches!(ev.kind, PointerKind::Release { button: 0x110 });
            self.aim_pointer(ev.pos, left, released, host.scale);
            host.redraw = true;
            return true;
        }
        if let PointerKind::Press { button: 0x111, .. } = ev.kind {
            self.right_at = ev.pos;
        }
        // Ctrl and the wheel: zoom
        if let PointerKind::Axis { dy, discrete_y, .. } = ev.kind {
            if ctrl && at.is_some() {
                self.wheel += if discrete_y != 0 { discrete_y as f32 * 30.0 } else { dy };
                if self.wheel.abs() >= 30.0 {
                    let out = self.wheel > 0.0;
                    self.wheel = 0.0;
                    self.command(if out { cmd::ZOOM_OUT } else { cmd::ZOOM_IN }, host);
                }
                return true;
            }
        }
        // the middle button closes the tab under it
        if let PointerKind::Press { button: 0x112, .. } = ev.kind {
            if let Some(id) = self.tabs.at_point(ev.pos) {
                host.quit |= self.close_tab(id);
                host.redraw = true;
                return true;
            }
        }
        // what is over the offered pages is not the page's
        let l = self.list;
        if self.typing && ev.pos[0] >= l[0] && ev.pos[0] < l[0] + l[2] && ev.pos[1] >= l[1] && ev.pos[1] < l[1] + l[3] {
            return false;
        }
        match ev.kind {
            PointerKind::Motion | PointerKind::Enter if at.is_some() || self.held != 0 => self.tell(format_args!("move {} {} {m}", p[0], p[1])),
            PointerKind::Press { button: b, .. } if at.is_some() && button(b) != 0 => {
                // the side buttons are history
                match button(b) {
                    8 => self.command(cmd::BACK, host),
                    9 => self.command(cmd::FORWARD, host),
                    n => {
                        self.held |= 1 << n;
                        self.typing = false;
                        self.tell(format_args!("button 1 {} {} {n} {m}", p[0], p[1]));
                    }
                }
                // (the widgets hear of the press too, so that the address field lets go of the keyboard)
                return false;
            }
            PointerKind::Release { button: b } if self.held & 1u8.checked_shl(button(b) as u32).unwrap_or(0) != 0 => {
                self.held &= !(1 << button(b));
                self.tell(format_args!("button 0 {} {} {} {m}", p[0], p[1], button(b)));
                return false;
            }
            PointerKind::Axis { dx, dy, discrete_x, discrete_y } if at.is_some() => {
                // WebKit scrolls down for negative amounts
                let wheel = discrete_x != 0 || discrete_y != 0;
                let (dx, dy) = if wheel { (-discrete_x as f32, -discrete_y as f32) } else { (-dx, -dy) };
                self.tell(format_args!("scroll {} {} {dx} {dy} {} {m}", p[0], p[1], u8::from(!wheel)));
                return true;
            }
            _ => {}
        }
        false
    }

    fn menus(&self) -> Vec<Menu> {
        vec![
            Menu::new("Tabs", vec![Item::new(cmd::NEW_TAB, "New Tab").key("Ctrl+T").icon("plus"), Item::new(cmd::CLOSE_TAB, "Close Tab").key("Ctrl+W").icon("x"), Item::new(cmd::REOPEN, "Reopen Closed Tab").key("Ctrl+Shift+T").enabled(!self.closed.is_empty()), Item::sep(), Item::new(cmd::NEXT_TAB, "Next Tab").key("Ctrl+Tab").enabled(self.tabs.list.len() > 1), Item::new(cmd::PREVIOUS_TAB, "Previous Tab").key("Ctrl+Shift+Tab").enabled(self.tabs.list.len() > 1)]),
            Menu::new("Page", vec![Item::new(cmd::ADDRESS, "Open Address").key("Ctrl+L").icon("search"), Item::new(cmd::RELOAD, "Reload").key("Ctrl+R").icon("refresh-cw"), Item::sep(), Item::new(cmd::TO_NOTES, "Save to Myelin").key("Ctrl+Shift+S").icon("sticky-note"), Item::new(cmd::DOWNLOADS, "Downloads").key("Ctrl+J").icon("download"), Item::new(cmd::SETTINGS, "Browser Settings…").key("Ctrl+,").icon("settings"), Item::new(cmd::QUIT, "Quit").key("Ctrl+Q")]),
            Menu::new("Bookmarks", self.bookmark_menu()),
            Menu::new("History", self.history_menu()),
        ]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        self.command(id, host);
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        // (the accent of the page in front: the colour its page asked for, else the colour of its icon; the frame's own ui)
        if self.prefs.page_accent {
            let page = self.tabs.peek().filter(|t| t.own.is_none()).and_then(|t| {
                t.theme.and_then(|c| look::accent_of(c.map(|v| v as f32 / 255.0))).or_else(|| self.icons.colour(&t.uri).and_then(look::accent_of))
            });
            if let Some(a) = page {
                ui.accent = a;
            }
        }
        self.take();
        self.hand_over(host);
        self.open_wanted_menu();
        chrome::resize_borders(ui, host, size);
        // (a question asked in this very frame waits for the next one: its click is not an answer)
        let deaf = self.ask.is_some().then(|| ui.hold_input());
        let held = self.menu.is_some().then(|| popmenu::shield(ui));
        let [w, h] = size;
        let ink = ui.ink;
        let c = look::colors(ui);
        let mut top = 0.0;

        // in full screen there is only the page
        let full = self.page_full || self.window_full;
        // with the page on a surface of its own, the window paints no background: its upper part is painted here
        let shared = self.tabs.peek().and_then(|t| t.shared).filter(|_| host.dmabuf && self.failed.is_none());
        let above = self.page[1];
        if shared.is_some() && above > 0.0 {
            let (bg, alpha) = self.background(&host.appearance);
            ui.fill([0.0, 0.0, w, above], 0.0, bg, alpha);
        }
        // the header may have a colour of its own; what is written on it goes by that colour
        let usual = c;
        let (ink_before, dark_before) = (ui.ink, ui.dark);
        let (mut c, moving) = self.header_colors(ui, usual);
        host.redraw |= moving;
        c.glass = self.prefs.glass.then(|| self.prefs.glass_clear.min(90) as f32 / 100.0);
        self.tabs.glass = self.prefs.glass;
        if !full && self.prefs.compact() {
            top = self.panel(ui, size, c, host);
        } else if !full && self.site {
            top = self.site_bar(ui, size, c, host);
        } else if !full {
        // the tabs, in the top row, clear of the window's buttons on whichever side they are
        c.ground(ui, [0.0, 0.0, w, tabs::STRIP], c.frame, c.frame_alpha);
        let room = chrome::button_room(host);
        let drawn = self.tabs.draw(ui, [room[0].max(12.0), w - room[1].max(8.0)], host.scale, c, &self.icons);
        self.header_pattern(ui, c.frame, [self.tabs.row_end() + 40.0, w - room[1].max(8.0) - 6.0]);
        let used = drawn.used;
        self.pressed_tab(ui, drawn, host);
        top = self.toolbar(ui, w, c, host);
        chrome::integrated(ui, host, size, tabs::STRIP, used);
        }
        (ui.ink, ui.dark) = (ink_before, dark_before);
        let c = usual;
        let t = self.tabs.current().clone();

        let accent = ui.accent.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        if self.accent != Some(accent) && self.engine.is_some() {
            self.accent = Some(accent);
            self.tell(format_args!("accent {} {} {}", accent[0], accent[1], accent[2]));
        }
        // (the theme's own, not the header's tint)
        let mut palette = [0u8; 9];
        for (to, v) in palette.iter_mut().zip([usual.bar, ui.ink, ui.accent].iter().flatten()) {
            *to = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        if self.palette != Some(palette) && self.engine.is_some() {
            self.palette = Some(palette);
            let p = palette;
            self.tell(format_args!("palette {} {} {} {} {} {} {} {} {}", p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8]));
        }

        // the page
        self.page = [0.0, top, w, (h - top).max(1.0)];
        host.redraw |= (shared.is_some() && above != top) || shared.is_some() != self.tabs.peek().is_some_and(|t| t.shared.is_some());
        let want = (w.round() as u32, self.page[3].round() as u32, host.scale);
        if want != self.told && self.engine.is_some() {
            self.told = want;
            self.tell(format_args!("size {} {} {}", want.0, want.1, want.2));
        }
        let marks = (self.prefs.round_selection, self.prefs.moving_selection);
        if self.marks_told != Some(marks) && self.engine.is_some() {
            self.marks_told = Some(marks);
            self.tell(format_args!("marks {} {}", u8::from(marks.0), u8::from(marks.1)));
        }
        // the list of downloads lies over the page: what is under it hears nothing
        let under = (self.downloads.over(ui.mouse) || self.shield.over(ui.mouse) || self.look.is_open()).then(|| popmenu::shield(ui));
        let foreign = t.shared.filter(|_| host.dmabuf && self.failed.is_none()).and_then(|(n, serial)| Some((self.buffers.show(n)?, serial)));
        let covered = foreign.is_some();
        if let Some((buffer, serial)) = foreign {
            // where a picture made for a smaller size ends, white until the next
            let (pw, ph) = ((buffer.width as f32 / host.scale).round(), (buffer.height as f32 / host.scale).round());
            if pw < w {
                ui.fill([pw, top, w - pw, self.page[3]], 0.0, [1.0; 3], 1.0);
            }
            if ph < self.page[3] {
                ui.fill([0.0, top + ph, pw.min(w), self.page[3] - ph], 0.0, [1.0; 3], 1.0);
            }
            host.foreign = Some(Foreign { buffer, serial, dest: self.page, scale: host.scale });
        }
        match (&t.frame, &self.failed) {
            _ if covered => {}
            _ if t.heavy => {
                ui.fill(self.page, 0.0, c.bar, 1.0);
                let said = tr("This tab was put to sleep: it took too much memory. Press to load it again.");
                ui.text_raw(w / 2.0, top + (h - top) / 2.0, &said, 14.0, false, ink, 0.75, Align::Center);
                if ui.click && ui.hit(self.page) {
                    ui.click = false;
                    self.shown_changed();
                    host.redraw = true;
                }
            }
            _ if t.own == Some(tabs::Own::Settings) => {
                // a page opened from the menu rises into place out of the colour of the window
                let come = self.arrival(t.id, host);
                let page = self.page;
                ui.fill(page, 0.0, c.bar, 1.0);
                ui.push_clip(page);
                self.settings_page(ui, [page[0], page[1] + (1.0 - come) * 22.0, page[2], page[3]], c, host);
                ui.fill(page, 0.0, c.bar, (1.0 - come).powi(2));
                ui.pop_clip();
            }
            _ if t.own == Some(tabs::Own::NewTab) => self.new_tab_page(ui, self.page, c, host),
            (_, Some(why)) => {
                ui.fill(self.page, 0.0, c.bar, 1.0);
                for (i, line) in [why.as_str(), "Memrium Web is a prototype; see web/WEB.md"].iter().enumerate() {
                    let line = fit(ui, line, 13.0, i == 0, w - 40.0);
                    ui.text_raw(w / 2.0, h * 0.45 + i as f32 * 22.0, &line, 13.0, i == 0, ink, 0.8, Align::Center);
                }
            }
            (_, None) if self.out_in_pip() => {
                ui.fill(self.page, 0.0, c.bar, 1.0);
                ui.text(w / 2.0, h * 0.45, "Playing in picture-in-picture", 14.0, false, ink, 0.7, Align::Center);
            }
            (Some(f), None) => {
                // at its own size: a frame made for the size before is not stretched
                let (pw, ph) = (f.w as f32 / host.scale, f.h as f32 / host.scale);
                ui.fill(self.page, 0.0, [1.0; 3], 1.0);
                ui.push_clip(self.page);
                ui.picture([0.0, top, pw, ph], f, [0.0, 0.0, f.w as f32, f.h as f32], 1.0);
                ui.pop_clip();
            }
            (None, None) => {
                ui.fill(self.page, 0.0, c.bar, 1.0);
                ui.text(w / 2.0, h * 0.45, "Starting…", 13.0, false, ink, 0.5, Align::Center);
            }
        }
        if !t.status.is_empty() {
            let t = fit(ui, &t.status, 12.5, false, w * 0.6);
            let tw = ui.measure_raw(&t, 12.5, false) + 20.0;
            ui.sheet([0.0, h - 23.0, tw, 23.0], 7.0);
            ui.text_raw(10.0, h - 7.0, &t, 12.5, false, ink, 0.8, Align::Left);
        }
        self.offered_list(ui);
        if self.menu.is_none() && self.inside(ui.mouse).is_some() && !ui.hit(self.list) && !self.find.as_ref().is_some_and(|f| ui.hit(f.rect)) && !self.extensions.panel.as_ref().is_some_and(|p| ui.hit(p.rect)) {
            host.cursor = Some(match t.over.as_str() {
                "link" => Cursor::Pointer,
                "text" => Cursor::Text,
                _ => Cursor::Default,
            });
        }
        self.find_bar(ui, w, top);
        self.noted_card(ui, size, host);
        self.code_card(ui, size, host);
        self.extension_panel(ui, size, host);
        self.draw_aim(ui);
        self.draw_notice(ui, size, host);
        if let Some((at, said)) = self.hint.take() {
            ui.sheet(at, 9.0);
            ui.text_raw(at[0] + 10.0, at[1] + 17.0, &said, 12.0, false, ui.ink, 0.92, Align::Left);
        }
        if let Some(held) = under {
            held.restore(ui);
        }
        self.downloads_list(ui, w, top, host);
        self.look_card(ui, size, host);
        self.shield_panel(ui, w, top, host);
        self.script_question(ui, w, top, host);
        if let (Some(held), Some(menu)) = (held, &mut self.menu) {
            // (a page on a surface of its own cannot be blurred from here: glass over it would be see-through and unreadable)
            menu.solid = covered;
            // (in the header's colours, when asked for: the ground the bar has, written on as the header is)
            menu.tint = self.tint.filter(|_| self.prefs.menu_follows).map(look::menu_ground);
            let out = menu.draw(ui, held, size);
            host.redraw = true;
            let marked = menu.marked.take();
            if out != Outcome::Open {
                self.menu = None;
            }
            if let Some(item) = marked {
                if self.pin(&item) {
                    self.menu = None;
                }
            }
            if let Outcome::Chosen(id) = out {
                self.command(id, host);
            }
        }
        // (a menu opened this frame is drawn on the next)
        host.redraw |= self.menu.is_some();
        // a question, over everything
        if let Some(deaf) = deaf {
            ui.release_input(deaf);
            self.draw_ask(ui, size, host);
        } else {
            host.redraw |= self.ask.is_some();
        }
    }
}

/// The window's name for the Dock and the compositor: a site's own, or the browser's, which has the profile's in it (so
/// that the windows of two profiles are not taken for one program, nor grouped as tabs).
fn window_id(site: Option<&str>, profile: Option<&str>) -> String {
    match (site, profile) {
        (Some(id), _) => id.to_string(),
        (None, Some(p)) => format!("memrium-web.{p}"),
        (None, None) => "memrium-web".to_string(),
    }
}

fn main() {
    let prefs_file = settings::Prefs::path();
    let prefs = settings::Prefs::load(&prefs_file);
    // (a name that is a file here is that file, as in other browsers)
    let mut args = std::env::args().skip(1).peekable();
    // `--profile NAME`: the window of a profile of its own (own logins, history, bookmarks and tabs)
    let profile = args.next_if(|a| a == "--profile").and_then(|_| args.next());
    engine::use_profile(profile.as_deref());
    let site = args.next_if(|a| a == "--site").is_some();
    // (a name that is a file here is that file, as in other browsers)
    let open = args.next().and_then(|a| std::fs::canonicalize(&a).ok().map(|p| file_address(&p)).or_else(|| address(&a, prefs.search_url()))).unwrap_or_default();
    let id = siteapp::app_id(&open).filter(|_| site);
    // a site's program keeps no tabs and no history: the browser's files stay the browser's
    let store = if id.is_some() { Store::default() } else { Store::open(&engine::data_dir()) };
    let icons = icons::Icons::open(&engine::data_dir());
    let thumbs = thumbs::Thumbs::open(&engine::data_dir());
    // (only the window that keeps the tabs watches: one notification for a change)
    let watches = if store.keeps_session() { watch::Watches::open(&engine::data_dir()) } else { Default::default() };
    let zooms = zoom::Zooms::open(&engine::data_dir());
    let mut web = Web { thumbs, watches, site: id.is_some(), open, store, icons, zooms, prefs, ..Default::default() };
    web.shield.dir = Some(engine::data_dir().join("filters"));
    web.phones = sync::Phones::open(&engine::data_dir());
    web.apply_prefs();
    // (kept from now on: only what is changed by hand is written)
    web.prefs_file = Some(prefs_file);
    app::run(Config::new("Memrium Web", &window_id(id.as_deref(), engine::profile_name())).size(1180, 780).min_size(520, 360).decorations(Decorations::Client), web);
}

/// The system has little memory left: under a tenth of it is available (or under 1 GB).
fn short_of_memory() -> bool {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim().trim_end_matches("kB").trim().parse::<u64>().ok());
    match (kb("MemTotal:"), kb("MemAvailable:")) {
        (Some(total), Some(free)) => free < total / 10 || free < 1024 * 1024,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_left_alone_goes_to_sleep_unless_it_is_in_front_or_sounds() {
        let mut web = Web::default();
        web.prefs.tab_idle = 30;
        let ids: Vec<u32> = (0..4).map(|i| {
            let id = web.tabs.add();
            web.tabs.current().uri = format!("https://example.com/{i}");
            id
        }).collect();
        let front = web.tabs.peek().map(|t| t.id).unwrap();
        // (all but the front one were left an hour ago; one of them plays music)
        let hour_ago = std::time::Instant::now() - std::time::Duration::from_secs(3600);
        let music = *ids.iter().find(|&&id| id != front).unwrap();
        for t in web.tabs.all_mut() {
            t.idle_since = Some(hour_ago);
            t.audible = t.id == music;
        }
        web.sleep_idle();
        for &id in &ids {
            let asleep = web.tabs.get(id).unwrap().asleep;
            assert_eq!(asleep, id != front && id != music, "tab {id}");
        }
        // the front tab is not counted as left alone, and never asked to wait
        assert_eq!(web.tabs.get(front).unwrap().idle_since, None);
        // never: nothing sleeps
        let mut web = Web::default();
        web.prefs.tab_idle = 0;
        web.tabs.add();
        web.tabs.current().uri = "https://example.com/".into();
        web.tabs.add();
        web.tabs.all_mut().for_each(|t| t.idle_since = Some(hour_ago));
        web.sleep_idle();
        assert!(web.tabs.all().all(|t| !t.asleep));
    }

    #[test]
    fn typed_things_become_addresses() {
        let address = |t| super::address(t, "https://duckduckgo.com/?q=");
        assert_eq!(address(" example.com/a ").unwrap(), "https://example.com/a");
        assert_eq!(address("localhost:8000").unwrap(), "http://localhost:8000");
        assert_eq!(address("about:blank").unwrap(), "about:blank");
        assert_eq!(address("how to nix").unwrap(), "https://duckduckgo.com/?q=how%20to%20nix");
        assert_eq!(address("nix").unwrap(), "https://duckduckgo.com/?q=nix");
        assert_eq!(address("memrium://settings/privacy").unwrap(), "memrium://settings/privacy");
        assert!(address("memrium://nothing").unwrap().starts_with("https://duckduckgo.com/?q="));
        assert_eq!(address("memrium://new-tab").unwrap(), "memrium://new-tab");
        assert_eq!(address("/tmp/мій файл#1.txt").unwrap(), "file:///tmp/%D0%BC%D1%96%D0%B9%20%D1%84%D0%B0%D0%B9%D0%BB%231.txt");
        assert_eq!(address("  "), None);
    }
}

/// The window itself, drawn without an engine: its own pages and panels, for looking at (WEB_SHOTS) and pressing.
#[cfg(test)]
mod window_tests {
    use super::*;
    use chebrium::canvas::Canvas;
    use chebrium::soft::{Gfx, SoftDraw};
    use chebrium::stylesheet::Sheet;
    use chebrium::style::Style;
    use chebrium::ui::State;

    const W: usize = 1100;
    const H: usize = 720;

    struct Rig {
        app: Web,
        state: State,
        gfx: Gfx,
        host: Host,
        dark: bool,
        sheet: &'static Sheet,
        buf: Vec<u8>,
    }

    impl Rig {
        fn new(dark: bool, sheet: &'static Sheet) -> Rig {
            let mut app = Web::default();
            for (url, title) in [("https://lviv.travel/", "Weekend in Lviv"), ("https://nixos.org/manual", "NixOS Manual"), ("https://example.com/", "Example")] {
                app.store.visit(url);
                app.store.titled(url, title);
                app.store.toggle_bookmark(url, title);
            }
            let id = app.tabs.add();
            let t = app.tabs.current();
            (t.uri, t.title) = ("https://lviv.travel/".into(), "Weekend in Lviv".into());
            assert_eq!(t.id, id);
            Rig { app, state: State::default(), gfx: Gfx::new(), host: Host::default(), dark, sheet, buf: Vec::new() }
        }

        fn frame(&mut self) {
            let back = if self.dark { [34u8, 30, 28, 255] } else { [235u8, 225, 215, 255] };
            let mut buf = back.repeat(W * H);
            let mut canvas = Canvas::new(&mut buf, W, H);
            let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx);
            let dt = self.state.begin_frame();
            let style = Style::new(self.dark, [0.23, 0.55, 1.0]).with_controls(self.sheet.apply(Default::default()));
            let mut ui = Ui::new(&mut painter, &mut self.state, style, dt);
            self.app.draw(&mut ui, [W as f32, H as f32], &mut self.host);
            let seen = ui.edit_seen;
            self.state.end_frame(seen);
            self.buf = buf;
        }

        fn settle(&mut self) {
            for _ in 0..12 {
                std::thread::sleep(std::time::Duration::from_millis(16));
                self.frame();
            }
        }

        fn click(&mut self, p: [f32; 2]) {
            self.state.pointer_move(p);
            self.frame();
            self.state.pointer_down(p);
            self.frame();
            self.state.pointer_up();
            self.frame();
        }

        fn shot(&self, name: &str) {
            let Ok(dir) = std::env::var("WEB_SHOTS") else { return };
            let mut rgba = self.buf.clone();
            rgba.chunks_exact_mut(4).for_each(|px| px.swap(0, 2));
            image::save_buffer(std::path::Path::new(&dir).join(name), &rgba, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
        }
    }

    #[test]
    fn a_kept_site_is_told_and_the_window_stays() {
        let mut r = Rig::new(false, Sheet::memrium());
        r.app.prefs_file = None;
        let id = r.app.tabs.current().id;
        r.app.tabs.current().own = None;
        r.app.tabs.current().uri = "https://example.com/video".into();
        r.app.page_says_full(id, true);
        assert!(r.app.page_full);
        r.app.flip_switch(5);
        assert!(!r.app.page_full && r.app.tabs.current().full);
        r.app.flip_switch(5);
        assert!(r.app.page_full);
        r.app.page_says_full(id, false);
        assert!(!r.app.page_full && !r.app.tabs.current().full);
    }

    /// The page of a new tab in each look of its shortcuts (`WEB_SHOTS=/dir` saves the pictures).
    #[test]
    fn a_new_tab_shows_its_shortcuts_in_every_look() {
        use crate::newtab::Tiles;
        for (name, tiles) in [("light", Tiles::Square), ("square", Tiles::Square), ("round", Tiles::Round), ("card", Tiles::Card), ("bare", Tiles::Bare), ("preview", Tiles::Preview)] {
            let mut r = Rig::new(name != "light", Sheet::memrium());
            r.app.prefs_file = None;
            r.app.prefs.newtab.tiles = tiles;
            r.app.prefs.newtab.clock = true;
            for url in ["https://youtube.com/", "https://steamdb.info/", "https://venice.ai/", "https://github.com/", "https://naurok.ua/", "https://tiktok.com/", "https://wikipedia.org/"] {
                r.app.store.visit(url);
            }
            // a plain white square (as Venice's), a coloured one with its own shape, and a big one
            r.app.icons.put("https://venice.ai/", 32, 32, vec![255; 32 * 32 * 4]);
            let mut shaped = vec![0u8; 32 * 32 * 4];
            for y in 4..28 {
                for x in 4..28 {
                    shaped[(y * 32 + x) * 4..][..4].copy_from_slice(&[40, 120, 230, 255]);
                }
            }
            r.app.icons.put("https://naurok.ua/", 32, 32, shaped);
            r.app.icons.put_big("https://github.com/", 64, 64, [20u8, 20, 20, 255].repeat(64 * 64));
            // a round mark on see-through ground, and a white square with a dark mark (cards without a page picture)
            let mut round = vec![0u8; 48 * 48 * 4];
            let mut mark = vec![255u8; 48 * 48 * 4];
            for y in 0..48usize {
                for x in 0..48usize {
                    let (dx, dy) = (x as f32 - 23.5, y as f32 - 23.5);
                    if dx * dx + dy * dy < 18.0 * 18.0 && !(dx.abs() < 4.0 && dy < 6.0) {
                        round[(y * 48 + x) * 4..][..4].copy_from_slice(&[230, 160, 40, 255]);
                    }
                    if (14..34).contains(&x) && ((14..20).contains(&y) || (x > 21 && x < 27)) {
                        mark[(y * 48 + x) * 4..][..4].copy_from_slice(&[20, 20, 20, 255]);
                    }
                }
            }
            r.app.icons.put("https://tiktok.com/", 48, 48, round);
            r.app.icons.put("https://wikipedia.org/", 48, 48, mark);
            if tiles == Tiles::Preview {
                // pages as they were seen: a header, a picture and lines, in a few colours
                let dir = std::env::temp_dir().join(format!("memrium-web-shot-{}", std::process::id()));
                r.app.thumbs = thumbs::Thumbs::open(&dir);
                for (i, host) in ["github.com", "youtube.com", "naurok.ua", "venice.ai"].iter().enumerate() {
                    let (pw, ph) = (1100usize, 700usize);
                    let mut page = Vec::with_capacity(pw * ph * 4);
                    for y in 0..ph {
                        for x in 0..pw {
                            let px: [u8; 4] = if y < 70 { [60 + i as u8 * 30, 40, 30, 255] } else if (200..460).contains(&x) && (120..380).contains(&y) { [200, 140 + i as u8 * 20, 60, 255] } else if y % 40 < 8 && x > 520 { [120, 110, 100, 255] } else { [245, 245, 245, 255] };
                            page.extend_from_slice(&px);
                        }
                    }
                    r.app.thumbs.put(host, &page, pw as u32, ph as u32);
                }
            }
            r.app.tabs.current().own = Some(tabs::Own::NewTab);
            r.settle();
            r.shot(&format!("newtab-{name}.png"));
        }
    }

    /// A page opened from the menu comes up out of the window's colour (`WEB_SHOTS=/dir` saves its first frames).
    #[test]
    fn the_settings_page_rises_in_when_it_is_opened() {
        let mut r = Rig::new(true, Sheet::memrium());
        r.app.prefs_file = None;
        let mut host = Host::default();
        r.app.open_settings(None);
        r.frame();
        let first = r.buf.clone();
        r.shot("settings-first.png");
        assert!(r.app.nt_born.len() == 1);
        std::thread::sleep(std::time::Duration::from_millis(600));
        r.frame();
        r.frame();
        r.shot("settings-settled.png");
        assert_ne!(first, r.buf, "the first frame is not the settled one");
        // with the motion off it is there at once
        let mut q = Rig::new(true, Sheet::memrium());
        q.app.prefs_file = None;
        q.app.prefs.moving_tabs = false;
        q.app.open_settings(None);
        q.frame();
        let tab = q.app.tabs.current().id;
        assert_eq!(q.app.arrival(tab, &mut host), 1.0);
    }

    /// With "Menus in the header's colours" a menu is drawn on the header's ground and written on as it is (`WEB_SHOTS=/dir`).
    #[test]
    fn a_menu_can_follow_the_colours_of_the_header() {
        let mut r = Rig::new(false, Sheet::memrium());
        r.app.prefs_file = None;
        r.app.prefs.header = std::env::var("MENU_HEADER").unwrap_or("#1b2838".into());
        r.app.prefs.menu_follows = true;
        r.app.apply_prefs();
        r.settle();
        r.app.menu = Some(PopMenu::new([700.0, 90.0], r.app.main_menu()));
        r.settle();
        assert!(r.app.menu.as_ref().unwrap().tint.is_some());
        r.shot("menu-follows-header.png");
        r.app.prefs.menu_follows = false;
        r.settle();
        assert!(r.app.menu.as_ref().unwrap().tint.is_none());
    }

    /// With "Accent from the page" the accent is the front page's own colour (`WEB_SHOTS=/dir`).
    #[test]
    fn the_accent_can_come_from_the_page() {
        let mut r = Rig::new(true, Sheet::memrium());
        r.app.prefs_file = None;
        r.app.prefs.page_accent = true;
        let id = r.app.tabs.add();
        let t = r.app.tabs.get(id).unwrap();
        (t.title, t.uri, t.theme) = ("itch".into(), "https://itch.example/".into(), Some([250, 92, 92]));
        r.app.tabs.at = r.app.tabs.list.len() - 1;
        r.settle();
        r.app.menu = Some(PopMenu::new([700.0, 90.0], r.app.main_menu()));
        r.state.pointer_move([760.0, 168.0]);
        r.settle();
        r.shot("accent-from-page.png");
        assert!(look::accent_of([250.0 / 255.0, 92.0 / 255.0, 92.0 / 255.0]).is_some());
        assert!(look::accent_of([0.5, 0.5, 0.5]).is_none() && look::accent_of([0.0, 0.0, 0.0]).is_none());
    }

    /// With the header following the pages, the tabs behind may be in their own pages' colours (`WEB_SHOTS=/dir`).
    #[test]
    fn tabs_behind_can_be_in_the_colours_of_their_pages() {
        let mut r = Rig::new(true, Sheet::memrium());
        r.app.prefs_file = None;
        r.app.prefs.header = "page".into();
        r.app.prefs.page_tabs = true;
        r.app.apply_prefs();
        assert!(r.app.tabs.page_colours);
        for (title, colour) in [("Steam", [13u8, 17, 23]), ("Chess", [0, 0, 0]), ("Docs", [250, 250, 250])] {
            let id = r.app.tabs.add();
            let t = r.app.tabs.get(id).unwrap();
            (t.title, t.uri, t.theme) = (title.into(), format!("https://{}.example/", title.to_lowercase()), Some(colour));
        }
        r.app.tabs.at = 2;
        r.settle();
        r.shot("tabs-page-colours.png");
        r.app.prefs.page_tabs = false;
        r.app.apply_prefs();
        assert!(!r.app.tabs.page_colours);
    }

    /// Entries of the menu go beside its button by the right button, are pressed there, move by a drag and come off.
    #[test]
    fn menu_entries_are_pinned_pressed_moved_and_taken_off() {
        for (panel, dark) in [(false, false), (true, true)] {
            let mut r = Rig::new(dark, Sheet::memrium());
            r.app.prefs.layout = if panel { "panel" } else { "rows" }.into();
            r.app.apply_prefs();
            for id in [cmd::NEW_TAB, cmd::BOOKMARK, cmd::FIND] {
                assert!(r.app.pin(&Item::new(id, "x")));
            }
            assert!(!r.app.pin(&Item::new(cmd::QUIT, "Quit")), "not one for the toolbar");
            r.app.notice = None;
            r.settle();
            r.shot(&format!("pins-{panel}.png"));
            // where the three are: beside the menu's button
            let (dots, cy) = if panel { (1076.0, r.app.tabs.panel.height / 2.0) } else { (1076.0, tabs::STRIP + 21.0) };
            let step = if panel { 22.0 } else { 34.0 };
            let at = |i: usize| [dots - step - (2 - i) as f32 * 34.0, cy];
            r.click(at(0));
            assert_eq!(r.app.tabs.list.len(), 2, "New Tab pressed");
            // a drag moves it, and is no press
            r.state.pointer_move(at(0));
            r.frame();
            r.state.pointer_down(at(0));
            r.frame();
            r.state.pointer_move(at(2));
            r.frame();
            r.frame();
            r.state.pointer_up();
            r.frame();
            assert_eq!(r.app.prefs.tools, ["bookmark", "find", "new-tab"]);
            assert_eq!(r.app.tabs.list.len(), 2, "a drag opens nothing");
            r.state.pointer_move(at(1));
            r.frame();
            r.state.pointer_right_down(at(1));
            r.frame();
            r.settle();
            assert_eq!(r.app.prefs.tools, ["bookmark", "new-tab"]);
            // a submenu's button opens it
            assert!(r.app.pin(&Item::parent("Zoom", vec![Item::new(cmd::ZOOM_IN, "Zoom In")])));
            r.app.notice = None;
            r.settle();
            r.click(at(2));
            r.settle();
            assert!(r.app.menu.is_some(), "Zoom opened");
            r.shot(&format!("pins-open-{panel}.png"));
            // and in the menu itself, the right button on an entry pins it
            r.app.menu = Some(PopMenu::new([700.0, 90.0], r.app.main_menu()));
            r.settle();
            let new_tab = [730.0, 90.0 + popmenu::PAD + popmenu::ROW / 2.0];
            r.state.pointer_move(new_tab);
            r.frame();
            r.state.pointer_right_down(new_tab);
            r.frame();
            assert!(r.app.menu.is_none());
            assert_eq!(r.app.prefs.tools, ["bookmark", "zoom"], "New Tab was there: taken off");
        }
    }

    #[test]
    fn every_entry_of_the_menu_has_an_icon() {
        let mut r = Rig::new(true, Sheet::memrium());
        r.app.prefs_file = None;
        let items = r.app.main_menu();
        fn bare<'a>(items: &'a [Item], out: &mut Vec<&'a str>) {
            for i in items.iter().filter(|i| !i.separator) {
                if i.icon.is_empty() && i.pic.is_none() {
                    out.push(&i.label);
                }
                bare(&i.sub, out);
            }
        }
        let mut without = Vec::new();
        bare(&items, &mut without);
        assert!(without.is_empty(), "{without:?}");
        r.app.menu = Some(PopMenu::new([820.0, 90.0], items));
        r.settle();
        r.shot("menu.png");
    }

    #[test]
    fn the_sites_switches_are_under_the_shield() {
        let mut r = Rig::new(true, Sheet::memrium());
        r.app.prefs_file = None;
        r.app.shield.open = true;
        r.settle();
        r.shot("shield.png");
    }

    #[test]
    fn pages_and_panels_draw_in_every_theme() {
        let mut sheets = vec![("memrium", Sheet::memrium())];
        for (name, css) in chebrium::stylesheet::THEMES {
            sheets.push((name, &*Box::leak(Box::new(Sheet::parse(css).0))));
        }
        for (name, sheet) in sheets {
            for dark in [false, true] {
                let look = if dark { "dark" } else { "light" };
                let mut r = Rig::new(dark, sheet);
                r.app.open_settings(Some(settings::Section::Look));
                r.settle();
                r.shot(&format!("look-{name}-{look}.png"));
                // a field being typed in is an outline, not a fill (a rig of its own: the field keeps the focus)
                let mut typing = Rig::new(dark, sheet);
                typing.app.open_settings(Some(settings::Section::Look));
                typing.app.want_address = true;
                typing.settle();
                typing.shot(&format!("focus-{name}-{look}.png"));
                if name != "memrium" && name != "mono" {
                    continue;
                }
                for section in [settings::Section::General, settings::Section::Bookmarks, settings::Section::History, settings::Section::Privacy, settings::Section::About, settings::Section::Pages] {
                    r.app.open_settings(Some(section));
                    r.settle();
                    r.shot(&format!("settings-{}-{name}-{look}.png", section.address().rsplit('/').next().unwrap()));
                }
                r.app.new_tab(newtab::ADDRESS);
                r.settle();
                r.shot(&format!("newtab-{name}-{look}.png"));
                // the panels over a page
                r.app.tabs.at = 0;
                r.app.downloads.begun(1, "/tmp/a picture.png".into());
                r.app.downloads.advanced(1, 0.4, 120_000);
                r.app.downloads.begun(2, "/tmp/tickets.pdf".into());
                r.app.downloads.ended(2, None);
                r.settle();
                r.shot(&format!("downloads-{name}-{look}.png"));
                // Quick Look of a download (bytes here, so that nothing has to be on disk)
                r.app.look.show(memrium_quicklook::Source::bytes("tickets.md", b"# Tickets\n\nLviv - Kyiv, **12 Dec**, 07:40\n\n- coach 5, seat 14\n- bring the passport\n".to_vec()));
                r.settle();
                std::thread::sleep(std::time::Duration::from_millis(400));
                r.settle();
                r.shot(&format!("lookup-{name}-{look}.png"));
                assert!(r.app.look.is_open());
                r.app.look.src = None;
                (r.app.downloads.open, r.app.shield.open) = (false, true);
                r.app.find = Some(page::Find { text: "lviv".into(), count: Some(3), ..Default::default() });
                r.app.notice = Some(("Saved to Myelin".into(), std::time::Instant::now()));
                r.settle();
                r.shot(&format!("shield-{name}-{look}.png"));
                r.app.prefs.layout = "panel".into();
                r.app.apply_prefs();
                r.settle();
                r.shot(&format!("panel-{name}-{look}.png"));
            }
        }
    }

    #[test]
    fn what_cannot_be_taken_back_is_asked_about_first() {
        let mut r = Rig::new(false, Sheet::memrium());
        r.settle();
        let mut host = Host::default();
        r.app.command(cmd::CLEAR_HISTORY, &mut host);
        r.settle();
        r.shot("ask.png");
        assert!(r.app.ask.is_some() && !r.app.store.history.is_empty());
        // beside the card: no
        r.click([40.0, 600.0]);
        assert!(r.app.ask.is_none() && !r.app.store.history.is_empty());
        r.app.command(cmd::CLEAR_HISTORY, &mut host);
        r.settle();
        r.click([W as f32 / 2.0 + 75.0, H as f32 / 2.0 + 33.0]);
        r.settle();
        assert!(r.app.ask.is_none() && r.app.store.history.is_empty());
    }
}
