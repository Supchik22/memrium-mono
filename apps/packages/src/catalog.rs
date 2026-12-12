//! The catalogue: every package of the system's nixpkgs as one compact list, its categories, which ones are installed,
//! the cache on disk and the ranked search.
//!
//! The list comes from `nix search nixpkgs ^ --json` (see `source`), whose output is one JSON object keyed by the
//! flake attribute (`legacyPackages.x86_64-linux.python313Packages.requests`) with `pname`, `version` and
//! `description`. It is read as a stream straight into [`Pkg`]s, so the text is never held twice. Package sets that only
//! repeat another one (`python312Packages` next to `python313Packages`, `perl538Packages` next to `perlPackages`, the
//! kernels' module sets, the test sets) are left out.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// What a package is for, guessed from its name and description (only for programs, not for the language sets).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Cat {
    Other,
    Internet,
    Graphics,
    Multimedia,
    Games,
    Development,
    Office,
    Science,
    System,
    Fonts,
}

impl Cat {
    /// The category stored under its number (the cache).
    pub fn from_u8(n: u8) -> Cat {
        [Cat::Other, Cat::Internet, Cat::Graphics, Cat::Multimedia, Cat::Games, Cat::Development, Cat::Office, Cat::Science, Cat::System, Cat::Fonts].get(n as usize).copied().unwrap_or(Cat::Other)
    }

    pub const ALL: [Cat; 9] = [Cat::Internet, Cat::Graphics, Cat::Multimedia, Cat::Games, Cat::Development, Cat::Office, Cat::Science, Cat::System, Cat::Fonts];

    pub fn label(self) -> &'static str {
        match self {
            Cat::Other => "Other",
            Cat::Internet => "Internet",
            Cat::Graphics => "Graphics",
            Cat::Multimedia => "Multimedia",
            Cat::Games => "Games",
            Cat::Development => "Development",
            Cat::Office => "Office",
            Cat::Science => "Science",
            Cat::System => "System",
            Cat::Fonts => "Fonts",
        }
    }

    /// The Lucide glyph of the category (also the icon of a package without one in the icon theme).
    pub fn glyph(self) -> &'static str {
        match self {
            Cat::Other => "package",
            Cat::Internet => "globe",
            Cat::Graphics => "palette",
            Cat::Multimedia => "film",
            Cat::Games => "rocket",
            Cat::Development => "code",
            Cat::Office => "file-text",
            Cat::Science => "orbit",
            Cat::System => "cpu",
            Cat::Fonts => "type",
        }
    }
}

/// Which package set a package lives in: the top level, or one of the big collections the sidebar lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Set {
    Top,
    Python,
    Haskell,
    Vim,
    Tex,
    Gnome,
    Kde,
    Other,
    /// an app of Flathub (installed with flatpak, not nix)
    Flathub,
}

impl Set {
    pub const LISTED: [Set; 7] = [Set::Python, Set::Haskell, Set::Vim, Set::Tex, Set::Gnome, Set::Kde, Set::Other];

    pub fn label(self) -> &'static str {
        match self {
            Set::Top => "Programs",
            Set::Python => "Python",
            Set::Haskell => "Haskell",
            Set::Vim => "Vim Plugins",
            Set::Tex => "TeX Live",
            Set::Gnome => "GNOME Extensions",
            Set::Kde => "KDE",
            Set::Other => "Other Sets",
            Set::Flathub => "Flathub",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Set::Top => "package",
            Set::Python => "braces",
            Set::Haskell => "code",
            Set::Vim => "terminal",
            Set::Tex => "notebook-pen",
            Set::Gnome => "layers",
            Set::Kde => "app-window",
            Set::Other => "boxes",
            Set::Flathub => "download",
        }
    }

    fn of(prefix: &str) -> Set {
        match prefix {
            "" => Set::Top,
            p if p.starts_with("python") => Set::Python,
            "haskellPackages" => Set::Haskell,
            "vimPlugins" => Set::Vim,
            "texlivePackages" => Set::Tex,
            "gnomeExtensions" => Set::Gnome,
            "kdePackages" | "libsForQt5" => Set::Kde,
            _ => Set::Other,
        }
    }
}

