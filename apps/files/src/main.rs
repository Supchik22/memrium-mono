//! Memrium Files: the desktop's file manager, built on Chebrium. A standalone Wayland client (software-drawn, redraws only
//! while something moves) that shares its file operations, trash and clipboard with the desktop through `fsops` and the
//! Wayland clipboard. It is also the desktop's file dialog (`--choose`, see `chooser`).
//!
//! Three views (details, compact, icons with thumbnails), the icon theme's file-type icons, context menus, a filter, a
//! location field (also for `smb://` and other servers), presets of the look (Dolphin, Icons, Details, Minimal) kept in
//! `~/.config/memrium/files.toml`, and drag and drop both ways.
//!
//! The modules: `view` draws, `actions` holds the menus and what their entries do, `icons` makes the pictures, `watch`
//! notices changes made by others.

mod actions;
mod cards;
mod chooser;
mod dolphin;
mod gallery;
mod icons;
mod jobs;
mod places;
mod quicklook;
mod search;
mod view;
mod watch;

use chebrium::app::{self, App, Config, Decorations, Host, Modifiers, PointerEvt, PointerKind, Waker};
use chebrium::appmenu::Menu;
use chebrium::input::{Key, KeyMods};
use chebrium::popmenu::PopMenu;
use chebrium::spring::Spring;
use chebrium::ui::Ui;
use chooser::{Chooser, Mode};
use memrium_core::files::{cmd, FilesPrefs, ViewMode};
use memrium_core::fsops::{self, Entry, Fm};
use memrium_core::userdirs::{self, Dir};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(crate) struct Place {
    pub name: &'static str,
    pub icon: &'static str,
    pub path: PathBuf,
}

/// The places of the sidebar: the home folders, then the system ones.
fn places_list() -> (Vec<Place>, Vec<Place>) {
    let home = fsops::home();
    let mut user = vec![Place { name: "Home", icon: "house", path: home.clone() }];
    // the user's own folders (`user-dirs.dirs`), named as they are on disk
    for (d, icon) in [(Dir::Desktop, "monitor"), (Dir::Documents, "file-text"), (Dir::Download, "download"), (Dir::Pictures, "image"), (Dir::Music, "music"), (Dir::Videos, "video")] {
        let path = userdirs::path(d);
        if path.is_dir() {
            let name = path.file_name().map_or_else(|| d.default_name().to_string(), |n| n.to_string_lossy().into_owned());
            user.push(Place { name: Box::leak(name.into_boxed_str()), icon, path });
        }
    }
    let system = vec![Place { name: "Recent Files", icon: "clock", path: PathBuf::from(places::RECENT) }, Place { name: "Computer", icon: "laptop", path: PathBuf::from(fsops::COMPUTER) }, Place { name: "Root", icon: "hard-drive", path: PathBuf::from("/") }, Place { name: "Trash", icon: "trash-2", path: fsops::trash_path() }];
    (user, system)
}

/// A press on a row that may turn into a drag of the selected files out of the window.
struct Press {
    at: [f32; 2],
    paths: Vec<PathBuf>,
}

/// A tab: where it is and what it had selected, kept while another tab is shown (the shown one lives in the app's own
/// fields).
#[derive(Clone)]
pub(crate) struct Tab {
    pub cwd: PathBuf,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    sel: Vec<PathBuf>,
    scroll: f32,
    filter: String,
}

/// The Open With picker: the file(s), the programs offered, which one is picked, and whether it becomes the default.
pub(crate) struct Picker {
    pub files: Vec<PathBuf>,
    pub mime: String,
    pub list: Vec<memrium_core::mimeapps::Handler>,
    pub chosen: usize,
    pub always: bool,
    pub all: bool,
    pub scroll: f32,
}

pub(crate) struct FilesApp {
    pub prefs: FilesPrefs,
    pub cwd: PathBuf,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// everything in the folder, and the indices of what the filter lets through (what is shown)
    pub(crate) entries: Vec<Entry>,
    pub shown: Vec<usize>,
    pub sel: Vec<PathBuf>,
    /// where a Shift range starts
    anchor: Option<PathBuf>,
    /// the keyboard's row (an index into `shown`)
    pub cursor: Option<usize>,
    pub fm: Fm,
    gen: u64,
    pub places: Vec<Place>,
    pub system: Vec<Place>,
    /// mounted disks under the places, with how full they are
    pub devices: Vec<fsops::Mount>,
    /// where the list wants to be scrolled to (the drawn position eases towards it)
    pub scroll: f32,
    pub gallery: gallery::State,
    /// bring the cursor row into view on the next frame
    pub reveal: bool,
    pub renaming: Option<PathBuf>,
    pub want_rename: bool,
    pub rename_buf: String,
    /// the filter: what narrows the list, whether its field is shown, and that it wants the keyboard
    pub filter: String,
    pub filter_open: bool,
    pub want_filter: bool,
    /// the location field is being edited: the text to start it with on the next frame
    pub want_location: Option<String>,
    pub locating: bool,
    typeahead: (String, Instant),
    pub error: String,
    pub title: String,
    /// the context menu that is open
    pub menu: Option<PopMenu>,
    /// a picture renamed to another format's ending, waiting for the answer: (the file, the name typed)
    pending_convert: Option<(PathBuf, String)>,
    /// a server being connected to: its address and the answer when it comes
    mounting: Option<(String, std::sync::mpsc::Receiver<Result<PathBuf, String>>)>,
    /// the Properties card of this entry is open
    pub props: Option<Entry>,
    press: Option<Press>,
    /// the entries' rectangles as last drawn (index into `shown`), and the sidebar's places, to find what is under a
    /// point (a right click, a drop)
    pub rects: Vec<(usize, [f32; 4])>,
    pub place_rects: Vec<(PathBuf, [f32; 4])>,
    /// how many entries a row of the grid holds (for the arrow keys)
    pub cols: usize,
    /// the list's viewport as last drawn
    pub list_rect: [f32; 4],
    /// a text field has the keyboard (the window's own shortcuts wait)
    pub editing: bool,
    pub icons: icons::Icons,
    watch: watch::Watch,
    waker: Option<Waker>,
    /// the file dialog the portal asked for (None: the ordinary file manager)
    pub chooser: Option<Chooser>,
    /// the answer was given: close the window on the next chance
    pub done: bool,
    /// the sidebar's one highlight: x, y, w, h and opacity
    pub side_hl: chebrium::glide::Highlight,
    /// how far the Places panel of the Dolphin layout is scrolled (when its rows do not fit)
    pub side_scroll: f32,
    /// the desktop's global menu shows the menus (Plasma's), so the header draws none
    pub global_menu: bool,
    /// the Dolphin layout has a header bar of its own (the window's buttons and the menus) above the toolbar: when the
    /// menus are in the window; else the toolbar is the header (set each frame)
    pub header_row: bool,
    /// where the pointer was at the last right press (a menu opened from the keyboard goes there too)
    pub last_pointer: [f32; 2],
    /// the place a sidebar menu was opened for
    menu_place: Option<PathBuf>,
    /// copies and moves going on, and the question one of them asks (with "for all the rest")
    pub jobs: Vec<jobs::Job>,
    pub ask: Option<jobs::Ask>,
    pub ask_all: bool,
    /// a rubber band being drawn: where it started (x, content y), and the selection it adds to
    pub band: Option<[f32; 2]>,
    pub band_base: Vec<PathBuf>,
    /// the programs of the last Open With menu (its entries are indices into this)
    pub open_with: Vec<memrium_core::mimeapps::Handler>,
    pub picker: Option<Picker>,
    pub bookmarks: Vec<places::Bookmark>,
    /// the tags some file has (the Tags of the sidebar)
    pub tags_used: Vec<String>,
    /// the tags of the last Assign Tags menu (its entries are indices into this)
    pub menu_tags: Vec<String>,
    /// the card of a new tag, and of a folder colour of one's own
    pub tag_new: Option<cards::NewTag>,
    pub colour_pick: Option<cards::ColourPick>,
    /// a search from the folder down (the filter field with a query in it)
    pub search: Option<search::Search>,
    /// the tabs (the shown one is `tab`; its slot is stale while it is shown)
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub tab_rects: Vec<(usize, [f32; 4])>,
    /// Quick Look is open on the cursor's entry
    pub quick: bool,
    pub quick_scroll: f32,
    /// Ctrl and the wheel in Quick Look (text size, picture size)
    pub quick_zoom: f32,
    pub quick_acc: f32,
    /// Ctrl and the wheel over the list: what is left of a turn that did not yet make a whole step (gallery columns)
    pub zoom_acc: f32,
    pub previews: quicklook::Previews,
    /// (free, total) of the folder's disk, for the status bar
    pub space: Option<(u64, u64)>,
    /// the sidebar's rectangle as last drawn (a folder dropped on its free part becomes a bookmark)
    pub side_rect: [f32; 4],
}

