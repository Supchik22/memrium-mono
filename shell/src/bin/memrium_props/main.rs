//! Memrium Properties: the window of a file or folder that the file manager's "Properties" opens, and that other programs
//! ask for through `org.freedesktop.FileManager1.ShowItemProperties`. Four pages, as people know them from KDE:
//! General (the name to change, the type, the program that opens it, where it is, how big, when), Permissions, Checksums
//! and Details (the rest, and for pictures what the camera recorded). OK applies what was changed, Cancel leaves it.
//!
//!   memrium_props <path>
//!
//! A fixed size, so the compositor floats it over the windows instead of tiling it.

mod exif;

use chebrium::app::{self, App, Config, Host};
use chebrium::appmenu::Item;
use chebrium::draw::Align;
use chebrium::popmenu::{self, Outcome, PopMenu};
use chebrium::ui::Ui;
use chebrium::widgets;
use memrium_core::fsops::{self, human_size, Kind};
use memrium_core::mimeapps::{self, Handler};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const W: u32 = 640;
const H: u32 = 520;
const PAD: f32 = 22.0;
const ROW: f32 = 34.0;
/// where the labels of the General page end (they are right-aligned) and its values begin
const LABEL_X: f32 = 150.0;
const VALUE_X: f32 = 172.0;
const TABS: [&str; 4] = ["General", "Permissions", "Checksums", "Details"];
/// what the checksums are made with: the label and the program that makes it
const SUMS: [(&str, &str); 4] = [("MD5", "md5sum"), ("SHA-1", "sha1sum"), ("SHA-256", "sha256sum"), ("SHA-512", "sha512sum")];

/// Folder contents, counted on a thread of its own: (files, folders, bytes, finished).
type Tally = Arc<Mutex<(u64, u64, u64, bool)>>;

#[derive(Clone, PartialEq, Debug)]
enum Sum {
    Working,
    Done(String),
    Failed,
}

const MENU_BASE: u32 = 100;

struct PropsApp {
    path: PathBuf,
    is_dir: bool,
    tab: usize,
    name: String,
    mime: String,
    handler: Option<Handler>,
    handlers: Vec<Handler>,
    menu: Option<PopMenu>,
    mode: u32,
    mode_was: u32,
    /// only the owner may change the permissions
    mine: bool,
    owner: String,
    tally: Option<Tally>,
    sums: Arc<Mutex<Vec<Sum>>>,
    sums_started: bool,
    compare: String,
    details: Vec<(String, String)>,
    created: String,
    scroll: f32,
    error: String,
    waker: Option<app::Waker>,
}

fn user_name(uid: u32) -> String {
    let p = unsafe { libc::getpwuid(uid) };
    if p.is_null() {
        return uid.to_string();
    }
    unsafe { std::ffi::CStr::from_ptr((*p).pw_name) }.to_string_lossy().to_string()
}

fn group_name(gid: u32) -> String {
    let g = unsafe { libc::getgrgid(gid) };
    if g.is_null() {
        return gid.to_string();
    }
    unsafe { std::ffi::CStr::from_ptr((*g).gr_name) }.to_string_lossy().to_string()
}

/// `rwxr-xr-x` for the low nine bits.
fn rwx(mode: u32) -> String {
    let mut s = String::new();
    for shift in [6, 3, 0] {
        let b = mode >> shift;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

fn count(dir: &Path, tally: &Tally, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        {
            let mut t = tally.lock().unwrap();
            if is_dir {
                t.1 += 1;
            } else {
                t.0 += 1;
                t.2 += m.len();
            }
        }
        if is_dir && depth < 64 {
            count(&e.path(), tally, depth + 1);
        }
    }
}

/// A checksum of the file by the system's own program, the first word of what it prints.
fn checksum(program: &str, path: &Path) -> Sum {
    std::process::Command::new(program)
        .arg("--")
        .arg(path)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().next().map(str::to_string))
        .map_or(Sum::Failed, Sum::Done)
}