/// One package, as small as it can be: about 70 000 of them are kept.
pub struct Pkg {
    /// the attribute path under the package set (`firefox`, `python313Packages.requests`)
    pub attr: Box<str>,
    pub pname: Box<str>,
    pub version: Box<str>,
    pub desc: Box<str>,
    /// the lowercase attribute path, a separator and the lowercase description: what the search looks in
    hay: Box<str>,
    /// where the last part of the attribute (the name shown) starts
    name_at: u16,
    /// how long the lowercase attribute is at the start of `hay`
    attr_len: u16,
    pub cat: Cat,
    pub set: Set,
    pub installed: bool,
    /// a program with a window, as far as can be told without fetching it (the icon theme has its icon, or an installed
    /// launcher names it)
    pub gui: bool,
    /// the same program is on Flathub (one entry, two sources), and installed from there
    pub linked: bool,
    pub flat_installed: bool,
}

impl Pkg {
    pub fn new(attr: &str, pname: &str, version: &str, desc: &str) -> Pkg {
        Pkg::with_cat(attr, pname, version, desc, None)
    }

    /// A package whose category is known already (from the cache), or is guessed (`None`).
    pub fn with_cat(attr: &str, pname: &str, version: &str, desc: &str, cat: Option<Cat>) -> Pkg {
        let name_at = attr.rfind('.').map_or(0, |i| i + 1).min(u16::MAX as usize) as u16;
        let prefix = if name_at > 0 { &attr[..name_at as usize - 1] } else { "" };
        let set = Set::of(prefix.split('.').next().unwrap_or(""));
        let desc = desc.trim();
        let mut hay = String::with_capacity(attr.len() + desc.len() + 1);
        hay.push_str(&attr.to_lowercase());
        let attr_len = hay.len().min(u16::MAX as usize) as u16;
        hay.push('\u{1}');
        hay.push_str(&desc.to_lowercase());
        let cat = match cat {
            _ if !matches!(set, Set::Top | Set::Kde | Set::Other) => Cat::Other,
            // (a list kept by an older version called every program about fonts a font)
            Some(Cat::Fonts) if !crate::fonts::is_font_package(attr, &attr[name_at as usize..], desc) => guess_cat(&attr[name_at as usize..], desc),
            _ if crate::fonts::is_font_package(attr, &attr[name_at as usize..], desc) => Cat::Fonts,
            Some(c) => c,
            None => guess_cat(&attr[name_at as usize..], desc),
        };
        Pkg { attr: attr.into(), pname: pname.into(), version: version.into(), desc: desc.into(), hay: hay.into(), name_at, attr_len, cat, set, installed: false, gui: false, linked: false, flat_installed: false }
    }

    /// An app of Flathub: its name is the attribute (what is shown, searched and sorted), its id is searched too.
    pub fn flathub(name: &str, id: &str, version: &str, summary: &str, cat: Cat, gui: bool) -> Pkg {
        let mut hay = name.to_lowercase();
        let attr_len = hay.len().min(u16::MAX as usize) as u16;
        hay.push('\u{1}');
        hay.push_str(&summary.to_lowercase());
        hay.push(' ');
        hay.push_str(&id.to_lowercase());
        Pkg { attr: name.into(), pname: id.into(), version: version.into(), desc: summary.trim().into(), hay: hay.into(), name_at: 0, attr_len, cat, set: Set::Flathub, installed: false, gui, linked: false, flat_installed: false }
    }

    /// The name shown: the last part of the attribute path.
    pub fn name(&self) -> &str {
        &self.attr[self.name_at as usize..]
    }

    /// The package set it is in (`python313Packages`), empty at the top level.
    pub fn prefix(&self) -> &str {
        if self.name_at == 0 {
            ""
        } else {
            &self.attr[..self.name_at as usize - 1]
        }
    }

    fn lower_attr(&self) -> &str {
        &self.hay[..self.attr_len as usize]
    }

    fn lower_name(&self) -> &str {
        // (lowercasing keeps ASCII lengths; a name that is not ASCII falls back to the whole attribute)
        self.lower_attr().get(self.name_at as usize..).unwrap_or(self.lower_attr())
    }

    fn lower_desc(&self) -> &str {
        self.hay.get(self.attr_len as usize + 1..).unwrap_or("")
    }

