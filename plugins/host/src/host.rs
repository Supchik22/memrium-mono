//! The installed extensions and the answers to what programs ask about them.

use crate::manifest::{self, Manifest};
use crate::run::{Loaded, Runner};
use crate::store::Store;
use memrium_core::plugins::{Action, Answer, Ask};
use std::collections::HashMap;
use std::path::PathBuf;

/// Crashes in a row after which an extension is left alone.
const CRASHES: u32 = 3;
const TEXT: usize = 64 * 1024;

pub struct Host {
    runner: Runner,
    /// the folder of packages, one a folder, and that of their data
    packages: PathBuf,
    data: PathBuf,
    loaded: HashMap<String, Loaded>,
    crashes: HashMap<String, u32>,
}

impl Host {
    pub fn new(packages: PathBuf, data: PathBuf) -> Result<Host, String> {
        Ok(Host { runner: Runner::new().map_err(|e| e.to_string())?, packages, data, loaded: HashMap::new(), crashes: HashMap::new() })
    }

    pub fn installed(&self) -> Vec<Manifest> {
        let Ok(dirs) = std::fs::read_dir(&self.packages) else { return Vec::new() };
        let mut out: Vec<Manifest> = dirs.flatten().filter_map(|d| {
            let m = manifest::parse(&std::fs::read_to_string(d.path().join("plugin.toml")).ok()?);
            match m {
                Ok(m) if d.file_name().to_str() == Some(&m.id) => Some(m),
                Ok(m) => {
                    eprintln!("{}: the folder is not named as its id", m.id);
                    None
                }
                Err(e) => {
                    eprintln!("{}: {e}", d.path().display());
                    None
                }
            }
        }).collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    fn load(&mut self, id: &str, kind: &str) -> Result<(), Answer> {
        if self.crashes.get(id).is_some_and(|n| *n >= CRASHES) {
            return Err(Answer::Absent(format!("{id} crashed {CRASHES} times and was switched off")));
        }
        let absent = || Answer::Absent(format!("{id} is not installed"));
        if !manifest::good_id(id) {
            return Err(absent());
        }
        let dir = self.packages.join(id);
        let text = std::fs::read_to_string(dir.join("plugin.toml")).map_err(|_| absent())?;
        let m = manifest::parse(&text).map_err(Answer::Failed)?;
        if m.id != id || !m.extends.iter().any(|e| e == kind) {
            return Err(absent());
        }
        if self.loaded.contains_key(id) {
            return Ok(());
        }
        let wasm = std::fs::read(dir.join("plugin.wasm")).map_err(|_| absent())?;
        let loaded = self.runner.load(&wasm, &m, Store { dir: self.data.join(id) }).map_err(|e| Answer::Failed(e.to_string()))?;
        self.loaded.insert(id.to_string(), loaded);
        Ok(())
    }

    /// Calls into `id`, counting its crashes.
    fn with(&mut self, id: &str, call: impl FnOnce(&Runner, &Loaded) -> wasmtime::Result<Result<Answer, String>>) -> Answer {
        self.with_kind(id, "notes", call)
    }

    fn with_kind(&mut self, id: &str, kind: &str, call: impl FnOnce(&Runner, &Loaded) -> wasmtime::Result<Result<Answer, String>>) -> Answer {
        if let Err(a) = self.load(id, kind) {
            return a;
        }
        match call(&self.runner, &self.loaded[id]) {
            Ok(said) => {
                self.crashes.remove(id);
                said.unwrap_or_else(Answer::Failed)
            }
            Err(e) => {
                *self.crashes.entry(id.to_string()).or_default() += 1;
                eprintln!("{id}: {e:?}");
                Answer::Failed(format!("{id} did not finish"))
            }
        }
    }

    /// What the person typed, as this launcher source may see it: all of it with `launcher.all`, else what follows
    /// its keyword.
    fn typed_for(m: &Manifest, query: &str) -> Option<String> {
        if m.permissions.iter().any(|p| p.name == "launcher.all") {
            return Some(query.to_string());
        }
        let key = m.keyword.as_deref()?;
        let q = query.trim_start();
        let head = q.get(..key.len()).filter(|h| h.eq_ignore_ascii_case(key))?;
        let rest = &q[head.len()..];
        rest.is_empty().then(String::new).or_else(|| rest.starts_with(char::is_whitespace).then(|| rest.trim().to_string()))
    }

    pub fn answer(&mut self, ask: Ask) -> Answer {
        match ask {
            Ask::Search { query } if query.len() <= 500 => {
                let mut out = Vec::new();
                for m in self.installed().into_iter().filter(|m| m.extends.iter().any(|e| e == "launcher")) {
                    let Some(typed) = Self::typed_for(&m, &query) else { continue };
                    let id = m.id.clone();
                    if let Answer::Hits(mine) = self.with_kind(&m.id, "launcher", |r, x| Ok(Ok(Answer::Hits(r.search(x, &id, &typed)?)))) {
                        out.extend(mine);
                    }
                }
                Answer::Hits(out)
            }
            Ask::Activate { plugin, id } if id.len() <= 200 => self.with_kind(&plugin, "launcher", |r, x| Ok(Ok(Answer::Outcome(r.activate(x, &id)?)))),
            Ask::Actions => {
                let mut out = Vec::new();
                for m in self.installed() {
                    let id = m.id.clone();
                    if let Answer::Actions(mine) = self.with(&m.id, |r, x| Ok(Ok(Answer::Actions(r.actions(x)?.into_iter().map(|(a, label)| Action { plugin: id.clone(), id: a, label }).collect())))) {
                        out.extend(mine);
                    }
                }
                Answer::Actions(out)
            }
            Ask::Run { plugin, action, selection } if selection.len() <= TEXT => self.with(&plugin, |r, x| Ok(r.run(x, &action, &selection)?.map(Answer::Block))),
            Ask::Show { plugin, block } if block.len() <= TEXT => self.with(&plugin, |r, x| Ok(r.show(x, &block)?.map(|view| Answer::Shown { block: None, view, copied: None }))),
            Ask::Handle { plugin, block, event } if block.len() <= TEXT => self.with(&plugin, |r, x| Ok(r.handle(x, &block, &event)?.map(|(block, view, copied)| Answer::Shown { block, view, copied }))),
            _ => Answer::Failed("too much text".into()),
        }
    }
}
