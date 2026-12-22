//! The file dialog: Memrium's own (the file manager in its chooser mode) when it is installed, else the one of the desktop
//! the program runs on, through the XDG portal. It is asked on a thread, so the window goes on living.
//!
//! ```ignore
//! let ask = FileDialog::open("Open a Picture").filter("Pictures", &["*.png", "*.svg"]).ask(waker);
//! // in `App::tick`:
//! if let Some(answer) = ask.poll() { /* the paths; none when it was cancelled, an error when no dialog opened */ }
//! ```

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Open,
    Save,
    Folder,
}

/// What to ask for.
#[derive(Clone, Debug)]
pub struct FileDialog {
    kind: Kind,
    title: String,
    name: String,
    folder: Option<PathBuf>,
    multiple: bool,
    /// a name and its patterns (`*.png`)
    filters: Vec<(String, Vec<String>)>,
}

/// A dialog that is open.
pub struct Asked {
    rx: Receiver<Result<Vec<PathBuf>, String>>,
}

impl Asked {
    /// `Some` once the dialog is closed.
    pub fn poll(&self) -> Option<Result<Vec<PathBuf>, String>> {
        match self.rx.try_recv() {
            Ok(a) => Some(a),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Ok(Vec::new())),
        }
    }
}

impl FileDialog {
    fn new(kind: Kind, title: &str) -> FileDialog {
        FileDialog { kind, title: title.into(), name: String::new(), folder: None, multiple: false, filters: Vec::new() }
    }

    pub fn open(title: &str) -> FileDialog {
        FileDialog::new(Kind::Open, title)
    }

    /// Asks for the place of a new file, with `name` suggested.
    pub fn save(title: &str, name: &str) -> FileDialog {
        FileDialog { name: name.into(), ..FileDialog::new(Kind::Save, title) }
    }

    pub fn folder(title: &str) -> FileDialog {
        FileDialog::new(Kind::Folder, title)
    }

    pub fn multiple(mut self) -> FileDialog {
        self.multiple = true;
        self
    }

    /// The folder it starts in.
    pub fn at(mut self, folder: Option<&Path>) -> FileDialog {
        self.folder = folder.filter(|f| f.is_dir()).map(Path::to_path_buf);
        self
    }

    /// Only files of these patterns are shown (capital letters match too); the first filter is the one chosen.
    pub fn filter(mut self, name: &str, patterns: &[&str]) -> FileDialog {
        let mut all: Vec<String> = Vec::new();
        for p in patterns {
            for p in [p.to_string(), p.to_uppercase()] {
                if !all.contains(&p) {
                    all.push(p);
                }
            }
        }
        self.filters.push((name.into(), all));
        self
    }