    /// The glyph to draw when the icon theme has no picture for it.
    pub fn glyph(&self) -> &'static str {
        if self.set == Set::Top || self.cat != Cat::Other {
            self.cat.glyph()
        } else {
            self.set.glyph()
        }
    }
}

/// The words that tell a category, the narrow categories (fonts, games) before the broad ones (system, development).
/// A word counts at the start of a word of the text ("genom" in "genomics", not "game" in "endgame").
const WORDS: [(Cat, &[&str]); 9] = [
    // (packages of fonts are told by `fonts::is_font_package` first; a program that only talks about fonts is not one)
    (Cat::Fonts, &["typeface"]),
    (Cat::Games, &["game", "games", "emulator", "chess", "puzzle", "arcade", "roguelike", "minecraft", "steam", "multiplayer", "shooter", "platformer"]),
    (Cat::Science, &["math", "scientific", "chemistry", "chemical", "physics", "biology", "bioinformatic", "genom", "astronom", "statistic", "numerical", "molecular", "simulation", "sequencing"]),
    (Cat::Multimedia, &["audio", "video", "music", "sound", "media player", "mp3", "midi", "podcast", "radio", "synth", "movie", "webcam", "subtitle", "playlist", "dvd", "codec", "ffmpeg", "pulseaudio", "pipewire"]),
    (Cat::Graphics, &["image", "images", "photo", "graphics", "drawing", "paint", "3d", "svg", "vector", "pixel", "raster", "render", "wallpaper", "screenshot", "icon theme", "cad", "gimp"]),
    (Cat::Internet, &["browser", "web", "email", "e-mail", "mail", "chat", "irc", "matrix", "messenger", "messaging", "torrent", "bittorrent", "download", "http", "network", "vpn", "proxy", "dns", "ssh", "ftp", "telegram", "discord", "rss", "feed"]),
    (Cat::Office, &["office", "productivity", "document", "documents", "spreadsheet", "pdf", "word processor", "note", "notes", "note-taking", "calendar", "ebook", "e-book", "presentation", "markdown", "dictionary", "latex", "accounting", "finance", "todo", "writing"]),
    (Cat::Development, &["compiler", "programming", "library", "debugger", "ide", "editor", "sdk", "language server", "lsp", "build system", "git", "version control", "interpreter", "framework", "bindings", "parser", "linter", "formatter", "api", "toolchain", "development", "devel", "rust", "python", "haskell", "javascript", "golang", "java", "kubernetes", "docker", "database"]),
    (Cat::System, &["system", "kernel", "driver", "firmware", "disk", "file system", "filesystem", "monitor", "monitoring", "backup", "boot", "shell", "terminal", "utility", "utilities", "daemon", "hardware", "command-line", "command line", "cli", "process", "container", "virtual machine", "partition", "power", "service", "systemd", "wayland", "x11", "desktop"]),
];

/// The words of `WORDS` as a table: one word → the first category (its rank) that has it; the words of several parts
/// ("media player", "e-mail") apart, they are looked for in the whole text.
struct Words {
    single: HashMap<&'static str, usize>,
    longest: usize,
    phrases: Vec<(&'static str, usize)>,
}

fn words() -> &'static Words {
    static W: std::sync::OnceLock<Words> = std::sync::OnceLock::new();
    W.get_or_init(|| {
        let mut w = Words { single: HashMap::new(), longest: 0, phrases: Vec::new() };
        for (rank, (_, list)) in WORDS.iter().enumerate() {
            for word in list.iter() {
                if word.chars().all(|c| c.is_alphanumeric()) {
                    w.single.entry(*word).or_insert(rank);
                    w.longest = w.longest.max(word.len());
                } else {
                    w.phrases.push((word, rank));
                }
            }
        }
        w
    })
}