impl FilesApp {
    fn new(start: PathBuf, chooser: Option<Chooser>) -> FilesApp {
        let (places, system) = places_list();
        let mut app = FilesApp {
            prefs: FilesPrefs::load(),
            cwd: start,
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            shown: Vec::new(),
            sel: Vec::new(),
            anchor: None,
            cursor: None,
            fm: Fm::default(),
            gen: 0,
            places,
            system,
            devices: fsops::mounts(),
            scroll: 0.0,
            gallery: Default::default(),
            reveal: false,
            renaming: None,
            want_rename: false,
            rename_buf: String::new(),
            filter: String::new(),
            filter_open: false,
            want_filter: false,
            want_location: None,
            locating: false,
            typeahead: (String::new(), Instant::now()),
            error: String::new(),
            title: String::new(),
            menu: None,
            pending_convert: None,
            mounting: None,
            props: None,
            press: None,
            rects: Vec::new(),
            place_rects: Vec::new(),
            cols: 1,
            list_rect: [0.0; 4],
            editing: false,
            icons: icons::Icons::new(),
            watch: watch::Watch::default(),
            waker: None,
            chooser,
            done: false,
side_hl: Default::default(),
            side_scroll: 0.0,
            global_menu: false,
            header_row: false,
            last_pointer: [200.0, 120.0],
            menu_place: None,
            jobs: Vec::new(),
            ask: None,
            ask_all: false,
            band: None,
            band_base: Vec::new(),
            open_with: Vec::new(),
            picker: None,
            bookmarks: places::bookmarks(),
            tags_used: fsops::tagged(None).1,
            menu_tags: Vec::new(),
            tag_new: None,
            colour_pick: None,
            search: None,
            tabs: Vec::new(),
            tab: 0,
            tab_rects: Vec::new(),
            quick: false,
            quick_scroll: 0.0,
            quick_zoom: 1.0,
            quick_acc: 0.0,
            zoom_acc: 0.0,
            previews: Default::default(),
            space: None,
            side_rect: [0.0; 4],
        };
        if !pseudo_path(&app.cwd) {
            app.cwd = app.cwd.canonicalize().unwrap_or(app.cwd.clone());
        }
        app.auto_view();
        app.reload();
        app.tabs.push(app.snapshot());
        app
    }

    // ---------------------------------------------------------------- the folder

    pub fn reload(&mut self) {
        self.space = (!self.pseudo()).then(|| places::disk_space(&self.cwd)).flatten();
        // a search from here: its results come in from its thread
        if self.searching() {
            self.error.clear();
            self.restart_search();
            return;
        }
        self.entries = if fsops::is_computer(&self.cwd) {
            self.error.clear();
            fsops::drives()
        } else if places::is_recent(&self.cwd) {
            self.error.clear();
            places::recent_entries()
        } else if let Some(tag) = places::tag_of(&self.cwd) {
            self.error.clear();
            places::tag_entries(tag)
        } else {
            let p = &self.prefs;
            match fsops::list_dir(&self.cwd, p.show_hidden, p.sort, p.sort_desc, p.dirs_first) {
                Ok(mut e) => {
                    self.error.clear();
                    if let Some(c) = &self.chooser {
                        e.retain(|x| c.shows(x));
                    }
                    e
                }
                Err(e) => {
                    self.error = if e.kind() == std::io::ErrorKind::PermissionDenied { "Permission denied".into() } else { e.to_string() };
                    Vec::new()
                }
            }
        };
        let entries = &self.entries;
        self.sel.retain(|p| entries.iter().any(|e| &e.path == p));
        self.apply_filter();
        self.watch.follow((!self.pseudo()).then(|| self.cwd.clone()));
    }

    pub fn apply_filter(&mut self) {
        let w = search::words(&self.filter);
        self.shown = (0..self.entries.len()).filter(|&i| w.is_empty() || search::matches(self.entries[i].title(), &w) || search::matches(&self.entries[i].name, &w)).collect();
        if self.prefs.view == ViewMode::Gallery {
            gallery::order(&self.entries, &mut self.shown);
        }
        self.cursor = self.cursor.filter(|&i| i < self.shown.len());
    }

    /// The list is the results of a search from the folder down (a query typed in a real folder).
    pub fn searching(&self) -> bool {
        !self.filter.trim().is_empty() && !self.pseudo() && self.chooser.is_none()
    }

