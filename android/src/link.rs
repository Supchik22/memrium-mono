//! Memrium Link on the phone: connects to the paired computer and serves this phone's files over that connection.
//! Driven by `LinkService.java`; runs in the service's process whether the launcher is on screen or not.

use crate::web::Browser;
use jni::objects::{JClass, JString};
use jni::objects::{GlobalRef, JByteArray, JValue};
use jni::sys::jstring;
use jni::{JNIEnv, JavaVM};
use link_core::{
    discover,
    apps::AppsProvider,
    notices::NoticeProvider,
    location::LocationProvider,
    fs::{serve_all, FsProvider, LocalFs, Services},
    hex,
    proto::{App, DeviceKind, Entry, Fix, FsChange, FsError, Hello, LocationEvent, Notice, NoticeEvent, Report, Sky},
    Connect, Endpoint, Identity, Invite, Session, TrustStore,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const STORAGE: &str = "/storage/emulated/0";
/// The listening history, offered to the computer once there is one.
const HISTORY: &str = "Listening";
const PING: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(60);

#[derive(Default)]
struct State {
    running: bool,
    /// a newer `nativeStart`/`nativeStop` ends the older loop
    generation: u64,
    invite: Option<Invite>,
    status: String,
    session: Option<Session>,
}

fn shared() -> &'static (Mutex<State>, Condvar) {
    static S: OnceLock<(Mutex<State>, Condvar)> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn set_status(s: impl Into<String>) {
    let s = s.into();
    log::info!("link: {s}");
    shared().0.lock().unwrap().status = s;
}

/// The computer we are paired with: its key, then one address a line.
struct Desktop {
    key: [u8; 32],
    name: String,
    addrs: Vec<String>,
}

impl Desktop {
    fn load(path: &Path) -> Option<Desktop> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut lines = text.lines();
        Some(Desktop { key: hex::decode32(lines.next()?)?, name: lines.next()?.into(), addrs: lines.map(String::from).collect() })
    }

    fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, format!("{}\n{}\n{}\n", hex::encode(&self.key), self.name, self.addrs.join("\n")))
    }
}

/// What Java is needed for previews: threads of ours cannot look the class up, so it is kept from `nativeStart`.
static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

/// Previews decode whole photos: only a few at a time, or the memory runs out.
const DECODERS: usize = 3;
static DECODING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// This phone's files, with previews. The second field is the file whose presence lets the computer change them
/// (made and removed by the switch in `LinkActivity`), looked at on every change so that turning it off counts at once;
/// the third is the music folder, whose history takes the computer's journals whatever the switch says.
struct Phone(LocalFs, PathBuf, PathBuf);

