//! Where the Telegram API credentials come from, and where the session lives.
//!
//! `api_id` / `api_hash` are per-application secrets issued at <https://my.telegram.org> ("API development tools").
//! Order: environment (`LEGRAMIUM_API_ID`, `LEGRAMIUM_API_HASH`), then `$XDG_CONFIG_HOME/memrium/legramium.toml`.
//! The hash is never logged or printed.

use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub api_id: i32,
    pub api_hash: String,
}

impl std::fmt::Debug for Credentials {
    // keep the hash out of any debug output
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Credentials {{ api_id: {}, api_hash: <hidden> }}", self.api_id)
    }
}

#[derive(Deserialize, Default)]
struct File {
    api_id: Option<toml::Value>,
    api_hash: Option<String>,
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".config"));
    base.join("memrium").join("legramium.toml")
}

/// The folder of the session file (created by the caller).
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    base.join("memrium").join("legramium")
}

/// Parse the TOML text. `api_id` may be a number or a quoted number.
pub fn parse_file(text: &str) -> Option<Credentials> {
    let f: File = toml::from_str(text).ok()?;
    let api_id = match f.api_id? {
        toml::Value::Integer(i) => i32::try_from(i).ok()?,
        toml::Value::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    let api_hash = f.api_hash?.trim().to_string();
    valid(api_id, api_hash)
}

fn valid(api_id: i32, api_hash: String) -> Option<Credentials> {
    (api_id > 0 && !api_hash.is_empty()).then_some(Credentials { api_id, api_hash })
}

/// Environment first, then the file.
pub fn load_from(env_id: Option<&str>, env_hash: Option<&str>, file: Option<&str>) -> Option<Credentials> {
    if let (Some(id), Some(hash)) = (env_id, env_hash) {
        if let Some(c) = id.trim().parse().ok().and_then(|id| valid(id, hash.trim().to_string())) {
            return Some(c);
        }
    }
    file.and_then(parse_file)
}

pub fn load() -> Option<Credentials> {
    let file = std::fs::read_to_string(config_path()).ok();
    load_from(std::env::var("LEGRAMIUM_API_ID").ok().as_deref(), std::env::var("LEGRAMIUM_API_HASH").ok().as_deref(), file.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers_and_strings() {
        let c = parse_file("api_id = 12345\napi_hash = \"abcdef\"\n").unwrap();
        assert_eq!((c.api_id, c.api_hash.as_str()), (12345, "abcdef"));
        assert!(parse_file("api_id = \"777\"\napi_hash = \"h\"").is_some());
    }

    #[test]
    fn rejects_incomplete() {
        assert!(parse_file("api_id = 1").is_none());
        assert!(parse_file("api_hash = \"x\"").is_none());
        assert!(parse_file("api_id = 0\napi_hash = \"x\"").is_none());
        assert!(parse_file("not toml at all [").is_none());
    }

    #[test]
    fn env_wins_over_file() {
        let file = "api_id = 1\napi_hash = \"file\"";
        let c = load_from(Some("42"), Some("envhash"), Some(file)).unwrap();
        assert_eq!(c.api_id, 42);
        assert_eq!(load_from(None, None, Some(file)).unwrap().api_hash, "file");
        // a broken environment falls back to the file
        assert_eq!(load_from(Some("x"), Some("y"), Some(file)).unwrap().api_id, 1);
        assert!(load_from(None, None, None).is_none());
    }

    #[test]
    fn debug_hides_hash() {
        let c = Credentials { api_id: 1, api_hash: "secret".into() };
        assert!(!format!("{c:?}").contains("secret"));
    }
}
