//! Where the packages come from, on threads of their own so the window never waits:
//!
//! - the cache (`~/.cache/memrium/packages.json`) is shown first;
//! - `nix search nixpkgs ^ --json` makes the list anew when the system's nixpkgs is another than the cached one's (or
//!   on a refresh). `nixpkgs` is the system's registry entry, the pin of `/etc/nixos/flake.lock`. Measured on this
//!   machine: about 63 s and 6.4 GB of memory (in nix) the first time, 4 s once nix's evaluation cache has it;
//!   `nix-env -qaP --json --meta` took 85 s, 8.6 GB and wrote 364 MB, so it is not used;
//! - what is installed is read from the references of the system's and the profiles' environments;
//! - the details of one package (homepage, licence, main program, source file) are asked from `nix eval` when it is
//!   selected (about 1 s), the newest wish only.

use crate::catalog::{self, Installed, Pkg};
use chebrium::app::Waker;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// A cached list this old is made again even when nixpkgs is the same.
const MAX_AGE: u64 = 7 * 24 * 3600;

pub enum Msg {
    /// a list of packages: from the cache (`fresh` false) or just made by nix
    Catalog { pkgs: Vec<Pkg>, time: u64, system: String, fresh: bool },
    Installed(Installed),
    /// the nixpkgs attributes in the user's profile
    Profile(std::collections::HashSet<String>),
    /// nix is reading this attribute (the first time, which is slow)
    Progress(String),
    /// the list could not be made
    Failed(String),
    /// the cached list is the current one: nothing to do
    UpToDate,
    Meta(String, Result<Meta, String>),
    /// the attributes of the programs with a window
    Gui(std::collections::HashSet<Box<str>>),
    /// how trying a package goes (or installing a Flathub app)
    Trial(String, crate::trial::Trial),
    /// Flathub's catalogue and the flatpaks installed
    Flathub(Vec<crate::flathub::FlatApp>, std::collections::HashSet<String>),
    FlatInstalled(std::collections::HashSet<String>),
    /// how big a package is to fetch (for a font's preview), and a preview made: its key and the font's name
    FontSize(String, Option<u64>),
    FontReady(String, Result<String, String>),
    /// something done about third-party flakes
    Flake(crate::flakes::Done),
    /// the README of a GitHub repository (`owner/repo`), None when it has none
    Readme(String, Option<String>),
}

/// The details of a package that `nix search` does not give.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Meta {
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub license: Vec<String>,
    #[serde(default = "yes")]
    pub free: bool,
    #[serde(default, rename = "mainProgram")]
    pub main_program: Option<String>,
    #[serde(default)]
    pub long: Option<String>,
    #[serde(default)]
    pub broken: bool,
    #[serde(default)]
    pub position: Option<String>,
}

fn yes() -> bool {
    true
}

impl Meta {
    /// The package's file inside nixpkgs (`pkgs/by-name/fi/firefox/package.nix`), without the store path and the line.
    pub fn source_file(&self) -> Option<String> {
        let p = self.position.as_deref()?;
        let p = p.rsplit_once(':').map_or(p, |(f, line)| if line.chars().all(|c| c.is_ascii_digit()) { f } else { p });
        let rel = p.strip_prefix("/nix/store/").and_then(|r| r.split_once('/')).map_or(p, |(_, r)| r);
        Some(rel.to_string())
    }
}

/// The nixpkgs the system's registry points at (`/etc/nix/registry.json`): the store path that names this version.
pub fn current_source() -> String {
    let from_registry = std::fs::read_to_string("/etc/nix/registry.json").ok().and_then(|t| {
        let v: serde_json::Value = serde_json::from_str(&t).ok()?;
        v["flakes"].as_array()?.iter().find(|f| f["from"]["id"] == "nixpkgs").map(|f| {
            let to = &f["to"];
            to["path"].as_str().map(str::to_string).or_else(|| to["rev"].as_str().map(str::to_string)).unwrap_or_else(|| to.to_string())
        })
    });
    from_registry.unwrap_or_default()
}

fn nix() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]);
    c
}

