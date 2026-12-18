//! The shell's D-Bus side for the Settings program: `io.github.supchik22.Memrium.Settings`.
//!
//! Settings is a program of its own (`memrium_settings`); it has no part of the shell's memory, so it asks for the state
//! here and hands changes back. Everything crosses as TOML text, the form the theme and the config are saved in:
//!
//! * `GetState() -> s`: `theme`, `config`, `preset_id`, `presets`, `language`, and what only the shell knows (`monitors`,
//!   `camera_status`, `search_status`, `wall_accent`, `open`: the page a program that is running was asked to show).
//! * `Touchpad() -> s`: the fingers on the touchpad, for the test on its page (asking keeps the pad being read).
//! * `SetTheme(s) -> b`, `SetConfig(s) -> b`: a changed copy, which the shell applies and saves.
//! * `Action(name, arg) -> b`: what is not a field (switch template, save one, test a notification...).
//!
//! The shell serialises the state only while a program is asking for it (`watching`).

use memrium_de::display::MonitorInfo;
use memrium_de::settings::SettingsAction;
use memrium_de::theme::{Config, Theme, WallpaperSpec};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::{
    blocking::{connection::Builder, Connection},
    interface,
};

pub const BUS: &str = "io.github.supchik22.Memrium.Settings";
pub const PATH: &str = "/io/github/supchik22/Memrium/Settings";

/// What programs sent, waiting for the shell's next turn.
#[derive(Default)]
pub struct Inbox {
    pub theme: Option<Theme>,
    pub config: Option<Config>,
    pub actions: Vec<(String, String)>,
    /// when a program last asked for the state: the shell keeps `snapshot` up to date for a while after it
    pub asked: Option<Instant>,
    /// when the touchpad's fingers were last asked for
    pub touchpad_asked: Option<Instant>,
}

/// How long after a question the shell goes on publishing.
const FOLLOWED: Duration = Duration::from_secs(5);

struct Service {
    inbox: Arc<Mutex<Inbox>>,
    snapshot: Arc<Mutex<String>>,
}

#[interface(name = "io.github.supchik22.Memrium.Settings")]
impl Service {
    fn get_state(&self) -> String {
        let stale = self.inbox.lock().map(|mut i| {
            let stale = i.asked.is_none_or(|t| t.elapsed() > FOLLOWED);
            i.asked = Some(Instant::now());
            stale
        });
        match self.snapshot.lock() {
            // (nobody followed for a while: what is there is old, and a program must not send it back)
            Ok(mut s) if stale.unwrap_or(false) => {
                s.clear();
                String::new()
            }
            Ok(s) => s.clone(),
            Err(_) => String::new(),
        }
    }

    fn touchpad(&self) -> String {
        if let Ok(mut i) = self.inbox.lock() {
            i.touchpad_asked = Some(Instant::now());
        }
        let Ok(s) = memrium_de::touchpad::SNAP.lock() else { return String::new() };
        let mut doc = toml::Table::new();
        doc.insert("present".into(), s.present.into());
        doc.insert("aspect".into(), (s.aspect as f64).into());
        doc.insert("peak".into(), (s.peak as i64).into());
        doc.insert("touches".into(), (s.touches as i64).into());
        let fingers = s.fingers.iter().map(|f| toml::Value::Array(vec![(f.id as i64).into(), (f.x as f64).into(), (f.y as f64).into(), (f.press as f64).into()])).collect();
        doc.insert("fingers".into(), toml::Value::Array(fingers));
        toml::to_string(&doc).unwrap_or_default()
    }

    fn set_theme(&self, toml: String) -> bool {
        match toml::from_str::<Theme>(&toml) {
            Ok(t) => {
                if let Ok(mut i) = self.inbox.lock() {
                    i.theme = Some(t);
                }
                true
            }
            Err(e) => {
                eprintln!("settings service: bad theme: {e}");
                false
            }
        }
    }

    fn set_config(&self, toml: String) -> bool {
        match toml::from_str::<Config>(&toml) {
            Ok(c) => {
                if let Ok(mut i) = self.inbox.lock() {
                    i.config = Some(c);
                }
                true
            }
            Err(e) => {
                eprintln!("settings service: bad config: {e}");
                false
            }
        }
    }

    fn action(&self, name: String, arg: String) -> bool {
        if let Ok(mut i) = self.inbox.lock() {
            i.actions.push((name, arg));
            true
        } else {
            false
        }
    }
}

pub struct SettingsService {
    conn: Option<Connection>,
    pub inbox: Arc<Mutex<Inbox>>,
    snapshot: Arc<Mutex<String>>,
    last_publish: Option<Instant>,
    /// the last page asked of a running program, with a number that goes up each time
    open: (i64, String),
}

/// What the shell knows that is neither theme nor config.
pub struct Extra<'a> {
    pub monitors: &'a [MonitorInfo],
    pub camera_status: String,
    pub search_status: &'a str,
    pub wall_accent: Option<[f32; 3]>,
}

impl SettingsService {
    pub fn new() -> SettingsService {
        SettingsService { conn: None, inbox: Arc::default(), snapshot: Arc::default(), last_publish: None, open: (0, String::new()) }
    }