impl PropsApp {
    fn new(path: PathBuf) -> PropsApp {
        let meta = std::fs::symlink_metadata(&path).ok();
        let is_dir = path.is_dir();
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        let mime = if is_dir { "inode/directory".to_string() } else { mimeapps::mime_of(&path) };
        let handlers = if is_dir { Vec::new() } else { mimeapps::handlers_for(&mime) };
        let handler = if is_dir { None } else { mimeapps::user_default(&mime).or_else(|| handlers.first().cloned()) };
        let mode = meta.as_ref().map_or(0, |m| m.permissions().mode() & 0o7777);
        let me = unsafe { libc::getuid() };
        let mine = meta.as_ref().is_some_and(|m| m.uid() == me || me == 0);
        let owner = meta.as_ref().map(|m| format!("{}:{}", user_name(m.uid()), group_name(m.gid()))).unwrap_or_default();
        let created = std::fs::metadata(&path).ok().and_then(|m| m.created().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| fsops::format_time(d.as_secs())).unwrap_or_default();

        let mut details: Vec<(String, String)> = Vec::new();
        details.push(("MIME type".into(), mime.clone()));
        if let Some(m) = &meta {
            if m.file_type().is_symlink() {
                details.push(("Links to".into(), std::fs::read_link(&path).map(|p| p.to_string_lossy().to_string()).unwrap_or_default()));
            }
            details.push(("Changed".into(), fsops::format_time(m.ctime().max(0) as u64)));
            details.push(("Owner".into(), owner.clone()));
            details.push(("Mode".into(), format!("{:04o}", m.permissions().mode() & 0o7777)));
            details.push(("Inode".into(), m.ino().to_string()));
            details.push(("Hard links".into(), m.nlink().to_string()));
            details.push(("Device".into(), format!("{}:{}", libc::major(m.dev()), libc::minor(m.dev()))));
        }
        if fsops::kind_of(&name, is_dir) == Kind::Image && !is_dir {
            if let Ok((w, h)) = image::image_dimensions(&path) {
                details.push(("Dimensions".into(), format!("{w} × {h} px")));
                details.push(("Megapixels".into(), format!("{:.1} MP", w as f64 * h as f64 / 1e6)));
            }
            if let Ok(data) = std::fs::read(&path) {
                details.extend(exif::read(&data));
            }
        }
        let tally = is_dir.then(|| {
            let t: Tally = Arc::new(Mutex::new((0, 0, 0, false)));
            let (t2, p2) = (t.clone(), path.clone());
            std::thread::spawn(move || {
                count(&p2, &t2, 0);
                t2.lock().unwrap().3 = true;
            });
            t
        });
        PropsApp {
            path,
            is_dir,
            tab: 0,
            name,
            mime,
            handler,
            handlers,
            menu: None,
            mode,
            mode_was: mode,
            mine,
            owner,
            tally,
            sums: Arc::new(Mutex::new(vec![Sum::Working; SUMS.len()])),
            sums_started: false,
            compare: String::new(),
            details,
            created,
            scroll: 0.0,
            error: String::new(),
            waker: None,
        }
    }