/// Run `nix search` and read its answer as it comes; `progress` hears which attribute nix is at.
pub fn search_nixpkgs(progress: &dyn Fn(String)) -> Result<(Vec<Pkg>, String), String> {
    let mut child = nix()
        .args(["search", "nixpkgs", "^", "--json", "-v", "--log-format", "internal-json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start nix: {e}"))?;
    let stderr = child.stderr.take().expect("piped");
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let errs = errors.clone();
    // the log: "evaluating 'legacyPackages.x86_64-linux.firefox'" says where nix is
    let progress_line = |line: &str| -> Option<String> {
        let at = line.find("\"text\":\"evaluating '")? + 20;
        let rest = &line[at..];
        let attr = &rest[..rest.find('\'')?];
        let mut parts = attr.splitn(3, '.');
        let (_, _, a) = (parts.next(), parts.next(), parts.next()?);
        Some(a.to_string())
    };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let log = std::thread::spawn(move || {
        let mut last = Instant::now() - Duration::from_secs(1);
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(a) = progress_line(&line) {
                if last.elapsed() > Duration::from_millis(120) {
                    last = Instant::now();
                    let _ = tx.send(a);
                }
            } else if line.contains("\"level\":0") {
                // errors: kept for the message if it fails
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim_start_matches("@nix ")) {
                    if let Some(m) = v["raw_msg"].as_str().or(v["msg"].as_str()) {
                        errs.lock().unwrap().push(m.to_string());
                    }
                }
            }
        }
    });
    let stdout = child.stdout.take().expect("piped");
    // progress goes out from here while the answer is read on another thread
    let reader = std::thread::spawn(move || catalog::parse_search(stdout));
    while !reader.is_finished() {
        while let Ok(a) = rx.try_recv() {
            progress(a);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let parsed = reader.join().map_err(|_| "The reader stopped".to_string())?;
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = log.join();
    match parsed {
        Ok((pkgs, system)) if status.success() && !pkgs.is_empty() => Ok((pkgs, system)),
        other => {
            let e = errors.lock().unwrap().last().cloned();
            Err(e.or_else(|| other.err()).unwrap_or_else(|| format!("nix search failed ({status})")))
        }
    }
}

/// Load the list: the cache first, then nix when the cache is not the current nixpkgs (or `force`). Runs on a thread.
pub fn load(tx: Sender<Msg>, waker: Option<Waker>, force: bool, read_cache: bool) {
    let send = move |m: Msg| {
        let _ = tx.send(m);
        if let Some(w) = &waker {
            w.wake();
        }
    };
    let path = catalog::cache_path();
    let cached = if read_cache { catalog::read_cache(&path) } else { None };
    let cached_meta = cached.as_ref().map(|c| (c.source.clone(), c.time));
    if let Some(c) = cached {
        send(Msg::Catalog { pkgs: c.pkgs, time: c.time, system: c.system, fresh: false });
    }
    send(Msg::Installed(Installed::read()));
    send(Msg::Profile(crate::install::read_profile().into_iter().map(|(a, _)| a).collect()));
    let source = current_source();
    let now = catalog::now();
    if !force {
        if let Some((s, t)) = &cached_meta {
            if !source.is_empty() && *s == source && now.saturating_sub(*t) < MAX_AGE {
                return send(Msg::UpToDate);
            }
        }
    }
    let progress = |a: String| send(Msg::Progress(a));
    match search_nixpkgs(&progress) {
        Ok((pkgs, system)) => {
            if let Err(e) = catalog::write_cache(&path, &pkgs, &source, &system, now) {
                eprintln!("memrium_packages: could not write {}: {e}", path.display());
            }
            send(Msg::Catalog { pkgs, time: now, system, fresh: true });
        }
        Err(e) => send(Msg::Failed(e)),
    }
}

/// The installable for an attribute: `nixpkgs#legacyPackages.<system>.<attr>`, odd names quoted.
pub fn installable(system: &str, attr: &str) -> String {
    let parts: Vec<String> = attr
        .split('.')
        .map(|p| if p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '\'') && !p.is_empty() { p.to_string() } else { format!("\"{p}\"") })
        .collect();
    format!("nixpkgs#legacyPackages.{system}.{}", parts.join("."))
}

const META_EXPR: &str = r#"m: let
  l = m.license or [];
  ls = if builtins.isList l then l else [ l ];
  h = m.homepage or null;
in {
  homepage = if builtins.isList h then (if h == [] then null else builtins.head h) else h;
  license = map (x: if builtins.isAttrs x then (x.spdxId or x.shortName or x.fullName or "") else toString x) ls;
  free = builtins.all (x: !(builtins.isAttrs x) || (x.free or true)) ls;
  mainProgram = m.mainProgram or null;
  long = m.longDescription or null;
  broken = m.broken or false;
  position = m.position or null;
}"#;

/// The details of one package, from nix (about a second).
pub fn meta(system: &str, attr: &str) -> Result<Meta, String> {
    let out = nix()
        .args(["eval", "--json", &format!("{}.meta", installable(system, attr)), "--apply", META_EXPR])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| l.contains("error")).unwrap_or("nix eval failed").trim().to_string();
        return Err(line);
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

/// One thread that asks nix for details: only the newest wish counts (arrowing down a list asks for many), and it
/// waits a moment before it starts so a selection passing by costs nothing.
#[derive(Clone)]
pub struct MetaAsker {
    wish: Arc<(Mutex<Option<(String, String)>>, Condvar)>,
}

impl MetaAsker {
    pub fn start(tx: Sender<Msg>, waker: Waker) -> MetaAsker {
        let me = MetaAsker { wish: Default::default() };
        let wish = me.wish.clone();
        std::thread::spawn(move || loop {
            {
                let (lock, cv) = &*wish;
                let mut w = lock.lock().unwrap();
                while w.is_none() {
                    w = cv.wait(w).unwrap();
                }
            }
            std::thread::sleep(Duration::from_millis(220));
            let Some((system, attr)) = wish.0.lock().unwrap().take() else { continue };
            let m = meta(&system, &attr);
            if tx.send(Msg::Meta(attr, m)).is_err() {
                break;
            }
            waker.wake();
        });
        me
    }

    pub fn ask(&self, system: &str, attr: &str) {
        let (lock, cv) = &*self.wish;
        *lock.lock().unwrap() = Some((system.to_string(), attr.to_string()));
        cv.notify_one();
    }
}
