//! The engine process (`web/engine/engine.c`): starting it, telling it things and hearing what it says.

use chebrium::app::Waker;
use chebrium::dmabuf::{DmaBuf, Plane};
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{channel, Receiver};

const SLOT_BYTES: u64 = 40 * 1024 * 1024;

/// What the engine says; `tab` is the page's number.
#[derive(Debug, PartialEq)]
pub enum Said {
    Frame { tab: u32, slot: u64, w: u32, h: u32 },
    Title(u32, String),
    Uri(u32, String),
    Progress(u32, f32),
    Loading(u32, bool),
    History { tab: u32, back: bool, forward: bool },
    Pointer(u32, String),
    Status(u32, String),
    /// a page opened a new one (`true`: behind the current)
    Opened(u32, bool),
    Closed(u32),
    /// the site's icon: premultiplied BGRA
    Icon { tab: u32, w: u32, h: u32, data: Vec<u8> },
    /// where the page's big icon is (an apple-touch-icon or one of its manifest's): the browser fetches it
    TouchIcon(u32, String),
    /// a page put this on the clipboard
    Copy(String),
    /// the text of the page in front, asked for
    PageText(u32, String),
    /// how many places the marks of AiInBrowser were painted in
    Marked(u32, u32),
    /// what is under a wanted context menu: the link and the picture (empty: none), then the menu itself
    Link(u32, String),
    Image(u32, String),
    Menu { tab: u32, editable: bool, selection: bool },
    /// matches of what is searched for
    Found(u32, u32),
    Fullscreen(u32, bool),
    /// a picture for the picture-in-picture, whether its video plays (with its size when it begins), and its end
    PipFrame { tab: u32, w: u32, h: u32 },
    /// what the tab's process takes, megabytes
    Memory(u32, u32),
    /// what is selected on a tab's page, as `selector<tab>text`
    Picked(u32, String),
    /// what a watched part says now
    Checked(u32, String),
    /// the page's picture is in its file (0 × 0: it could not be taken)
    Snapped(u32, u32),
    PipPlays(u32, bool, Option<(u32, u32)>),
    PipEnd(u32),
    /// a page began or ceased to make sound
    Audio(u32, bool),
    /// the colour a page asks its surroundings to be
    Theme(u32, Option<[u8; 3]>),
    /// the text a prompt starts with, told before its `Dialog`
    DialogDefault(u32, String),
    /// a script of page `tab` waits for an answer
    Dialog { tab: u32, number: u32, kind: String, text: String },
    /// files are wanted for a page
    Choose { tab: u32, multiple: bool, types: Vec<String> },
    /// a download got its file, advanced (part, bytes), ended or failed
    Download(u32, String),
    Downloading(u32, f32, u64),
    Downloaded(u32),
    DownloadFailed(u32, String),
    /// a list's rules are in use, or could not be
    Rules(String, Option<String>),
    /// a graphics buffer of the engine's, told of once (`planes`: offset and stride of each), before its descriptors came
    NewBuffer { buffer: u32, w: u32, h: u32, format: u32, modifier: u64, planes: Vec<(u32, u32)> },
    /// the same with them
    Buffer(u32, Arc<DmaBuf>),
    /// page `tab` has a new picture in `buffer`; it is ours until `release`
    Dmabuf { tab: u32, buffer: u32 },
    /// the engine's buffer is no more
    Gone(u32),
    Ended,
}

/// A text as it goes through a line to the engine and back.
pub fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\0', "")
}

pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next().map(|n| match n {
                'n' => '\n',
                'r' => '\r',
                other => other,
            })),
            c => out.push(c),
        }
    }
    out
}

fn hex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| (b as char).to_digit(16);
    text.as_bytes().chunks(2).map(|p| Some((digit(p[0])? * 16 + digit(*p.get(1)?)?) as u8)).collect()
}

