//! Memrium Settings: the desktop's settings as a program of its own (the pages are in `memrium_de::settings`). It reads and changes the desktop through the shell's D-Bus service
//! (`io.github.supchik22.Memrium.Settings`); without the shell it shows what the files say and changes nothing.

mod pictures;
mod shell;

use chebrium::app::{self, App, Config, Decorations, Host, PointerEvt, PointerKind};
use chebrium::chrome;
use chebrium::input::{Key, KeyMods};
use chebrium::ui::Ui;
use memrium_de::settings::{live_choices, Settings, SettingsAction, SettingsCtx, WallItem, SIDEBAR, TOOLBAR_H, WIN_H, WIN_W};
use memrium_de::theme::{self, Theme, WallKind, WallpaperSpec};
use std::time::{Duration, Instant};

const LEFT_BUTTON: u32 = 272;

struct SettingsApp {
    settings: Settings,
    shell: Option<shell::Shell>,
    theme: Theme,
    cfg: theme::Config,
    preset_id: String,
    presets: Vec<(String, String)>,
    language: String,
    /// the machine's volume, Wi-Fi, battery and power profile: read and set by the program itself
    watcher: memrium_de::sysctl::SysWatcher,
    sys: memrium_de::sysctl::SysInfo,
    last_sys: Instant,
    /// what only the shell knows: the screens and two status lines
    monitors: Vec<memrium_de::display::MonitorInfo>,
    camera_status: String,
    search_status: String,
    wall_accent: Option<[f32; 3]>,
    /// the number of the last page the shell asked for
    opened: i64,
    pics: pictures::Pictures,
    walls: Vec<WallItem>,
    walls_wanted: bool,
    /// theme and config as the shell last had them: what differs from these was changed elsewhere
    seen_theme: String,
    seen_cfg: String,
    last_poll: Instant,
    last_send: Instant,
    last_pad: Instant,
    /// what the shell last got, as text, to send only what changed
    sent_theme: String,
    sent_cfg: String,
}

fn text_of<T: serde::Serialize>(v: &T) -> String {
    toml::to_string(v).unwrap_or_default()
}

/// The wallpapers on offer: the built-in ones, live ones, videos and pictures; and which of them need a thumbnail.
fn wallpaper_list() -> (Vec<WallItem>, Vec<std::path::PathBuf>) {
    let mut walls = live_choices();
    for (name, path) in memrium_de::live::user_items() {
        walls.push(WallItem { name, spec: WallpaperSpec { kind: WallKind::Live, path: path.to_string_lossy().to_string() }, cell: None, colors: Some(([0.20, 0.20, 0.28], [0.55, 0.45, 0.75])) });
    }
    // videos first (they are few and chosen on purpose), then pictures
    let mut found = memrium_de::video::scan();
    found.extend(memrium_de::wallpapers::scan());
    let mut paths = Vec::new();
    for (name, path) in found {
        let kind = if memrium_de::video::is_video(&path) { WallKind::Video } else { WallKind::Image };
        walls.push(WallItem { name, spec: WallpaperSpec { kind, path: path.to_string_lossy().to_string() }, cell: None, colors: None });
        paths.push(path);
    }
    (walls, paths)
}

impl SettingsApp {
    fn new() -> SettingsApp {
        let shell = shell::Shell::connect();
        let mut app = SettingsApp {
            settings: Settings::default(),
            theme: Theme::default(),
            cfg: theme::Config::default(),
            preset_id: String::new(),
            presets: Vec::new(),
            language: String::new(),
            watcher: {
                let w = memrium_de::sysctl::SysWatcher::start();
                w.set_watching(true);
                w
            },
            sys: Default::default(),
            last_sys: Instant::now(),
            monitors: Vec::new(),
            camera_status: String::new(),
            search_status: String::new(),
            wall_accent: None,
            opened: 0,
            pics: pictures::Pictures::new(),
            walls: Vec::new(),
            walls_wanted: true,
            seen_theme: String::new(),
            seen_cfg: String::new(),
            last_poll: Instant::now(),
            last_send: Instant::now() - Duration::from_secs(10),
            last_pad: Instant::now(),
            sent_theme: String::new(),
            sent_cfg: String::new(),
            shell,
        };
        match app.shell.as_ref().and_then(|s| s.state()) {
            Some(s) => {
                app.opened = s.open.0;
                app.take(s);
            }
            None => {
                eprintln!("settings: the shell is not there; showing the files, changing nothing");
                let cfg = theme::Config::load();
                (app.theme, app.preset_id, app.presets, app.language) = (cfg.resolve(), cfg.theme.clone(), theme::available_themes(), cfg.language.clone());
                (app.sent_theme, app.sent_cfg) = (text_of(&app.theme), text_of(&cfg));
                app.cfg = cfg;
            }
        }
        app.settings.open = true;
        app.show(&std::env::args().skip(1).collect::<Vec<_>>().join(" "));
        app
    }

