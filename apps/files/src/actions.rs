//! The menus of Files (the shell's menu bar and the right-click menu) and what their entries do. The ids are the ones the
//! desktop's icons use (`memrium_core::files::cmd`), plus a few of the window's own.

use crate::{FilesApp, Place};
use chebrium::app::Host;
use chebrium::appmenu::{Item, Menu};
use chebrium::popmenu::PopMenu;
use memrium_core::files::{cmd, FilesPrefs, ViewMode, PRESETS};
use memrium_core::fsops::{self, SortBy};
use memrium_core::menu::MenuItem;
use std::path::PathBuf;

pub const NEW_WINDOW: u32 = 500;
pub const FIND: u32 = 501;
pub const LOCATION: u32 = 502;
pub const ZOOM_IN: u32 = 503;
pub const ZOOM_OUT: u32 = 504;
pub const CLOSE: u32 = 505;
pub const OPEN_IN_NEW: u32 = 506;
pub const NEW_TAB: u32 = 507;
pub const OPEN_IN_TAB: u32 = 508;
pub const CLOSE_TAB: u32 = 509;
pub const QUICK_LOOK: u32 = 510;
pub const INFO_PANEL: u32 = 511;
pub const ADD_BOOKMARK: u32 = 512;
pub const REMOVE_BOOKMARK: u32 = 513;
pub const OPEN_WITH_OTHER: u32 = 514;
/// "Eject" of a removable drive in the sidebar
const EJECT_PLACE: u32 = 517;
/// "Open With" a program: this plus the index in `FilesApp::open_with`
pub const OPEN_WITH_BASE: u32 = 800;
/// the bookmarks in the Go menu
pub const BOOKMARK_BASE: u32 = 900;
/// "Folder Colour": this is the folder's own colour, this plus 1 + the index in `fsops::FOLDER_COLOURS` the others
pub const FOLDER_COLOUR_BASE: u32 = 1000;
/// "Create New…" of Assign Tags
pub const TAG_NEW: u32 = 1099;
/// "Assign Tags": this plus the index in `FilesApp::menu_tags` puts that tag on the selection or takes it off
pub const TAG_BASE: u32 = 1100;
/// how many tags the menu lists at most (their numbers end there)
const TAG_MENU_MAX: usize = 24;
/// "Other…" in the row of folder colours
pub const FOLDER_COLOUR_OTHER: u32 = 1090;
/// the colours in the row itself (the first of `fsops::FOLDER_COLOURS` by their names); the rest are on the card
const ROW_COLOURS: [&str; 6] = ["red", "orange", "yellow", "green", "violet", "pink"];

/// The tags there are: those in use and those of the selection, which may be another program's.
pub fn tag_list(used: &[String], sel: &[Vec<String>]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    // (the selection's first: they are never cut off)
    for t in sel.iter().flatten().chain(used) {
        if v.len() < TAG_MENU_MAX && !v.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            v.push(t.clone());
        }
    }
    v.sort_by_key(|t| (fsops::TAG_COLOURS.iter().position(|(n, _)| n.eq_ignore_ascii_case(t)).unwrap_or(99), t.to_lowercase()));
    v
}

/// "Create New…", then a box per tag: checked when every selected file has it, a dash when some do.
pub fn tag_items(list: &[String], sel: &[Vec<String>]) -> Vec<Item> {
    let mut v = vec![Item::new(TAG_NEW, "Create New…").icon("tag+plus")];
    if !list.is_empty() {
        v.push(Item::sep());
    }
    for (i, name) in list.iter().enumerate() {
        let have = sel.iter().filter(|t| t.iter().any(|t| t.to_lowercase() == name.to_lowercase())).count();
        v.push(Item::new(TAG_BASE + i as u32, name.clone()).icon("tag").swatch(fsops::tag_colour(name)).boxed(have > 0 && have == sel.len(), have > 0 && have < sel.len()));
    }
    v
}

/// The row of colours a folder can be given, the one the selected folders have ringed. A colour that is not in the row
/// but is theirs shows as one more squircle, left of "Other…".
fn folder_colour_row(sel: &[&fsops::Entry]) -> Item {
    let now: Vec<(Option<String>, Option<[f32; 3]>)> = sel.iter().map(|e| (fsops::folder_icon(&e.path).filter(|i| fsops::colour_of_icon(i).is_some()), fsops::folder_colour(&e.path))).collect();
    let all = |icon: Option<&str>| now.iter().all(|(n, c)| c.is_none() && n.as_deref() == icon);
    let mut v = vec![Item::new(FOLDER_COLOUR_BASE, "Default").swatch(fsops::FOLDER_BLUE).checked(all(None))];
    let mut extra = now.first().and_then(|(_, c)| *c).filter(|c| now.iter().all(|n| n.1 == Some(*c)));
    for (i, (name, label, c)) in fsops::FOLDER_COLOURS.iter().enumerate() {
        let on = all(Some(&format!("folder-{name}")));
        if ROW_COLOURS.contains(name) {
            v.push(Item::new(FOLDER_COLOUR_BASE + 1 + i as u32, *label).swatch(*c).checked(on));
        } else if on {
            extra = Some(*c);
        }
    }
    if let Some(c) = extra {
        v.push(Item::new(FOLDER_COLOUR_OTHER, "Other…").swatch(c).checked(true));
    }
    v.push(Item::new(FOLDER_COLOUR_OTHER, "Other…"));
    Item::row_of(v)
}

