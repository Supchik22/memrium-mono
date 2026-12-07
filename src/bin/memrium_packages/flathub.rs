//! Flathub, next to nixpkgs: its catalogue as flatpak keeps it on the disk (`appstream.xml` of the `flathub` remote:
//! names, summaries, descriptions, icons and screenshot addresses of every app, no network needed), which flatpaks are
//! installed, the screenshots (fetched once from Flathub's server and kept), and installing, starting and removing an
//! app with `flatpak`. A nixpkgs package is matched to its Flathub app by name, so its card can show screenshots too.

use crate::source::Msg;
use crate::trial::Trial;
use chebrium::app::Waker;
use chebrium::picture::Pic;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const CACHE_VERSION: u32 = 1;
/// how Flathub's server is told who asks for the screenshots
const AGENT: &str = "MemriumPackages/0.1 (+https://github.com/Supchik22)";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct FlatApp {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// the description's paragraphs and list items
    pub desc: Vec<String>,
    pub license: String,
    pub homepage: String,
    pub developer: String,
    pub version: String,
    pub categories: Vec<String>,
    /// the 128 px icon flatpak keeps (a file)
    pub icon: Option<String>,
    /// screenshots: (an address of a picture about 750 px wide, its caption)
    pub shots: Vec<(String, String)>,
    /// a program for the terminal (no window)
    pub console: bool,
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    /// which catalogue it was read from, and when that was written
    source: String,
    stamp: u64,
    apps: Vec<FlatApp>,
}

/// The catalogues of the `flathub` remote: the user's first, then the system's (the newer one is read).
fn appstream_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    [format!("{home}/.local/share/flatpak/appstream/flathub/x86_64/active"), "/var/lib/flatpak/appstream/flathub/x86_64/active".to_string()].into_iter().map(PathBuf::from).filter(|d| d.join("appstream.xml").is_file() || d.join("appstream.xml.gz").is_file()).collect()
}

fn stamp(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn cache_path() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    base.join("memrium/flathub.json")
}

