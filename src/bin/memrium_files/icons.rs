//! The pictures of the entries: the icon theme's folder and file-type icons (as Dolphin shows them), the icons that
//! launchers declare, thumbnails of pictures and folder icons with a few of their photos on them. The indexes of the icon
//! themes are read on threads at start; thumbnails are made by a few worker threads, only for what is on screen.

use chebrium::app::Waker;
use chebrium::picture::Pic;
use memrium_core::apps::{IconIndex, IconSlot};
use memrium_core::fsops::{self, Entry, Kind};
use memrium_core::thumbs;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

/// the icons are drawn from pictures this big (sharp up to the largest icon size on a 1.5x screen)
const PX: u32 = 128;
/// file-type icons made per frame (each is an SVG drawn on the processor): the rest come in the next frames
const PER_FRAME: usize = 8;
/// thumbnails kept; past this the oldest go (a big photo folder is not kept whole in memory)
const MAX_THUMBS: usize = 400;

/// A thumbnail to make: its key, the file, and for a folder the folder icon the photos go onto.
type Job = (String, PathBuf, Option<image::RgbaImage>);

#[derive(Default)]
struct Jobs {
    queue: Vec<Job>,
    taken: HashSet<String>,
}

/// A picture made for the window, and the straight RGBA it was made from (the picture under the pointer in a drag).
#[derive(Clone)]
pub struct Icon {
    pub pic: Arc<Pic>,
    pub rgba: Arc<image::RgbaImage>,
}

impl Icon {
    fn new(img: image::RgbaImage) -> Icon {
        Icon { pic: Arc::new(Pic::from_rgba(img.width(), img.height(), img.as_raw())), rgba: Arc::new(img) }
    }
}

pub struct Icons {
    mime: Arc<IconSlot>,
    apps: Arc<IconSlot>,
    made: HashMap<String, Option<Icon>>,
    /// the icon each folder asks for in its `.directory` (a colour), read once
    folder_icons: HashMap<PathBuf, Option<String>>,
    folder_shapes: HashMap<PathBuf, Option<String>>,
    /// the colour of its own a folder was given ("Other…"), read once
    /// (the colour a folder is drawn in, and whether it is one of its own rather than a named one)
    folder_tints: HashMap<PathBuf, (Option<[f32; 3]>, bool)>,
    /// the icon of each folder by what is in it (`fsops::folder_emblem`), found once
    emblems: HashMap<PathBuf, Option<&'static str>>,
    /// whether each folder has nothing (visible) in it, read once
    empties: HashMap<PathBuf, bool>,
    /// the tags of each entry, read once
    tags: HashMap<PathBuf, Vec<String>>,
    thumbs: HashMap<String, Option<Icon>>,
    /// the order thumbnails came in, oldest first
    thumb_order: std::collections::VecDeque<String>,
    jobs: Arc<(Mutex<Jobs>, Condvar)>,
    tx: Sender<(String, Option<image::RgbaImage>)>,
    rx: Receiver<(String, Option<image::RgbaImage>)>,
    /// file-type icons still allowed this frame
    budget: usize,
    /// something asked for could not be had yet: draw again soon
    pub waiting: bool,
    /// thumbnails wanted this frame (handed to the workers by `end_frame`)
    wanted: Vec<Job>,
    workers: bool,
    waker: Option<Waker>,
}

fn is_song(path: &std::path::Path) -> bool {
    fsops::kind_of(&path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), false) == Kind::Audio
}

fn tile_picture(path: &std::path::Path) -> Option<image::RgbaImage> {
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg")) {
        return thumbs::thumbnail(path);
    }
    // (a phone sends a small preview: the size of its file does not matter)
    if !fsops::is_phone(path) && std::fs::metadata(path).map_or(true, |m| m.len() > 40_000_000) {
        return None;
    }
    use memrium_core::thumbcache;
    let kept = thumbcache::shared(path, || thumbs::picture(path).map(|i| (i.thumbnail(thumbcache::LARGE, thumbcache::LARGE).to_rgba8(), Vec::new())))?;
    let (w, h) = kept.img.dimensions();
    let side = w.min(h);
    (side > 0).then(|| image::imageops::crop_imm(&kept.img, (w - side) / 2, (h - side) / 2, side, side).to_image())
}

