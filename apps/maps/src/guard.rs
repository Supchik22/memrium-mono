//! The guard over the satellites. In Ukraine the satellite signals are jammed (drowned: the fix goes vague or stops)
//! and spoofed (faked: the fix jumps to an airport or the sea, sometimes with a shifted clock) whenever missiles and
//! drones fly. The guard takes every source apart (the phone's satellites, the phone's Wi-Fi and towers, the
//! computer's location service), judges the satellite fixes and says what to show and how far to trust it:
//!
//! - jammed: few satellites used, weak signals, or a vague fix;
//! - spoofed: a jump faster than anything travels, a fix far from where Wi-Fi and the towers put the phone, a clock
//!   seconds away from the network's, or a sky where every signal is equally strong (one fake transmitter);
//! - after a spoofed fix the satellites are believed again only when Wi-Fi agrees with them, or when they come back
//!   near (within 3 km of) the last trusted place. One who travelled far during a long fake with no Wi-Fi around
//!   stays "unconfirmed" until a Wi-Fi fix agrees: the guard cannot tell a slow fake from a real trip alone.
//!
//! What is shown when the satellites are not trusted: the best of the Wi-Fi/towers fix, the computer's guess and the
//! last trusted fix with its doubt grown by the time since (walking pace). Pure logic, no threads, no clocks of its own:
//! every call gets `now` (seconds since the epoch).

use crate::location::{Fix, Source};
use link_sky::Sky;

/// The receiver's sky, as the phone reports it (see link_core::proto::Sky).
pub mod link_sky {
    #[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
    pub struct Sky {
        pub seen: u16,
        pub used: u16,
        pub cn0: f32,
        pub spread: f32,
    }
}

/// Why the satellites are not believed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alarm {
    Clear,
    /// drowned: weak, few or vague
    Jammed,
    /// faked, and the way it showed
    Spoofed(Sign),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    /// moved faster than anything on the ground
    Jump,
    /// far from where Wi-Fi and the towers put the phone
    Disagrees,
    /// the satellite time is off the network's
    Clock,
    /// every signal equally strong
    Sky,
}

/// Faster than this (m/s, ~300 km/h) is not travel.
const MAX_SPEED: f64 = 85.0;
/// When coming back after a spoofed stretch: no faster than a car, and no farther than this (m) from the last trusted
/// place (a fake that creeps slowly would otherwise pass in the end); farther, only Wi-Fi can confirm.
const BACK_SPEED: f64 = 40.0;
const BACK_REACH: f64 = 3000.0;
/// The satellite clock may be off the network's by this much (s) before it counts as faked.
const MAX_SKEW: f32 = 10.0;
/// A satellite fix vaguer than this (m) is a drowned one.
const VAGUE: f64 = 150.0;
/// Fresh: a satellite fix this old (s) is no longer "now"; a Wi-Fi one; the computer's.
const GNSS_FRESH: u64 = 30;
const NET_FRESH: u64 = 120;
const COMPUTER_FRESH: u64 = 300;
/// The doubt round the last trusted fix grows at walking pace (m/s), up to a limit (m).
const DRIFT: f64 = 1.4;
const DRIFT_MAX: f64 = 5000.0;

/// What to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub fix: Fix,
    pub alarm: Alarm,
    /// the fix is the last trusted one held while nothing better is there (its doubt grown)
    pub held: bool,
}

#[derive(Default)]
pub struct Guard {
    trusted: Option<Fix>,
    gnss: Option<Fix>,
    network: Option<Fix>,
    computer: Option<Fix>,
    alarm: Option<Alarm>,
    /// when the last satellite fix came in (s), for "the satellites went quiet"
    heard: u64,
}

fn distance(a: &Fix, b: &Fix) -> f64 {
    let r = 6_371_000.0;
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let (dp, dl) = ((b.lat - a.lat).to_radians(), (b.lon - a.lon).to_radians());
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().asin()
}

/// Could one get from `a` to `b` at `speed`, allowing for both doubts?
fn reachable(a: &Fix, b: &Fix, speed: f64) -> bool {
    let dt = b.at.saturating_sub(a.at).max(1) as f64;
    (distance(a, b) - a.acc - b.acc).max(0.0) <= speed * dt
}

/// Do two fixes put the phone in the same place?
fn agree(a: &Fix, b: &Fix) -> bool {
    distance(a, b) <= (2.0 * (a.acc + b.acc)).max(1000.0)
}

impl Guard {
    pub fn alarm(&self) -> Alarm {
        self.alarm.unwrap_or(Alarm::Clear)
    }

    /// Forget everything (the person erased the position).
    pub fn reset(&mut self) {
        *self = Guard::default();
    }

    /// Starts from a remembered fix (shown held until something fresh comes).
    pub fn remember(&mut self, f: Fix) {
        self.trusted = Some(f);
    }

