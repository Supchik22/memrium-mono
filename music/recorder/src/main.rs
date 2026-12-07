//! `memrium_music`: the computer's side of the listening history (see `MUSIC.md`).
//!
//!   memrium_music record            writes down what the allowed players play, until stopped
//!   memrium_music players           the players seen so far
//!   memrium_music allow <player>    write this one down
//!   memrium_music ignore <player>   do not
//!   memrium_music stats [year]      what was listened to
//!
//! While recording, the journal of a phone connected by Memrium Link is taken over too.

use std::{
    collections::HashMap,
    error::Error,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use music_core::{players, pull, read_all, stats, Journal, Play, Snapshot, Tracker};
use zbus::{
    blocking::{fdo::DBusProxy, Connection, Proxy},
    zvariant::{OwnedValue, Value},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const PREFIX: &str = "org.mpris.MediaPlayer2.";
/// How often the players are asked: while something is there, and while nothing is.
const BUSY: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(5);
const PULL_EVERY: Duration = Duration::from_secs(60);

fn data_dir() -> Result<PathBuf> {
    let data = match std::env::var_os("XDG_DATA_HOME") {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share"),
    };
    Ok(data.join("memrium/music"))
}

fn random() -> Result<[u8; 8]> {
    let mut b = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

/// Minutes east of UTC at that moment.
fn offset_min(unix: i64) -> i32 {
    let t = unix as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: a valid time and a struct to fill
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return 0;
    }
    (tm.tm_gmtoff / 60) as i32
}

/// `org.mpris.MediaPlayer2.firefox.instance_1_23` is "firefox".
fn id_of(bus_name: &str) -> &str {
    let id = bus_name.strip_prefix(PREFIX).unwrap_or(bus_name);
    id.split_once(".instance").map_or(id, |(id, _)| id)
}

fn text(v: Option<&OwnedValue>) -> String {
    match v.map(|v| &**v) {
        Some(Value::Str(s)) => s.to_string(),
        // artists come as a list
        Some(Value::Array(a)) => a.iter().filter_map(|v| <&str>::try_from(v).ok()).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

fn number(v: Option<&OwnedValue>) -> Option<u64> {
    match v.map(|v| &**v) {
        Some(Value::I64(n)) => u64::try_from(*n).ok(),
        Some(Value::U64(n)) => Some(*n),
        Some(Value::I32(n)) => u64::try_from(*n).ok(),
        _ => None,
    }
}

fn ask(conn: &Connection, name: &str) -> zbus::Result<(String, Snapshot)> {
    let at = "/org/mpris/MediaPlayer2";
    let props = Proxy::new(conn, name, at, "org.freedesktop.DBus.Properties")?;
    let player: HashMap<String, OwnedValue> = props.call("GetAll", &("org.mpris.MediaPlayer2.Player",))?;
    let identity: zbus::Result<OwnedValue> = props.call("Get", &("org.mpris.MediaPlayer2", "Identity"));
    let meta: HashMap<String, OwnedValue> =
        player.get("Metadata").and_then(|m| m.try_clone().ok()).and_then(|m| m.try_into().ok()).unwrap_or_default();
    let snapshot = Snapshot {
        playing: text(player.get("PlaybackStatus")) == "Playing",
        title: text(meta.get("xesam:title")),
        artist: text(meta.get("xesam:artist")),
        album: text(meta.get("xesam:album")),
        // microseconds
        length_ms: number(meta.get("mpris:length")).unwrap_or(0) / 1000,
        position_ms: number(player.get("Position")).map(|p| p / 1000),
    };
    Ok((text(identity.ok().as_ref()), snapshot))
}

/// The phone's journal, wherever Memrium Link has it mounted.
fn pull_phones(dir: &Path, own: &str) {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    for phone in fs::read_dir(Path::new(&runtime).join("memrium-link")).into_iter().flatten().flatten() {
        match pull(dir, &phone.path().join("Listening"), own) {
            Ok(0) | Err(_) => {}
            Ok(_) => eprintln!("took over the history of {}", phone.file_name().to_string_lossy()),
        }
    }
}

fn write(journal: &mut Journal, play: Option<Play>) {
    if let Some(play) = play {
        match journal.add(play) {
            Ok(p) => eprintln!("{} - {} ({} s, {})", p.artist, p.title, p.played_ms / 1000, p.player),
            Err(e) => eprintln!("the journal: {e}"),
        }
    }
}

fn record(dir: &Path) -> Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    // blocked before any thread starts, so only the wait below receives them
    let mut signals: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut signals);
        for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            libc::sigaddset(&mut signals, s);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut());
    }
    let asked = stop.clone();
    let main = thread::current();
    thread::spawn(move || {
        let mut got = 0;
        unsafe { libc::sigwait(&signals, &mut got) };
        asked.store(true, Ordering::SeqCst);
        main.unpark();
    });

    let mut journal = Journal::open(dir, random()?)?;
    let conn = Connection::session()?;
    let bus = DBusProxy::new(&conn)?;
    // by bus name: two windows of one browser play two things
    let mut tracked: HashMap<String, Tracker> = HashMap::new();
    let began = Instant::now();
    let mut pulled: Option<Instant> = None;
    eprintln!("recording into {}", dir.display());
    while !stop.load(Ordering::SeqCst) {
        let names: Vec<String> = bus.list_names()?.iter().map(|n| n.to_string()).filter(|n| n.starts_with(PREFIX)).collect();
        let now = began.elapsed().as_millis() as u64;
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        for name in &names {
            let Ok((identity, snapshot)) = ask(&conn, name) else { continue };
            let id = id_of(name);
            let snapshot = players::allowed(dir, id, if identity.is_empty() { id } else { &identity }).then_some(snapshot);
            let play = tracked.entry(name.clone()).or_default().update(id, snapshot, now, unix, offset_min(unix));
            write(&mut journal, play);
        }
        tracked.retain(|name, t| {
            let there = names.contains(name);
            if !there {
                write(&mut journal, t.update(id_of(name), None, now, unix, offset_min(unix)));
            }
            there
        });
        if pulled.is_none_or(|at| at.elapsed() >= PULL_EVERY) {
            pull_phones(dir, journal.device());
            pulled = Some(Instant::now());
        }
        thread::park_timeout(if names.is_empty() { IDLE } else { BUSY });
    }
    for (name, t) in &mut tracked {
        write(&mut journal, t.flush(id_of(name)));
    }
    Ok(())
}

