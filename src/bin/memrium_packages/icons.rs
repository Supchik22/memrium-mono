//! The pictures of the packages. A package that is not installed has no launcher to say what its icon is, so the
//! installed icon themes are asked by name: the attribute's name, the package's name, its main program, the usual
//! variants (`org.gnome.X`, without `-bin`), and for installed programs the icon their launcher declares. The theme's
//! index is read on a thread at start; pictures are drawn by worker threads, only for the rows on screen.

use crate::catalog::{Pkg, Set};
use chebrium::app::Waker;
use chebrium::picture::Pic;
use memrium_core::apps::{IconIndex, IconSlot};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

/// the pictures are made this big (sharp for the 72 px icon of the details on a 1.5x screen)
pub const PX: u32 = 128;
/// pictures kept; past this the oldest go
const KEEP: usize = 360;

#[derive(Default)]
struct Jobs {
    queue: Vec<String>,
    taken: HashSet<String>,
}

pub struct Icons {
    index: Arc<IconSlot>,
    /// launcher id / program name → the icon its launcher names (installed programs)
    launchers: Arc<Mutex<HashMap<String, String>>>,
    /// a package's icon name as found (None: the theme has none for it)
    found: HashMap<Box<str>, Option<String>>,
    pics: HashMap<String, Option<Arc<Pic>>>,
    order: VecDeque<String>,
    jobs: Arc<(Mutex<Jobs>, Condvar)>,
    tx: Sender<(String, Option<image::RgbaImage>)>,
    rx: Receiver<(String, Option<image::RgbaImage>)>,
    wanted: Vec<String>,
    workers: bool,
    waker: Option<Waker>,
    /// draw the pictures right away instead of on workers (the tests)
    pub sync: bool,
}

/// Icon names to try for a package, the likeliest first.
pub fn candidates(name: &str, pname: &str, main: Option<&str>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut add = |s: String| {
        if !s.is_empty() && !v.contains(&s) {
            v.push(s);
        }
    };
    let lname = name.to_lowercase();
    add(name.to_string());
    add(pname.to_string());
    add(lname.clone());
    if let Some(m) = main {
        add(m.to_string());
    }
    for end in ["-bin", "-unwrapped", "-wayland", "-desktop", "-full", "-git", "-beta", "-stable", "-nightly", "-wrapped", "-qt", "-gtk", "-ce", "-cli"] {
        if let Some(s) = lname.strip_suffix(end) {
            add(s.to_string());
        }
    }
    let mut cap = lname.chars();
    if let Some(first) = cap.next() {
        let capital: String = first.to_uppercase().chain(cap).collect();
        add(format!("org.gnome.{capital}"));
        add(format!("org.kde.{lname}"));
        add(format!("com.github.{lname}"));
    }
    add(lname.replace('-', ""));
    add(lname.replace('-', "_"));
    v
}

impl Icons {
    pub fn new() -> Icons {
        let (tx, rx) = channel();
        Icons {
            index: Default::default(),
            launchers: Default::default(),
            found: HashMap::new(),
            pics: HashMap::new(),
            order: VecDeque::new(),
            jobs: Default::default(),
            tx,
            rx,
            wanted: Vec::new(),
            workers: false,
            waker: None,
            sync: false,
        }
    }

    /// Read the icon theme and the launchers on threads; the window is woken when they are there.
    pub fn start(&mut self, waker: Waker) {
        let (slot, w) = (self.index.clone(), waker.clone());
        std::thread::spawn(move || {
            slot.set(IconIndex::build());
            w.wake();
        });
        let (map, w) = (self.launchers.clone(), waker.clone());
        std::thread::spawn(move || {
            let m = launcher_icons();
            *map.lock().unwrap() = m;
            w.wake();
        });
        self.waker = Some(waker);
    }

    /// The tests: the icon theme read now, on this thread.
    pub fn start_now(&mut self) {
        self.index.set(IconIndex::build());
        *self.launchers.lock().unwrap() = launcher_icons();
        self.sync = true;
    }

    fn start_workers(&mut self) {
        if self.workers {
            return;
        }
        self.workers = true;
        for _ in 0..2 {
            let (jobs, tx, waker, slot) = (self.jobs.clone(), self.tx.clone(), self.waker.clone(), self.index.clone());
            std::thread::spawn(move || loop {
                let name = {
                    let (lock, cv) = &*jobs;
                    let mut j = lock.lock().unwrap();
                    while j.queue.is_empty() {
                        j = cv.wait(j).unwrap();
                    }
                    let n = j.queue.remove(0);
                    j.taken.insert(n.clone());
                    n
                };
                let img = slot.get().and_then(|i| i.load(&name, PX));
                if tx.send((name, img)).is_err() {
                    break;
                }
                if let Some(w) = &waker {
                    w.wake();
                }
            });
        }
    }

    /// Before a frame: take the pictures that are done.
    pub fn begin_frame(&mut self) {
        self.wanted.clear();
        while let Ok((name, img)) = self.rx.try_recv() {
            self.jobs.0.lock().unwrap().taken.remove(&name);
            self.keep(name, img);
        }
    }

    fn keep(&mut self, name: String, img: Option<image::RgbaImage>) {
        let pic = img.map(|i| Arc::new(Pic::from_rgba(i.width(), i.height(), i.as_raw())));
        self.pics.insert(name.clone(), pic);
        self.order.push_back(name);
        while self.order.len() > KEEP {
            if let Some(old) = self.order.pop_front() {
                self.pics.remove(&old);
            }
        }
    }

