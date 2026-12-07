//! What the machine does by itself and the shell has to answer: going to sleep (the screen is locked before it does,
//! so it never wakes up showing the desktop), `loginctl lock-session`, and a change of the power mode made by the
//! firmware (Fn+Q on Lenovo laptops), which is named on screen.

use crate::state::State;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::time::{Duration, Instant};

const PROFILE: &str = "/sys/firmware/acpi/platform_profile";

/// How long the machine is kept awake for the lock screen to reach the display (logind allows 5 s by default).
const SHOW_LOCK: Duration = Duration::from_millis(700);

#[derive(Debug)]
enum Event {
    /// about to sleep: logind waits until this is answered
    Sleep,
    Woke,
    /// somebody asked for this session to be locked
    Lock,
}

struct Login {
    events: Receiver<Event>,
    /// "the lock screen is up, the machine may sleep"
    ready: SyncSender<()>,
    /// the threads write a byte here, so the loop does not sleep through what they send
    wake: UnixStream,
}

struct Profile {
    file: File,
    last: String,
    /// a plain file standing in for the kernel's, for tests: it is read every time
    stand_in: bool,
}

pub struct PowerEvents {
    login: Option<Login>,
    profile: Option<Profile>,
    /// since when the machine waits for the lock screen
    sleeping: Option<Instant>,
}

impl PowerEvents {
    /// `login`: also listen to logind (sleep, lock requests). Only a real session does.
    pub fn start(login: bool) -> PowerEvents {
        let stand_in = std::env::var_os("MEMRIUM_PROFILE_FILE");
        let path = stand_in.clone().unwrap_or_else(|| PROFILE.into());
        let profile = File::open(path).ok().and_then(|mut file| {
            let last = read(&mut file)?;
            Some(Profile { file, last, stand_in: stand_in.is_some() })
        });
        PowerEvents { login: if login { listen() } else { None }, profile, sleeping: None }
    }

    /// What the session's loop should wake up for: (descriptor, poll events).
    pub fn fds(&self) -> Vec<(RawFd, i16)> {
        let mut out = Vec::new();
        if let Some(l) = &self.login {
            out.push((l.wake.as_raw_fd(), libc::POLLIN));
        }
        if let Some(p) = self.profile.as_ref().filter(|p| !p.stand_in) {
            // a sysfs attribute reports a change as "priority data", until it is read again
            out.push((p.file.as_raw_fd(), libc::POLLPRI));
        }
        out
    }

    /// The new power mode, when it changed.
    fn profile_changed(&mut self) -> Option<String> {
        let p = self.profile.as_mut()?;
        if !p.stand_in {
            // asked without waiting: reading the file makes the driver ask the firmware, not something to do every frame
            let mut fd = libc::pollfd { fd: p.file.as_raw_fd(), events: libc::POLLPRI, revents: 0 };
            // SAFETY: one valid pollfd, no wait
            let n = unsafe { libc::poll(&mut fd, 1, 0) };
            if n <= 0 || fd.revents & libc::POLLPRI == 0 {
                return None;
            }
        }
        let now = read(&mut p.file)?;
        if now == p.last {
            return None;
        }
        p.last = now.clone();
        Some(now)
    }

    fn next(&mut self) -> Option<Event> {
        let l = self.login.as_mut()?;
        let mut sink = [0u8; 32];
        while matches!(l.wake.read(&mut sink), Ok(n) if n > 0) {}
        l.events.try_recv().ok()
    }
}