/// A program installed twice (two desktop files with one name) is listed once, the better ranked.
pub fn one_of_each(list: Vec<memrium_core::mimeapps::Handler>) -> Vec<memrium_core::mimeapps::Handler> {
    let mut seen = std::collections::HashSet::new();
    list.into_iter().filter(|h| seen.insert(h.name.trim().to_lowercase())).collect()
}

/// The shell's menu entry as one of the toolkit's.
pub fn item_of(m: &MenuItem) -> Item {
    if m.separator {
        return Item::sep();
    }
    let mut it = if m.sub.is_empty() { Item::new(m.id, m.label.clone()) } else { Item::parent(m.label.clone(), m.sub.iter().map(item_of).collect()) };
    it.key = m.shortcut.clone();
    it.enabled = m.enabled;
    it.checked = m.checked;
    it.danger = m.danger;
    if let Some(i) = m.icon {
        it.icon = i.into();
    }
    it
}

fn mi(id: u32, label: &str, icon: &'static str) -> Item {
    Item::new(id, label).icon(icon)
}

/// The "View" entries: how the folder is shown right now (mode, sorting, hidden files, zoom, filter).
fn view_items(a: &FilesApp) -> Vec<Item> {
    let p = &a.prefs;
    vec![
        Item::parent("View mode", vec![Item::new(cmd::VIEW_ICONS, "Icons").key("Ctrl+1").checked(p.view == ViewMode::Icons), Item::new(cmd::VIEW_DETAILS, "Details").key("Ctrl+2").checked(p.view == ViewMode::Details), Item::new(cmd::VIEW_COMPACT, "Compact").key("Ctrl+3").checked(p.view == ViewMode::Compact), Item::new(cmd::VIEW_GALLERY, "Gallery").key("Ctrl+4").checked(p.view == ViewMode::Gallery)]),
        Item::parent(
            "Sort by",
            vec![
                Item::new(cmd::SORT_NAME, "Name").checked(p.sort == SortBy::Name),
                Item::new(cmd::SORT_SIZE, "Size").checked(p.sort == SortBy::Size),
                Item::new(cmd::SORT_DATE, "Date modified").checked(p.sort == SortBy::Modified),
                Item::new(cmd::SORT_KIND, "Type").checked(p.sort == SortBy::Kind),
                Item::sep(),
                Item::new(cmd::SORT_DESC, "Descending").checked(p.sort_desc),
                Item::new(cmd::DIRS_FIRST, "Folders first").checked(p.dirs_first),
            ],
        ),
        Item::new(cmd::HIDDEN, "Show hidden files").key("Ctrl+H").checked(p.show_hidden),
        Item::sep(),
        Item::new(ZOOM_IN, "Zoom In").key("Ctrl++"),
        Item::new(ZOOM_OUT, "Zoom Out").key("Ctrl+-"),
        Item::sep(),
        Item::new(QUICK_LOOK, "Quick Look").key("Space"),
        Item::new(INFO_PANEL, "Information Panel").key("F11").checked(p.info_panel),
        Item::sep(),
        Item::new(FIND, "Search…").key("Ctrl+F"),
        Item::new(cmd::REFRESH, "Refresh").key("F5"),
    ]
}

/// The file manager's own settings: the look of the window (kept between runs), with the presets.
fn settings_items(a: &FilesApp) -> Vec<Item> {
    let p = &a.prefs;
    vec![
        Item::parent("Preset", PRESETS.iter().enumerate().map(|(i, n)| Item::new(cmd::PRESET_BASE + i as u32, *n).checked(p.preset == *n)).collect()),
        Item::sep(),
        Item::parent("Icon size", vec![Item::new(cmd::ICON_SMALL, "Small").checked(p.icon_size < 56.0), Item::new(cmd::ICON_MEDIUM, "Medium").checked((56.0..80.0).contains(&p.icon_size)), Item::new(cmd::ICON_LARGE, "Large").checked(p.icon_size >= 80.0)]),
        Item::parent("Columns", vec![Item::new(cmd::COL_KIND, "Type").checked(p.col_kind), Item::new(cmd::COL_SIZE, "Size").checked(p.col_size), Item::new(cmd::COL_DATE, "Date modified").checked(p.col_date)]),
        Item::sep(),
        Item::new(cmd::SIDEBAR, "Sidebar").checked(p.sidebar),
        Item::new(cmd::STATUSBAR, "Status bar").checked(p.status_bar),
        Item::new(cmd::LABELS, "Labelled toolbar").checked(p.toolbar_labels),
        Item::new(cmd::PATH_CRUMBS, "Breadcrumb path").checked(p.path_style == memrium_core::files::PathStyle::Breadcrumb),
        Item::new(cmd::SEL_ROUNDED, "Rounded selection").checked(!p.selection_row),
    ]
}

