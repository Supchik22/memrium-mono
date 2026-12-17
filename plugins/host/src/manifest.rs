//! `plugin.toml`: what a package says it is and what it asks for.

use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct Permission {
    pub name: String,
    #[serde(default)]
    pub why: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: String,
    pub extends: Vec<String>,
    /// a launcher source: what the person types to reach it (without `launcher.all` it sees nothing else)
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default, rename = "permission")]
    pub permissions: Vec<Permission>,
}

/// An id names folders: small letters, digits and dashes.
pub fn good_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn known(name: &str) -> bool {
    matches!(name, "storage.sync" | "models.syntax" | "notify" | "net.added" | "launcher.all" | "assistant" | "assistant.commands" | "page.text" | "page.mark")
        || name.strip_prefix("net:").is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && h.contains('.'))
        || name.strip_prefix("data.read:").or_else(|| name.strip_prefix("data.write:")).is_some_and(good_id)
}

pub fn parse(text: &str) -> Result<Manifest, String> {
    let m: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
    if !good_id(&m.id) {
        return Err(format!("`{}` is not a good id", m.id));
    }
    if m.api != "1" {
        return Err(format!("it needs version {} of the interface; this host has 1", m.api));
    }
    if m.keyword.as_deref().is_some_and(|k| !(1..=20).contains(&k.len()) || !k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())) {
        return Err("a keyword is small letters and digits, up to 20".into());
    }
    if m.extends.iter().any(|e| e == "launcher") && m.keyword.is_none() && !m.permissions.iter().any(|p| p.name == "launcher.all") {
        return Err("a launcher source needs a keyword, or the permission `launcher.all`".into());
    }
    for p in &m.permissions {
        if !known(&p.name) {
            return Err(format!("unknown permission `{}`", p.name));
        }
        if p.why.trim().is_empty() {
            return Err(format!("permission `{}` does not say why", p.name));
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launcher_source_has_a_keyword() {
        let head = "id = \"a\"\nname = \"A\"\nversion = \"1\"\napi = \"1\"\nextends = [\"launcher\"]\n";
        assert!(parse(head).is_err());
        assert!(parse(&format!("{head}keyword = \"emoji\"\n")).is_ok());
        assert!(parse(&format!("{head}keyword = \"Emo ji\"\n")).is_err());
    }

    const HEAD: &str = "id = \"a\"\nname = \"A\"\nversion = \"1\"\napi = \"1\"\nextends = [\"notes\"]\n";

    #[test]
    fn permissions_are_known_and_say_why() {
        let with = |name: &str, why: &str| parse(&format!("{HEAD}[[permission]]\nname = \"{name}\"\nwhy = \"{why}\"\n"));
        assert!(with("notify", "To tell.").is_ok());
        assert!(with("net:api.example.org", "Rates.").is_ok());
        for (name, why) in [("notify", " "), ("files", "x"), ("net:*", "x"), ("net:localhost", "x"), ("data.read:../a", "x")] {
            assert!(with(name, why).is_err(), "{name}");
        }
        assert!(parse(&HEAD.replace("\"a\"", "\"../a\"")).is_err());
    }
}