    /// The list holds entries of many folders (search results, Recent): the details show where each is.
    pub fn mixed(&self) -> bool {
        self.searching() || places::is_recent(&self.cwd) || places::tag_of(&self.cwd).is_some()
    }

    fn restart_search(&mut self) {
        self.search = Some(search::Search::start(self.cwd.clone(), self.filter.clone(), self.prefs.show_hidden, self.waker.clone()));
        self.entries.clear();
        self.shown.clear();
        self.cursor = None;
        self.watch.follow(None);
    }

    /// The query of the filter field changed: search from here (or narrow the list of a place that is not a folder).
    pub fn set_query(&mut self, q: String) {
        let was = self.searching();
        self.filter = q;
        self.scroll = 0.0;
        if self.searching() {
            self.restart_search();
        } else {
            self.search = None;
            if was {
                self.reload();
            } else {
                self.apply_filter();
            }
        }
    }

    /// Results of the search that came in since the last frame.
    fn take_search(&mut self) -> bool {
        let Some(s) = self.search.as_mut() else { return false };
        let new = s.take_new();
        if new.is_empty() {
            return false;
        }
        let w = search::words(&self.filter);
        for e in new {
            if self.chooser.as_ref().is_none_or(|c| c.shows(&e)) {
                if search::matches(&e.name, &w) || search::matches(e.title(), &w) {
                    self.shown.push(self.entries.len());
                }
                self.entries.push(e);
            }
        }
        true
    }

    /// The place shown is not a folder of the disk (Computer, Recent).
    pub fn pseudo(&self) -> bool {
        pseudo_path(&self.cwd)
    }

    /// The entry shown at position `i`.
    pub fn at(&self, i: usize) -> &Entry {
        &self.entries[self.shown[i]]
    }

    pub fn shown_len(&self) -> usize {
        self.shown.len()
    }

    pub fn selected_entries(&self) -> Vec<&Entry> {
        self.shown.iter().map(|&i| &self.entries[i]).filter(|e| self.sel.contains(&e.path)).collect()
    }

    pub fn in_trash(&self) -> bool {
        fsops::in_trash(&self.cwd)
    }

    pub fn computer(&self) -> bool {
        fsops::is_computer(&self.cwd)
    }

    pub fn recent(&self) -> bool {
        places::is_recent(&self.cwd)
    }

    // ---------------------------------------------------------------- moving around

    pub fn go(&mut self, path: PathBuf) {
        let path = if pseudo_path(&path) { path } else { path.canonicalize().unwrap_or(path) };
        if path == self.cwd {
            return;
        }
        if path == fsops::trash_path() {
            let _ = std::fs::create_dir_all(&path);
        }
        self.back.push(std::mem::replace(&mut self.cwd, path));
        self.forward.clear();
        self.arrived();
    }