pub fn parse(line: &str) -> Option<Said> {
    let (what, rest) = line.split_once(' ')?;
    let (tab, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let tab: u32 = tab.parse().ok()?;
    let mut n = rest.split_ascii_whitespace().map(|v| v.parse::<u64>().ok());
    Some(match what {
        "frame" => Said::Frame { tab, slot: n.next()??.min(1), w: n.next()??.try_into().ok()?, h: n.next()??.try_into().ok()? },
        "title" => Said::Title(tab, rest.to_string()),
        "uri" => Said::Uri(tab, rest.to_string()),
        "progress" => Said::Progress(tab, rest.parse().ok()?),
        "loading" => Said::Loading(tab, rest == "1"),
        "history" => Said::History { tab, back: n.next()?? == 1, forward: n.next()?? == 1 },
        "pointer" => Said::Pointer(tab, rest.to_string()),
        "status" => Said::Status(tab, rest.to_string()),
        "opened" => Said::Opened(tab, rest == "1"),
        "closed" => Said::Closed(tab),
        "copy" => Said::Copy(unescape(rest)),
        "pagetext" => Said::PageText(tab, unescape(rest)),
        "marked" => Said::Marked(tab, rest.trim().parse().ok()?),
        "link" => Said::Link(tab, rest.to_string()),
        "image" => Said::Image(tab, rest.to_string()),
        "menu" => {
            let flags = n.next()??;
            Said::Menu { tab, editable: flags & 1 != 0, selection: flags & 2 != 0 }
        }
        "found" => Said::Found(tab, n.next()??.try_into().ok()?),
        "fullscreen" => Said::Fullscreen(tab, rest == "1"),
        "picked" => Said::Picked(tab, rest.to_string()),
        "snapped" => Said::Snapped(n.next()??.try_into().ok()?, n.next()??.try_into().ok()?),
        "checked" => Said::Checked(tab, rest.to_string()),
        "memory" => Said::Memory(tab, n.next()??.try_into().ok()?),
        "pipframe" => Said::PipFrame { tab, w: n.next()??.try_into().ok()?, h: n.next()??.try_into().ok()? },
        "pipplays" => {
            let playing = n.next()?? == 1;
            let mut next = || n.next().flatten().and_then(|v| u32::try_from(v).ok());
            Said::PipPlays(tab, playing, next().zip(next()))
        }
        "pipend" => Said::PipEnd(tab),
        "audio" => Said::Audio(tab, rest == "1"),
        // (the first number of these is the dialog's or the download's)
        "dialogdefault" => Said::DialogDefault(tab, unescape(rest)),
        "dialog" => {
            let mut part = rest.splitn(3, ' ');
            let number = part.next()?.parse().ok()?;
            let kind = part.next()?.to_string();
            Said::Dialog { tab, number, kind, text: unescape(part.next().unwrap_or("")) }
        }
        "choose" => {
            let (multiple, types) = rest.split_once(' ').unwrap_or((rest, ""));
            Said::Choose { tab, multiple: multiple == "1", types: types.split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect() }
        }
        "ruleset" => Said::Rules(rest.to_string(), None),
        "rulesetfail" => {
            let (list, why) = rest.split_once(' ').unwrap_or((rest, "failed"));
            Said::Rules(list.to_string(), Some(why.to_string()))
        }
        "download" => Said::Download(tab, unescape(rest)),
        "downloading" => {
            let (part, bytes) = rest.split_once(' ')?;
            Said::Downloading(tab, part.parse().ok()?, bytes.trim().parse().ok()?)
        }
        "downloaded" => Said::Downloaded(tab),
        "downloadfail" => Said::DownloadFailed(tab, rest.to_string()),
        "theme" => {
            let mut next = || n.next().flatten().and_then(|v| u8::try_from(v).ok());
            Said::Theme(tab, next().zip(next()).zip(next()).map(|((r, g), b)| [r, g, b]))
        }
        // (the first number of these two is the buffer's)
        "buffer" => {
            let mut next = || n.next().flatten();
            let (w, h, format, modifier) = (next()?.try_into().ok()?, next()?.try_into().ok()?, next()?.try_into().ok()?, next()?);
            let count = next().filter(|c| (1..=4).contains(c))?;
            let planes = (0..count).map(|_| Some((next()?.try_into().ok()?, next()?.try_into().ok()?))).collect::<Option<Vec<_>>>()?;
            Said::NewBuffer { buffer: tab, w, h, format, modifier, planes }
        }
        "gone" => Said::Gone(tab),
        "dmabuf" => Said::Dmabuf { tab, buffer: n.next()??.try_into().ok()? },
        "touchicon" => Said::TouchIcon(tab, rest.trim().to_string()),
        "icon" => {
            let mut part = rest.splitn(3, ' ');
            let (w, h): (u32, u32) = (part.next()?.parse().ok()?, part.next()?.parse().ok()?);
            let data = hex(part.next()?)?;
            if w == 0 || h == 0 || w > 256 || h > 256 || data.len() != (w * h * 4) as usize {
                return None;
            }
            Said::Icon { tab, w, h, data }
        }
        _ => return None,
    })
}

fn home(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
}

/// Where an engine keeps what a page leaves: cookies, the local storage and the cache. Two profiles share nothing, so a
/// page in one never meets the logins of another. The browser's own is [`Profile::browser`]; a program that shows pieces
/// of the web (a widget, a wallpaper) has one of its own ([`Profile::of`]) or a throw-away one ([`Profile::temporary`]),
/// and never the browser's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub data: PathBuf,
    pub cache: PathBuf,
    /// made for one engine and deleted with it
    temporary: bool,
}

