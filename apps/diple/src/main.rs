//! Memrium Diple: a text editor. Text first (a wide quiet column of words that wraps, in the desktop's font), code
//! second (the same window in the monospace face, with line numbers and colour). Tabs, find and replace, go to line, undo
//! that groups a word, unsaved text kept as a draft so nothing is lost when a window is closed or the machine stops.
//!
//! `buffer` holds the text and its history, `view` lays lines out in rows, `lang` colours code, `files` reads, writes and
//! asks the desktop for a file. This file is the window.

mod buffer;
mod files;
mod lang;
mod view;

use buffer::{Doc, Pos};
use chebrium::input::Key;
use chebrium::app::{self, App, Config, Decorations, Host, KeyEvent, Keysym, Modifiers, PointerEvt, PointerKind, Waker};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::design;
use chebrium::draw::Align;
use chebrium::popmenu::{self, Outcome, PopMenu};
use chebrium::tabs::{CloseButton, Overflow, Shape, Side, TabEvent, TabSpec, TabStrip, TabStyle};
use chebrium::ui::{inside, Cursor, Ui};
use chebrium::widgets;
use files::{Dialog, Draft, Settings};
use lang::{Lang, Tok};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use view::{Face, Layout};

const TOP_H: f32 = 46.0;
const STATUS_H: f32 = 30.0;
const FIND_H: f32 = 46.0;
const PAD: f32 = 20.0;
/// how wide a column of prose runs, however wide the window is
const COLUMN: f32 = 840.0;
const ZOOM: (f32, f32) = (0.6, 3.0);
const DRAFT_AFTER: Duration = Duration::from_millis(1800);

// ---- the commands of the menus (and of the keys)
const NEW: u32 = 1;
const OPEN: u32 = 2;
const SAVE: u32 = 3;
const SAVE_AS: u32 = 4;
const CLOSE: u32 = 5;
const QUIT: u32 = 6;
const UNDO: u32 = 10;
const REDO: u32 = 11;
const CUT: u32 = 12;
const COPY: u32 = 13;
const PASTE: u32 = 14;
const SELECT_ALL: u32 = 15;
const FIND: u32 = 16;
const REPLACE: u32 = 17;
const GOTO: u32 = 18;
const DUPLICATE: u32 = 19;
const DELETE_LINE: u32 = 20;
const MOVE_UP: u32 = 21;
const MOVE_DOWN: u32 = 22;
const INDENT: u32 = 23;
const OUTDENT: u32 = 24;
const WRAP: u32 = 30;
const NUMBERS: u32 = 31;
const FONT_AUTO: u32 = 32;
const FONT_PROSE: u32 = 33;
const FONT_MONO: u32 = 34;
const ZOOM_IN: u32 = 35;
const ZOOM_OUT: u32 = 36;
const ZOOM_RESET: u32 = 37;
const NEXT_TAB: u32 = 38;
const PREV_TAB: u32 = 39;
const CLOSE_OTHERS: u32 = 40;
const TAB_SHAPE: u32 = 50; // 50..=53
const TAB_CLOSE: u32 = 54; // 54..=57
const TAB_ICONS: u32 = 58;
const TAB_SEPARATORS: u32 = 59;
const TAB_FEET: u32 = 60;
const TAB_ANIMATE: u32 = 61;
const TAB_SCROLL: u32 = 62;
const TAB_WIDE: u32 = 63;
const TAB_CLOSE_LEFT: u32 = 64;

/// A key, kept until the frame that has the layout to act on it.
#[derive(Clone, Debug)]
struct KeyIn {
    sym: Keysym,
    text: Option<String>,
    code: u32,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

/// A single-line field of the find bar, edited by the same key path as the document.
#[derive(Clone, Debug, Default)]
struct Input {
    text: String,
    cur: usize,
    all: bool,
}

impl Input {
    fn set(&mut self, t: &str) {
        self.text = t.to_string();
        self.cur = t.chars().count();
        self.all = true;
    }

    fn insert(&mut self, t: &str) {
        let t: String = t.chars().filter(|c| !c.is_control()).collect();
        if self.all {
            self.text.clear();
            self.cur = 0;
            self.all = false;
        }
        let at = buffer::byte(&self.text, self.cur);
        self.text.insert_str(at, &t);
        self.cur += t.chars().count();
    }