    /// Applies what was changed: the permissions, then the name. False when something could not be done.
    fn apply(&mut self) -> bool {
        if self.mode != self.mode_was {
            if let Err(e) = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(self.mode)) {
                self.error = format!("Could not change the permissions: {e}");
                return false;
            }
            self.mode_was = self.mode;
        }
        let was = self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let new = self.name.trim().to_string();
        if !new.is_empty() && new != was {
            if let Err(e) = fsops::rename(&self.path, &new) {
                self.error = format!("Could not rename: {e}");
                return false;
            }
        }
        true
    }

    fn start_sums(&mut self) {
        if self.sums_started || self.is_dir {
            return;
        }
        self.sums_started = true;
        for (i, (_, program)) in SUMS.iter().enumerate() {
            let (sums, path, waker) = (self.sums.clone(), self.path.clone(), self.waker.clone());
            std::thread::spawn(move || {
                let r = checksum(program, &path);
                sums.lock().unwrap()[i] = r;
                if let Some(w) = waker {
                    w.wake();
                }
            });
        }
    }

    // ---------------------------------------------------------------- pages

    fn general(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let kind = fsops::kind_of(&self.name, self.is_dir);
        ui.fill([PAD + 8.0, top + 8.0, 56.0, 56.0], 16.0, accent, 0.16);
        ui.glyph(PAD + 36.0, top + 36.0, 28.0, if self.is_dir { "folder" } else { kind.icon() }, accent, 1.0);
        ui.text_field([PAD + 84.0, top + 14.0, w - 2.0 * PAD - 84.0, 44.0], "props-name", &mut self.name);
        widgets::hline(ui, [PAD, top + 84.0, w - 2.0 * PAD, 1.0]);

        let mut y = top + 100.0;
        let mut row = |ui: &mut Ui<'_>, y: &mut f32, label: &str, value: &str| {
            ui.text(LABEL_X, *y + 18.0, &format!("{label}:"), 13.5, false, ink, 0.62, Align::Right);
            let v = widgets::fit(ui, value, 13.5, false, w - VALUE_X - PAD);
            ui.text(VALUE_X, *y + 18.0, &v, 13.5, false, ink, 0.95, Align::Left);
            *y += ROW;
        };
        let nice = if self.is_dir { "Folder".to_string() } else { format!("{} ({})", mimeapps::describe(&self.mime), self.mime) };
        row(ui, &mut y, "Type", &nice);
        if !self.is_dir {
            let program = self.handler.as_ref().map_or("—".to_string(), |h| h.name.clone());
            ui.text(LABEL_X, y + 18.0, "Open With:", 13.5, false, ink, 0.62, Align::Right);
            ui.text(VALUE_X, y + 18.0, &program, 13.5, false, ink, 0.95, Align::Left);
            let b = [w - PAD - 112.0, y + 1.0, 112.0, 32.0];
            if ui.button(b, "Change…", false) && !self.handlers.is_empty() {
                let items: Vec<Item> = self.handlers.iter().enumerate().map(|(i, h)| Item::new(MENU_BASE + i as u32, &h.name)).collect();
                self.menu = Some(PopMenu::new([b[0], b[1] + b[3] + 4.0], items));
                host.redraw = true;
            }
            y += ROW;
        }
        let place = self.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        row(ui, &mut y, "Location", &place);
        let size = match &self.tally {
            Some(t) => {
                let t = t.lock().unwrap();
                format!("{} ({} file{}, {} folder{}){}", human_size(t.2), t.0, if t.0 == 1 { "" } else { "s" }, t.1, if t.1 == 1 { "" } else { "s" }, if t.3 { "" } else { " …" })
            }
            None => std::fs::metadata(&self.path).map(|m| format!("{} ({} bytes)", human_size(m.len()), m.len())).unwrap_or_default(),
        };
        row(ui, &mut y, "Size", &size);
        let meta = std::fs::metadata(&self.path).ok();
        if !self.created.is_empty() {
            let c = self.created.clone();
            row(ui, &mut y, "Created", &c);
        }
        if let Some(m) = &meta {
            row(ui, &mut y, "Modified", &fsops::format_time(m.mtime().max(0) as u64));
            row(ui, &mut y, "Accessed", &fsops::format_time(m.atime().max(0) as u64));
        }
    }

    fn permissions(&mut self, ui: &mut Ui<'_>, w: f32, top: f32) {
        let ink = ui.ink;
        let mut y = top + 18.0;
        ui.text(LABEL_X, y + 14.0, "Owner:", 13.5, false, ink, 0.62, Align::Right);
        ui.text(VALUE_X, y + 14.0, &self.owner, 13.5, false, ink, 0.95, Align::Left);
        y += ROW + 6.0;
        widgets::hline(ui, [PAD, y - 4.0, w - 2.0 * PAD, 1.0]);
        y += 14.0;
        let cols = [VALUE_X, VALUE_X + 130.0, VALUE_X + 260.0];
        for (c, label) in ["Read", "Write", if self.is_dir { "Open folder" } else { "Run" }].iter().enumerate() {
            ui.text(cols[c], y + 12.0, label, 12.5, true, ink, 0.55, Align::Left);
        }
        y += 30.0;
        for (label, shift) in [("Owner", 6u32), ("Group", 3), ("Others", 0)] {
            ui.text(LABEL_X, y + 14.0, &format!("{label}:"), 13.5, false, ink, 0.62, Align::Right);
            for (c, bit) in [4u32, 2, 1].into_iter().enumerate() {
                let mut on = self.mode >> shift & bit != 0;
                let was = on;
                ui.checkbox(cols[c], y + 4.0, "", &mut on);
                if on != was && self.mine {
                    self.mode ^= bit << shift;
                }
            }
            y += ROW;
        }
        y += 8.0;
        ui.text(LABEL_X, y + 14.0, "Access:", 13.5, false, ink, 0.62, Align::Right);
        ui.text(VALUE_X, y + 14.0, &format!("{}   ({:03o})", rwx(self.mode), self.mode & 0o777), 13.5, false, ink, 0.95, Align::Left);
        if !self.mine {
            ui.text(VALUE_X, y + 14.0 + ROW, "Only the owner can change these.", 12.5, false, ink, 0.5, Align::Left);
        }
    }

    fn checksums(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, host: &mut Host) {
        let ink = ui.ink;
        if self.is_dir {
            ui.text(PAD, top + 40.0, "Checksums are made for files, not folders.", 13.5, false, ink, 0.6, Align::Left);
            return;
        }
        self.start_sums();
        let sums = self.sums.lock().unwrap().clone();
        if sums.iter().any(|s| *s == Sum::Working) {
            host.redraw = true;
        }
        let want = self.compare.trim().to_lowercase();
        let mut y = top + 14.0;
        for (i, (label, _)) in SUMS.iter().enumerate() {
            ui.text(LABEL_X - 40.0, y + 18.0, &format!("{label}:"), 13.5, false, ink, 0.62, Align::Right);
            let (text, matches) = match &sums[i] {
                Sum::Working => ("calculating …".to_string(), false),
                Sum::Failed => ("not available".to_string(), false),
                Sum::Done(h) => (h.clone(), !want.is_empty() && *h == want),
            };
            // a long hash is cut short: a click copies the whole of it
            let x = LABEL_X - 22.0;
            let shown = widgets::fit(ui, &text, 12.0, false, w - x - PAD);
            let r = [x - 6.0, y + 2.0, w - x - PAD + 12.0, 24.0];
            if let Sum::Done(h) = &sums[i] {
                if ui.hit(r) {
                    ui.fill(r, 6.0, ink, 0.07);
                    if ui.click {
                        host.copy = Some(h.clone());
                    }
                }
            }
            ui.text_raw(x, y + 18.0, &shown, 12.0, false, if matches { ui.accent } else { ink }, if matches { 1.0 } else { 0.9 }, Align::Left);
            y += ROW;
        }
        y += 10.0;
        widgets::hline(ui, [PAD, y, w - 2.0 * PAD, 1.0]);
        y += 16.0;
        ui.text(LABEL_X - 40.0, y + 20.0, "Compare:", 13.5, false, ink, 0.62, Align::Right);
        let field = [LABEL_X - 22.0, y, w - LABEL_X + 22.0 - PAD - 40.0, 32.0];
        ui.text_field(field, "props-compare", &mut self.compare);
        if !want.is_empty() {
            let ok = sums.iter().any(|s| matches!(s, Sum::Done(h) if *h == want));
            ui.glyph(w - PAD - 16.0, y + 16.0, 18.0, if ok { "check" } else { "x" }, if ok { ui.accent } else { [0.85, 0.25, 0.25] }, 1.0);
        }
        ui.text(LABEL_X - 22.0, y + 56.0, "Paste a checksum to see whether it matches. A click on a value copies it.", 12.0, false, ink, 0.5, Align::Left);
    }

    fn details(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, h: f32) {
        let ink = ui.ink;
        let view = [0.0, top, w, h - top];
        let content = self.details.len() as f32 * 28.0 + 24.0;
        let page = widgets::scroll_area(ui, view, content, &mut self.scroll);
        let mut y = page.y(14.0);
        for (label, value) in &self.details {
            ui.text(LABEL_X, y + 18.0, &format!("{label}:"), 13.0, false, ink, 0.62, Align::Right);
            let v = widgets::fit(ui, value, 13.0, false, w - VALUE_X - PAD - widgets::BAR_ZONE);
            ui.text(VALUE_X, y + 18.0, &v, 13.0, false, ink, 0.95, Align::Left);
            y += 28.0;
        }
        page.end(ui);
    }
}

