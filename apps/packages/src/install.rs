//! Installing a package into the user's profile (`nix profile install`): no root, no rebuild of the system, the
//! program shows up in the menu at once. Taking it out is `nix profile remove`. What the profile holds is read from
//! `nix profile list --json` (the elements' attribute paths), so the card knows which packages it can remove.
//! Fonts are left to `fonts.packages` (fontconfig does not look into a profile).

use crate::catalog::Installed;
use crate::source::{installable, Msg};
use crate::trial::Trial;
use chebrium::app::Waker;
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Instant;

/// The key a package's install state is kept under in `trials` (the "try it" state has the bare attribute).
pub fn key(attr: &str) -> String {
    format!("install:{attr}")
}

fn nix() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]);
    c.env("NIXPKGS_ALLOW_UNFREE", "1");
    c
}

/// The attributes of nixpkgs packages in the profile, and the name each element is removed by.
/// An element is `{ "attrPath": "legacyPackages.x86_64-linux.firefox", … }`, under its name (nix 2.20+) or in a list.
pub fn parse_profile(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let els = &v["elements"];
    let mut out = Vec::new();
    let mut take = |name: String, e: &serde_json::Value| {
        let Some(path) = e["attrPath"].as_str() else { return };
        // legacyPackages.<system>.<attr…>
        let mut parts = path.splitn(3, '.');
        if let (Some("legacyPackages"), Some(_), Some(attr)) = (parts.next(), parts.next(), parts.next()) {
            out.push((attr.to_string(), name));
        }
    };
    match els {
        serde_json::Value::Object(m) => m.iter().for_each(|(k, e)| take(k.clone(), e)),
        serde_json::Value::Array(a) => a.iter().enumerate().for_each(|(i, e)| take(i.to_string(), e)),
        _ => {}
    }
    out
}

/// The packages of the profile: attribute -> the element's name.
pub fn read_profile() -> Vec<(String, String)> {
    let out = nix().args(["profile", "list", "--json"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    out.map(|o| parse_profile(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// Put `attr` into the profile (or take it out) on a thread. Progress goes out as `Msg::Trial(key, …)`; when it is
/// done the installed set and the profile are read again.
pub fn start(system: String, attr: String, remove: bool, tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let k = key(&attr);
        let send = |m: Msg| {
            let _ = tx.send(m);
            if let Some(w) = &waker {
                w.wake();
            }
        };
        let since = Instant::now();
        send(Msg::Trial(k.clone(), Trial::Fetching { since, line: String::new() }));
        let mut cmd = nix();
        if remove {
            let name = read_profile().into_iter().find(|(a, _)| *a == attr).map(|(_, n)| n);
            let Some(name) = name else { return send(Msg::Trial(k, Trial::Failed(chebrium::i18n::tr("It is not in your profile").into_owned()))) };
            cmd.args(["profile", "remove", &name]);
        } else {
            cmd.args(["profile", "install", "--impure", &installable(&system, &attr)]);
        }
        let child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return send(Msg::Trial(k, Trial::Failed(format!("nix: {e}")))),
        };
        let mut errors = Vec::new();
        if let Some(err) = child.stderr.take() {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                let l = line.trim().to_string();
                if l.is_empty() {
                    continue;
                }
                if l.starts_with("error") || !errors.is_empty() {
                    errors.push(l.clone());
                }
                let shown = match l.split_once("copying path '") {
                    Some((_, rest)) => rest.split('\'').next().and_then(|p| p.rsplit('/').next()).map(|n| n.splitn(2, '-').nth(1).unwrap_or(n).to_string()).map(|n| chebrium::i18n::trf("Downloading {}", &[n])).unwrap_or(l.clone()),
                    None => l.clone(),
                };
                send(Msg::Trial(k.clone(), Trial::Fetching { since, line: shown }));
            }
        }
        match child.wait() {
            Ok(s) if s.success() => {
                send(Msg::Profile(read_profile().into_iter().map(|(a, _)| a).collect::<HashSet<_>>()));
                send(Msg::Installed(Installed::read()));
                let done = if remove { "Removed from your profile" } else { "Installed in your profile" };
                send(Msg::Trial(k, Trial::Started(chebrium::i18n::tr(done).into_owned())));
            }
            Ok(_) => {
                let e = errors.iter().find(|l| l.starts_with("error")).cloned().unwrap_or_else(|| "nix failed".into());
                send(Msg::Trial(k, Trial::Failed(e.trim_start_matches("error:").trim().to_string())));
            }
            Err(e) => send(Msg::Trial(k, Trial::Failed(e.to_string()))),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_lists_nixpkgs_attributes() {
        let new = r#"{"elements":{"firefox":{"attrPath":"legacyPackages.x86_64-linux.firefox"},"mine":{"attrPath":"packages.x86_64-linux.default"},"obs":{"attrPath":"legacyPackages.x86_64-linux.obs-studio-plugins.wlrobs"}},"version":3}"#;
        let mut got = parse_profile(new);
        got.sort();
        assert_eq!(got, vec![("firefox".to_string(), "firefox".to_string()), ("obs-studio-plugins.wlrobs".to_string(), "obs".to_string())]);
        let old = r#"{"elements":[{"attrPath":"legacyPackages.x86_64-linux.hello"}],"version":2}"#;
        assert_eq!(parse_profile(old), vec![("hello".to_string(), "0".to_string())]);
        assert!(parse_profile("nonsense").is_empty());
    }
}
