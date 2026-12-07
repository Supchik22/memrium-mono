//! Turns what a player says now and then into plays.

use crate::Play;

/// Shorter than this is not worth a line.
const LEAST_MS: u64 = 5_000;
/// A pause this long ends the play; going on later is a new one.
const LONG_PAUSE_MS: u64 = 30 * 60_000;
/// How near the start or the end counts as "at" it.
const NEAR_MS: u64 = 5_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length_ms: u64,
    pub position_ms: Option<u64>,
}

struct Current {
    seen: Snapshot,
    start: i64,
    offset_min: i32,
    played_ms: u64,
    /// the clock at the last word from the player
    at: u64,
}

/// One per player.
#[derive(Default)]
pub struct Tracker {
    current: Option<Current>,
}

fn same(a: &Snapshot, b: &Snapshot) -> bool {
    // browsers tell the title first and the rest a moment later: filling a blank is not another track
    let fits = |x: &str, y: &str| x == y || x.is_empty() || y.is_empty();
    a.title == b.title && fits(&a.artist, &b.artist) && fits(&a.album, &b.album)
}

impl Tracker {
    /// What the player says at `now_ms` (any steady clock) and `unix` seconds; `None` when it is gone or silent.
    /// Returns the play that this ended.
    pub fn update(&mut self, player: &str, snapshot: Option<Snapshot>, now_ms: u64, unix: i64, offset_min: i32) -> Option<Play> {
        let snapshot = snapshot.filter(|s| !s.title.trim().is_empty());
        let mut ended = false;
        // how much of a repeated track was already heard before we were told
        let mut head = 0;
        if let Some(c) = &mut self.current {
            let gap = now_ms.saturating_sub(c.at);
            // where the track should be by now
            let expected = c.seen.position_ms.map(|p| p + if c.seen.playing { gap } else { 0 });
            if c.seen.playing {
                // a gap cannot hold more than was left of the track (the player may have died without a word)
                let left = match (c.seen.length_ms, c.seen.position_ms) {
                    (0, _) => u64::MAX,
                    (len, pos) => len.saturating_sub(pos.unwrap_or(0)) + NEAR_MS,
                };
                c.played_ms += gap.min(left);
            }
            c.at = now_ms;
            ended = match &snapshot {
                None => true,
                Some(s) => {
                    let len = c.seen.length_ms;
                    // the same track from the top again, after it was nearly over: repeat (and clearly behind where it should be, or a
                    // track shorter than twice NEAR_MS would look repeated all the time it plays)
                    // (told late, it is already as far in as the old one would be past its end)
                    let again = match (s.position_ms, expected) {
                        (Some(p), Some(e)) => len > 0 && e + NEAR_MS >= len && p + NEAR_MS < e && p < e.saturating_sub(len) + NEAR_MS,
                        _ => false,
                    };
                    if again && same(&c.seen, s) {
                        head = s.position_ms.unwrap_or(0).min(gap);
                    }
                    !same(&c.seen, s) || again || (!c.seen.playing && gap > LONG_PAUSE_MS)
                }
            };
        }
        let play = if ended { self.flush(player) } else { None };
        match (&mut self.current, snapshot) {
            (Some(c), Some(mut s)) => {
                let keep = |new: &mut String, old: &str| {
                    if new.is_empty() {
                        *new = old.to_string();
                    }
                };
                keep(&mut s.artist, &c.seen.artist);
                keep(&mut s.album, &c.seen.album);
                if s.length_ms == 0 {
                    s.length_ms = c.seen.length_ms;
                }
                c.seen = s;
            }
            // a track counts from when it is first heard, not from when it is merely shown
            (None, Some(s)) if s.playing => {
                self.current = Some(Current { seen: s, start: unix - (head / 1000) as i64, offset_min, played_ms: head, at: now_ms });
            }
            _ => {}
        }
        play
    }

    /// Ends what is going on, as it is known now (the recorder is stopping).
    pub fn flush(&mut self, player: &str) -> Option<Play> {
        let play = self.peek(player);
        self.current = None;
        play
    }

