//! Keeps an eye on the drives: once an hour their health is read, and trouble not told of before is said in a
//! notification. What was told is remembered, so a restart does not repeat it.

use memrium_core::disks::{self, Disk, Problem};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use zbus::zvariant::Value;

type Told = HashMap<String, HashSet<String>>;

fn state_file() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state")))?;
    Some(base.join("memrium/disks-told"))
}

fn load() -> Told {
    let text = state_file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let mut told = Told::new();
    for (serial, key) in text.lines().filter_map(|l| l.split_once('\t')) {
        told.entry(serial.into()).or_default().insert(key.into());
    }
    told
}

fn save(told: &Told) {
    let Some(path) = state_file() else { return };
    let text: String = told.iter().flat_map(|(s, keys)| keys.iter().map(move |k| format!("{s}\t{k}\n"))).collect();
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(path, text);
}

/// The troubles of `disks` not yet in `told`, which then holds what is wrong now.
fn news<'a>(disks: &'a [Disk], told: &mut Told) -> Vec<(&'a Disk, Problem)> {
    let mut out = Vec::new();
    for d in disks {
        let Some(h) = &d.health else { continue };
        let now = disks::problems(h);
        let before = told.remove(&d.serial).unwrap_or_default();
        out.extend(now.iter().filter(|p| !before.contains(&p.key)).map(|p| (d, p.clone())));
        if !now.is_empty() {
            told.insert(d.serial.clone(), now.into_iter().map(|p| p.key).collect());
        }
    }
    out
}

fn notify(title: &str, body: &str, grave: bool) {
    let sent = zbus::blocking::Connection::session().and_then(|c| {
        let actions: [&str; 0] = [];
        let hints = HashMap::from([("urgency", Value::U8(if grave { 2 } else { 1 }))]);
        c.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &("Memrium Monitor", 0u32, "drive-harddisk", title, body, &actions[..], hints, if grave { 0i32 } else { 10_000 })).map(|_| ())
    });
    if let Err(e) = sent {
        eprintln!("disks: no notification: {e}");
    }
}

pub fn start() {
    std::thread::spawn(|| {
        // the desktop has other things to do at its start
        std::thread::sleep(Duration::from_secs(60));
        loop {
            if let Ok(disks) = disks::read() {
                let mut told = load();
                let before = told.clone();
                for (d, p) in news(&disks, &mut told) {
                    notify(&format!("Drive: {}", d.name), &p.text, p.grave);
                }
                if told != before {
                    save(&told);
                }
            }
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouble_is_told_once_and_again_when_it_grows() {
        let mut d = Disk { serial: "X".into(), health: Some(disks::Health { media_errors: Some(1), ..Default::default() }), ..Default::default() };
        let mut told = Told::new();
        assert_eq!(news(std::slice::from_ref(&d), &mut told).len(), 1);
        assert!(news(std::slice::from_ref(&d), &mut told).is_empty());
        d.health.as_mut().unwrap().media_errors = Some(4);
        assert_eq!(news(std::slice::from_ref(&d), &mut told).len(), 1);
    }
}