    fn arrived(&mut self) {
        self.sel.clear();
        self.anchor = None;
        self.cursor = None;
        self.scroll = 0.0;
        self.renaming = None;
        self.filter.clear();
        self.filter_open = false;
        self.search = None;
        self.locating = false;
        self.fm.note.clear();
        self.props = None;
        self.quick = false;
        self.band = None;
        if let Some(c) = &mut self.chooser {
            c.replace = false;
        }
        self.gallery.cols = 0;
        self.auto_view();
        self.reload();
    }

    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn go_back(&mut self) {
        if let Some(p) = self.back.pop() {
            self.forward.push(std::mem::replace(&mut self.cwd, p));
            self.arrived();
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(p) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.cwd, p));
            self.arrived();
        }
    }

    pub fn can_up(&self) -> bool {
        !self.pseudo() && self.cwd.parent().is_some()
    }

    pub fn go_up(&mut self) {
        if !self.can_up() {
            return;
        }
        if let Some(parent) = self.cwd.parent() {
            let from = self.cwd.clone();
            self.go(parent.to_path_buf());
            // land on the folder we came out of
            self.select_path(&from);
        }
    }

    /// Connect to a server in the background; its folder opens when it is there.
    pub fn connect(&mut self, url: String) {
        let (tx, rx) = std::sync::mpsc::channel();
        let u = url.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fsops::mount_server(&u));
            if let Some(w) = waker {
                w.wake();
            }
        });
        self.go(PathBuf::from(fsops::COMPUTER));
        self.fm.note = chebrium::i18n::trf("Connecting to {}…", &[url.clone()]);
        self.mounting = Some((url, rx));
    }

    fn poll_mount(&mut self) {
        let Some((url, rx)) = &self.mounting else { return };
        match rx.try_recv() {
            Ok(Ok(path)) => {
                self.mounting = None;
                self.fm.note.clear();
                self.go(path);
            }
            Ok(Err(e)) => {
                self.fm.note = chebrium::i18n::trf("Could not connect to {}: {}", &[url.clone(), e]);
                self.mounting = None;
                self.reload();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => self.mounting = None,
        }
    }

    /// What was typed in the location field: a folder, a file (its folder opens with it selected) or a server.
    pub fn go_typed(&mut self, typed: &str) {
        let typed = typed.trim().trim_matches(|c| c == '"' || c == '\'');
        if typed.is_empty() {
            return;
        }
        if let Some(url) = fsops::server_url(typed) {
            return self.connect(url);
        }
        let path = expand_path(typed, &self.cwd);
        if path.is_dir() {
            self.go(path);
        } else if path.is_file() {
            if let Some(dir) = path.parent() {
                self.go(dir.to_path_buf());
                self.select_path(&path.canonicalize().unwrap_or(path));
            }
        } else {
            self.fm.note = chebrium::i18n::trf("No such folder: {}", &[path.display().to_string()]);
        }
    }

    // ---------------------------------------------------------------- selection

    pub fn select_path(&mut self, path: &Path) {
        if let Some(i) = self.shown.iter().position(|&k| self.entries[k].path == path) {
            self.select_only(i);
            self.reveal = true;
        }
    }

    pub fn select_only(&mut self, i: usize) {
        let e = self.at(i).clone();
        self.sel = vec![e.path.clone()];
        self.anchor = Some(e.path.clone());
        self.cursor = Some(i);
        // saving over an existing file: its name goes into the field
        if let Some(c) = self.chooser.as_mut().filter(|c| c.mode == Mode::Save && !e.is_dir) {
            c.name = e.name.clone();
            c.replace = false;
        }
    }

    /// Whether several entries may be selected (not in a dialog that wants one file).
    pub fn multi(&self) -> bool {
        self.chooser.as_ref().map_or(true, |c| c.multiple && c.mode != Mode::Save)
    }

    pub fn toggle(&mut self, i: usize) {
        if !self.multi() {
            return self.select_only(i);
        }
        let p = self.at(i).path.clone();
        match self.sel.iter().position(|q| *q == p) {
            Some(at) => {
                self.sel.remove(at);
            }
            None => self.sel.push(p.clone()),
        }
        self.anchor = Some(p);
        self.cursor = Some(i);
    }

    /// Select from the anchor to entry `i` (Shift with a click or an arrow).
    pub fn select_to(&mut self, i: usize) {
        if !self.multi() {
            return self.select_only(i);
        }
        let a = self.anchor.as_ref().and_then(|a| self.shown.iter().position(|&k| self.entries[k].path == *a)).unwrap_or(i);
        let (lo, hi) = (a.min(i), a.max(i));
        self.sel = (lo..=hi).map(|k| self.at(k).path.clone()).collect();
        self.cursor = Some(i);
    }

    pub fn select_all(&mut self) {
        if self.multi() {
            self.sel = self.shown.iter().map(|&i| self.entries[i].path.clone()).collect();
        }
    }

    fn move_cursor(&mut self, delta: isize, extend: bool) {
        let n = self.shown.len();
        if n == 0 {
            return;
        }
        let next = match self.cursor {
            Some(c) => (c as isize + delta).clamp(0, n as isize - 1) as usize,
            None if delta >= 0 => 0,
            None => n - 1,
        };
        self.move_to(next, extend);
    }

    /// The arrows up and down in the gallery: `rows` rows, across the headings.
    fn move_rows(&mut self, rows: isize, extend: bool) {
        let Some(mut at) = self.cursor.filter(|_| self.gallery.layout.rects.len() == self.shown.len()) else { return self.move_cursor(rows.signum(), extend) };
        for _ in 0..rows.unsigned_abs() {
            at = self.gallery.layout.step(at, rows > 0);
        }
        self.move_to(at, extend);
    }

    fn move_to(&mut self, next: usize, extend: bool) {
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.at(self.cursor.unwrap_or(next)).path.clone());
            }
            self.select_to(next);
        } else {
            self.select_only(next);
        }
        self.reveal = true;
    }

    /// The entry under a point of the window (index into `shown`), as last drawn.
    pub fn entry_at(&self, p: [f32; 2]) -> Option<usize> {
        if !chebrium::ui::inside(p, self.list_rect) {
            return None;
        }
        self.rects.iter().find(|(_, r)| chebrium::ui::inside(p, *r)).map(|(i, _)| *i)
    }

    /// Where files dropped at `p` go: a place of the sidebar, a folder under it, or the folder shown.
    pub fn drop_target(&self, p: [f32; 2]) -> Option<PathBuf> {
        if let Some((path, _)) = self.place_rects.iter().find(|(_, r)| chebrium::ui::inside(p, *r)) {
            return (!pseudo_path(path)).then(|| path.clone());
        }
        if let Some((i, _)) = self.tab_rects.iter().find(|(_, r)| chebrium::ui::inside(p, *r)) {
            let dir = if *i == self.tab { self.cwd.clone() } else { self.tabs[*i].cwd.clone() };
            return (!pseudo_path(&dir)).then_some(dir);
        }
        if let Some(i) = self.entry_at(p) {
            let e = self.at(i);
            if e.is_dir {
                return Some(e.path.clone());
            }
        }
        (!self.pseudo() && !self.searching()).then(|| self.cwd.clone())
    }

    // ---------------------------------------------------------------- opening

    pub fn open(&mut self, i: usize) {
        let e = self.at(i).clone();
        if e.is_dir {
            self.go(e.path);
        } else if self.chooser.is_some() {
            self.select_only(i);
            self.accept();
        } else {
            fsops::open_external(&e.path, &socket());
        }
    }

    /// Whether the dialog's main button can be pressed.
    pub fn can_accept(&self) -> bool {
        let Some(c) = &self.chooser else { return false };
        let computer = self.pseudo();
        match c.mode {
            Mode::Open => self.selected_entries().iter().any(|e| !e.is_dir),
            Mode::Dir => !computer || !self.sel.is_empty(),
            Mode::Save => !computer && !c.name.trim().is_empty() && !c.name.contains('/'),
        }
    }

    /// The main button of the dialog: gives the answer (saving over a file asks once more first).
    pub fn accept(&mut self) {
        if !self.can_accept() {
            return;
        }
        let cwd = self.cwd.clone();
        let sel = self.selected_entries();
        let sel_dirs: Vec<PathBuf> = sel.iter().filter(|e| e.is_dir).map(|e| e.path.clone()).collect();
        let sel_files: Vec<PathBuf> = sel.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
        let Some(c) = self.chooser.as_mut() else { return };
        let paths = match c.mode {
            Mode::Open => sel_files,
            Mode::Dir if sel_dirs.is_empty() => vec![cwd],
            Mode::Dir => sel_dirs,
            Mode::Save => {
                let path = cwd.join(c.name.trim());
                if path.exists() && !c.replace {
                    c.replace = true;
                    return;
                }
                vec![path]
            }
        };
        c.emit(&paths);
        self.done = true;
    }

    /// The dialog's "Paste": the files on the clipboard are the answer, or a file made of its picture or text.
    pub fn paste_choose(&mut self) {
        let Some(many) = self.chooser.as_ref().filter(|c| c.mode == Mode::Open).map(|c| c.multiple) else { return };
        let mut paths: Vec<PathBuf> = self.fm.clip_files().into_iter().filter(|p| p.is_file()).collect();
        if paths.is_empty() {
            let Some(dir) = chooser::pasted_dir() else { return };
            paths.extend(self.fm.paste_data(&dir));
        }
        if !many {
            paths.truncate(1);
        }
        if paths.is_empty() {
            return;
        }
        if let Some(c) = &self.chooser {
            c.emit(&paths);
            self.done = true;
        }
    }

    // ---------------------------------------------------------------- changes

    /// Files changed on disk through `fm`: show the folder as it is now.
    pub fn changed(&mut self) {
        self.gen = self.fm.gen;
        self.reload();
    }

    /// The preferences changed: keep them (not from a file dialog, which only borrows the look).
    /// Ctrl and the wheel over the list, as in KDE and Windows: a notch of the wheel is a step to the next size (up =
    /// bigger). Smooth touchpad scrolling piles up until it makes a whole step.
    pub fn wheel_zoom(&mut self, scroll: f32) {
        self.zoom_acc += -scroll;
        let steps = (self.zoom_acc / NOTCH).trunc();
        if steps != 0.0 {
            self.zoom_acc -= steps * NOTCH;
            for _ in 0..steps.abs() as usize {
                self.zoom_step(steps.signum() as i32);
            }
        }
    }

    /// One step bigger (`1`) or smaller (`-1`), or back to the usual size (`0`). As in Windows the steps are the kinds
    /// of view too: from the biggest icons down through the small ones, then the compact list, then the table (and
    /// back up). The gallery has its columns instead. Kept like the slider in the foot.
    pub fn zoom_step(&mut self, dir: i32) {
        /// the sizes of the icons, between the compact list and the biggest
        const ICONS: [f32; 9] = [40.0, 48.0, 56.0, 64.0, 72.0, 80.0, 96.0, 112.0, 128.0];
        let usual = FilesPrefs::preset("Dolphin");
        if self.prefs.view == ViewMode::Gallery {
            // (bigger tiles are fewer columns)
            let cols = if dir == 0 { usual.gallery_cols as i32 } else { self.prefs.gallery_cols as i32 - dir };
            self.prefs.gallery_cols = cols.clamp(gallery::MIN_COLS as i32, gallery::MAX_COLS as i32) as u32;
            return self.save_prefs();
        }
        if dir == 0 {
            match self.prefs.view {
                ViewMode::Icons => self.prefs.icon_size = usual.icon_size,
                _ => self.prefs.row_h = usual.row_h,
            }
            return self.save_prefs();
        }
        // the ladder, smallest first: the table, the compact list, the icons from small to big
        let at = match self.prefs.view {
            ViewMode::Details => 0,
            ViewMode::Compact => 1,
            _ => 2 + ICONS.iter().enumerate().min_by(|a, b| (a.1 - self.prefs.icon_size).abs().total_cmp(&(b.1 - self.prefs.icon_size).abs())).map_or(0, |(i, _)| i),
        };
        let to = (at as i32 + dir).clamp(0, ICONS.len() as i32 + 1) as usize;
        if to == at {
            return;
        }
        match to {
            0 => self.set_view(ViewMode::Details),
            1 => self.set_view(ViewMode::Compact),
            n => {
                if self.prefs.view != ViewMode::Icons {
                    self.set_view(ViewMode::Icons);
                }
                self.prefs.icon_size = ICONS[n - 2];
            }
        }
        self.save_prefs();
    }

    pub fn save_prefs(&mut self) {
        if self.chooser.is_none() {
            let mut p = self.prefs.clone();
            // a gallery put on by the folder is not what the user chose
            p.view = self.gallery.saved.unwrap_or(p.view);
            p.save();
        }
    }

    /// Folders of photos show the gallery while one is in them; the chosen view comes back outside.
    fn auto_view(&mut self) {
        if self.chooser.is_none() && gallery::suits(&self.cwd) {
            if self.gallery.saved.is_none() && self.prefs.view != ViewMode::Gallery {
                self.gallery.saved = Some(std::mem::replace(&mut self.prefs.view, ViewMode::Gallery));
            }
        } else if let Some(v) = self.gallery.saved.take() {
            self.prefs.view = v;
        }
    }

    /// The user picked a view: it stays, and the selection with it (the gallery has an order of its own).
    pub fn set_view(&mut self, v: ViewMode) {
        self.gallery.saved = None;
        self.gallery.cols = 0;
        self.prefs.view = v;
        self.reorder();
    }

    /// Order the entries as the view wants them again, the cursor staying on its file.
    fn reorder(&mut self) {
        let at = self.cursor.filter(|&i| i < self.shown.len()).map(|i| self.at(i).path.clone());
        self.apply_filter();
        self.cursor = at.and_then(|p| self.shown.iter().position(|&k| self.entries[k].path == p));
        self.reveal = true;
    }

    /// The name of the entry being renamed was given: rename it, or ask first when it looks like a conversion.
    pub fn commit_rename(&mut self, path: PathBuf, name: String) {
        let name = name.trim().to_string();
        self.renaming = None;
        if name.is_empty() {
            return;
        }
        if let Some(label) = fsops::rename_converts_to(&path, &name) {
            let items = fsops::rename_prompt(&path, &name, label).iter().map(actions::item_of).collect();
            self.menu = Some(PopMenu::new(self.last_pointer, items));
            self.pending_convert = Some((path, name));
            return;
        }
        if let Some(to) = self.fm.rename(&path, &name) {
            self.changed();
            self.select_path(&to);
        }
    }

    /// Files dropped on the window at `at`: moved there when they are on the same disk, else copied (Ctrl copies always).
    fn drop_files(&mut self, files: Vec<PathBuf>, at: Option<[f32; 2]>, copy: bool) {
        use std::os::unix::fs::MetadataExt;
        // folders dropped on the free part of the sidebar become bookmarks
        if let Some(p) = at.filter(|p| chebrium::ui::inside(*p, self.side_rect) && !self.place_rects.iter().any(|(_, r)| chebrium::ui::inside(*p, *r))) {
            let _ = p;
            let dirs: Vec<&PathBuf> = files.iter().filter(|f| f.is_dir()).collect();
            for d in &dirs {
                if let Err(e) = places::add_bookmark(d) {
                    self.fm.note = chebrium::i18n::trf("Could not add the bookmark: {}", &[e.to_string()]);
                }
            }
            self.bookmarks = places::bookmarks();
            return;
        }
        let Some(dir) = at.and_then(|p| self.drop_target(p)).or_else(|| (!self.pseudo() && !self.searching()).then(|| self.cwd.clone())) else { return };
        if fsops::in_trash(&dir) {
            // into the Trash means "throw away"
            self.fm.trash_all(&files);
            return self.changed();
        }
        // files of the same disk move, from another disk they are copied (Ctrl copies always)
        let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        let here = dev(&dir);
        let (same, other): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().filter(|f| *f != dir).partition(|f| !copy && dev(f) == here && here.is_some());
        if !same.is_empty() {
            self.start_job(jobs::Op::Move, same, dir.clone());
        }
        if !other.is_empty() {
            self.start_job(jobs::Op::Copy, other, dir);
        }
    }

    /// Copy or move on a thread (the progress card shows it; the window goes on).
    pub fn start_job(&mut self, op: jobs::Op, files: Vec<PathBuf>, dir: PathBuf) {
        if files.is_empty() {
            return;
        }
        self.jobs.push(jobs::Job::start(op, files, dir, self.waker.clone()));
    }

    /// Look after the jobs: a question to ask, the ones that are over (their changes go to Undo, the new files are
    /// selected when they are here).
    fn poll_jobs(&mut self) -> bool {
        let mut any = false;
        if self.ask.is_none() {
            if let Some(a) = self.jobs.iter().find_map(|j| j.take_ask()) {
                self.ask = Some(a);
                self.ask_all = false;
                any = true;
            }
        }
        let mut i = 0;
        while i < self.jobs.len() {
            let Some(out) = self.jobs[i].take_outcome() else {
                i += 1;
                continue;
            };
            let job = self.jobs.remove(i);
            any = true;
            let n = out.made.len();
            self.fm.record(out.undo);
            let name = job.dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
            self.fm.note = if let Some(e) = out.errors.first() {
                chebrium::i18n::trf("Could not finish: {}", &[e.clone()])
            } else if out.cancelled {
                chebrium::i18n::tr("Stopped").into_owned()
            } else if job.op == jobs::Op::Move {
                chebrium::i18n::trf("{} item(s) moved to {}", &[n.to_string(), name])
            } else {
                chebrium::i18n::trf("{} item(s) copied to {}", &[n.to_string(), name])
            };
            self.changed();
            if job.dir == self.cwd && n > 0 {
                self.sel = out.made;
            }
        }
        any
    }

    // ---------------------------------------------------------------- tabs

    fn snapshot(&self) -> Tab {
        Tab { cwd: self.cwd.clone(), back: self.back.clone(), forward: self.forward.clone(), sel: self.sel.clone(), scroll: self.scroll, filter: self.filter.clone() }
    }

    fn restore(&mut self, t: Tab) {
        self.cwd = t.cwd;
        self.back = t.back;
        self.forward = t.forward;
        self.arrived();
        self.sel = t.sel;
        self.scroll = t.scroll;
        if !t.filter.is_empty() {
            self.filter_open = true;
            self.set_query(t.filter);
        }
    }

    /// A new tab on `dir` after the shown one, shown at once.
    pub fn new_tab(&mut self, dir: PathBuf) {
        self.tabs[self.tab] = self.snapshot();
        let dir = if pseudo_path(&dir) { dir } else { dir.canonicalize().unwrap_or(dir) };
        let t = Tab { cwd: dir, back: Vec::new(), forward: Vec::new(), sel: Vec::new(), scroll: 0.0, filter: String::new() };
        self.tabs.insert(self.tab + 1, t.clone());
        self.tab += 1;
        self.restore(t);
    }

    pub fn switch_tab(&mut self, i: usize) {
        if i == self.tab || i >= self.tabs.len() {
            return;
        }
        self.tabs[self.tab] = self.snapshot();
        self.tab = i;
        let t = self.tabs[i].clone();
        self.restore(t);
    }

    /// Close tab `i`; the last one closes the window.
    pub fn close_tab(&mut self, i: usize, host: &mut Host) {
        if self.tabs.len() <= 1 {
            host.quit = true;
            return;
        }
        if i == self.tab {
            self.tabs.remove(i);
            self.tab = i.min(self.tabs.len() - 1);
            let t = self.tabs[self.tab].clone();
            self.restore(t);
        } else {
            self.tabs.remove(i);
            if i < self.tab {
                self.tab -= 1;
            }
        }
    }

    /// The name a tab shows.
    pub fn tab_title(&self, i: usize) -> String {
        let p = if i == self.tab { &self.cwd } else { &self.tabs[i].cwd };
        place_title(p)
    }

    // ---------------------------------------------------------------- Quick Look

    /// The entry Quick Look shows (the keyboard's row, else the one selected).
    pub fn quick_entry(&self) -> Option<Entry> {
        let i = self.cursor.or_else(|| self.sel.first().and_then(|p| self.shown.iter().position(|&k| self.entries[k].path == *p)))?;
        (i < self.shown.len()).then(|| self.at(i).clone())
    }

    pub fn toggle_quick(&mut self) {
        self.quick = !self.quick && self.quick_entry().is_some();
        {
            self.quick_scroll = 0.0;
            self.quick_zoom = 1.0;
        }
    }

    // ---------------------------------------------------------------- keys

    fn key_inner(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        if let Some(m) = &mut self.menu {
            m.key(key);
            return;
        }
        if self.card_key(key) {
            return;
        }
        if self.props.is_some() && matches!(key, Key::Esc | Key::Enter) {
            self.props = None;
            return;
        }
        if self.ask.is_some() || self.picker.is_some() {
            if key == Key::Esc {
                if let Some(a) = self.ask.take() {
                    a.answer(jobs::Answer::Skip, false);
                }
                self.picker = None;
            } else if let (Some(p), Key::Up | Key::Down) = (self.picker.as_mut(), key) {
                let n = p.list.len().max(1);
                p.chosen = if key == Key::Up { (p.chosen + n - 1) % n } else { (p.chosen + 1) % n };
            } else if key == Key::Enter && self.picker.is_some() {
                self.picker_open();
            }
            return;
        }
        if self.quick {
            match key {
                Key::Esc | Key::Char(' ') => self.quick = false,
                Key::Enter => {
                    self.quick = false;
                    if let Some(i) = self.cursor {
                        self.open(i);
                    }
                }
                Key::Left | Key::Up => {
                    self.move_cursor(-1, false);
                    {
            self.quick_scroll = 0.0;
            self.quick_zoom = 1.0;
        }
                }
                Key::Right | Key::Down => {
                    self.move_cursor(1, false);
                    {
            self.quick_scroll = 0.0;
            self.quick_zoom = 1.0;
        }
                }
                _ => {}
            }
            return;
        }
        let grid = self.prefs.view != ViewMode::Details;
        let cols = if grid { self.cols.max(1) as isize } else { 1 };
        let shift = mods.shift;
        match key {
            Key::Left if mods.alt => self.go_back(),
            Key::Right if mods.alt => self.go_forward(),
            Key::Up if mods.alt => self.go_up(),
            Key::Home if mods.alt => self.go(fsops::home()),
            Key::Down if mods.ctrl => {
                if let Some(i) = self.cursor {
                    self.open(i);
                }
            }
            Key::Down if self.prefs.view == ViewMode::Gallery => self.move_rows(1, shift),
            Key::Up if self.prefs.view == ViewMode::Gallery => self.move_rows(-1, shift),
            Key::PageDown if !mods.ctrl && self.prefs.view == ViewMode::Gallery => self.move_rows(4, shift),
            Key::PageUp if !mods.ctrl && self.prefs.view == ViewMode::Gallery => self.move_rows(-4, shift),
            Key::Down => self.move_cursor(cols, shift),
            Key::Up => self.move_cursor(-cols, shift),
            Key::Right if grid => self.move_cursor(1, shift),
            Key::Left if grid => self.move_cursor(-1, shift),
            Key::Right => {
                if let Some(i) = self.cursor.filter(|&i| self.at(i).is_dir) {
                    self.open(i);
                }
            }
            Key::Left => self.go_up(),
            Key::PageDown if mods.ctrl => self.switch_tab((self.tab + 1) % self.tabs.len()),
            Key::PageUp if mods.ctrl => self.switch_tab((self.tab + self.tabs.len() - 1) % self.tabs.len()),
            Key::PageDown => self.move_cursor(10 * cols, shift),
            Key::PageUp => self.move_cursor(-10 * cols, shift),
            Key::Home => self.move_cursor(isize::MIN / 2, shift),
            Key::End => self.move_cursor(isize::MAX / 2, shift),
            Key::Enter => {
                if let Some(i) = self.cursor {
                    self.open(i);
                }
            }
            Key::Backspace => self.go_up(),
            Key::Delete if shift || self.in_trash() => self.command(cmd::DELETE_FOREVER, host),
            Key::Delete => self.command(cmd::TRASH, host),
            Key::F2 => self.command(cmd::RENAME, host),
            Key::F5 => self.command(cmd::REFRESH, host),
            Key::Esc if !self.filter.is_empty() || self.filter_open => {
                self.filter.clear();
                self.filter_open = false;
                self.apply_filter();
            }
            Key::Esc if self.chooser.is_some() => host.quit = true,
            Key::Esc => {
                self.sel.clear();
                self.fm.note.clear();
            }
            Key::Char(' ') if !mods.ctrl && !mods.alt => self.toggle_quick(),
            Key::Char(c) if mods.ctrl => match c {
                't' => self.new_tab(self.cwd.clone()),
                'w' => self.close_tab(self.tab, host),
                'a' => self.command(cmd::SELECT_ALL, host),
                '0' => self.zoom_step(0),
                'c' => self.command(cmd::COPY, host),
                'x' => self.command(cmd::CUT, host),
                'v' => self.command(cmd::PASTE, host),
                'z' => self.command(cmd::UNDO, host),
                'h' => self.command(cmd::HIDDEN, host),
                'n' if shift => self.command(cmd::NEW_FOLDER, host),
                'n' => self.command(actions::NEW_WINDOW, host),
                'f' => self.command(actions::FIND, host),
                'l' => self.command(actions::LOCATION, host),
                '1' => self.command(cmd::VIEW_ICONS, host),
                '2' => self.command(cmd::VIEW_DETAILS, host),
                '3' => self.command(cmd::VIEW_COMPACT, host),
                '4' => self.command(cmd::VIEW_GALLERY, host),
                '=' | '+' => self.command(actions::ZOOM_IN, host),
                '-' => self.command(actions::ZOOM_OUT, host),
                'i' => self.command(cmd::PROPERTIES, host),
                'q' => host.quit = true,
                _ => {}
            },
            Key::Char(c) if !mods.alt && !c.is_control() && c != ' ' => {
                // type-ahead: jump to the first entry whose name starts with what was typed
                if self.typeahead.1.elapsed().as_millis() > 900 {
                    self.typeahead.0.clear();
                }
                self.typeahead.0.push(c);
                self.typeahead.1 = Instant::now();
                let q = self.typeahead.0.to_lowercase();
                if let Some(i) = (0..self.shown.len()).find(|&i| self.at(i).title().to_lowercase().starts_with(&q)) {
                    self.select_only(i);
                    self.reveal = true;
                }
            }
            _ => {}
        }
    }
}

