//! Trying a package without installing it: nix fetches it into the store (from the binary cache; nothing is added to
//! the system or a profile, so the next garbage collection takes it away again), then it is started. A program with a
//! launcher (`share/applications/*.desktop`) starts as it would from the menu; one without opens a terminal in a
//! `nix shell` that has it; a package with no programs at all only says so.

use crate::source::{installable, Msg};
use chebrium::app::Waker;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Instant;

/// Where a try stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Trial {
    /// nix is fetching it: since when, and the last line it printed
    Fetching { since: Instant, line: String },
    /// it was started: how
    Started(String),
    Failed(String),
}

fn nix() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]);
    // a program that is not free (or not for every platform) may still be tried, as the user asked for it
    c.env("NIXPKGS_ALLOW_UNFREE", "1");
    c
}

/// The launcher of a package's output, if it has one: (its desktop file).
fn launcher(out: &Path) -> Option<PathBuf> {
    let dir = out.join("share/applications");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect();
    files.sort();
    files.into_iter().find(|f| memrium_core::apps::load_desktop(f).is_some())
}

/// A terminal that can run a command (`-e`), the first one there: the desktop's own does not take one yet.
fn terminal() -> Option<(String, Vec<&'static str>)> {
    let path = std::env::var("PATH").unwrap_or_default();
    let has = |name: &str| path.split(':').any(|d| Path::new(d).join(name).is_file());
    for (t, args) in [("konsole", vec!["-e"]), ("kitty", vec![]), ("alacritty", vec!["-e"]), ("foot", vec![]), ("gnome-terminal", vec!["--"]), ("xterm", vec!["-e"])] {
        if has(t) {
            return Some((t.to_string(), args));
        }
    }
    None
}

/// The command line of a launcher with its program found in `out/bin` (launchers name it bare, as it would be on PATH).
fn absolute_exec(exec: &str, out: &Path) -> String {
    let mut words = exec.splitn(2, ' ');
    let first = words.next().unwrap_or_default();
    let rest = words.next().unwrap_or_default();
    let bin = out.join("bin").join(first);
    if !first.starts_with('/') && bin.is_file() {
        format!("{} {rest}", memrium_core::mimeapps::sh_quote(&bin.to_string_lossy())).trim().to_string()
    } else {
        exec.to_string()
    }
}

/// Fetch and start `attr` on a thread; what happens is sent as `Msg::Trial`.
pub fn start(system: String, attr: String, main_program: Option<String>, tx: Sender<Msg>, waker: Option<Waker>) {
    std::thread::spawn(move || {
        let send = |t: Trial| {
            let _ = tx.send(Msg::Trial(attr.clone(), t));
            if let Some(w) = &waker {
                w.wake();
            }
        };
        let since = Instant::now();
        send(Trial::Fetching { since, line: String::new() });
        // an OBS plugin is tried in OBS: OBS put together with it, as `programs.obs-studio.plugins` would
        let target: Vec<String> = match attr.strip_prefix("obs-studio-plugins.") {
            Some(plugin) => vec!["--expr".into(), format!("let p = (builtins.getFlake \"nixpkgs\").legacyPackages.{system}; in p.wrapOBS {{ plugins = [ p.obs-studio-plugins.\"{plugin}\" ]; }}")],
            None => vec![installable(&system, &attr)],
        };
        let child = nix().args(["build", "--impure", "--no-link", "--print-out-paths"]).args(&target).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return send(Trial::Failed(format!("nix: {e}"))),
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
                // "copying path '/nix/store/…-obs-studio-32.0.1' from 'https://cache.nixos.org'…" -> the name
                let shown = match l.split_once("copying path '") {
                    Some((_, rest)) => rest.split('\'').next().and_then(|p| p.rsplit('/').next()).map(|n| n.splitn(2, '-').nth(1).unwrap_or(n).to_string()).map(|n| chebrium::i18n::trf("Downloading {}", &[n])).unwrap_or(l.clone()),
                    None => l.clone(),
                };
                send(Trial::Fetching { since, line: shown });
            }
        }
        let out = child.wait_with_output();
        let out = match out {
            Ok(o) if o.status.success() => o,
            Ok(_) => {
                let e = errors.iter().find(|l| l.starts_with("error")).cloned().unwrap_or_else(|| "nix build failed".into());
                return send(Trial::Failed(e.trim_start_matches("error:").trim().to_string()));
            }
            Err(e) => return send(Trial::Failed(e.to_string())),
        };
        let paths: Vec<PathBuf> = String::from_utf8_lossy(&out.stdout).lines().map(PathBuf::from).collect();
        let socket = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
        // a program with a launcher: start it as the menu would
        if let Some((app, desk)) = paths.iter().find_map(|p| launcher(p).map(|d| (p.clone(), d))) {
            if let Some(mut a) = memrium_core::apps::load_desktop(&desk) {
                a.exec = absolute_exec(&a.exec, &app);
                return match memrium_core::apps::launch(&a, &socket) {
                    Ok(()) => send(Trial::Started(chebrium::i18n::trf("{} started", &[a.name]))),
                    Err(e) => send(Trial::Failed(e.to_string())),
                };
            }
        }
        // programs without a launcher: a terminal with them on the PATH
        let bins: Vec<String> = paths.iter().flat_map(|p| std::fs::read_dir(p.join("bin")).into_iter().flatten().flatten()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
        if bins.is_empty() {
            return send(Trial::Failed(chebrium::i18n::tr("It has no programs to start: it is a library or data").into_owned()));
        }
        let Some((term, args)) = terminal() else {
            return send(Trial::Failed(chebrium::i18n::tr("No terminal to start it in").into_owned()));
        };
        let prog = main_program.filter(|m| bins.contains(m)).unwrap_or_else(|| bins[0].clone());
        let r = Command::new(&term)
            .args(&args)
            .args(["nix", "--extra-experimental-features", "nix-command flakes", "shell", "--impure"])
            .args(&target)
            .env("NIXPKGS_ALLOW_UNFREE", "1")
            .env("WAYLAND_DISPLAY", &socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match r {
            Ok(_) => send(Trial::Started(chebrium::i18n::trf("A terminal with {} is open: type {}", &[attr.clone(), prog]))),
            Err(e) => send(Trial::Failed(format!("{term}: {e}"))),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launcher_finds_its_program_in_the_package() {
        let dir = std::env::temp_dir().join(format!("memrium-trial-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/obs"), "").unwrap();
        assert_eq!(absolute_exec("obs --minimize", &dir), format!("{}/bin/obs --minimize", dir.display()));
        assert_eq!(absolute_exec("/usr/bin/x y", &dir), "/usr/bin/x y");
        assert_eq!(absolute_exec("other", &dir), "other");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