    /// After a frame: only the pictures of what was on screen are made.
    pub fn end_frame(&mut self) {
        let wanted = std::mem::take(&mut self.wanted);
        if wanted.is_empty() {
            return;
        }
        if self.sync {
            let index = self.index.get();
            for n in wanted {
                let img = index.as_ref().and_then(|i| i.load(&n, PX));
                self.keep(n, img);
            }
            return;
        }
        self.start_workers();
        let (lock, cv) = &*self.jobs;
        let mut j = lock.lock().unwrap();
        j.queue = wanted.into_iter().filter(|n| !j.taken.contains(n)).collect();
        if !j.queue.is_empty() {
            cv.notify_all();
        }
    }

    /// The name the icon theme knows `p` by, if any (looked up once per package).
    fn name_of(&mut self, p: &Pkg, main: Option<&str>) -> Option<String> {
        if let Some(n) = self.found.get(&p.attr) {
            // a main program learnt later may still find one
            if n.is_some() || main.is_none() {
                return n.clone();
            }
        }
        let index = self.index.get()?;
        // libraries of the language sets have no icons; their names would only hit some program's
        if !matches!(p.set, Set::Top | Set::Kde) {
            self.found.insert(p.attr.clone(), None);
            return None;
        }
        let launchers = self.launchers.lock().unwrap();
        let tries = candidates(p.name(), &p.pname, main);
        let hit = tries
            .iter()
            .find_map(|c| launchers.get(&c.to_lowercase()).filter(|i| index.has_themed(i) || index.find(i, PX).is_some()).cloned())
            .or_else(|| tries.into_iter().find(|c| index.has_themed(c)));
        drop(launchers);
        self.found.insert(p.attr.clone(), hit.clone());
        hit
    }

    /// The picture of `p`, or None (not in the theme, or not made yet: draw the glyph meanwhile).
    pub fn get(&mut self, p: &Pkg, main: Option<&str>) -> Option<Arc<Pic>> {
        let name = self.name_of(p, main)?;
        match self.pics.get(&name) {
            Some(pic) => pic.clone(),
            None => {
                if !self.wanted.contains(&name) {
                    self.wanted.push(name);
                }
                None
            }
        }
    }
}

/// What tells a program with a window from the rest: the icon theme's application icons and the installed launchers.
/// None until both are read.
pub type GuiHints = (Arc<IconIndex>, HashMap<String, String>);

impl Icons {
    /// The icon of a package is this file (a Flathub app's own icon).
    pub fn preset(&mut self, attr: &str, file: &str) {
        self.found.insert(attr.into(), Some(file.to_string()));
    }

    pub fn gui_hints(&self) -> Option<GuiHints> {
        let index = self.index.get()?;
        let l = self.launchers.lock().ok()?;
        (!l.is_empty()).then(|| (index, l.clone()))
    }
}

/// Words of a description that say a program has a window, and words that say it is something else (a language, a
/// library, a tool for the command line), whatever icon the theme happens to have for its name.
const WINDOW_WORDS: [&str; 9] = ["gui", "graphical", "gtk", " qt", "desktop app", "desktop client", "wayland", "x11 ", "image viewer"];
const OTHER_WORDS: [&str; 16] = ["library", "command-line", "command line", "cli ", "interpreter", "programming language", "compiler", "framework", "toolkit", "bindings", "terminal", "daemon", "theme", "font", "plugin", "extension"];

/// Is `p` a program with a window? Only programs (the top level and KDE's) can be: one an installed launcher names,
/// one the icon theme has an application icon for, or one whose description says so; never one whose description
/// says it is a language, a library or a command-line tool.
pub fn is_gui(hints: &GuiHints, name: &str, pname: &str, desc: &str, set: Set) -> bool {
    if !matches!(set, Set::Top | Set::Kde) {
        return false;
    }
    let d = format!("{} ", desc.to_lowercase());
    let window_words = WINDOW_WORDS.iter().any(|w| d.contains(w));
    if !window_words && OTHER_WORDS.iter().any(|w| d.contains(w)) {
        return false;
    }
    let (index, launchers) = hints;
    let lname = name.to_lowercase();
    // looks for programs (themes, icon packs), not programs
    if ["-theme", "-themes", "-icons", "-icon-theme", "-cursors"].iter().any(|e| lname.ends_with(e)) {
        return false;
    }
    if launchers.contains_key(&lname) || launchers.contains_key(&pname.to_lowercase()) {
        return true;
    }
    // (only the names that are the package's own, and the app's name before an "-studio", "-desktop"... ending)
    let mut cap = lname.chars();
    let capital: String = cap.next().map(|f| f.to_uppercase().chain(cap).collect()).unwrap_or_default();
    let mut names = vec![name.to_string(), pname.to_string(), lname.clone(), format!("org.gnome.{capital}"), format!("org.kde.{lname}"), lname.trim_end_matches("-bin").to_string()];
    for end in ["-studio", "-desktop", "-app", "-gui", "-qt", "-gtk", "-editor", "-client", "-player"] {
        if let Some(s) = lname.strip_suffix(end) {
            names.push(s.to_string());
        }
    }
    let icon = names.iter().any(|c| !c.is_empty() && index.has_themed(c));
    icon || window_words
}

/// The installed launchers' icons, by launcher id, the last part of a reverse-domain id and the program's name.
fn launcher_icons() -> HashMap<String, String> {
    let mut m = HashMap::new();
    for a in memrium_core::apps::scan() {
        if a.icon.is_empty() || a.icon.starts_with('/') {
            continue;
        }
        let id = a.id.to_lowercase();
        let short = id.rsplit('.').next().unwrap_or(&id).to_string();
        let exe = a.exec.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").to_lowercase();
        for k in [id, short, exe] {
            if !k.is_empty() {
                m.entry(k).or_insert_with(|| a.icon.clone());
            }
        }
    }
    m
}