/// Computer and Recent are places that are not folders of the disk.
pub(crate) fn pseudo_path(p: &Path) -> bool {
    fsops::is_computer(p) || places::is_recent(p) || places::tag_of(p).is_some()
}

/// What a place is called in a title or a tab.
pub(crate) fn place_title(p: &Path) -> String {
    if fsops::is_computer(p) {
        chebrium::i18n::tr("Computer").into_owned()
    } else if places::is_recent(p) {
        chebrium::i18n::tr("Recent Files").into_owned()
    } else if let Some(tag) = places::tag_of(p) {
        chebrium::i18n::trf("Tagged “{}”", &[tag.to_string()])
    } else if *p == fsops::home() {
        chebrium::i18n::tr("Home").into_owned()
    } else if *p == fsops::trash_path() {
        chebrium::i18n::tr("Trash").into_owned()
    } else {
        p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into())
    }
}

/// What was typed in the location field as a path: `~` is home, a relative path starts from the folder shown.
fn expand_path(typed: &str, cwd: &Path) -> PathBuf {
    let typed = typed.strip_prefix("file://").unwrap_or(typed);
    if typed == "~" {
        fsops::home()
    } else if let Some(rest) = typed.strip_prefix("~/") {
        fsops::home().join(rest)
    } else {
        cwd.join(typed)
    }
}

