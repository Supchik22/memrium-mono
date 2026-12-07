//! `org.freedesktop.impl.portal.Settings`: what programs ask the portal for the look of the desktop. Only what the shell
//! itself knows is answered here, everything else (fonts, accent, ...) falls through to the next backend (GTK's):
//!
//! - `org.gnome.desktop.wm.preferences` `button-layout`: where a program's own header bar puts close, minimize and
//!   maximize. It comes from the theme's window frame (side and order), the same one the compositor draws.
//! - `org.freedesktop.appearance` `color-scheme`: 1 dark, 2 light.
//!
//! The theme is read from the shell's config; when it changes, `SettingChanged` tells the programs that are running.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{interface, DBusError};

const WM: &str = "org.gnome.desktop.wm.preferences";
const APPEARANCE: &str = "org.freedesktop.appearance";
const IFACE: &str = "org.freedesktop.impl.portal.Settings";

#[derive(DBusError, Debug)]
#[zbus(prefix = "org.freedesktop.portal.Error")]
enum PortalError {
    #[zbus(error)]
    ZBus(zbus::Error),
    NotFound(String),
}

/// The values the shell serves, as (namespace, key, value).
type Entries = Vec<(&'static str, &'static str, OwnedValue)>;

fn string(s: &str) -> OwnedValue {
    OwnedValue::try_from(Value::from(s)).expect("a string is a plain value")
}

fn entries() -> Entries {
    let theme = memrium_de::theme::Config::load().resolve();
    // "Give them the shell's look" off: leave the answer to the next backend
    if !theme.ui.style_apps || theme.ui.follow_gtk {
        return Vec::new();
    }
    let mut out: Entries = Vec::new();
    if let Some(layout) = memrium_de::gtkcss::button_layout(&theme) {
        out.push((WM, "button-layout", string(&layout)));
    }
    let scheme = if theme.dark { 1u32 } else { 2u32 };
    out.push((APPEARANCE, "color-scheme", OwnedValue::from(scheme)));
    out
}

/// Does a namespace the program asked for match (`""` and `*` are all of them, `org.gnome.*` a prefix)?
fn wanted(patterns: &[String], ns: &str) -> bool {
    patterns.is_empty() || patterns.iter().any(|p| p.is_empty() || p == "*" || p == ns || p.strip_suffix(".*").is_some_and(|pre| ns.starts_with(pre)) || p.strip_suffix('*').is_some_and(|pre| ns.starts_with(pre)))
}

pub struct Settings {
    state: Arc<Mutex<Entries>>,
}

impl Settings {
    pub fn new() -> (Settings, Arc<Mutex<Entries>>) {
        let state = Arc::new(Mutex::new(entries()));
        (Settings { state: state.clone() }, state)
    }
}

#[interface(name = "org.freedesktop.impl.portal.Settings")]
impl Settings {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    fn read_all(&self, namespaces: Vec<String>) -> HashMap<String, HashMap<String, OwnedValue>> {
        let mut out: HashMap<String, HashMap<String, OwnedValue>> = HashMap::new();
        for (ns, key, v) in self.state.lock().unwrap().iter() {
            if wanted(&namespaces, ns) {
                out.entry(ns.to_string()).or_default().insert(key.to_string(), v.try_clone().expect("plain values clone"));
            }
        }
        out
    }

    fn read(&self, namespace: &str, key: &str) -> Result<OwnedValue, PortalError> {
        self.state.lock().unwrap().iter().find(|(n, k, _)| *n == namespace && *k == key).map(|(_, _, v)| v.try_clone().expect("plain values clone")).ok_or_else(|| PortalError::NotFound(format!("{namespace} {key} is not ours")))
    }

    #[zbus(signal)]
    async fn setting_changed(emitter: &SignalEmitter<'_>, namespace: &str, key: &str, value: Value<'_>) -> zbus::Result<()>;
}

/// Watch the shell's config and tell the programs about a value that changed. Runs on a thread of its own: the config is
/// small and the check is one `stat` a second.
pub fn watch(conn: zbus::Connection, path: &'static str, state: Arc<Mutex<Entries>>) {
    std::thread::Builder::new()
        .name("settings-watch".into())
        .spawn(move || {
            let mut seen: Option<SystemTime> = None;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let stamp = std::fs::metadata(memrium_de::theme::Config::path()).and_then(|m| m.modified()).ok();
                if stamp == seen {
                    continue;
                }
                seen = stamp;
                let now = entries();
                let changed: Vec<(&str, &str, OwnedValue)> = {
                    let mut old = state.lock().unwrap();
                    let mut changed: Vec<_> = now.iter().filter(|(n, k, v)| !old.iter().any(|(on, ok, ov)| on == n && ok == k && ov == v)).map(|(n, k, v)| (*n, *k, v.try_clone().expect("plain values clone"))).collect();
                    // a value that is gone (the look is not given any more) is the next backend's again; programs re-read it
                    for (n, k, _) in old.iter().filter(|(n, k, _)| !now.iter().any(|(nn, nk, _)| nn == n && nk == k)) {
                        changed.push((*n, *k, string("")));
                    }
                    *old = now;
                    changed
                };
                for (ns, key, value) in changed {
                    let _ = zbus::block_on(conn.emit_signal(None::<&str>, path, IFACE, "SettingChanged", &(ns, key, Value::from(value))));
                }
            }
        })
        .ok();
}
