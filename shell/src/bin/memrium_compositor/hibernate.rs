//! Putting one program to sleep: "Hibernate" in the Dock's menu. All of its processes are gathered into a cgroup of
//! their own, frozen (`cgroup.freeze`), and the kernel is asked to take their memory away to swap (`memory.reclaim`).
//! Its windows stay on screen with their last picture, dimmed; raising one wakes the program.
//!
//! While it sleeps nothing may be sent to it that comes often (frame callbacks, pointer events, keys): it reads nothing,
//! and the connection of a client that never reads fills up.

use crate::role::Role;
use crate::state::State;
use memrium_de::appscope::{self, cgroup_of};
use smithay::reexports::wayland_server::{backend::ClientId, protocol::wl_surface::WlSurface, Resource};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// the scopes made here are named `memrium-hib-<compositor pid>-<n>.scope`
const UNIT: &str = "memrium-hib-";
/// what one write to `memory.reclaim` asks for (a write is not interruptible by a wake, so not too much)
const CHUNK: u64 = 256 << 20;
/// time for the program to take in that it lost the keyboard before it is frozen
const SETTLE: Duration = Duration::from_millis(200);
/// processes that serve others: never frozen, wherever they hang in the tree
const SHARED: [&str; 9] = ["Xwayland", "systemd", "dbus-daemon", "dbus-broker", "pipewire", "pipewire-pulse", "wireplumber", "gpg-agent", "ssh-agent"];

#[derive(Default)]
struct Ctl {
    woken: bool,
    cgroup: Option<PathBuf>,
    /// the note of it on disk (`record`)
    record: Option<PathBuf>,
}

enum Msg {
    Frozen,
    /// it sleeps, but it was not started by the desktop: its memory stays
    FrozenOnly,
    Freed(u64),
    Failed(String),
}

enum Place {
    /// a cgroup that holds this program alone already; whether its memory is charged there
    Existing(PathBuf, bool),
    /// a new scope of the user's systemd for these processes: enough to freeze them, but their memory stays charged
    /// where they took it, out of reach
    Scope { unit: String, pids: Vec<u32> },
}

struct Sleeper {
    key: String,
    name: String,
    wins: HashSet<u64>,
    /// its Wayland connections (popups are found by them); an X11 program has none of its own
    clients: Vec<ClientId>,
    ctl: Arc<Mutex<Ctl>>,
    rx: Receiver<Msg>,
}

impl Sleeper {
    /// Thaw it, or keep the worker from freezing it.
    fn wake(&self) {
        let mut c = self.ctl.lock().unwrap_or_else(|e| e.into_inner());
        c.woken = true;
        if let Some(cg) = &c.cgroup {
            if let Err(e) = std::fs::write(cg.join("cgroup.freeze"), "0") {
                eprintln!("hibernate: could not thaw {}: {e}", cg.display());
            }
        }
        if let Some(r) = c.record.take() {
            let _ = std::fs::remove_file(r);
        }
    }
}

pub struct Hibernation {
    asleep: Vec<Sleeper>,
    serial: u32,
}

impl Hibernation {
    pub fn new() -> Hibernation {
        thaw_orphans();
        Hibernation { asleep: Vec::new(), serial: 0 }
    }
}

/// The desktop ends: nothing stays frozen behind it.
impl Drop for Hibernation {
    fn drop(&mut self) {
        for s in &self.asleep {
            s.wake();
        }
    }
}

fn records() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| Path::new(&d).join("memrium-hibernated"))
}

/// Note a frozen cgroup on disk, under our pid, for a later start to thaw should we die without doing it.
fn record(cg: &Path, serial: u32) -> Option<PathBuf> {
    let dir = records()?;
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("{}-{serial}", std::process::id()));
    std::fs::write(&file, cg.as_os_str().as_encoded_bytes()).ok()?;
    Some(file)
}