    /// true when the key was an edit of the text
    fn key(&mut self, k: &KeyIn) -> bool {
        let n = self.text.chars().count();
        match k.sym {
            Keysym::Left => {
                self.cur = if self.all { 0 } else { self.cur.saturating_sub(1) };
                self.all = false;
            }
            Keysym::Right => {
                self.cur = if self.all { n } else { (self.cur + 1).min(n) };
                self.all = false;
            }
            Keysym::Home => (self.cur, self.all) = (0, false),
            Keysym::End => (self.cur, self.all) = (n, false),
            Keysym::BackSpace => {
                if self.all {
                    self.text.clear();
                    self.cur = 0;
                    self.all = false;
                } else if self.cur > 0 {
                    let (a, b) = (buffer::byte(&self.text, self.cur - 1), buffer::byte(&self.text, self.cur));
                    self.text.replace_range(a..b, "");
                    self.cur -= 1;
                }
                return true;
            }
            Keysym::Delete => {
                if self.all {
                    self.text.clear();
                    self.cur = 0;
                    self.all = false;
                } else if self.cur < n {
                    let (a, b) = (buffer::byte(&self.text, self.cur), buffer::byte(&self.text, self.cur + 1));
                    self.text.replace_range(a..b, "");
                }
                return true;
            }
            _ if k.ctrl && k.code == 30 => self.all = true,
            _ if k.ctrl || k.alt => {}
            _ => {
                if let Some(t) = k.text.as_deref().filter(|t| !t.is_empty()) {
                    self.insert(t);
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Focus {
    Doc,
    Query,
    Repl,
    Goto,
}

struct Tab {
    doc: Doc,
    layout: Layout,
    scroll: f32,
    hscroll: f32,
    /// the x the caret keeps while Up and Down pass short lines
    goal: Option<f32>,
    reveal: bool,
    dragging: bool,
    draft: u64,
    stamp: Option<SystemTime>,
    seen: u64,
}

impl Tab {
    fn new(doc: Doc, draft: u64) -> Tab {
        let stamp = doc.path.as_deref().and_then(files::modified);
        Tab { seen: doc.version, doc, layout: Layout::default(), scroll: 0.0, hscroll: 0.0, goal: None, reveal: true, dragging: false, draft, stamp }
    }

    fn name(&self) -> String {
        self.doc.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned())
    }

    fn lang(&self) -> Lang {
        self.doc.path.as_ref().map_or(Lang::Plain, |p| Lang::of(&p.to_string_lossy()))
    }
}

#[derive(Default)]
struct Find {
    open: bool,
    replace: bool,
    q: Input,
    r: Input,
    case: bool,
    hits: Vec<(Pos, Pos)>,
    key: Option<(usize, u64, String, bool)>,
}

enum Purpose {
    Open,
    SaveAs(u64),
}

struct Diple {
    tabs: Vec<Tab>,
    cur: usize,
    set: Settings,
    keys: Vec<KeyIn>,
    focus: Focus,
    find: Find,
    goto: Input,
    dialog: Option<(Dialog, Purpose)>,
    confirm: Option<usize>,
    notice: Option<(String, Instant)>,
    waker: Option<Waker>,
    menu: Option<PopMenu>,
    face: Face,
    /// the text area of the last frame, for the pointer
    area: [f32; 4],
    next_draft: u64,
    draft_due: Option<Instant>,
    waking: bool,
    was_active: bool,
    title: String,
    paste_to: Focus,
    strip: TabStrip,
    /// the tab a context menu was opened on
    ctx_tab: Option<usize>,
}

fn paper(ui: &Ui<'_>) -> ([f32; 3], f32) {
    match &ui.style_rules().window_bg {
        Some(c) => (ui.style_colour(c).0, if ui.dark { 0.6 } else { 0.86 }),
        None if ui.dark => ([0.0; 3], 0.32),
        None => (design::Tonal::new(ui.accent, false).container, 0.86),
    }
}

impl Diple {
    fn new(args: Vec<String>, set: Settings) -> Diple {
        let mut d = Diple {
            tabs: Vec::new(),
            cur: 0,
            keys: Vec::new(),
            focus: Focus::Doc,
            find: Find::default(),
            goto: Input::default(),
            dialog: None,
            confirm: None,
            notice: None,
            waker: None,
            menu: None,
            face: Face { size: 16.5, mono: false, tab: 4 },
            area: [0.0; 4],
            next_draft: SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |t| t.as_millis() as u64),
            draft_due: None,
            waking: false,
            was_active: true,
            title: String::new(),
            paste_to: Focus::Doc,
            strip: TabStrip::default(),
            ctx_tab: None,
            set,
        };
        // what was unsaved last time comes back first
        for dr in files::load_drafts() {
            let mut doc = Doc::from_text(&dr.text);
            doc.path = dr.path.map(PathBuf::from);
            doc.dirty = true;
            doc.cur = doc.clamp(Pos::new(dr.line, dr.col));
            d.next_draft = d.next_draft.max(dr.id + 1);
            let mut t = Tab::new(doc, dr.id);
            t.stamp = t.doc.path.as_deref().and_then(files::modified);
            d.tabs.push(t);
        }
        let recovered = d.tabs.len();
        let wanted: Vec<String> = if args.is_empty() { d.set.open.clone() } else { args };
        for a in &wanted {
            d.open_path(PathBuf::from(a), false);
        }
        if recovered > 0 {
            d.say(if recovered == 1 { "Recovered text that was not saved" } else { "Recovered texts that were not saved" });
        }
        if d.tabs.is_empty() {
            d.new_tab();
        } else if args_empty(&d.set) && recovered == 0 {
            d.cur = d.set.front.min(d.tabs.len() - 1);
        } else {
            d.cur = d.tabs.len() - 1;
        }
        d
    }

    fn say(&mut self, t: &str) {
        self.notice = Some((t.to_string(), Instant::now()));
    }

    fn tab(&mut self) -> &mut Tab {
        let i = self.cur.min(self.tabs.len() - 1);
        &mut self.tabs[i]
    }

    fn new_tab(&mut self) {
        let id = self.next_draft;
        self.next_draft += 1;
        self.tabs.push(Tab::new(Doc::new(), id));
        self.cur = self.tabs.len() - 1;
        self.focus = Focus::Doc;
    }

    /// Open a file (or switch to the tab that has it). `front` brings it forward.
    fn open_path(&mut self, path: PathBuf, front: bool) {
        let same = |a: &Path, b: &Path| a == b || (a.canonicalize().ok().is_some() && a.canonicalize().ok() == b.canonicalize().ok());
        if let Some(i) = self.tabs.iter().position(|t| t.doc.path.as_deref().is_some_and(|p| same(p, &path))) {
            if front {
                self.cur = i;
            }
            return;
        }
        let doc = if path.exists() {
            match files::read(&path) {
                Ok(text) => Doc::from_text(&text),
                Err(e) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    return self.say(&format!("{name}: {e}"));
                }
            }
        } else {
            Doc::new()
        };
        let mut doc = doc;
        doc.path = Some(path);
        let id = self.next_draft;
        self.next_draft += 1;
        // a new window's untouched empty tab gives way to the file
        if self.tabs.len() == 1 && self.tabs[0].doc.is_empty() && self.tabs[0].doc.path.is_none() && !self.tabs[0].doc.dirty {
            self.tabs.clear();
        }
        self.tabs.push(Tab::new(doc, id));
        if front || self.tabs.len() == 1 {
            self.cur = self.tabs.len() - 1;
        }
    }

    fn save(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let Some(path) = self.tabs[i].doc.path.clone() else {
            let id = self.tabs[i].draft;
            let name = self.tabs[i].name();
            self.dialog = Some((Dialog::start(true, &format!("{name}.txt").replace("Untitled.txt", "Untitled.txt"), None, self.waker.clone()), Purpose::SaveAs(id)));
            return;
        };
        let text = self.tabs[i].doc.text();
        match files::write(&path, &text) {
            Ok(()) => {
                let t = &mut self.tabs[i];
                t.doc.dirty = false;
                t.stamp = files::modified(&path);
                files::drop_draft(t.draft);
                let n = t.name();
                self.say(&format!("Saved {n}"));
            }
            Err(e) => self.say(&format!("Could not save: {e}")),
        }
    }

    fn close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs[i].doc.dirty && self.tabs[i].doc.path.is_some() || self.tabs[i].doc.dirty && !self.tabs[i].doc.is_empty() {
            self.confirm = Some(i);
            return;
        }
        self.remove(i);
    }

    fn remove(&mut self, i: usize) {
        files::drop_draft(self.tabs[i].draft);
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.new_tab();
        }
        self.cur = self.cur.min(self.tabs.len() - 1);
        if i < self.cur {
            self.cur -= 1;
        }
        self.focus = Focus::Doc;
    }

    fn flush_drafts(&mut self) {
        for t in &self.tabs {
            if t.doc.dirty {
                files::save_draft(&Draft { id: t.draft, path: t.doc.path.as_ref().map(|p| p.to_string_lossy().into_owned()), text: t.doc.text(), line: t.doc.cur.line, col: t.doc.cur.col });
            } else {
                files::drop_draft(t.draft);
            }
        }
        self.draft_due = None;
        self.waking = false;
    }

    fn remember(&mut self) {
        self.set.open = self.tabs.iter().filter(|t| !t.doc.dirty || t.doc.path.is_some()).filter_map(|t| t.doc.path.as_ref().map(|p| p.to_string_lossy().into_owned())).collect();
        self.set.front = self.cur;
        self.set.save();
    }

    fn mono(&self) -> bool {
        match self.set.font {
            1 => false,
            2 => true,
            _ => self.tabs[self.cur.min(self.tabs.len() - 1)].lang().is_code(),
        }
    }

    /// Line numbers: on for code unless switched off, off for text unless switched on.
    fn numbers(&self) -> bool {
        match self.set.numbers {
            1 => true,
            2 => false,
            _ => self.tabs[self.cur.min(self.tabs.len() - 1)].lang().is_code(),
        }
    }

    fn change_zoom(&mut self, to: f32) {
        self.set.zoom = to.clamp(ZOOM.0, ZOOM.1);
        for t in &mut self.tabs {
            t.reveal = true;
        }
    }

    /// The strip's look from the preferences; `page` is what the open tab joins.
    fn tab_style(&self, page: [f32; 3], alpha: f32) -> TabStyle {
        let p = &self.set.tabs;
        TabStyle {
            shape: [Shape::Chrome, Shape::Pill, Shape::Underline, Shape::Flat][p.shape.min(3) as usize],
            close: [CloseButton::Hover, CloseButton::Always, CloseButton::Active, CloseButton::Never][p.close.min(3) as usize],
            close_side: if p.close_left { Side::Left } else { Side::Right },
            icons: p.icons,
            separators: p.separators,
            feet: p.feet,
            glide: if p.animate { 18.0 } else { 0.0 },
            follow: if p.animate { 38.0 } else { 0.0 },
            overflow: if p.scroll { Overflow::Scroll } else { Overflow::Shrink },
            active_grow: if p.wide_open { 0.6 } else { 0.0 },
            wheel_switch: true,
            ..TabStyle::default()
        }
        .page(page, alpha)
    }

    // ---- commands

