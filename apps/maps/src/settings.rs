//! What the program remembers between runs: `~/.config/memrium/maps.toml`.

use crate::net;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub lat: f64,
    pub lon: f64,
    pub zoom: f64,
    pub bearing: f64,
    pub pitch: f64,
    pub three_d: bool,
    pub tiles: bool,
    pub buildings: bool,
    /// the map's own dark look in a dark theme
    pub dark_map: bool,
    /// the ground's shape, power lines and bridges in the 3D view
    pub terrain: bool,
    pub power: bool,
    pub bridges: bool,
    /// the sidebar is glass (else plain paper)
    pub glass_sidebar: bool,
}

impl Default for Saved {
    fn default() -> Saved {
        // Kyiv, the Maidan
        Saved { lat: 50.4501, lon: 30.5234, zoom: 15.0, bearing: 0.0, pitch: 0.0, three_d: false, tiles: true, buildings: true, dark_map: true, terrain: true, power: true, bridges: true, glass_sidebar: false }
    }
}

pub fn path() -> PathBuf {
    net::config_root().join("maps.toml")
}

pub fn load() -> Saved {
    std::fs::read_to_string(path()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(s: &Saved) {
    if let Ok(t) = toml::to_string(s) {
        let _ = net::write_atomic(&path(), t.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_back_and_missing_keys_take_defaults() {
        let s = Saved { lat: 1.5, three_d: true, ..Saved::default() };
        let t = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<Saved>(&t).unwrap(), s);
        let partial: Saved = toml::from_str("zoom = 12.0").unwrap();
        assert_eq!(partial.zoom, 12.0);
        assert!(partial.tiles && partial.lat == Saved::default().lat);
    }
}