    /// Opens it; `done` is called (on another thread) when there is an answer, to wake the program.
    pub fn ask(self, done: impl FnOnce() + Send + 'static) -> Asked {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(self.run());
            done();
        });
        Asked { rx }
    }

    fn run(&self) -> Result<Vec<PathBuf>, String> {
        if let Some(files) = own_chooser() {
            if let Ok(out) = Command::new(files).args(self.args()).stdin(Stdio::null()).stderr(Stdio::inherit()).output() {
                // (one that could not open its window says nothing at all: then the desktop's own is asked)
                if let Some(paths) = answer(&String::from_utf8_lossy(&out.stdout)) {
                    return Ok(paths);
                }
                if out.status.success() {
                    return Ok(Vec::new());
                }
            }
        }
        self.portal()
    }

    fn args(&self) -> Vec<String> {
        let mode = match self.kind {
            Kind::Open => "open",
            Kind::Save => "save",
            Kind::Folder => "dir",
        };
        let mut a: Vec<String> = vec!["--choose".into(), mode.into(), "--title".into(), self.title.clone()];
        if self.multiple {
            a.push("--multiple".into());
        }
        if self.kind == Kind::Save {
            a.extend(["--name".into(), self.name.clone()]);
        }
        if let Some(f) = &self.folder {
            a.extend(["--folder".into(), f.to_string_lossy().into_owned()]);
        }
        for (name, patterns) in &self.filters {
            a.extend(["--filter".into(), patterns.iter().fold(name.clone(), |s, p| format!("{s}\x1fg:{p}"))]);
        }
        a
    }

    #[cfg(not(feature = "appmenu"))]
    fn portal(&self) -> Result<Vec<PathBuf>, String> {
        Err("no file dialog is installed".into())
    }

    /// `org.freedesktop.portal.FileChooser`: the request's object is known beforehand, so its answer is never missed.
    #[cfg(feature = "appmenu")]
    fn portal(&self) -> Result<Vec<PathBuf>, String> {
        use std::collections::HashMap;
        use std::os::unix::ffi::OsStrExt;
        use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
        let err = |e: zbus::Error| format!("the file dialog did not open: {e}");
        let conn = zbus::blocking::Connection::session().map_err(err)?;
        let me = conn.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
        let token = format!("chebrium{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        const BUS: &str = "org.freedesktop.portal.Desktop";
        let request = zbus::blocking::Proxy::new(&conn, BUS, format!("/org/freedesktop/portal/desktop/request/{me}/{token}"), "org.freedesktop.portal.Request").map_err(err)?;
        let mut answers = request.receive_signal("Response").map_err(err)?;

        let mut opts: HashMap<&str, Value> = HashMap::new();
        opts.insert("handle_token", token.as_str().into());
        opts.insert("modal", true.into());
        if self.kind != Kind::Save {
            opts.insert("multiple", self.multiple.into());
            opts.insert("directory", (self.kind == Kind::Folder).into());
        } else {
            opts.insert("current_name", self.name.as_str().into());
        }
        if let Some(f) = &self.folder {
            let mut bytes = f.as_os_str().as_bytes().to_vec();
            bytes.push(0);
            opts.insert("current_folder", bytes.into());
        }
        let filters: Vec<(String, Vec<(u32, String)>)> = self.filters.iter().map(|(n, ps)| (n.clone(), ps.iter().map(|p| (0u32, p.clone())).collect())).collect();
        if !filters.is_empty() {
            opts.insert("filters", filters.into());
        }
        let portal = zbus::blocking::Proxy::new(&conn, BUS, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser").map_err(err)?;
        let method = if self.kind == Kind::Save { "SaveFile" } else { "OpenFile" };
        let _: OwnedObjectPath = portal.call(method, &("", self.title.as_str(), opts)).map_err(err)?;
        let Some(said) = answers.next() else { return Ok(Vec::new()) };
        let (code, results): (u32, HashMap<String, OwnedValue>) = said.body().deserialize().map_err(err)?;
        if code != 0 {
            return Ok(Vec::new());
        }
        let uris: Vec<String> = results.get("uris").and_then(|v| v.try_clone().ok()).and_then(|v| Vec::<String>::try_from(v).ok()).unwrap_or_default();
        Ok(uris.iter().filter_map(|u| local(u)).collect())
    }
}

/// `memrium_files`, beside this program or in `PATH`.
fn own_chooser() -> Option<PathBuf> {
    let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("memrium_files")));
    let path = std::env::var_os("PATH").unwrap_or_default();
    near.into_iter().chain(std::env::split_paths(&path).map(|d| d.join("memrium_files"))).find(|p| p.is_file())
}

/// The file of a `file://` address.
fn local(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let raw = uri.strip_prefix("file://")?.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let code = (raw[i] == b'%').then(|| raw.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(raw[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
}

/// The paths in the chooser's line of JSON, `{"paths": ["…"]}`; `None` when there is no such line.
fn answer(said: &str) -> Option<Vec<PathBuf>> {
    let line = said.lines().rev().find(|l| l.starts_with('{'))?;
    let mut rest = line[line.find("\"paths\"")? + 7..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('[')?.chars();
    let mut out = Vec::new();
    loop {
        match rest.next()? {
            ']' => return Some(out),
            '"' => {}
            _ => continue,
        }
        let mut units: Vec<u16> = Vec::new();
        loop {
            let c = match rest.next()? {
                '"' => break,
                '\\' => match rest.next()? {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'u' => {
                        let hex: String = rest.by_ref().take(4).collect();
                        units.push(u16::from_str_radix(&hex, 16).ok()?);
                        continue;
                    }
                    c => c,
                },
                c => c,
            };
            units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
        out.push(PathBuf::from(String::from_utf16_lossy(&units)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choosers_answer_is_read() {
        assert_eq!(answer("noise\n{\"filter\":0,\"paths\":[\"/a b/\\u0457\\\"x.png\",\"/c]\"]}\n"), Some(vec!["/a b/ї\"x.png".into(), "/c]".into()]));
        assert_eq!(answer("{\"paths\":[]}"), Some(vec![]));
        assert_eq!(answer("no window"), None);
    }

    #[test]
    fn an_address_becomes_a_path() {
        assert_eq!(local("file:///home/a%20b/%D1%97.png"), Some("/home/a b/ї.png".into()));
        assert_eq!(local("file:///50%"), Some("/50%".into()));
        assert_eq!(local("https://x"), None);
    }

    #[test]
    fn the_chooser_is_told_what_to_ask() {
        let a = FileDialog::save("Export", "x.png").filter("PNG", &["*.png"]).args();
        assert_eq!(a, ["--choose", "save", "--title", "Export", "--name", "x.png", "--filter", "PNG\x1fg:*.png\x1fg:*.PNG"]);
    }
}