fn read(file: &mut File) -> Option<String> {
    let mut s = String::new();
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_to_string(&mut s).ok()?;
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// The icon and words for a power mode of the firmware.
fn mode_notice(mode: &str) -> (&'static str, &'static str) {
    match mode {
        "low-power" | "quiet" | "cool" => ("leaf", "Power mode: Saver"),
        "balanced" => ("gauge", "Power mode: Balanced"),
        "balanced-performance" | "performance" => ("zap", "Power mode: Performance"),
        "max-power" => ("rocket", "Power mode: Maximum"),
        _ => ("gauge", "Power mode: Custom"),
    }
}

// ---------------------------------------------------------------- logind

fn listen() -> Option<Login> {
    let (mine, theirs) = UnixStream::pair().ok()?;
    mine.set_nonblocking(true).ok()?;
    theirs.set_nonblocking(true).ok()?;
    let (tx, events) = channel();
    let (ready, answered) = sync_channel(1);
    let (tx2, wake2) = (tx.clone(), theirs.try_clone().ok()?);
    std::thread::Builder::new()
        .name("logind-sleep".into())
        .spawn(move || {
            if let Err(e) = watch_sleep(&tx, &theirs, &answered) {
                eprintln!("sleep: logind is not heard, the screen is not locked before sleeping: {e}");
            }
        })
        .ok()?;
    std::thread::Builder::new()
        .name("logind-lock".into())
        .spawn(move || {
            if let Err(e) = watch_lock(&tx2, &wake2) {
                eprintln!("sleep: lock requests of logind are not heard: {e}");
            }
        })
        .ok()?;
    Some(Login { events, ready, wake: mine })
}

fn send(tx: &Sender<Event>, mut wake: &UnixStream, event: Event) {
    let _ = tx.send(event);
    let _ = wake.write(&[1]);
}

fn manager(conn: &zbus::blocking::Connection) -> zbus::Result<zbus::blocking::Proxy<'static>> {
    zbus::blocking::Proxy::new(conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")
}

fn watch_sleep(tx: &Sender<Event>, wake: &UnixStream, answered: &Receiver<()>) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::system()?;
    let manager = manager(&conn)?;
    let signals = manager.receive_signal("PrepareForSleep")?;
    // a "delay" lock: sleeping waits for us to let go of this descriptor
    let take = || -> Option<zbus::zvariant::OwnedFd> {
        manager.call("Inhibit", &("sleep", "Memrium", "Lock the screen first", "delay")).map_err(|e| eprintln!("sleep: cannot delay sleeping: {e}")).ok()
    };
    let mut held = take();
    for message in signals {
        if message.body().deserialize::<bool>()? {
            while answered.try_recv().is_ok() {}
            send(tx, wake, Event::Sleep);
            let _ = answered.recv_timeout(Duration::from_secs(3));
            held = None;
        } else {
            send(tx, wake, Event::Woke);
            if held.is_none() {
                held = take();
            }
        }
    }
    Ok(())
}

fn watch_lock(tx: &Sender<Event>, wake: &UnixStream) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::system()?;
    let manager = manager(&conn)?;
    let path: zbus::zvariant::OwnedObjectPath = match std::env::var("XDG_SESSION_ID") {
        Ok(id) => manager.call("GetSession", &(id,))?,
        Err(_) => manager.call("GetSessionByPID", &(std::process::id(),))?,
    };
    let session = zbus::blocking::Proxy::new(&conn, "org.freedesktop.login1", path, "org.freedesktop.login1.Session")?;
    for _ in session.receive_signal("Lock")? {
        send(tx, wake, Event::Lock);
    }
    Ok(())
}

// ---------------------------------------------------------------- the shell's side

impl State {
    /// Called every pass of the loop.
    pub fn power_events_tick(&mut self) {
        let Some(mut pe) = self.power_events.take() else { return };
        while let Some(event) = pe.next() {
            match event {
                Event::Sleep => {
                    if self.config.power.lock_on_sleep {
                        self.lock_at_once();
                        pe.sleeping = Some(Instant::now());
                    } else if let Some(l) = &pe.login {
                        let _ = l.ready.try_send(());
                    }
                }
                Event::Woke => {
                    pe.sleeping = None;
                    self.activity();
                    self.invalidate();
                }
                Event::Lock => self.lock_screen(),
            }
        }
        if pe.sleeping.is_some_and(|t| t.elapsed() >= SHOW_LOCK) {
            pe.sleeping = None;
            if let Some(l) = &pe.login {
                let _ = l.ready.try_send(());
            }
        }
        if let Some(mode) = pe.profile_changed() {
            let (icon, text) = mode_notice(&mode);
            self.notice(icon, text);
            self.sys_watcher.send(memrium_de::sysctl::Cmd::Refresh);
        }
        self.power_events = Some(pe);
    }
}
