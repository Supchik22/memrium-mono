//! What the user chose in the settings window, kept in `.settings.toml` in the notes folder (beside `.zoom`).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// the bar of formats over selected text
    pub bar: bool,
    /// what is on the bar, in order: a format by its name, `extensions` (the button that opens the actions of
    /// extensions), or `plugin/action` for an action that has a button of its own (see `bar.rs`)
    pub items: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { bar: true, items: crate::bar::default_items() }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(dir.join(".settings.toml")).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(t) = toml::to_string_pretty(self) {
            let _ = std::fs::write(dir.join(".settings.toml"), t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_kept_and_a_missing_file_gives_the_usual_ones() {
        let dir = std::env::temp_dir().join(format!("myelin-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        let mut s = Settings::default();
        s.items.retain(|n| n != "strike");
        s.items.push("rozbir/members".into());
        s.bar = false;
        s.save(&dir);
        assert_eq!(Settings::load(&dir), s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
