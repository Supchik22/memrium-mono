//! The choices about a paired phone's programs, for System Settings > Phone. The Memrium Link daemon (`link/`) reads
//! `~/.config/memrium/phone.toml` for every notification and writes the list of programs that have sent one; the format
//! is described in `link/daemon/src/rules.rs`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    Always,
    #[default]
    Unpaired,
    Never,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Rule {
    pub show: Show,
    pub calls: bool,
    /// the pair's desktop id; "" for none; absent: found by itself
    #[serde(skip_serializing_if = "Option::is_none")]
    pub twin: Option<String>,
}

impl Default for Rule {
    fn default() -> Self {
        Rule { show: Show::default(), calls: true, twin: None }
    }
}

#[derive(Serialize, Deserialize, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Choices {
    pub hide_duplicates: bool,
    pub apps: BTreeMap<String, Rule>,
}

impl Choices {
    /// Only what differs from the defaults is kept.
    pub fn set(&mut self, package: &str, rule: Rule) {
        if rule == Rule::default() {
            self.apps.remove(package);
        } else {
            self.apps.insert(package.into(), rule);
        }
    }

    pub fn of(&self, package: &str) -> Rule {
        self.apps.get(package).cloned().unwrap_or_default()
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct SeenApp {
    pub label: String,
    /// the pair the daemon found by itself
    #[serde(default)]
    pub auto: Option<String>,
}

#[derive(Deserialize, Default)]
struct Seen {
    #[serde(default)]
    apps: BTreeMap<String, SeenApp>,
}

fn choices_path() -> PathBuf {
    crate::theme::config_dir().join("phone.toml")
}

fn seen_path() -> Option<PathBuf> {
    let data = match std::env::var_os("XDG_DATA_HOME") {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".local/share"),
    };
    Some(data.join("memrium/link/seen.toml"))
}

/// What the Phone page works with.
#[derive(Default)]
pub struct Page {
    pub choices: Choices,
    /// (package, program), by the program's name
    pub seen: Vec<(String, SeenApp)>,
    /// this computer's programs, as (desktop id, name)
    pub programs: Vec<(String, String)>,
    /// the package whose pair is being chosen, and what the list is filtered by
    pub picking: Option<String>,
    pub query: String,
    /// the program whose settings are open, and what the tiles are filtered by
    pub open: Option<String>,
    pub filter: String,
    /// a click changed what the page holds: it wants drawing again
    pub redraw: bool,
}

impl Page {
    pub fn load() -> Page {
        let read = |p: PathBuf| std::fs::read_to_string(p).ok();
        let choices = read(choices_path()).and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        let seen: Seen = seen_path().and_then(read).and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        let mut seen: Vec<_> = seen.apps.into_iter().collect();
        seen.sort_by_key(|(_, a)| a.label.to_lowercase());
        // the list of programs is only worth reading when there is something to pair
        let mut programs: Vec<(String, String)> = if seen.is_empty() {
            Vec::new()
        } else {
            crate::apps::scan().into_iter().filter(|a| !a.id.starts_with("memrium_phone.")).map(|a| (a.id, a.name)).collect()
        };
        programs.sort_by_key(|(_, n)| n.to_lowercase());
        Page { choices, seen, programs, picking: None, query: String::new(), open: None, filter: String::new(), redraw: false }
    }

    pub fn save(&self) {
        let path = choices_path();
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let text = toml::to_string(&self.choices).map_err(std::io::Error::other)?;
            let tmp = path.with_extension("new");
            std::fs::write(&tmp, text)?;
            std::fs::rename(tmp, &path)
        };
        if let Err(e) = write() {
            eprintln!("memrium: could not save {}: {e}", path.display());
        }
    }

    pub fn name_of(&self, id: &str) -> String {
        self.programs.iter().find(|(i, _)| i == id).map_or_else(|| id.to_string(), |(_, n)| n.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_not_written_and_choices_come_back() {
        let mut c = Choices::default();
        c.set("a", Rule::default());
        c.set("b.c", Rule { show: Show::Never, calls: false, twin: Some(String::new()) });
        let text = toml::to_string(&c).unwrap();
        assert!(!text.contains("[apps.a]"));
        assert_eq!(toml::from_str::<Choices>(&text).unwrap(), c);
    }
}