    /// A fix from the phone's Wi-Fi and towers.
    pub fn network(&mut self, f: Fix) {
        self.network = Some(f);
    }

    /// A fix from the computer's location service.
    pub fn computer(&mut self, f: Fix) {
        self.computer = Some(f);
    }

    /// A fix from the phone's satellites, with what the receiver hears and the clock difference.
    pub fn gnss(&mut self, f: Fix, sky: Option<Sky>, skew: Option<f32>, now: u64) {
        self.gnss = Some(f);
        self.heard = now;
        let jammed = f.acc > VAGUE || sky.is_some_and(|s| s.used < 4 || (s.cn0 > 0.0 && s.cn0 < 18.0));
        let fresh_net = self.network.filter(|n| now.saturating_sub(n.at) <= NET_FRESH);
        let sign = if skew.is_some_and(|k| k.abs() > MAX_SKEW) {
            Some(Sign::Clock)
        } else if sky.is_some_and(|s| s.used >= 5 && s.cn0 > 45.0 && s.spread < 1.0) {
            Some(Sign::Sky)
        } else if fresh_net.is_some_and(|n| !agree(&n, &f)) {
            Some(Sign::Disagrees)
        } else {
            None
        };
        if let Some(sign) = sign {
            self.alarm = Some(Alarm::Spoofed(sign));
            return;
        }
        if jammed {
            // (a spoofed state stays until the satellites prove right again)
            if !matches!(self.alarm, Some(Alarm::Spoofed(_))) {
                self.alarm = Some(Alarm::Jammed);
            }
            return;
        }
        let confirmed = fresh_net.is_some_and(|n| agree(&n, &f));
        match self.alarm {
            Some(Alarm::Spoofed(_)) => {
                // believed again only when Wi-Fi agrees or they came back near the last trusted place
                let back = self.trusted.is_some_and(|t| reachable(&t, &f, BACK_SPEED) && (distance(&t, &f) - t.acc - f.acc) <= BACK_REACH);
                if confirmed || back {
                    self.trust(f);
                }
            }
            _ => match self.trusted {
                Some(t) if !confirmed && !reachable(&t, &f, MAX_SPEED) => self.alarm = Some(Alarm::Spoofed(Sign::Jump)),
                _ => self.trust(f),
            },
        }
    }

    fn trust(&mut self, f: Fix) {
        self.trusted = Some(f);
        self.alarm = Some(Alarm::Clear);
    }

    /// The satellites went quiet (no fix for a while) while Wi-Fi still answers: that is jamming too.
    fn quiet(&self, now: u64) -> bool {
        self.heard > 0 && now.saturating_sub(self.heard) > GNSS_FRESH
    }

    /// What to show now.
    pub fn shown(&self, now: u64) -> Option<Shown> {
        let mut alarm = self.alarm();
        if alarm == Alarm::Clear && self.quiet(now) && self.network.is_some_and(|n| now.saturating_sub(n.at) <= NET_FRESH) {
            alarm = Alarm::Jammed;
        }
        if alarm == Alarm::Clear {
            if let Some(t) = self.trusted.filter(|t| t.source == Source::Satellites && now.saturating_sub(t.at) <= GNSS_FRESH) {
                return Some(Shown { fix: t, alarm, held: false });
            }
        }
        // the others, each with its doubt; the smallest wins
        let mut best: Option<Shown> = None;
        // (a held fix is a guess about where one walked since: a fresh one of up to twice its doubt is preferred)
        let weight = |s: &Shown| if s.held { s.fix.acc * 2.0 } else { s.fix.acc };
        let mut offer = |f: Fix, held: bool| {
            let s = Shown { fix: f, alarm, held };
            if best.map_or(true, |b| weight(&s) < weight(&b)) {
                best = Some(s);
            }
        };
        if let Some(n) = self.network.filter(|n| now.saturating_sub(n.at) <= NET_FRESH) {
            offer(n, false);
        }
        if let Some(c) = self.computer.filter(|c| now.saturating_sub(c.at) <= COMPUTER_FRESH) {
            offer(c, false);
        }
        if let Some(t) = self.trusted {
            let grown = (t.acc + now.saturating_sub(t.at) as f64 * DRIFT).min(DRIFT_MAX.max(t.acc));
            offer(Fix { acc: grown, ..t }, true);
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KYIV: (f64, f64) = (50.4501, 30.5234);

    fn at(lat: f64, lon: f64, acc: f64, t: u64, source: Source) -> Fix {
        Fix { lat, lon, acc, at: t, phone: true, source }
    }

    fn sat(lat: f64, lon: f64, t: u64) -> Fix {
        at(lat, lon, 6.0, t, Source::Satellites)
    }

    fn wifi(lat: f64, lon: f64, t: u64) -> Fix {
        at(lat, lon, 40.0, t, Source::Network)
    }

    fn good_sky() -> Option<Sky> {
        Some(Sky { seen: 30, used: 14, cn0: 36.0, spread: 5.0 })
    }

    #[test]
    fn a_calm_sky_is_believed() {
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), good_sky(), Some(-0.3), 100);
        g.gnss(sat(KYIV.0 + 0.0005, KYIV.1, 110), good_sky(), Some(-0.3), 110);
        let s = g.shown(111).unwrap();
        assert_eq!(s.alarm, Alarm::Clear);
        assert_eq!(s.fix.source, Source::Satellites);
        assert!(!s.held);
    }