/// Calls a static method of `LinkService` that returns a byte array; `None` for null or an exception.
fn java_bytes(call: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<jni::sys::jobject>) -> Option<Vec<u8>> {
    let (vm, class) = JAVA.get()?;
    let mut env = vm.attach_current_thread().ok()?;
    let made = (|| -> jni::errors::Result<Option<Vec<u8>>> {
        let class: &JClass = class.as_obj().into();
        let bytes = call(&mut env, class)?;
        if bytes.is_null() {
            return Ok(None);
        }
        // SAFETY: the method called returns a byte[]
        env.convert_byte_array(unsafe { JByteArray::from_raw(bytes) }).map(Some)
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    made.ok().flatten()
}

fn java_thumb(path: &str, size: u32) -> Option<Vec<u8>> {
    java_bytes(|env, class| {
        let path = env.new_string(path)?;
        let args = [JValue::Object(&path), JValue::Int(size as i32)];
        Ok(env.call_static_method(class, "thumbnail", "(Ljava/lang/String;I)[B", &args)?.l()?.into_raw())
    })
}

/// An event as `NoticeService` writes it: "number NUL P|R NUL fields".
fn notice(text: &str) -> Option<(i64, NoticeEvent)> {
    let mut f = text.split('\0');
    let number = f.next()?.parse().ok()?;
    let event = match f.next()? {
        "R" => NoticeEvent::Removed(f.next()?.into()),
        "P" => {
            let (key, package, app) = (f.next()?.into(), f.next()?.into(), f.next()?.into());
            let (title, words) = (f.next()?.into(), f.next()?.into());
            let call = f.next()? == "1";
            let actions = f.filter_map(|a| a.split_once(':')).filter_map(|(i, l)| Some((i.parse().ok()?, l.into()))).collect();
            NoticeEvent::Posted(Notice { key, package, app, title, text: words, call, actions })
        }
        _ => return None,
    };
    Some((number, event))
}

/// How long one question to Android waits for something new.
const QUIET_MS: i32 = 5000;

fn java_notice(after: i64) -> Option<String> {
    let bytes = java_bytes(|env, class| {
        let args = [JValue::Long(after), JValue::Int(QUIET_MS)];
        Ok(env.call_static_method(class, "noticeAfter", "(JI)[B", &args)?.l()?.into_raw())
    })?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// This phone's calls and messages.
struct Notices;

impl NoticeProvider for Notices {
    fn watch(&self, send: &mut dyn FnMut(NoticeEvent) -> bool) {
        // from now on: old notifications are not poured onto the computer at every connection
        let Some(mut seen) = java_notice(-1).and_then(|n| n.parse::<i64>().ok()) else { return };
        loop {
            let began = std::time::Instant::now();
            let event = match java_notice(seen).and_then(|t| notice(&t)) {
                Some((number, event)) => {
                    seen = number;
                    event
                }
                None => {
                    // Java failing at once must not become a busy loop
                    if began.elapsed() < Duration::from_millis(500) {
                        std::thread::sleep(Duration::from_secs(1));
                    }
                    NoticeEvent::Alive
                }
            };
            if !send(event) {
                return;
            }
        }
    }

    fn press(&self, key: &str, action: u16) -> bool {
        java_bytes(|env, class| {
            let key = env.new_string(key)?;
            let args = [JValue::Object(&key), JValue::Int(action.into())];
            Ok(env.call_static_method(class, "pressNotice", "(Ljava/lang/String;I)[B", &args)?.l()?.into_raw())
        })
        .is_some()
    }
}

/// Reads one fix: "lat TAB lon TAB accuracy TAB seconds".
fn fix(line: &str) -> Option<Fix> {
    let mut f = line.trim().split('\t');
    let (lat, lon, acc, at) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some(Fix { lat, lon, acc, at })
}

/// Reads the lines of `Place.line`: "G ..." satellites, "N ..." Wi-Fi and towers, "S seen used cn0 spread", "K skew".
/// None when there is no position at all.
fn report(text: &str) -> Option<Report> {
    let mut r = Report { gnss: None, network: None, sky: None, skew: None };
    for line in text.lines() {
        let Some((tag, rest)) = line.split_once('\t') else { continue };
        match tag {
            "G" => r.gnss = fix(rest),
            "N" => r.network = fix(rest),
            "K" => r.skew = rest.trim().parse().ok().filter(|s: &f32| s.is_finite()),
            "S" => {
                let v: Vec<f32> = rest.split('\t').filter_map(|x| x.trim().parse().ok()).collect();
                if let [seen, used, cn0, spread] = v[..] {
                    r.sky = Some(Sky { seen: seen as u16, used: used as u16, cn0, spread });
                }
            }
            _ => {}
        }
    }
    (r.gnss.is_some() || r.network.is_some()).then_some(r)
}

/// This phone's position, while its owner shares it.
struct Where;

impl LocationProvider for Where {
    fn watch(&self, send: &mut dyn FnMut(LocationEvent) -> bool) -> bool {
        let mut last: Option<(Option<Fix>, Option<Fix>)> = None;
        let mut quiet = 0;
        loop {
            let Some(bytes) = java_bytes(|env, class| Ok(env.call_static_method(class, "place", "()[B", &[])?.l()?.into_raw())) else { return false };
            let now = report(&String::from_utf8_lossy(&bytes));
            // (a new report when a position changed; the sky alone changes all the time and rides along)
            let event = match now {
                Some(r) if last != Some((r.gnss, r.network)) => {
                    last = Some((r.gnss, r.network));
                    quiet = 0;
                    Some(LocationEvent::Report(r))
                }
                _ => {
                    quiet += 1;
                    // (the computer waits at most 45 s)
                    (quiet >= 10).then(|| {
                        quiet = 0;
                        LocationEvent::Alive
                    })
                }
            };
            if let Some(e) = event {
                if !send(e) {
                    return true;
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// The computer sent a page to the browser: Android is told, in case the browser is not on the screen.
fn tab_arrived(page: &memrium_web_core::Sent) {
    java_bytes(|env, class| {
        let (from, title, url) = (env.new_string(&page.from)?, env.new_string(&page.title)?, env.new_string(&page.url)?);
        let args = [JValue::Object(&from), JValue::Object(&title), JValue::Object(&url)];
        Ok(env.call_static_method(class, "tabArrived", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)[B", &args)?.l()?.into_raw())
    });
}

/// This phone's programs, asked of Android.
struct Programs;

impl AppsProvider for Programs {
    fn list(&self) -> Vec<App> {
        // a "package\tlabel" line each
        let text = java_bytes(|env, class| Ok(env.call_static_method(class, "apps", "()[B", &[])?.l()?.into_raw()));
        String::from_utf8_lossy(&text.unwrap_or_default())
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(package, label)| App { package: package.into(), label: label.into() })
            .collect()
    }
    fn icon(&self, package: &str) -> Option<Vec<u8>> {
        java_bytes(|env, class| {
            let package = env.new_string(package)?;
            Ok(env.call_static_method(class, "appIcon", "(Ljava/lang/String;)[B", &[JValue::Object(&package)])?.l()?.into_raw())
        })
    }
}

impl FsProvider for Phone {
    fn list(&self, path: &str) -> Result<Vec<Entry>, FsError> {
        self.0.list(path)
    }
    fn stat(&self, path: &str) -> Result<Entry, FsError> {
        self.0.stat(path)
    }
    fn read(&self, path: &str, offset: u64, len: u32) -> Result<(Vec<u8>, bool), FsError> {
        self.0.read(path, offset, len)
    }
    fn thumb(&self, path: &str, size: u32) -> Result<Vec<u8>, FsError> {
        let real = self.0.real_path(path)?;
        let real = real.to_str().ok_or(FsError::Invalid)?;
        let (count, freed) = &DECODING;
        let mut n = freed.wait_while(count.lock().unwrap(), |n| *n >= DECODERS).unwrap();
        *n += 1;
        drop(n);
        let made = java_thumb(real, size);
        *count.lock().unwrap() -= 1;
        freed.notify_one();
        made.ok_or(FsError::Invalid)
    }
    fn space(&self, _path: &str) -> Result<(u64, u64), FsError> {
        // every shared folder is on the one internal storage
        let path = std::ffi::CString::new(STORAGE).map_err(|_| FsError::Invalid)?;
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: a terminated path and a struct of the right type to fill
        if unsafe { libc::statvfs(path.as_ptr(), &mut st) } != 0 {
            return Err(FsError::Io(std::io::Error::last_os_error().kind().to_string()));
        }
        Ok((st.f_blocks as u64 * st.f_frsize as u64, st.f_bavail as u64 * st.f_frsize as u64))
    }
    fn change(&self, change: FsChange) -> Result<(), FsError> {
        let in_history = change.paths().iter().any(|p| p.split('/').find(|s| !s.is_empty() && *s != ".") == Some(HISTORY));
        if in_history {
            // the computer's journals grow here, whatever the switch says; the phone's own is the phone's to write
            return if history_append(&self.2, &change) { self.0.change(change) } else { Err(FsError::ReadOnly) };
        }
        if !self.1.exists() {
            return Err(FsError::ReadOnly);
        }
        self.0.change(change)
    }
}

/// Whether `change` only adds to another device's journal in the history: a new `<hex>.jsonl`, or bytes at the end of
/// one. `music` is the phone's music folder (its own journal is named in `music/device`).
fn history_append(music: &Path, change: &FsChange) -> bool {
    let file = |path: &str| -> Option<PathBuf> {
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        let [HISTORY, name] = parts[..] else { return None };
        let device = name.strip_suffix(".jsonl")?;
        if device.is_empty() || !device.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let own = std::fs::read_to_string(music.join("device")).unwrap_or_default();
        (own.trim() != device).then(|| music.join("journal").join(name))
    };
    match change {
        FsChange::Create { path, exclusive: true } => file(path).is_some_and(|f| !f.exists()),
        FsChange::Write { path, offset, .. } => file(path).is_some_and(|f| std::fs::metadata(f).is_ok_and(|m| m.len() == *offset)),
        _ => false,
    }
}

fn files(history: &Path) -> LocalFs {
    let s = Path::new(STORAGE);
    LocalFs::new()
        .root("Internal storage", s)
        .root("Photos", s.join("DCIM"))
        .root("Pictures", s.join("Pictures"))
        .root("Downloads", s.join("Download"))
        .root("Documents", s.join("Documents"))
        .root(HISTORY, history)
        .writable()
}

fn endpoint(dir: &Path, name: &str) -> link_core::Result<Endpoint> {
    Ok(Endpoint::new(
        Identity::load_or_create(&dir.join("identity"))?,
        Hello::new(name, DeviceKind::Phone, &["fs", "apps", "notices", "web", "location"]),
        TrustStore::load(&dir.join("trusted"))?,
    ))
}

fn pair(ep: &Endpoint, invite: &Invite, file: &Path) -> Result<Session, String> {
    let mut last = String::from("the code has no address");
    for addr in &invite.addrs {
        match ep.connect_tcp(addr.as_str(), Connect::Pair(invite)) {
            Ok(session) => {
                let d = Desktop { key: invite.key, name: invite.name.clone(), addrs: invite.addrs.clone() };
                d.save(file).map_err(|e| e.to_string())?;
                return Ok(session);
            }
            // keep the first real answer: a refused handshake used the code up
            Err(link_core::Error::Io(e)) => last = format!("{addr}: {e}"),
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(last)
}

fn reconnect(ep: &Endpoint, file: &Path) -> Option<Session> {
    let mut d = Desktop::load(file)?;
    let how = |addr: &str| ep.connect_tcp(addr, Connect::Known(Some(d.key))).ok();
    if let Some(s) = d.addrs.iter().find_map(|a| how(a)) {
        return Some(s);
    }
    // its address changed: ask the network
    let found = discover::find(d.key, discover::PORT)?.to_string();
    let s = how(&found)?;
    d.addrs.insert(0, found);
    d.addrs.truncate(6);
    let _ = d.save(file);
    Some(s)
}

fn run(dir: PathBuf, name: String, generation: u64) {
    let file = dir.join("desktop");
    let mut wait = Duration::from_secs(2);
    let (lock, wake) = shared();
    loop {
        let invite = {
            let mut st = lock.lock().unwrap();
            if st.generation != generation {
                return;
            }
            st.invite.take()
        };
        // loaded each time: "Forget the computer" removes the files under us
        let ep = match endpoint(&dir, &name) {
            Ok(ep) => ep,
            Err(e) => return set_status(format!("Cannot start: {e}")),
        };
        let session = match &invite {
            Some(i) => match pair(&ep, i, &file) {
                Ok(s) => Some(s),
                Err(e) => {
                    set_status(format!("Pairing failed: {e}\nMake a new code on the computer."));
                    None
                }
            },
            None => reconnect(&ep, &file),
        };
        if let Some(session) = session {
            let who = session.peer().hello.name.clone();
            {
                let mut st = lock.lock().unwrap();
                if st.generation != generation {
                    return session.close();
                }
                st.session = Some(session.clone());
                st.status = format!("Connected to {who}");
            }
            log::info!("link: connected to {who}");
            let pinger = session.clone();
            thread::spawn(move || {
                while pinger.ping().is_ok() {
                    thread::sleep(PING);
                }
                pinger.close();
            });
            let browser = Browser::new(crate::web::phone(&dir.with_file_name("web")), &who, tab_arrived);
            serve_all(
                    &session,
                    Services { fs: Some(Arc::new(Phone(files(&dir.with_file_name("music").join("journal")), dir.join("writable"), dir.with_file_name("music")))), apps: Some(Arc::new(Programs)), notices: Some(Arc::new(Notices)), web: Some(Arc::new(browser)), location: Some(Arc::new(Where)) },
                );
            wait = Duration::from_secs(2);
        }
        let st = lock.lock().unwrap();
        if st.generation != generation {
            return;
        }
        if st.invite.is_some() {
            continue;
        }
        drop(st);
        if let Some(d) = Desktop::load(&file) {
            set_status(format!("Looking for {}…", d.name));
        }
        let st = lock.lock().unwrap();
        let (st, _) = wake.wait_timeout_while(st, wait, |s| s.invite.is_none() && s.generation == generation).unwrap();
        drop(st);
        wait = (wait * 2).min(LONGEST_WAIT);
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s).ok().map(Into::into)
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_LinkService_nativeStart(mut env: JNIEnv, class: JClass, dir: JString, name: JString, invite: JString) {
    android_logger::init_once(android_logger::Config::default().with_tag("memrium-link").with_max_level(log::LevelFilter::Info));
    let (Some(dir), Some(name)) = (text(&mut env, &dir), text(&mut env, &name)) else { return };
    let invite = text(&mut env, &invite).and_then(|u| Invite::parse(&u));
    if let (Ok(vm), Ok(class)) = (env.get_java_vm(), env.new_global_ref(&class)) {
        let _ = JAVA.set((vm, class));
    }
    let (lock, wake) = shared();
    let mut st = lock.lock().unwrap();
    if let Some(invite) = invite {
        st.invite = Some(invite);
        if let Some(s) = st.session.take() {
            s.close();
        }
    }
    if st.running {
        wake.notify_all();
        return;
    }
    st.running = true;
    st.generation += 1;
    let generation = st.generation;
    let dir = Path::new(&dir).join("link");
    thread::spawn(move || run(dir, name, generation));
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_LinkService_nativeStop(_: JNIEnv, _: JClass) {
    let (lock, wake) = shared();
    let mut st = lock.lock().unwrap();
    st.running = false;
    st.generation += 1;
    st.invite = None;
    st.status.clear();
    if let Some(s) = st.session.take() {
        s.close();
    }
    wake.notify_all();
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_LinkService_nativeStatus<'a>(env: JNIEnv<'a>, _: JClass<'a>) -> jstring {
    let status = shared().0.lock().unwrap().status.clone();
    env.new_string(status).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod location_tests {
    use super::{fix, report};

    #[test]
    fn a_line_from_java_is_read_and_rubbish_is_not() {
        let f = fix("50.4501\t30.5234\t12.5\t1797840000").unwrap();
        assert_eq!((f.lat, f.lon, f.acc, f.at), (50.4501, 30.5234, 12.5, 1797840000));
        assert!(fix("").is_none());
        assert!(fix("95\t30\t1\t1").is_none());
        assert!(fix("a\tb\tc\td").is_none());
    }

    #[test]
    fn the_lines_become_a_report() {
        let r = report("G\t50.45\t30.52\t6.0\t100\nK\t-0.4\nN\t50.4502\t30.5201\t35.0\t99\nS\t28\t14\t36.5\t4.2\n").unwrap();
        assert_eq!(r.gnss.unwrap().acc, 6.0);
        assert_eq!(r.network.unwrap().acc, 35.0);
        assert_eq!(r.skew, Some(-0.4));
        let s = r.sky.unwrap();
        assert_eq!((s.seen, s.used, s.cn0, s.spread), (28, 14, 36.5, 4.2));
        // jammed: the satellites went quiet, only the network answers
        let j = report("N\t50.45\t30.52\t40.0\t99\nS\t9\t0\t0.0\t0.0\n").unwrap();
        assert!(j.gnss.is_none() && j.network.is_some());
        assert!(report("").is_none());
        assert!(report("S\t9\t0\t0\t0\n").is_none());
    }
}