/// The desktop the window is on (programs started from here go there too).
pub(crate) fn socket() -> String {
    std::env::var("WAYLAND_DISPLAY").unwrap_or_default()
}

impl App for FilesApp {
    fn start(&mut self, waker: Waker) {
        let wake = waker.clone();
        fsops::watch_clipboard(move || wake.wake());
        self.icons.start(waker.clone());
        self.watch.start(waker.clone());
        self.previews.start(waker.clone());
        self.waker = Some(waker);
        // a search started before the waker was there (a test, a tab restored) is woken from now on
        if self.searching() {
            self.restart_search();
        }
    }

    fn tick(&mut self, host: &mut Host) {
        host.redraw |= fsops::clipboard_changed();
        self.poll_mount();
        if self.poll_jobs() || !self.jobs.is_empty() {
            host.redraw = true;
        }
        if self.take_search() || self.search.as_ref().is_some_and(|s| !s.done()) {
            host.redraw = true;
        }
        let ch = self.watch.take();
        if ch.prefs {
            let mut p = FilesPrefs::load();
            if let Some(v) = &mut self.gallery.saved {
                *v = std::mem::replace(&mut p.view, ViewMode::Gallery);
            }
            if p != self.prefs {
                let reorder = (p.view == ViewMode::Gallery) != (self.prefs.view == ViewMode::Gallery);
                let relist = (p.show_hidden, p.sort, p.sort_desc, p.dirs_first) != (self.prefs.show_hidden, self.prefs.sort, self.prefs.sort_desc, self.prefs.dirs_first);
                self.prefs = p;
                if relist {
                    self.reload();
                } else if reorder {
                    self.reorder();
                }
            }
        }
        // another program changed the folder (not while a name is being typed over one of its entries)
        if ch.dir && self.renaming.is_none() {
            self.reload();
            self.icons.forget();
        }
        if ch.mounts {
            self.devices = fsops::mounts();
            if self.computer() {
                self.reload();
            }
        }
        if ch.prefs {
            self.bookmarks = places::bookmarks();
        }
        if self.fm.gen != self.gen {
            self.changed();
        }
    }

