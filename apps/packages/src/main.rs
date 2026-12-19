//! Memrium Packages: browse the packages of the system's nixpkgs (installing comes later). A Chebrium window in the
//! desktop's liquid-glass style: categories and collections in a floating glass sidebar, a live search in the
//! toolbar, a list that only draws the rows on screen, and a card with the details of the package selected and the
//! lines to try it (`nix-shell -p`) or to put it in the system's configuration.
//!
//! The modules: `catalog` is the list itself (parsing, categories, installed ones, cache, ranked search), `source`
//! gets it from nix on threads, `icons` finds pictures in the icon themes, `view` draws.

mod catalog;
mod flakes;
mod flakes_view;
mod flathub;
mod fonts;
mod icons;
mod plugins;
mod readme;
mod source;
mod install;
mod trial;
mod view;

use catalog::{Installed, Pkg, Sort, View};
use chebrium::app::{self, App, Config, Decorations, Host, KeyEvent, Keysym, Modifiers, Waker};
use chebrium::appmenu::{Item, Menu};
use chebrium::input::{Key, KeyMods};
use chebrium::spring::Spring;
use chebrium::ui::Ui;
use source::{Meta, MetaAsker, Msg};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

/// Where the list stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// the cache is being read, nothing to show yet
    Starting,
    /// nix is making the list and there is no other yet (the first time): the attribute it is at
    Evaluating { since: Instant, at: String },
    /// a list is shown and nix makes a newer one
    Updating { at: String },
    Ready,
    Failed(String),
}

const SPRING: f32 = 2200.0;


/// Which programs have plugins in the list, and which.
fn plugin_map(pkgs: &[Pkg]) -> HashMap<u32, Vec<u32>> {
    let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
    for h in plugins::HOSTS.iter() {
        let Some(prog) = pkgs.iter().position(|p| &*p.attr == h.program) else { continue };
        let list: Vec<u32> = pkgs.iter().enumerate().filter(|(_, p)| h.plugin_name(&p.attr).is_some()).map(|(i, _)| i as u32).collect();
        if !list.is_empty() {
            m.insert(prog as u32, list);
        }
    }
    m
}

impl PackagesApp {
    /// Show the plugins of the selected program in the card (or the card again).
    pub fn toggle_plugins(&mut self) {
        if self.plugins_for.is_some() {
            self.plugins_for = None;
        } else if let Some(s) = self.sel.filter(|s| self.plugin_map.contains_key(s)) {
            self.plugins_for = Some(s);
            self.picked.clear();
            self.plugin_scroll = 0.0;
        }
    }

    /// The line that gives the program its installed plugins and the ones picked.
    pub fn plugins_line(&self, prog: u32) -> Option<String> {
        let h = plugins::host_for(&self.pkgs[prog as usize].attr)?;
        let list = self.plugin_map.get(&prog)?;
        let names: Vec<String> = list.iter().filter(|i| self.pkgs[**i as usize].installed || self.picked.contains(i)).filter_map(|i| h.plugin_name(&self.pkgs[*i as usize].attr).map(str::to_string)).collect();
        (!names.is_empty()).then(|| h.line(&names))
    }

    /// Show one of the plugins in the list and the card.
    pub fn go_to(&mut self, idx: u32) {
        self.plugins_for = None;
        if !self.shown.contains(&idx) {
            self.view = View::All;
            self.gui_only = false;
            self.query = self.pkgs[idx as usize].name().to_string();
            self.want_search = Some((self.query.clone(), true));
            self.answered = None;
            self.refilter();
        }
        self.sel = Some(idx);
        self.reveal = true;
    }
}

/// The menu bar's commands.
mod cmd {
    pub const COPY_SHELL: u32 = 1;
    pub const COPY_CONFIG: u32 = 2;
    pub const HOMEPAGE: u32 = 3;
    pub const REFRESH: u32 = 4;
    pub const FIND: u32 = 5;
    pub const QUIT: u32 = 6;
    pub const TRY: u32 = 7;
    pub const TILES: u32 = 8;
    pub const INSTALL: u32 = 9;
}