fn show(dir: &Path, year: Option<i32>) {
    let s = stats::summary(&read_all(dir), year);
    println!("{} listens, {} min", s.all.listens, s.all.played_ms / 60_000);
    println!("\nTracks");
    for ((title, artist), t) in s.tracks.iter().take(15) {
        println!("{:>5}  {artist} - {title}", t.listens);
    }
    println!("\nArtists");
    for (artist, t) in s.artists.iter().take(10) {
        println!("{:>5}  {artist} ({} min)", t.listens, t.played_ms / 60_000);
    }
}

fn main() -> Result<()> {
    let dir = data_dir()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["record"] => record(&dir)?,
        ["players"] => {
            for p in players::list(&dir) {
                println!("{}  {}  ({})", if p.on { "on " } else { "off" }, p.id, p.name);
            }
        }
        [word @ ("allow" | "ignore"), id] => {
            if !players::set(&dir, id, *word == "allow")? {
                return Err("no player of that name was seen (see `memrium_music players`)".into());
            }
        }
        ["scan", roots @ ..] => {
            let roots: Vec<PathBuf> = if roots.is_empty() {
                vec![PathBuf::from(std::env::var("HOME")?).join("Music")]
            } else {
                roots.iter().map(PathBuf::from).collect()
            };
            let known = music_core::library::load(&dir);
            let t = Instant::now();
            let all = music_core::library::scan(&roots, &known, |_, _| {});
            music_core::library::save(&dir, &all)?;
            println!("{} tracks, {} albums in {:.1} s", all.len(), music_core::library::albums(&all).len(), t.elapsed().as_secs_f32());
        }
        ["stats"] => show(&dir, None),
        ["stats", year] => show(&dir, Some(year.parse()?)),
        _ => return Err("usage: memrium_music record | scan [folder..] | players | allow <player> | ignore <player> | stats [year]".into()),
    }
    Ok(())
}