    fn menus(&self) -> Vec<Menu> {
        actions::bar_menus(self)
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        host.redraw = true;
        self.command(id, host);
        host.quit |= self.done;
    }

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        host.redraw = true;
        self.key_inner(key, mods, host);
        host.quit |= self.done;
    }

    fn raw_key(&mut self, event: &chebrium::app::KeyEvent, mods: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        use chebrium::app::Keysym;
        if self.editing || self.menu.is_some() {
            return false;
        }
        let n = self.tabs.len();
        let done = match event.keysym {
            Keysym::Tab | Keysym::ISO_Left_Tab if mods.ctrl && n > 1 => {
                let back = mods.shift || event.keysym == Keysym::ISO_Left_Tab;
                self.switch_tab(if back { (self.tab + n - 1) % n } else { (self.tab + 1) % n });
                true
            }
            Keysym::F11 => {
                self.prefs.info_panel = !self.prefs.info_panel;
                self.save_prefs();
                true
            }
            Keysym::F3 => {
                self.toggle_quick();
                true
            }
            _ => false,
        };
        host.redraw |= done;
        done
    }

    fn raw_pointer(&mut self, event: &PointerEvt, _mods: &Modifiers, host: &mut Host) -> bool {
        match event.kind {
            // the right button opens the menu of what is under it
            PointerKind::Press { button: 0x111, .. } => {
                self.last_pointer = event.pos;
                self.context_menu(event.pos);
                host.redraw = true;
                true
            }
            // the middle one opens a folder or a place in a new tab, and closes a tab
            PointerKind::Press { button: 0x112, .. } => {
                if let Some((i, _)) = self.tab_rects.iter().find(|(_, r)| chebrium::ui::inside(event.pos, *r)).copied() {
                    self.close_tab(i, host);
                } else if let Some(i) = self.entry_at(event.pos).filter(|&i| self.at(i).is_dir) {
                    let p = self.at(i).path.clone();
                    self.tabs[self.tab] = self.snapshot();
                    self.tabs.insert(self.tab + 1, Tab { cwd: p, back: Vec::new(), forward: Vec::new(), sel: Vec::new(), scroll: 0.0, filter: String::new() });
                } else if let Some((p, _)) = self.place_rects.iter().find(|(_, r)| chebrium::ui::inside(event.pos, *r)).cloned() {
                    self.tabs[self.tab] = self.snapshot();
                    self.tabs.insert(self.tab + 1, Tab { cwd: p, back: Vec::new(), forward: Vec::new(), sel: Vec::new(), scroll: 0.0, filter: String::new() });
                } else {
                    return false;
                }
                host.redraw = true;
                true
            }
            _ => false,
        }
    }

    fn dropped(&mut self, files: Vec<PathBuf>, _text: String, host: &mut Host) {
        if files.is_empty() || self.chooser.is_some() {
            return;
        }
        let at = host.drag_over;
        self.drop_files(files, at, false);
        host.redraw = true;
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        if self.fm.gen != self.gen {
            self.changed();
        }
        self.poll_jobs();
        self.take_search();
        self.draw_window(ui, size, host);
        // a press on a row and a move: the selected files go out of the window as a drag
        if let Some(p) = &self.press {
            if !ui.held {
                self.press = None;
            } else if !host.dragging && (ui.mouse[0] - p.at[0]).hypot(ui.mouse[1] - p.at[1]) > 6.0 {
                let paths = self.press.take().map(|p| p.paths).unwrap_or_default();
                self.start_drag(paths, host);
            }
        }
        host.quit |= self.done;
    }
}

