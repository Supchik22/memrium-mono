//! The machine's state and controls as the panels show them: volume (PipeWire / WirePlumber), Wi-Fi
//! (NetworkManager), Bluetooth (BlueZ), screen brightness and battery. State is read on a background thread
//! with the usual command-line tools, so the shell never waits on them, and commands run there too.
//! A part the machine does not have (no battery on a desktop, no Wi-Fi card) is simply `None`.

use std::path::Path;
use std::process::Command;
use std::sync::{
    mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    Arc, Mutex,
};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    pub enabled: bool,
    /// the network we are connected to
    pub ssid: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bluetooth {
    pub powered: bool,
    pub connected: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SysInfo {
    /// output volume, 0 .. 1 (above 1 is allowed by PipeWire)
    pub volume: Option<f32>,
    pub muted: bool,
    pub wifi: Option<Wifi>,
    pub bluetooth: Option<Bluetooth>,
    /// 0 .. 1
    pub brightness: Option<f32>,
    /// (percent, charging)
    pub battery: Option<(u8, bool)>,
    /// the machine is fed by a USB-C adapter, which may give less power than its own charger
    pub usb_c: bool,
    /// watts flowing into (charging) or out of (discharging) the battery; `None` when the driver reports no power
    pub power_w: Option<f32>,
    /// how much of its design capacity the battery still holds, percent
    pub health: Option<u8>,
    /// the power profile (`power-saver`, `balanced`, `performance`) and the ones this machine offers
    pub profile: Option<String>,
    pub profiles: Vec<String>,
    /// how the battery is charged (`Standard`, `Fast`, `Long_Life`, as the kernel names them) and the ways it offers
    pub charge: Option<String>,
    pub charge_types: Vec<String>,
    /// whether the default microphone is muted
    pub mic_muted: Option<bool>,
}

/// Something to do to the machine.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    SetVolume(f32),
    ToggleMute,
    SetWifi(bool),
    SetBluetooth(bool),
    SetBrightness(f32),
    SetProfile(String),
    /// one of `SysInfo::charge_types`
    SetCharge(String),
    ToggleMicMute,
    /// a PipeWire node (a device, an app's stream) to this volume; a node to be the default output
    SetNodeVolume(u32, f32),
    SetDefaultSink(u32),
    /// `nmcli` with these arguments (connect, disconnect)
    Net(Vec<String>),
    /// look at everything again now
    Refresh,
}

pub struct SysWatcher {
    shared: Arc<Mutex<SysInfo>>,
    tx: Sender<Cmd>,
    watching: Arc<std::sync::atomic::AtomicBool>,
}

impl SysWatcher {
    pub fn start() -> SysWatcher {
        let shared = Arc::new(Mutex::new(SysInfo::default()));
        let (tx, rx) = channel();
        let s2 = shared.clone();
        let watching = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let w2 = watching.clone();
        std::thread::Builder::new().name("sysctl".into()).spawn(move || worker(s2, rx, w2)).ok();
        SysWatcher { shared, tx, watching }
    }

    /// A panel that shows the machine's state is open (Quick Settings, a flyout, Settings): it is looked at more often.
    /// Opening one looks at once.
    pub fn set_watching(&self, on: bool) {
        let was = self.watching.swap(on, std::sync::atomic::Ordering::Relaxed);
        if on && !was {
            let _ = self.tx.send(Cmd::Refresh);
        }
    }