    /// Go to a page: its name ("wallpaper") or place in the list ("6"), or "panels <panel> <zone> <widget>".
    fn show(&mut self, what: &str) {
        let mut words = what.split_whitespace();
        let Some(i) = words.next().and_then(|w| w.parse().ok().or_else(|| Settings::page_by_name(w))) else { return };
        let at: Vec<usize> = words.filter_map(|w| w.parse().ok()).collect();
        match at[..] {
            [bar, zone, index] => self.settings.open_panel(bar, zone, index),
            _ => self.settings.set_page(i),
        }
    }

    /// Take in the shell's state: theme and config only when they changed there since the last time.
    fn take(&mut self, s: shell::State) -> bool {
        let mut changed = false;
        let (t, c) = (text_of(&s.theme), text_of(&s.config));
        if t != self.seen_theme {
            self.seen_theme = t.clone();
            if s.theme.icons != self.theme.icons {
                self.pics.forget_icons();
            }
            (self.theme, self.sent_theme) = (s.theme, t);
            changed = true;
        }
        if c != self.seen_cfg {
            self.seen_cfg = c.clone();
            (self.cfg, self.sent_cfg) = (s.config, c);
            changed = true;
        }
        changed |= self.preset_id != s.preset_id || self.presets != s.presets || self.language != s.language || self.monitors != s.monitors || self.camera_status != s.camera_status || self.search_status != s.search_status || self.wall_accent != s.wall_accent;
        (self.preset_id, self.presets, self.language, self.monitors) = (s.preset_id, s.presets, s.language, s.monitors);
        (self.camera_status, self.search_status, self.wall_accent) = (s.camera_status, s.search_status, s.wall_accent);
        if s.open.0 != self.opened {
            self.opened = s.open.0;
            self.show(&s.open.1);
            changed = true;
        }
        changed
    }

    /// What a page asked for goes to the shell by name.
    fn send(&self, a: &SettingsAction) {
        // (the machine's own switches are the program's to turn)
        if let SettingsAction::Sys(cmd) = a {
            self.watcher.send(cmd.clone());
            return;
        }
        let Some(shell) = &self.shell else { return };
        match a {
            SettingsAction::Preset(id) => shell.action("preset", id),
            SettingsAction::SetLanguage(code) => shell.action("language", code),
            SettingsAction::SaveTemplate(name) => shell.action("save_template", name),
            SettingsAction::ImportTemplate(path) => shell.action("import_template", path),
            SettingsAction::ApplyDisplays => shell.action("apply_displays", ""),
            SettingsAction::TestNotification => shell.action("test_notification", ""),
            SettingsAction::TestOsd => shell.action("test_osd", ""),
            SettingsAction::TestGesture(g) => shell.action("test_gesture", g),
            SettingsAction::ForgetSearchIndex => shell.action("forget_search_index", ""),
            SettingsAction::Wallpaper(spec) => shell.action("wallpaper", &text_of(spec)),
            SettingsAction::Sys(_) | SettingsAction::ThemeChanged | SettingsAction::Close => {}
        }
    }
}

/// The window draws only when something happens to it, and `tick` runs with the drawing: this thread wakes it for what
/// happens elsewhere. At once after the shell's state changed (and twice more, a change of our own being let settle),
/// every two seconds for the machine's volume and battery, and at the screen's pace while the touchpad is tested.
fn watch(waker: chebrium::app::Waker) {
    std::thread::spawn(move || {
        let shell = shell::Shell::connect();
        let (mut last, mut again, mut n) = (String::new(), 0, 0u32);
        loop {
            if memrium_de::touchpad::WANTED.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(16));
                waker.wake();
                continue;
            }
            std::thread::sleep(Duration::from_millis(500));
            n += 1;
            if let Some(now) = shell.as_ref().and_then(|s| s.text()) {
                if now != last {
                    (last, again) = (now, 3);
                }
            }
            if again > 0 || n % 4 == 0 {
                again -= i32::from(again > 0);
                waker.wake();
            }
        }
    });
}

impl App for SettingsApp {
    fn start(&mut self, waker: chebrium::app::Waker) {
        let _ = self.pics.wake.set(waker.clone());
        watch(waker);
    }

    fn raw_pointer(&mut self, e: &PointerEvt, _mods: &chebrium::app::Modifiers, _host: &mut Host) -> bool {
        match e.kind {
            PointerKind::Enter | PointerKind::Motion => self.settings.set_mouse(e.pos),
            PointerKind::Press { button, .. } if button == LEFT_BUTTON => {
                self.settings.set_mouse(e.pos);
                self.settings.mouse_down(e.pos);
            }
            PointerKind::Release { button } if button == LEFT_BUTTON => self.settings.mouse_up(),
            PointerKind::Axis { dy, .. } => self.settings.scroll(dy as f64),
            _ => {}
        }
        // (the window's own edges and buttons still get the event)
        false
    }