impl FilesApp {
    /// A press on a selected entry: dragging from here takes the selection along.
    pub fn pressed(&mut self, at: [f32; 2]) {
        if self.chooser.is_some() || self.computer() {
            return;
        }
        let paths: Vec<PathBuf> = self.selected_entries().iter().map(|e| e.path.clone()).collect();
        if !paths.is_empty() {
            self.press = Some(Press { at, paths });
        }
    }

    fn start_drag(&mut self, paths: Vec<PathBuf>, host: &mut Host) {
        let list: String = paths.iter().map(|p| fsops::uri_of(p) + "\r\n").collect();
        let bytes = std::sync::Arc::new(list.into_bytes());
        let make: std::sync::Arc<dyn Fn() -> Vec<u8> + Send + Sync> = std::sync::Arc::new(move || (*bytes).clone());
        // the first file's icon follows the pointer
        let icon = paths.first().and_then(|p| self.entries.iter().find(|e| &e.path == p).cloned()).and_then(|e| self.icons.get(&e, true)).map(|i| {
            let side = (48.0 * host.scale.max(1.0)).round() as u32;
            let small = image::imageops::resize(&*i.rgba, side, side, image::imageops::FilterType::Triangle);
            chebrium::app::DragIcon { rgba: small.into_raw(), w: side, h: side, scale: host.scale.max(1.0).round() as i32, hot: [24, 24] }
        });
        host.start_drag = Some(chebrium::app::DragOut { offers: vec![("text/uri-list".into(), make)], icon });
    }
}

/// how much wheel scrolling (in the units the window gets) is one notch
const NOTCH: f32 = 30.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (chooser, start) = Chooser::from_args(&args);
    // a file given instead of a folder (a "Show in folder" from another program): its folder opens with it selected
    // (`--select <path>` does the same for a folder too: `FileManager1.ShowItems`)
    let selected = args.iter().position(|a| a == "--select").and_then(|i| args.get(i + 1)).map(PathBuf::from).filter(|p| p.exists());
    let file = if chooser.is_none() { selected.or_else(|| args.iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).find(|p| p.is_file())) } else { None };
    let computer = chooser.is_none() && args.iter().any(|a| a == fsops::COMPUTER);
    let start = if computer { Some(PathBuf::from(fsops::COMPUTER)) } else { start };
    let start = start.or_else(|| file.as_ref().and_then(|f| f.parent().map(|d| d.to_path_buf()))).unwrap_or_else(fsops::home);
    let title = chooser.as_ref().map_or("Files".to_string(), |c| c.title.clone());
    let (w, h) = if chooser.is_some() { (880, 580) } else { (980, 620) };
    app::run(Config::new(&title, "memrium-files").size(w, h).min_size(640, 380).decorations(Decorations::Client), {
        let mut app = FilesApp::new(start, chooser);
        if let Some(f) = &file {
            app.select_path(&f.canonicalize().unwrap_or(f.clone()));
        }
        app
    });
}

#[cfg(test)]
mod tests;
