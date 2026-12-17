//! Which program a stream really is. PipeWire gives a program's own word for itself ("java"), which says nothing for
//! a launcher's game; so the name is looked for in more places: the id a Flatpak or a portal gives, the systemd scope
//! the process runs in (when its process number is ours, not a sandbox's), the desktop files, and at last a name the
//! user wrote by hand (kept in `~/.config/memrium/mixer-names.tsv`, by the program's executable).

use memrium_core::apps::{self, AppEntry};
use memrium_core::sound::Node;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What was found for a program.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    /// the desktop file's id, to look the icon up by
    pub id: String,
}

pub struct Who {
    apps: Arc<Mutex<Vec<AppEntry>>>,
    /// by the stream's number; `None`: looked, nothing
    cache: HashMap<u32, Option<Found>>,
    labels: HashMap<String, String>,
    /// the loudest a program or a device may be (1.0: full; more than 1: boosted), by the same key
    limits: HashMap<String, f32>,
}

/// Executables that tell nothing of the program that runs on them.
const GENERIC: [&str; 14] = ["java", "javaw", "python", "python3", "node", "electron", "wine", "wine64", "wine-preloader", "mono", "dotnet", "ruby", "perl", "sh"];

fn generic(s: &str) -> bool {
    let s = s.to_lowercase();
    GENERIC.contains(&s.as_str()) || s.starts_with("python3.") || s.ends_with(".exe")
}

fn limits_file() -> Option<PathBuf> {
    file().map(|f| f.with_file_name("mixer-limits.tsv"))
}

fn file() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("memrium").join("mixer-names.tsv"))
}

