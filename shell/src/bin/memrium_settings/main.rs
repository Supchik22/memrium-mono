//! Memrium Settings as a program of its own (the same pages as the shell's built-in window; see
//! `memrium_de::settings`). It reads and changes the desktop through the shell's D-Bus service
//! (`io.github.supchik22.Memrium.Settings`); without the shell it shows what the files say and changes nothing.

mod shell;

use chebrium::app::{self, App, Config, Decorations, Host, PointerEvt, PointerKind};
use chebrium::chrome;
use chebrium::input::{Key, KeyMods};
use chebrium::ui::Ui;
use memrium_de::settings::{Settings, SettingsAction, SettingsCtx, SIDEBAR, TOOLBAR_H, WIN_H, WIN_W};
use memrium_de::theme::{self, Theme};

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
    last_sys: std::time::Instant,
    /// what the shell last got, as text, to send only what changed
    sent_theme: String,
    sent_cfg: String,
}

fn text_of<T: serde::Serialize>(v: &T) -> String {
    toml::to_string(v).unwrap_or_default()
}

impl SettingsApp {
    fn new() -> SettingsApp {
        let shell = shell::Shell::connect();
        let (theme, cfg, preset_id, presets, language) = match shell.as_ref().and_then(|s| s.state()) {
            Some(s) => (s.theme, s.config, s.preset_id, s.presets, s.language),
            None => {
                eprintln!("settings: the shell is not there; showing the files, changing nothing");
                let cfg = theme::Config::load();
                (cfg.resolve(), cfg.clone(), cfg.theme.clone(), theme::available_themes(), cfg.language.clone())
            }
        };
        let mut settings = Settings::default();
        settings.open = true;
        if let Some(name) = std::env::args().nth(1) {
            if let Some(i) = Settings::page_by_name(&name) {
                settings.set_page(i);
            }
        }
        SettingsApp { settings, sent_theme: text_of(&theme), sent_cfg: text_of(&cfg), shell, theme, cfg, preset_id, presets, language, watcher: { let w = memrium_de::sysctl::SysWatcher::start(); w.set_watching(true); w }, sys: Default::default(), last_sys: std::time::Instant::now() }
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

impl App for SettingsApp {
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
        // the machine changes by itself (a volume key, a cable): look again twice a second
        if self.last_sys.elapsed().as_millis() > 500 {
            self.last_sys = std::time::Instant::now();
            let now = self.watcher.info();
            if now != self.sys {
                self.sys = now;
                host.redraw = true;
            }
        }
    }

    fn key(&mut self, key: Key, mods: KeyMods, _host: &mut Host) {
        self.settings.key(key, mods.ctrl, mods.alt);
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
        let no_icon = |_: &str| None;
        let mut theme = self.theme.clone();
        let mut cfg = self.cfg.clone();
        let mut ctx = SettingsCtx {
            screen: size,
            theme: &mut theme,
            presets: &self.presets,
            preset_id: &self.preset_id,
            walls: &[],
            language: &self.language,
            wall_accent: None,
            cfg: &mut cfg,
            monitors: &[],
            size,
            icons: &[],
            sys: &self.sys,
            app_icon: &no_icon,
            want_icons: &mut want_icons,
            icon_names: &[],
            camera_status: "",
            search_status: "",
        };
        self.settings.draw_in(&mut *ui.d, &mut ctx, [0.0, 0.0], &mut actions);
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
        }
        // what the pages changed in the copies goes to the shell as it is
        let (t, c) = (text_of(&theme), text_of(&cfg));
        if t != self.sent_theme {
            if let Some(s) = &self.shell {
                s.set_theme(&theme);
            }
            self.sent_theme = t;
            self.theme = theme;
            // (the next frame wears the new colours)
            host.redraw = true;
        }
        if c != self.sent_cfg {
            if let Some(s) = &self.shell {
                s.set_config(&cfg);
            }
            self.sent_cfg = c;
            self.cfg = cfg;
        }
    }
}

fn main() {
    app::run(Config::new("Settings", "memrium-settings").size(WIN_W as u32, WIN_H as u32).min_size(640, 480).decorations(Decorations::Client), SettingsApp::new());
}