/// A profile's name is a plain word: it becomes a folder.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

static BROWSER_PROFILE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// The profile of this program's browser, named (`None`: the main one), before anything asks for [`data_dir`]; once.
pub fn use_profile(name: Option<&str>) {
    let _ = BROWSER_PROFILE.set(name.filter(|n| valid_name(n)).map(String::from));
}

/// The name of the browser's profile in this program (`None`: the main one).
pub fn profile_name() -> Option<&'static str> {
    BROWSER_PROFILE.get().and_then(|n| n.as_deref())
}

impl Profile {
    /// The browser's: the main one, or the one picked by [`use_profile`].
    pub fn browser() -> Profile {
        let data = home("XDG_DATA_HOME", ".local/share");
        let cache = home("XDG_CACHE_HOME", ".cache");
        match profile_name() {
            None => Profile { data: data.join("memrium/web"), cache: cache.join("memrium/web"), temporary: false },
            Some(n) => Profile { data: data.join("memrium/web-profiles").join(n), cache: cache.join("memrium/web-profiles").join(n), temporary: false },
        }
    }

    /// One for a program of the desktop, kept between runs: `name` tells whose it is (`widget-web`).
    pub fn of(name: &str) -> Profile {
        let name = if valid_name(name) { name } else { "other" };
        Profile { data: home("XDG_DATA_HOME", ".local/share").join("memrium/plumule").join(name), cache: home("XDG_CACHE_HOME", ".cache").join("memrium/plumule").join(name), temporary: false }
    }

    /// One that is deleted when the engine is: nothing of the page is left.
    pub fn temporary() -> Profile {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("memrium-plumule-{}-{}", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        Profile { data: dir.join("data"), cache: dir.join("cache"), temporary: true }
    }
}

/// The profiles of the browser that exist: the main one (`None`) and the named ones.
pub fn browser_profiles() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(home("XDG_DATA_HOME", ".local/share").join("memrium/web-profiles"))
        .map(|d| d.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| valid_name(n)).collect())
        .unwrap_or_default();
    names.sort();
    names
}

/// Where cookies, the history, bookmarks and the open tabs of the browser are kept (its profile's).
pub fn data_dir() -> PathBuf {
    Profile::browser().data
}

/// Where the engine is: `MEMRIUM_WEB_ENGINE`, next to this program, or where `web/nix/engine.nix` is built to.
pub fn find() -> Option<PathBuf> {
    let set = std::env::var_os("MEMRIUM_WEB_ENGINE").map(PathBuf::from);
    let near = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("memrium_web_engine")));
    let built = home("XDG_DATA_HOME", ".local/share").join("memrium/web-engine/bin/memrium_web_engine");
    [set, near, Some(built)].into_iter().flatten().find(|p| p.is_file())
}

/// The graphics card the page is drawn on, when there are several: the built-in one. A discrete NVIDIA card gives no
/// way to read its buffers back, and waking it for a web page costs the battery.
fn quiet_card() -> Option<PathBuf> {
    let mut cards: Vec<PathBuf> = std::fs::read_dir("/sys/class/drm").ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.strip_prefix("card").is_some_and(|r| r.parse::<u32>().is_ok()))).collect();
    cards.sort();
    let card = cards.iter().find(|c| std::fs::read_link(c.join("device/driver")).is_ok_and(|d| !d.ends_with("nvidia")))?;
    Some(PathBuf::from("/dev/dri").join(card.file_name()?))
}

/// The two ends of the socket the engine sends descriptors over: ours, and the one it is given.
fn socket_pair() -> Option<(OwnedFd, OwnedFd)> {
    let mut fds = [0; 2];
    // SAFETY: socketpair writes two descriptors, which then belong to the two OwnedFd
    unsafe { (libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0, fds.as_mut_ptr()) == 0).then(|| (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1]))) }
}