/// Thaw what a compositor that crashed (or was killed) left frozen.
fn thaw_orphans() {
    let Some(entries) = records().and_then(|d| std::fs::read_dir(d).ok()) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(owner) = name.split('-').next().and_then(|p| p.parse::<u32>().ok()) else { continue };
        if Path::new(&format!("/proc/{owner}")).exists() {
            continue;
        }
        if let Ok(cg) = std::fs::read_to_string(e.path()) {
            let _ = std::fs::write(Path::new(&cg).join("cgroup.freeze"), "0");
        }
        let _ = std::fs::remove_file(e.path());
    }
}

// ------------------------------------------------------------ which processes are the program

#[derive(Clone, Debug)]
struct Proc {
    pid: u32,
    ppid: u32,
    pgrp: u32,
    uid: u32,
    comm: String,
}

/// `pid (comm) state ppid pgrp ...`; the name may hold spaces and brackets.
fn parse_stat(stat: &str, uid: u32) -> Option<Proc> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let pid = stat[..open].trim().parse().ok()?;
    let mut rest = stat[close + 1..].split_whitespace().skip(1);
    let ppid = rest.next()?.parse().ok()?;
    let pgrp = rest.next()?.parse().ok()?;
    Some(Proc { pid, ppid, pgrp, uid, comm: stat[open + 1..close].to_string() })
}

