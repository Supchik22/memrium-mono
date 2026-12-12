//! Third-party flakes: packages from any flake the user names, next to nixpkgs. Off until switched on, because a
//! flake is somebody's code: building or running its packages runs that code as the user.
//!
//! What keeps it honest:
//! - a flake is pinned to the revision it had when it was added; what is installed is what was listed;
//! - a flake's own `nixConfig` (extra caches, keys, options) is never accepted, nothing is evaluated impurely, and
//!   listing may not build anything (no import-from-derivation);
//! - installing asks a second time.
//! The list is kept in `~/.config/memrium/packages-flakes.json`; what is installed is read from the profile itself.

use crate::source::Msg as Out;
use chebrium::app::Waker;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Flake {
    /// as the user wrote it
    pub address: String,
    /// the same, pinned to one revision
    pub locked: String,
    #[serde(default)]
    pub revision: String,
    /// seconds since the epoch of that revision
    #[serde(default)]
    pub modified: u64,
    #[serde(default)]
    pub description: String,
    /// system -> the names under `packages`
    #[serde(default)]
    pub packages: BTreeMap<String, Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Store {
    pub enabled: bool,
    pub flakes: Vec<Flake>,
}

impl Store {
    fn path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).unwrap_or_else(|| PathBuf::from("."));
        base.join("memrium/packages-flakes.json")
    }

    pub fn load() -> Store {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)
    }

    /// Adds a flake, or replaces the one of the same address.
    pub fn put(&mut self, flake: Flake) {
        match self.flakes.iter_mut().find(|f| f.address == flake.address) {
            Some(f) => *f = flake,
            None => self.flakes.push(flake),
        }
    }
}

/// A package of a flake (or of anything that is not nixpkgs) in the profile.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// the name it is removed by
    pub name: String,
    /// `packages.<system>.<name>`
    pub attr: String,
    pub address: String,
}

pub fn parse_elements(json: &str) -> Vec<Element> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let one = |name: String, e: &serde_json::Value| {
        let attr = e["attrPath"].as_str().filter(|a| a.starts_with("packages."))?;
        let address = e["originalUrl"].as_str().or(e["url"].as_str())?;
        Some(Element { name, attr: attr.to_string(), address: address.to_string() })
    };
    match &v["elements"] {
        serde_json::Value::Object(m) => m.iter().filter_map(|(k, e)| one(k.clone(), e)).collect(),
        serde_json::Value::Array(a) => a.iter().enumerate().filter_map(|(i, e)| one(i.to_string(), e)).collect(),
        _ => Vec::new(),
    }
}

/// Where a flake lives, without the revision: two pins of one flake have the same.
pub fn identity(address: &str) -> String {
    let bare = address.split(['?', '#']).next().unwrap_or(address).trim_end_matches('/');
    for scheme in ["github:", "gitlab:", "sourcehut:"] {
        if let Some(rest) = bare.strip_prefix(scheme) {
            let two: Vec<&str> = rest.split('/').take(2).collect();
            return format!("{scheme}{}", two.join("/")).to_lowercase();
        }
    }
    bare.strip_prefix("git+file://").or_else(|| bare.strip_prefix("path:")).unwrap_or(bare).to_string()
}

/// What may be typed into the field, as the address handed to nix; the reason when it may not.
pub fn address(typed: &str) -> Result<String, &'static str> {
    let mut t = typed.trim();
    // a pasted web address of the usual hosts
    let rewritten;
    if let Some(rest) = t.strip_prefix("https://github.com/") {
        let two: Vec<&str> = rest.trim_end_matches('/').trim_end_matches(".git").split('/').take(2).collect();
        if two.len() == 2 {
            rewritten = format!("github:{}/{}", two[0], two[1]);
            t = &rewritten;
        }
    }
    if t.is_empty() || t.starts_with('-') || t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Type the address of a flake, like github:owner/repository");
    }
    if t.contains('#') {
        return Err("Leave out the part after #: the packages are listed for you");
    }
    if t.starts_with('/') {
        // nix copies a directory that git does not track whole into the store: that can be many gigabytes
        if !Path::new(t).join("flake.nix").is_file() || !Path::new(t).join(".git").exists() {
            return Err("A folder must hold flake.nix and be a git repository");
        }
        return Ok(format!("git+file://{t}"));
    }
    if ["github:", "gitlab:", "sourcehut:", "git+https://", "git+ssh://", "git+file://", "https://"].iter().any(|s| t.starts_with(s)) {
        return Ok(t.to_string());
    }
    Err("Only github:, gitlab:, sourcehut:, git+https:, https: and git folders")
}

