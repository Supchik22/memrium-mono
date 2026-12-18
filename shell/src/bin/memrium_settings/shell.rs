//! The shell's side of the conversation, over D-Bus (`io.github.supchik22.Memrium.Settings`, served by the
//! compositor's `settings_service.rs`). Theme and config cross as TOML text.

use memrium_de::display::MonitorInfo;
use memrium_de::theme::{Config, Theme};
use memrium_de::touchpad::{Finger, Snap};
use zbus::blocking::Connection;

const BUS: &str = "io.github.supchik22.Memrium.Settings";
const PATH: &str = "/io/github/supchik22/Memrium/Settings";

pub struct State {
    pub theme: Theme,
    pub config: Config,
    pub preset_id: String,
    pub presets: Vec<(String, String)>,
    pub language: String,
    pub monitors: Vec<MonitorInfo>,
    pub camera_status: String,
    pub search_status: String,
    pub wall_accent: Option<[f32; 3]>,
    /// the page last asked of a running program, numbered
    pub open: (i64, String),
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
            if let Some(s) = self.poll() {
                return Some(s);
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        None
    }

    /// One question, without waiting: None while the shell has nothing fresh.
    pub fn poll(&self) -> Option<State> {
        parse(&self.text()?)
    }

    /// The state as it crosses the bus.
    pub fn text(&self) -> Option<String> {
        self.conn.call_method(Some(BUS), PATH, Some(BUS), "GetState", &()).ok()?.body().deserialize().ok()
    }

    /// The fingers on the touchpad now.
    pub fn touchpad(&self) -> Option<Snap> {
        let text: String = self.conn.call_method(Some(BUS), PATH, Some(BUS), "Touchpad", &()).ok()?.body().deserialize().ok()?;
        let doc: toml::Table = text.parse().ok()?;
        let num = |v: &toml::Value| v.as_float().unwrap_or(0.0) as f32;
        let fingers = doc.get("fingers")?.as_array()?.iter().filter_map(|f| Some(Finger { id: f.get(0)?.as_integer()? as i32, x: num(f.get(1)?), y: num(f.get(2)?), press: num(f.get(3)?) })).collect();
        Some(Snap { present: doc.get("present")?.as_bool()?, aspect: num(doc.get("aspect")?), peak: doc.get("peak")?.as_integer()? as usize, touches: doc.get("touches")?.as_integer()? as u32, fingers })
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
    let int = |v: Option<&toml::Value>| v.and_then(|v| v.as_integer()).unwrap_or(0) as u32;
    let monitors = doc.get("monitors").and_then(|v| v.as_array()).map(|a| {
        a.iter()
            .filter_map(|m| {
                Some(MonitorInfo {
                    name: m.get("name")?.as_str()?.to_string(),
                    modes: m.get("modes")?.as_array()?.iter().map(|x| (int(x.get(0)), int(x.get(1)), int(x.get(2)))).collect(),
                    mm: (int(m.get("mm")?.get(0)), int(m.get("mm")?.get(1))),
                })
            })
            .collect()
    });
    let accent = doc.get("wall_accent").and_then(|v| v.as_array()).and_then(|a| Some([a.first()?.as_float()? as f32, a.get(1)?.as_float()? as f32, a.get(2)?.as_float()? as f32]));
    let text = |k: &str| doc.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    Some(State {
        monitors: monitors.unwrap_or_default(),
        camera_status: text("camera_status"),
        search_status: text("search_status"),
        wall_accent: accent,
        open: doc.get("open").and_then(|v| Some((v.get(0)?.as_integer()?, v.get(1)?.as_str()?.to_string()))).unwrap_or_default(),
        theme,
        config,
        preset_id: doc.get("preset_id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        presets,
        language: doc.get("language").and_then(|v| v.as_str()).unwrap_or("auto").to_string(),
    })
}
