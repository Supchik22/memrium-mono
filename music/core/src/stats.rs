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
    let days = (p.start + p.offset_min as i64 * 60).div_euclid(86_400);
    // Howard Hinnant's days-to-date
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + i64::from(month <= 2)) as i32, month)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{players, pull, read_all, Journal};

    fn play(title: &str, start: i64, offset_min: i32, played_ms: u64) -> Play {
        Play { v: 1, device: String::new(), seq: 0, player: "p".into(), title: title.into(), artist: "A".into(), album: String::new(), length_ms: 200_000, start, offset_min, played_ms }
    }

    #[test]
    fn new_year_is_where_you_are() {
        // 2026-12-31 22:30 UTC is already 2027 two hours east
        assert_eq!(month_of(&play("x", 1_798_756_200, 0, 0)), (2026, 12));
        assert_eq!(month_of(&play("x", 1_798_756_200, 120, 0)), (2027, 1));
        assert_eq!(month_of(&play("x", 0, 0, 0)), (1970, 1));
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