fn nix() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]);
    // never what the flake asks for itself, and never a build while only looking
    c.args(["--option", "accept-flake-config", "false", "--option", "allow-import-from-derivation", "false"]);
    c.stdin(Stdio::null());
    c
}

/// Another profile than the user's own, for tests.
fn profile_args(c: &mut Command) {
    if let Some(p) = std::env::var_os("MEMRIUM_FLAKE_PROFILE") {
        c.arg("--profile").arg(p);
    }
}

/// The line of nix's complaint that says most.
fn complaint(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let errors: Vec<&str> = text.lines().map(str::trim).filter_map(|l| l.strip_prefix("error:")).map(str::trim).filter(|l| !l.is_empty()).collect();
    errors.last().map(|s| s.to_string()).or_else(|| text.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_string)).unwrap_or_else(|| "nix failed".into())
}

fn run(mut c: Command) -> Result<Vec<u8>, String> {
    let out = c.output().map_err(|e| format!("nix: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(complaint(&out.stderr))
    }
}

pub fn parse_metadata(address: &str, json: &[u8]) -> Result<Flake, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let locked = v["url"].as_str().ok_or("nix gave no pinned address")?;
    Ok(Flake {
        address: address.to_string(),
        locked: locked.to_string(),
        revision: v["revision"].as_str().or(v["locked"]["rev"].as_str()).unwrap_or_default().chars().take(12).collect(),
        modified: v["lastModified"].as_u64().unwrap_or(0),
        description: v["description"].as_str().unwrap_or_default().to_string(),
        packages: BTreeMap::new(),
    })
}

/// Pins the flake and lists the names of its packages. Fetches it; builds and runs nothing of it.
pub fn inspect(address: &str) -> Result<Flake, String> {
    let mut c = nix();
    c.args(["flake", "metadata", "--json", "--no-write-lock-file", "--", address]);
    let mut flake = parse_metadata(address, &run(c)?)?;
    let mut c = nix();
    // (the leading dot: this very attribute, not one searched for)
    c.args(["eval", "--json", "--no-write-lock-file", "--apply", "p: builtins.mapAttrs (_: builtins.attrNames) p"]).arg(format!("{}#.packages", flake.locked));
    match run(c) {
        Ok(out) => flake.packages = serde_json::from_slice(&out).map_err(|e| e.to_string())?,
        Err(e) if e.contains("does not provide attribute") => {}
        Err(e) => return Err(e),
    }
    Ok(flake)
}

pub fn installable(flake: &Flake, system: &str, name: &str) -> String {
    format!("{}#packages.{system}.\"{}\"", flake.locked, name.replace(['"', '\\'], ""))
}

pub fn read_elements() -> Vec<Element> {
    let mut c = nix();
    c.args(["profile", "list", "--json"]);
    profile_args(&mut c);
    run(c).map(|o| parse_elements(&String::from_utf8_lossy(&o))).unwrap_or_default()
}

pub fn install(target: &str) -> Result<(), String> {
    let mut c = nix();
    c.args(["profile", "install", "--no-write-lock-file"]);
    profile_args(&mut c);
    c.arg(target);
    run(c).map(drop)
}

pub fn remove(name: &str) -> Result<(), String> {
    let mut c = nix();
    c.args(["profile", "remove"]);
    profile_args(&mut c);
    c.args(["--", name]);
    run(c).map(drop)
}

/// A flake somebody published: a GitHub repository its owner tagged `nix-flake`. The tag is all it takes to be here.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// `owner/repository`
    pub name: String,
    pub description: String,
    pub stars: u64,
    /// the day of the last push, `2026-12-04`
    pub updated: String,
    pub license: String,
    pub archived: bool,
}

impl Found {
    pub fn address(&self) -> String {
        format!("github:{}", self.name)
    }
}

pub fn search_url(words: &str) -> String {
    let mut q = String::new();
    for b in format!("topic:nix-flake {}", words.trim()).trim_end().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => q.push(b as char),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    format!("https://api.github.com/search/repositories?q={q}&sort=stars&order=desc&per_page=60")
}