    fn command(&mut self, id: u32, host: &mut Host) {
        host.redraw = true;
        match id {
            NEW => self.new_tab(),
            OPEN => {
                if self.dialog.is_none() {
                    let folder = self.tab().doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
                    self.dialog = Some((Dialog::start(false, "", folder.as_deref(), self.waker.clone()), Purpose::Open));
                }
            }
            SAVE => self.save(self.cur),
            SAVE_AS => {
                let t = self.tab();
                let (id, name) = (t.draft, t.name());
                if self.dialog.is_none() {
                    self.dialog = Some((Dialog::start(true, &name, None, self.waker.clone()), Purpose::SaveAs(id)));
                }
            }
            CLOSE => {
                let i = self.ctx_tab.take().unwrap_or(self.cur);
                self.close(i);
            }
            QUIT => {
                self.flush_drafts();
                self.remember();
                host.quit = true;
            }
            UNDO => {
                if self.tab().doc.undo() {
                    self.tab().reveal = true;
                }
            }
            REDO => {
                if self.tab().doc.redo() {
                    self.tab().reveal = true;
                }
            }
            CUT | COPY => {
                let t = self.tab();
                let text = t.doc.selected_text();
                if !text.is_empty() {
                    host.copy = Some(text);
                    if id == CUT {
                        t.doc.backspace(false);
                        t.reveal = true;
                    }
                }
            }
            PASTE => {
                self.paste_to = self.focus;
                host.paste = true;
            }
            SELECT_ALL => self.tab().doc.select_all(),
            FIND | REPLACE => {
                self.find.open = true;
                self.find.replace = id == REPLACE;
                let sel = self.tab().doc.selected_text();
                if !sel.is_empty() && !sel.contains('\n') {
                    self.find.q.set(&sel);
                } else {
                    self.find.q.all = true;
                }
                self.focus = Focus::Query;
            }
            GOTO => {
                self.goto.set("");
                self.focus = Focus::Goto;
            }
            DUPLICATE => self.tab().doc.duplicate(),
            DELETE_LINE => self.tab().doc.delete_lines(),
            MOVE_UP => self.tab().doc.move_lines(false),
            MOVE_DOWN => self.tab().doc.move_lines(true),
            INDENT => self.tab().doc.tab(false),
            OUTDENT => self.tab().doc.tab(true),
            WRAP => self.set.wrap = !self.set.wrap,
            NUMBERS => self.set.numbers = if self.numbers() { 2 } else { 1 },
            FONT_AUTO => self.set.font = 0,
            FONT_PROSE => self.set.font = 1,
            FONT_MONO => self.set.font = 2,
            ZOOM_IN => self.change_zoom(self.set.zoom * 1.1),
            ZOOM_OUT => self.change_zoom(self.set.zoom / 1.1),
            ZOOM_RESET => self.change_zoom(1.0),
            CLOSE_OTHERS => {
                if let Some(keep) = self.ctx_tab.take().or(Some(self.cur)) {
                    let ids: Vec<u64> = self.tabs.iter().enumerate().filter(|(i, _)| *i != keep).map(|(_, t)| t.draft).collect();
                    let keep_id = self.tabs.get(keep).map(|t| t.draft);
                    for id in ids {
                        if let Some(i) = self.tabs.iter().position(|t| t.draft == id) {
                            if self.tabs[i].doc.dirty {
                                self.say("Tabs with unsaved changes were left open");
                            } else {
                                self.remove(i);
                            }
                        }
                    }
                    if let Some(i) = keep_id.and_then(|k| self.tabs.iter().position(|t| t.draft == k)) {
                        self.cur = i;
                    }
                }
            }
            x if (TAB_SHAPE..TAB_SHAPE + 4).contains(&x) => self.set.tabs.shape = (x - TAB_SHAPE) as u8,
            x if (TAB_CLOSE..TAB_CLOSE + 4).contains(&x) => self.set.tabs.close = (x - TAB_CLOSE) as u8,
            TAB_ICONS => self.set.tabs.icons = !self.set.tabs.icons,
            TAB_SEPARATORS => self.set.tabs.separators = !self.set.tabs.separators,
            TAB_FEET => self.set.tabs.feet = !self.set.tabs.feet,
            TAB_ANIMATE => self.set.tabs.animate = !self.set.tabs.animate,
            TAB_SCROLL => self.set.tabs.scroll = !self.set.tabs.scroll,
            TAB_WIDE => self.set.tabs.wide_open = !self.set.tabs.wide_open,
            TAB_CLOSE_LEFT => self.set.tabs.close_left = !self.set.tabs.close_left,
            NEXT_TAB => self.cur = (self.cur + 1) % self.tabs.len(),
            PREV_TAB => self.cur = (self.cur + self.tabs.len() - 1) % self.tabs.len(),
            _ => {}
        }
        if matches!(id, UNDO | REDO | CUT | PASTE | DUPLICATE | DELETE_LINE | MOVE_UP | MOVE_DOWN | INDENT | OUTDENT | SELECT_ALL | GOTO | NEW | CLOSE | NEXT_TAB | PREV_TAB) {
            self.tab().reveal = true;
        }
        if matches!(id, WRAP | NUMBERS | FONT_AUTO | TAB_SHAPE..=TAB_CLOSE_LEFT | FONT_PROSE | FONT_MONO | ZOOM_IN | ZOOM_OUT | ZOOM_RESET) {
            self.set.save();
        }
    }

    fn menu_items(&self) -> Vec<Menu> {
        let t = &self.tabs[self.cur.min(self.tabs.len() - 1)];
        let sel = t.doc.selection().is_some();
        vec![
            Menu::new(
                "File",
                vec![
                    Item::new(NEW, "New").key("Ctrl+N").icon("file-plus"),
                    Item::new(OPEN, "Open…").key("Ctrl+O").icon("folder-open"),
                    Item::sep(),
                    Item::new(SAVE, "Save").key("Ctrl+S").icon("save"),
                    Item::new(SAVE_AS, "Save As…").key("Ctrl+Shift+S"),
                    Item::sep(),
                    Item::new(CLOSE, "Close Tab").key("Ctrl+W"),
                    Item::new(QUIT, "Quit").key("Ctrl+Q"),
                ],
            ),
            Menu::new(
                "Edit",
                vec![
                    Item::new(UNDO, "Undo").key("Ctrl+Z").enabled(t.doc.can_undo()),
                    Item::new(REDO, "Redo").key("Ctrl+Shift+Z").enabled(t.doc.can_redo()),
                    Item::sep(),
                    Item::new(CUT, "Cut").key("Ctrl+X").enabled(sel),
                    Item::new(COPY, "Copy").key("Ctrl+C").enabled(sel),
                    Item::new(PASTE, "Paste").key("Ctrl+V"),
                    Item::new(SELECT_ALL, "Select All").key("Ctrl+A"),
                    Item::sep(),
                    Item::new(FIND, "Find…").key("Ctrl+F").icon("search"),
                    Item::new(REPLACE, "Replace…").key("Ctrl+H"),
                    Item::new(GOTO, "Go to Line…").key("Ctrl+G"),
                    Item::sep(),
                    Item::new(DUPLICATE, "Duplicate Line").key("Ctrl+D"),
                    Item::new(DELETE_LINE, "Delete Line").key("Ctrl+Shift+K"),
                    Item::new(MOVE_UP, "Move Line Up").key("Alt+Up"),
                    Item::new(MOVE_DOWN, "Move Line Down").key("Alt+Down"),
                    Item::new(INDENT, "Indent").key("Tab"),
                    Item::new(OUTDENT, "Outdent").key("Shift+Tab"),
                ],
            ),
            Menu::new(
                "View",
                vec![
                    Item::new(WRAP, "Word Wrap").checked(self.set.wrap),
                    Item::new(NUMBERS, "Line Numbers").checked(self.numbers()),
                    Item::sep(),
                    Item::new(FONT_AUTO, "Font by File").checked(self.set.font == 0),
                    Item::new(FONT_PROSE, "Font for Text").checked(self.set.font == 1),
                    Item::new(FONT_MONO, "Font for Code").checked(self.set.font == 2),
                    Item::sep(),
                    Item::new(ZOOM_IN, "Zoom In").key("Ctrl+="),
                    Item::new(ZOOM_OUT, "Zoom Out").key("Ctrl+-"),
                    Item::new(ZOOM_RESET, "Actual Size").key("Ctrl+0"),
                    Item::sep(),
                    Item::new(NEXT_TAB, "Next Tab").key("Ctrl+Tab"),
                    Item::new(PREV_TAB, "Previous Tab").key("Ctrl+Shift+Tab"),
                    Item::parent(
                        "Tabs",
                        vec![
                            Item::parent(
                                "Shape",
                                ["Browser", "Pills", "Underline", "Flat"].iter().enumerate().map(|(i, n)| Item::new(TAB_SHAPE + i as u32, *n).checked(self.set.tabs.shape as usize == i)).collect(),
                            ),
                            Item::parent(
                                "Close Button",
                                ["On Hover", "Always", "Open Tab Only", "Never"].iter().enumerate().map(|(i, n)| Item::new(TAB_CLOSE + i as u32, *n).checked(self.set.tabs.close as usize == i)).collect(),
                            ),
                            Item::sep(),
                            Item::new(TAB_ICONS, "File Icons").checked(self.set.tabs.icons),
                            Item::new(TAB_SEPARATORS, "Separators").checked(self.set.tabs.separators),
                            Item::new(TAB_FEET, "Curved Feet").checked(self.set.tabs.feet),
                            Item::new(TAB_CLOSE_LEFT, "Close Button on the Left").checked(self.set.tabs.close_left),
                            Item::new(TAB_WIDE, "Wider Open Tab").checked(self.set.tabs.wide_open),
                            Item::new(TAB_SCROLL, "Scroll When Crowded").checked(self.set.tabs.scroll),
                            Item::new(TAB_ANIMATE, "Animations").checked(self.set.tabs.animate),
                        ],
                    ),
                ],
            ),
        ]
    }

