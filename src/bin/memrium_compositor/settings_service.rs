//! The shell's D-Bus side for the Settings program: `io.github.supchik22.Memrium.Settings`.
//!
//! Settings is a program of its own (`memrium_settings`); it has no part of the shell's memory, so it asks for the state
//! here and hands changes back. Everything crosses as TOML text, the form the theme and the config are saved in:
//!
//! * `GetState() -> s`: `theme`, `config`, `preset_id`, `presets`, `language` as one TOML document.
//! * `SetTheme(s) -> b`, `SetConfig(s) -> b`: a changed copy; the shell applies it as it applies the built-in window's.
//! * `Action(name, arg) -> b`: what is not a field (switch template, save one, test a notification...).
//!
//! The shell does not serialise anything until a program has asked for the state once (`watching`).

use memrium_de::settings::SettingsAction;
use memrium_de::theme::{Config, Theme, WallpaperSpec};
use std::sync::{Arc, Mutex};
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
    /// a program asked for the state: the shell keeps `snapshot` up to date from now on
    pub watching: bool,
}

struct Service {
    inbox: Arc<Mutex<Inbox>>,
    snapshot: Arc<Mutex<String>>,
}

#[interface(name = "io.github.supchik22.Memrium.Settings")]
impl Service {
    fn get_state(&self) -> String {
        if let Ok(mut i) = self.inbox.lock() {
            i.watching = true;
        }
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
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
    last_publish: Option<std::time::Instant>,
}

impl SettingsService {
    pub fn new() -> SettingsService {
        SettingsService { conn: None, inbox: Arc::default(), snapshot: Arc::default(), last_publish: None }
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
        self.conn.is_some() && self.inbox.lock().is_ok_and(|i| i.watching)
    }

    /// Bring the snapshot up to date (at most four times a second).
    pub fn publish(&mut self, theme: &Theme, config: &Config, preset_id: &str, presets: &[(String, String)], language: &str) {
        if !self.watching() || self.last_publish.is_some_and(|t| t.elapsed().as_millis() < 250) {
            return;
        }
        self.last_publish = Some(std::time::Instant::now());
        let mut doc = toml::Table::new();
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
