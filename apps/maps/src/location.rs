//! Where the person is ("you are here"). Off by default and only with the person's consent: nothing is asked of the
//! system until the switch "Show my location" is on. The source today is GeoClue (the desktop's location service, over
//! D-Bus); the phone's real GPS through Memrium Link is the next source and plugs in as another `Fix` producer.
//!
//! The last fix is kept in a small file so the map can show it at once next time, and it can be erased. Without the
//! service the state says so and the button on the map hides.
//!
//! Every source goes through the guard (guard.rs), which refuses jammed and faked satellite fixes and falls back to the
//! phone's Wi-Fi and towers, the computer's guess or the last trusted place.

use crate::guard::{link_sky::Sky, Alarm, Guard, Shown};
use crate::net;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub lat: f64,
    pub lon: f64,
    /// the radius of the doubt, metres
    pub acc: f64,
    /// seconds since the epoch
    pub at: u64,
    /// from the phone (through Memrium Link), not from the computer's location service
    #[serde(default)]
    pub phone: bool,
    #[serde(default)]
    pub source: Source,
}

/// Where a fix came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Source {
    /// the phone's satellites
    Satellites,
    /// the phone's Wi-Fi networks and cell towers
    Network,
    /// the computer's location service
    #[default]
    Computer,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Off,
    Starting,
    Active,
    /// the service is missing or refused; the text says why
    Unavailable(String),
}

struct Shared {
    status: Status,
    /// what is shown: the remembered fix until the guard has something
    fix: Option<Fix>,
    guard: Guard,
    shown: Option<Shown>,
    /// the phone's position came this recently (then the computer's coarse guess keeps quiet)
    phone_seen: Option<std::time::Instant>,
}

/// A phone fix older than this is not "now" any more.
const PHONE_FRESH: Duration = Duration::from_secs(30);

/// The locator: a thread that listens to the service while the switch is on.
pub struct Locator {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    waker: Option<chebrium::app::Waker>,
    running: bool,
}

impl Default for Locator {
    fn default() -> Locator {
        let last = load_last();
        let mut guard = Guard::default();
        if let Some(f) = last {
            guard.remember(f);
        }
        Locator { shared: Arc::new(Mutex::new(Shared { status: Status::Off, fix: last, guard, shown: None, phone_seen: None })), stop: Arc::new(AtomicBool::new(false)), waker: None, running: false }
    }
}

impl Locator {
    pub fn set_waker(&mut self, w: chebrium::app::Waker) {
        self.waker = Some(w);
    }

    pub fn status(&self) -> Status {
        self.shared.lock().unwrap().status.clone()
    }

    /// The newest fix (the remembered one while off, so the map has something to show; the caller decides whether to draw).
    pub fn fix(&self) -> Option<Fix> {
        self.shared.lock().unwrap().fix
    }

    /// How far the satellites are trusted now (jammed, faked).
    pub fn alarm(&self) -> Alarm {
        self.shared.lock().unwrap().shown.map_or(Alarm::Clear, |s| s.alarm)
    }

    /// The fix shown is the last trusted one, held while nothing better is there.
    pub fn held(&self) -> bool {
        self.shared.lock().unwrap().shown.is_some_and(|s| s.held)
    }

    /// Is the service answering with a position now?
    pub fn live(&self) -> bool {
        matches!(self.status(), Status::Active)
    }