    // ---- keys

    fn key_in(&mut self, k: KeyIn, ui: &mut Ui<'_>, host: &mut Host) {
        // the keys of the window, wherever the caret is
        if k.ctrl && !k.alt {
            let id = match k.code {
                49 => Some(NEW),
                24 => Some(OPEN),
                31 if k.shift => Some(SAVE_AS),
                31 => Some(SAVE),
                17 => Some(CLOSE),
                16 => Some(QUIT),
                33 => Some(FIND),
                35 => Some(REPLACE),
                34 => Some(GOTO),
                13 | 78 => Some(ZOOM_IN),
                12 | 74 => Some(ZOOM_OUT),
                11 | 82 => Some(ZOOM_RESET),
                15 if k.shift => Some(PREV_TAB),
                15 => Some(NEXT_TAB),
                104 => Some(PREV_TAB),
                109 => Some(NEXT_TAB),
                _ => None,
            };
            if let Some(id) = id {
                return self.command(id, host);
            }
        }
        if k.sym == Keysym::Escape {
            if self.confirm.is_some() {
                self.confirm = None;
            } else if self.focus != Focus::Doc {
                self.focus = Focus::Doc;
                if self.find.open && self.focus == Focus::Doc {
                    self.find.open = false;
                }
            } else if self.find.open {
                self.find.open = false;
            } else {
                let d = &mut self.tab().doc;
                d.anchor = None;
            }
            return;
        }
        if self.confirm.is_some() {
            return;
        }
        match self.focus {
            Focus::Doc => self.doc_key(k, ui, host),
            Focus::Query | Focus::Repl => {
                let enter = matches!(k.sym, Keysym::Return | Keysym::KP_Enter);
                if enter {
                    if self.focus == Focus::Repl {
                        self.replace_one();
                    } else {
                        self.step_hit(!k.shift);
                    }
                    return;
                }
                if k.sym == Keysym::Tab && self.find.replace {
                    self.focus = if self.focus == Focus::Query { Focus::Repl } else { Focus::Query };
                    return;
                }
                if k.ctrl && k.code == 47 {
                    self.paste_to = self.focus;
                    host.paste = true;
                    return;
                }
                let f = if self.focus == Focus::Query { &mut self.find.q } else { &mut self.find.r };
                f.key(&k);
            }
            Focus::Goto => {
                if matches!(k.sym, Keysym::Return | Keysym::KP_Enter) {
                    let want = self.goto.text.trim().split(':').next().and_then(|n| n.parse::<usize>().ok());
                    let col = self.goto.text.split(':').nth(1).and_then(|n| n.trim().parse::<usize>().ok());
                    if let Some(n) = want {
                        let t = self.tab();
                        let line = n.clamp(1, t.doc.lines.len()) - 1;
                        t.doc.go(Pos::new(line, col.map_or(0, |c| c.saturating_sub(1))), false);
                        t.reveal = true;
                    }
                    self.focus = Focus::Doc;
                    return;
                }
                if k.text.as_deref().is_some_and(|t| t.chars().all(|c| !c.is_ascii_digit() && c != ':')) && !k.ctrl && !matches!(k.sym, Keysym::BackSpace | Keysym::Delete | Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End) {
                    return;
                }
                self.goto.key(&k);
            }
        }
    }

    fn doc_key(&mut self, k: KeyIn, ui: &mut Ui<'_>, host: &mut Host) {
        let face = self.face;
        let page = self.area[3];
        let t = self.tab();
        let (ctrl, shift, alt) = (k.ctrl, k.shift, k.alt);
        t.reveal = true;
        if ctrl && !alt {
            match k.code {
                44 if shift => return self.command(REDO, host),
                44 => return self.command(UNDO, host),
                21 => return self.command(REDO, host),
                30 => return self.command(SELECT_ALL, host),
                46 => return self.command(COPY, host),
                45 => return self.command(CUT, host),
                47 => return self.command(PASTE, host),
                32 => return self.command(DUPLICATE, host),
                37 if shift => return self.command(DELETE_LINE, host),
                38 => {
                    let l = t.doc.cur.line;
                    t.doc.select_line(l);
                    return;
                }
                _ => {}
            }
        }
        if alt && !ctrl {
            match k.sym {
                Keysym::Up => return self.command(MOVE_UP, host),
                Keysym::Down => return self.command(MOVE_DOWN, host),
                _ => {}
            }
        }
        let n = t.layout.rows.len();
        let sel_first = |t: &Tab, shift: bool, left: bool| -> Option<Pos> { (!shift).then(|| t.doc.selection().map(|(a, b)| if left { a } else { b })).flatten() };
        match k.sym {
            Keysym::Left => {
                let to = sel_first(t, shift, true).unwrap_or_else(|| if ctrl { t.doc.word_left(t.doc.cur) } else { t.doc.left(t.doc.cur) });
                t.doc.go(to, shift);
                t.goal = None;
            }
            Keysym::Right => {
                let to = sel_first(t, shift, false).unwrap_or_else(|| if ctrl { t.doc.word_right(t.doc.cur) } else { t.doc.right(t.doc.cur) });
                t.doc.go(to, shift);
                t.goal = None;
            }
            Keysym::Up | Keysym::Down | Keysym::Page_Up | Keysym::Page_Down => {
                if n == 0 {
                    return;
                }
                let step = if matches!(k.sym, Keysym::Page_Up | Keysym::Page_Down) { ((page / face.line_h()) as usize).saturating_sub(2).max(1) } else { 1 };
                let down = matches!(k.sym, Keysym::Down | Keysym::Page_Down);
                if ctrl && matches!(k.sym, Keysym::Up | Keysym::Down) {
                    let to = if down { t.doc.end() } else { Pos::default() };
                    t.doc.go(to, shift);
                    return;
                }
                let row = t.layout.row_of(t.doc.cur);
                let x = match t.goal {
                    Some(x) => x,
                    None => {
                        let x = t.layout.x_of(&t.doc, ui, face, t.doc.cur);
                        t.goal = Some(x);
                        x
                    }
                };
                let target = if down { row + step } else { row.wrapping_sub(step) };
                let to = if target >= n && down {
                    t.doc.end()
                } else if (!down && row < step) || target >= n {
                    if down { t.doc.end() } else if row == 0 { Pos::default() } else { t.layout.pos_at(&t.doc, ui, face, 0, x) }
                } else {
                    t.layout.pos_at(&t.doc, ui, face, target, x)
                };
                let to = if !down && row == 0 { Pos::default() } else { to };
                t.doc.go(to, shift);
            }
            Keysym::Home | Keysym::End => {
                let end = k.sym == Keysym::End;
                let to = if ctrl {
                    if end { t.doc.end() } else { Pos::default() }
                } else {
                    let row = t.layout.rows[t.layout.row_of(t.doc.cur).min(n.saturating_sub(1))];
                    if end {
                        let wrapped = row.b < t.doc.line_len(row.line);
                        Pos::new(row.line, if wrapped { row.b.saturating_sub(1).max(row.a) } else { row.b })
                    } else {
                        // the first press goes to the first word, the second to the very start
                        let word = t.doc.first_word(row.line).clamp(row.a, row.b);
                        Pos::new(row.line, if row.a == 0 && t.doc.cur.col != word && word < t.doc.line_len(row.line) { word } else { row.a })
                    }
                };
                t.doc.go(to, shift);
                t.goal = None;
            }
            Keysym::BackSpace => {
                t.doc.backspace(ctrl);
                t.goal = None;
            }
            Keysym::Delete | Keysym::KP_Delete => {
                t.doc.delete(ctrl);
                t.goal = None;
            }
            Keysym::Return | Keysym::KP_Enter => {
                t.doc.newline();
                t.goal = None;
            }
            Keysym::Tab => t.doc.tab(false),
            Keysym::ISO_Left_Tab => t.doc.tab(true),
            _ => {
                if ctrl || alt {
                    return;
                }
                let Some(text) = k.text.as_deref().filter(|s| !s.is_empty() && s.chars().all(|c| !c.is_control())) else { return };
                t.doc.insert(text);
                t.goal = None;
            }
        }
    }

