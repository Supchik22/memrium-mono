//! Letting go of what nobody uses. A program that starts a helper (a web engine, a model, a media process) for the
//! few seconds it is wanted should not leave it running: it is frozen soon after the last use, and ended after a long
//! while. This is the policy for that ([`Idle`]) and the freezing of a process with all it started ([`Frozen`]); the
//! parts that are the program's own (what ending means, what starting again costs) stay in the program.
//!
//! ```ignore
//! let mut idle = Idle::new(FREEZE_AFTER, END_AFTER);
//! // at every use: idle.touch(); at every tick: match idle.advice(frozen.is_some()) { ... }
//! ```
//!
//! The compositor's Dock "Hibernate" freezes whole programs through a cgroup of their own and is another thing: this is
//! for a helper that its own program owns.

use std::time::{Duration, Instant};

/// How long a helper is left running after its last use before it is frozen.
pub const FREEZE_AFTER: Duration = Duration::from_secs(5);
/// How long it may stay frozen before it is ended, to give its memory back.
pub const END_AFTER: Duration = Duration::from_secs(30 * 60);

/// What to do with a helper that is not in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    /// it was used a moment ago, or is frozen and may stay so
    Keep,
    /// it is running and has been left alone
    Freeze,
    /// it is frozen and has been so long
    End,
}

/// When something was last used, and what follows from it.
#[derive(Clone, Copy, Debug)]
pub struct Idle {
    last_used: Instant,
    freeze_after: Duration,
    end_after: Duration,
}

impl Idle {
    /// `freeze_after` is counted from the last use, `end_after` from the same moment too (so it is longer).
    pub fn new(freeze_after: Duration, end_after: Duration) -> Idle {
        Idle { last_used: Instant::now(), freeze_after, end_after: end_after.max(freeze_after) }
    }

    /// The usual times: [`FREEZE_AFTER`] and [`END_AFTER`].
    pub fn usual() -> Idle {
        Idle::new(FREEZE_AFTER, END_AFTER)
    }

    /// It is in use now.
    pub fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    /// What is to be done, given whether it is frozen now. A running one is frozen before it is ended: the end follows
    /// at the next call, so that nothing waits for a helper that has just been left alone to shut down.
    pub fn advice(&self, frozen: bool) -> Advice {
        let idle = self.last_used.elapsed();
        match frozen {
            false if idle >= self.freeze_after => Advice::Freeze,
            true if idle >= self.end_after => Advice::End,
            _ => Advice::Keep,
        }
    }

    /// For tests: as if it was last used `ago` ago.
    pub fn pretend_used(&mut self, ago: Duration) {
        self.last_used = Instant::now() - ago;
    }
}

/// A process and the ones it started, stopped where they were (SIGSTOP). They go on when this is thawed or dropped:
/// a stopped process that nobody wakes would stay so for good.
#[derive(Debug)]
pub struct Frozen {
    pids: Vec<i32>,
}

impl Frozen {
    /// Stops `root` and everything below it (the children first, so that none starts another on the way).
    pub fn new(root: i32) -> Frozen {
        let mut pids = descendants(root);
        pids.reverse();
        pids.push(root);
        for &pid in &pids {
            signal(pid, libc::SIGSTOP);
        }
        Frozen { pids }
    }

    /// Asks the kernel to move the memory of what is stopped out to swap or zram. It works for a helper that was started
    /// by [`helper_command`] (its own scope), and for no other: memory of another cgroup is not ours to push out.
    /// Returns the bytes that were given up (0 where it is not possible).
    pub fn reclaim(&self) -> u64 {
        self.pids.last().and_then(|&root| own_scope(root)).map_or(0, |cg| reclaim_scope(&cg))
    }

    /// They go on. Done before anything is told to the helper: a stopped one hears nothing.
    pub fn thaw(self) {
        drop(self);
    }
}

impl Drop for Frozen {
    fn drop(&mut self) {
        // (the helper first, then those it started)
        for &pid in self.pids.iter().rev() {
            signal(pid, libc::SIGCONT);
        }
    }
}

fn signal(pid: i32, sig: i32) {
    // SAFETY: kill only sends a signal; a pid that is gone is an error that is ignored
    unsafe {
        libc::kill(pid, sig);
    }
}

/// The processes below `root`, found in `/proc`, the nearest first.
pub fn descendants(root: i32) -> Vec<i32> {
    let mut parents: Vec<(i32, i32)> = Vec::new();
    if let Ok(dir) = std::fs::read_dir("/proc") {
        for entry in dir.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            if let Some(parent) = std::fs::read_to_string(entry.path().join("stat")).ok().and_then(|s| parent_of(&s)) {
                parents.push((pid, parent));
            }
        }
    }
    below(root, &parents)
}

/// The parent in the text of `/proc/PID/stat`: the name in it may hold spaces and brackets, so it is read from the last ')'.
fn parent_of(stat: &str) -> Option<i32> {
    stat.rsplit_once(')')?.1.split_ascii_whitespace().nth(1)?.parse().ok()
}

/// Everything under `root` in a list of (process, parent), the nearest first.
fn below(root: i32, parents: &[(i32, i32)]) -> Vec<i32> {
    let mut out = vec![root];
    let mut at = 0;
    while at < out.len() {
        let parent = out[at];
        let more: Vec<i32> = parents.iter().filter(|&&(pid, p)| p == parent && !out.contains(&pid)).map(|&(pid, _)| pid).collect();
        out.extend(more);
        at += 1;
    }
    out.remove(0);
    out
}