/// The descriptors of the next buffer: one message holds all its planes'.
fn receive_fds(socket: &OwnedFd) -> Vec<OwnedFd> {
    let mut byte = 0u8;
    let mut io = libc::iovec { iov_base: (&mut byte as *mut u8).cast(), iov_len: 1 };
    // (u64: aligned as the headers in it must be)
    let mut control = [0u64; 8];
    let mut out = Vec::new();
    // SAFETY: the message points at `io` and `control`, which live through the call; the headers read are the ones the
    // kernel wrote into `control`, and every descriptor in them is new and ours
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &mut io;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = std::mem::size_of_val(&control) as _;
        if libc::recvmsg(socket.as_raw_fd(), &mut message, libc::MSG_CMSG_CLOEXEC) <= 0 {
            return out;
        }
        let mut head = libc::CMSG_FIRSTHDR(&message);
        while !head.is_null() {
            if (*head).cmsg_level == libc::SOL_SOCKET && (*head).cmsg_type == libc::SCM_RIGHTS {
                let count = ((*head).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / std::mem::size_of::<libc::c_int>();
                let data = libc::CMSG_DATA(head).cast::<libc::c_int>();
                out.extend((0..count).map(|i| OwnedFd::from_raw_fd(data.add(i).read_unaligned())));
            }
            head = libc::CMSG_NXTHDR(&message, head);
        }
    }
    out
}

pub struct Engine {
    child: Child,
    to: ChildStdin,
    frames_path: PathBuf,
    frames: Option<File>,
    pip_frames: Option<File>,
    profile: Profile,
    pub said: Receiver<Said>,
}

impl Engine {
    /// The browser's engine: its profile is [`Profile::browser`].
    pub fn start(waker: Waker) -> Result<Engine, String> {
        Engine::start_in(waker, Profile::browser())
    }