/// The menus of the shell's bar for this window.
pub fn bar_menus(a: &FilesApp) -> Vec<Menu> {
    if a.chooser.is_some() {
        return vec![Menu::new("View", view_items(a)), Menu::new("Settings", settings_items(a))];
    }
    let one = a.sel.len() == 1;
    let some = !a.sel.is_empty();
    let go_place = |ps: &[Place], base: u32| -> Vec<Item> { ps.iter().enumerate().map(|(i, p)| mi(base + i as u32, p.name, p.icon)).collect() };
    let mut go = vec![mi(cmd::G_BACK, "Back", "arrow-left").key("Alt+←").enabled(a.can_back()), mi(cmd::G_FWD, "Forward", "arrow-right").key("Alt+→").enabled(a.can_forward()), mi(cmd::G_UP, "Enclosing Folder", "arrow-up").key("Alt+↑").enabled(a.can_up()), Item::sep()];
    go.extend(go_place(&a.places, 600));
    go.extend(a.bookmarks.iter().enumerate().map(|(i, b)| Item::new(BOOKMARK_BASE + i as u32, b.label.clone()).icon("bookmark")));
    go.push(Item::sep());
    go.extend(go_place(&a.system, 700));
    go.push(Item::sep());
    go.push(mi(LOCATION, "Go to Folder…", "folder-open").key("Ctrl+L"));
    go.push(mi(cmd::CONNECT_SERVER, "Connect to Server…", "server"));
    vec![
        Menu::new(
            "File",
            vec![
                mi(NEW_WINDOW, "New Window", "folder").key("Ctrl+N"),
                mi(NEW_TAB, "New Tab", "plus").key("Ctrl+T"),
                mi(cmd::NEW_FOLDER, "New Folder", "folder-plus").key("Ctrl+Shift+N").enabled(!a.pseudo()),
                mi(cmd::NEW_FILE, "New Text File", "file-plus").enabled(!a.pseudo()),
                Item::sep(),
                Item::new(cmd::OPEN, "Open").key("Enter").enabled(one),
                Item::new(cmd::RENAME, "Rename").key("F2").enabled(one),
                Item::new(cmd::TRASH, "Move to Trash").key("Delete").enabled(some && !a.in_trash()),
                Item::new(cmd::PROPERTIES, "Properties").key("Ctrl+I").enabled(one),
                mi(cmd::TERMINAL, "Open Terminal here", "terminal").enabled(!a.pseudo()),
                Item::sep(),
                Item::new(CLOSE_TAB, "Close Tab").key("Ctrl+W").enabled(a.tabs.len() > 1),
                Item::new(CLOSE, "Close Window").key("Ctrl+Q"),
            ],
        ),
        Menu::new(
            "Edit",
            vec![
                Item::new(cmd::UNDO, "Undo").key("Ctrl+Z").enabled(a.fm.can_undo()),
                Item::sep(),
                Item::new(cmd::CUT, "Cut").key("Ctrl+X").enabled(some),
                Item::new(cmd::COPY, "Copy").key("Ctrl+C").enabled(some),
                Item::new(cmd::PASTE, "Paste").key("Ctrl+V").enabled(!a.pseudo() && a.fm.can_paste()),
                Item::new(cmd::COPY_PATH, "Copy Path").enabled(one),
                Item::sep(),
                Item::new(cmd::SELECT_ALL, "Select All").key("Ctrl+A"),
            ],
        ),
        Menu::new("View", view_items(a)),
        Menu::new("Go", go),
        Menu::new("Settings", settings_items(a)),
    ]
}

impl FilesApp {
    /// The menu of what is under the pointer: an entry (or the selection), the empty part of the list, or a place.
    pub fn context_menu(&mut self, at: [f32; 2]) {
        if self.props.is_some() {
            return;
        }
        let items = if let Some(i) = self.entry_at(at) {
            let path = self.at(i).path.clone();
            if !self.sel.contains(&path) {
                self.select_only(i);
            }
            self.prepare_open_with();
            let have: Vec<Vec<String>> = self.selected_entries().iter().map(|e| fsops::tags_of(&e.path)).collect();
            self.tags_used = fsops::tagged(None).1;
            self.menu_tags = tag_list(&self.tags_used, &have);
            self.entry_menu()
        } else if chebrium::ui::inside(at, self.list_rect) {
            self.sel.clear();
            self.background_menu()
        } else if let Some((path, _)) = self.place_rects.iter().find(|(_, r)| chebrium::ui::inside(at, *r)).cloned() {
            let items = self.place_menu(path.clone());
            self.menu_place = Some(path);
            items
        } else {
            return;
        };
        if self.chooser.is_some() && items.is_empty() {
            return;
        }
        self.menu = Some(PopMenu::new(at, items));
    }