    /// What `flush` would give now, leaving it going on: kept on disk now and then, so that a player killed in the
    /// middle of a song still has that song in the journal (see `Journal::adopt`).
    pub fn peek(&self, player: &str) -> Option<Play> {
        let c = self.current.as_ref()?;
        (c.played_ms >= LEAST_MS).then(|| Play {
            v: 1,
            device: String::new(),
            seq: 0,
            player: player.into(),
            title: c.seen.title.clone(),
            artist: c.seen.artist.clone(),
            album: c.seen.album.clone(),
            length_ms: c.seen.length_ms,
            start: c.start,
            offset_min: c.offset_min,
            played_ms: c.played_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, playing: bool, position: u64) -> Option<Snapshot> {
        Some(Snapshot { playing, title: title.into(), artist: "A".into(), album: String::new(), length_ms: 200_000, position_ms: Some(position) })
    }

    fn feed(t: &mut Tracker, s: Option<Snapshot>, at: u64) -> Option<Play> {
        t.update("p", s, at, at as i64 / 1000, 120)
    }

    #[test]
    fn pauses_and_seeks_do_not_count() {
        let mut t = Tracker::default();
        assert!(feed(&mut t, song("one", true, 0), 0).is_none());
        feed(&mut t, song("one", false, 60_000), 60_000);
        feed(&mut t, song("one", true, 60_000), 600_000);
        feed(&mut t, song("one", true, 180_000), 610_000);
        let p = feed(&mut t, song("two", true, 0), 620_000).unwrap();
        assert_eq!((p.title.as_str(), p.played_ms, p.start), ("one", 80_000, 0));
    }

    #[test]
    fn repeat_makes_two_plays_and_a_flash_makes_none() {
        let mut t = Tracker::default();
        feed(&mut t, song("one", true, 0), 0);
        assert_eq!(feed(&mut t, song("one", true, 200), 200_200).unwrap().played_ms, 200_200);
        assert!(feed(&mut t, song("skipped", true, 0), 203_000).is_none());
        assert!(feed(&mut t, None, 204_000).is_none());
    }

    #[test]
    fn a_repeat_told_late_is_still_a_repeat() {
        let mut t = Tracker::default();
        feed(&mut t, song("one", true, 190_000), 0);
        assert!(feed(&mut t, song("one", true, 12_000), 22_000).is_some());
        assert_eq!(feed(&mut t, None, 30_000).unwrap().played_ms, 20_000);
    }

    #[test]
    fn going_back_to_the_start_early_is_the_same_play() {
        let mut t = Tracker::default();
        feed(&mut t, song("one", true, 0), 0);
        assert!(feed(&mut t, song("one", true, 0), 20_000).is_none());
        assert_eq!(feed(&mut t, None, 30_000).unwrap().played_ms, 30_000);
    }

    #[test]
    fn a_silent_death_cannot_count_for_hours() {
        let mut t = Tracker::default();
        feed(&mut t, song("one", true, 150_000), 0);
        assert_eq!(feed(&mut t, None, 10_000_000).unwrap().played_ms, 55_000);
    }

    #[test]
    fn a_paused_track_is_not_a_play_and_late_tags_are_the_same_track() {
        let mut t = Tracker::default();
        feed(&mut t, song("one", false, 0), 0);
        assert!(feed(&mut t, None, 100_000).is_none());
        let mut early = song("two", true, 0).unwrap();
        early.artist.clear();
        feed(&mut t, Some(early), 100_000);
        assert!(feed(&mut t, song("two", true, 1_000), 101_000).is_none());
        assert_eq!(feed(&mut t, None, 120_000).unwrap().artist, "A");
    }

    #[test]
    fn a_short_track_played_to_its_end_is_written_when_the_queue_stops() {
        let mut t = Tracker::default();
        let snap = |playing, pos| Some(Snapshot { playing, title: "s".into(), artist: String::new(), album: String::new(), length_ms: 7_994, position_ms: Some(pos) });
        let mut at = 100;
        let mut pos = 0;
        assert!(feed(&mut t, snap(true, 0), at).is_none());
        while pos < 7_700 {
            at += 16;
            pos += 16;
            assert!(feed(&mut t, snap(true, pos), at).is_none());
        }
        at += 60;
        assert!(feed(&mut t, snap(false, 7_994), at).is_none());
        let p = feed(&mut t, None, at + 1).expect("written");
        assert!(p.played_ms > 7_000);
    }
}