    /// An engine whose pages keep what they leave in `profile`.
    pub fn start_in(waker: Waker, profile: Profile) -> Result<Engine, String> {
        let program = find().ok_or("The engine is not built: nix-build web/nix/engine.nix -o ~/.local/share/memrium/web-engine")?;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("no XDG_RUNTIME_DIR")?;
        let frames_path = runtime.join(format!("memrium-web-{}.frames", std::process::id()));
        let (data, cache) = (profile.data.clone(), profile.cache.clone());
        for d in [&data, &cache] {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let mut command = chebrium::sleep::helper_command(&program, "plumule");
        command.arg(&frames_path).arg(data).arg(cache).stdin(Stdio::piped()).stdout(Stdio::piped());
        if let Some(card) = quiet_card().filter(|_| std::env::var_os("WPE_DRM_DEVICE").is_none()) {
            command.env("WPE_DRM_DEVICE", card);
        }
        // pictures as graphics buffers, when asked for later (`MEMRIUM_WEB_COPY` keeps to copied pixels)
        let socket = socket_pair().filter(|_| std::env::var_os("MEMRIUM_WEB_COPY").is_none());
        if let Some((_, theirs)) = &socket {
            let fd = theirs.as_raw_fd();
            command.env("MEMRIUM_WEB_BUFFERS", fd.to_string());
            // SAFETY: only fcntl runs between fork and exec; it lets this one descriptor through
            unsafe {
                command.pre_exec(move || if libc::fcntl(fd, libc::F_SETFD, 0) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) });
            }
        }
        let mut child = command.spawn().map_err(|e| format!("the engine did not start: {e}"))?;
        let socket = socket.map(|(ours, _)| ours);
        let to = child.stdin.take().ok_or("no pipe")?;
        let from = child.stdout.take().ok_or("no pipe")?;
        let (tx, said) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                if let Some(mut s) = parse(&line) {
                    if let Said::NewBuffer { buffer, w, h, format, modifier, planes } = &s {
                        let fds = socket.as_ref().map(receive_fds).unwrap_or_default();
                        if fds.len() != planes.len() {
                            continue;
                        }
                        let planes = fds.into_iter().zip(planes).map(|(fd, &(offset, stride))| Plane { fd, offset, stride }).collect();
                        s = Said::Buffer(*buffer, Arc::new(DmaBuf::new(*w, *h, *format, *modifier, planes)));
                    }
                    if tx.send(s).is_err() {
                        return;
                    }
                    waker.wake();
                }
            }
            let _ = tx.send(Said::Ended);
            waker.wake();
        });
        Ok(Engine { child, to, frames_path, frames: None, pip_frames: None, profile, said })
    }

    /// The engine's process number.
    pub fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    pub fn tell(&mut self, line: std::fmt::Arguments<'_>) {
        // (a dead engine is told of by its output ending)
        let _ = writeln!(self.to, "{line}");
    }

    /// The pixels of a frame that was announced; the engine is then free to write the next.
    /// The picture-in-picture's frame, and the engine may write the next.
    pub fn take_pip_frame(&mut self, w: u32, h: u32) -> Option<Vec<u8>> {
        if self.pip_frames.is_none() {
            let mut path = self.frames_path.clone().into_os_string();
            path.push(".pip");
            self.pip_frames = File::open(path).ok();
        }
        let n = w as u64 * h as u64 * 4;
        let mut data = vec![0; usize::try_from(n).ok().filter(|_| n <= SLOT_BYTES)?];
        let read = self.pip_frames.as_ref()?.read_exact_at(&mut data, 0);
        self.tell(format_args!("pipack"));
        read.ok().map(|()| data)
    }

    /// The page's picture, as `snap` left it.
    pub fn snapshot(&self) -> Option<Vec<u8>> {
        let mut path = self.frames_path.clone().into_os_string();
        path.push(".snap");
        let data = std::fs::read(&path).ok();
        let _ = std::fs::remove_file(path);
        data
    }

    pub fn take_frame(&mut self, slot: u64, w: u32, h: u32) -> Option<Vec<u8>> {
        if self.frames.is_none() {
            self.frames = File::open(&self.frames_path).ok();
        }
        let n = w as u64 * h as u64 * 4;
        let mut data = vec![0; usize::try_from(n).ok().filter(|_| n <= SLOT_BYTES)?];
        let read = self.frames.as_ref()?.read_exact_at(&mut data, slot * SLOT_BYTES);
        self.tell(format_args!("ack"));
        read.ok().map(|()| data)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.frames_path);
        let _ = std::fs::remove_file(format!("{}.pip", self.frames_path.display()));
        if self.profile.temporary {
            // (the folder above `data` and `cache` is the profile's own)
            if let Some(dir) = self.profile.data.parent() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_have_their_own_places_and_a_name_is_a_plain_word() {
        assert!(valid_name("work") && valid_name("my-2_x"));
        assert!(!valid_name("") && !valid_name("../x") && !valid_name("a b") && !valid_name("a/b"));
        let (a, b) = (Profile::of("widget-web"), Profile::of("../escape"));
        assert!(a.data.ends_with("memrium/plumule/widget-web"));
        assert!(b.data.ends_with("memrium/plumule/other"));
        assert_ne!(Profile::browser().data, a.data);
        let (t1, t2) = (Profile::temporary(), Profile::temporary());
        assert_ne!(t1.data, t2.data);
        assert!(t1.temporary);
    }

    #[test]
    fn lines_are_read() {
        assert_eq!(parse("frame 3 1 800 600"), Some(Said::Frame { tab: 3, slot: 1, w: 800, h: 600 }));
        assert_eq!(parse("title 1 A page"), Some(Said::Title(1, "A page".into())));
        assert_eq!(parse("history 2 1 0"), Some(Said::History { tab: 2, back: true, forward: false }));
        assert_eq!(parse("status 1 "), Some(Said::Status(1, String::new())));
        assert_eq!(parse("closed 1000000"), Some(Said::Closed(1000000)));
        assert_eq!(parse("frame x"), None);
        assert_eq!(parse("buffer 2 8 4 875713112 0 1 0 32"), Some(Said::NewBuffer { buffer: 2, w: 8, h: 4, format: 875713112, modifier: 0, planes: vec![(0, 32)] }));
        assert_eq!(parse("buffer 2 8 4 875713112 0 5 0 32"), None);
        assert_eq!(parse("dmabuf 1 2"), Some(Said::Dmabuf { tab: 1, buffer: 2 }));
        assert_eq!(parse("menu 2 3"), Some(Said::Menu { tab: 2, editable: true, selection: true }));
        assert_eq!(parse("found 1 12"), Some(Said::Found(1, 12)));
        assert_eq!(parse("icon 1 1 1 0a0b0cff"), Some(Said::Icon { tab: 1, w: 1, h: 1, data: vec![10, 11, 12, 255] }));
        assert_eq!(parse("icon 1 2 1 0a0b0cff"), None);
        assert_eq!(parse("touchicon 3 https://a.org/i.png"), Some(Said::TouchIcon(3, "https://a.org/i.png".into())));
        let text = "a \\n b\nc\r\n ";
        assert_eq!(parse(&format!("copy 1 {}", escape(text))), Some(Said::Copy(text.into())));
    }
}
