//! The pictures the pages ask for by name (`SettingsCtx::app_icon` / `want_icons`): icons of programs and packs, cursor
//! previews, wallpaper thumbnails. The shell has an atlas for these; the program keeps its own list, a handle being the
//! place in it, and `Painter` turns `Draw::image(handle)` into the picture.

use chebrium::draw::Draw;
use chebrium::picture::Pic;
use chebrium::draw::Align;
use memrium_de::apps::{self, IconIndex};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

type Loaded = (String, Option<Pic>);
/// Wakes the window when a picture is ready (it draws, and so looks, only when something happens).
pub type Wake = Arc<std::sync::OnceLock<chebrium::app::Waker>>;

fn ring(wake: &Wake) {
    if let Some(w) = wake.get() {
        w.wake();
    }
}

pub struct Pictures {
    pub list: Vec<Arc<Pic>>,
    ids: HashMap<String, u32>,
    asked: HashSet<String>,
    /// per cursor slot, the key whose picture it holds
    cursors: HashMap<String, String>,
    jobs: Sender<String>,
    done: Receiver<Loaded>,
    thumbs: (Sender<Loaded>, Receiver<Loaded>),
    /// the names of the icons of the pack in use (for a widget's icon picker), read on a thread
    pub names: Arc<std::sync::OnceLock<Vec<String>>>,
    pub wake: Wake,
}

fn icon_names() -> Arc<std::sync::OnceLock<Vec<String>>> {
    let names: Arc<std::sync::OnceLock<Vec<String>>> = Arc::default();
    let out = names.clone();
    std::thread::spawn(move || out.set(IconIndex::build().names().to_vec()));
    names
}

fn pic_of(img: image::RgbaImage) -> Pic {
    Pic::from_rgba(img.width(), img.height(), &img)
}

/// The thread that finds and decodes icons (building an index of a theme takes a moment).
fn loader(wake: Wake) -> (Sender<String>, Receiver<Loaded>) {
    let (jobs, inbox) = channel::<String>();
    let (out, done) = channel::<Loaded>();
    std::thread::spawn(move || {
        let mut packs: HashMap<String, IconIndex> = HashMap::new();
        let mut own: Option<IconIndex> = None;
        let mut programs: Option<HashMap<String, String>> = None;
        for id in inbox {
            let img = if let Some((pack, icon)) = id.strip_prefix("pack:").and_then(|r| r.rsplit_once(':')) {
                packs.entry(pack.to_string()).or_insert_with(|| IconIndex::build_pack(pack)).load(icon, 128)
            } else if let Some((pack, icon)) = id.strip_prefix("page:").and_then(|r| r.split_once(':')) {
                image::open(memrium_de::iconrender::theme_dir().with_file_name(pack).join(format!("128x128/apps/{icon}.png"))).ok().map(|i| i.to_rgba8())
            } else if let Some(name) = id.strip_prefix("icon:") {
                own.get_or_insert_with(IconIndex::build).load(name, 128)
            } else {
                let icon = programs.get_or_insert_with(|| apps::scan().into_iter().map(|a| (a.id, a.icon)).collect()).get(&id).cloned();
                icon.and_then(|i| own.get_or_insert_with(IconIndex::build).load(&i, 128))
            };
            if out.send((id, img.map(pic_of))).is_err() {
                return;
            }
            ring(&wake);
        }
    });
    (jobs, done)
}

impl Pictures {
    pub fn new() -> Pictures {
        let wake = Wake::default();
        let (jobs, done) = loader(wake.clone());
        Pictures { wake, list: Vec::new(), ids: HashMap::new(), asked: HashSet::new(), cursors: HashMap::new(), jobs, done, thumbs: channel(), names: icon_names() }
    }

    /// The icon theme changed: every icon is looked up again. Handles in use stay good (the list is not emptied).
    pub fn forget_icons(&mut self) {
        (self.jobs, self.done) = loader(self.wake.clone());
        self.names = icon_names();
        self.ids.retain(|id, _| id.starts_with("wall:") || id.starts_with("cursor:"));
        self.asked.retain(|id| id.starts_with("wall:"));
    }

    pub fn handle(&self, id: &str) -> Option<u32> {
        self.ids.get(id).copied()
    }

    fn keep(&mut self, id: &str, pic: Pic) -> u32 {
        let pic = Arc::new(pic);
        if let Some(&h) = self.ids.get(id) {
            self.list[h as usize] = pic;
            return h;
        }
        let h = self.list.len() as u32;
        self.list.push(pic);
        self.ids.insert(id.to_string(), h);
        h
    }