    fn place_menu(&self, path: PathBuf) -> Vec<Item> {
        let mut v = vec![mi(OPEN_IN_TAB, "Open in New Tab", "plus"), mi(OPEN_IN_NEW, "Open in New Window", "folder")];
        if self.bookmarks.iter().any(|b| b.path == path) {
            v.push(Item::sep());
            v.push(mi(REMOVE_BOOKMARK, "Remove from Places", "bookmark"));
        }
        if fsops::is_removable(&path) {
            v.push(Item::sep());
            v.push(mi(EJECT_PLACE, "Eject", "upload"));
        }
        if path == fsops::trash_path() {
            v.push(Item::sep());
            v.push(mi(cmd::EMPTY_TRASH, "Empty Trash", "trash-2").danger());
        }
        v
    }

    fn background_menu(&self) -> Vec<Item> {
        let c = self.pseudo();
        let mut v = Vec::new();
        if self.computer() {
            v.push(mi(cmd::CONNECT_SERVER, "Connect to Server…", "server"));
            v.push(Item::sep());
        } else if !c {
            v.push(Item::parent("Create New", vec![mi(cmd::NEW_FOLDER, "Folder", "folder-plus").key("Ctrl+Shift+N"), mi(cmd::NEW_FILE, "Text file", "file-text")]).icon("file-plus"));
            v.push(mi(cmd::PASTE, self.fm.paste_label(), "clipboard-paste").key("Ctrl+V").enabled(self.fm.can_paste()));
            v.push(mi(cmd::UNDO, "Undo", "undo-2").key("Ctrl+Z").enabled(self.fm.can_undo()));
            v.push(Item::sep());
        }
        v.push(Item::new(cmd::SELECT_ALL, "Select all").key("Ctrl+A"));
        v.push(mi(cmd::REFRESH, "Refresh", "refresh-cw").key("F5"));
        if self.in_trash() {
            v.push(mi(cmd::EMPTY_TRASH, "Empty Trash", "trash-2").danger());
        }
        v.push(Item::sep());
        v.extend(view_items(self));
        v.push(Item::parent("Settings", settings_items(self)).icon("settings"));
        if !c {
            v.push(Item::sep());
            v.push(mi(ADD_BOOKMARK, "Add to Places", "bookmark"));
            v.push(mi(cmd::TERMINAL, "Open Terminal here", "terminal"));
        }
        v
    }

    /// The programs that open the selected files (all of one type, or the first file's), for the Open With menu.
    fn prepare_open_with(&mut self) {
        let sel = self.selected_entries();
        self.open_with = match sel.first() {
            Some(e) if !e.is_dir => {
                let mime = memrium_core::mimeapps::mime_of(&e.path);
                one_of_each(memrium_core::mimeapps::handlers_for(&mime)).into_iter().take(8).collect()
            }
            _ => Vec::new(),
        };
    }

    /// Open the Open With picker for the selected files.
    pub fn open_picker(&mut self) {
        let files: Vec<PathBuf> = self.selected_entries().iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
        let Some(first) = files.first() else { return };
        let mime = memrium_core::mimeapps::mime_of(first);
        let list = one_of_each(memrium_core::mimeapps::handlers_for(&mime));
        let all = list.is_empty();
        let mut p = crate::Picker { files, mime, list, chosen: 0, always: false, all, scroll: 0.0 };
        if all {
            p.list = all_programs();
        }
        self.picker = Some(p);
    }

    /// The picker's choice: start the program, and make it the default when asked.
    pub fn picker_open(&mut self) {
        let Some(p) = self.picker.take() else { return };
        let Some(h) = p.list.get(p.chosen) else { return };
        if p.always {
            if let Err(e) = memrium_core::mimeapps::set_default(&p.mime, &h.id) {
                self.fm.note = chebrium::i18n::trf("Could not save the choice: {}", &[e.to_string()]);
            }
        }
        if let Err(e) = memrium_core::mimeapps::open_with(h, &p.files, &crate::socket()) {
            self.fm.note = chebrium::i18n::trf("{} did not start: {}", &[h.name.clone(), e.to_string()]);
        }
    }

