//! Which players are written down: `dir/players`, a line `id TAB on|off TAB name` for every one ever seen.

use std::{fs, io, path::Path};

/// Music players that start on. Everything else (browsers, video, messengers) waits to be allowed.
const MUSIC: &[&str] = &[
    "org.oxycblt.auxio",
    "com.spotify.music",
    "com.google.android.apps.youtube.music",
    "com.apple.android.music",
    "deezer.android.app",
    "com.soundcloud.android",
    "com.maxmpz.audioplayer",
    "com.miui.player",
    "spotify",
    "amberol",
    "rhythmbox",
    "strawberry",
    "elisa",
    "audacious",
    "cmus",
    "lollypop",
    "tidal-hifi",
    "memrium_music",
    // the phone's own player (`MusicService.java`)
    "ua.memrium.mobile.music",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub id: String,
    pub on: bool,
    pub name: String,
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(120).collect()
}

pub fn list(dir: &Path) -> Vec<Player> {
    fs::read_to_string(dir.join("players"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            Some(Player { id: f.next()?.into(), on: f.next()? == "on", name: f.next()?.into() })
        })
        .collect()
}

fn save(dir: &Path, players: &[Player]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text: String = players.iter().map(|p| format!("{}\t{}\t{}\n", p.id, if p.on { "on" } else { "off" }, p.name)).collect();
    fs::write(dir.join("players.part"), text)?;
    fs::rename(dir.join("players.part"), dir.join("players"))
}

/// Whether this player is to be written down; a new one is added to the list.
pub fn allowed(dir: &Path, id: &str, name: &str) -> bool {
    let id = clean(id);
    let mut all = list(dir);
    if let Some(p) = all.iter().find(|p| p.id == id) {
        return p.on;
    }
    let on = MUSIC.contains(&id.as_str());
    all.push(Player { id, on, name: clean(name) });
    let _ = save(dir, &all);
    on
}

/// False when no such player was seen.
pub fn set(dir: &Path, id: &str, on: bool) -> io::Result<bool> {
    let mut all = list(dir);
    let Some(p) = all.iter_mut().find(|p| p.id == id) else { return Ok(false) };
    p.on = on;
    save(dir, &all)?;
    Ok(true)
}