pub fn parse_found(json: &[u8]) -> Result<Vec<Found>, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "GitHub gave no answer".to_string())?;
    let Some(items) = v["items"].as_array() else { return Err(v["message"].as_str().unwrap_or("GitHub gave no list").to_string()) };
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    Ok(items
        .iter()
        .filter_map(|r| {
            let name = r["full_name"].as_str()?.to_string();
            Some(Found {
                name,
                description: text(&r["description"]),
                stars: r["stargazers_count"].as_u64().unwrap_or(0),
                updated: text(&r["pushed_at"]).chars().take(10).collect(),
                license: text(&r["license"]["spdx_id"]).replace("NOASSERTION", ""),
                archived: r["archived"].as_bool().unwrap_or(false),
            })
        })
        .collect())
}

/// Asks GitHub (nothing but the words typed goes there). Without an account it allows ten searches a minute.
pub fn search(words: &str) -> Result<Vec<Found>, String> {
    let out = Command::new("curl").args(["-sSL", "--max-time", "20", "-A", "memrium-packages", &search_url(words)]).stdin(Stdio::null()).output().map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(complaint(&out.stderr));
    }
    parse_found(&out.stdout)
}

/// What the threads send back.
#[derive(Debug)]
pub enum Done {
    Inspected(Result<Flake, String>),
    /// the words searched for and what GitHub has
    Found(String, Result<Vec<Found>, String>),
    /// the profile as it is now, and what was done or went wrong
    Profile(Vec<Element>, Option<Result<&'static str, String>>),
}

pub enum Job {
    Inspect(String),
    Search(String),
    Look,
    Install(String),
    Remove(String),
}

pub fn start(job: Job, tx: Sender<Out>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let done = match job {
            Job::Inspect(a) => Done::Inspected(inspect(&a)),
            Job::Search(w) => {
                let found = search(&w);
                Done::Found(w, found)
            }
            Job::Look => Done::Profile(read_elements(), None),
            Job::Install(t) => {
                let r = install(&t).map(|()| "Installed in your profile");
                Done::Profile(read_elements(), Some(r))
            }
            Job::Remove(n) => {
                let r = remove(&n).map(|()| "Removed from your profile");
                Done::Profile(read_elements(), Some(r))
            }
        };
        let _ = tx.send(Out::Flake(done));
        if let Some(w) = waker {
            w.wake();
        }
    });
}

/// The page's state.
#[derive(Default)]
pub struct Flakes {
    pub store: Store,
    pub elements: Vec<Element>,
    pub typed: String,
    /// what is being done, in words; one thing at a time
    pub busy: Option<String>,
    pub error: Option<String>,
    /// the installable that was asked for once and waits for the second click
    pub confirm: Option<String>,
    pub scroll: f32,
    /// the height of the list as last drawn
    pub height: f32,
    pub found: Vec<Found>,
    /// the words last asked of GitHub, and whether the answer is still on its way
    pub asked: Option<String>,
    pub searching: bool,
    /// what the card is about
    pub selected: Option<Pick>,
    pub card_scroll: f32,
    pub card_height: f32,
}

/// A row of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// an address: of a flake added, found, or typed
    Flake(String),
    /// an element of the profile from elsewhere, by its name
    Other(String),
}

impl Flakes {
    /// The profile's element that is this package of this flake, of whatever revision.
    pub fn installed(&self, flake: &Flake, system: &str, name: &str) -> Option<&Element> {
        let (id, attr) = (identity(&flake.locked), format!("packages.{system}.{name}"));
        self.elements.iter().find(|e| e.attr.replace('"', "") == attr && identity(&e.address) == id)
    }

    /// Packages in the profile that belong to no flake of the list: installed from a terminal, mostly.
    pub fn others(&self, system: &str) -> Vec<&Element> {
        self.elements.iter().filter(|e| !self.store.flakes.iter().any(|f| f.packages.get(system).into_iter().flatten().any(|n| self.installed(f, system, n).is_some_and(|i| i.name == e.name)))).collect()
    }