/// The best (lowest) rank of a word of `WORDS` in the lowercase `text`.
fn best_rank(text: &str, w: &Words) -> Option<usize> {
    let mut best: Option<usize> = None;
    for token in text.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()) {
        // each start of the word (as far as the longest word) may be one of the words
        for end in (1..=token.len().min(w.longest)).filter(|&e| token.is_char_boundary(e)) {
            if let Some(&r) = w.single.get(&token[..end]) {
                best = Some(best.map_or(r, |b| b.min(r)));
            }
        }
    }
    for (phrase, r) in &w.phrases {
        if best.is_some_and(|b| b <= *r) {
            continue;
        }
        let mut from = 0;
        while let Some(i) = text[from..].find(phrase) {
            let at = from + i;
            if text[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric()) {
                best = Some(*r);
                break;
            }
            from = at + phrase.len();
        }
    }
    best
}

/// The category of a program from its name and description, by the words they use (see `WORDS`).
pub fn guess_cat(name: &str, desc: &str) -> Cat {
    let n = name.to_lowercase();
    if crate::fonts::is_font_package(name, name, desc) {
        return Cat::Fonts;
    }
    let w = words();
    let d = desc.to_lowercase();
    let rank = match (best_rank(&d, w), best_rank(&n, w)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    rank.map_or(Cat::Other, |r| WORDS[r].0)
}

// ----------------------------------------------------------------------------------------------- reading the list

/// One value of the `nix search --json` object.
#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    pname: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: Option<String>,
}

/// The packages of a `nix search --json` answer, read as they come (no map of the whole text is built). Returns the
/// packages and the system they are for (`x86_64-linux`).
pub fn parse_search<R: std::io::Read>(reader: R) -> Result<(Vec<Pkg>, String), String> {
    struct V;
    impl<'de> Visitor<'de> for V {
        type Value = (Vec<Pkg>, String);
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object of packages")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::with_capacity(110_000);
            let mut system = String::new();
            while let Some((key, v)) = map.next_entry::<String, Found>()? {
                // legacyPackages.<system>.<attr>
                let mut parts = key.splitn(3, '.');
                let (Some(_), Some(sys), Some(attr)) = (parts.next(), parts.next(), parts.next()) else { continue };
                if system.is_empty() {
                    system = sys.to_string();
                }
                out.push(Pkg::new(attr, &v.pname, &v.version, v.description.as_deref().unwrap_or("")));
            }
            Ok((out, system))
        }
    }
    let mut de = serde_json::Deserializer::from_reader(std::io::BufReader::with_capacity(1 << 16, reader));
    let (pkgs, system) = serde::Deserializer::deserialize_map(&mut de, V).map_err(|e| e.to_string())?;
    Ok((tidy(pkgs), system))
}

/// The sets that only repeat another one, out of the prefixes there are.
fn repeated_sets(prefixes: &HashSet<&str>) -> HashSet<String> {
    let mut drop: HashSet<String> = HashSet::new();
    for p in prefixes {
        if matches!(*p, "tests" | "home-assistant-component-tests" | "linuxKernel" | "plasma5Packages" | "nodePackages_latest") || p.starts_with("linuxPackages_") {
            drop.insert(p.to_string());
        }
    }
    // families: python312Packages / python313Packages, perl538Packages / perlPackages, rubyPackages_3_3 / rubyPackages
    let family = |p: &str| -> Option<(String, u32)> {
        if !p.contains("Packages") {
            return None;
        }
        let base: String = p.replace("_latest", "").chars().filter(|c| !c.is_ascii_digit() && *c != '_').collect();
        let num: String = p.chars().filter(|c| c.is_ascii_digit()).collect();
        Some((base, num.parse().unwrap_or(0)))
    };
    let mut families: HashMap<String, Vec<(&str, u32)>> = HashMap::new();
    for p in prefixes {
        if let Some((base, n)) = family(p) {
            families.entry(base).or_default().push((p, n));
        }
    }
    for (base, members) in families {
        if members.len() < 2 {
            continue;
        }
        // the plain name (perlPackages) when it is there, else the newest (python313Packages)
        let keep = members.iter().find(|(p, _)| *p == base).or_else(|| members.iter().max_by_key(|(_, n)| *n)).map(|(p, _)| *p);
        for (p, _) in &members {
            if Some(*p) != keep {
                drop.insert(p.to_string());
            }
        }
    }
    drop
}