fn thumb_key(e: &Entry) -> String {
    format!("th:{}:{}", e.path.display(), e.modified)
}

fn folder_key(e: &Entry) -> String {
    format!("fp:{}:{}", e.path.display(), e.modified)
}

/// the key of a folder whose files are laid in the theme's empty folder (`thumbs::folder_contents`)
fn fan_key(e: &Entry) -> String {
    format!("ff:{}:{}", e.path.display(), e.modified)
}

impl Icons {
    pub fn new() -> Icons {
        let (tx, rx) = channel();
        Icons {
            mime: Default::default(),
            apps: Default::default(),
            made: HashMap::new(),
            folder_icons: HashMap::new(),
            folder_shapes: HashMap::new(),
            folder_tints: HashMap::new(),
            emblems: HashMap::new(),
            empties: HashMap::new(),
            tags: HashMap::new(),
            thumbs: HashMap::new(),
            thumb_order: Default::default(),
            jobs: Default::default(),
            tx,
            rx,
            budget: PER_FRAME,
            waiting: false,
            wanted: Vec::new(),
            workers: false,
            waker: None,
        }
    }

    /// Read the icon themes here and now (the tests draw without a window to wake).
    #[cfg(test)]
    pub fn start_blocking(&mut self) {
        self.mime.set(IconIndex::build_mime());
        self.apps.set(IconIndex::build());
    }

    /// Read the icon themes (on threads; the window is woken when they are ready) and start the thumbnail workers.
    pub fn start(&mut self, waker: Waker) {
        for (slot, mime) in [(self.mime.clone(), true), (self.apps.clone(), false)] {
            let w = waker.clone();
            std::thread::spawn(move || {
                slot.set(if mime { IconIndex::build_mime() } else { IconIndex::build() });
                w.wake();
            });
        }
        self.waker = Some(waker);
    }

