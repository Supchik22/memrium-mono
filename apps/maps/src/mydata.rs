//! My own map: the places the person saved on it (routes come next). One file of its own, by the person's name for it, in
//! the data folder (`~/.local/share/memrium/maps/my-map.json`), so that it can be copied, backed up and, later, shared as it
//! is. The file says which version of the format wrote it; what this program does not know in it (routes, a newer
//! version's fields) is kept as it was and written back, and a file of a newer version is shown but never changed.

use crate::net;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

/// The format this program writes.
pub const VERSION: u32 = 1;

/// The colours a place can have, by name (the names are what the file keeps).
pub const COLOURS: [(&str, [f32; 3]); 8] = [
    ("red", [0.91, 0.30, 0.27]),
    ("orange", [0.96, 0.55, 0.16]),
    ("yellow", [0.95, 0.76, 0.15]),
    ("green", [0.27, 0.70, 0.36]),
    ("teal", [0.13, 0.67, 0.67]),
    ("blue", [0.23, 0.55, 1.0]),
    ("purple", [0.60, 0.40, 0.88]),
    ("pink", [0.92, 0.38, 0.65]),
];

/// The pictures a place can have (Lucide names).
pub const ICONS: [&str; 10] = ["map-pin", "house", "star", "heart", "tag", "users", "camera", "leaf", "mountain", "flame"];

pub fn colour_of(name: &str) -> [f32; 3] {
    COLOURS.iter().find(|c| c.0 == name).map_or(COLOURS[5].1, |c| c.1)
}

/// A place the person saved.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Spot {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default = "default_colour")]
    pub colour: String,
    pub lon: f64,
    pub lat: f64,
}

fn default_icon() -> String {
    ICONS[0].into()
}

fn default_colour() -> String {
    "blue".into()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct FileData {
    version: u32,
    #[serde(default)]
    places: Vec<Spot>,
    /// everything else in the file (`routes` once there are some): kept as it is
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl Default for FileData {
    fn default() -> FileData {
        FileData { version: VERSION, places: Vec::new(), rest: Map::new() }
    }
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    base.join("memrium/maps/my-map.json")
}

/// The person's map, and where it is kept (none: nowhere, as in tests).
#[derive(Default)]
pub struct Mine {
    data: FileData,
    path: Option<PathBuf>,
    dirty: bool,
    /// written by a newer version: shown, never changed
    pub read_only: bool,
    /// the file could not be read (it is left alone, and nothing is written over it)
    pub unreadable: bool,
}

fn new_id() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    t.wrapping_add(N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) | 1
}

impl Mine {
    /// Reads the file at `path` (a missing one is an empty map); changes are written there.
    pub fn load(path: PathBuf) -> Mine {
        let mut m = Mine { path: Some(path.clone()), ..Mine::default() };
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<FileData>(&text) {
                Ok(data) => {
                    m.read_only = data.version > VERSION;
                    m.data = data;
                }
                // (a file that cannot be read is not written over: it may be mended by hand)
                Err(_) => m.unreadable = true,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => m.unreadable = true,
        }
        m
    }

    pub fn places(&self) -> &[Spot] {
        &self.data.places
    }

    pub fn get(&self, id: u64) -> Option<&Spot> {
        self.data.places.iter().find(|p| p.id == id)
    }

    fn locked(&self) -> bool {
        self.read_only || self.unreadable
    }

    /// A new place; none when the file may not be changed.
    pub fn add(&mut self, lon: f64, lat: f64, name: &str) -> Option<u64> {
        if self.locked() {
            return None;
        }
        let id = new_id();
        self.data.places.push(Spot { id, name: name.into(), note: String::new(), icon: default_icon(), colour: default_colour(), lon, lat });
        self.dirty = true;
        Some(id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        if self.locked() {
            return false;
        }
        let before = self.data.places.len();
        self.data.places.retain(|p| p.id != id);
        self.dirty |= self.data.places.len() != before;
        self.data.places.len() != before
    }

    /// Changes a place; it is written only when something changed.
    pub fn edit(&mut self, id: u64, change: impl FnOnce(&mut Spot)) {
        if self.locked() {
            return;
        }
        if let Some(p) = self.data.places.iter_mut().find(|p| p.id == id) {
            let before = p.clone();
            change(p);
            self.dirty |= *p != before;
        }
    }

    /// Writes what changed (the whole file, at once: a half-written map is never seen).
    pub fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let Some(path) = &self.path else { return };
        if let Ok(text) = serde_json::to_string_pretty(&self.data) {
            let _ = net::write_atomic(path, text.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("memrium-mydata-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("my-map.json")
    }

    #[test]
    fn places_are_kept_between_runs() {
        let path = scratch("keep");
        let mut a = Mine::load(path.clone());
        assert!(a.places().is_empty());
        let home = a.add(30.5, 50.4, "Home").unwrap();
        let cafe = a.add(24.0, 49.8, "Cafe").unwrap();
        a.edit(cafe, |p| {
            p.note = "good coffee".into();
            p.colour = "orange".into();
            p.icon = "heart".into();
        });
        a.flush();
        let b = Mine::load(path.clone());
        assert_eq!(b.places().len(), 2);
        assert_eq!(b.get(home).unwrap().name, "Home");
        let c = b.get(cafe).unwrap();
        assert_eq!((c.note.as_str(), c.colour.as_str(), c.icon.as_str()), ("good coffee", "orange", "heart"));
        let mut b = b;
        assert!(b.remove(home) && !b.remove(home));
        b.flush();
        assert_eq!(Mine::load(path.clone()).places().len(), 1);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn what_the_program_does_not_know_is_written_back_as_it_was() {
        let path = scratch("rest");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"version":1,"places":[{"id":7,"name":"A","lon":1.0,"lat":2.0}],"routes":[{"name":"5","stops":[1,2]}],"title":"Lviv"}"#).unwrap();
        let mut m = Mine::load(path.clone());
        // (defaults fill what a place leaves out)
        assert_eq!((m.get(7).unwrap().icon.as_str(), m.get(7).unwrap().colour.as_str()), ("map-pin", "blue"));
        m.edit(7, |p| p.name = "B".into());
        m.flush();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["routes"][0]["name"], "5");
        assert_eq!(v["title"], "Lviv");
        assert_eq!(v["places"][0]["name"], "B");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_newer_file_is_shown_and_never_changed_and_a_broken_one_is_left_alone() {
        let path = scratch("newer");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = r#"{"version":9,"places":[{"id":1,"name":"A","lon":1.0,"lat":2.0}]}"#;
        std::fs::write(&path, text).unwrap();
        let mut m = Mine::load(path.clone());
        assert!(m.read_only && m.places().len() == 1);
        assert!(m.add(0.0, 0.0, "x").is_none() && !m.remove(1));
        m.edit(1, |p| p.name = "changed".into());
        m.flush();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        std::fs::write(&path, "not json {").unwrap();
        let mut m = Mine::load(path.clone());
        assert!(m.unreadable && m.add(0.0, 0.0, "x").is_none());
        m.flush();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json {");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn ids_differ_and_unknown_names_take_the_default() {
        let mut m = Mine::default();
        let (a, b) = (m.add(0.0, 0.0, "a").unwrap(), m.add(0.0, 0.0, "b").unwrap());
        assert_ne!(a, b);
        assert_eq!(colour_of("nonsense"), COLOURS[5].1);
    }
}