/// Leave out the repeated sets and put the list in the order it is shown: programs first, then the sets, each by name.
pub fn tidy(mut pkgs: Vec<Pkg>) -> Vec<Pkg> {
    let drop = {
        let prefixes: HashSet<&str> = pkgs.iter().map(|p| p.prefix().split('.').next().unwrap_or("")).filter(|p| !p.is_empty()).collect();
        repeated_sets(&prefixes)
    };
    pkgs.retain(|p| !drop.contains(p.prefix().split('.').next().unwrap_or("")));
    // names that start with a letter first (`_010editor` and `2048-in-terminal` after `zziplib`), leading `_` aside
    let key = |p: &Pkg| {
        let n = p.lower_name().trim_start_matches('_');
        (p.set != Set::Top, !n.starts_with(|c: char| c.is_alphabetic()), n.to_string())
    };
    pkgs.sort_by_cached_key(|p| (key(p), p.attr.clone()));
    pkgs.shrink_to_fit();
    pkgs
}

// ---------------------------------------------------------------------------------------------------- the cache

/// `~/.cache/memrium/packages.json`
pub fn cache_path() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    base.join("memrium").join("packages.json")
}

/// What the cache file holds: when the list was made, from which nixpkgs, for which system, and the packages as
/// `[attr, pname, version, description, category]` (the category stored: guessing it again for 80 000 packages takes a
/// second).
#[derive(Serialize, Deserialize)]
pub struct CacheFile {
    pub version: u32,
    pub time: u64,
    pub source: String,
    pub system: String,
    pub packages: Vec<(String, String, String, String, u8)>,
}

pub struct Cached {
    pub time: u64,
    pub source: String,
    pub system: String,
    pub pkgs: Vec<Pkg>,
}

const CACHE_VERSION: u32 = 2;

pub fn read_cache(path: &std::path::Path) -> Option<Cached> {
    let f = std::fs::File::open(path).ok()?;
    let c: CacheFile = serde_json::from_reader(std::io::BufReader::new(f)).ok()?;
    if c.version != CACHE_VERSION || c.packages.is_empty() {
        return None;
    }
    let pkgs = c.packages.into_iter().map(|(a, p, v, d, cat)| Pkg::with_cat(&a, &p, &v, &d, Some(Cat::from_u8(cat)))).collect();
    Some(Cached { time: c.time, source: c.source, system: c.system, pkgs: tidy(pkgs) })
}

pub fn write_cache(path: &std::path::Path, pkgs: &[Pkg], source: &str, system: &str, time: u64) -> std::io::Result<()> {
    #[derive(Serialize)]
    struct Out<'a> {
        version: u32,
        time: u64,
        source: &'a str,
        system: &'a str,
        packages: Vec<(&'a str, &'a str, &'a str, &'a str, u8)>,
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let out = Out { version: CACHE_VERSION, time, source, system, packages: pkgs.iter().map(|p| (&*p.attr, &*p.pname, &*p.version, &*p.desc, p.cat as u8)).collect() };
    // written beside and moved over, so a reader never sees half a file
    let tmp = path.with_extension("json.part");
    let f = std::fs::File::create(&tmp)?;
    serde_json::to_writer(std::io::BufWriter::new(f), &out).map_err(std::io::Error::other)?;
    std::fs::rename(&tmp, path)
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// ------------------------------------------------------------------------------------------------ installed ones

/// A store path that wraps a program with its plugins.
pub fn is_wrapper(path: &str) -> bool {
    let base = path.trim().rsplit('/').next().unwrap_or("");
    let name = base.get(33..).unwrap_or("");
    name.starts_with("wrapped-") || name.contains("-with-plugins") || name.contains("-with-packages")
}

/// How a package goes into `configuration.nix`: a program with a NixOS module of its own is enabled there (`programs.
/// steam.enable`), an OBS plugin goes into OBS's list, a library of a language into that language's environment;
/// anything else into the system's packages. `modules`: the names of nixpkgs' `nixos/modules/programs`.
pub fn config_line(p: &Pkg, modules: &HashSet<String>) -> String {
    let name = p.name();
    let prefix = p.prefix();
    let set = prefix.split('.').next().unwrap_or("");
    // fonts go into the fonts of the system (fontconfig finds them there)
    if p.cat == Cat::Fonts {
        return format!("fonts.packages = [ pkgs.{} ];", p.attr);
    }
    // a plugin goes into its program's list of plugins
    if let Some((h, n)) = crate::plugins::host_of(&p.attr) {
        return h.line(&[n.to_string()]);
    }
    if set.starts_with("python") && set.ends_with("Packages") {
        let py = set.trim_end_matches("Packages");
        return format!("environment.systemPackages = [ (pkgs.{py}.withPackages (ps: [ ps.{name} ])) ];");
    }
    if set == "haskellPackages" {
        return format!("environment.systemPackages = [ (pkgs.haskellPackages.ghcWithPackages (p: [ p.{name} ])) ];");
    }
    if prefix.is_empty() && modules.contains(name) {
        return format!("programs.{name}.enable = true;");
    }
    format!("environment.systemPackages = [ pkgs.{} ];", p.attr)
}

/// The programs nixpkgs has a NixOS module for (`nixos/modules/programs/<name>.nix` or `<name>/`), in the nixpkgs at
/// `source` (a store path).
pub fn program_modules(source: &str) -> HashSet<String> {
    let dir = std::path::Path::new(source).join("nixos/modules/programs");
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let p = e.path();
            if p.is_dir() {
                (p.join("default.nix").is_file() || p.join(format!("{n}.nix")).is_file()).then_some(n)
            } else {
                n.strip_suffix(".nix").map(str::to_string)
            }
        })
        .collect()
}