    fn start_workers(&mut self) {
        if self.workers {
            return;
        }
        self.workers = true;
        let n = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 3));
        for _ in 0..n {
            let jobs = self.jobs.clone();
            let tx = self.tx.clone();
            let waker = self.waker.clone();
            let mime = self.mime.clone();
            std::thread::spawn(move || loop {
                let (key, path, base) = {
                    let (lock, cv) = &*jobs;
                    let mut j = lock.lock().unwrap();
                    while j.queue.is_empty() {
                        j = cv.wait(j).unwrap();
                    }
                    let job = j.queue.remove(0);
                    j.taken.insert(job.0.clone());
                    job
                };
                let img = match base {
                    None if key.starts_with("gl:") => tile_picture(&path),
                    // a folder of our theme: its files laid between the back and the front
                    Some(base) if path.is_dir() && key.starts_with("ff:") => mime.get().and_then(|index| thumbs::folder_contents(&base, &path, &|p| thumbs::file_sheet(&index, p))),
                    Some(base) if path.is_dir() => thumbs::folder_preview(&base, &path),
                    Some(base) if is_song(&path) => thumbs::audio_preview(Some(&base), &path),
                    // a text file: its start drawn on its page as a minimap
                    Some(base) => {
                        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        thumbs::code_preview(&base, &path, fsops::kind_of(&name, false) == Kind::Text)
                    }
                    None if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) => thumbs::pdf_preview(&path),
                    None => thumbs::thumbnail(&path),
                };
                if tx.send((key, img)).is_err() {
                    break;
                }
                if let Some(w) = &waker {
                    w.wake();
                }
            });
        }
    }

    /// Call before drawing a frame: takes the thumbnails that are done.
    pub fn begin_frame(&mut self) {
        self.budget = PER_FRAME;
        self.waiting = false;
        self.wanted.clear();
        while let Ok((key, img)) = self.rx.try_recv() {
            self.jobs.0.lock().unwrap().taken.remove(&key);
            self.thumbs.insert(key.clone(), img.map(Icon::new));
            self.thumb_order.push_back(key);
        }
        while self.thumb_order.len() > MAX_THUMBS {
            if let Some(k) = self.thumb_order.pop_front() {
                self.thumbs.remove(&k);
            }
        }
    }

    /// Call after the frame: only what was on screen is made (a fast scroll leaves nothing behind to decode).
    pub fn end_frame(&mut self) {
        let wanted = std::mem::take(&mut self.wanted);
        if wanted.is_empty() {
            return;
        }
        self.start_workers();
        let (lock, cv) = &*self.jobs;
        let mut j = lock.lock().unwrap();
        j.queue = wanted.into_iter().filter(|(k, ..)| !j.taken.contains(k)).collect();
        if !j.queue.is_empty() {
            cv.notify_all();
        }
    }

    /// A named icon from a theme index, made once.
    fn named(&mut self, key: String, names: &[&str], apps: bool) -> Option<Icon> {
        if let Some(i) = self.made.get(&key) {
            return i.clone();
        }
        let slot = if apps { &self.apps } else { &self.mime };
        let Some(index) = slot.get() else {
            self.waiting = true;
            return None;
        };
        if self.budget == 0 {
            self.waiting = true;
            return None;
        }
        self.budget -= 1;
        let icon = names.iter().find_map(|n| index.load(n, PX)).map(Icon::new);
        self.made.insert(key, icon.clone());
        icon
    }

    /// A program's icon by the name its desktop file gives (Open With).
    pub fn app(&mut self, name: &str) -> Option<Icon> {
        if name.is_empty() {
            return None;
        }
        // an icon given as a file
        if name.starts_with('/') {
            let key = format!("appf:{name}");
            if let Some(i) = self.made.get(&key) {
                return i.clone();
            }
            let i = memrium_core::apps::load_icon_file(std::path::Path::new(name), PX).map(Icon::new);
            self.made.insert(key, i.clone());
            return i;
        }
        self.named(format!("app:{name}"), &[name], true)
    }

    /// The theme's icon for the kind of `e` (or the icon its launcher declares).
    pub fn kind(&mut self, e: &Entry) -> Option<Icon> {
        if let Some((_, icon)) = e.app.as_ref().filter(|(_, i)| !i.is_empty()) {
            let icon = icon.clone();
            if let Some(i) = self.named(format!("app:{icon}"), &[icon.as_str()], true) {
                return Some(i);
            }
        }
        if e.is_dir {
            let (key, names) = self.folder_names(e);
            let refs: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
            // an empty folder has its own picture (the theme's `<name>-empty`, the same folder with nothing in it)
            if self.is_empty_dir(e) {
                let twins: Vec<String> = names.iter().map(|n| format!("{n}-empty")).collect();
                let all: Vec<&str> = twins.iter().map(|n| n.as_str()).chain(refs.iter().copied()).collect();
                let icon = self.named(format!("{key}:e"), &all, false);
                return self.in_colour(e, format!("{key}:e"), icon);
            }
            let icon = self.named(key.clone(), &refs, false);
            return self.in_colour(e, key, icon);
        }
        let names = fsops::icon_names(e);
        self.named(format!("fi:{}", names[0]), &names, false)
    }

    /// The icons a folder asks for, best first, and the key they are kept under: the icon in its `.directory` (one set in
    /// Dolphin, kept beside a colour too), else what is in it (a Rust project, a folder of songs ...), else its place
    /// (Documents, Downloads ...), else a plain folder: in its theme's colour when it has a named one and no mark.
    /// Any colour it has is laid over the marked ones (`in_colour`), so a red Music folder keeps its note.
    fn folder_names(&mut self, e: &Entry) -> (String, Vec<String>) {
        let names = fsops::icon_names(e);
        if let Some(mark) = self.mark_of(e) {
            let mut all = vec![mark.clone()];
            all.extend(names.iter().map(|n| n.to_string()));
            return (format!("fi:{mark}"), all);
        }
        if names[0] == "folder" {
            if let Some(own) = self.folder_icons.entry(e.path.clone()).or_insert_with(|| fsops::folder_icon(&e.path)).clone() {
                return (format!("fi:{own}"), vec![own, "folder".to_string()]);
            }
        }
        (format!("fi:{}", names[0]), names.iter().map(|n| n.to_string()).collect())
    }

    /// The mark of a folder: the icon it was given (not a colour), else what is in it. None for a folder of a place or a plain one.
    fn mark_of(&mut self, e: &Entry) -> Option<String> {
        if let Some(shape) = self.folder_shapes.entry(e.path.clone()).or_insert_with(|| fsops::folder_shape(&e.path)).clone() {
            return Some(shape);
        }
        if fsops::icon_names(e)[0] != "folder" || fsops::is_computer(&e.path) {
            return None;
        }
        self.emblems.entry(e.path.clone()).or_insert_with(|| fsops::folder_emblem(&e.path)).map(str::to_string)
    }

    /// Has the folder nothing in it that is shown (hidden files do not count)? Read once; a network folder is never
    /// said to be empty (looking costs a round trip).
    pub fn is_empty_dir(&mut self, e: &Entry) -> bool {
        if !e.is_dir || !e.path.is_absolute() || fsops::is_computer(&e.path) {
            return false;
        }
        *self.empties.entry(e.path.clone()).or_insert_with(|| {
            !fsops::is_network_path(&e.path) && std::fs::read_dir(&e.path).is_ok_and(|mut d| !d.any(|x| x.is_ok_and(|x| !x.file_name().to_string_lossy().starts_with('.'))))
        })
    }

    /// The empty folder of the same colour and mark as `e`'s (the ground for its files): None if the theme has none.
    fn folder_ground(&mut self, e: &Entry) -> Option<Icon> {
        let (key, names) = self.folder_names(e);
        let twins: Vec<String> = names.iter().map(|n| format!("{n}-empty")).collect();
        let refs: Vec<&str> = twins.iter().map(|n| n.as_str()).collect();
        let icon = self.named(format!("{key}:g"), &refs, false);
        self.in_colour(e, format!("{key}:g"), icon)
    }

    /// The colour laid over `e`'s icon: its own one, or the named one when the folder has a mark or a place (a plain
    /// folder of a named colour is the theme's own `folder-<colour>`, drawn as it is).
    fn tint_of(&mut self, e: &Entry) -> Option<[f32; 3]> {
        let (tint, own) = *self.folder_tints.entry(e.path.clone()).or_insert_with(|| (fsops::folder_tint(&e.path), fsops::folder_colour(&e.path).is_some()));
        if tint.is_some() && !own && self.mark_of(e).is_none() && fsops::icon_names(e)[0] == "folder" {
            return None;
        }
        tint
    }

    /// `icon` (kept under `key`) in the colour `e` was given, made once.
    fn in_colour(&mut self, e: &Entry, key: String, icon: Option<Icon>) -> Option<Icon> {
        let Some(c) = self.tint_of(e) else { return icon };
        let icon = icon?;
        let key = format!("{key}{}", memrium_core::colour::unit::to_hex(c));
        if let Some(made) = self.made.get(&key) {
            return made.clone();
        }
        let made = Some(Icon::new(fsops::recolour_folder(&icon.rgba, c)));
        self.made.insert(key, made.clone());
        made
    }

    /// What colour a folder has (part of the key of its picture with files in it: a change of colour writes over
    /// `.directory`, which does not change the folder's time).
    fn look_of(&mut self, e: &Entry) -> String {
        if !e.is_dir {
            return String::new();
        }
        let (key, _) = self.folder_names(e);
        format!(":{key}{}", self.tint_of(e).map(memrium_core::colour::unit::to_hex).unwrap_or_default())
    }

    /// The plain folder, to show a colour on (the colour card).
    pub fn plain_folder(&mut self) -> Option<Icon> {
        // (the empty twin first, as the folders with files are laid on: a theme ahead of ours may have only a line drawing)
        self.named("fi:plain".into(), &["folder-empty", "folder"], false)
    }

    /// What to draw for `e`: with `thumb`, the picture's own thumbnail (or the folder with its photos) once it is made,
    /// the file-type icon until then. None: no icon theme has one (draw the glyph).
    pub fn get(&mut self, e: &Entry, thumb: bool) -> Option<Icon> {
        let base = self.kind(e);
        let text = matches!(e.kind, Kind::Code | Kind::Text) && e.app.is_none() && e.size < 4_000_000 && thumbs::is_previewable_text(&e.path);
        let pdf = e.name.to_ascii_lowercase().ends_with(".pdf");
        let song = e.kind == Kind::Audio;
        // (a song without a cover gets its waveform on its type icon: like a text file, it waits for the icon)
        let text = text || song;
        if thumb && (e.is_dir || e.kind == Kind::Image || text || pdf) && !fsops::is_computer(&e.path) && !self.is_empty_dir(e) {
            // a folder of our theme gets its files laid in the empty folder; any other theme's folder gets photos on its body
            let waited = self.waiting;
            let ground = if e.is_dir { self.folder_ground(e) } else { None };
            let key = if e.is_dir && ground.is_some() { fan_key(e) } else if e.is_dir { folder_key(e) } else { thumb_key(e) };
            let key = key + &self.look_of(e);
            match self.thumbs.get(&key) {
                Some(Some(t)) => return Some(t.clone()),
                Some(None) => {}
                None => {
                    let folder_base = match &ground {
                        Some(g) => Some((*g.rgba).clone()),
                        None if e.is_dir || text => base.as_ref().map(|b| (*b.rgba).clone()),
                        None => None,
                    };
                    // (the theme's icons not read yet: wait, a picture made now would be the wrong kind)
                    let unsure = e.is_dir && ground.is_none() && self.waiting && !waited;
                    // a folder (or a text file) waits for its icon before its files (its lines) can go onto it
                    if !unsure && (!(e.is_dir || text) || folder_base.is_some()) {
                        self.wanted.push((key, e.path.clone(), folder_base));
                    }
                }
            }
        }
        base
    }

    /// The gallery's picture of a photo (or of a video on a phone, which makes its own previews): a square cut from its
    /// middle. None until it is made, or when it cannot be.
    pub fn tile(&mut self, e: &Entry) -> Option<Icon> {
        if !(e.kind == Kind::Image || (e.kind == Kind::Video && fsops::is_phone(&e.path))) {
            return None;
        }
        let key = format!("gl:{}:{}", e.path.display(), e.modified);
        match self.thumbs.get(&key) {
            Some(t) => t.clone(),
            None => {
                self.wanted.push((key, e.path.clone(), None));
                None
            }
        }
    }

    /// The tags of `e` (read from the file once).
    pub fn tags(&mut self, e: &Entry) -> Vec<String> {
        self.tags.entry(e.path.clone()).or_insert_with(|| if e.path.is_absolute() { fsops::tags_of(&e.path) } else { Vec::new() }).clone()
    }

    /// The icon theme changed, or the folder was read again: make the icons anew.
    pub fn forget(&mut self) {
        self.made.clear();
        self.folder_icons.clear();
        self.folder_shapes.clear();
        self.folder_tints.clear();
        self.emblems.clear();
        self.empties.clear();
        self.tags.clear();
    }
}