    // ---- find

    fn hits(&mut self) -> usize {
        let key = (self.cur, self.tabs[self.cur].doc.version, self.find.q.text.clone(), self.find.case);
        if self.find.key.as_ref() != Some(&key) {
            self.find.hits = if self.find.open { self.tabs[self.cur].doc.find_all(&self.find.q.text, self.find.case) } else { Vec::new() };
            self.find.key = Some(key);
        }
        self.find.hits.len()
    }

    /// Select the next or previous match from the caret.
    fn step_hit(&mut self, forward: bool) {
        if self.hits() == 0 {
            return;
        }
        let hits = self.find.hits.clone();
        let t = &mut self.tabs[self.cur];
        let at = t.doc.selection().map_or(t.doc.cur, |(a, b)| if forward { b } else { a });
        let pick = if forward {
            hits.iter().find(|h| h.0 >= at).or(hits.first())
        } else {
            hits.iter().rev().find(|h| h.1 <= at).or(hits.last())
        };
        if let Some(&(a, b)) = pick {
            t.doc.anchor = Some(a);
            t.doc.cur = b;
            t.reveal = true;
        }
    }

    fn replace_one(&mut self) {
        if self.hits() == 0 {
            return;
        }
        let with = self.find.r.text.clone();
        let t = &mut self.tabs[self.cur];
        // replace the selected match, else take the next one first
        let on_hit = t.doc.selection().is_some_and(|s| self.find.hits.contains(&s));
        if !on_hit {
            return self.step_hit(true);
        }
        if let Some((a, b)) = t.doc.selection() {
            t.doc.replace_range(a, b, &with);
        }
        self.find.key = None;
        self.step_hit(true);
    }

    fn replace_all(&mut self) {
        let (q, with, case) = (self.find.q.text.clone(), self.find.r.text.clone(), self.find.case);
        let n = self.tabs[self.cur].doc.replace_all(&q, &with, case);
        self.find.key = None;
        self.say(&if n == 1 { "Replaced 1 match".to_string() } else { format!("Replaced {n} matches") });
    }

    // ---- the window

    fn poll_dialog(&mut self) {
        let Some((d, _)) = &self.dialog else { return };
        let Some(paths) = d.poll() else { return };
        let Some((_, purpose)) = self.dialog.take() else { return };
        match purpose {
            Purpose::Open => {
                for (k, p) in paths.iter().enumerate() {
                    self.open_path(p.clone(), k + 1 == paths.len());
                }
            }
            Purpose::SaveAs(id) => {
                if let (Some(p), Some(i)) = (paths.first(), self.tabs.iter().position(|t| t.draft == id)) {
                    self.tabs[i].doc.path = Some(p.clone());
                    self.cur = i;
                    self.save(i);
                }
            }
        }
    }

    /// A tab whose file changed on disk while another program was in front.
    fn check_disk(&mut self) {
        let mut said = None;
        for t in &mut self.tabs {
            let Some(p) = t.doc.path.clone() else { continue };
            let now = files::modified(&p);
            if now.is_none() || now == t.stamp {
                continue;
            }
            if t.doc.dirty {
                said = Some(format!("{} changed on disk", t.name()));
                t.stamp = now;
            } else if let Ok(text) = files::read(&p) {
                let cur = t.doc.cur;
                let mut d = Doc::from_text(&text);
                d.path = Some(p);
                d.cur = d.clamp(cur);
                t.doc = d;
                t.stamp = now;
                said = Some(format!("{} was changed by another program and reloaded", t.name()));
            }
        }
        if let Some(s) = said {
            self.say(&s);
        }
    }

