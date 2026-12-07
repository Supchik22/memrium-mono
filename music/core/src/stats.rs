//! What the journal says about a stretch of time.

use std::collections::HashMap;

use crate::Play;

/// Heard enough of it to call it a listen.
pub fn listened(p: &Play) -> bool {
    match p.length_ms {
        0 => p.played_ms >= 30_000,
        len => p.played_ms >= (len / 2).min(240_000),
    }
}

/// Year and month where it was played.
pub fn month_of(p: &Play) -> (i32, u32) {
    let (y, m, _) = date_of(p);
    (y, m)
}

/// Year, month and day where it was played (its own time zone).
pub fn date_of(p: &Play) -> (i32, u32, u32) {
    civil((p.start + p.offset_min as i64 * 60).div_euclid(86_400))
}

/// Days in a month of a year.
pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Year, month and day of a moment (seconds since the epoch) at `offset_min` minutes east of UTC.
pub fn date_at(unix: i64, offset_min: i32) -> (i32, u32, u32) {
    civil((unix + offset_min as i64 * 60).div_euclid(86_400))
}

fn civil(days: i64) -> (i32, u32, u32) {
    // Howard Hinnant's days-to-date
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + i64::from(month <= 2)) as i32, month, day)
}

#[derive(Debug, Default, PartialEq)]
pub struct Total {
    pub listens: u32,
    pub played_ms: u64,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub all: Total,
    /// most listened first
    pub tracks: Vec<((String, String), Total)>,
    pub artists: Vec<(String, Total)>,
    pub months: [u64; 12],
}

fn ranked<K: Ord>(map: HashMap<K, Total>) -> Vec<(K, Total)> {
    let mut all: Vec<_> = map.into_iter().collect();
    all.sort_by(|a, b| (b.1.listens, b.1.played_ms).cmp(&(a.1.listens, a.1.played_ms)).then_with(|| a.0.cmp(&b.0)));
    all
}

pub fn summary(plays: &[Play], year: Option<i32>) -> Summary {
    let mut out = Summary::default();
    let (mut tracks, mut artists) = (HashMap::<(String, String), Total>::new(), HashMap::<String, Total>::new());
    for p in plays {
        let (y, m) = month_of(p);
        if year.is_some_and(|want| want != y) {
            continue;
        }
        out.months[m as usize - 1] += p.played_ms;
        let count = |t: &mut Total| {
            t.listens += u32::from(listened(p));
            t.played_ms += p.played_ms;
        };
        count(&mut out.all);
        count(tracks.entry((p.title.clone(), p.artist.clone())).or_default());
        if !p.artist.is_empty() {
            count(artists.entry(p.artist.clone()).or_default());
        }
    }
    out.tracks = ranked(tracks);
    out.artists = ranked(artists);
    out
}

/// A stretch of time to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Month(i32, u32),
    Year(i32),
    All,
}

impl Span {
    fn holds(&self, (y, m, _): (i32, u32, u32)) -> bool {
        match *self {
            Span::Month(sy, sm) => (y, m) == (sy, sm),
            Span::Year(sy) => y == sy,
            Span::All => true,
        }
    }

    /// The span before (`-1`) or after (`1`) this one; `All` stays.
    pub fn step(&self, by: i32) -> Span {
        match *self {
            Span::Month(y, m) => {
                let i = y * 12 + m as i32 - 1 + by;
                Span::Month(i.div_euclid(12), (i.rem_euclid(12) + 1) as u32)
            }
            Span::Year(y) => Span::Year(y + by),
            Span::All => Span::All,
        }
    }
}

/// What a span holds, for the statistics page and the year in review.
#[derive(Debug, Default)]
pub struct Report {
    pub all: Total,
    /// (title, artist), most listened first
    pub tracks: Vec<((String, String), Total)>,
    pub artists: Vec<(String, Total)>,
    /// (album, artist)
    pub albums: Vec<((String, String), Total)>,
    /// time played per day of a month, per month of a year, or per year from `first_year` on (all time)
    pub bars: Vec<u64>,
    pub first_year: i32,
    /// days on which anything was played
    pub days: u32,
}