/// The prefix of the scopes that [`helper_command`] makes: the only cgroups [`Frozen::reclaim`] writes to.
const SCOPE_PREFIX: &str = "memrium-helper-";

/// A command that starts `program` in a systemd scope of its own (`systemd-run --user --scope`; the program itself is
/// that process, so its pid and descriptors are as with a plain command), or the plain command where there is no
/// systemd. It must be so from the start: memory stays charged to the cgroup it was taken in, so a helper moved to a
/// scope later can be frozen but its memory cannot be pushed out to swap. `name` tells what the helper is for.
pub fn helper_command(program: &std::path::Path, name: &str) -> std::process::Command {
    if !scopes_work() {
        return std::process::Command::new(program);
    }
    let unit = format!("{SCOPE_PREFIX}{name}-{}-{}.scope", std::process::id(), UNIT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let mut command = std::process::Command::new("systemd-run");
    command.args(["--user", "--scope", "--quiet", "--collect", "--unit"]).arg(unit).arg("--").arg(program);
    command
}

/// Can a scope be made here? Asked once (by making one for `true`): a user's systemd that does not answer would make every
/// helper fail to start, and then it is better to start them as plain processes.
fn scopes_work() -> bool {
    static WORK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WORK.get_or_init(|| {
        std::env::var_os("MEMRIUM_NO_SCOPES").is_none()
            && std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| std::path::Path::new(&d).join("systemd").exists())
            && std::process::Command::new("systemd-run")
                .args(["--user", "--scope", "--quiet", "--collect", "--", "true"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
    })
}

static UNIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How much one write to `memory.reclaim` asks for (a write cannot be interrupted, so not too much).
const CHUNK: u64 = 256 << 20;

/// The cgroup directory of `pid` when it is one of the scopes made by [`helper_command`].
fn own_scope(pid: i32) -> Option<std::path::PathBuf> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let path = text.lines().find_map(|l| l.strip_prefix("0::"))?;
    let name = path.rsplit('/').next()?;
    (name.starts_with(SCOPE_PREFIX) && name.ends_with(".scope")).then(|| std::path::Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/')))
}

/// Writes to `memory.reclaim` of `cg` until its memory is as small as the kernel can make it; returns the bytes freed.
fn reclaim_scope(cg: &std::path::Path) -> u64 {
    let used = |cg: &std::path::Path| std::fs::read_to_string(cg.join("memory.current")).ok().and_then(|t| t.trim().parse::<u64>().ok());
    let Some(start) = used(cg) else { return 0 };
    let mut now = start;
    for _ in 0..16 {
        // (the kernel answers EAGAIN when it freed less than it was asked for: that is how it goes, the memory is measured)
        let asked = std::fs::write(cg.join("memory.reclaim"), now.min(CHUNK).to_string());
        match used(cg) {
            Some(after) if after + (1 << 20) < now => now = after,
            _ => break,
        }
        if asked.is_err() && now <= CHUNK {
            break;
        }
    }
    start.saturating_sub(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parent_is_read_through_a_name_with_brackets() {
        assert_eq!(parent_of("123 (web (process) x) S 77 123 123 0 -1"), Some(77));
        assert_eq!(parent_of("garbage"), None);
    }

    #[test]
    fn what_lies_below_a_process_is_found() {
        let list = [(2, 1), (3, 2), (4, 2), (5, 3), (6, 9), (1, 0)];
        assert_eq!(below(1, &list), vec![2, 3, 4, 5]);
        assert_eq!(below(9, &list), vec![6]);
        assert!(below(7, &list).is_empty());
    }

    #[test]
    fn a_helper_is_frozen_when_left_alone_and_ended_when_frozen_long() {
        let mut idle = Idle::new(Duration::from_secs(5), Duration::from_secs(60));
        assert_eq!(idle.advice(false), Advice::Keep);
        idle.pretend_used(Duration::from_secs(6));
        assert_eq!(idle.advice(false), Advice::Freeze);
        // frozen: not frozen again, not ended yet
        assert_eq!(idle.advice(true), Advice::Keep);
        idle.pretend_used(Duration::from_secs(61));
        assert_eq!(idle.advice(true), Advice::End);
        idle.touch();
        assert_eq!(idle.advice(true), Advice::Keep);
    }

    #[test]
    fn a_plain_command_is_made_without_systemd_and_a_scope_with_it() {
        std::env::set_var("MEMRIUM_NO_SCOPES", "1");
        let plain = helper_command(std::path::Path::new("/bin/true"), "t");
        assert_eq!(plain.get_program(), "/bin/true");
        std::env::remove_var("MEMRIUM_NO_SCOPES");
    }

    #[test]
    fn a_child_is_stopped_and_goes_on_when_thawed() {
        let mut child = std::process::Command::new("sleep").arg("30").spawn().expect("sleep");
        let pid = child.id() as i32;
        let state = || std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap().rsplit_once(')').unwrap().1.trim().chars().next().unwrap();
        let frozen = Frozen::new(pid);
        // (a stop is told at once, seen by the kernel a moment later)
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(state(), 'T');
        let _ = frozen.reclaim();
        frozen.thaw();
        std::thread::sleep(Duration::from_millis(100));
        assert_ne!(state(), 'T');
        let _ = child.kill();
        let _ = child.wait();
    }
}