    pub fn info(&self) -> SysInfo {
        self.shared.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

/// How often the slow (process-spawning) readings are refreshed when nothing asked for them sooner, while a panel that
/// shows them is open, and while none is (the bar's icons then follow a little later: each look starts several programs,
/// which costs battery). Sysfs readings are free and follow every wake-up.
const SLOW: Duration = Duration::from_secs(8);
const SLOW_UNWATCHED: Duration = Duration::from_secs(30);

fn worker(shared: Arc<Mutex<SysInfo>>, rx: Receiver<Cmd>, watching: Arc<std::sync::atomic::AtomicBool>) {
    let mut last_slow = std::time::Instant::now() - SLOW;
    // the profiles the machine offers do not change: asked for once
    let mut profiles: Option<Vec<String>> = None;
    // the first look happens at once, so the panels never show "not available" for a few seconds at start-up
    let mut first = true;
    loop {
        let mut force = false;
        let waited = if first { Err(RecvTimeoutError::Timeout) } else { rx.recv_timeout(Duration::from_secs(3)) };
        first = false;
        match waited {
            Ok(cmd) => {
                // whatever piled up while the last command ran is one batch; of a burst of slider moves only the last
                // value of each matters (each one costs a process), and moving a slider needs no look at Wi-Fi & co
                let mut batch = vec![cmd];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }
                // the same thing set several times: only the last counts (a node's volume is one thing per node)
                let key = |c: &Cmd| match c {
                    Cmd::SetVolume(_) => Some((0, 0)),
                    Cmd::SetBrightness(_) => Some((1, 0)),
                    Cmd::SetNodeVolume(id, _) => Some((2, *id)),
                    _ => None,
                };
                for (i, c) in batch.iter().enumerate() {
                    let stale = key(c).is_some_and(|k| batch[i + 1..].iter().any(|later| key(later) == Some(k)));
                    if !stale {
                        run(c);
                    }
                    force |= !matches!(c, Cmd::SetVolume(_) | Cmd::SetBrightness(_) | Cmd::SetNodeVolume(..));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let mut info = shared.lock().map(|g| g.clone()).unwrap_or_default();
        info.battery = read_battery();
        info.power_w = read_battery_power();
        info.usb_c = read_usb_c(Path::new("/sys/class/power_supply"), Path::new(CHARGER_FILE));
        info.health = read_health();
        match read_charge(Path::new(SUPPLIES)) {
            Some((_, now, all)) => (info.charge, info.charge_types) = (Some(now), all),
            None => (info.charge, info.charge_types) = (None, Vec::new()),
        }
        info.brightness = read_brightness();
        let slow = if watching.load(std::sync::atomic::Ordering::Relaxed) { SLOW } else { SLOW_UNWATCHED };
        if force || last_slow.elapsed() >= slow {
            last_slow = std::time::Instant::now();
            if let Some((v, m)) = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).and_then(|o| parse_volume(&o)) {
                info.volume = Some(v);
                info.muted = m;
            }
            info.mic_muted = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"]).and_then(|o| parse_volume(&o)).map(|(_, m)| m);
            info.profile = run_out("powerprofilesctl", &["get"]).map(|o| o.trim().to_string()).filter(|p| !p.is_empty());
            info.profiles = match (&info.profile, &profiles) {
                (None, _) => Vec::new(),
                (Some(_), Some(p)) => p.clone(),
                (Some(_), None) => {
                    let p = run_out("powerprofilesctl", &["list"]).map(|o| parse_profiles(&o)).unwrap_or_default();
                    if !p.is_empty() {
                        profiles = Some(p.clone());
                    }
                    p
                }
            };
            info.wifi = read_wifi();
            info.bluetooth = read_bluetooth();
        }
        if let Ok(mut g) = shared.lock() {
            *g = info;
        }
    }
}

fn run_out(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

fn run(cmd: &Cmd) {
    let quiet = |program: &str, args: &[&str]| {
        let _ = Command::new(program).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    };
    match cmd {
        Cmd::SetVolume(v) => quiet("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", v.clamp(0.0, 1.5))]),
        Cmd::ToggleMute => quiet("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]),
        Cmd::SetWifi(on) => quiet("nmcli", &["radio", "wifi", if *on { "on" } else { "off" }]),
        Cmd::SetBluetooth(on) => {
            // blocked (airplane mode, or left off by another desktop), the adapter refuses to be switched on
            if *on {
                quiet("rfkill", &["unblock", "bluetooth"]);
                std::thread::sleep(Duration::from_millis(500));
            }
            quiet("bluetoothctl", &["power", if *on { "on" } else { "off" }]);
        }
        Cmd::SetBrightness(v) => {
            if let Some((dev, max)) = backlight() {
                let value = ((v.clamp(0.02, 1.0)) * max as f32).round() as u32;
                // the login manager may set it without root rights
                quiet("busctl", &["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", &dev, &value.to_string()]);
            }
        }
        Cmd::SetProfile(name) => quiet("powerprofilesctl", &["set", name]),
        Cmd::SetCharge(kind) => set_charge(Path::new(SUPPLIES), kind),
        Cmd::ToggleMicMute => quiet("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]),
        Cmd::SetNodeVolume(id, v) => quiet("wpctl", &["set-volume", &id.to_string(), &format!("{:.2}", v.clamp(0.0, 1.5))]),
        Cmd::SetDefaultSink(id) => quiet("wpctl", &["set-default", &id.to_string()]),
        Cmd::Net(args) => quiet("nmcli", &args.iter().map(String::as_str).collect::<Vec<_>>()),
        Cmd::Refresh => {}
    }
}

/// The profile names of `powerprofilesctl list`: lines like `* balanced:` and `  power-saver:` (the star marks the active one).
pub fn parse_profiles(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let l = l.trim_start_matches(['*', ' ']);
            let name = l.strip_suffix(':')?;
            (!name.contains(' ') && !name.is_empty() && l.len() < 24 && !l.starts_with(char::is_whitespace)).then(|| name.to_string())
        })
        .collect()
}

/// Full capacity against design capacity of the first battery, in percent.
fn read_health() -> Option<u8> {
    for entry in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = entry.path();
        if std::fs::read_to_string(p.join("type")).ok()?.trim() != "Battery" {
            continue;
        }
        for (now, design) in [("energy_full", "energy_full_design"), ("charge_full", "charge_full_design")] {
            if let (Some(a), Some(b)) = (read_num(&p.join(now)), read_num(&p.join(design))) {
                if b > 0 {
                    return Some((a as f32 / b as f32 * 100.0).round().clamp(0.0, 100.0) as u8);
                }
            }
        }
    }
    None
}

const SUPPLIES: &str = "/sys/class/power_supply";

/// The `charge_types` file of the first battery that has one: (path, the type in use, all types). The kernel writes
/// them on one line with the one in use in brackets: `[Fast] Standard Long_Life`.
fn read_charge(supplies: &Path) -> Option<(std::path::PathBuf, String, Vec<String>)> {
    std::fs::read_dir(supplies).ok()?.flatten().find_map(|e| {
        let file = e.path().join("charge_types");
        let (now, all) = parse_charge_types(&std::fs::read_to_string(&file).ok()?)?;
        Some((file, now, all))
    })
}

pub fn parse_charge_types(line: &str) -> Option<(String, Vec<String>)> {
    let mut now = None;
    let all: Vec<String> = line
        .split_whitespace()
        .map(|w| match w.strip_prefix('[').and_then(|w| w.strip_suffix(']')) {
            Some(w) => {
                now = Some(w.to_string());
                w.to_string()
            }
            None => w.to_string(),
        })
        .collect();
    Some((now?, all))
}

/// What a charging type is called on screen.
pub fn charge_label(kind: &str) -> &'static str {
    match kind {
        "Long_Life" => "Long life",
        "Fast" => "Rapid",
        "Standard" => "Standard",
        _ => "Other",
    }
}