/// The names (`name-version`) of the store paths the system and the user's profiles are made of.
#[derive(Default, Clone)]
pub struct Installed {
    /// `firefox-151.0.2`, with an output's ending (`-bin`, `-man`) cut off as well as kept
    pub full: HashSet<String>,
    /// `firefox`
    pub pnames: HashSet<String>,
}

impl Installed {
    /// Read from `nix-store -q --references` of the system's and the profiles' environments.
    pub fn read() -> Installed {
        let user = std::env::var("USER").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        let roots: Vec<PathBuf> = ["/run/current-system/sw".to_string(), format!("/etc/profiles/per-user/{user}"), format!("{home}/.nix-profile")]
            .iter()
            .filter_map(|p| std::fs::canonicalize(p).ok())
            .filter(|p| p.starts_with("/nix/store"))
            .collect();
        if roots.is_empty() {
            return Installed::default();
        }
        let refs = |paths: &[String]| -> String {
            if paths.is_empty() {
                return String::new();
            }
            let out = std::process::Command::new("nix-store").arg("-q").arg("--references").args(paths).stderr(std::process::Stdio::null()).output();
            out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
        };
        let mut text = refs(&roots.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>());
        // a program put together with its plugins (`wrapped-obs-studio`, `…-with-plugins`): what it wraps is installed too
        let wrappers: Vec<String> = text.lines().filter(|l| is_wrapper(l)).map(str::to_string).collect();
        text.push_str(&refs(&wrappers));
        // the fonts of `fonts.packages` (fontconfig knows them; they are not among the system's packages)
        if let Ok(o) = std::process::Command::new("fc-list").args([":", "file"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output() {
            for l in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some(root) = l.strip_prefix("/nix/store/").and_then(|r| r.split('/').next()) {
                    text.push_str(&format!("\n/nix/store/{root}"));
                }
            }
        }
        Installed::from_paths(text.lines())
    }

    pub fn from_paths<'a>(paths: impl Iterator<Item = &'a str>) -> Installed {
        let mut me = Installed::default();
        for p in paths {
            let base = p.trim().rsplit('/').next().unwrap_or("");
            // <32 letters of hash>-<name>
            let Some(name) = base.get(33..).filter(|_| base.as_bytes().get(32) == Some(&b'-')) else { continue };
            me.add(name);
        }
        me
    }

    fn add(&mut self, name: &str) {
        // `wrapped-obs-studio-32.0.1` is obs-studio 32.0.1
        let name = name.strip_prefix("wrapped-").unwrap_or(name);
        self.full.insert(name.to_string());
        for out in ["-bin", "-out", "-man", "-dev", "-lib", "-doc", "-info", "-su"] {
            if let Some(n) = name.strip_suffix(out) {
                self.full.insert(n.to_string());
            }
        }
        // the name before the first "-<digit>" is the package's name
        let b = name.as_bytes();
        let cut = (1..b.len()).find(|&i| b[i - 1] == b'-' && b[i].is_ascii_digit()).map_or(name.len(), |i| i - 1);
        self.pnames.insert(name[..cut].to_string());
    }

