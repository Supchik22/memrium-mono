//! The shell's side of the conversation, over D-Bus (`io.github.supchik22.Memrium.Settings`, served by the
//! compositor's `settings_service.rs`). Theme and config cross as TOML text.

use memrium_de::theme::{Config, Theme};
use zbus::blocking::Connection;

const BUS: &str = "io.github.supchik22.Memrium.Settings";
const PATH: &str = "/io/github/supchik22/Memrium/Settings";

pub struct State {
    pub theme: Theme,
    pub config: Config,
    pub preset_id: String,
    pub presets: Vec<(String, String)>,
    pub language: String,
}

pub struct Shell {
    conn: Connection,
}

impl Shell {
    /// Connect to the shell; None when it is not there (the program then reads the files itself).
    pub fn connect() -> Option<Shell> {
        let conn = Connection::session().ok()?;
        conn.call_method(Some(BUS), PATH, Some(BUS), "GetState", &()).ok()?;
        Some(Shell { conn })
    }

    /// The shell's state. The first answer of a shell that was not asked before is empty: ask again a moment later.
    pub fn state(&self) -> Option<State> {
        for _ in 0..20 {
            let text: String = self.conn.call_method(Some(BUS), PATH, Some(BUS), "GetState", &()).ok()?.body().deserialize().ok()?;
            if let Some(s) = parse(&text) {
                return Some(s);
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        None
    }

    pub fn set_theme(&self, theme: &Theme) {
        if let Ok(text) = toml::to_string(&theme) {
            let _ = self.conn.call_method(Some(BUS), PATH, Some(BUS), "SetTheme", &(text,));
        }
    }

    pub fn set_config(&self, config: &Config) {
        if let Ok(text) = toml::to_string(&config) {
            let _ = self.conn.call_method(Some(BUS), PATH, Some(BUS), "SetConfig", &(text,));
        }
    }

    pub fn action(&self, name: &str, arg: &str) {
        let _ = self.conn.call_method(Some(BUS), PATH, Some(BUS), "Action", &(name, arg));
    }
}

fn parse(text: &str) -> Option<State> {
    let doc: toml::Table = text.parse().ok()?;
    let theme = doc.get("theme")?.clone().try_into().ok()?;
    let config = doc.get("config")?.clone().try_into().ok()?;
    let presets = doc.get("presets").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_str()?.to_string()))).collect()).unwrap_or_default();
    Some(State {
        theme,
        config,
        preset_id: doc.get("preset_id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        presets,
        language: doc.get("language").and_then(|v| v.as_str()).unwrap_or("auto").to_string(),
    })
}