    pub fn start(&mut self) {
        let built = Builder::session().map(|b| b.allow_name_replacements(false).replace_existing_names(false)).and_then(|b| b.name(BUS)).and_then(|b| b.serve_at(PATH, Service { inbox: self.inbox.clone(), snapshot: self.snapshot.clone() })).and_then(|b| b.build());
        match built {
            Ok(conn) => {
                eprintln!("settings service: serving {BUS}");
                self.conn = Some(conn);
            }
            Err(e) => eprintln!("settings service: not serving ({e})"),
        }
    }

    /// Whether a program is following the state (nothing is serialised otherwise).
    pub fn watching(&self) -> bool {
        self.conn.is_some() && self.inbox.lock().is_ok_and(|i| i.asked.is_some_and(|t| t.elapsed() <= FOLLOWED))
    }

    /// Whether a program shows the touchpad's test just now.
    pub fn touchpad_wanted(&self) -> bool {
        self.inbox.lock().is_ok_and(|i| i.touchpad_asked.is_some_and(|t| t.elapsed() < Duration::from_secs(1)))
    }

    /// Ask the running program to show a page ("wallpaper", "panels 0 1 2").
    pub fn show_page(&mut self, page: &str) {
        self.open = (self.open.0 + 1, page.to_string());
        self.last_publish = None;
    }

    /// Bring the snapshot up to date (at most four times a second).
    pub fn publish(&mut self, theme: &Theme, config: &Config, preset_id: &str, presets: &[(String, String)], language: &str, extra: Extra) {
        if !self.watching() || self.last_publish.is_some_and(|t| t.elapsed().as_millis() < 250) {
            return;
        }
        self.last_publish = Some(Instant::now());
        let mut doc = toml::Table::new();
        let monitors = extra.monitors.iter().map(|m| {
            let mut t = toml::Table::new();
            t.insert("name".into(), m.name.as_str().into());
            t.insert("modes".into(), toml::Value::Array(m.modes.iter().map(|&(w, h, r)| toml::Value::Array(vec![(w as i64).into(), (h as i64).into(), (r as i64).into()])).collect()));
            t.insert("mm".into(), toml::Value::Array(vec![(m.mm.0 as i64).into(), (m.mm.1 as i64).into()]));
            toml::Value::Table(t)
        });
        doc.insert("monitors".into(), toml::Value::Array(monitors.collect()));
        doc.insert("camera_status".into(), extra.camera_status.into());
        doc.insert("search_status".into(), extra.search_status.into());
        if let Some(a) = extra.wall_accent {
            doc.insert("wall_accent".into(), toml::Value::Array(a.iter().map(|&v| (v as f64).into()).collect()));
        }
        doc.insert("open".into(), toml::Value::Array(vec![self.open.0.into(), self.open.1.as_str().into()]));
        doc.insert("preset_id".into(), preset_id.into());
        doc.insert("language".into(), language.into());
        doc.insert("presets".into(), toml::Value::Array(presets.iter().map(|(id, name)| toml::Value::Array(vec![id.as_str().into(), name.as_str().into()])).collect()));
        if let (Ok(t), Ok(c)) = (toml::Value::try_from(theme), toml::Value::try_from(config)) {
            doc.insert("theme".into(), t);
            doc.insert("config".into(), c);
        }
        if let (Ok(text), Ok(mut snap)) = (toml::to_string(&doc), self.snapshot.lock()) {
            if *snap != text {
                *snap = text;
            }
        }
    }

    /// What programs sent since the last turn.
    pub fn take(&self) -> (Option<Theme>, Option<Config>, Vec<(String, String)>) {
        match self.inbox.lock() {
            Ok(mut i) => (i.theme.take(), i.config.take(), std::mem::take(&mut i.actions)),
            Err(_) => (None, None, Vec::new()),
        }
    }
}

/// An action sent by name, as the shell's own type; unknown names are ignored.
pub fn action_of(name: &str, arg: &str) -> Option<SettingsAction> {
    Some(match name {
        "preset" => SettingsAction::Preset(arg.to_string()),
        "language" => SettingsAction::SetLanguage(arg.to_string()),
        "save_template" => SettingsAction::SaveTemplate(arg.to_string()),
        "import_template" => SettingsAction::ImportTemplate(arg.to_string()),
        "apply_displays" => SettingsAction::ApplyDisplays,
        "test_notification" => SettingsAction::TestNotification,
        "test_osd" => SettingsAction::TestOsd,
        "forget_search_index" => SettingsAction::ForgetSearchIndex,
        "test_gesture" => SettingsAction::TestGesture(match arg {
            "like" => "like",
            "dislike" => "dislike",
            "peace" => "peace",
            _ => return None,
        }),
        "wallpaper" => SettingsAction::Wallpaper(toml::from_str::<WallpaperSpec>(arg).ok()?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_known_by_name() {
        assert!(matches!(action_of("preset", "aero"), Some(SettingsAction::Preset(p)) if p == "aero"));
        assert!(matches!(action_of("test_gesture", "like"), Some(SettingsAction::TestGesture("like"))));
        assert!(action_of("test_gesture", "wave").is_none());
        assert!(action_of("nonsense", "").is_none());
    }

    #[test]
    fn a_theme_and_a_config_cross_as_toml() {
        let theme = Theme::default();
        let text = toml::to_string(&toml::Value::try_from(&theme).unwrap()).unwrap();
        assert_eq!(toml::from_str::<Theme>(&text).unwrap(), theme);
        let cfg = Config::default();
        let text = toml::to_string(&toml::Value::try_from(&cfg).unwrap()).unwrap();
        assert!(toml::from_str::<Config>(&text).is_ok());
    }
}