pub struct PackagesApp {
    pub pkgs: Vec<Pkg>,
    /// the system the list is for (`x86_64-linux`), for `nix eval`
    pub system: String,
    installed: Option<Installed>,
    pub counts: HashMap<View, usize>,
    pub view: View,
    pub query: String,
    /// what the list shows: indices into `pkgs`, best first
    pub shown: Vec<u32>,
    /// the view and query `shown` is the answer to
    answered: Option<(View, String, bool, Sort)>,
    /// only the programs with a window, and the order of the list
    pub gui_only: bool,
    pub sort: Sort,
    /// the menu of the sort pill
    pub menu: Option<chebrium::popmenu::PopMenu>,
    /// the package selected (an index into `pkgs`)
    pub sel: Option<u32>,
    /// tiles instead of rows, and how many tiles a row held when last drawn
    pub tiles: bool,
    pub cols: usize,
    pub scroll: f32,
    pub side_scroll: f32,
    /// bring the selected row into view on the next frame
    pub reveal: bool,
    /// put the keyboard into the search field on the next frame: (its text, everything selected)
    pub want_search: Option<(String, bool)>,
    /// the search field has the keyboard
    pub editing: bool,
    pub status: Status,
    /// details asked from nix, by attribute
    pub metas: HashMap<Box<str>, Result<Meta, String>>,
    /// the attribute whose details were asked for last
    asked: Option<Box<str>>,
    asker: Option<MetaAsker>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    waker: Option<Waker>,
    pub icons: icons::Icons,
    /// a short note at the bottom ("Copied"), and since when
    pub toast: Option<(String, Instant)>,
    /// the sidebar's and the list's gliding highlights: x, y, w, h (content coordinates) and opacity
    pub side_hl: chebrium::glide::Highlight,
    pub list_hl: chebrium::glide::Highlight,
    /// the rows as last drawn (for the tests and the pointer): package index and rectangle
    pub rows: Vec<(u32, [f32; 4])>,
    pub side_rows: Vec<(View, [f32; 4])>,
    /// the list's viewport as last drawn
    pub list_rect: [f32; 4],
    pub t0: Instant,
    /// the programs with a window (kept to mark a new list), and whether they are being looked for
    gui: Option<std::collections::HashSet<Box<str>>>,
    gui_asked: bool,
    /// trying packages: how each goes
    pub trials: HashMap<Box<str>, trial::Trial>,
    /// the nixpkgs attributes in the user's profile (these can be removed from here)
    pub profile: std::collections::HashSet<String>,
    /// the programs with a NixOS module of their own, read from the system's nixpkgs
    pub modules: std::collections::HashSet<String>,
    /// programs with plugins: the program's index -> its plugins' indices (into `pkgs`)
    pub plugin_map: HashMap<u32, Vec<u32>>,
    /// the plugins of this program are shown in the card, those picked for the line, and how far they are scrolled
    pub plugins_for: Option<u32>,
    pub picked: Vec<u32>,
    pub plugin_scroll: f32,
    /// Flathub: its apps, which are installed, finding the app of a nixpkgs package, its screenshots
    pub flat: Vec<flathub::FlatApp>,
    pub flat_inst: std::collections::HashSet<String>,
    flat_by_id: HashMap<String, usize>,
    /// nixpkgs programs that are on Flathub too: the attribute -> the app (they are one entry with two sources)
    flat_link: HashMap<Box<str>, usize>,
    /// the card of such a program shows its Flathub side
    pub use_flat: bool,
    matcher: flathub::Matcher,
    pub shots: flathub::Shots,
    /// the screenshot shown in the card, and the card's scroll and height as last drawn
    pub shot_at: usize,
    pub detail_scroll: f32,
    pub detail_h: f32,
    /// the package the card was last drawn for (a new one starts at the top, with its first screenshot)
    pub detail_for: Option<u32>,
    /// fonts drawn in themselves: the previews, the sizes asked, the fetches going on and what went wrong
    pub font_prev: fonts::Previews,
    pub font_sizes: HashMap<String, Option<u64>>,
    pub font_busy: std::collections::HashSet<String>,
    pub font_err: HashMap<String, String>,
    /// third-party flakes: their page
    pub flakes: flakes::Flakes,
    /// READMEs from GitHub, shown in the cards
    pub readmes: readme::Readmes,
}