    /// What a page showed without having it. True when a picture became ready at once (the page is to be drawn again).
    pub fn want(&mut self, ids: Vec<String>) -> bool {
        let mut ready = false;
        for id in ids {
            if id.starts_with("cursor:") {
                // one picture per place on the page, drawn over when what the place shows is another
                let slot = memrium_de::cursor::preview_slot(&id).to_string();
                if self.cursors.get(&slot) != Some(&id) {
                    if let Some((img, _)) = memrium_de::cursor::preview_image(&id) {
                        self.keep(&slot, pic_of(img));
                        self.cursors.insert(slot, id);
                        ready = true;
                    }
                }
            } else if !self.ids.contains_key(&id) && self.asked.insert(id.clone()) {
                let _ = self.jobs.send(id);
            }
        }
        ready
    }

    /// Make the thumbnails of these picture wallpapers on a thread; they come in under `wall:<path>`.
    pub fn thumbnails(&mut self, paths: Vec<std::path::PathBuf>) {
        let (tx, wake) = (self.thumbs.0.clone(), self.wake.clone());
        std::thread::spawn(move || {
            for p in paths {
                let pic = memrium_de::wallpapers::thumbnail(&p).map(pic_of);
                if tx.send((format!("wall:{}", p.to_string_lossy()), pic)).is_err() {
                    return;
                }
                ring(&wake);
            }
        });
    }

    /// Take in what the threads finished; true when something came.
    pub fn pump(&mut self) -> bool {
        let mut came = false;
        let loaded: Vec<Loaded> = self.done.try_iter().chain(self.thumbs.1.try_iter()).collect();
        for (id, pic) in loaded {
            if let Some(pic) = pic {
                self.keep(&id, pic);
                came = true;
            }
        }
        came
    }
}

/// The window's painter with the handles of `Pictures` understood.
pub struct Painter<'a> {
    pub d: &'a mut dyn Draw,
    pub pics: &'a [Arc<Pic>],
}

impl Draw for Painter<'_> {
    fn device_scale(&self) -> f32 {
        self.d.device_scale()
    }
    fn fill(&mut self, r: [f32; 4], radius: f32, c: [f32; 3], alpha: f32) {
        self.d.fill(r, radius, c, alpha);
    }
    fn grad(&mut self, r: [f32; 4], radius: f32, top: [f32; 3], bottom: [f32; 3], alpha: f32) {
        self.d.grad(r, radius, top, bottom, alpha);
    }
    fn glyph(&mut self, cx: f32, cy: f32, size: f32, icon: &str, c: [f32; 3], alpha: f32) {
        self.d.glyph(cx, cy, size, icon, c, alpha);
    }
    fn text(&mut self, x: f32, y: f32, text: &str, size: f32, bold: bool, c: [f32; 3], alpha: f32, align: Align) {
        self.d.text(x, y, text, size, bold, c, alpha, align);
    }
    fn measure(&mut self, text: &str, size: f32, bold: bool) -> f32 {
        self.d.measure(text, size, bold)
    }
    fn text_mono(&mut self, x: f32, y: f32, text: &str, size: f32, c: [f32; 3], alpha: f32, align: Align) {
        self.d.text_mono(x, y, text, size, c, alpha, align);
    }
    fn measure_mono(&mut self, text: &str, size: f32) -> f32 {
        self.d.measure_mono(text, size)
    }
    fn push_clip(&mut self, r: [f32; 4]) {
        self.d.push_clip(r);
    }
    fn pop_clip(&mut self) {
        self.d.pop_clip();
    }
    fn cover(&mut self, r: [f32; 4]) {
        self.d.cover(r);
    }
    fn mark(&self) -> (usize, usize) {
        self.d.mark()
    }
    fn cull(&mut self, from: (usize, usize), y0: f32, y1: f32) -> f32 {
        self.d.cull(from, y0, y1)
    }
    fn picture(&mut self, r: [f32; 4], pic: &Arc<Pic>, src: [f32; 4], alpha: f32) {
        self.d.picture(r, pic, src, alpha);
    }
    fn image(&mut self, r: [f32; 4], _radius: f32, handle: u32) {
        if let Some(pic) = self.pics.get(handle as usize) {
            self.d.picture(r, pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
        }
    }
    fn menu_glass(&mut self, r: [f32; 4], radius: f32, strength: f32, dark: bool) -> bool {
        self.d.menu_glass(r, radius, strength, dark)
    }
    fn bare_glass(&mut self, r: [f32; 4], radius: f32, strength: f32, dark: bool) -> bool {
        self.d.bare_glass(r, radius, strength, dark)
    }
    fn glass(&mut self, r: [f32; 4], radius: f32, strength: f32, dark: bool) {
        self.d.glass(r, radius, strength, dark);
    }
}
