//! Files: reading, writing without losing the old one on a crash, the file dialog of the desktop (the file manager in
//! its chooser mode, asked on a thread), the settings and the drafts that keep unsaved text safe.

use chebrium::app::Waker;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

/// Bigger than this is not an editor's work.
const MOST: u64 = 64 << 20;

pub fn read(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MOST {
        return Err("This file is too large to edit here".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Err("This is not a text file".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Write beside the file and rename over it, so a crash leaves the old text.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_file_name(format!(".{}.diple", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

pub fn modified(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

// ---- the file dialog

pub struct Dialog {
    rx: Receiver<Vec<PathBuf>>,
}

impl Dialog {
    /// `save` asks for one new name (suggesting `name`); else for files to open.
    pub fn start(save: bool, name: &str, folder: Option<&Path>, waker: Option<Waker>) -> Dialog {
        let (tx, rx) = channel();
        let mut args: Vec<String> = vec!["--choose".into(), if save { "save" } else { "open" }.into(), "--title".into(), if save { "Save As" } else { "Open" }.into()];
        if save {
            args.extend(["--name".into(), name.into()]);
        } else {
            args.push("--multiple".into());
        }
        if let Some(f) = folder.filter(|f| f.is_dir()) {
            args.extend(["--folder".into(), f.to_string_lossy().into_owned()]);
        }
        std::thread::spawn(move || {
            let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("memrium_files"))).filter(|p| p.is_file());
            let run = Command::new(near.unwrap_or_else(|| "memrium_files".into())).args(args).stdin(Stdio::null()).stderr(Stdio::inherit()).output();
            let paths = run.map(|o| chosen(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default();
            let _ = tx.send(paths);
            if let Some(w) = waker {
                w.wake();
            }
        });
        Dialog { rx }
    }

    /// `Some` once the dialog is closed (empty when nothing was chosen).
    pub fn poll(&self) -> Option<Vec<PathBuf>> {
        match self.rx.try_recv() {
            Ok(p) => Some(p),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Vec::new()),
        }
    }
}

/// The dialog answers with a line of JSON: `{"paths": […]}`.
pub fn chosen(said: &str) -> Vec<PathBuf> {
    let json: Option<serde_json::Value> = said.lines().rev().find(|l| l.starts_with('{')).and_then(|l| serde_json::from_str(l).ok());
    json.as_ref().and_then(|j| j["paths"].as_array()).map_or_else(Vec::new, |a| a.iter().filter_map(|p| p.as_str().map(PathBuf::from)).collect())
}

// ---- settings and drafts

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub wrap: bool,
    /// 0 for code only, 1 always, 2 never
    pub numbers: u8,
    /// 0 by the file, 1 prose, 2 monospace
    pub font: u8,
    pub zoom: f32,
    pub tabs: TabPrefs,
    /// the files that were open (those saved on disk), and which one was in front
    pub open: Vec<String>,
    pub front: usize,
}

/// How the strip of tabs looks and behaves (each one a parameter of `chebrium::tabs::TabStyle`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TabPrefs {
    /// 0 Chrome, 1 Pill, 2 Underline, 3 Flat
    pub shape: u8,
    /// 0 on hover, 1 always, 2 on the open tab, 3 never
    pub close: u8,
    pub icons: bool,
    pub separators: bool,
    pub feet: bool,
    pub animate: bool,
    pub scroll: bool,
    pub wide_open: bool,
    pub close_left: bool,
}

impl Default for TabPrefs {
    fn default() -> TabPrefs {
        TabPrefs { shape: 0, close: 0, icons: true, separators: true, feet: true, animate: true, scroll: false, wide_open: false, close_left: false }
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { wrap: true, numbers: 0, font: 0, zoom: 1.0, tabs: TabPrefs::default(), open: Vec::new(), front: 0 }
    }
}

fn base(env: &str, home_sub: &str) -> PathBuf {
    std::env::var_os(env).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(home_sub))
}

pub fn config_file() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("memrium").join("diple.json")
}

pub fn drafts_dir() -> PathBuf {
    base("XDG_DATA_HOME", ".local/share").join("memrium").join("diple").join("drafts")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(config_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let p = config_file();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }
}

/// Unsaved text, kept on disk a moment after it changed so a crash or a closed window loses nothing.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Draft {
    pub id: u64,
    pub path: Option<String>,
    pub text: String,
    pub line: usize,
    pub col: usize,
}

pub fn draft_path(id: u64) -> PathBuf {
    drafts_dir().join(format!("{id}.json"))
}

pub fn save_draft(d: &Draft) {
    let p = draft_path(d.id);
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string(d) {
        let _ = std::fs::write(p, s);
    }
}

pub fn drop_draft(id: u64) {
    let _ = std::fs::remove_file(draft_path(id));
}

pub fn load_drafts() -> Vec<Draft> {
    let mut out: Vec<Draft> = std::fs::read_dir(drafts_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    out.sort_by_key(|d| d.id);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_answer_is_the_last_json_line() {
        assert_eq!(chosen("noise\n{\"paths\":[\"/a/b.txt\",\"/c.md\"]}\n"), [PathBuf::from("/a/b.txt"), PathBuf::from("/c.md")]);
        assert!(chosen("").is_empty());
        assert!(chosen("{\"paths\":[]}").is_empty());
    }

    #[test]
    fn writing_keeps_the_text_and_binary_is_refused() {
        let dir = std::env::temp_dir().join(format!("diple-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        write(&f, "hello\nпривіт").unwrap();
        assert_eq!(read(&f).unwrap(), "hello\nпривіт");
        write(&f, "second").unwrap();
        assert_eq!(read(&f).unwrap(), "second");
        assert!(!dir.join(".a.txt.diple").exists());
        let b = dir.join("b.bin");
        std::fs::write(&b, [1u8, 0, 2]).unwrap();
        assert!(read(&b).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