impl PackagesApp {
    pub fn new() -> PackagesApp {
        let (tx, rx) = channel();
        PackagesApp {
            pkgs: Vec::new(),
            system: String::new(),
            installed: None,
            counts: HashMap::new(),
            view: View::All,
            query: String::new(),
            shown: Vec::new(),
            answered: None,
            gui_only: false,
            sort: Sort::Best,
            menu: None,
            sel: None,
            tiles: false,
            cols: 1,
            scroll: 0.0,
            side_scroll: 0.0,
            reveal: false,
            want_search: None,
            editing: false,
            status: Status::Starting,
            metas: HashMap::new(),
            asked: None,
            asker: None,
            tx,
            rx,
            waker: None,
            readmes: Default::default(),
            icons: icons::Icons::new(),
            toast: None,
            side_hl: Default::default(),
            list_hl: Default::default(),
            rows: Vec::new(),
            side_rows: Vec::new(),
            list_rect: [0.0; 4],
            t0: Instant::now(),
            gui: None,
            gui_asked: false,
            trials: HashMap::new(),
            profile: Default::default(),
            modules: catalog::program_modules(&source::current_source()),
            plugin_map: HashMap::new(),
            plugins_for: None,
            picked: Vec::new(),
            plugin_scroll: 0.0,
            flat: Vec::new(),
            flat_inst: Default::default(),
            flat_by_id: HashMap::new(),
            flat_link: HashMap::new(),
            use_flat: false,
            matcher: Default::default(),
            shots: Default::default(),
            shot_at: 0,
            detail_scroll: 0.0,
            detail_h: 0.0,
            detail_for: None,
            font_prev: Default::default(),
            font_sizes: HashMap::new(),
            font_busy: Default::default(),
            font_err: HashMap::new(),
            flakes: flakes::Flakes { store: flakes::Store::load(), ..Default::default() },
        }
    }

    // ---------------------------------------------------------------- the list

    /// A new list of packages arrived: it replaces the old one, keeping the selection where it can.
    pub fn set_catalog(&mut self, pkgs: Vec<Pkg>, system: String) {
        let mut pkgs = self.with_flathub(pkgs);
        let keep = self.selected().map(|p| p.attr.clone());
        if let Some(i) = &self.installed {
            i.mark(&mut pkgs);
        }
        if let Some(g) = &self.gui {
            for p in pkgs.iter_mut() {
                p.gui = g.contains(&p.attr);
            }
        }
        self.gui_asked &= self.gui.is_some();
        self.pkgs = pkgs;
        if !system.is_empty() {
            self.system = system;
        }
        self.counts = catalog::counts(&self.pkgs);
        self.plugin_map = plugin_map(&self.pkgs);
        self.plugins_for = None;
        self.picked.clear();
        self.answered = None;
        self.sel = None;
        self.refilter();
        if let Some(a) = keep {
            if let Some(i) = self.pkgs.iter().position(|p| p.attr == a) {
                self.sel = Some(i as u32);
            }
        }
        if self.sel.is_none() {
            self.sel = self.shown.first().copied();
        }
    }

    pub fn set_installed(&mut self, i: Installed) {
        i.mark(&mut self.pkgs);
        self.installed = Some(i);
        self.counts = catalog::counts(&self.pkgs);
        if self.view == View::Installed {
            self.answered = None;
            self.refilter();
        }
    }

