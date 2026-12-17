//! What the programs play, as their media players (MPRIS) say it: a title and an artist for the line under a card's name.

use chebrium::app::Waker;
use memrium_core::sound::Node;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// the words it goes by: its name on the bus, its identity, its desktop file (lower case)
    names: Vec<String>,
    pub line: String,
    playing: bool,
}

pub type Players = Arc<Mutex<Vec<Player>>>;

/// Reads the players now and then (a player has no sound to ask for; this is a quiet call or two every few seconds).
pub fn watch(waker: Waker) -> Players {
    let players: Players = Arc::default();
    let shared = players.clone();
    std::thread::spawn(move || {
        let Ok(conn) = Connection::session() else { return };
        loop {
            let found = read(&conn);
            let changed = {
                let mut now = shared.lock().unwrap_or_else(|e| e.into_inner());
                let changed = *now != found;
                *now = found;
                changed
            };
            if changed {
                waker.wake();
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    players
}

fn read(conn: &Connection) -> Vec<Player> {
    let Ok(bus) = Proxy::new(conn, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus") else { return Vec::new() };
    let Ok(names) = bus.call::<_, _, Vec<String>>("ListNames", &()) else { return Vec::new() };
    let mut out = Vec::new();
    for name in names.into_iter().filter(|n| n.starts_with("org.mpris.MediaPlayer2.")) {
        let Ok(p) = Proxy::new(conn, name.clone(), "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player") else { continue };
        let meta: HashMap<String, OwnedValue> = p.get_property("Metadata").unwrap_or_default();
        let title = meta.get("xesam:title").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = meta.get("xesam:artist").and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok()).map(|a| a.join(", ")).unwrap_or_default();
        let status: String = p.get_property("PlaybackStatus").unwrap_or_default();
        let mut names = vec![name.trim_start_matches("org.mpris.MediaPlayer2.").split(".instance").next().unwrap_or("").to_lowercase()];
        if let Ok(root) = Proxy::new(conn, name, "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2") {
            names.extend(["Identity", "DesktopEntry"].iter().filter_map(|k| root.get_property::<String>(k).ok()).map(|s| s.to_lowercase()));
        }
        names.retain(|n| n.len() >= 3);
        out.push(Player { names, line: if artist.is_empty() { title } else { format!("{artist} — {title}") }, playing: status == "Playing" });
    }
    out
}

/// What the program of a card is playing, if one of the players is it.
pub fn of(players: &[Player], n: &Node) -> Option<String> {
    let mine: Vec<String> = [n.tech.binary.clone(), n.name.clone(), n.tech.app_id.clone()].into_iter().chain(n.hints.iter().cloned()).map(|s| s.to_lowercase()).filter(|s| s.len() >= 3).collect();
    let is = |p: &Player| p.names.iter().any(|a| mine.iter().any(|m| m == a || m.ends_with(&format!(".{a}")) || a.ends_with(&format!(".{m}"))));
    let hits: Vec<&Player> = players.iter().filter(|p| is(p)).collect();
    hits.iter().find(|p| p.playing).or(hits.first()).map(|p| p.line.clone())
}
