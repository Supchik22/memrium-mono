use super::*;
use chebrium::canvas::Canvas;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::State;
use std::time::Duration;

/// The tests keep their settings, bookmarks, Trash and recent files in a folder of their own (never the user's).
fn sandbox() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let d = std::env::temp_dir().join(format!("memrium-files-env-{}", std::process::id()));
        let _ = std::fs::create_dir_all(d.join("config"));
        let _ = std::fs::create_dir_all(d.join("data"));
        std::env::set_var("XDG_CONFIG_HOME", d.join("config"));
        std::env::set_var("XDG_DATA_HOME", d.join("data"));
        std::env::remove_var("WAYLAND_DISPLAY");
    });
}

fn setup(tag: &str) -> (PathBuf, FilesApp) {
    sandbox();
    let dir = std::env::temp_dir().join(format!("memrium-files-app-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("note.txt"), "x").unwrap();
    std::fs::write(dir.join("Alpha.md"), "x").unwrap();
    let dir = dir.canonicalize().unwrap();
    (dir.clone(), FilesApp::new(dir, None))
}

/// Wait for the jobs to finish (answering a question with `answer` for all).
fn finish_jobs(app: &mut FilesApp, answer: Option<jobs::Answer>) {
    let t = Instant::now();
    while !app.jobs.is_empty() && t.elapsed() < Duration::from_secs(10) {
        app.poll_jobs();
        if let (Some(a), Some(ans)) = (app.ask.take(), answer) {
            a.answer(ans, true);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.jobs.is_empty(), "jobs did not finish");
}

#[test]
fn folders_come_first_and_the_filter_narrows_the_list() {
    let (dir, mut app) = setup("filter");
    assert_eq!(app.shown_len(), 3);
    assert!(app.at(0).is_dir);
    app.filter = "alp".into();
    app.apply_filter();
    assert_eq!(app.shown_len(), 1);
    assert_eq!(app.at(0).path, dir.join("Alpha.md"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn going_into_a_folder_and_back_up_selects_where_we_came_from() {
    let (dir, mut app) = setup("nav");
    app.go(dir.join("sub"));
    assert_eq!(app.cwd, dir.join("sub"));
    assert!(app.can_back());
    app.go_up();
    assert_eq!(app.cwd, dir);
    assert_eq!(app.sel, vec![dir.join("sub")]);
    app.go_back();
    assert_eq!(app.cwd, dir.join("sub"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shift_selects_a_range_and_the_type_ahead_jumps() {
    let (dir, mut app) = setup("sel");
    app.select_only(0);
    app.select_to(2);
    assert_eq!(app.sel.len(), 3);
    let mut host = Host::default();
    app.key_inner(Key::Char('n'), KeyMods::default(), &mut host);
    assert_eq!(app.sel, vec![dir.join("note.txt")]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_typed_location_opens_that_folder() {
    let (dir, mut app) = setup("typed");
    app.go_typed("sub");
    assert_eq!(app.cwd, dir.join("sub"));
    app.go_typed("/definitely/not/here");
    assert_eq!(app.cwd, dir.join("sub"));
    assert!(app.fm.note.contains("No such folder"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dropped_files_land_in_the_folder_shown() {
    let (dir, mut app) = setup("drop");
    let other = dir.join("sub").join("moved.txt");
    std::fs::write(&other, "y").unwrap();
    app.drop_files(vec![other.clone()], None, true);
    finish_jobs(&mut app, None);
    assert!(dir.join("moved.txt").exists() && other.exists(), "copied");
    assert_eq!(app.sel, vec![dir.join("moved.txt")], "the new file is selected");
    // and Undo takes the copy back (to the Trash)
    app.fm.undo_last();
    assert!(!dir.join("moved.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_taken_name_asks_and_replace_keeps_the_old_one_in_the_trash() {
    let (dir, mut app) = setup("conflict");
    let incoming = dir.join("sub").join("note.txt");
    std::fs::write(&incoming, "new one").unwrap();
    app.start_job(jobs::Op::Copy, vec![incoming.clone()], dir.clone());
    // the job waits for an answer
    let t = Instant::now();
    while app.ask.is_none() && t.elapsed() < Duration::from_secs(5) {
        app.poll_jobs();
        std::thread::sleep(Duration::from_millis(5));
    }
    let ask = app.ask.take().expect("asked");
    assert_eq!(ask.name, "note.txt");
    ask.answer(jobs::Answer::Replace, false);
    finish_jobs(&mut app, None);
    assert_eq!(std::fs::read_to_string(dir.join("note.txt")).unwrap(), "new one");
    // undo: the copy goes, the old file comes back from the Trash
    app.fm.undo_last();
    assert_eq!(std::fs::read_to_string(dir.join("note.txt")).unwrap(), "x");
    // keep both makes a second name
    app.start_job(jobs::Op::Copy, vec![incoming], dir.clone());
    finish_jobs(&mut app, Some(jobs::Answer::KeepBoth));
    assert!(dir.join("note (2).txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_big_copy_runs_on_and_can_be_stopped() {
    let (dir, mut app) = setup("stop");
    let big = dir.join("sub").join("big.bin");
    std::fs::write(&big, vec![7u8; 64 << 20]).unwrap();
    app.start_job(jobs::Op::Copy, vec![big], dir.clone());
    app.jobs[0].cancel();
    finish_jobs(&mut app, None);
    assert!(!dir.join("big.bin").exists(), "a stopped copy leaves nothing half done");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_query_searches_the_folders_below() {
    let (dir, mut app) = setup("search");
    std::fs::write(dir.join("sub").join("alpha-deep.txt"), "x").unwrap();
    app.set_query("alpha".into());
    assert!(app.searching() && app.mixed());
    let t = Instant::now();
    while app.search.as_ref().is_some_and(|s| !s.done()) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    app.take_search();
    let names: Vec<String> = (0..app.shown_len()).map(|i| app.at(i).name.clone()).collect();
    assert_eq!(names, vec!["Alpha.md", "alpha-deep.txt"]);
    app.set_query(String::new());
    assert_eq!(app.shown_len(), 3, "back to the folder");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tabs_keep_their_own_folder() {
    let (dir, mut app) = setup("tabs");
    let mut host = Host::default();
    app.new_tab(dir.join("sub"));
    assert_eq!((app.tabs.len(), app.tab), (2, 1));
    assert_eq!(app.cwd, dir.join("sub"));
    app.switch_tab(0);
    assert_eq!(app.cwd, dir);
    assert_eq!(app.tab_title(1), "sub");
    app.close_tab(0, &mut host);
    assert_eq!(app.cwd, dir.join("sub"));
    assert!(!host.quit);
    app.close_tab(0, &mut host);
    assert!(host.quit, "the last tab closes the window");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opened_files_show_in_recent() {
    let (dir, mut app) = setup("recent");
    memrium_core::recent::add(&dir.join("note.txt"), "test", "test %u");
    app.go(PathBuf::from(places::RECENT));
    assert!(app.recent() && app.pseudo() && app.mixed());
    assert!((0..app.shown_len()).any(|i| app.at(i).path == dir.join("note.txt")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rotating_turns_the_picture_in_its_file() {
    let (dir, _app) = setup("rot");
    let p = dir.join("wide.png");
    image::RgbaImage::from_pixel(4, 2, image::Rgba([9, 9, 9, 255])).save(&p).unwrap();
    assert_eq!(fsops::rotate_all(&[p.clone()], true), "Rotated 1 picture");
    assert_eq!(image::image_dimensions(&p).unwrap(), (2, 4));
    // the menu offers it for pictures, and the formats stay three
    let m = fsops::quick_edit_menu(&[p], memrium_core::files::cmd::CONVERT_BASE).unwrap();
    assert!(m.sub.iter().any(|i| i.id == memrium_core::files::cmd::ROTATE_LEFT));
    assert_eq!(m.sub.iter().filter(|i| i.label.starts_with("Convert to")).count(), 2, "own format left out");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- drawn without a window

const W: usize = 1100;
const H: usize = 680;

struct Rig {
    app: FilesApp,
    state: State,
    gfx: Gfx,
    host: Host,
    dark: bool,
    buf: Vec<u8>,
    /// the size of the window drawn
    w: usize,
    h: usize,
}

impl Rig {
    fn new(app: FilesApp, dark: bool) -> Rig {
        Rig { app, state: State::default(), gfx: Gfx::new(), host: Host::default(), dark, buf: Vec::new(), w: W, h: H }
    }

    fn frame(&mut self) {
        let (w, h) = (self.w, self.h);
        let mut buf = vec![0u8; w * h * 4];
        for (i, px) in buf.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let (r, g, b) = if self.dark { (0.10 + 0.10 * x, 0.12 + 0.08 * y, 0.22 + 0.12 * (1.0 - x)) } else { (0.62 + 0.25 * x, 0.74 + 0.1 * y, 0.95 - 0.1 * x) };
            px.copy_from_slice(&[(b * 255.0) as u8, (g * 255.0) as u8, (r * 255.0) as u8, 255]);
        }
        let mut canvas = Canvas::new(&mut buf, w, h);
        let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx);
        let dt = self.state.begin_frame();
        let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(self.dark, [0.20, 0.52, 0.95]), dt);
        self.app.tick(&mut self.host);
        let held = chebrium::chrome::strip_begin(&mut ui, &mut self.host);
        self.app.draw(&mut ui, [w as f32, h as f32], &mut self.host);
        if let Some(id) = chebrium::chrome::strip_end(&mut ui, &mut self.host, held, [w as f32, h as f32]) {
            self.app.menu_action(id, &mut self.host);
        }
        let seen = ui.edit_seen;
        self.state.end_frame(seen);
        self.buf = buf;
    }

    fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            std::thread::sleep(Duration::from_millis(16));
            self.frame();
        }
    }

    fn drag(&mut self, from: [f32; 2], to: [f32; 2]) {
        self.state.pointer_move(from);
        self.frame();
        self.state.pointer_down(from);
        self.frame();
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            self.state.pointer_move([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]);
            self.frame();
        }
        self.state.pointer_up();
        self.frame();
    }

    fn shot(&self, name: &str) {
        let Ok(dir) = std::env::var("FILES_SHOT") else { return };
        let mut rgba = self.buf.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        image::save_buffer(format!("{dir}/{name}.png"), &rgba, self.w as u32, self.h as u32, image::ColorType::Rgba8).unwrap();
    }
}

/// A folder with a few of everything, for the pictures.
fn sample(tag: &str) -> PathBuf {
    sandbox();
    let dir = std::env::temp_dir().join(format!("memrium-files-look-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["Projects", "Photos", "Music"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join("notes.md"), "# Notes\n\nShopping:\n- bread\n- milk\n\nfn main() {\n    println!(\"hi\");\n}\n").unwrap();
    std::fs::write(dir.join("report.pdf"), "%PDF-1.4").unwrap();
    std::fs::write(dir.join("song.mp3"), "x").unwrap();
    std::fs::write(dir.join("archive.zip"), "x").unwrap();
    for (i, c) in [[230, 120, 80], [80, 160, 220], [120, 200, 120]].iter().enumerate() {
        let img = image::RgbaImage::from_fn(320, 200, |x, y| image::Rgba([(c[0] as u32 * x / 320) as u8, c[1], (c[2] as u32 * (200 - y) / 200) as u8, 255]));
        img.save(dir.join(format!("photo-{i}.png"))).unwrap();
    }
    dir.canonicalize().unwrap()
}

#[test]
fn the_dolphin_look_draws() {
    let dir = sample("dolphin");
    for dark in [false, true] {
        let mut app = FilesApp::new(dir.clone(), None);
        app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
        app.prefs.info_panel = true;
        app.reload();
        app.new_tab(dir.join("Projects"));
        app.switch_tab(0);
        let mut rig = Rig::new(app, dark);
        rig.settle(10);
        // pick a picture so the Information panel has something to show
        let i = (0..rig.app.shown_len()).find(|&i| rig.app.at(i).name == "photo-1.png").unwrap();
        rig.app.select_only(i);
        rig.settle(40);
        rig.shot(if dark { "dolphin-dark" } else { "dolphin-light" });
        // a rubber band over the first row selects what it touches
        let list = rig.app.list_rect;
        rig.drag([list[0] + list[2] - 30.0, list[1] + list[3] - 10.0], [list[0] + 20.0, list[1] + 30.0]);
        assert!(rig.app.sel.len() >= 3, "the band selected {:?}", rig.app.sel);
        rig.app.prefs.view = ViewMode::Details;
        rig.settle(10);
        rig.shot(if dark { "dolphin-details-dark" } else { "dolphin-details-light" });
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The toolbar in a narrow window, with and without a menu bar on the desktop, and with the window's buttons at the right.
#[test]
fn the_dolphin_toolbar_adapts() {
    use chebrium::theme::Decor;
    let dir = sample("adapt");
    for (name, w, menu_bar, decor) in [("wide-menu-bar", 1100usize, true, Decor::Mac), ("narrow-no-bar", 640, false, Decor::Mac), ("narrow-menu-bar", 640, true, Decor::Mac), ("narrow-right-buttons", 640, false, Decor::Win11), ("kde-buttons", 900, false, Decor::Kde)] {
        let mut app = FilesApp::new(dir.clone(), None);
        app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
        app.reload();
        let mut rig = Rig::new(app, false);
        rig.w = w;
        rig.h = 420;
        rig.host.menu_bar = menu_bar;
        rig.host.appearance.decor = decor;
        rig.settle(8);
        rig.shot(&format!("toolbar-{name}"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file dialog and the search bar in the Dolphin layout (they share the skeleton with the window).
#[test]
fn the_dolphin_layout_holds_a_dialog_and_a_search() {
    let dir = sample("dialog");
    let args: Vec<String> = ["--choose", "save", "--title", "Save a picture", "--name", "photo.png"].iter().map(|s| s.to_string()).collect();
    let (chooser, _) = Chooser::from_args(&args);
    let mut app = FilesApp::new(dir.clone(), chooser);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    app.reload();
    let mut rig = Rig::new(app, false);
    rig.settle(8);
    rig.shot("dolphin-dialog");
    let mut app = FilesApp::new(dir.clone(), None);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    app.reload();
    app.filter_open = true;
    app.set_query("photo".into());
    let mut rig = Rig::new(app, false);
    rig.host.menu_bar = true;
    rig.settle(30);
    rig.shot("dolphin-search");
    assert!(rig.app.shown_len() >= 3, "the search found {}", rig.app.shown_len());
    let _ = std::fs::remove_dir_all(&dir);
}

/// With no menu bar on the desktop the header holds the menus: a press opens one, the pointer over another name switches.
#[test]
fn the_header_holds_the_menus_when_the_desktop_has_no_bar() {
    let dir = sample("strip");
    let mut app = FilesApp::new(dir.clone(), None);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    app.reload();
    let mut rig = Rig::new(app, false);
    rig.settle(6);
    assert!(rig.host.strip.rects.len() >= 5, "File Edit View Go Settings are in the header: {}", rig.host.strip.rects.len());
    rig.shot("menu-strip");
    // the menus are in the header bar, a row above the toolbar
    let first = rig.host.strip.rects[0];
    assert!(first[1] + first[3] <= crate::dolphin::HEADER_H, "the names are in the header row: {first:?}");
    assert!(rig.app.header_row);
    let at = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
    let (view, go) = (at(rig.host.strip.rects[2]), at(rig.host.strip.rects[3]));
    let click = |rig: &mut Rig, p: [f32; 2]| {
        rig.state.pointer_move(p);
        rig.frame();
        rig.state.pointer_down(p);
        rig.frame();
        rig.state.pointer_up();
        rig.frame();
    };
    click(&mut rig, view);
    rig.settle(10);
    assert!(rig.host.strip.pop.is_some(), "a press on View opened its menu");
    assert_eq!(rig.host.strip.open, Some(2));
    rig.shot("menu-strip-open");
    rig.state.pointer_move(go);
    rig.settle(6);
    assert_eq!(rig.host.strip.open, Some(3), "the pointer over Go switched the menu");
    // a desktop with a menu bar shows no names
    let mut app = FilesApp::new(dir.clone(), None);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    let mut rig = Rig::new(app, false);
    rig.host.menu_bar = true;
    rig.settle(3);
    assert!(rig.host.strip.rects.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_cards_draw() {
    let dir = sample("cards");
    let mut app = FilesApp::new(dir.clone(), None);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    app.reload();
    let mut rig = Rig::new(app, false);
    rig.settle(5);
    // Quick Look on the text
    let i = (0..rig.app.shown_len()).find(|&i| rig.app.at(i).name == "notes.md").unwrap();
    rig.app.select_only(i);
    rig.app.toggle_quick();
    rig.settle(40);
    rig.shot("quicklook-text");
    let i = (0..rig.app.shown_len()).find(|&i| rig.app.at(i).name == "photo-0.png").unwrap();
    rig.app.select_only(i);
    rig.settle(30);
    rig.shot("quicklook-picture");
    // a folder lists what is in it (an empty one says so)
    std::fs::create_dir_all(dir.join("Projects/docs")).unwrap();
    for (n, body) in [("main.rs", "fn main() {}"), ("README.md", "# hi"), ("Cargo.toml", "[package]"), ("logo.png", "x"), ("big.zip", "xxxxxxxxxxxxxxxxxxxxxxxx")] {
        std::fs::write(dir.join("Projects").join(n), body).unwrap();
    }
    let none = memrium_quicklook::make(&Entry { name: "Music".into(), path: dir.join("Music"), is_dir: true, size: 0, modified: 0, hidden: false, kind: memrium_core::fsops::Kind::Dir, app: None });
    assert!(none.list.is_some_and(|(r, m)| r.is_empty() && m == 0));
    rig.app.reload();
    rig.settle(5);
    let i = (0..rig.app.shown_len()).find(|&i| rig.app.at(i).name == "Projects").unwrap();
    rig.app.select_only(i);
    rig.settle(30);
    rig.shot("quicklook-folder");
    let made = memrium_quicklook::make(rig.app.at(i));
    let (rows, more) = made.list.expect("a folder lists its things");
    assert!(!rows.is_empty() && more == 0 && made.pic.is_none() && made.text.is_none());
    assert!(rows.windows(2).all(|w| w[0].is_dir >= w[1].is_dir), "folders come first");
    // a Markdown file is drawn as a page
    std::fs::write(dir.join("README.md"), "# Title\n\nSome **bold** text and a [link](https://example.com).\n\n- [x] done\n- [ ] todo\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n").unwrap();
    rig.app.reload();
    rig.settle(5);
    let i = (0..rig.app.shown_len()).find(|&i| rig.app.at(i).name == "README.md").unwrap();
    rig.app.select_only(i);
    rig.settle(30);
    rig.shot("quicklook-markdown");
    assert!(memrium_quicklook::make(rig.app.at(i)).markdown.is_some());
    rig.app.quick = false;
    // a copy that asks about a taken name, with its progress card under the question
    std::fs::write(dir.join("Projects").join("notes.md"), "other").unwrap();
    rig.app.start_job(jobs::Op::Copy, vec![dir.join("Projects").join("notes.md")], dir.clone());
    let t = Instant::now();
    while rig.app.ask.is_none() && t.elapsed() < Duration::from_secs(5) {
        rig.frame();
        std::thread::sleep(Duration::from_millis(10));
    }
    rig.settle(30);
    rig.shot("ask");
    if let Some(a) = rig.app.ask.take() {
        a.answer(jobs::Answer::Skip, true);
    }
    // the glass look
    rig.app.prefs = memrium_core::files::FilesPrefs::preset("Icons");
    rig.app.new_tab(dir.join("Photos"));
    rig.app.switch_tab(0);
    rig.settle(30);
    rig.shot("glass-tabs");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder of everything Files draws a picture of (projects, coloured folders, PDFs, songs, code, photos, archives,
/// tags), drawn light and dark with our icon theme and put one above the other in `$FILES_SHOT/showcase.png`. Uses the
/// real icon themes and the files named in `SHOWCASE_FILES` (`name=path` lines; missing ones are left out), so it only
/// runs when asked: `FILES_SHOT=<dir> cargo test --release --bin memrium_files showcase -- --ignored`.
#[test]
#[ignore]
fn showcase() {
    let Ok(out) = std::env::var("FILES_SHOT") else { return };
    sandbox();
    let env = std::env::temp_dir().join(format!("memrium-files-env-{}", std::process::id()));
    let real_icons = fsops::home().join(".local/share/icons");
    let _ = std::os::unix::fs::symlink(&real_icons, env.join("data/icons"));
    std::env::set_var("XDG_CACHE_HOME", env.join("cache"));
    let dir = std::env::temp_dir().join(format!("memrium-files-showcase-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mk = |sub: &str, files: &[&str]| {
        let d = dir.join(sub);
        std::fs::create_dir_all(&d).unwrap();
        for f in files {
            std::fs::write(d.join(f), "").unwrap();
        }
    };
    // `SHOWCASE_BARE=1`: only the files named in SHOWCASE_FILES (a shot of one kind of file); `SHOWCASE_SIZE=WxH` sets the window
    if std::env::var("SHOWCASE_BARE").is_err() {
        mk("Rust app", &["Cargo.toml", "README.md"]);
        mk("website", &["package.json", "index.html"]);
        mk("ml-experiments", &["pyproject.toml"]);
        mk("nixos-config", &["flake.nix"]);
        mk("Music", &["a.mp3", "b.flac", "c.ogg", "d.mp3"]);
        mk("Backups", &["2024.zip", "2025.tar.gz", "old.7z"]);
        mk("Notes", &["a.md", "b.txt", "c.md", "d.txt"]);
        mk("Misc", &["a.png", "b.mp3", "c.zip"]);
        std::fs::create_dir_all(dir.join("dotfiles/.git")).unwrap();
        for (name, colour) in [("Important", "red"), ("Ideas", "violet"), ("Finance", "green"), ("Travel", "orange")] {
            mk(name, &[]);
            fsops::set_folder_icon(&dir.join(name), Some(&format!("folder-{colour}"))).unwrap();
        }
        // a folder of photos (drawn fanned out over it)
        mk("Photos", &[]);
        for (i, c) in [[240u32, 130, 90], [70, 150, 230], [110, 200, 120]].iter().enumerate() {
            let img = image::RgbaImage::from_fn(320, 220, |x, y| image::Rgba([(c[0] * (x + 80) / 400) as u8, (c[1] * (300 - y) / 300) as u8, c[2] as u8, 255]));
            img.save(dir.join(format!("Photos/shot-{i}.png"))).unwrap();
        }
        // files of our own making
        std::fs::write(dir.join("notes.txt"), "Monday\n\nCall the bank about the card.\nBuy a new charger, the old one is broken.\n\nIdeas for the weekend:\nwalk in the park, cinema, finish the book.\n").unwrap();
        for (name, body) in [("movie.mp4.part", "x"), ("setup.crdownload", "x"), ("ubuntu.iso", "x"), ("project.zip", "x"), ("backup.tar.gz", "x"), ("data.bin", "\u{0}\u{1}")] {
            std::fs::write(dir.join(name), body).unwrap();
        }
        let gradient = image::RgbaImage::from_fn(400, 300, |x, y| image::Rgba([(60 + x * 180 / 400) as u8, (90 + y * 120 / 300) as u8, 200, 255]));
        gradient.save(dir.join("gradient.png")).unwrap();
    }
    // real files the caller points at (source code, PDFs, songs, a wallpaper)
    for line in std::env::var("SHOWCASE_FILES").unwrap_or_default().lines() {
        if let Some((name, path)) = line.split_once('=') {
            let _ = std::fs::copy(path.trim(), dir.join(name.trim()));
        }
    }
    for (name, tags) in [("README.md", &["Red"][..]), ("main.rs", &["Blue"]), ("Photos", &["Yellow", "Green"]), ("WHO guide.pdf", &["Red", "Purple"]), ("Important", &["Red"])] {
        let _ = fsops::set_tags(&dir.join(name), &tags.iter().map(|t| t.to_string()).collect::<Vec<_>>());
    }
    let dir = dir.canonicalize().unwrap();
    let mut shots = Vec::new();
    for dark in [false, true] {
        let theme = if dark { "Memrium-Icons-Dark" } else { "Memrium-Icons" };
        std::fs::write(env.join("config/kdeglobals"), format!("[Icons]\nTheme={theme}\n")).unwrap();
        let mut app = FilesApp::new(dir.clone(), None);
        app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
        app.prefs.view = ViewMode::Icons;
        app.prefs.icon_size = 116.0;
        app.prefs.info_panel = false;
        app.prefs.dirs_first = true;
        app.icons.start_blocking();
        app.reload();
        let mut rig = Rig::new(app, dark);
        (rig.w, rig.h) = std::env::var("SHOWCASE_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))).unwrap_or((1600, 900));
        // the thumbnails are made on threads (a PDF page, ffmpeg for a song): draw until they are all in
        let t = std::time::Instant::now();
        while t.elapsed() < Duration::from_secs(25) {
            rig.settle(10);
            if !rig.app.icons.waiting && t.elapsed() > Duration::from_secs(4) {
                break;
            }
        }
        rig.settle(30);
        let mut rgba = rig.buf.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        shots.push(image::RgbaImage::from_raw(rig.w as u32, rig.h as u32, rgba).unwrap());
    }
    let (w, h) = (shots[0].width(), shots[0].height());
    let mut sheet = image::RgbaImage::new(w, h * 2);
    for (i, s) in shots.iter().enumerate() {
        image::imageops::overlay(&mut sheet, s, 0, (i as u32 * h) as i64);
    }
    sheet.save(format!("{out}/showcase.png")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The gallery: grouped tiles drawn, a click and the arrows, the band, the zoom's glide.
#[test]
fn the_gallery_draws_and_selects() {
    let dir = sample("gallery");
    let now = std::time::SystemTime::now();
    for i in 0..30u32 {
        let (w, h) = if i % 2 == 0 { (320, 200) } else { (200, 320) };
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(i * 8 + x / 3) as u8, (y / 2) as u8, (200 - i * 5) as u8]));
        let p = dir.join(format!("shot-{i:02}.png"));
        img.save(&p).unwrap();
        let age = Duration::from_secs(86400 * [0, 1, 40, 75][(i as usize / 8).min(3)]);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(now - age).unwrap();
    }
    let mut app = FilesApp::new(dir.clone(), None);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    app.prefs.view = ViewMode::Gallery;
    app.icons.start_blocking();
    app.reload();
    let mut rig = Rig::new(app, false);
    rig.settle(10);
    let t = std::time::Instant::now();
    while t.elapsed() < Duration::from_secs(4) {
        rig.settle(5);
        std::thread::sleep(Duration::from_millis(30));
    }
    rig.shot("gallery");
    let l = &rig.app.gallery.layout;
    assert_eq!(l.rects.len(), rig.app.shown_len());
    assert!(l.heads.len() >= 3, "{:?}", l.heads);
    // the folders first, then the newest file
    let first_file = (0..rig.app.shown_len()).find(|&i| !rig.app.at(i).is_dir).unwrap();
    assert!((first_file..rig.app.shown_len()).all(|i| !rig.app.at(i).is_dir));
    assert!((first_file + 1..rig.app.shown_len()).all(|i| rig.app.at(i - 1).modified >= rig.app.at(i).modified));
    rig.app.select_only(first_file);
    rig.settle(5);
    let below = rig.app.gallery.layout.step(first_file, true);
    assert!(below > first_file);
    // a drag over the list selects tiles
    rig.app.sel.clear();
    let list = rig.app.list_rect;
    rig.drag([list[0] + list[2] - 30.0, list[1] + list[3] - 10.0], [list[0] + 20.0, list[1] + 120.0]);
    assert!(rig.app.sel.len() >= 3, "the band selected {:?}", rig.app.sel);
    // another zoom glides there
    rig.app.prefs.gallery_cols = 4;
    rig.settle(3);
    assert_eq!(rig.app.gallery.from, 6);
    rig.settle(60);
    assert!(rig.app.gallery.t >= 1.0);
    rig.shot("gallery-big");
    // another view: its own order again, the cursor on the same file
    rig.app.select_only(first_file);
    let path = rig.app.at(first_file).path.clone();
    rig.app.set_view(ViewMode::Details);
    assert_eq!(rig.app.at(rig.app.cursor.unwrap()).path, path);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ctrl_and_the_wheel_zoom_the_list_and_quick_look_and_the_plain_wheel_does_not() {
    let dir = sample("wheel");
    std::fs::write(dir.join("README.md"), "# Title\n\ntext\n").unwrap();
    let mut app = FilesApp::new(dir.clone(), None);
    app.prefs = memrium_core::files::FilesPrefs::preset("Dolphin");
    app.prefs.view = memrium_core::files::ViewMode::Icons;
    app.reload();
    let mut rig = Rig::new(app, false);
    rig.settle(5);
    let over = [rig.app.list_rect[0] + rig.app.list_rect[2] / 2.0, rig.app.list_rect[1] + rig.app.list_rect[3] / 2.0];
    rig.state.pointer_move(over);
    rig.frame();
    let before = rig.app.prefs.icon_size;
    // the wheel alone: the icons keep their size
    rig.state.pointer_scroll(-40.0);
    rig.frame();
    assert_eq!(rig.app.prefs.icon_size, before);
    // with Ctrl, up makes them bigger and down smaller
    rig.state.mods.ctrl = true;
    rig.state.pointer_scroll(-120.0);
    rig.frame();
    let bigger = rig.app.prefs.icon_size;
    assert!(bigger > before, "{before} -> {bigger}");
    // a notch is a whole step to the next size: two notches, two steps
    rig.state.pointer_scroll(-30.0);
    rig.frame();
    rig.state.pointer_scroll(-30.0);
    rig.frame();
    assert!(rig.app.prefs.icon_size > bigger);
    rig.app.zoom_step(0);
    assert_eq!(rig.app.prefs.icon_size, memrium_core::files::FilesPrefs::preset("Dolphin").icon_size);
    let bigger = rig.app.prefs.icon_size;
    rig.state.pointer_scroll(-120.0);
    rig.frame();
    rig.state.pointer_scroll(240.0);
    rig.frame();
    assert!(rig.app.prefs.icon_size < bigger);
    // past the smallest icons the wheel goes on to the compact list and the table, and back
    use memrium_core::files::ViewMode;
    rig.app.set_view(ViewMode::Icons);
    rig.app.prefs.icon_size = 40.0;
    rig.app.zoom_step(-1);
    assert_eq!(rig.app.prefs.view, ViewMode::Compact);
    rig.app.zoom_step(-1);
    assert_eq!(rig.app.prefs.view, ViewMode::Details);
    rig.app.zoom_step(-1);
    assert_eq!(rig.app.prefs.view, ViewMode::Details, "the table is the end of it");
    rig.app.zoom_step(1);
    rig.app.zoom_step(1);
    assert_eq!((rig.app.prefs.view, rig.app.prefs.icon_size), (ViewMode::Icons, 40.0));
    rig.app.zoom_step(1);
    assert_eq!(rig.app.prefs.icon_size, 48.0);
    // in Quick Look the same turns the text size
    rig.app.prefs.view = memrium_core::files::ViewMode::Details;
    let i = (0..rig.app.shown_len()).find(|&i| rig.app.at(i).name == "README.md").unwrap();
    rig.state.mods.ctrl = false;
    rig.app.select_only(i);
    rig.app.toggle_quick();
    rig.settle(30);
    assert_eq!(rig.app.quick_zoom, 1.0);
    rig.state.mods.ctrl = true;
    rig.state.pointer_move([W as f32 / 2.0, H as f32 / 2.0]);
    rig.frame();
    rig.state.pointer_scroll(-120.0);
    rig.frame();
    assert!(rig.app.quick_zoom > 1.0, "{}", rig.app.quick_zoom);
    let _ = std::fs::remove_dir_all(&dir);
}