impl App for PropsApp {
    fn start(&mut self, waker: app::Waker) {
        self.waker = Some(waker);
    }

    fn background(&self, look: &chebrium::theme::Appearance) -> ([f32; 3], f32) {
        (if look.dark { [0.115, 0.115, 0.115] } else { [0.955, 0.960, 0.972] }, 1.0)
    }

    fn tick(&mut self, host: &mut Host) {
        // a folder is still being counted: keep the numbers moving
        if self.tally.as_ref().is_some_and(|t| !t.lock().unwrap().3) {
            host.redraw = true;
        }
    }

    fn key(&mut self, key: chebrium::input::Key, mods: chebrium::input::KeyMods, host: &mut Host) {
        host.redraw = true;
        if let Some(m) = &mut self.menu {
            if m.key(key) {
                return;
            }
        }
        if key == chebrium::input::Key::Esc {
            host.quit = true;
        } else if key == chebrium::input::Key::Enter && !mods.ctrl && self.tab != 2 {
            if self.apply() {
                host.quit = true;
            }
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        let ink = ui.ink;
        let was = self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        host.title = Some(format!("Properties for {was}"));
        // an open menu is over everything: the page under it does not see the pointer
        let held = self.menu.is_some().then(|| popmenu::shield(ui));

        let mut tab = self.tab;
        ui.segmented([PAD - 6.0, 14.0, w - 2.0 * (PAD - 6.0), 34.0], &TABS, &mut tab);
        if tab != self.tab {
            self.tab = tab;
            self.scroll = 0.0;
            host.redraw = true;
        }
        let top = 56.0;
        match self.tab {
            0 => self.general(ui, w, top, host),
            1 => self.permissions(ui, w, top),
            2 => self.checksums(ui, w, top, host),
            _ => self.details(ui, w, top, h - 64.0),
        }

        // the bottom row: what went wrong, Cancel, OK
        widgets::hline(ui, [0.0, h - 62.0, w, 1.0]);
        if !self.error.is_empty() {
            let e = widgets::fit(ui, &self.error, 12.5, false, w - 2.0 * PAD - 250.0);
            ui.text(PAD, h - 29.0, &e, 12.5, false, [0.85, 0.25, 0.25], 1.0, Align::Left);
        }
        if ui.button([w - PAD - 112.0, h - 50.0, 112.0, 36.0], "Cancel", false) {
            host.quit = true;
        }
        if ui.button([w - PAD - 112.0 - 10.0 - 112.0, h - 50.0, 112.0, 36.0], "OK", true) && self.apply() {
            host.quit = true;
        }
        let _ = ink;

        if let (Some(m), Some(held)) = (self.menu.as_mut(), held) {
            let out = m.draw(ui, held, size);
            host.redraw |= m.animating();
            match out {
                Outcome::Open => {}
                Outcome::Chosen(id) => {
                    self.menu = None;
                    if let Some(hd) = self.handlers.get((id - MENU_BASE) as usize).cloned() {
                        match mimeapps::set_default(&self.mime, &hd.id) {
                            Ok(()) => self.handler = Some(hd),
                            Err(e) => self.error = format!("Could not change the program: {e}"),
                        }
                    }
                }
                Outcome::Closed => self.menu = None,
            }
            host.redraw = true;
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(fsops::home);
    // an address `file://…` (from a program that asks the desktop) is taken as the file it points to
    let path = path.to_str().filter(|p| p.starts_with("file://")).and_then(fsops::path_of_uri).unwrap_or(path);
    app::run(Config::new("Memrium Properties", "memrium-props").size(W, H).min_size(W, H).resizable(false), PropsApp::new(path));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chebrium::canvas::Canvas;
    use chebrium::soft::{Gfx, SoftDraw};
    use chebrium::style::Style;
    use chebrium::ui::State;

    fn frame(app: &mut PropsApp, dark: bool, scale: f32) -> Vec<u8> {
        let (pw, ph) = ((W as f32 * scale) as usize, (H as f32 * scale) as usize);
        let mut state = State::default();
        let mut gfx = Gfx::new();
        let mut buf = vec![0u8; pw * ph * 4];
        let mut canvas = Canvas::new(&mut buf, pw, ph);
        canvas.clear(if dark { [29, 29, 29] } else { [244, 245, 248] }, 1.0);
        let mut painter = SoftDraw::new(&mut canvas, &mut gfx).scaled(scale);
        let dt = state.begin_frame();
        let mut ui = Ui::new(&mut painter, &mut state, Style::new(dark, [0.23, 0.55, 1.0]), dt);
        let mut host = Host::default();
        app.draw(&mut ui, [W as f32, H as f32], &mut host);
        let seen = ui.edit_seen;
        state.end_frame(seen);
        buf
    }

    fn scratch(tag: &str, name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("memrium-props-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, "hello properties\n").unwrap();
        p
    }

    #[test]
    fn every_page_is_drawn_and_ok_applies_the_name_and_the_permissions() {
        let file = scratch("pages", "demydov.xyz.txt");
        let mut app = PropsApp::new(file.clone());
        for tab in 0..4 {
            app.tab = tab;
            for dark in [false, true] {
                let buf = frame(&mut app, dark, 1.0);
                assert!(buf.chunks(4).any(|p| p[0] != buf[0] || p[1] != buf[1]), "tab {tab} drew nothing");
            }
        }
        // the checksums arrive from the system's programs
        for _ in 0..100 {
            if app.sums.lock().unwrap().iter().all(|s| *s != Sum::Working) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let sums = app.sums.lock().unwrap().clone();
        assert!(matches!(&sums[0], Sum::Done(h) if h.len() == 32), "{sums:?}");
        assert!(matches!(&sums[2], Sum::Done(h) if h.len() == 64), "{sums:?}");
        // OK: a new name and group write removed
        app.name = "renamed.txt".into();
        app.mode = 0o600;
        assert!(app.apply());
        let now = file.with_file_name("renamed.txt");
        assert!(now.exists() && !file.exists());
        assert_eq!(std::fs::metadata(&now).unwrap().permissions().mode() & 0o777, 0o600);
        // a name that is taken is refused and said
        std::fs::write(file.with_file_name("taken.txt"), "x").unwrap();
        let mut again = PropsApp::new(now.clone());
        again.name = "taken.txt".into();
        assert!(!again.apply() && again.error.contains("already exists"), "{}", again.error);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    /// `TMP_SHOT=/dir cargo test -p memrium-de --bin memrium_props props_shot` saves the four pages, light and dark.
    #[test]
    fn props_shot() {
        let Ok(dir) = std::env::var("TMP_SHOT") else { return };
        let scale: f32 = std::env::var("TMP_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(2.5);
        let file = scratch("shot", "demydov.xyz.txt");
        let mut app = PropsApp::new(file.clone());
        for (tab, name) in ["general", "permissions", "checksums", "details"].iter().enumerate() {
            app.tab = tab;
            if tab == 2 {
                // the first look starts the sums; then they are waited for
                frame(&mut app, false, 1.0);
                for _ in 0..100 {
                    if app.sums.lock().unwrap().iter().all(|s| *s != Sum::Working) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            for dark in [false, true] {
                let mut buf = frame(&mut app, dark, scale);
                for p in buf.chunks_mut(4) {
                    p.swap(0, 2);
                }
                let out = format!("{dir}/props-{name}{}.png", if dark { "-dark" } else { "" });
                image::save_buffer(out, &buf, (W as f32 * scale) as u32, (H as f32 * scale) as u32, image::ColorType::Rgba8).expect("save");
            }
        }
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