/// One line saying what a charging type does.
pub fn charge_note(kind: &str) -> &'static str {
    match kind {
        "Long_Life" => "Stops charging before full: the battery ages more slowly.",
        "Fast" => "Charges as quickly as it can: more heat and wear.",
        _ => "Charges to full at the normal rate.",
    }
}

/// The types in the order they are offered: the one that spares the battery first, then normal, then rapid.
pub fn charge_order(all: &[String]) -> Vec<String> {
    let mut v: Vec<String> = all.to_vec();
    v.sort_by_key(|k| match k.as_str() {
        "Long_Life" => 0,
        "Standard" => 1,
        "Fast" => 2,
        _ => 3,
    });
    v
}

/// The kernel's file belongs to root. In turn: write it (when the system lets this user), start the unit of the Memrium
/// NixOS module (allowed without a password to the person at the seat), or ask for the administrator's password. On its
/// own thread: the password dialog may stay open for a long time.
fn set_charge(supplies: &Path, kind: &str) {
    let Some((file, now, all)) = read_charge(supplies) else { return };
    if now == kind || !all.iter().any(|k| k == kind) {
        return;
    }
    if std::fs::write(&file, kind).is_ok() {
        return;
    }
    let kind = kind.to_string();
    let _ = std::thread::Builder::new().name("charge".into()).spawn(move || {
        let ran = |c: &mut Command| c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        let unit = format!("memrium-charge-{}.service", kind.to_ascii_lowercase().replace('_', "-"));
        if ran(Command::new("systemctl").args(["--no-ask-password", "start", &unit])) {
            return;
        }
        // (`kind` is one of the words the kernel itself listed)
        if !ran(Command::new("pkexec").args(["/bin/sh", "-c", "printf %s \"$1\" > \"$2\"", "sh", &kind]).arg(&file)) {
            eprintln!("battery: the charging type was not changed to {kind}");
        }
    });
}