/// The plays of `span` summed up.
pub fn report(plays: &[Play], span: Span) -> Report {
    let mut out = Report::default();
    let years: Vec<i32> = plays.iter().map(|p| date_of(p).0).collect();
    let (lo, hi) = (years.iter().min().copied().unwrap_or(0), years.iter().max().copied().unwrap_or(0));
    out.first_year = lo;
    out.bars = match span {
        Span::Month(y, m) => vec![0; days_in(y, m) as usize],
        Span::Year(_) => vec![0; 12],
        Span::All if plays.is_empty() => Vec::new(),
        Span::All => vec![0; (hi - lo + 1) as usize],
    };
    let mut tracks = HashMap::<(String, String), Total>::new();
    let mut artists = HashMap::<String, Total>::new();
    let mut albums = HashMap::<(String, String), Total>::new();
    let mut days = std::collections::HashSet::new();
    for p in plays {
        let d = date_of(p);
        if !span.holds(d) {
            continue;
        }
        let bar = match span {
            Span::Month(..) => d.2 as usize - 1,
            Span::Year(_) => d.1 as usize - 1,
            Span::All => (d.0 - lo) as usize,
        };
        out.bars[bar] += p.played_ms;
        days.insert(d);
        let count = |t: &mut Total| {
            t.listens += u32::from(listened(p));
            t.played_ms += p.played_ms;
        };
        count(&mut out.all);
        count(tracks.entry((p.title.clone(), p.artist.clone())).or_default());
        if !p.artist.is_empty() {
            count(artists.entry(p.artist.clone()).or_default());
        }
        if !p.album.is_empty() {
            count(albums.entry((p.album.clone(), p.artist.clone())).or_default());
        }
    }
    out.tracks = ranked(tracks);
    out.artists = ranked(artists);
    out.albums = ranked(albums);
    out.days = days.len() as u32;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{players, pull, read_all, Journal};

    fn play(title: &str, start: i64, offset_min: i32, played_ms: u64) -> Play {
        Play { v: 1, device: String::new(), seq: 0, player: "p".into(), title: title.into(), artist: "A".into(), album: String::new(), length_ms: 200_000, start, offset_min, played_ms }
    }

    #[test]
    fn a_report_holds_only_its_span_and_puts_each_play_in_its_bar() {
        // 2026-03-05 12:00 UTC, 2026-03-20, 2026-07-01, 2025-12-31
        let plays = [play("a", 1_772_712_000, 0, 120_000), play("a", 1_774_008_000, 0, 60_000), play("b", 1_782_907_200, 0, 200_000), play("c", 1_767_182_400, 0, 10_000)];
        let r = report(&plays, Span::Month(2026, 3));
        assert_eq!(r.bars.len(), 31);
        assert_eq!((r.bars[4], r.bars[19], r.all.played_ms, r.days), (120_000, 60_000, 180_000, 2));
        assert_eq!(r.tracks[0].0 .0, "a");
        let y = report(&plays, Span::Year(2026));
        assert_eq!((y.bars[2], y.bars[6], y.all.played_ms), (180_000, 200_000, 380_000));
        let all = report(&plays, Span::All);
        assert_eq!((all.first_year, all.bars.clone()), (2025, vec![10_000, 380_000]));
        assert_eq!(Span::Month(2026, 1).step(-1), Span::Month(2025, 12));
        assert_eq!(Span::Month(2025, 12).step(1), Span::Month(2026, 1));
        assert_eq!((days_in(2028, 2), days_in(2026, 2), days_in(2100, 2)), (29, 28, 28));
    }

    #[test]
    fn new_year_is_where_you_are() {
        // 2026-12-31 22:30 UTC is already 2027 two hours east
        assert_eq!(month_of(&play("x", 1_798_756_200, 0, 0)), (2026, 12));
        assert_eq!(month_of(&play("x", 1_798_756_200, 120, 0)), (2027, 1));
        assert_eq!(month_of(&play("x", 0, 0, 0)), (1970, 1));
    }

    #[test]
    fn a_play_left_going_on_by_a_dead_process_is_written_once() {
        let dir = std::env::temp_dir().join(format!("music-core-pending-{}", std::process::id()));
        let mut j = Journal::open_as(&dir, "device-player", [3; 8]).unwrap();
        j.keep_pending(41, Some(&play("cut", 100, 0, 90_000))).unwrap();
        j.keep_pending(42, Some(&play("still on", 200, 0, 20_000))).unwrap();
        // 42 still runs, 41 is gone
        assert_eq!(j.adopt(|pid| pid == 42).unwrap(), 1);
        assert_eq!(j.adopt(|pid| pid == 42).unwrap(), 0);
        let all = read_all(&dir);
        assert_eq!(all.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["cut"]);
        // ended properly: nothing is left to adopt
        j.keep_pending(42, None).unwrap();
        assert_eq!(j.adopt(|_| false).unwrap(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn two_devices_merge_and_add_up() {
        let base = std::env::temp_dir().join(format!("music-core-{}", std::process::id()));
        let (pc, phone) = (base.join("pc"), base.join("phone"));
        let mut a = Journal::open(&pc, [1; 8]).unwrap();
        let mut b = Journal::open(&phone, [2; 8]).unwrap();
        a.add(play("one", 100, 0, 150_000)).unwrap();
        b.add(play("one", 50, 0, 150_000)).unwrap();
        assert_eq!(b.add(play("two", 200, 0, 10_000)).unwrap().seq, 2);
        assert_eq!(pull(&pc, &phone.join("journal"), a.device()).unwrap(), 1);
        assert_eq!(pull(&pc, &phone.join("journal"), a.device()).unwrap(), 0);
        let s = summary(&read_all(&pc), None);
        assert_eq!(s.all, Total { listens: 2, played_ms: 310_000 });
        assert_eq!((s.tracks[0].0 .0.as_str(), s.tracks[0].1.listens), ("one", 2));
        assert!(players::allowed(&pc, "org.oxycblt.auxio", "Auxio"));
        assert!(!players::allowed(&pc, "firefox", "Firefox"));
        assert!(players::set(&pc, "firefox", true).unwrap());
        assert!(players::allowed(&pc, "firefox", "Firefox"));
        std::fs::remove_dir_all(base).unwrap();
    }
}