impl Who {
    pub fn new() -> Who {
        let apps = Arc::new(Mutex::new(Vec::new()));
        let fill = apps.clone();
        std::thread::spawn(move || {
            let all = apps::scan();
            *fill.lock().unwrap_or_else(|e| e.into_inner()) = all;
        });
        let labels = file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()).unwrap_or_default();
        let limits = limits_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.lines().filter_map(|l| l.split_once('\t')).filter_map(|(k, v)| Some((k.to_string(), v.parse::<f32>().ok()?))).collect()).unwrap_or_default();
        Who { apps, cache: HashMap::new(), labels, limits }
    }

    /// What a program is saved under: its executable, else its name.
    pub fn key(n: &Node) -> String {
        if n.tech.binary.is_empty() { n.name.clone() } else { n.tech.binary.clone() }
    }

    pub fn label(&self, n: &Node) -> Option<&str> {
        self.labels.get(&Who::key(n)).map(String::as_str)
    }

    /// What a card is saved under: a program by its executable, a device by PipeWire's name for it.
    pub fn id(n: &Node) -> String {
        if n.kind.is_stream() { Who::key(n) } else { n.key.clone() }
    }

    /// The loudest it may be: 1.0 unless said otherwise, up to 1.5.
    pub fn limit(&self, n: &Node) -> f32 {
        self.limits.get(&Who::id(n)).copied().unwrap_or(1.0).clamp(0.1, 1.5)
    }

    pub fn set_limit(&mut self, n: &Node, limit: f32) {
        let limit = limit.clamp(0.1, 1.5);
        if (limit - 1.0).abs() < 0.005 {
            self.limits.remove(&Who::id(n));
        } else {
            self.limits.insert(Who::id(n), limit);
        }
        if let Some(f) = limits_file() {
            let mut rows: Vec<_> = self.limits.iter().collect();
            rows.sort_by(|a, b| a.0.cmp(b.0));
            let text: String = rows.iter().map(|(k, v)| format!("{k}\t{v:.3}\n")).collect();
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, text);
        }
    }

    /// Names a program by hand; empty takes the name back.
    pub fn set_label(&mut self, n: &Node, name: &str) {
        let name = name.replace(['\t', '\n', '\r'], " ").trim().to_string();
        let key = Who::key(n);
        if name.is_empty() || name == n.name {
            self.labels.remove(&key);
        } else {
            self.labels.insert(key, name);
        }
        if let Some(f) = file() {
            let mut rows: Vec<_> = self.labels.iter().collect();
            rows.sort();
            let text: String = rows.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, text);
        }
    }

    /// Gives the programs among `nodes` the names they really have.
    pub fn apply(&mut self, nodes: &mut std::collections::BTreeMap<u32, Node>) {
        let ready = !self.apps.lock().unwrap_or_else(|e| e.into_inner()).is_empty();
        for n in nodes.values_mut().filter(|n| n.kind.is_stream() && !n.web) {
            if let Some(label) = self.label(n) {
                n.name = label.to_string();
                continue;
            }
            if !ready {
                continue;
            }
            let found = match self.cache.get(&n.id) {
                Some(f) => f.clone(),
                None => {
                    let f = self.find(n);
                    self.cache.insert(n.id, f.clone());
                    f
                }
            };
            if let Some(f) = found {
                n.hints.insert(0, f.id);
                n.name = f.name;
            }
        }
        self.cache.retain(|id, _| nodes.contains_key(id));
    }

    fn find(&self, n: &Node) -> Option<Found> {
        let apps = self.apps.lock().unwrap_or_else(|e| e.into_inner());
        let t = &n.tech;
        let mut ids: Vec<String> = Vec::new();
        ids.extend([t.app_id.clone()]);
        if own_process(t.pid, &t.binary) {
            ids.extend(scope_ids(t.pid));
        }
        ids.extend([t.binary.clone(), n.name.clone()]);
        ids.extend(n.hints.iter().cloned());
        for id in ids.iter().filter(|i| !i.is_empty() && !generic(i)) {
            if let Some(e) = apps::find_for_app_id(&apps, id) {
                // (the entry is only taken when it is that program, not a looser kin by a first word)
                let lower = id.to_lowercase();
                let exact = e.id.eq_ignore_ascii_case(id) || e.wm_class.eq_ignore_ascii_case(id) || e.id.to_lowercase().ends_with(&format!(".{lower}")) || e.exec.split_whitespace().next().is_some_and(|c| c.rsplit('/').next().is_some_and(|c| c.eq_ignore_ascii_case(id)));
                if exact && !e.name.eq_ignore_ascii_case(&n.name) {
                    return Some(Found { name: e.name.clone(), id: e.id.clone() });
                }
                if exact {
                    return Some(Found { name: n.name.clone(), id: e.id.clone() });
                }
            }
        }
        // a Java program of ours: the jar it runs
        if own_process(t.pid, &t.binary) && generic(&t.binary) {
            let cmd = std::fs::read(format!("/proc/{}/cmdline", t.pid)).ok()?;
            let args: Vec<String> = cmd.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
            let jar = args.iter().position(|a| a == "-jar").and_then(|i| args.get(i + 1))?;
            let stem = std::path::Path::new(jar).file_stem()?.to_string_lossy().into_owned();
            return Some(Found { name: stem, id: String::new() });
        }
        None
    }
}

/// True when the number is a process of this system and runs the executable: inside a sandbox the number is the
/// sandbox's own and means some other process (or none) here.
fn own_process(pid: u32, binary: &str) -> bool {
    if pid == 0 || binary.is_empty() {
        return false;
    }
    let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) else { return false };
    let comm = comm.trim();
    !comm.is_empty() && (binary.starts_with(comm) || comm.starts_with(binary))
}

/// The ids a systemd scope names: `app-flatpak-org.foo.Bar-1234.scope` gives `org.foo.Bar`, also `flatpak-org.foo.Bar`.
fn scope_ids(pid: u32) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(format!("/proc/{pid}/cgroup")) else { return Vec::new() };
    let mut out = Vec::new();
    for part in text.lines().flat_map(|l| l.rsplit('/')) {
        let Some(rest) = part.strip_prefix("app-") else { continue };
        let rest = rest.trim_end_matches(".scope").trim_end_matches(".service").replace("\\x2d", "-");
        let rest = match rest.rsplit_once('-') {
            Some((a, b)) if !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit()) => a.to_string(),
            _ => rest,
        };
        if let Some((_, tail)) = rest.split_once('-') {
            out.push(tail.to_string());
        }
        out.push(rest);
    }
    out
}