/// `Volume: 0.45` or `Volume: 0.45 [MUTED]`
pub fn parse_volume(out: &str) -> Option<(f32, bool)> {
    let rest = out.trim().strip_prefix("Volume:")?;
    let v: f32 = rest.split_whitespace().next()?.parse().ok()?;
    Some((v, rest.contains("[MUTED]")))
}

/// Lines of `nmcli -t -f ACTIVE,SSID device wifi`: the connected network, if any (`\:` escapes a colon in a name).
pub fn parse_active_ssid(out: &str) -> Option<String> {
    out.lines().find_map(|l| l.strip_prefix("yes:").map(|s| s.replace("\\:", ":"))).filter(|s| !s.is_empty())
}

fn read_wifi() -> Option<Wifi> {
    let devices = run_out("nmcli", &["-t", "-f", "TYPE", "device"])?;
    if !devices.lines().any(|l| l.trim() == "wifi") {
        return None;
    }
    let enabled = run_out("nmcli", &["radio", "wifi"])?.trim() == "enabled";
    // (`--rescan no`: listing the networks otherwise makes the card scan the air when its last scan is half a minute old,
    // which costs power every time we look)
    let ssid = if enabled { run_out("nmcli", &["-t", "-f", "ACTIVE,SSID", "device", "wifi", "list", "--rescan", "no"]).and_then(|o| parse_active_ssid(&o)) } else { None };
    Some(Wifi { enabled, ssid })
}

/// `bluetoothctl show` has a `Powered: yes` line when there is an adapter.
pub fn parse_powered(out: &str) -> Option<bool> {
    out.lines().find_map(|l| l.trim().strip_prefix("Powered:").map(|v| v.trim() == "yes"))
}

fn read_bluetooth() -> Option<Bluetooth> {
    let powered = parse_powered(&run_out("bluetoothctl", &["show"])?)?;
    let connected = if powered { run_out("bluetoothctl", &["devices", "Connected"]).map(|o| o.lines().filter(|l| l.starts_with("Device ")).count()).unwrap_or(0) } else { 0 };
    Some(Bluetooth { powered, connected })
}

fn read_num(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Battery power in watts: `power_now` (µW), or current x voltage when the driver gives those instead.
fn read_battery_power() -> Option<f32> {
    for entry in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = entry.path();
        if std::fs::read_to_string(p.join("type")).ok()?.trim() != "Battery" {
            continue;
        }
        let num = |n: &str| std::fs::read_to_string(p.join(n)).ok()?.trim().parse::<f64>().ok();
        let micro_w = match num("power_now") {
            Some(w) if w > 0.0 => w,
            _ => num("current_now").zip(num("voltage_now")).map_or(0.0, |(i, v)| i * v / 1e6),
        };
        return (micro_w > 0.0).then(|| (micro_w / 1e6) as f32);
    }
    None
}

fn read_battery() -> Option<(u8, bool)> {
    for entry in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = entry.path();
        if std::fs::read_to_string(p.join("type")).ok()?.trim() != "Battery" {
            continue;
        }
        let percent = read_num(&p.join("capacity"))?.min(100) as u8;
        let status = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        return Some((percent, matches!(status.trim(), "Charging" | "Full")));
    }
    None
}

/// Written by a root helper on machines whose firmware hides the USB-C charger behind a plain `Mains` supply (Lenovo LOQ:
/// EC bit TCAD); holds `usb-c` or `mains`.
pub const CHARGER_FILE: &str = "/run/memrium/charger";