    /// Follow the switch: start listening when it turns on, stop when it turns off.
    pub fn set_enabled(&mut self, on: bool) {
        if on == self.running {
            return;
        }
        self.running = on;
        if !on {
            self.stop.store(true, Ordering::SeqCst);
            self.shared.lock().unwrap().status = Status::Off;
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        self.shared.lock().unwrap().status = Status::Starting;
        let (shared, waker) = (self.shared.clone(), self.waker.clone());
        // the phone, through the Link service: a file it keeps while connected; and once a second the guard's verdict
        {
            let (shared, waker, stop) = (shared.clone(), waker.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut last_received = 0;
                while !stop.load(Ordering::SeqCst) {
                    let mut s = shared.lock().unwrap();
                    if let Some(report) = read_phone_file() {
                        if report.received != last_received {
                            last_received = report.received;
                            if let Some(n) = report.network {
                                s.guard.network(n);
                            }
                            if let Some(g) = report.gnss {
                                s.guard.gnss(g, report.sky, report.skew, now());
                            }
                            s.phone_seen = Some(std::time::Instant::now());
                        }
                    }
                    let changed = settle(&mut s);
                    drop(s);
                    if changed {
                        if let Some(w) = &waker {
                            w.wake();
                        }
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
        }
        std::thread::spawn(move || {
            let wake = || {
                if let Some(w) = &waker {
                    w.wake();
                }
            };
            let result = geoclue(&stop, &mut |fix| {
                let mut s = shared.lock().unwrap();
                s.guard.computer(fix);
                let changed = settle(&mut s);
                drop(s);
                if changed {
                    wake();
                }
            });
            if let Err(why) = result {
                if !stop.load(Ordering::SeqCst) {
                    let mut s = shared.lock().unwrap();
                    // the phone may still answer: only without a fresh fix from it is the state "unavailable"
                    if !s.phone_seen.is_some_and(|t| t.elapsed() < PHONE_FRESH) {
                        s.status = Status::Unavailable(why);
                    }
                    drop(s);
                    wake();
                }
            }
        });
    }

    /// Forget the remembered position (and the one on screen).
    pub fn erase(&mut self) {
        let mut s = self.shared.lock().unwrap();
        s.fix = None;
        s.shown = None;
        s.guard.reset();
        drop(s);
        let _ = std::fs::remove_file(last_path());
    }
}

impl Drop for Locator {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

// ------------------------------------------------------------------------------------------------- the last fix

fn last_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    base.join("memrium/maps/last-position.json")
}

fn load_last() -> Option<Fix> {
    std::fs::read(last_path()).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn save_last(f: &Fix) {
    if let Ok(b) = serde_json::to_vec(f) {
        let _ = net::write_atomic(&last_path(), &b);
    }
}

// ------------------------------------------------------------------------------------------------------- the phone

/// Asks the guard what to show now; keeps a trusted, fresh fix as the remembered one. True when the picture changed.
fn settle(s: &mut Shared) -> bool {
    let shown = s.guard.shown(now());
    if shown == s.shown {
        return false;
    }
    s.shown = shown;
    if let Some(v) = shown {
        s.fix = Some(v.fix);
        s.status = Status::Active;
        if v.alarm == Alarm::Clear && !v.held {
            save_last(&v.fix);
        }
    }
    true
}

/// The phone's newest report, as the Link daemon keeps it.
struct PhoneReport {
    gnss: Option<Fix>,
    network: Option<Fix>,
    sky: Option<Sky>,
    skew: Option<f32>,
    received: u64,
}

/// The phone's newest report and when the daemon received it, if the file is there and fresh. A file from an older
/// daemon (one fix at the top level) is read as a satellite fix.
fn read_phone_file() -> Option<PhoneReport> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    parse_phone(&std::fs::read(dir.join("memrium-link/location.json")).ok()?, now())
}

fn parse_phone(bytes: &[u8], now: u64) -> Option<PhoneReport> {
    #[derive(Deserialize)]
    struct One {
        lat: f64,
        lon: f64,
        acc: f64,
        at: u64,
    }
    #[derive(Deserialize)]
    struct File {
        lat: f64,
        lon: f64,
        acc: f64,
        at: u64,
        received: u64,
        #[serde(default)]
        gnss: Option<One>,
        #[serde(default)]
        network: Option<One>,
        #[serde(default)]
        sky: Option<Sky>,
        #[serde(default)]
        skew: Option<f32>,
    }
    let f: File = serde_json::from_slice(bytes).ok()?;
    if now.saturating_sub(f.received) >= PHONE_FRESH.as_secs() * 2 {
        return None;
    }
    let fix = |o: One, source| Fix { lat: o.lat, lon: o.lon, acc: o.acc, at: o.at, phone: true, source };
    let new = f.gnss.is_some() || f.network.is_some();
    Some(PhoneReport {
        gnss: if new { f.gnss.map(|o| fix(o, Source::Satellites)) } else { Some(fix(One { lat: f.lat, lon: f.lon, acc: f.acc, at: f.at }, Source::Satellites)) },
        network: f.network.map(|o| fix(o, Source::Network)),
        sky: f.sky,
        skew: f.skew,
        received: f.received,
    })
}

// ------------------------------------------------------------------------------------------------------ GeoClue

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

const GC: &str = "org.freedesktop.GeoClue2";

/// "Street" accuracy is the most a desktop without GPS can honestly give; GeoClue gives better if it has it.
const ACCURACY_EXACT: u32 = 8;

/// Listen to GeoClue until `stop`. Calls `got` for each new position. Errors are the reason in words.
fn geoclue(stop: &AtomicBool, got: &mut dyn FnMut(Fix)) -> Result<(), String> {
    let conn = Connection::system().map_err(|e| format!("no system bus: {e}"))?;
    let manager = Proxy::new(&conn, GC, "/org/freedesktop/GeoClue2/Manager", "org.freedesktop.GeoClue2.Manager").map_err(|e| e.to_string())?;
    let client_path: OwnedObjectPath = manager.call("GetClient", &()).map_err(|_| "the location service (GeoClue) is not running".to_string())?;
    let client = Proxy::new(&conn, GC, client_path.as_str(), "org.freedesktop.GeoClue2.Client").map_err(|e| e.to_string())?;
    client.set_property("DesktopId", "memrium_maps").map_err(|e| e.to_string())?;
    client.set_property("RequestedAccuracyLevel", ACCURACY_EXACT).map_err(|e| e.to_string())?;
    client.call_method("Start", &()).map_err(|e| format!("the location service refused: {e}"))?;
    let mut last = (f64::NAN, f64::NAN);
    let mut silent = 0u32;
    while !stop.load(Ordering::SeqCst) {
        let path: Result<OwnedObjectPath, _> = client.get_property("Location");
        if let Ok(p) = path {
            if p.as_str() != "/" {
                let loc = Proxy::new(&conn, GC, p.as_str(), "org.freedesktop.GeoClue2.Location").map_err(|e| e.to_string())?;
                let (lat, lon): (f64, f64) = (loc.get_property("Latitude").unwrap_or(f64::NAN), loc.get_property("Longitude").unwrap_or(f64::NAN));
                let acc: f64 = loc.get_property("Accuracy").unwrap_or(5000.0);
                if lat.is_finite() && lon.is_finite() && (lat, lon) != last {
                    last = (lat, lon);
                    got(Fix { lat, lon, acc, at: now(), phone: false, source: Source::Computer });
                }
            }
        }
        silent += 1;
        if last.0.is_nan() && silent > 40 {
            let _ = client.call_method("Stop", &());
            return Err("the location service gave no position (is it allowed for this program?)".into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = client.call_method("Stop", &());
    Ok(())
}

// ----------------------------------------------------------------------------------------------------- the words

/// Why the satellites are not believed, in words (None when they are).
pub fn warning(alarm: Alarm) -> Option<&'static str> {
    use crate::guard::Sign;
    match alarm {
        Alarm::Clear => None,
        Alarm::Jammed => Some("Satellites jammed"),
        Alarm::Spoofed(Sign::Jump) => Some("Satellites faked: the position jumped"),
        Alarm::Spoofed(Sign::Disagrees) => Some("Satellites faked: Wi-Fi says otherwise"),
        Alarm::Spoofed(Sign::Clock) => Some("Satellites faked: their clock is off"),
        Alarm::Spoofed(Sign::Sky) => Some("Satellites faked: one strong transmitter"),
    }
}

/// Where the shown position comes from, and its doubt.
fn whence(f: &Fix, held: bool) -> String {
    if held {
        let ago = now().saturating_sub(f.at);
        let when = if ago < 90 { format!("{ago} s") } else { format!("{} min", ago / 60) };
        return format!("the last sure position, {when} ago, within {:.0} m", f.acc.max(1.0));
    }
    match f.source {
        Source::Satellites => format!("Phone GPS, within {:.0} m", f.acc.max(1.0)),
        Source::Network => format!("Phone Wi-Fi and towers, within {:.0} m", f.acc.max(1.0)),
        Source::Computer if f.acc >= 1000.0 => format!("About {:.0} km around you (this computer has no GPS; turn on sharing on the phone)", f.acc / 1000.0),
        Source::Computer => format!("Within {:.0} m", f.acc.max(1.0)),
    }
}

/// A line for the settings: what the state is.
pub fn describe(s: &Status, fix: Option<&Fix>, alarm: Alarm, held: bool) -> String {
    match s {
        Status::Off => match fix {
            Some(_) => "Off. The last position is kept on this computer.".into(),
            None => "Off. Nothing is asked of the system.".into(),
        },
        Status::Starting => "Looking for your position...".into(),
        Status::Active => match (fix, warning(alarm)) {
            (Some(f), Some(w)) => format!("{w}. Showing {}", whence(f, held).replacen("Phone", "the phone's", 1)),
            (Some(f), None) => {
                let w = whence(f, held);
                let mut c = w.chars();
                c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(w)
            }
            (None, Some(w)) => format!("{w}. No other source."),
            (None, None) => "Active".into(),
        },
        Status::Unavailable(why) => why.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_follow_the_state() {
        assert!(describe(&Status::Off, None, Alarm::Clear, false).starts_with("Off"));
        let f = Fix { lat: 1.0, lon: 2.0, acc: 30.0, at: 0, phone: false, source: Source::Computer };
        assert_eq!(describe(&Status::Active, Some(&f), Alarm::Clear, false), "Within 30 m");
        let city = Fix { acc: 25_000.0, ..f };
        assert!(describe(&Status::Active, Some(&city), Alarm::Clear, false).starts_with("About 25 km around you"));
        let gps = Fix { phone: true, source: Source::Satellites, ..f };
        assert_eq!(describe(&Status::Active, Some(&gps), Alarm::Clear, false), "Phone GPS, within 30 m");
        let wifi = Fix { phone: true, source: Source::Network, acc: 45.0, ..f };
        assert_eq!(describe(&Status::Active, Some(&wifi), Alarm::Jammed, false), "Satellites jammed. Showing the phone's Wi-Fi and towers, within 45 m");
        let held = Fix { at: now() - 120, ..gps };
        let t = describe(&Status::Active, Some(&held), Alarm::Spoofed(crate::guard::Sign::Jump), true);
        assert!(t.starts_with("Satellites faked: the position jumped. Showing the last sure position, 2 min ago"), "{t}");
    }

    #[test]
    fn the_phone_file_is_read_new_and_old() {
        let n = now();
        let new = format!(r#"{{"lat":50.0,"lon":30.0,"acc":8.0,"at":{n},"received":{n},"source":"phone","gnss":{{"lat":50.0,"lon":30.0,"acc":8.0,"at":{n}}},"network":{{"lat":50.001,"lon":30.0,"acc":40.0,"at":{n}}},"sky":{{"seen":20,"used":11,"cn0":37.5,"spread":4.0}},"skew":-0.5}}"#);
        let r = parse_phone(new.as_bytes(), n).unwrap();
        assert_eq!(r.gnss.unwrap().source, Source::Satellites);
        assert_eq!(r.network.unwrap().acc, 40.0);
        assert_eq!(r.sky.unwrap().used, 11);
        assert_eq!(r.skew, Some(-0.5));
        let jammed = format!(r#"{{"lat":50.0,"lon":30.0,"acc":40.0,"at":{n},"received":{n},"gnss":null,"network":{{"lat":50.0,"lon":30.0,"acc":40.0,"at":{n}}},"sky":null,"skew":null}}"#);
        let r = parse_phone(jammed.as_bytes(), n).unwrap();
        assert!(r.gnss.is_none() && r.network.is_some());
        let old = format!(r#"{{"lat":50.0,"lon":30.0,"acc":8.0,"at":{n},"received":{n},"source":"phone"}}"#);
        assert_eq!(parse_phone(old.as_bytes(), n).unwrap().gnss.unwrap().acc, 8.0);
        assert!(parse_phone(old.as_bytes(), n + 600).is_none());
    }

    #[test]
    fn a_fix_is_written_and_read_back() {
        let f = Fix { lat: 50.45, lon: 30.52, acc: 12.0, at: 5, phone: true, source: Source::Satellites };
        let b = serde_json::to_vec(&f).unwrap();
        assert_eq!(serde_json::from_slice::<Fix>(&b).unwrap(), f);
    }

    #[test]
    fn switching_off_twice_does_nothing() {
        let mut l = Locator::default();
        l.set_enabled(false);
        assert_eq!(l.status(), Status::Off);
    }

    /// Needs a running GeoClue that lets this program ask: `cargo test -- --ignored geoclue_answers`.
    #[test]
    #[ignore]
    fn geoclue_answers() {
        let stop = AtomicBool::new(false);
        let mut n = 0;
        let r = geoclue(&stop, &mut |f| {
            eprintln!("fix {f:?}");
            n += 1;
            stop.store(true, Ordering::SeqCst);
        });
        eprintln!("result {r:?}");
        assert!(r.is_ok() && n == 1, "{r:?}");
    }
}