fn processes() -> HashMap<u32, Proc> {
    use std::os::unix::fs::MetadataExt;
    let mut out = HashMap::new();
    let Ok(dir) = std::fs::read_dir("/proc") else { return out };
    for e in dir.flatten() {
        if e.file_name().to_string_lossy().parse::<u32>().is_err() {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if let Some(p) = std::fs::read_to_string(e.path().join("stat")).ok().and_then(|s| parse_stat(&s, meta.uid())) {
            out.insert(p.pid, p);
        }
    }
    out
}

/// `me` and every process it hangs from.
fn ancestors(procs: &HashMap<u32, Proc>, me: u32) -> HashSet<u32> {
    let mut above = HashSet::new();
    let mut at = me;
    while procs.contains_key(&at) && above.insert(at) {
        at = procs[&at].ppid;
    }
    above
}

/// The processes of a program whose windows belong to `roots`: those, the rest of their process groups and everything
/// they started. Never the compositor or what it hangs from, a shared service, or a process that has windows of another
/// program (`foreign`) with what that one started.
fn members(procs: &HashMap<u32, Proc>, roots: &[u32], foreign: &HashSet<u32>, me: u32, uid: u32) -> Result<Vec<u32>, String> {
    let above = ancestors(procs, me);
    let groups_above: HashSet<u32> = above.iter().filter_map(|p| procs.get(p)).map(|p| p.pgrp).collect();
    let allowed = |p: &Proc| p.pid > 1 && p.uid == uid && !above.contains(&p.pid) && !foreign.contains(&p.pid) && !SHARED.contains(&p.comm.as_str());
    let mut set: HashSet<u32> = HashSet::new();
    for r in roots {
        if foreign.contains(r) {
            return Err("it shares its process with another program's window".into());
        }
        let Some(p) = procs.get(r) else { return Err("its process is gone".into()) };
        if !allowed(p) {
            return Err(format!("{} cannot be frozen", p.comm));
        }
        set.insert(*r);
        // the group the Dock (or a terminal's shell) started it in
        if !groups_above.contains(&p.pgrp) && procs.get(&p.pgrp).is_some_and(allowed) {
            set.extend(procs.values().filter(|q| q.pgrp == p.pgrp && allowed(q)).map(|q| q.pid));
        }
    }
    loop {
        let more: Vec<u32> = procs.values().filter(|p| !set.contains(&p.pid) && set.contains(&p.ppid) && allowed(p)).map(|p| p.pid).collect();
        if more.is_empty() {
            break;
        }
        set.extend(more);
    }
    let mut out: Vec<u32> = set.into_iter().collect();
    out.sort_unstable();
    Ok(out)
}

fn pids_in(cg: &Path) -> Vec<u32> {
    std::fs::read_to_string(cg.join("cgroup.procs")).map(|s| s.lines().filter_map(|l| l.parse().ok()).collect()).unwrap_or_default()
}

/// The cgroup the program has to itself already (the scope made when it was started, Flatpak's, a launcher's such as
/// Steam's `app-steam-app<id>-<pid>.scope`, or one made here before): one we may freeze, with nobody else in it.
/// Besides the program it may hold the helpers it was started through (Steam's `reaper`, the runtime's wrappers): those
/// above it in the same cgroup, and what they started. The flag says whether its memory is charged there, so that it can
/// be pushed out: not in a scope made here, where the program was moved when already running.
fn own_cgroup(roots: &[u32], program: &[u32], procs: &HashMap<u32, Proc>, may_take: impl Fn(&Proc) -> bool) -> Option<(PathBuf, bool)> {
    let cg = cgroup_of(*roots.first()?)?;
    let inside: HashSet<u32> = pids_in(&cg).into_iter().collect();
    let helpers = launch_helpers(roots, &inside, procs);
    // (one started or gone since the processes were listed does not make it somebody else's)
    let ours = |p: &u32| {
        if program.contains(p) {
            return true;
        }
        match procs.get(p) {
            Some(q) => helpers.contains(p) && may_take(q),
            None => std::fs::read_to_string(format!("/proc/{p}/stat")).map_or(true, |s| parse_stat(&s, 0).is_some_and(|q| program.contains(&q.ppid) || helpers.contains(&q.ppid))),
        }
    };
    // all of the program in it, and nobody else: a part left outside would go on running
    let alone = roots.iter().all(|r| inside.contains(r)) && inside.iter().all(ours) && program.iter().all(|p| inside.contains(p) || !Path::new(&format!("/proc/{p}")).exists());
    let charged = !cg.file_name().is_some_and(|n| n.to_string_lossy().starts_with(UNIT));
    (alone && std::fs::OpenOptions::new().write(true).open(cg.join("cgroup.freeze")).is_ok()).then_some((cg, charged))
}

/// The processes of `inside` (one cgroup) that a program was started through: its parents up to where the cgroup
/// begins, and everything else those started there (a runtime's `wineserver`, a second wrapper). Never a Steam client
/// itself, which may sit in one cgroup with its game when nobody made a scope for it: that one serves the tray.
fn launch_helpers(roots: &[u32], inside: &HashSet<u32>, procs: &HashMap<u32, Proc>) -> HashSet<u32> {
    let mut out = HashSet::new();
    for r in roots {
        let mut at = procs.get(r).map(|p| p.ppid);
        while let Some(pid) = at.filter(|p| inside.contains(p) && !out.contains(p)) {
            let Some(p) = procs.get(&pid) else { break };
            if p.comm == "steam" || p.comm == "steamwebhelper" {
                return HashSet::new();
            }
            out.insert(pid);
            at = Some(p.ppid);
        }
    }
    loop {
        let more: Vec<u32> = inside.iter().filter(|p| !out.contains(p) && procs.get(p).is_some_and(|q| out.contains(&q.ppid))).copied().collect();
        if more.is_empty() {
            break;
        }
        out.extend(more);
    }
    out
}

// ------------------------------------------------------------ the worker

fn memory_of(cg: &Path) -> Option<u64> {
    std::fs::read_to_string(cg.join("memory.current")).ok()?.trim().parse().ok()
}

fn is_frozen(cg: &Path) -> bool {
    std::fs::read_to_string(cg.join("cgroup.events")).is_ok_and(|s| s.lines().any(|l| l == "frozen 1"))
}

fn put_to_sleep(place: Place, serial: u32, ctl: &Mutex<Ctl>, tx: &Sender<Msg>) -> Result<(), String> {
    let woken = || ctl.lock().unwrap_or_else(|e| e.into_inner()).woken;
    let (cg, charged) = match place {
        Place::Existing(cg, charged) => (cg, charged),
        Place::Scope { unit, pids } => (appscope::start(&unit, &pids)?, false),
    };
    std::thread::sleep(SETTLE);
    {
        // under the lock: a wake comes either before (and nothing is frozen) or after (and thaws)
        let mut c = ctl.lock().unwrap_or_else(|e| e.into_inner());
        if c.woken {
            return Ok(());
        }
        std::fs::write(cg.join("cgroup.freeze"), "1").map_err(|e| format!("cgroup.freeze: {e}"))?;
        c.cgroup = Some(cg.clone());
        c.record = record(&cg, serial);
    }
    // a process stuck in the kernel (a dead network disk) may take its time
    let until = Instant::now() + Duration::from_secs(5);
    while !is_frozen(&cg) && !woken() {
        if Instant::now() > until {
            let _ = std::fs::write(cg.join("cgroup.freeze"), "0");
            return Err("it would not freeze".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = tx.send(Msg::Frozen);
    // frozen is already worth something: without its memory charged here that is all
    let Some(before) = memory_of(&cg).filter(|_| charged) else {
        let _ = tx.send(Msg::FrozenOnly);
        return Ok(());
    };
    let mut stalls = 0;
    while !woken() && stalls < 3 {
        let Some(now) = memory_of(&cg) else { break };
        if now < 16 << 20 {
            break;
        }
        // an error means less than asked was found; what was found stays freed
        let all = std::fs::write(cg.join("memory.reclaim"), now.min(CHUNK).to_string()).is_ok();
        let after = memory_of(&cg).unwrap_or(now);
        stalls = if all || now.saturating_sub(after) > 4 << 20 { 0 } else { stalls + 1 };
        if now.saturating_sub(after) < 1 << 20 {
            stalls += 1;
        }
    }
    if !woken() {
        let _ = tx.send(Msg::Freed(before.saturating_sub(memory_of(&cg).unwrap_or(before))));
    }
    Ok(())
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else {
        format!("{} MB", bytes >> 20)
    }
}

// ------------------------------------------------------------ the compositor's side

impl State {
    /// Is this window of a sleeping program?
    pub fn asleep(&self, id: u64) -> bool {
        self.hib.asleep.iter().any(|s| s.wins.contains(&id))
    }

    pub fn app_asleep(&self, key: &str) -> bool {
        self.hib.asleep.iter().any(|s| s.key == key)
    }

    pub fn sleeping_windows(&self) -> HashSet<u64> {
        self.hib.asleep.iter().flat_map(|s| s.wins.iter().copied()).collect()
    }

    /// Is this toplevel or popup of a sleeping program?
    pub fn surface_asleep(&self, root: &WlSurface) -> bool {
        if self.hib.asleep.is_empty() {
            return false;
        }
        if let Some(i) = self.win_index(root) {
            return self.asleep(self.wins[i].id);
        }
        root.client().is_some_and(|c| self.hib.asleep.iter().any(|s| s.clients.contains(&c.id())))
    }

    fn window_pid(&self, role: &Role) -> Option<u32> {
        match role {
            Role::Xdg(t) => t.wl_surface().client()?.get_credentials(&self.dh).ok().map(|c| c.pid as u32),
            Role::X11(x) => x.pid(),
        }
    }

    /// Put the program with the Dock key `key` to sleep.
    pub fn hibernate(&mut self, key: &str) {
        if self.app_asleep(key) {
            return;
        }
        let mine: Vec<usize> = (0..self.wins.len()).filter(|&i| !self.wins[i].or && self.wins[i].mapped && self.key_of(&self.wins[i]) == key).collect();
        let Some(&first) = mine.first() else { return };
        let name = self.apps.iter().find(|a| a.id == key).map(|a| a.name.clone()).unwrap_or_else(|| self.wins[first].app_id.clone());
        let mut roots: Vec<u32> = Vec::new();
        let mut clients: Vec<ClientId> = Vec::new();
        for &i in &mine {
            let Some(pid) = self.window_pid(&self.wins[i].role) else {
                self.sleep_notice(format!("Cannot hibernate {name}: its process is unknown"));
                return;
            };
            roots.push(pid);
            if let Role::Xdg(t) = &self.wins[i].role {
                clients.extend(t.wl_surface().client().map(|c| c.id()));
            }
        }
        roots.sort_unstable();
        roots.dedup();
        let ids: HashSet<u64> = mine.iter().map(|&i| self.wins[i].id).collect();
        let foreign: HashSet<u32> = self.wins.iter().filter(|w| !ids.contains(&w.id) && (!w.or || w.desk)).filter_map(|w| self.window_pid(&w.role)).collect();
        let me = std::process::id();
        // also checks the roots where the program has a cgroup already
        let procs = processes();
        let uid = unsafe { libc::getuid() };
        let pids = match members(&procs, &roots, &foreign, me, uid) {
            Ok(p) => p,
            Err(why) => {
                self.sleep_notice(format!("Cannot hibernate {name}: {why}"));
                return;
            }
        };
        self.hib.serial += 1;
        let serial = self.hib.serial;
        let above = ancestors(&procs, me);
        let may_take = |p: &Proc| p.pid > 1 && p.uid == uid && !above.contains(&p.pid) && !foreign.contains(&p.pid) && !SHARED.contains(&p.comm.as_str());
        let place = match own_cgroup(&roots, &pids, &procs, may_take) {
            Some((cg, charged)) => Place::Existing(cg, charged),
            None => Place::Scope { unit: format!("{UNIT}{me}-{serial}.scope"), pids },
        };
        // what it copied is read from it at paste time: offer our own copy of it instead
        self.clip_take_over(&ids);
        for p in &self.popups {
            if p.surface.wl_surface().client().is_some_and(|c| clients.contains(&c.id())) {
                p.surface.send_popup_done();
            }
        }
        let ctl = Arc::new(Mutex::new(Ctl::default()));
        let (tx, rx) = channel();
        let theirs = ctl.clone();
        std::thread::spawn(move || {
            if let Err(why) = put_to_sleep(place, serial, &theirs, &tx) {
                let _ = tx.send(Msg::Failed(why));
            }
        });
        self.hib.asleep.push(Sleeper { key: key.to_string(), name, wins: ids, clients, ctl, rx });
        // the keyboard goes elsewhere while it still listens
        self.apply_focus();
        self.invalidate();
    }

    pub fn wake_app(&mut self, key: &str) {
        self.wake_where(|s| s.key == key);
    }

    pub fn wake_window(&mut self, id: u64) {
        self.wake_where(|s| s.wins.contains(&id));
    }

    /// Does not touch the focus: the callers raise or focus what they want.
    fn wake_where(&mut self, which: impl Fn(&Sleeper) -> bool) {
        let before = self.hib.asleep.len();
        self.hib.asleep.retain(|s| {
            let gone = which(s);
            if gone {
                s.wake();
            }
            !gone
        });
        if self.hib.asleep.len() != before {
            self.invalidate();
        }
    }

    pub fn hibernate_tick(&mut self) {
        if self.hib.asleep.is_empty() {
            return;
        }
        let mut notes = Vec::new();
        let mut failed = Vec::new();
        for s in &self.hib.asleep {
            while let Ok(m) = s.rx.try_recv() {
                match m {
                    Msg::Frozen => eprintln!("hibernate: {} is frozen", s.name),
                    Msg::FrozenOnly => notes.push(format!("{} is frozen · its memory stays (not started from the desktop)", s.name)),
                    Msg::Freed(n) => {
                        eprintln!("hibernate: {} freed {}", s.name, size(n));
                        notes.push(if n < 1 << 20 { format!("{} is frozen · nothing went to swap", s.name) } else { format!("{} is hibernating · {} freed", s.name, size(n)) });
                    }
                    Msg::Failed(why) => {
                        eprintln!("hibernate: {}: {why}", s.name);
                        notes.push(format!("Cannot hibernate {}: {why}", s.name));
                        failed.push(s.key.clone());
                    }
                }
            }
        }
        // killed from outside (a frozen process can be): its windows go, and the entry with them
        let alive: HashSet<u64> = self.wins.iter().map(|w| w.id).collect();
        self.wake_where(|s| failed.contains(&s.key) || !s.wins.iter().any(|id| alive.contains(id)));
        if !failed.is_empty() {
            self.apply_focus();
        }
        if let Some(n) = notes.pop() {
            self.sleep_notice(n);
        }
    }

    fn sleep_notice(&mut self, text: String) {
        self.shot_notice = Some((text, 2.6));
        self.invalidate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(u32, u32, u32, &str)]) -> HashMap<u32, Proc> {
        rows.iter().map(|&(pid, ppid, pgrp, comm)| (pid, Proc { pid, ppid, pgrp, uid: 1000, comm: comm.into() })).collect()
    }

    #[test]
    fn a_name_with_spaces_and_brackets_is_read() {
        let p = parse_stat("42 (Web (Content) x) S 7 40 40 0 -1", 1000).unwrap();
        assert_eq!((p.pid, p.ppid, p.pgrp, p.comm.as_str()), (42, 7, 40, "Web (Content) x"));
    }

    #[test]
    fn a_program_is_its_group_and_its_children_but_not_shared_services_or_other_programs() {
        // 10 compositor; 20 browser (own group); 21, 22 its children; 23 reparented, same group; 24 gpg-agent;
        // 30 a viewer the browser started (has a window of its own), 31 its child
        let t = table(&[(1, 0, 1, "systemd"), (5, 1, 5, "session"), (10, 5, 5, "memrium_comp"), (20, 10, 20, "browser"), (21, 20, 20, "tab"), (22, 21, 99, "gpu"), (23, 1, 20, "helper"), (24, 20, 20, "gpg-agent"), (30, 20, 30, "viewer"), (31, 30, 30, "worker")]);
        let foreign = HashSet::from([30]);
        assert_eq!(members(&t, &[20], &foreign, 10, 1000).unwrap(), vec![20, 21, 22, 23]);
        // the viewer alone: not the browser that started it
        assert_eq!(members(&t, &[30], &HashSet::from([20]), 10, 1000).unwrap(), vec![30, 31]);
    }

    #[test]
    fn a_game_is_taken_with_the_helpers_it_was_started_through_but_never_with_steam() {
        // Steam's own scope for a game: 100 steam (outside), 101 reaper, 102 wrapper, 103 the game, 104 wineserver
        // started by the wrapper, 105 a child of the game
        let t = table(&[(100, 1, 100, "steam"), (101, 100, 101, "reaper"), (102, 101, 101, "wrapper"), (103, 102, 101, "Stardew Valley"), (104, 102, 101, "wineserver"), (105, 103, 101, "worker")]);
        let inside: HashSet<u32> = [101, 102, 103, 104, 105].into();
        assert_eq!(launch_helpers(&[103], &inside, &t), HashSet::from([101, 102, 103, 104, 105]));
        // no scope for the game: it shares one with the Steam client, which is never frozen with it
        let inside: HashSet<u32> = [100, 101, 102, 103, 104, 105].into();
        assert!(launch_helpers(&[103], &inside, &t).is_empty());
    }

    #[test]
    fn the_compositor_its_group_and_shared_processes_are_never_taken() {
        // 40 was started without a group of its own: it is in the compositor's
        let t = table(&[(5, 1, 5, "session"), (10, 5, 5, "memrium_comp"), (40, 10, 5, "tool"), (41, 10, 5, "other"), (50, 10, 50, "Xwayland")]);
        assert_eq!(members(&t, &[40], &HashSet::new(), 10, 1000).unwrap(), vec![40]);
        assert!(members(&t, &[10], &HashSet::new(), 10, 1000).is_err());
        assert!(members(&t, &[5], &HashSet::new(), 10, 1000).is_err());
        assert!(members(&t, &[50], &HashSet::new(), 10, 1000).is_err());
        // another user's process
        assert!(members(&t, &[40], &HashSet::new(), 10, 1001).is_err());
        // two programs in one process
        assert!(members(&t, &[40], &HashSet::from([40]), 10, 1000).is_err());
    }
}