    /// Mark the packages that are in the system: the same name and version, or (for programs) the same name.
    pub fn mark(&self, pkgs: &mut [Pkg]) {
        for p in pkgs.iter_mut().filter(|p| p.set != Set::Flathub) {
            let exact = !p.version.is_empty() && self.full.contains(&format!("{}-{}", p.pname, p.version));
            // (the name alone only for a program whose attribute is its name: `gitFull` is not `git`)
            p.installed = exact || (p.set == Set::Top && !p.pname.is_empty() && p.name().eq_ignore_ascii_case(&p.pname) && self.pnames.contains(&*p.pname));
        }
    }
}

// --------------------------------------------------------------------------------------------------- the search

/// What the list shows: everything, the installed ones, a category or a package set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    All,
    Installed,
    Gui,
    Cat(Cat),
    Set(Set),
    /// the page of third-party flakes (it lists no packages of the catalogue)
    Flakes,
}

impl View {
    pub fn label(self) -> &'static str {
        match self {
            View::All => "All Packages",
            View::Installed => "Installed",
            View::Gui => "Graphical Apps",
            View::Cat(c) => c.label(),
            View::Set(s) => s.label(),
            View::Flakes => "Flakes",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            View::All => "layout-grid",
            View::Installed => "circle-check",
            View::Gui => "app-window",
            View::Cat(c) => c.glyph(),
            View::Set(s) => s.glyph(),
            View::Flakes => "triangle-alert",
        }
    }

    pub fn holds(self, p: &Pkg) -> bool {
        match self {
            View::All => true,
            View::Installed => p.installed || p.flat_installed,
            View::Gui => p.gui,
            View::Cat(c) => p.cat == c && matches!(p.set, Set::Top | Set::Kde | Set::Other | Set::Flathub),
            View::Set(s) => p.set == s,
            View::Flakes => false,
        }
    }
}

/// How well `p` fits the lowercase, trimmed `q`: 0 the very name, 1 the name starts with it (or it is the package's
/// own name), 2 the name or the set holds
/// it, 3 only the description does. None: it does not fit (with several words, each must be somewhere).
pub fn score(p: &Pkg, q: &str) -> Option<u8> {
    if q.is_empty() {
        return Some(0);
    }
    let name = p.lower_name();
    if name == q {
        // (inside a set the very name is worth no more than a program's name that starts with it: "python" is not
        // buildbotPackages.python first)
        return Some(if p.set == Set::Top { 0 } else { 1 });
    }
    // (the package's own name only as much as a start: python27's pname is "python", python3's is "python3")
    if name.starts_with(q) || p.pname.eq_ignore_ascii_case(q) {
        return Some(1);
    }
    if p.lower_attr().contains(q) {
        return Some(2);
    }
    if q.contains(' ') {
        let hay = &*p.hay;
        if q.split_whitespace().all(|w| hay.contains(w)) {
            let first = q.split_whitespace().next().unwrap_or("");
            return Some(if name.starts_with(first) { 2 } else { 3 });
        }
        return None;
    }
    p.lower_desc().contains(q).then_some(3)
}

/// The packages of `view` that fit `query`, best first (indices into `pkgs`). `within`: look only among these (the
/// earlier answer, when the query only grew), which keeps typing quick in a list of 70 000.
pub fn filter(pkgs: &[Pkg], view: View, query: &str, within: Option<&[u32]>) -> Vec<u32> {
    filter_gui(pkgs, view, false, query, within)
}

/// `filter`, with only the programs with a window when `gui_only`.
pub fn filter_gui(pkgs: &[Pkg], view: View, gui_only: bool, query: &str, within: Option<&[u32]>) -> Vec<u32> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<(u8, u32)> = match within {
        Some(w) => w.iter().filter_map(|&i| {
            let p = &pkgs[i as usize];
            score(p, &q).map(|s| (s, i))
        }).collect(),
        None => pkgs.iter().enumerate().filter(|(_, p)| view.holds(p) && (!gui_only || p.gui)).filter_map(|(i, p)| score(p, &q).map(|s| (s, i as u32))).collect(),
    };
    if !q.is_empty() {
        // programs before the sets' packages, shorter names first among those that start with the query (python3
        // before python27Full), then the list's own order (by name)
        hits.sort_unstable_by_key(|&(s, i)| {
            let p = &pkgs[i as usize];
            (s, p.set != Set::Top, if s == 1 { p.name().len() } else { 0 }, i)
        });
    } else if within.is_some() {
        hits.sort_unstable_by_key(|&(_, i)| i);
    }
    hits.into_iter().map(|(_, i)| i).collect()
}