    fn tick(&mut self, host: &mut Host) {
        if self.walls_wanted {
            // (after the first frame: looking through the picture folders must not hold the window back)
            self.walls_wanted = false;
            let (walls, paths) = wallpaper_list();
            self.walls = walls;
            self.pics.thumbnails(paths);
        }
        if self.pics.pump() {
            host.redraw = true;
        }
        // what was changed elsewhere (Fettle, a shortcut, another screen plugged in); not right after a change of ours,
        // which the shell may not have taken in yet
        if self.last_poll.elapsed().as_millis() > 500 && self.last_send.elapsed().as_millis() > 800 {
            self.last_poll = Instant::now();
            if let Some(s) = self.shell.as_ref().and_then(|s| s.poll()) {
                if self.take(s) {
                    host.redraw = true;
                }
            }
        }
        // the Touchpad page draws the fingers the shell reads
        if memrium_de::touchpad::WANTED.load(std::sync::atomic::Ordering::Relaxed) && self.last_pad.elapsed().as_millis() >= 16 {
            self.last_pad = Instant::now();
            if let Some(snap) = self.shell.as_ref().and_then(|s| s.touchpad()) {
                if let Ok(mut s) = memrium_de::touchpad::SNAP.lock() {
                    *s = snap;
                }
            }
            host.redraw = true;
        }
        // the machine changes by itself (a volume key, a cable): look again twice a second
        if self.last_sys.elapsed().as_millis() > 500 {
            self.last_sys = Instant::now();
            let now = self.watcher.info();
            if now != self.sys {
                self.sys = now;
                host.redraw = true;
            }
        }
    }

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        if !self.settings.key(key, mods.ctrl, mods.alt) && matches!(key, Key::Esc) {
            host.quit = true;
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        // the window wears the theme being edited, not the system's light or dark
        ui.dark = self.theme.dark;
        ui.accent = self.theme.accent;
        let dark = ui.dark;
        // both beds are tinted by the accent, as the tabs' pill is: the rail's side a little deeper than the page
        let tone = chebrium::design::Tonal::new(ui.accent, dark);
        // (a style that names its window's colour, as Breeze does, has it: no accent in the beds then)
        let (page, rail) = match &ui.style_rules().window_bg {
            Some(c) => {
                let page = ui.style_colour(c).0;
                (page, page.map(|v| if dark { v + (1.0 - v) * 0.035 } else { v * 0.965 }))
            }
            None => (tone.surface, tone.container),
        };
        ui.fill([0.0, 0.0, w, h], 0.0, rail, 1.0);
        ui.fill([SIDEBAR, 0.0, w - SIDEBAR, h], 0.0, page, 1.0);
        self.settings.chrome = Some(chrome::button_room(host));
        let (mut want_icons, mut actions) = (Vec::new(), Vec::new());
        let pics = &self.pics;
        let icon = |id: &str| pics.handle(id);
        let walls: Vec<WallItem> = self.walls.iter().map(|w| WallItem { name: w.name.clone(), spec: w.spec.clone(), cell: pics.handle(&format!("wall:{}", w.spec.path)), colors: w.colors }).collect();
        let names: &[String] = pics.names.get().map_or(&[], |n| n);
        let mut theme = self.theme.clone();
        let mut cfg = self.cfg.clone();
        let mut ctx = SettingsCtx {
            screen: size,
            theme: &mut theme,
            presets: &self.presets,
            preset_id: &self.preset_id,
            walls: &walls,
            language: &self.language,
            wall_accent: self.wall_accent,
            cfg: &mut cfg,
            monitors: &self.monitors,
            size,
            icons: &[],
            sys: &self.sys,
            app_icon: &icon,
            want_icons: &mut want_icons,
            icon_names: names,
            camera_status: &self.camera_status,
            search_status: &self.search_status,
        };
        let mut painter = pictures::Painter { d: &mut *ui.d, pics: &pics.list };
        self.settings.draw_in(&mut painter, &mut ctx, [0.0, 0.0], &mut actions);
        host.cursor = Some(self.settings.cursor_hint());
        let on_tabs = self.settings.on_title_tabs(ui.mouse);
        chrome::integrated(ui, host, size, TOOLBAR_H, on_tabs);
        if self.settings.animating() {
            host.redraw = true;
        }
        for a in &actions {
            if matches!(a, SettingsAction::Close) {
                host.quit = true;
            }
            self.send(a);
            self.last_send = Instant::now();
        }
        if self.pics.want(want_icons) {
            host.redraw = true;
        }
        // what the pages changed in the copies goes to the shell as it is
        let (t, c) = (text_of(&theme), text_of(&cfg));
        if t != self.sent_theme {
            if let Some(s) = &self.shell {
                s.set_theme(&theme);
            }
            self.sent_theme = t;
            self.last_send = Instant::now();
            if theme.icons != self.theme.icons {
                self.pics.forget_icons();
            }
            self.theme = theme;
            // (the next frame wears the new colours)
            host.redraw = true;
        }
        if c != self.sent_cfg {
            if let Some(s) = &self.shell {
                s.set_config(&cfg);
            }
            self.sent_cfg = c;
            self.last_send = Instant::now();
            self.cfg = cfg;
        }
    }
}

fn main() {
    app::run(Config::new("Settings", "memrium-settings").size(WIN_W as u32, WIN_H as u32).min_size(640, 480).decorations(Decorations::Client), SettingsApp::new());
}