    /// Bring `shown` up to date with the view and the query (only when they changed). A query that only grew is looked
    /// for among the earlier answer.
    pub fn refilter(&mut self) {
        let now = (self.view, self.query.trim().to_lowercase(), self.gui_only, self.sort);
        if self.answered.as_ref() == Some(&now) {
            return;
        }
        let within = match &self.answered {
            Some((v, q, g, _)) if *v == now.0 && *g == now.2 && now.1.starts_with(q.as_str()) => Some(std::mem::take(&mut self.shown)),
            _ => None,
        };
        self.shown = catalog::filter_gui(&self.pkgs, self.view, self.gui_only, &self.query, within.as_deref());
        catalog::sort(&self.pkgs, &mut self.shown, self.sort);
        self.answered = Some(now);
        // the selection stays when it is still there, else the best match is selected
        if !self.sel.is_some_and(|s| self.shown.contains(&s)) {
            self.sel = self.shown.first().copied();
            self.scroll = 0.0;
        }
        self.reveal = true;
    }

    pub fn set_view(&mut self, v: View) {
        if self.view != v {
            self.view = v;
            self.scroll = 0.0;
            self.sel = None;
            self.refilter();
            if v == View::Flakes {
                flakes::start(flakes::Job::Look, self.tx.clone(), self.waker.clone());
                if self.flakes.store.enabled && self.flakes.asked.is_none() {
                    self.search_flakes(String::new());
                }
            }
        }
    }

    pub fn selected(&self) -> Option<&Pkg> {
        self.sel.and_then(|i| self.pkgs.get(i as usize))
    }

    pub fn cursor(&self) -> Option<usize> {
        let s = self.sel?;
        self.shown.iter().position(|&i| i == s)
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let n = self.shown.len();
        if n == 0 {
            return;
        }
        let next = match self.cursor() {
            Some(c) => (c as isize).saturating_add(delta).clamp(0, n as isize - 1) as usize,
            None if delta >= 0 => 0,
            None => n - 1,
        };
        self.sel = Some(self.shown[next]);
        self.reveal = true;
    }

    /// The details of the selected package: asked from nix once. True when they were asked for now.
    fn want_meta(&mut self) -> bool {
        let Some(p) = self.selected().filter(|p| p.set != catalog::Set::Flathub) else { return false };
        if self.metas.contains_key(&p.attr) || self.asked.as_ref() == Some(&p.attr) || self.system.is_empty() {
            return false;
        }
        let attr = p.attr.clone();
        match &self.asker {
            Some(a) => {
                a.ask(&self.system, &attr);
                self.asked = Some(attr);
                true
            }
            None => false,
        }
    }

    /// The details of the selected package are on their way.
    pub fn meta_pending(&self) -> bool {
        self.selected().is_some_and(|p| self.asked.as_ref() == Some(&p.attr) && !self.metas.contains_key(&p.attr))
    }

    pub fn meta(&self) -> Option<&Result<Meta, String>> {
        self.selected().and_then(|p| self.metas.get(&p.attr))
    }

    /// Start (again) making the list with nix: `force` even when the cache is the current nixpkgs.
    pub fn reload(&mut self, force: bool) {
        let (tx, waker) = (self.tx.clone(), self.waker.clone());
        let first = self.pkgs.is_empty();
        if first {
            self.status = Status::Starting;
        }
        std::thread::spawn(move || source::load(tx, waker, force, first));
    }