/// The category of a Flathub app from its freedesktop categories.
pub fn cat_of_desktop(cats: &[String]) -> Cat {
    for c in cats {
        let cat = match c.as_str() {
            "Game" => Cat::Games,
            "Network" | "WebBrowser" | "Email" | "Chat" | "InstantMessaging" => Cat::Internet,
            "Graphics" | "2DGraphics" | "3DGraphics" | "Photography" => Cat::Graphics,
            "AudioVideo" | "Audio" | "Video" | "Music" | "Player" => Cat::Multimedia,
            "Development" | "IDE" => Cat::Development,
            "Office" | "WordProcessor" | "Spreadsheet" => Cat::Office,
            "Science" | "Education" | "Math" => Cat::Science,
            "System" | "Utility" | "Settings" => Cat::System,
            _ => continue,
        };
        return cat;
    }
    Cat::Other
}

/// How the list is put in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Sort {
    /// the best matches of a search first; without one, by name
    #[default]
    Best,
    NameAz,
    NameZa,
    InstalledFirst,
    GraphicalFirst,
    Category,
}

impl Sort {
    pub const ALL: [Sort; 6] = [Sort::Best, Sort::NameAz, Sort::NameZa, Sort::InstalledFirst, Sort::GraphicalFirst, Sort::Category];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Best => "Best match",
            Sort::NameAz => "Name A–Z",
            Sort::NameZa => "Name Z–A",
            Sort::InstalledFirst => "Installed first",
            Sort::GraphicalFirst => "Graphical first",
            Sort::Category => "Category",
        }
    }
}

/// Put `shown` (the answer of `filter`, best first) in the order `sort` asks for; ties keep the order they had.
pub fn sort(pkgs: &[Pkg], shown: &mut [u32], sort: Sort) {
    let name = |i: &u32| pkgs[*i as usize].lower_name().trim_start_matches('_').to_string();
    match sort {
        Sort::Best => {}
        Sort::NameAz => shown.sort_by_cached_key(name),
        Sort::NameZa => {
            shown.sort_by_cached_key(name);
            shown.reverse();
        }
        Sort::InstalledFirst => shown.sort_by_key(|i| !pkgs[*i as usize].installed),
        Sort::GraphicalFirst => shown.sort_by_key(|i| !pkgs[*i as usize].gui),
        Sort::Category => shown.sort_by_key(|i| {
            let p = &pkgs[*i as usize];
            (p.set != Set::Top, p.cat == Cat::Other, p.cat.label())
        }),
    }
}

/// How many packages each sidebar entry holds.
pub fn counts(pkgs: &[Pkg]) -> HashMap<View, usize> {
    let mut m: HashMap<View, usize> = HashMap::new();
    for p in pkgs {
        *m.entry(View::All).or_default() += 1;
        if p.installed || p.flat_installed {
            *m.entry(View::Installed).or_default() += 1;
        }
        if p.gui {
            *m.entry(View::Gui).or_default() += 1;
        }
        if p.set == Set::Flathub {
            *m.entry(View::Set(Set::Flathub)).or_default() += 1;
        }
        if View::Cat(p.cat).holds(p) {
            *m.entry(View::Cat(p.cat)).or_default() += 1;
        }
        if p.set != Set::Top {
            *m.entry(View::Set(p.set)).or_default() += 1;
        }
    }
    m
}

/// A count the way the sidebar shows it: 812, 4.6k, 23k.
pub fn short_count(n: usize) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=9_949 => format!("{:.1}k", n as f32 / 1000.0),
        _ => format!("{}k", (n as f32 / 1000.0).round() as usize),
    }
}

/// A number with thin groups: 23 446.
pub fn grouped(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}
