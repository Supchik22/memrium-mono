//! `memrium_myelin --remind`: the process that waits for the reminders written in notes and tells of each with a
//! notification, which can open the note or tick the item. One runs for a session; it works under any desktop that has
//! `org.freedesktop.Notifications`.

use memrium_core::remind::{self, Reader, Reminder};
use std::collections::{HashMap, HashSet};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

/// A reminder missed by more than this (the computer was off) is left unsaid.
const LATE: i64 = 36 * 3600;

/// Start the reminding process, if it is not there already (a second one leaves at once).
pub fn keep_running() {
    let Ok(me) = std::env::current_exe() else { return };
    let mut c = Command::new(me);
    c.arg("--remind").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

fn told_file() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    state.join("memrium/reminders")
}

/// What names a reminder once told: its time and words, not its file (a note is renamed as its title is written).
fn key(r: &Reminder) -> String {
    format!("{}\t{}", r.due, r.text)
}

pub fn due<'a>(all: &'a [Reminder], told: &HashSet<String>, now: i64) -> Vec<&'a Reminder> {
    all.iter().filter(|r| r.due <= now && r.due > now - LATE && !told.contains(&key(r))).collect()
}

pub fn run() {
    // one at a time
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let Ok(lock) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(runtime.join("memrium-reminders.lock")) else { return };
    // SAFETY: flock on a descriptor that stays open as long as `lock` lives
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return;
    }
    let Ok(bus) = Connection::session() else { return };
    let Ok(server) = Proxy::new(&bus, "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications") else { return };

    let shown: Arc<Mutex<HashMap<u32, Reminder>>> = Default::default();
    if let Ok(actions) = server.receive_signal("ActionInvoked") {
        let shown = shown.clone();
        std::thread::spawn(move || {
            for message in actions {
                let Ok((id, action)) = message.body().deserialize::<(u32, String)>() else { continue };
                let Some(r) = shown.lock().ok().and_then(|s| s.get(&id).cloned()) else { continue };
                if action == "done" {
                    let _ = remind::tick(&r);
                } else if let Ok(me) = std::env::current_exe() {
                    if let Ok(mut c) = Command::new(me).arg("--open").arg(&r.path).stdin(Stdio::null()).spawn() {
                        std::thread::spawn(move || c.wait());
                    }
                }
            }
        });
    }

    let file = told_file();
    let mut told: HashSet<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().map(str::to_string).collect();
    let mut reader = Reader::default();
    let root = memrium_core::notes::root();
    loop {
        let now = remind::now();
        let all = reader.all(&root);
        let mut changed = false;
        for r in due(&all, &told, now) {
            let hints: HashMap<&str, Value<'_>> = HashMap::from([("desktop-entry", Value::from("memrium-myelin"))]);
            let title = if r.text.is_empty() { "Reminder" } else { r.text.as_str() };
            let note = r.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let actions = ["default", "Open", "done", "Done"];
            // (stays until answered)
            let sent: zbus::Result<u32> = server.call("Notify", &("Myelin", 0u32, "memrium-myelin", title, note.as_str(), &actions[..], hints, 0i32));
            if let Ok(id) = sent {
                if let Ok(mut s) = shown.lock() {
                    s.insert(id, r.clone());
                }
                told.insert(key(r));
                changed = true;
            }
        }
        if changed {
            // only those that could still be told again need keeping
            told.retain(|k| k.split('\t').next().and_then(|t| t.parse::<i64>().ok()).is_some_and(|t| t > now - LATE));
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&file, told.iter().map(|k| format!("{k}\n")).collect::<String>());
        }
        // to the start of the next quarter of a minute, so a reminder comes on its minute
        std::thread::sleep(Duration::from_secs(15 - (remind::now() % 15) as u64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_told_once_and_old_ones_not_at_all() {
        let r = |due: i64| Reminder { path: "a.md".into(), due, text: format!("at {due}") };
        let all = [r(1000), r(2000), r(500_000), r(900_000)];
        let mut told = HashSet::new();
        let now = 500_000;
        assert_eq!(due(&all, &told, now), vec![&all[2]]);
        told.insert(key(&all[2]));
        assert!(due(&all, &told, now).is_empty());
    }
}