    fn after_edit(&mut self) {
        let mut edited = false;
        for t in &mut self.tabs {
            if t.seen != t.doc.version {
                t.seen = t.doc.version;
                edited |= t.doc.dirty;
            }
        }
        if edited && self.draft_due.is_none() {
            self.draft_due = Some(Instant::now() + DRAFT_AFTER);
        }
        if let Some(due) = self.draft_due {
            if Instant::now() >= due {
                self.flush_drafts();
            } else if !self.waking {
                self.waking = true;
                if let Some(w) = self.waker.clone() {
                    std::thread::spawn(move || {
                        std::thread::sleep(DRAFT_AFTER + Duration::from_millis(100));
                        w.wake();
                    });
                }
            }
        }
    }
}

fn args_empty(_s: &Settings) -> bool {
    std::env::args().skip(1).next().is_none()
}

/// Draw `label` as a small button at the right (`right` is its right edge); returns its left edge and whether it was clicked.
fn chip(ui: &mut Ui<'_>, right: f32, cy: f32, label: &str, on: bool) -> (f32, bool) {
    let w = ui.measure(label, 12.0, false) + 16.0;
    let r = [right - w, cy - 11.0, w, 22.0];
    let hov = ui.hit(r);
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    if on || hov {
        ui.plate(r, ui.corner(11.0), on, hov);
    }
    let ink = if on && !ui.dark { ui.on_plate() } else { ui.ink };
    ui.text(r[0] + w / 2.0, cy + 4.5, label, 12.0, false, if on { ink } else { ui.ink }, if on { 1.0 } else { 0.62 }, Align::Center);
    (r[0] - 4.0, hov && ui.click)
}

fn draw_input(ui: &mut Ui<'_>, r: [f32; 4], f: &Input, focused: bool, hint: &str) -> bool {
    let (ink, accent) = (ui.ink, ui.accent);
    ui.fill(r, 9.0, ink, if ui.dark { 0.10 } else { 0.06 });
    if focused {
        ui.fill([r[0], r[1] + r[3] - 2.0, r[2], 2.0], 1.0, accent, 0.9);
    }
    let x = r[0] + 10.0;
    let base = r[1] + r[3] / 2.0 + 4.5;
    if f.text.is_empty() {
        ui.text(x, base, hint, 13.0, false, ink, 0.4, Align::Left);
    } else {
        if f.all && focused {
            let w = ui.measure_raw(&f.text, 13.5, false);
            ui.fill([x - 2.0, r[1] + 7.0, w + 4.0, r[3] - 14.0], 3.0, accent, 0.3);
        }
        ui.text_raw(x, base, &f.text, 13.5, false, ink, 0.95, Align::Left);
    }
    if focused {
        let upto: String = f.text.chars().take(f.cur).collect();
        let cx = x + ui.measure_raw(&upto, 13.5, false);
        ui.fill([cx, r[1] + 8.0, 1.5, r[3] - 16.0], 0.0, accent, 1.0);
    }
    ui.hit(r) && ui.click
}

impl Diple {
    fn draw_window(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        chrome::resize_borders(ui, host, size);
        let [w, h] = size;
        self.poll_dialog();
        if host.activated && !self.was_active {
            self.check_disk();
        }
        self.was_active = host.activated;
        let deaf = self.confirm.is_some().then(|| ui.hold_input());
        let held = self.menu.is_some().then(|| popmenu::shield(ui));
        let (sheet, solid) = paper(ui);
        // the page is one sheet from under the open tab down to the status bar; the title row beside the tabs is left
        // to the window's glass, so the open tab and the page read as one piece, as in a browser
        ui.fill([0.0, TOP_H, w, h - TOP_H], 0.0, sheet, solid);
        let ink = ui.ink;

        // ---- the title row: the menus, then the strip of tabs
        let mut used = false;
        let room = chrome::button_room(host);
        let mut x = room[0] + 12.0;
        let menus = self.menu_items();
        let mw = chrome::header_menus(ui, host, &menus, x, TOP_H / 2.0, (w * 0.3).min(260.0));
        if mw > 0.0 {
            used |= ui.mouse[0] >= x && ui.mouse[0] < x + mw && ui.mouse[1] < TOP_H;
            x += mw + 10.0;
        }
        let names: Vec<String> = self.tabs.iter().map(Tab::name).collect();
        let specs: Vec<TabSpec> = self.tabs.iter().zip(&names).map(|(t, n)| TabSpec::new(t.draft, n).icon("file-text").dirty(t.doc.dirty)).collect();
        let style = self.tab_style(sheet, solid);
        let out = self.strip.draw(ui, [x, 0.0, (w - room[1] - 12.0 - x).max(60.0), TOP_H], &specs, self.cur, &style);
        host.redraw |= out.moving;
        used |= out.used;
        for e in out.events {
            host.redraw = true;
            match e {
                TabEvent::Select(i) => {
                    self.cur = i;
                    self.focus = Focus::Doc;
                }
                TabEvent::Close(i) => self.close(i),
                TabEvent::New => self.new_tab(),
                TabEvent::Move { from, to } => {
                    let t = self.tabs.remove(from);
                    self.tabs.insert(to, t);
                    self.cur = if self.cur == from { to } else if from < self.cur && to >= self.cur { self.cur - 1 } else if from > self.cur && to <= self.cur { self.cur + 1 } else { self.cur };
                }
                TabEvent::Context(i, at) => {
                    self.ctx_tab = Some(i);
                    self.menu = Some(PopMenu::new(
                        at,
                        vec![Item::new(CLOSE, "Close Tab"), Item::new(CLOSE_OTHERS, "Close Other Tabs").enabled(self.tabs.len() > 1), Item::sep(), Item::new(NEW, "New Tab")],
                    ));
                }
            }
        }
        
        // ---- editor, find bar, status bar
        let find_h = if self.find.open { FIND_H + if self.find.replace { 40.0 } else { 0.0 } } else { 0.0 };
        let area = [0.0, TOP_H, w, h - TOP_H - STATUS_H - find_h];
        self.draw_editor(ui, area, host);
        if self.find.open {
            self.draw_find(ui, [0.0, h - STATUS_H - find_h, w, find_h]);
        }
        self.draw_status(ui, [0.0, h - STATUS_H, w, STATUS_H], host);
        self.after_edit();

        // ---- a message that fades
        if let Some((text, at)) = self.notice.clone() {
            let age = at.elapsed().as_secs_f32();
            if age > 4.0 {
                self.notice = None;
            } else {
                let a = (4.0 - age).min(1.0);
                let tw = ui.measure_raw(&text, 12.5, false) + 32.0;
                let r = [(w - tw) / 2.0, h - STATUS_H - find_h - 50.0, tw, 34.0];
                ui.glass(r, 17.0, a);
                ui.text_raw(w / 2.0, r[1] + 21.5, &text, 12.5, false, ink, a, Align::Center);
                host.redraw = true;
            }
        }
        // the title of the window follows the tab
        let t = &self.tabs[self.cur];
        let title = format!("{}{} — Diple", if t.doc.dirty { "• " } else { "" }, t.name());
        if title != self.title {
            host.title = Some(title.clone());
            self.title = title;
        }
        chrome::integrated(ui, host, size, TOP_H, used);

        if let (Some(m), Some(held)) = (self.menu.as_mut(), held) {
            let out = m.draw(ui, held, size);
            host.redraw |= m.animating();
            match out {
                Outcome::Open => {}
                Outcome::Chosen(id) => {
                    self.menu = None;
                    self.command(id, host);
                }
                Outcome::Closed => self.menu = None,
            }
            host.redraw = true;
        }
        if let Some(d) = deaf {
            ui.release_input(d);
            if let Some(i) = self.confirm {
                let name = self.tabs.get(i).map(Tab::name).unwrap_or_default();
                match design::confirm(ui, [0.0, 0.0, w, h], "Close without saving?", &format!("The changes in “{name}” will be lost."), "Discard") {
                    Some(true) => {
                        self.confirm = None;
                        self.remove(i);
                    }
                    Some(false) => self.confirm = None,
                    None => {}
                }
            }
        }
    }

    fn draw_status(&mut self, ui: &mut Ui<'_>, r: [f32; 4], host: &mut Host) {
        let ink = ui.ink;
        ui.fill([r[0], r[1], r[2], 1.0], 0.0, ink, 0.07);
        let cy = r[1] + r[3] / 2.0 + 1.0;
        let mono = self.mono();
        let t = &self.tabs[self.cur];
        let sel = t.doc.selected_text();
        let pos = if sel.is_empty() { format!("Ln {}, Col {}", t.doc.cur.line + 1, t.doc.cur.col + 1) } else { format!("Ln {}, Col {}  ({} selected)", t.doc.cur.line + 1, t.doc.cur.col + 1, sel.chars().count()) };
        let words = t.doc.words();
        let lang = t.lang();
        let (crlf, doc_chars) = (t.doc.crlf, t.doc.chars());
        let _ = doc_chars;
        ui.text_raw(16.0, cy + 4.0, &pos, 12.0, false, ink, 0.62, Align::Left);
        if !lang.is_code() {
            let wt = if words == 1 { "1 word".to_string() } else { format!("{words} words") };
            let pw = ui.measure_raw(&pos, 12.0, false);
            ui.text_raw(16.0 + pw + 18.0, cy + 4.0, &wt, 12.0, false, ink, 0.45, Align::Left);
        }
        let mut x = r[0] + r[2] - 12.0;
        let (l, c) = chip(ui, x, cy, &format!("{}%", (self.set.zoom * 100.0).round() as i32), false);
        x = l;
        if c {
            self.change_zoom(1.0);
        }
        let (l, c) = chip(ui, x, cy, if crlf { "CRLF" } else { "LF" }, false);
        x = l;
        if c {
            let t = self.tab();
            t.doc.crlf = !t.doc.crlf;
            t.doc.dirty = true;
            t.doc.version += 1;
        }
        let (l, _) = chip(ui, x, cy, "UTF-8", false);
        x = l;
        let (l, c) = chip(ui, x, cy, if mono { "Code font" } else { "Text font" }, false);
        x = l;
        if c {
            self.set.font = if mono { 1 } else { 2 };
            self.set.save();
        }
        let (l, c) = chip(ui, x, cy, "Numbers", self.numbers());
        x = l;
        if c {
            self.set.numbers = if self.numbers() { 2 } else { 1 };
            self.set.save();
        }
        let (l, c) = chip(ui, x, cy, "Wrap", self.set.wrap);
        x = l;
        if c {
            self.set.wrap = !self.set.wrap;
            self.set.save();
        }
        ui.text(x - 8.0, cy + 4.0, lang.name(), 12.0, false, ink, 0.5, Align::Right);
        let _ = host;
    }