/// Whether a USB-C adapter feeds the machine: the helper's file when there is one, otherwise an online USB supply of the
/// system (UCSI/PD ports), not a device's own battery.
pub fn read_usb_c(supplies: &Path, charger_file: &Path) -> bool {
    if let Ok(s) = std::fs::read_to_string(charger_file) {
        return s.trim() == "usb-c";
    }
    let Ok(dir) = std::fs::read_dir(supplies) else { return false };
    dir.flatten().any(|e| {
        let p = e.path();
        let read = |f: &str| std::fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
        read("type") == "USB" && read("online") == "1" && read("scope") != "Device"
    })
}

/// (device name, max brightness) of the first backlight
fn backlight() -> Option<(String, u32)> {
    let entry = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next()?;
    let max = read_num(&entry.path().join("max_brightness"))?;
    (max > 0).then(|| (entry.file_name().to_string_lossy().to_string(), max))
}

fn read_brightness() -> Option<f32> {
    let entry = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next()?;
    let max = read_num(&entry.path().join("max_brightness"))? as f32;
    let now = read_num(&entry.path().join("brightness"))? as f32;
    (max > 0.0).then(|| (now / max).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usb_c_charger_is_seen_from_the_helper_file_or_an_online_usb_supply() {
        let dir = std::env::temp_dir().join(format!("memrium-usbc-{}", std::process::id()));
        let port = dir.join("ucsi-source-psy-USBC000:001");
        std::fs::create_dir_all(&port).unwrap();
        std::fs::write(port.join("type"), "USB\n").unwrap();
        std::fs::write(port.join("online"), "0\n").unwrap();
        let file = dir.join("charger");
        assert!(!read_usb_c(&dir, &file), "an idle port is not a charger");
        std::fs::write(port.join("online"), "1\n").unwrap();
        assert!(read_usb_c(&dir, &file));
        std::fs::write(&file, "mains\n").unwrap();
        assert!(!read_usb_c(&dir, &file), "the helper's word wins");
        std::fs::write(&file, "usb-c\n").unwrap();
        std::fs::write(port.join("online"), "0\n").unwrap();
        assert!(read_usb_c(&dir, &file));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_profiles_are_read_from_the_list() {
        let out = "  performance:\n    CpuDriver: amd\n\n* balanced:\n    CpuDriver: amd\n\n  power-saver:\n    CpuDriver: amd\n";
        assert_eq!(parse_profiles(out), vec!["performance", "balanced", "power-saver"]);
    }

    #[test]
    fn volume_lines() {
        assert_eq!(parse_volume("Volume: 0.45\n"), Some((0.45, false)));
        assert_eq!(parse_volume("Volume: 1.00 [MUTED]\n"), Some((1.0, true)));
        assert_eq!(parse_volume("Could not connect"), None);
    }

    #[test]
    fn the_connected_network_is_found() {
        assert_eq!(parse_active_ssid("no:Cafe\nyes:Home\\:5G\nno:Other\n"), Some("Home:5G".into()));
        assert_eq!(parse_active_ssid("no:Cafe\n"), None);
        assert_eq!(parse_active_ssid("yes:\n"), None);
    }

    #[test]
    fn charging_types() {
        let (now, all) = parse_charge_types("[Fast] Standard Long_Life\n").unwrap();
        assert_eq!((now.as_str(), all.len()), ("Fast", 3));
        assert_eq!(charge_order(&all), ["Long_Life", "Standard", "Fast"]);
        assert_eq!(parse_charge_types("Fast Standard"), None);
    }

    #[test]
    fn charging_type_is_written_only_when_offered() {
        let dir = std::env::temp_dir().join(format!("memrium-charge-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("BAT0")).unwrap();
        let file = dir.join("BAT0/charge_types");
        std::fs::write(&file, "[Fast] Standard Long_Life").unwrap();
        set_charge(&dir, "Nonsense");
        set_charge(&dir, "Fast");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[Fast] Standard Long_Life");
        set_charge(&dir, "Long_Life");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "Long_Life");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bluetooth_power() {
        assert_eq!(parse_powered("Controller AA:BB\n\tPowered: yes\n\tDiscoverable: no\n"), Some(true));
        assert_eq!(parse_powered("Controller AA:BB\n\tPowered: no\n"), Some(false));
        assert_eq!(parse_powered("No default controller available\n"), None);
    }
}