    pub fn finished(&mut self, done: Done) -> Option<&'static str> {
        if let Done::Found(words, result) = done {
            // (an answer to words since replaced is dropped)
            if self.asked.as_deref() == Some(words.as_str()) {
                self.searching = false;
                match result {
                    Ok(found) => {
                        self.found = found;
                        self.scroll = 0.0;
                        self.error = None;
                    }
                    Err(e) => {
                        self.asked = None;
                        self.error = Some(e);
                    }
                }
            }
            return None;
        }
        self.busy = None;
        match done {
            Done::Found(..) => None,
            Done::Inspected(Ok(f)) => {
                self.selected = Some(Pick::Flake(f.address.clone()));
                self.store.put(f);
                self.error = self.store.save().err().map(|e| e.to_string());
                None
            }
            Done::Inspected(Err(e)) => {
                self.error = Some(e);
                None
            }
            Done::Profile(elements, result) => {
                self.elements = elements;
                match result {
                    Some(Ok(said)) => Some(said),
                    Some(Err(e)) => {
                        self.error = Some(e);
                        None
                    }
                    None => None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked() {
        assert_eq!(address(" https://github.com/Owner/Repo.git ").unwrap(), "github:Owner/Repo");
        assert_eq!(address("github:a/b").unwrap(), "github:a/b");
        for bad in ["", "-h", "github:a/b#x", "a b", "nixpkgs", "/definitely/not/there", "path:/home"] {
            assert!(address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn github_is_asked_and_read() {
        assert!(search_url(" nh & co ").contains("q=topic%3Anix-flake%20nh%20%26%20co&"));
        let found = parse_found(br#"{"items":[{"full_name":"a/b","stargazers_count":3,"pushed_at":"2026-12-04T09:00:00Z","license":{"spdx_id":"NOASSERTION"},"description":null}]}"#).unwrap();
        assert_eq!((found[0].address().as_str(), found[0].updated.as_str(), found[0].license.as_str()), ("github:a/b", "2026-12-04", ""));
        assert_eq!(parse_found(br#"{"message":"rate limit"}"#), Err("rate limit".to_string()));
    }

    #[test]
    fn pins_of_one_flake_are_one() {
        assert_eq!(identity("github:A/B/0123?narHash=x"), identity("github:a/b"));
        assert_ne!(identity("github:a/b"), identity("github:a/c"));
        assert_eq!(identity("git+file:///x/y?rev=1"), "/x/y");
    }

    #[test]
    fn the_profile_and_the_metadata_are_read() {
        let json = r#"{"elements":{"hello":{"attrPath":"packages.x86_64-linux.hello","originalUrl":"github:a/b/1111"},"fzf":{"attrPath":"legacyPackages.x86_64-linux.fzf","originalUrl":"flake:nixpkgs"}}}"#;
        let e = parse_elements(json);
        assert_eq!(e.len(), 1);
        let f = parse_metadata("github:a/b", br#"{"url":"github:a/b/2222?narHash=h","revision":"22223333444455556666","lastModified":5,"description":"d"}"#).unwrap();
        assert_eq!((f.revision.as_str(), f.modified), ("222233334444", 5));
        let mut s = Flakes { elements: e, ..Default::default() };
        let mut f = f;
        f.packages.insert("x86_64-linux".into(), vec!["hello".into()]);
        assert!(s.installed(&f, "x86_64-linux", "hello").is_some(), "an older revision counts");
        assert_eq!(s.others("x86_64-linux").len(), 1);
        s.store.put(f.clone());
        s.store.put(f);
        assert_eq!(s.store.flakes.len(), 1);
        assert!(s.others("x86_64-linux").is_empty());
    }

    /// Adds, installs and removes a flake made here, in a throwaway profile:
    /// `MEMRIUM_FLAKE_PROFILE=<file> MEMRIUM_TEST_FLAKE=<git folder> cargo test … -- --ignored live_flake`
    #[test]
    #[ignore]
    fn live_flake() {
        assert!(std::env::var_os("MEMRIUM_FLAKE_PROFILE").is_some(), "not on the user's profile");
        let folder = std::env::var("MEMRIUM_TEST_FLAKE").unwrap();
        let f = inspect(&address(&folder).unwrap()).unwrap();
        println!("{f:?}");
        let (system, names) = f.packages.iter().next().map(|(s, n)| (s.clone(), n.clone())).unwrap();
        install(&installable(&f, &system, &names[0])).unwrap();
        let mut s = Flakes { elements: read_elements(), ..Default::default() };
        println!("{:?}", s.elements);
        let name = s.installed(&f, &system, &names[0]).expect("seen as installed").name.clone();
        remove(&name).unwrap();
        s.elements = read_elements();
        assert!(s.installed(&f, &system, &names[0]).is_none());
        if let Ok(other) = std::env::var("MEMRIUM_TEST_REMOTE") {
            println!("{:?}", inspect(&address(&other).unwrap()).map(|f| (f.revision, f.packages)));
        }
    }
}