    /// Take what the threads sent.
    pub fn take_messages(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle(m);
        }
    }

    pub fn handle(&mut self, m: Msg) {
        match m {
            Msg::Catalog { pkgs, system, fresh, .. } => {
                self.set_catalog(pkgs, system);
                if fresh {
                    self.status = Status::Ready;
                } else if self.status == Status::Starting {
                    // the cached list is shown; nix may still say a newer one is coming
                    self.status = Status::Ready;
                }
            }
            Msg::Installed(i) => self.set_installed(i),
            Msg::Profile(p) => self.profile = p,
            Msg::Progress(at) => {
                self.status = match &self.status {
                    _ if !self.pkgs.is_empty() => Status::Updating { at },
                    Status::Evaluating { since, .. } => Status::Evaluating { since: *since, at },
                    _ => Status::Evaluating { since: Instant::now(), at },
                }
            }
            Msg::Failed(e) => {
                if self.pkgs.is_empty() {
                    self.status = Status::Failed(e);
                } else {
                    self.status = Status::Ready;
                    self.note(&chebrium::i18n::trf("Could not update the list: {}", &[e]));
                }
            }
            Msg::UpToDate => {
                if !self.pkgs.is_empty() {
                    self.status = Status::Ready;
                }
            }
            Msg::Gui(set) => {
                for p in self.pkgs.iter_mut().filter(|p| p.set != catalog::Set::Flathub) {
                    // (a program with a desktop app on Flathub has a window, whatever the guess says)
                    p.gui = set.contains(&p.attr) || self.flat_link.get(&p.attr).is_some_and(|f| !self.flat[*f].console);
                }
                self.gui = Some(set);
                self.counts = catalog::counts(&self.pkgs);
                if self.gui_only || self.sort == Sort::GraphicalFirst {
                    self.answered = None;
                    self.refilter();
                }
            }
            Msg::Flathub(apps, inst) => {
                self.flat_by_id = apps.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
                self.matcher = flathub::Matcher::new(&apps);
                self.flat = apps;
                self.flat_inst = inst;
                for a in &self.flat {
                    if let Some(icon) = &a.icon {
                        self.icons.preset(&a.name, icon);
                    }
                }
                if !self.pkgs.is_empty() {
                    let pkgs = std::mem::take(&mut self.pkgs);
                    let system = self.system.clone();
                    self.set_catalog(pkgs, system);
                }
            }
            Msg::FlatInstalled(inst) => {
                self.flat_inst = inst;
                for p in self.pkgs.iter_mut() {
                    if p.set == catalog::Set::Flathub {
                        p.installed = self.flat_inst.contains(&*p.pname);
                    } else if let Some(f) = self.flat_link.get(&p.attr) {
                        p.flat_installed = self.flat_inst.contains(&self.flat[*f].id);
                    }
                }
                self.counts = catalog::counts(&self.pkgs);
                if self.view == View::Installed {
                    self.answered = None;
                    self.refilter();
                }
            }
            Msg::FontSize(attr, size) => {
                self.font_sizes.insert(attr, size);
            }
            Msg::FontReady(key, r) => {
                self.font_busy.remove(&key);
                self.font_prev.forget(&key);
                match r {
                    Ok(_) => {
                        self.font_err.remove(&key);
                    }
                    Err(e) => {
                        self.font_err.insert(key, e);
                    }
                }
            }
            Msg::Trial(attr, t) => {
                if let trial::Trial::Started(s) | trial::Trial::Failed(s) = &t {
                    self.note(s);
                }
                self.trials.insert(attr.into(), t);
            }
            Msg::Readme(repo, text) => self.readme_arrived(repo, text),
            Msg::Flake(done) => {
                if let Some(said) = self.flakes.finished(done) {
                    self.note(said);
                }
            }
            Msg::Meta(attr, m) => {
                if self.asked.as_deref() == Some(attr.as_str()) {
                    self.asked = None;
                }
                self.metas.insert(attr.into(), m);
            }
        }
    }

    /// The list with Flathub's apps put after nixpkgs' packages (the old ones of Flathub taken out first).
    fn with_flathub(&mut self, mut pkgs: Vec<Pkg>) -> Vec<Pkg> {
        pkgs.retain(|p| p.set != catalog::Set::Flathub);
        self.flat_link.clear();
        if self.flat.is_empty() {
            return pkgs;
        }
        // which nixpkgs program each app is (the one whose name is the app's own wins over a near one: `firefox`, not
        // `firefox-bin`); those apps are not listed again
        let mut best: HashMap<usize, (u8, usize, usize)> = HashMap::new();
        for (i, p) in pkgs.iter().enumerate() {
            if !matches!(p.set, catalog::Set::Top | catalog::Set::Kde) {
                continue;
            }
            let Some(f) = self.matcher.find(p.name(), &p.pname) else { continue };
            let a = &self.flat[f];
            let n = flathub::norm(p.name());
            let exact = n == flathub::norm(&a.name) || n == flathub::norm(a.id.rsplit('.').next().unwrap_or(""));
            let key = (if exact { 0 } else { 1 }, p.name().len(), i);
            if best.get(&f).is_none_or(|b| key < *b) {
                best.insert(f, key);
            }
        }
        let mut claimed = std::collections::HashSet::new();
        for (f, (_, _, i)) in best {
            let a = &self.flat[f];
            let p = &mut pkgs[i];
            p.linked = true;
            p.flat_installed = self.flat_inst.contains(&a.id);
            self.flat_link.insert(p.attr.clone(), f);
            claimed.insert(f);
        }
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (f, a) in self.flat.iter().enumerate() {
            if claimed.contains(&f) {
                continue;
            }
            // two apps of one name: the second is told apart by its id
            let name = if seen.insert(a.name.to_lowercase()) { a.name.clone() } else { format!("{} ({})", a.name, a.id) };
            let mut p = Pkg::flathub(&name, &a.id, &a.version, &a.summary, catalog::cat_of_desktop(&a.categories), !a.console);
            p.installed = self.flat_inst.contains(&a.id);
            pkgs.push(p);
        }
        pkgs
    }

    /// The Flathub app of a package: itself when it is one, else the app of the same name (programs only).
    pub fn flat_app(&self, p: &Pkg) -> Option<&flathub::FlatApp> {
        let i = match p.set {
            catalog::Set::Flathub => self.flat_by_id.get(&*p.pname).copied(),
            catalog::Set::Top | catalog::Set::Kde => self.flat_link.get(&p.attr).copied(),
            _ => None,
        }?;
        self.flat.get(i)
    }

    /// Fetch the selected font package and draw it in itself.
    pub fn fetch_font(&mut self) {
        let Some(p) = self.selected() else { return };
        let (key, attr) = (fonts::key_of(&p.pname, &p.version), p.attr.to_string());
        if self.font_busy.insert(key.clone()) {
            self.font_err.remove(&key);
            fonts::fetch(self.system.clone(), attr, key, self.tx.clone(), self.waker.clone());
        }
    }

    /// Ask how big the selected font package is (once).
    pub fn want_font_size(&mut self) {
        let Some(p) = self.selected() else { return };
        let attr = p.attr.to_string();
        if !self.font_sizes.contains_key(&attr) && !self.system.is_empty() {
            self.font_sizes.insert(attr.clone(), None);
            fonts::ask_size(self.system.clone(), attr, self.tx.clone(), self.waker.clone());
        }
    }

    /// Install, start or remove the selected Flathub app.
    pub fn flat_act(&mut self, what: flathub::Act) {
        let Some(id) = self.selected().and_then(|p| self.flat_app(p)).map(|a| a.id.clone()) else { return };
        let key = format!("flathub:{id}");
        if matches!(self.trials.get(key.as_str()), Some(trial::Trial::Fetching { .. })) {
            return;
        }
        flathub::act(id, key, what, self.tx.clone(), self.waker.clone());
    }

    /// Look for the programs with a window once the list and the icon theme are there (on a thread: 80 000 names).
    fn want_gui(&mut self) {
        if self.gui_asked || self.pkgs.is_empty() {
            return;
        }
        let Some(hints) = self.icons.gui_hints() else { return };
        self.gui_asked = true;
        let names: Vec<(Box<str>, String, Box<str>, Box<str>, catalog::Set)> = self.pkgs.iter().map(|p| (p.attr.clone(), p.name().to_string(), p.pname.clone(), p.desc.clone(), p.set)).collect();
        let (tx, waker) = (self.tx.clone(), self.waker.clone());
        std::thread::spawn(move || {
            let set = names.into_iter().filter(|(_, n, pn, d, s)| icons::is_gui(&hints, n, pn, d, *s)).map(|(a, ..)| a).collect();
            let _ = tx.send(Msg::Gui(set));
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    /// Fetch the selected package and start it, without installing it.
    pub fn try_selected(&mut self) {
        let Some(p) = self.selected() else { return };
        let attr = p.attr.to_string();
        if matches!(self.trials.get(attr.as_str()), Some(trial::Trial::Fetching { .. })) {
            return;
        }
        let main = self.meta().and_then(|m| m.as_ref().ok()).and_then(|m| m.main_program.clone());
        trial::start(self.system.clone(), attr, main, self.tx.clone(), self.waker.clone());
    }

    /// Put the selected package in the user's profile, or take it out again.
    pub fn install_selected(&mut self) {
        let Some(p) = self.selected().filter(|p| p.set != catalog::Set::Flathub && p.cat != catalog::Cat::Fonts) else { return };
        let attr = p.attr.to_string();
        if matches!(self.trials.get(install::key(&attr).as_str()), Some(trial::Trial::Fetching { .. })) {
            return;
        }
        let remove = self.profile.contains(&attr);
        install::start(self.system.clone(), attr, remove, self.tx.clone(), self.waker.clone());
    }

    pub fn note(&mut self, text: &str) {
        self.toast = Some((text.to_string(), Instant::now()));
    }

    // ---------------------------------------------------------------- what can be copied

    pub fn shell_line(p: &Pkg) -> String {
        format!("nix-shell -p {}", p.attr)
    }


    /// How the package goes into `configuration.nix` (see `catalog::config_line`).
    pub fn config_line(&self, p: &Pkg) -> String {
        catalog::config_line(p, &self.modules)
    }

    pub fn copy(&mut self, text: String, host: &mut Host) {
        host.copy = Some(text);
        self.note("Copied to the clipboard");
        host.redraw = true;
    }

    pub fn homepage(&self) -> Option<String> {
        if let Some(a) = self.selected().filter(|p| p.set == catalog::Set::Flathub || (p.linked && self.use_flat)).and_then(|p| self.flat_app(p)) {
            return (!a.homepage.is_empty()).then(|| a.homepage.clone());
        }
        self.meta().and_then(|m| m.as_ref().ok()).and_then(|m| m.homepage.clone())
    }

    pub fn open_homepage(&mut self) {
        if let Some(url) = self.homepage().filter(|u| u.starts_with("http://") || u.starts_with("https://")) {
            let _ = std::process::Command::new("xdg-open").arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
        }
    }

    pub fn command(&mut self, id: u32, host: &mut Host) {
        let p = self.selected().map(|p| (Self::shell_line(p), self.config_line(p)));
        match id {
            cmd::COPY_SHELL => {
                if let Some((s, _)) = p {
                    self.copy(s, host);
                }
            }
            cmd::COPY_CONFIG => {
                if let Some((_, c)) = p {
                    self.copy(c, host);
                }
            }
            cmd::HOMEPAGE => self.open_homepage(),
            cmd::REFRESH => {
                if !matches!(self.status, Status::Evaluating { .. } | Status::Updating { .. }) {
                    self.reload(true);
                    self.status = if self.pkgs.is_empty() { Status::Starting } else { Status::Updating { at: String::new() } };
                }
            }
            cmd::FIND => self.want_search = Some((self.query.clone(), true)),
            cmd::QUIT => host.quit = true,
            cmd::TRY => self.try_selected(),
            cmd::INSTALL => self.install_selected(),
            cmd::TILES => {
                self.tiles = !self.tiles;
                self.reveal = true;
            }
            _ => {}
        }
        host.redraw = true;
    }

    fn key_inner(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        // the list's keys mean nothing on the page of flakes
        if self.view == View::Flakes && !(mods.ctrl && matches!(key, Key::Char('q' | 'w'))) {
            return;
        }
        match key {
            Key::Enter => self.command(cmd::COPY_SHELL, host),
            Key::Esc if !self.query.is_empty() => {
                self.query.clear();
                self.refilter();
            }
            Key::Left if self.tiles => self.move_cursor(-1),
            Key::Right if self.tiles => self.move_cursor(1),
            Key::Up => self.move_cursor(if self.tiles { -(self.cols.max(1) as isize) } else { -1 }),
            Key::Down => self.move_cursor(if self.tiles { self.cols.max(1) as isize } else { 1 }),
            Key::PageUp => self.move_cursor(-10),
            Key::PageDown => self.move_cursor(10),
            Key::Home => self.move_cursor(isize::MIN / 2),
            Key::End => self.move_cursor(isize::MAX / 2),
            Key::F5 => self.command(cmd::REFRESH, host),
            Key::Char(c) if mods.ctrl => match c {
                'f' => self.command(cmd::FIND, host),
                't' => self.command(cmd::TRY, host),
                'g' => self.command(cmd::TILES, host),
                'c' => self.command(cmd::COPY_SHELL, host),
                'r' => self.command(cmd::REFRESH, host),
                'q' | 'w' => host.quit = true,
                _ => {}
            },
            // typing anywhere searches
            Key::Char(c) if !mods.alt && !c.is_control() && c != ' ' => {
                let mut q = self.query.clone();
                q.push(c);
                self.want_search = Some((q, false));
            }
            _ => {}
        }
    }
}

impl App for PackagesApp {
    fn start(&mut self, waker: Waker) {
        self.icons.start(waker.clone());
        self.asker = Some(MetaAsker::start(self.tx.clone(), waker.clone()));
        self.shots.start(waker.clone());
        flathub::start(self.tx.clone(), Some(waker.clone()));
        fonts::installed(self.tx.clone(), Some(waker.clone()));
        self.waker = Some(waker);
        self.reload(false);
    }

    fn tick(&mut self, _host: &mut Host) {
        self.take_messages();
        self.want_gui();
    }

    fn raw_key(&mut self, event: &KeyEvent, mods: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        // the list's keys work while the search field has the keyboard too
        if self.menu.is_some() || self.view == View::Flakes {
            return false;
        }
        let step = match event.keysym {
            Keysym::Up => -1,
            Keysym::Down => 1,
            Keysym::Page_Up => -10,
            Keysym::Page_Down => 10,
            _ => 0,
        };
        if step != 0 && !mods.alt {
            self.move_cursor(step);
            host.redraw = true;
            return true;
        }
        // Ctrl+F by the key's place, whatever the layout
        if mods.ctrl && !mods.alt && (event.raw_code == 33 || matches!(event.keysym, Keysym::f | Keysym::F)) {
            self.command(cmd::FIND, host);
            return true;
        }
        false
    }

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        host.redraw = true;
        if let Some(m) = &mut self.menu {
            m.key(key);
            return;
        }
        self.key_inner(key, mods, host);
    }

    fn menus(&self) -> Vec<Menu> {
        let some = self.sel.is_some();
        let busy = matches!(self.status, Status::Evaluating { .. } | Status::Updating { .. });
        vec![
            Menu::new("Package", vec![
                Item::new(cmd::TRY, "Try It").key("Ctrl+T").enabled(some).icon("play"),
                Item::new(cmd::COPY_SHELL, "Copy nix-shell Command").key("Enter").enabled(some).icon("terminal"),
                Item::new(cmd::COPY_CONFIG, "Copy Configuration Line").enabled(some).icon("copy"),
                Item::new(cmd::HOMEPAGE, "Open Homepage").enabled(self.homepage().is_some()).icon("external-link"),
                Item::sep(),
                Item::new(cmd::QUIT, "Quit").key("Ctrl+Q"),
            ]),
            Menu::new("View", vec![Item::new(cmd::FIND, "Search").key("Ctrl+F").icon("search"), Item::new(cmd::REFRESH, "Refresh the List").key("F5").enabled(!busy).icon("refresh-cw")]),
        ]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        self.command(id, host);
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        self.take_messages();
        self.draw_window(ui, size, host);
        // (one more frame shows that they are being read)
        host.redraw |= self.want_meta();
    }
}

fn main() {
    app::run(Config::new("Packages", "memrium-packages").size(1120, 720).min_size(880, 540).decorations(Decorations::Client), PackagesApp::new());
}

#[cfg(test)]
mod tests;