/// The text of an element without a language (the English one), trimmed and with its lines joined.
fn plain(n: roxmltree::Node) -> String {
    let t: String = n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn untranslated(n: &roxmltree::Node) -> bool {
    !n.attributes().any(|a| a.name() == "lang")
}

/// Read a Flathub catalogue (the text of `appstream.xml`); `dir` is where its icons are.
pub fn parse(xml: &str, dir: &Path) -> Vec<FlatApp> {
    let opts = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let Ok(doc) = roxmltree::Document::parse_with_options(xml, opts) else { return Vec::new() };
    let mut out = Vec::new();
    for c in doc.root_element().children().filter(|c| c.has_tag_name("component")) {
        let kind = c.attribute("type").unwrap_or("");
        if kind != "desktop-application" && kind != "desktop" && kind != "console-application" {
            continue;
        }
        let mut a = FlatApp { console: kind == "console-application", ..Default::default() };
        for e in c.children().filter(|e| e.is_element()) {
            match e.tag_name().name() {
                "id" => a.id = plain(e),
                "name" if untranslated(&e) && a.name.is_empty() => a.name = plain(e),
                "summary" if untranslated(&e) && a.summary.is_empty() => a.summary = plain(e),
                "project_license" => a.license = plain(e),
                "developer_name" if untranslated(&e) => a.developer = plain(e),
                "developer" => {
                    if let Some(n) = e.children().find(|x| x.has_tag_name("name") && untranslated(x)) {
                        a.developer = plain(n);
                    }
                }
                "url" if e.attribute("type") == Some("homepage") => a.homepage = plain(e),
                "description" if untranslated(&e) && a.desc.is_empty() => {
                    for p in e.descendants().filter(|p| (p.has_tag_name("p") || p.has_tag_name("li")) && untranslated(p)) {
                        let t = plain(p);
                        if !t.is_empty() {
                            a.desc.push(if p.has_tag_name("li") { format!("• {t}") } else { t });
                        }
                    }
                }
                "categories" => a.categories = e.children().filter(|x| x.has_tag_name("category")).map(plain).collect(),
                "releases" => {
                    if let Some(r) = e.children().find(|x| x.has_tag_name("release")) {
                        a.version = r.attribute("version").unwrap_or("").to_string();
                    }
                }
                "icon" if e.attribute("type") == Some("cached") && e.attribute("height") == Some("128") && e.attribute("scale").is_none() => {
                    let f = dir.join("icons/128x128").join(plain(e));
                    if f.is_file() {
                        a.icon = Some(f.to_string_lossy().to_string());
                    }
                }
                "screenshots" => {
                    for s in e.children().filter(|x| x.has_tag_name("screenshot")) {
                        let caption = s.children().find(|x| x.has_tag_name("caption") && untranslated(x)).map(plain).unwrap_or_default();
                        // the thumbnail nearest 750 px wide (the card's picture at 2x), else the source
                        let imgs: Vec<(u32, String)> = s.children().filter(|x| x.has_tag_name("image")).map(|i| (i.attribute("width").and_then(|w| w.parse().ok()).unwrap_or(0), plain(i))).collect();
                        if let Some((_, url)) = imgs.iter().min_by_key(|(w, _)| (*w as i64 - 760).abs()) {
                            if url.starts_with("https://") {
                                a.shots.push((url.clone(), caption));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !a.id.is_empty() && !a.name.is_empty() {
            out.push(a);
        }
    }
    out.sort_by(|x, y| x.name.to_lowercase().cmp(&y.name.to_lowercase()));
    out
}

/// The catalogue: from the cache when the remote's file is the same, else read anew (about a second) and kept.
pub fn load() -> Vec<FlatApp> {
    let Some(dir) = appstream_dirs().into_iter().max_by_key(|d| stamp(&d.join("appstream.xml.gz")).max(stamp(&d.join("appstream.xml")))) else { return Vec::new() };
    let xml_file = dir.join("appstream.xml");
    let st = stamp(&xml_file).max(stamp(&dir.join("appstream.xml.gz")));
    let source = std::fs::canonicalize(&dir).unwrap_or(dir.clone()).to_string_lossy().to_string();
    if let Some(c) = std::fs::read(cache_path()).ok().and_then(|b| serde_json::from_slice::<CacheFile>(&b).ok()) {
        if c.version == CACHE_VERSION && c.source == source && c.stamp == st {
            return c.apps;
        }
    }
    let text = match std::fs::read_to_string(&xml_file) {
        Ok(t) => t,
        Err(_) => {
            let Ok(f) = std::fs::File::open(dir.join("appstream.xml.gz")) else { return Vec::new() };
            let mut s = String::new();
            let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(f), &mut s);
            s
        }
    };
    let apps = parse(&text, &dir);
    drop(text);
    let c = CacheFile { version: CACHE_VERSION, source, stamp: st, apps };
    if let Some(d) = cache_path().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(b) = serde_json::to_vec(&c) {
        let _ = std::fs::write(cache_path(), b);
    }
    c.apps
}

/// The flatpak apps installed (user and system), by id.
pub fn installed() -> HashSet<String> {
    let out = Command::new("flatpak").args(["list", "--app", "--columns=application"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default()
}

/// Read the catalogue and what is installed on a thread.
pub fn start(tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let apps = load();
        let inst = installed();
        let _ = tx.send(Msg::Flathub(apps, inst));
        if let Some(w) = waker {
            w.wake();
        }
    });
}

/// A name for matching: lower case letters and digits only ("OBS Studio" and "obs-studio" are both `obsstudio`).
pub fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Finds the Flathub app of a nixpkgs package by its name: the app's name, the last part of its id, or both parts of
/// a two-part ending (`org.telegram.desktop` -> `telegramdesktop`).
#[derive(Default)]
pub struct Matcher(HashMap<String, usize>);

impl Matcher {
    pub fn new(apps: &[FlatApp]) -> Matcher {
        let mut m = HashMap::new();
        for (i, a) in apps.iter().enumerate() {
            let parts: Vec<&str> = a.id.split('.').collect();
            let mut keys = vec![norm(&a.name), norm(parts.last().unwrap_or(&""))];
            if parts.len() >= 2 {
                keys.push(norm(&parts[parts.len() - 2..].join("")));
            }
            for k in keys {
                // too short a key matches anything
                if k.len() >= 3 {
                    m.entry(k).or_insert(i);
                }
            }
        }
        Matcher(m)
    }

    pub fn find(&self, name: &str, pname: &str) -> Option<usize> {
        let mut tries = vec![norm(name), norm(pname)];
        for end in ["-bin", "-desktop", "-unwrapped", "-wayland", "-full"] {
            if let Some(s) = name.strip_suffix(end) {
                tries.push(norm(s));
            }
        }
        tries.into_iter().filter(|t| t.len() >= 3).find_map(|t| self.0.get(&t).copied())
    }
}

// ------------------------------------------------------------------------------------------------- screenshots

/// The screenshots, fetched on a thread (one at a time, only those asked for) and kept on the disk.
#[derive(Default)]
pub struct Shots {
    pics: Arc<Mutex<HashMap<String, Option<Arc<Pic>>>>>,
    asked: HashSet<String>,
    waker: Option<Waker>,
    queue: Arc<(Mutex<Vec<String>>, std::sync::Condvar)>,
    started: bool,
}

fn shot_file(url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    cache_path().with_file_name("flathub-shots").join(format!("{:016x}.img", h.finish()))
}

fn fetch(url: &str) -> Option<Arc<Pic>> {
    let file = shot_file(url);
    if !file.is_file() {
        let _ = std::fs::create_dir_all(file.parent()?);
        let tmp = file.with_extension("part");
        let ok = Command::new("curl").args(["-sSfL", "--max-time", "25", "-A", AGENT, "-o"]).arg(&tmp).arg(url).stdin(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok {
            let _ = std::fs::remove_file(&tmp);
            return None;
        }
        std::fs::rename(&tmp, &file).ok()?;
    }
    // (the file has no ending: what it is is read from its first bytes)
    let img = image::ImageReader::open(&file).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let img = if img.width() > 900 { img.thumbnail(900, 900) } else { img };
    let rgba = img.to_rgba8();
    Some(Arc::new(Pic::from_rgba(rgba.width(), rgba.height(), rgba.as_raw())))
}

impl Shots {
    pub fn start(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// The screenshot at `url` once it is there (None while it comes, or when it cannot be had).
    pub fn get(&mut self, url: &str) -> Option<Arc<Pic>> {
        if let Some(p) = self.pics.lock().ok()?.get(url) {
            return p.clone();
        }
        if self.asked.insert(url.to_string()) {
            self.ensure_worker();
            let (q, cv) = &*self.queue;
            if let Ok(mut q) = q.lock() {
                q.push(url.to_string());
            }
            cv.notify_one();
        }
        None
    }

    /// Whether the screenshot at `url` is still on its way.
    pub fn waiting(&self, url: &str) -> bool {
        self.asked.contains(url) && !self.pics.lock().is_ok_and(|p| p.contains_key(url))
    }

    fn ensure_worker(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let (pics, queue, waker) = (self.pics.clone(), self.queue.clone(), self.waker.clone());
        std::thread::spawn(move || loop {
            let url = {
                let (q, cv) = &*queue;
                let mut q = q.lock().unwrap();
                while q.is_empty() {
                    q = cv.wait(q).unwrap();
                }
                // the newest wish first: the card shown now
                q.pop().unwrap()
            };
            let pic = fetch(&url);
            if let Ok(mut p) = pics.lock() {
                p.insert(url, pic);
            }
            if let Some(w) = &waker {
                w.wake();
            }
        });
    }
}

// ------------------------------------------------------------------------------------------------- doing things

/// What can be done with a Flathub app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Install,
    Remove,
    Run,
}

/// Install, remove or start a Flathub app on a thread; how it goes is sent as `Msg::Trial` under `key`, and the
/// installed apps are read again after a change.
pub fn act(id: String, key: String, what: Act, tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let send = |t: Trial| {
            let _ = tx.send(Msg::Trial(key.clone(), t));
            if let Some(w) = &waker {
                w.wake();
            }
        };
        if what == Act::Run {
            let r = Command::new("flatpak").args(["run", &id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            return send(match r {
                Ok(_) => Trial::Started(chebrium::i18n::trf("{} started", &[id.clone()])),
                Err(e) => Trial::Failed(e.to_string()),
            });
        }
        let since = Instant::now();
        send(Trial::Fetching { since, line: String::new() });
        let args: Vec<&str> = match what {
            // into the user's own installation: no password asked
            Act::Install => vec!["install", "--user", "-y", "--noninteractive", "flathub", &id],
            _ => vec!["uninstall", "-y", "--noninteractive", &id],
        };
        let child = Command::new("flatpak").args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return send(Trial::Failed(format!("flatpak: {e}"))),
        };
        let mut last_err = String::new();
        if let Some(out) = child.stdout.take() {
            // progress lines end with \r; any line is shown as it comes
            let mut r = BufReader::new(out);
            let mut buf = Vec::new();
            while r.read_until(b'\r', &mut buf).map(|n| n > 0).unwrap_or(false) {
                for l in String::from_utf8_lossy(&buf).split('\n') {
                    let l = l.trim();
                    if !l.is_empty() {
                        send(Trial::Fetching { since, line: l.chars().take(80).collect() });
                    }
                }
                buf.clear();
            }
        }
        if let Some(err) = child.stderr.take() {
            for l in BufReader::new(err).lines().map_while(Result::ok) {
                if !l.trim().is_empty() {
                    last_err = l.trim().to_string();
                }
            }
        }
        let ok = child.wait().is_ok_and(|s| s.success());
        let _ = tx.send(Msg::FlatInstalled(installed()));
        send(if ok {
            Trial::Started(match what {
                Act::Install => chebrium::i18n::trf("{} is installed", &[id.clone()]),
                _ => chebrium::i18n::trf("{} is removed", &[id.clone()]),
            })
        } else {
            Trial::Failed(if last_err.is_empty() { "flatpak failed".into() } else { last_err.trim_start_matches("error:").trim().to_string() })
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<components version="0.8" origin="flathub">
  <component type="desktop-application">
    <id>com.obsproject.Studio</id>
    <name>OBS Studio</name>
    <name xml:lang="uk">OBS Студія</name>
    <summary>Live stream and record videos</summary>
    <project_license>GPL-2.0-or-later</project_license>
    <description><p>Free and open source software &amp; more.</p><ul><li>Fast</li></ul></description>
    <description xml:lang="uk"><p>Вільне</p></description>
    <url type="homepage">https://obsproject.com</url>
    <categories><category>AudioVideo</category></categories>
    <releases><release version="32.0.2" timestamp="1"/></releases>
    <screenshots><screenshot type="default"><caption>Main window</caption>
      <image type="source" width="1000" height="700">https://dl.flathub.org/a_orig.png</image>
      <image type="thumbnail" width="752" height="526">https://dl.flathub.org/a_752.png</image>
      <image type="thumbnail" width="224" height="156">https://dl.flathub.org/a_224.png</image>
    </screenshot></screenshots>
  </component>
  <component type="runtime"><id>org.freedesktop.Platform</id><name>Platform</name></component>
  <component type="desktop-application"><id>org.telegram.desktop</id><name>Telegram Desktop</name><summary>Messages</summary></component>
</components>"#;

    #[test]
    fn the_catalogue_is_read_and_packages_find_their_apps() {
        let apps = parse(XML, Path::new("/nowhere"));
        assert_eq!(apps.len(), 2, "the runtime is left out");
        let obs = &apps[0];
        assert_eq!((obs.name.as_str(), obs.version.as_str(), obs.license.as_str()), ("OBS Studio", "32.0.2", "GPL-2.0-or-later"));
        assert_eq!(obs.desc, vec!["Free and open source software & more.".to_string(), "• Fast".to_string()]);
        assert_eq!(obs.shots, vec![("https://dl.flathub.org/a_752.png".to_string(), "Main window".to_string())]);
        let m = Matcher::new(&apps);
        assert_eq!(m.find("obs-studio", "obs-studio"), Some(0));
        assert_eq!(m.find("telegram-desktop", "telegram-desktop"), Some(1));
        assert_eq!(m.find("htop", "htop"), None);
    }
}
