//! `memrium_filemanager1`: the freedesktop `org.freedesktop.FileManager1` service. It is what "Show in folder" of a
//! browser, Telegram, Steam or a screenshot tool asks for, and what "Properties" of those programs goes through:
//!
//!   ShowFolders(uris)          open each folder in Files
//!   ShowItems(uris)            open the folder of each file or folder, with it selected
//!   ShowItemProperties(uris)   the Properties window of each (memrium_props)
//!
//! It only starts our programs; the bus starts it when the first call comes (see `session/filemanager/`).

use memrium_core::fsops::{own_program, path_of_uri};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use zbus::interface;

const BUS: &str = "org.freedesktop.FileManager1";
const PATH: &str = "/org/freedesktop/FileManager1";

/// A program of ours, away from this service (its output and input are nobody's).
fn start(program: &str, args: &[String]) {
    let mut c = Command::new(own_program(program));
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    match c.spawn() {
        // (nobody waits for it: a finished child must not stay as a zombie of this long-lived service)
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => eprintln!("memrium_filemanager1: {program} did not start: {e}"),
    }
}

/// The paths the addresses name (what is not a `file://` address is ignored).
fn paths(uris: &[String]) -> Vec<PathBuf> {
    uris.iter().filter_map(|u| path_of_uri(u)).collect()
}

fn show_folders(paths: &[PathBuf]) {
    for p in paths {
        // a file named by mistake opens its folder
        let dir = if p.is_dir() { p.as_path() } else { p.parent().unwrap_or(Path::new("/")) };
        start("memrium_files", &[dir.to_string_lossy().into_owned()]);
    }
}

fn show_items(paths: &[PathBuf]) {
    for p in paths {
        start("memrium_files", &["--select".into(), p.to_string_lossy().into_owned()]);
    }
}

fn show_properties(paths: &[PathBuf]) {
    for p in paths {
        start("memrium_props", &[p.to_string_lossy().into_owned()]);
    }
}

struct FileManager;

#[interface(name = "org.freedesktop.FileManager1")]
impl FileManager {
    fn show_folders(&self, uris: Vec<String>, _startup_id: &str) {
        show_folders(&paths(&uris));
    }

    fn show_items(&self, uris: Vec<String>, _startup_id: &str) {
        show_items(&paths(&uris));
    }

    fn show_item_properties(&self, uris: Vec<String>, _startup_id: &str) {
        show_properties(&paths(&uris));
    }
}

fn main() {
    let result: zbus::Result<()> = zbus::block_on(async {
        let _conn = zbus::connection::Builder::session()?.name(BUS)?.serve_at(PATH, FileManager)?.build().await?;
        std::future::pending::<()>().await;
        Ok(())
    });
    if let Err(e) = result {
        eprintln!("memrium_filemanager1: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_become_paths_and_other_things_are_left_out() {
        let got = paths(&["file:///home/ann/My%20Files/a.txt".into(), "http://example.com/x".into(), "file:///tmp".into()]);
        assert_eq!(got, [PathBuf::from("/home/ann/My Files/a.txt"), PathBuf::from("/tmp")]);
    }
}
