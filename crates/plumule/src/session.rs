//! A session: the engine kept for a program that takes pictures of pages again and again (a widget that shows a piece of
//! the web). Nobody wants the engine between the pictures, so it rests: after a short while it is frozen (stopped, its
//! memory is not touched), after a long one it is gone. The next picture thaws it, or starts it anew.

use crate::engine::{Engine, Profile};
use crate::snapshot::{self, Snapshot};
use chebrium::app::Waker;
use chebrium::sleep::{Advice, Frozen, Idle};
use std::time::Duration;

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
    /// the engine and its processes, while they are stopped
    frozen: Option<Frozen>,
    idle: Idle,
    /// the number of the next page: one that the engine has not seen
    next_page: u32,
    profile: String,
}

impl Session {
    /// A session with a profile of its own, `widget-web`: what its pages keep (logins, say) stays between runs of
    /// the program that has it, and meets nothing of the browser or of other programs.
    pub fn new(profile: &str) -> Session {
        Session { engine: None, frozen: None, idle: Idle::usual(), next_page: 1, profile: profile.to_string() }
    }

    pub fn state(&self) -> State {
        match (&self.engine, &self.frozen) {
            (None, _) => State::Away,
            (Some(_), None) => State::Running,
            (Some(_), Some(_)) => State::Frozen,
        }
    }

    /// The picture of `url`; the engine is thawed or started for it.
    pub fn take(&mut self, url: &str, w: u32, h: u32, scale: f64, patience: Duration) -> Result<Snapshot, String> {
        self.thaw();
        if self.engine.is_none() {
            self.engine = Some(Engine::start_in(Waker::detached(), Profile::of(&self.profile))?);
            self.next_page = 1;
        }
        let page = self.next_page;
        self.next_page += 1;
        let result = snapshot::take_in(self.engine.as_mut().expect("started above"), page, url, w, h, scale, patience);
        if result.as_ref().is_err_and(|e| e.contains("engine")) {
            // (a stopped engine is of no use: the next picture starts another)
            self.engine = None;
        }
        self.idle.touch();
        result
    }

    /// To be called now and then (every few seconds is enough): freezes an engine that has been left alone, and ends one
    /// that has been frozen long. Returns the state it is in now.
    pub fn rest(&mut self) -> State {
        if self.engine.is_some() {
            match self.idle.advice(self.frozen.is_some()) {
                Advice::Freeze => self.freeze(),
                Advice::End => self.end(),
                Advice::Keep => {}
            }
        }
        self.state()
    }

    /// The engine and all it started stop where they are, and their memory is sent to swap as far as the kernel lets.
    pub fn freeze(&mut self) {
        if let Some(engine) = self.engine.as_ref().filter(|_| self.frozen.is_none()) {
            let frozen = Frozen::new(engine.pid());
            frozen.reclaim();
            self.frozen = Some(frozen);
        }
    }

    /// They go on. Done before the engine is told anything: a stopped one hears nothing.
    pub fn thaw(&mut self) {
        self.frozen = None;
    }

    /// The engine is ended.
    pub fn end(&mut self) {
        self.thaw();
        self.engine = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chebrium::sleep::{END_AFTER, FREEZE_AFTER};

    #[test]
    fn a_session_that_took_nothing_is_away_and_rests_so() {
        let mut s = Session::new("test");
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
        let mut s = Session::new("test");
        let a = s.take(&page("a.html", "#ff0000"), 200, 100, 1.0, Duration::from_secs(30)).unwrap();
        assert_eq!(&a.bgra[..4], [0, 0, 255, 255]);
        assert_eq!(s.state(), State::Running);
        s.idle.pretend_used(FREEZE_AFTER);
        assert_eq!(s.rest(), State::Frozen);
        let b = s.take(&page("b.html", "#00ff00"), 200, 100, 1.0, Duration::from_secs(30)).unwrap();
        assert_eq!(&b.bgra[..4], [0, 255, 0, 255]);
        s.idle.pretend_used(FREEZE_AFTER);
        assert_eq!(s.rest(), State::Frozen);
        s.idle.pretend_used(END_AFTER);
        assert_eq!(s.rest(), State::Away);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(Profile::of("test").data);
    }
}