    #[test]
    fn a_jump_to_the_airport_is_refused_and_the_last_place_is_held() {
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), good_sky(), None, 100);
        // Boryspil airport, 30 km away, 10 s later
        g.gnss(sat(50.345, 30.894, 110), good_sky(), None, 110);
        assert_eq!(g.alarm(), Alarm::Spoofed(Sign::Jump));
        let s = g.shown(110).unwrap();
        assert!(s.held);
        assert!((s.fix.lat - KYIV.0).abs() < 1e-9);
        // its doubt grows with the time
        let later = g.shown(400).unwrap();
        assert!(later.fix.acc > s.fix.acc + 300.0);
        // the faked place stays faked as long as it lasts, even after so long that the speed alone would allow it
        g.gnss(sat(50.345, 30.894, 2000), good_sky(), None, 2000);
        assert!(matches!(g.alarm(), Alarm::Spoofed(_)));
    }

    #[test]
    fn wifi_wins_over_faked_satellites() {
        let mut g = Guard::default();
        g.network(wifi(KYIV.0, KYIV.1, 100));
        // spoofed into the sea
        g.gnss(sat(46.0, 31.5, 101), good_sky(), None, 101);
        assert_eq!(g.alarm(), Alarm::Spoofed(Sign::Disagrees));
        let s = g.shown(102).unwrap();
        assert_eq!(s.fix.source, Source::Network);
        assert!(!s.held);
    }

    #[test]
    fn the_satellites_are_believed_again_when_wifi_agrees() {
        let mut g = Guard::default();
        g.network(wifi(KYIV.0, KYIV.1, 100));
        g.gnss(sat(46.0, 31.5, 101), good_sky(), None, 101);
        g.network(wifi(KYIV.0, KYIV.1, 200));
        g.gnss(sat(KYIV.0 + 0.0002, KYIV.1, 201), good_sky(), None, 201);
        assert_eq!(g.alarm(), Alarm::Clear);
        assert_eq!(g.shown(202).unwrap().fix.source, Source::Satellites);
    }

    #[test]
    fn coming_back_near_the_last_place_ends_the_alarm_without_wifi() {
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), good_sky(), None, 100);
        g.gnss(sat(50.345, 30.894, 110), good_sky(), None, 110);
        g.gnss(sat(KYIV.0 + 0.003, KYIV.1, 300), good_sky(), None, 300);
        assert_eq!(g.alarm(), Alarm::Clear);
    }

    #[test]
    fn a_shifted_clock_and_a_too_even_sky_are_fakes() {
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), good_sky(), Some(-37.0), 100);
        assert_eq!(g.alarm(), Alarm::Spoofed(Sign::Clock));
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), Some(Sky { seen: 12, used: 10, cn0: 48.0, spread: 0.4 }), None, 100);
        assert_eq!(g.alarm(), Alarm::Spoofed(Sign::Sky));
    }

    #[test]
    fn jamming_shows_wifi_and_says_so() {
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), good_sky(), None, 100);
        // drowned: two satellites, weak, a vague fix
        g.gnss(at(KYIV.0 + 0.01, KYIV.1, 900.0, 120, Source::Satellites), Some(Sky { seen: 6, used: 2, cn0: 14.0, spread: 2.0 }), None, 120);
        g.network(wifi(KYIV.0 + 0.0003, KYIV.1, 121));
        assert_eq!(g.alarm(), Alarm::Jammed);
        let s = g.shown(122).unwrap();
        assert_eq!(s.alarm, Alarm::Jammed);
        assert_eq!(s.fix.source, Source::Network);
    }

    #[test]
    fn satellites_that_went_quiet_count_as_jammed() {
        let mut g = Guard::default();
        g.gnss(sat(KYIV.0, KYIV.1, 100), good_sky(), None, 100);
        g.network(wifi(KYIV.0, KYIV.1, 160));
        let s = g.shown(161).unwrap();
        assert_eq!(s.alarm, Alarm::Jammed);
        assert_eq!(s.fix.source, Source::Network);
    }

    #[test]
    fn the_computer_alone_is_shown_as_it_is() {
        let mut g = Guard::default();
        g.computer(at(47.5, 33.9, 25_000.0, 100, Source::Computer));
        let s = g.shown(101).unwrap();
        assert_eq!(s.alarm, Alarm::Clear);
        assert_eq!(s.fix.source, Source::Computer);
    }
}