    fn draw_find(&mut self, ui: &mut Ui<'_>, r: [f32; 4]) {
        let ink = ui.ink;
        ui.fill([r[0], r[1], r[2], 1.0], 0.0, ink, 0.07);
        let n = self.hits();
        let mut x = 16.0;
        let y = r[1] + 8.0;
        let qw = ((r[2] - 360.0).clamp(180.0, 320.0)).min(r[2] - 40.0);
        ui.glyph(x + 8.0, y + 15.0, 15.0, "search", ink, 0.5);
        x += 24.0;
        if draw_input(ui, [x, y, qw, 30.0], &self.find.q, self.focus == Focus::Query, "Find") {
            self.focus = Focus::Query;
        }
        x += qw + 10.0;
        let at = self.tabs[self.cur].doc.selection().and_then(|s| self.find.hits.iter().position(|h| *h == s));
        let label = if self.find.q.text.is_empty() { String::new() } else if n == 0 { "No results".into() } else if let Some(i) = at { format!("{} of {}", i + 1, n) } else { format!("{n}") };
        ui.text(x, y + 20.0, &label, 12.0, false, ink, 0.55, Align::Left);
        x += ui.measure(&label, 12.0, false).max(60.0) + 6.0;
        for (glyph, forward) in [("chevron-up", false), ("chevron-down", true)] {
            let b = [x, y + 2.0, 26.0, 26.0];
            let hov = ui.hit(b);
            if hov {
                ui.fill(b, 13.0, ink, 0.12);
            }
            ui.glyph(b[0] + 13.0, b[1] + 13.0, 15.0, glyph, ink, if n > 0 { 0.8 } else { 0.3 });
            if hov && ui.click {
                self.step_hit(forward);
            }
            x += 28.0;
        }
        let (_, c) = chip(ui, x + 40.0, y + 15.0, "Aa", self.find.case);
        if c {
            self.find.case = !self.find.case;
        }
        let cb = [r[2] - 38.0, y + 2.0, 26.0, 26.0];
        let hov = ui.hit(cb);
        if hov {
            ui.fill(cb, 13.0, ink, 0.12);
        }
        ui.glyph(cb[0] + 13.0, cb[1] + 13.0, 14.0, "x", ink, 0.7);
        if hov && ui.click {
            self.find.open = false;
            self.focus = Focus::Doc;
        }
        if self.find.replace {
            let y2 = y + 40.0;
            let x2 = 40.0;
            if draw_input(ui, [x2, y2, qw, 30.0], &self.find.r, self.focus == Focus::Repl, "Replace with") {
                self.focus = Focus::Repl;
            }
            let mut bx = x2 + qw + 10.0;
            for (label, all) in [("Replace", false), ("Replace All", true)] {
                let bw = ui.measure(label, 12.5, false) + 24.0;
                let b = [bx, y2 + 2.0, bw, 26.0];
                if ui.button(b, label, false) {
                    if all {
                        self.replace_all();
                    } else {
                        self.replace_one();
                    }
                }
                bx += bw + 8.0;
            }
        }
    }

    fn draw_editor(&mut self, ui: &mut Ui<'_>, area: [f32; 4], host: &mut Host) {
        let (ink, accent, dark) = (ui.ink, ui.accent, ui.dark);
        // ---- how the text is set
        let mono = self.mono();
        let lang = self.tabs[self.cur].lang();
        let zoom = self.set.zoom;
        let face = Face { size: ((if mono { 14.0 } else { 16.5 }) * zoom * 2.0).round() / 2.0, mono, tab: 4 };
        self.face = face;
        self.area = area;
        if ui.mods.ctrl && ui.scroll != 0.0 && ui.hit(area) {
            let to = self.set.zoom * if ui.scroll < 0.0 { 1.07 } else { 1.0 / 1.07 };
            ui.scroll = 0.0;
            self.change_zoom(to);
            self.set.save();
        }
        let lh = face.line_h();
        let lines = self.tabs[self.cur].doc.lines.len();
        let numbers = self.numbers();
        let digits = lines.to_string().len().max(3);
        let gw = if numbers { ui.measure_code(&"0".repeat(digits), (face.size * 0.82).round()) + 30.0 } else { 0.0 };
        let avail = (area[2] - gw - 2.0 * PAD - widgets::BAR_ZONE).max(120.0);
        let prose_col = self.set.wrap && !mono && !numbers;
        let text_w = if prose_col { avail.min(COLUMN) } else { avail };
        let wrap_w = self.set.wrap.then_some(text_w);
        let text_x = area[0] + gw + PAD + if prose_col { (avail - text_w) / 2.0 } else { 0.0 };

        // ---- keys, then the layout they act on
        {
            let t = &mut self.tabs[self.cur];
            t.layout.build(&t.doc, ui, face, wrap_w);
        }
        let keys = std::mem::take(&mut self.keys);
        if !keys.is_empty() {
            for k in keys {
                self.key_in(k, ui, host);
                let t = &mut self.tabs[self.cur];
                t.layout.build(&t.doc, ui, face, wrap_w);
            }
        }
        let find_n = self.hits();
        let hits = std::mem::take(&mut self.find.hits);
        let t = &mut self.tabs[self.cur];
        t.layout.build(&t.doc, ui, face, wrap_w);
        let top = PAD;
        let content_h = t.layout.height(face) + top + area[3] * 0.35;

        // ---- keep the caret in sight
        if t.reveal {
            t.reveal = false;
            let row = t.layout.row_of(t.doc.cur);
            let y = top + row as f32 * lh;
            let (a, b) = (y - lh, y + lh * 2.0);
            widgets::reveal(&mut t.scroll, a.max(0.0), b, area[3]);
            if wrap_w.is_none() {
                let cx = t.layout.x_of(&t.doc, ui, face, t.doc.cur);
                let view = avail;
                if cx < t.hscroll + 20.0 {
                    t.hscroll = (cx - 60.0).max(0.0);
                } else if cx > t.hscroll + view - 30.0 {
                    t.hscroll = cx - view + 60.0;
                }
            }
        }
        if wrap_w.is_some() {
            t.hscroll = 0.0;
        }

        // the text lies under the scroll bar's column; a press there is the bar's
        let s = widgets::scroll_area(ui, area, content_h, &mut t.scroll);
        let off = s.offset;
        let on_text = inside(ui.mouse, [area[0], area[1], area[2] - widgets::BAR_ZONE, area[3]]);
        let n_rows = t.layout.rows.len();
        let mouse_row = |ui: &Ui<'_>| (((ui.mouse[1] - area[1] - top + off) / lh).floor().max(0.0) as usize).min(n_rows.saturating_sub(1));
        if on_text && !ui.held {
            ui.want_cursor(if ui.mouse[0] < text_x - 8.0 { Cursor::Pointer } else { Cursor::Text });
        }
        if ui.click && on_text && self.confirm.is_none() && self.menu.is_none() {
            self.focus = Focus::Doc;
            let row = mouse_row(ui);
            if numbers && ui.mouse[0] < text_x - 10.0 {
                t.doc.select_line(t.layout.rows[row].line);
            } else {
                let p = t.layout.pos_at(&t.doc, ui, face, row, ui.mouse[0] - text_x + t.hscroll);
                if ui.double {
                    t.doc.select_word(p);
                } else if ui.mods.shift {
                    t.doc.go(p, true);
                } else {
                    t.doc.cur = p;
                    t.doc.anchor = Some(p);
                    t.dragging = true;
                }
                t.goal = None;
            }
        }
        if t.dragging {
            if ui.held {
                if ui.mouse[1] < area[1] + 12.0 {
                    t.scroll -= 10.0;
                } else if ui.mouse[1] > area[1] + area[3] - 12.0 {
                    t.scroll += 10.0;
                }
                let row = mouse_row(ui);
                let p = t.layout.pos_at(&t.doc, ui, face, row, ui.mouse[0] - text_x + t.hscroll);
                t.doc.cur = p;
                host.redraw = true;
            } else {
                t.dragging = false;
                if t.doc.anchor == Some(t.doc.cur) {
                    t.doc.anchor = None;
                }
            }
        }

        // ---- what is on screen
        let rows = &t.layout.rows;
        let first = (((off - top) / lh).floor().max(0.0) as usize).min(rows.len());
        let last = ((((off + area[3] - top) / lh).ceil().max(0.0) as usize) + 1).min(rows.len());
        let caret_row = t.layout.row_of(t.doc.cur);
        let sel = t.doc.selection();
        let blank = ui.measure_code(" ", face.size).max(face.size * 0.3);
        ui.push_clip([area[0], area[1], area[2] - 2.0, area[3]]);
        let colour = |tok: Tok| -> ([f32; 3], f32) {
            match (tok, dark) {
                (Tok::Comment, _) => (ink, 0.45),
                (Tok::Str, true) => ([0.55, 0.85, 0.55], 1.0),
                (Tok::Str, false) => ([0.12, 0.50, 0.20], 1.0),
                (Tok::Num, true) => ([0.95, 0.70, 0.40], 1.0),
                (Tok::Num, false) => ([0.75, 0.40, 0.05], 1.0),
                (Tok::Keyword, true) => ([0.78, 0.58, 0.96], 1.0),
                (Tok::Keyword, false) => ([0.55, 0.25, 0.75], 1.0),
                (Tok::Type, true) => ([0.45, 0.78, 0.95], 1.0),
                (Tok::Type, false) => ([0.05, 0.45, 0.65], 1.0),
                (Tok::Plain, _) => (ink, 0.92),
            }
        };
        let current_hit = sel.filter(|s| hits.contains(s));
        for ri in first..last {
            let row = rows[ri];
            let y = area[1] + top + ri as f32 * lh - off;
            let base = y + lh * 0.5 + face.size * 0.34;
            let line = &t.doc.lines[row.line];
            let cs: Vec<char> = line.chars().collect();
            let seg = |a: usize, b: usize| -> String { cs[a.min(cs.len())..b.min(cs.len())].iter().collect() };
            let x0 = text_x - t.hscroll;
            // the line of the caret
            if ri == caret_row && sel.is_none() && self.focus == Focus::Doc {
                ui.fill([area[0] + gw * 0.5, y, area[2] - gw * 0.5 - widgets::BAR_ZONE, lh], 6.0, ink, if dark { 0.06 } else { 0.045 });
            }
            // search matches
            for h in hits.iter().filter(|h| h.0.line == row.line && h.0.col < row.b.max(row.a + 1) && h.1.col > row.a) {
                let (a, b) = (h.0.col.max(row.a), h.1.col.min(row.b));
                let (xa, xb) = (face.width(ui, &seg(row.a, a)), face.width(ui, &seg(row.a, b)));
                let cur = current_hit == Some(*h);
                ui.fill([x0 + xa, y + 2.0, xb - xa, lh - 4.0], 4.0, [1.0, 0.78, 0.2], if cur { 0.6 } else { 0.32 });
            }
            // selection
            if let Some((a, b)) = sel {
                if (a.line, row.a) <= (row.line, usize::MAX) && a.line <= row.line && row.line <= b.line {
                    let from = if a.line == row.line { a.col.max(row.a) } else { row.a };
                    let to = if b.line == row.line { b.col.min(row.b) } else { row.b };
                    let ends_line = row.b >= cs.len();
                    if from <= to && (from < to || (ends_line && b.line > row.line)) && !(b.line == row.line && b.col < row.a) && !(a.line == row.line && a.col > row.b) {
                        let (xa, xb) = (face.width(ui, &seg(row.a, from)), face.width(ui, &seg(row.a, to)));
                        let more = if ends_line && b.line > row.line { blank } else { 0.0 };
                        ui.fill([x0 + xa, y, (xb - xa + more).max(2.0), lh], 3.0, accent, if dark { 0.38 } else { 0.28 });
                    }
                }
            }
            // the words
            if mono && lang.is_code() {
                let spans = lang::spans(lang, line);
                let mut at = row.a;
                let draw_plain = |ui: &mut Ui<'_>, a: usize, b: usize| {
                    if a < b {
                        let x = x0 + face.width(ui, &seg(row.a, a));
                        face.draw(ui, x, base, &seg(a, b), ink, 0.92);
                    }
                };
                for (sa, sb, tok) in spans.iter().filter(|s| s.1 > row.a && s.0 < row.b) {
                    let (sa, sb) = ((*sa).max(row.a), (*sb).min(row.b));
                    draw_plain(ui, at, sa);
                    let (c, al) = colour(*tok);
                    let x = x0 + face.width(ui, &seg(row.a, sa));
                    face.draw(ui, x, base, &seg(sa, sb), c, al);
                    at = sb;
                }
                draw_plain(ui, at, row.b);
            } else {
                face.draw(ui, x0, base, &seg(row.a, row.b), ink, 0.92);
            }
            // the caret
            if ri == caret_row && self.focus == Focus::Doc && host.activated {
                let cx = x0 + t.layout.x_of(&t.doc, ui, face, t.doc.cur);
                ui.fill([cx, y + 3.0, 2.0, lh - 6.0], 1.0, accent, 1.0);
            }
        }
        ui.pop_clip();
        // line numbers sit over the text's left edge, outside the horizontal scroll
        if numbers {
            ui.push_clip([area[0], area[1], gw, area[3]]);
            let sz = (face.size * 0.82).round();
            for ri in first..last {
                let row = rows[ri];
                if row.a != 0 {
                    continue;
                }
                let y = area[1] + top + ri as f32 * lh - off;
                let on = row.line == t.doc.cur.line;
                ui.text_code(area[0] + gw - 14.0, y + lh * 0.5 + sz * 0.34, &(row.line + 1).to_string(), sz, ink, if on { 0.75 } else { 0.32 }, Align::Right);
            }
            ui.pop_clip();
        }
        s.end(ui);
        self.find.hits = hits;
        let _ = find_n;
    }

}