    fn entry_menu(&self) -> Vec<Item> {
        let sel = self.selected_entries();
        let one = sel.len() == 1;
        let in_trash = self.in_trash();
        let paths: Vec<PathBuf> = sel.iter().map(|e| e.path.clone()).collect();
        let mut v = vec![mi(cmd::OPEN, "Open", "external-link").key("Enter").enabled(one)];
        if one && sel[0].is_dir && !self.pseudo_entry() {
            v.push(mi(OPEN_IN_TAB, "Open in New Tab", "plus"));
        }
        if sel.iter().any(|e| !e.is_dir) {
            // (the glyph until the program's own icon is there, see `menu_pictures`)
            let mut sub: Vec<Item> = self.open_with.iter().enumerate().map(|(i, h)| mi(OPEN_WITH_BASE + i as u32, &h.name, "app-window")).collect();
            if !sub.is_empty() {
                sub.push(Item::sep());
            }
            sub.push(Item::new(OPEN_WITH_OTHER, "Other Application…"));
            v.push(Item::parent("Open With", sub).icon("app-window"));
        }
        v.push(mi(QUICK_LOOK, "Quick Look", "eye").key("Space").enabled(one));
        v.push(Item::sep());
        v.push(mi(cmd::CUT, "Cut", "scissors").key("Ctrl+X"));
        v.push(mi(cmd::COPY, "Copy", "copy").key("Ctrl+C"));
        v.push(mi(cmd::PASTE, self.fm.paste_label(), "clipboard-paste").key("Ctrl+V").enabled(self.fm.can_paste() && one && sel[0].is_dir));
        v.push(Item::sep());
        v.push(mi(cmd::RENAME, "Rename…", "pencil").key("F2").enabled(one));
        if in_trash {
            v.push(mi(cmd::DELETE_FOREVER, "Delete permanently", "trash-2").danger());
        } else {
            v.push(mi(cmd::TRASH, "Move to Trash", "trash-2").key("Delete").danger());
        }
        if let Some(m) = fsops::quick_edit_menu(&paths, cmd::CONVERT_BASE) {
            v.push(item_of(&m));
        }
        if one && memrium_core::archive::is_archive(&sel[0].path) {
            v.push(mi(cmd::EXTRACT_HERE, "Extract here", "file-archive"));
        }
        if one && self.computer() && fsops::is_network_path(&sel[0].path) {
            v.push(Item::sep());
            v.push(mi(cmd::DISCONNECT, "Disconnect", "x"));
        }
        if one && self.computer() && fsops::is_removable(&sel[0].path) {
            v.push(Item::sep());
            v.push(mi(cmd::DISCONNECT, "Eject", "upload"));
        }
        if !in_trash {
            v.push(mi(cmd::COMPRESS, "Compress…", "file-archive"));
        }
        v.push(Item::sep());
        if self.mixed() && one {
            v.push(mi(cmd::G_UP, "Show in Folder", "folder-open"));
        }
        if one && sel[0].is_dir && !self.bookmarks.iter().any(|b| b.path == sel[0].path) {
            v.push(mi(ADD_BOOKMARK, "Add to Places", "bookmark"));
        }
        if !in_trash && !self.pseudo_entry() {
            let have: Vec<Vec<String>> = sel.iter().map(|e| fsops::tags_of(&e.path)).collect();
            v.push(Item::parent("Assign Tags", tag_items(&self.menu_tags, &have)).icon("tag"));
        }
        if !in_trash && !self.pseudo_entry() && sel.iter().all(|e| e.is_dir) {
            v.push(folder_colour_row(&sel));
            v.push(Item::sep());
        }
        v.push(Item::new(cmd::COPY_PATH, "Copy path").enabled(one));
        v.push(mi(cmd::PROPERTIES, "Properties", "info").key("Ctrl+I").enabled(one));
        v
    }

    /// The menu was opened over the Computer view (its entries are disks, not files of a folder).
    fn pseudo_entry(&self) -> bool {
        self.computer()
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected_entries().iter().map(|e| e.path.clone()).collect()
    }

    /// Start one of our programs on the same desktop.
    fn own(&self, program: &str, args: Vec<String>) {
        fsops::spawn_own(program, &args, &crate::socket());
    }

