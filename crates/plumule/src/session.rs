//! A session: the engine kept for a program that takes pictures of pages again and again (a widget that shows a piece of
//! the web). Nobody wants the engine between the pictures, so it rests: after a short while it is frozen (stopped, its
//! memory is not touched), after a long one it is gone. The next picture thaws it, or starts it anew.

use crate::engine::Engine;
use crate::snapshot::{self, Snapshot};
use chebrium::app::Waker;
use std::time::{Duration, Instant};

/// How long the engine is left running after a picture before it is frozen.
pub const FREEZE_AFTER: Duration = Duration::from_secs(5);
/// How long it may be frozen before it is ended, to give its memory back.
pub const END_AFTER: Duration = Duration::from_secs(30 * 60);

/// What the engine is doing between pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// not started, or ended
    Away,
    Running,
    Frozen,
}

pub struct Session {
    engine: Option<Engine>,
    /// the processes that were stopped, as they were when the engine was frozen
    stopped: Vec<i32>,
    last_used: Instant,
    /// the number of the next page: one that the engine has not seen
    next_page: u32,
}

impl Session {
    pub fn new() -> Session {
        Session { engine: None, stopped: Vec::new(), last_used: Instant::now(), next_page: 1 }
    }

    pub fn state(&self) -> State {
        match (&self.engine, self.stopped.is_empty()) {
            (None, _) => State::Away,
            (Some(_), true) => State::Running,
            (Some(_), false) => State::Frozen,
        }
    }

    /// The picture of `url`; the engine is thawed or started for it.
    pub fn take(&mut self, url: &str, w: u32, h: u32, scale: f64, patience: Duration) -> Result<Snapshot, String> {
        self.thaw();
        if self.engine.is_none() {
            self.engine = Some(Engine::start(Waker::detached())?);
            self.next_page = 1;
        }
        let page = self.next_page;
        self.next_page += 1;
        let result = snapshot::take_in(self.engine.as_mut().expect("started above"), page, url, w, h, scale, patience);
        if result.as_ref().is_err_and(|e| e.contains("engine")) {
            // (a stopped engine is of no use: the next picture starts another)
            self.engine = None;
        }
        self.last_used = Instant::now();
        result
    }

    /// To be called now and then (every few seconds is enough): freezes an engine that has been left alone, and ends one
    /// that has been frozen long. Returns the state it is in now.
    pub fn rest(&mut self) -> State {
        let idle = self.last_used.elapsed();
        match self.state() {
            State::Running if idle >= FREEZE_AFTER => self.freeze(),
            State::Frozen if idle >= END_AFTER => self.end(),
            _ => {}
        }
        self.state()
    }

    /// The engine and all it started stop where they are.
    pub fn freeze(&mut self) {
        if let Some(engine) = self.engine.as_ref().filter(|_| self.stopped.is_empty()) {
            let mut all = descendants(engine.pid());
            // (the children first: the engine would not be stopped before it could start another)
            all.reverse();
            all.push(engine.pid());
            for &pid in &all {
                signal(pid, libc::SIGSTOP);
            }
            self.stopped = all;
        }
    }

    /// They go on. Done before the engine is told anything: a stopped one hears nothing.
    pub fn thaw(&mut self) {
        // (the engine first, then those it started)
        for pid in self.stopped.drain(..).rev() {
            signal(pid, libc::SIGCONT);
        }
    }

    /// The engine is ended.
    pub fn end(&mut self) {
        self.thaw();
        self.engine = None;
    }
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

fn signal(pid: i32, sig: i32) {
    // SAFETY: kill only sends a signal; a pid that is gone is an error that is ignored
    unsafe {
        libc::kill(pid, sig);
    }
}

/// The processes below `root`, found in `/proc`: the web and network processes of the engine.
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
    fn a_session_that_took_nothing_is_away_and_rests_so() {
        let mut s = Session::new();
        assert_eq!(s.state(), State::Away);
        assert_eq!(s.rest(), State::Away);
    }

    /// Needs the engine (`cargo test -p plumule -- --ignored`): two pictures from one engine, frozen between them.
    #[test]
    #[ignore]
    fn one_engine_takes_two_pictures_and_sleeps_between() {
        let dir = std::env::temp_dir().join(format!("plumule-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = |name: &str, colour: &str| {
            let f = dir.join(name);
            std::fs::write(&f, format!("<body style='margin:0;background:{colour}'></body>")).unwrap();
            format!("file://{}", f.display())
        };
        let mut s = Session::new();
        let a = s.take(&page("a.html", "#ff0000"), 200, 100, 1.0, Duration::from_secs(30)).unwrap();
        assert_eq!(&a.bgra[..4], [0, 0, 255, 255]);
        assert_eq!(s.state(), State::Running);
        s.last_used = Instant::now() - FREEZE_AFTER;
        assert_eq!(s.rest(), State::Frozen);
        let b = s.take(&page("b.html", "#00ff00"), 200, 100, 1.0, Duration::from_secs(30)).unwrap();
        assert_eq!(&b.bgra[..4], [0, 255, 0, 255]);
        s.last_used = Instant::now() - FREEZE_AFTER;
        assert_eq!(s.rest(), State::Frozen);
        s.last_used = Instant::now() - END_AFTER;
        assert_eq!(s.rest(), State::Away);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