impl App for Diple {
    fn start(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        self.draw_window(ui, size, host);
        if host.quit {
            self.flush_drafts();
            self.remember();
        }
    }

    fn tick(&mut self, host: &mut Host) {
        if self.draft_due.is_some_and(|d| Instant::now() >= d) {
            self.flush_drafts();
        }
        host.redraw |= self.dialog.is_some();
    }

    fn raw_key(&mut self, ev: &KeyEvent, m: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        host.redraw = true;
        if let Some(menu) = &mut self.menu {
            let k = match ev.keysym {
                Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
                Keysym::Escape => Some(Key::Esc),
                Keysym::Up => Some(Key::Up),
                Keysym::Down => Some(Key::Down),
                Keysym::Left => Some(Key::Left),
                Keysym::Right => Some(Key::Right),
                _ => None,
            };
            if let Some(k) = k {
                menu.key(k);
            }
            return true;
        }
        self.keys.push(KeyIn { sym: ev.keysym, text: ev.utf8.clone(), code: ev.raw_code, ctrl: m.ctrl, alt: m.alt, shift: m.shift });
        true
    }

    fn raw_pointer(&mut self, ev: &PointerEvt, _m: &Modifiers, host: &mut Host) -> bool {
        if let PointerKind::Press { button: 0x112, .. } = ev.kind {
            if let Some(i) = self.strip.tab_at(ev.pos) {
                self.close(i);
                host.redraw = true;
                return true;
            }
        }
        if let PointerKind::Press { button: 0x111, .. } = ev.kind {
            if inside(ev.pos, self.area) && self.menu.is_none() {
                let sel = self.tabs[self.cur].doc.selection().is_some();
                let items = vec![
                    Item::new(CUT, "Cut").key("Ctrl+X").enabled(sel),
                    Item::new(COPY, "Copy").key("Ctrl+C").enabled(sel),
                    Item::new(PASTE, "Paste").key("Ctrl+V"),
                    Item::sep(),
                    Item::new(SELECT_ALL, "Select All").key("Ctrl+A"),
                    Item::new(FIND, "Find…").key("Ctrl+F"),
                ];
                self.menu = Some(PopMenu::new(ev.pos, items));
                host.redraw = true;
                return true;
            }
        }
        false
    }

    fn clipboard(&mut self, text: String, host: &mut Host) {
        host.redraw = true;
        match self.paste_to {
            Focus::Doc => {
                let t = self.tab();
                t.doc.insert(&text);
                t.reveal = true;
                t.goal = None;
            }
            Focus::Query => self.find.q.insert(text.lines().next().unwrap_or("")),
            Focus::Repl => self.find.r.insert(text.lines().next().unwrap_or("")),
            Focus::Goto => self.goto.insert(text.trim()),
        }
    }

    fn dropped(&mut self, files: Vec<PathBuf>, text: String, host: &mut Host) {
        host.redraw = true;
        for f in files {
            self.open_path(f, true);
        }
        if !text.is_empty() {
            self.tab().doc.insert(&text);
        }
    }

    fn menus(&self) -> Vec<Menu> {
        self.menu_items()
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        self.command(id, host);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
    app::run(Config::new("Diple", "memrium-diple").size(1000, 720).min_size(480, 320).decorations(Decorations::Client), Diple::new(args, Settings::load()));
}

#[cfg(test)]
mod tests;