    /// Do what menu entry or key `id` says.
    pub fn command(&mut self, id: u32, host: &mut Host) {
        let mut prefs = true;
        let paths = self.selected_paths();
        let one = paths.first().cloned().filter(|_| paths.len() == 1);
        match id {
            cmd::OPEN => {
                if let Some(i) = one.and_then(|p| self.shown.iter().position(|&k| self.entries_path(k) == p)) {
                    self.open(i);
                }
            }
            cmd::CUT | cmd::COPY if !paths.is_empty() => self.fm.set_clip(paths, id == cmd::CUT),
            // in the dialog that opens files, what is on the clipboard is the answer
            cmd::PASTE if self.chooser.as_ref().is_some_and(|c| c.mode == crate::chooser::Mode::Open) => self.paste_choose(),
            cmd::PASTE if !self.pseudo() && self.fm.pending_data().is_some() => {
                let dir = match self.selected_entries().as_slice() {
                    [e] if e.is_dir => e.path.clone(),
                    _ => self.cwd.clone(),
                };
                if let Some(p) = self.fm.paste_data(&dir) {
                    self.changed();
                    self.select_path(&p);
                }
            }
            cmd::PASTE if !self.pseudo() => {
                let dir = match self.selected_entries().as_slice() {
                    [e] if e.is_dir => e.path.clone(),
                    _ => self.cwd.clone(),
                };
                let (files, cut) = self.fm.take_paste();
                self.start_job(if cut { crate::jobs::Op::Move } else { crate::jobs::Op::Copy }, files, dir);
            }
            cmd::RENAME if one.is_some() => self.want_rename = true,
            cmd::TRASH if !paths.is_empty() => {
                self.fm.trash_all(&paths);
                self.sel.clear();
                self.cursor = None;
                self.changed();
            }
            cmd::DELETE_FOREVER => {
                for p in &paths {
                    if let Err(e) = fsops::delete_forever(p) {
                        self.fm.note = chebrium::i18n::trf("Could not delete: {}", &[e.to_string()]);
                    }
                }
                self.sel.clear();
                self.fm.gen += 1;
            }
            cmd::EMPTY_TRASH => {
                fsops::empty_trash();
                self.fm.gen += 1;
            }
            cmd::NEW_FOLDER | cmd::NEW_FILE if !self.pseudo() && !self.searching() => {
                let dir = self.cwd.clone();
                let made = if id == cmd::NEW_FOLDER { self.fm.new_folder(&dir) } else { self.fm.new_file(&dir) };
                if let Some(p) = made {
                    self.changed();
                    self.select_path(&p);
                    self.want_rename = true;
                }
            }
            cmd::UNDO => {
                self.fm.undo_last();
                self.changed();
            }
            cmd::REFRESH => {
                self.reload();
                self.icons.forget();
            }
            cmd::SELECT_ALL => self.select_all(),
            cmd::RENAME_CONVERT | cmd::RENAME_ONLY => self.finish_convert(id == cmd::RENAME_CONVERT),
            n if (cmd::CONVERT_BASE..cmd::CONVERT_BASE + fsops::CONVERT_TO.len() as u32).contains(&n) => {
                self.fm.note = fsops::convert_all(&paths, fsops::CONVERT_TO[(n - cmd::CONVERT_BASE) as usize].1);
                self.changed();
            }
            cmd::ROTATE_LEFT | cmd::ROTATE_RIGHT => {
                self.fm.note = fsops::rotate_all(&paths, id == cmd::ROTATE_RIGHT);
                self.icons.forget();
                self.changed();
            }
            cmd::CONVERT_MORE => self.own("memrium_convert", paths.iter().map(|p| p.to_string_lossy().to_string()).collect()),
            cmd::EXTRACT_HERE | cmd::COMPRESS => {
                let mut args = vec![if id == cmd::EXTRACT_HERE { "--extract" } else { "--compress" }.to_string()];
                args.extend(paths.iter().map(|p| p.to_string_lossy().to_string()));
                self.own("memrium_archive", args);
            }
            cmd::CONNECT_SERVER => self.want_location = Some("smb://".into()),
            cmd::DISCONNECT => {
                if let Some(p) = one {
                    self.fm.note = match fsops::disconnect(&p) {
                        Ok(()) => chebrium::i18n::trf("Disconnected {}", &[p.display().to_string()]),
                        Err(e) => chebrium::i18n::trf("Could not disconnect: {}", &[e]),
                    };
                    self.reload();
                }
            }
            cmd::TERMINAL => {
                let mut c = std::process::Command::new(fsops::own_program("memrium_term"));
                c.current_dir(&self.cwd).env("WAYLAND_DISPLAY", crate::socket()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                if let Err(e) = c.spawn() {
                    self.fm.note = chebrium::i18n::trf("No terminal: {}", &[e.to_string()]);
                }
            }
            cmd::COPY_PATH => {
                if let Some(p) = one {
                    host.copy = Some(p.to_string_lossy().to_string());
                    self.fm.note = chebrium::i18n::trf("Path copied: {}", &[p.display().to_string()]);
                }
            }
            cmd::PROPERTIES => {
                // the window of its own (`memrium_props`) when it is installed beside us, else the card in this window
                let program = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("memrium_props"))).filter(|p| p.exists());
                match (program, one.clone().filter(|p| !crate::pseudo_path(p))) {
                    (Some(program), Some(path)) => {
                        let _ = std::process::Command::new(program).arg(&path).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|mut c| std::thread::spawn(move || {
                            let _ = c.wait();
                        }));
                    }
                    (_, one) => self.props = one.and_then(|p| self.entry_of(&p)),
                }
            }
            cmd::G_BACK => self.go_back(),
            cmd::G_FWD => self.go_forward(),
            cmd::G_UP if self.mixed() => {
                // a search result or a recent file: its own folder, with it selected
                if let Some(p) = one {
                    if let Some(dir) = p.parent() {
                        self.go(dir.to_path_buf());
                        self.select_path(&p);
                    }
                } else {
                    self.go_up();
                }
            }
            cmd::G_UP => self.go_up(),
            NEW_TAB => self.new_tab(self.cwd.clone()),
            CLOSE_TAB => self.close_tab(self.tab, host),
            OPEN_IN_TAB => {
                let p = self.menu_place.take().or_else(|| one.clone().filter(|p| p.is_dir())).unwrap_or_else(|| self.cwd.clone());
                self.new_tab(p);
            }
            QUICK_LOOK => self.toggle_quick(),
            INFO_PANEL => self.prefs.info_panel = !self.prefs.info_panel,
            ADD_BOOKMARK => {
                let dir = one.clone().filter(|p| p.is_dir()).unwrap_or_else(|| self.cwd.clone());
                if let Err(e) = crate::places::add_bookmark(&dir) {
                    self.fm.note = chebrium::i18n::trf("Could not add the bookmark: {}", &[e.to_string()]);
                }
                self.bookmarks = crate::places::bookmarks();
                prefs = false;
            }
            EJECT_PLACE => {
                if let Some(p) = self.menu_place.take() {
                    // nothing of ours may stay inside it
                    if self.cwd.starts_with(&p) {
                        self.go(crate::fsops::home());
                    }
                    self.fm.note = match fsops::eject(&p) {
                        Ok(()) => chebrium::i18n::trf("Ejected {}", &[p.display().to_string()]),
                        Err(e) => chebrium::i18n::trf("Could not eject: {}", &[e]),
                    };
                    self.devices = fsops::mounts();
                }
                prefs = false;
            }
            REMOVE_BOOKMARK => {
                if let Some(p) = self.menu_place.take() {
                    let _ = crate::places::remove_bookmark(&p);
                }
                self.bookmarks = crate::places::bookmarks();
                prefs = false;
            }
            OPEN_WITH_OTHER => {
                self.open_picker();
                prefs = false;
            }
            n if (OPEN_WITH_BASE..OPEN_WITH_BASE + self.open_with.len() as u32).contains(&n) => {
                let h = self.open_with[(n - OPEN_WITH_BASE) as usize].clone();
                let files: Vec<PathBuf> = paths.iter().filter(|p| !p.is_dir()).cloned().collect();
                if let Err(e) = memrium_core::mimeapps::open_with(&h, &files, &crate::socket()) {
                    self.fm.note = chebrium::i18n::trf("{} did not start: {}", &[h.name.clone(), e.to_string()]);
                }
                prefs = false;
            }
            TAG_NEW => {
                self.tag_new = Some(crate::cards::NewTag::new(paths.clone()));
                prefs = false;
            }
            n if (TAG_BASE..TAG_BASE + self.menu_tags.len() as u32).contains(&n) => {
                let tag = self.menu_tags[(n - TAG_BASE) as usize].clone();
                let has = |p: &PathBuf| fsops::tags_of(p).iter().any(|t| t.to_lowercase() == tag.to_lowercase());
                // on all of them already: taken off; else put on those without it
                let on = paths.is_empty() || !paths.iter().all(has);
                self.put_tag(&paths, &tag, on);
                prefs = false;
            }
            FOLDER_COLOUR_OTHER => {
                let dirs: Vec<PathBuf> = paths.iter().filter(|p| p.is_dir()).cloned().collect();
                self.colour_pick = Some(crate::cards::ColourPick::new(dirs));
                prefs = false;
            }
            n if (FOLDER_COLOUR_BASE..=FOLDER_COLOUR_BASE + fsops::FOLDER_COLOURS.len() as u32).contains(&n) => {
                let icon = (n > FOLDER_COLOUR_BASE).then(|| format!("folder-{}", fsops::FOLDER_COLOURS[(n - FOLDER_COLOUR_BASE - 1) as usize].0));
                for p in paths.iter().filter(|p| p.is_dir()) {
                    if let Err(e) = fsops::set_folder_paint(p, icon.as_deref()) {
                        self.fm.note = chebrium::i18n::trf("Could not change the colour: {}", &[e.to_string()]);
                    }
                }
                // (writing `.directory` changed the folder's time: listed again, a folder of photos is drawn anew in its colour)
                self.reload();
                self.icons.forget();
                prefs = false;
            }
            n if (BOOKMARK_BASE..BOOKMARK_BASE + self.bookmarks.len() as u32).contains(&n) => {
                self.go(self.bookmarks[(n - BOOKMARK_BASE) as usize].path.clone());
                prefs = false;
            }
            NEW_WINDOW => self.own("memrium_files", vec![self.cwd.to_string_lossy().to_string()]),
            OPEN_IN_NEW => {
                let p = self.menu_place.take().unwrap_or_else(|| self.cwd.clone());
                self.own("memrium_files", vec![p.to_string_lossy().to_string()]);
            }
            CLOSE => host.quit = true,
            FIND => {
                self.filter_open = true;
                self.want_filter = true;
                prefs = false;
            }
            LOCATION => self.want_location = Some(self.cwd.to_string_lossy().to_string()),
            ZOOM_IN | ZOOM_OUT => {
                let d = if id == ZOOM_IN { 1.0 } else { -1.0 };
                if self.prefs.view == ViewMode::Gallery {
                    // bigger tiles are fewer a row
                    let cols = self.prefs.gallery_cols as i32 - d as i32;
                    self.prefs.gallery_cols = cols.clamp(crate::gallery::MIN_COLS as i32, crate::gallery::MAX_COLS as i32) as u32;
                } else if self.prefs.view == ViewMode::Icons {
                    self.prefs.icon_size = (self.prefs.icon_size + 8.0 * d).clamp(40.0, 128.0);
                } else {
                    self.prefs.row_h = (self.prefs.row_h + 2.0 * d).clamp(24.0, 44.0);
                }
            }
            n if (600..600 + self.places.len() as u32).contains(&n) => {
                self.go(self.places[(n - 600) as usize].path.clone());
                prefs = false;
            }
            n if (700..700 + self.system.len() as u32).contains(&n) => {
                self.go(self.system[(n - 700) as usize].path.clone());
                prefs = false;
            }
            cmd::VIEW_ICONS => self.set_view(ViewMode::Icons),
            cmd::VIEW_DETAILS => self.set_view(ViewMode::Details),
            cmd::VIEW_COMPACT => self.set_view(ViewMode::Compact),
            cmd::VIEW_GALLERY => self.set_view(ViewMode::Gallery),
            cmd::SORT_NAME | cmd::SORT_SIZE | cmd::SORT_DATE | cmd::SORT_KIND => {
                self.sort_by(match id {
                    cmd::SORT_NAME => SortBy::Name,
                    cmd::SORT_SIZE => SortBy::Size,
                    cmd::SORT_DATE => SortBy::Modified,
                    _ => SortBy::Kind,
                });
            }
            cmd::SORT_DESC => {
                self.prefs.sort_desc = !self.prefs.sort_desc;
                self.reload();
            }
            cmd::DIRS_FIRST => {
                self.prefs.dirs_first = !self.prefs.dirs_first;
                self.reload();
            }
            cmd::HIDDEN => {
                self.prefs.show_hidden = !self.prefs.show_hidden;
                self.reload();
            }
            cmd::SIDEBAR => self.prefs.sidebar = !self.prefs.sidebar,
            cmd::STATUSBAR => self.prefs.status_bar = !self.prefs.status_bar,
            cmd::LABELS => self.prefs.toolbar_labels = !self.prefs.toolbar_labels,
            cmd::PATH_CRUMBS => {
                use memrium_core::files::PathStyle::*;
                self.prefs.path_style = if self.prefs.path_style == Breadcrumb { Address } else { Breadcrumb };
            }
            cmd::SEL_ROUNDED => self.prefs.selection_row = !self.prefs.selection_row,
            cmd::COL_SIZE => self.prefs.col_size = !self.prefs.col_size,
            cmd::COL_DATE => self.prefs.col_date = !self.prefs.col_date,
            cmd::COL_KIND => self.prefs.col_kind = !self.prefs.col_kind,
            cmd::ICON_SMALL => self.prefs.icon_size = 48.0,
            cmd::ICON_MEDIUM => self.prefs.icon_size = 64.0,
            cmd::ICON_LARGE => self.prefs.icon_size = 96.0,
            n if (cmd::PRESET_BASE..cmd::PRESET_BASE + PRESETS.len() as u32).contains(&n) => {
                let hidden = self.prefs.show_hidden;
                self.prefs = FilesPrefs::preset(PRESETS[(n - cmd::PRESET_BASE) as usize]);
                self.prefs.show_hidden = hidden;
                self.gallery.saved = None;
                self.reload();
            }
            _ => prefs = false,
        }
        if prefs {
            self.save_prefs();
        }
        host.redraw = true;
    }

    fn entries_path(&self, k: usize) -> PathBuf {
        self.entries[k].path.clone()
    }

    fn entry_of(&self, p: &PathBuf) -> Option<memrium_core::fsops::Entry> {
        self.entries.iter().find(|e| &e.path == p).cloned()
    }

    fn take_convert(&mut self) -> Option<(PathBuf, String)> {
        self.pending_convert.take()
    }

    fn finish_convert(&mut self, convert: bool) {
        let Some((from, name)) = self.take_convert() else { return };
        if convert {
            self.fm.note = match fsops::convert_image_to(&from, &name) {
                Ok(to) => {
                    self.changed();
                    self.select_path(&to);
                    chebrium::i18n::trf("Converted to {}; the original is kept", &[name])
                }
                Err(e) => chebrium::i18n::trf("Could not convert: {}", &[e]),
            };
        } else if let Some(to) = self.fm.rename(&from, &name) {
            self.changed();
            self.select_path(&to);
        }
    }

    pub fn sort_by(&mut self, by: SortBy) {
        if self.prefs.sort == by {
            self.prefs.sort_desc = !self.prefs.sort_desc;
        } else {
            self.prefs.sort = by;
            self.prefs.sort_desc = false;
        }
        self.reload();
    }
}

/// Every program, for "show all programs" in the Open With picker (the ones without a file type take the files at the
/// end of their command line).
pub fn all_programs() -> Vec<memrium_core::mimeapps::Handler> {
    let mut v: Vec<memrium_core::mimeapps::Handler> = memrium_core::apps::scan()
        .into_iter()
        .filter(|a| !a.exec.is_empty())
        .map(|a| memrium_core::mimeapps::Handler { id: a.id, name: a.name, icon: a.icon, exec: a.exec, terminal: a.terminal, mimes: Vec::new(), hidden: false })
        .collect();
    v.sort_by_key(|h| h.name.to_lowercase());
    v
}

/// The View entries, for the Dolphin look's ≡ menu.
pub fn view_menu(a: &FilesApp) -> Vec<Item> {
    view_items(a)
}

/// The Settings entries, for the Dolphin look's ≡ menu.
pub fn settings_menu(a: &FilesApp) -> Vec<Item> {
    settings_items(a)
}
