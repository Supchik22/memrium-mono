//! Merging two copies. Both rules give the same result in either order and when repeated, so a message that arrives
//! twice, or a whole copy sent again after a reconnect, changes nothing.
//!
//! * A bookmark is named by its address; the later change wins, removal included (a removed one stays as removed).
//!   Changes at the same millisecond: removal wins.
//! * A visited page is named by its address; the later visit's time and the higher count are kept (not the sum: a sum
//!   would grow with every exchange). Pages not visited since the device cleared its history are not taken back.

use crate::model::{Bookmark, Visited, KEPT};
use std::collections::HashMap;

fn newer(a: &Bookmark, b: &Bookmark) -> bool {
    (a.changed, a.removed, &a.title) > (b.changed, b.removed, &b.title)
}

/// Takes `theirs` into `mine`; true when anything changed. New ones go to the end.
pub fn bookmarks(mine: &mut Vec<Bookmark>, theirs: &[Bookmark]) -> bool {
    if theirs.is_empty() {
        return false;
    }
    let mut at: HashMap<String, usize> = mine.iter().enumerate().map(|(i, b)| (b.url.clone(), i)).collect();
    let mut changed = false;
    for b in theirs {
        match at.get(&b.url) {
            Some(&i) => {
                if newer(b, &mine[i]) {
                    mine[i] = b.clone();
                    changed = true;
                }
            }
            None => {
                at.insert(b.url.clone(), mine.len());
                mine.push(b.clone());
                changed = true;
            }
        }
    }
    changed
}

/// The time for a change made now to a record last changed at `before`: later than that even where the other device's
/// clock, which may have written `before`, is ahead of ours.
pub fn change_time(now: u64, before: u64) -> u64 {
    now.max(before.saturating_add(1))
}

/// One page's two records as one.
fn joined(a: &Visited, b: &Visited) -> Visited {
    // the title of the later visit; an unnamed one never replaces a name
    let rank = |v: &Visited| (!v.title.is_empty(), v.last, v.title.chars().count(), v.title.clone());
    let title = if rank(a) >= rank(b) { &a.title } else { &b.title };
    Visited { url: a.url.clone(), title: title.clone(), last: a.last.max(b.last), visits: a.visits.max(b.visits) }
}

/// Takes `theirs` into `mine`, leaving out what was last visited at or before `cleared`; true when anything changed.
pub fn history(mine: &mut Vec<Visited>, theirs: &[Visited], cleared: u64) -> bool {
    if theirs.is_empty() {
        return false;
    }
    let mut at: HashMap<String, usize> = mine.iter().enumerate().map(|(i, v)| (v.url.clone(), i)).collect();
    let mut changed = false;
    for v in theirs.iter().filter(|v| v.last > cleared) {
        match at.get(&v.url) {
            Some(&i) => {
                let j = joined(&mine[i], v);
                if j != mine[i] {
                    mine[i] = j;
                    changed = true;
                }
            }
            None => {
                at.insert(v.url.clone(), mine.len());
                mine.push(v.clone());
                changed = true;
            }
        }
    }
    trim(mine);
    changed
}

/// Keeps the history within bounds: the oldest go.
pub fn trim(history: &mut Vec<Visited>) {
    if history.len() > KEPT {
        history.sort_by(|a, b| b.last.cmp(&a.last).then_with(|| a.url.cmp(&b.url)));
        history.truncate(KEPT * 9 / 10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(url: &str, title: &str, changed: u64, removed: bool) -> Bookmark {
        Bookmark { url: url.into(), title: title.into(), changed, removed }
    }

    fn page(url: &str, title: &str, last: u64, visits: u32) -> Visited {
        Visited { url: url.into(), title: title.into(), last, visits }
    }

    fn sorted(mut b: Vec<Bookmark>) -> Vec<Bookmark> {
        b.sort_by(|a, b| a.url.cmp(&b.url));
        b
    }

    #[test]
    fn bookmarks_go_both_ways() {
        let mut desk = vec![mark("a", "A", 10, false), mark("b", "B", 20, false), mark("c", "C", 30, true)];
        let mut phone = vec![mark("b", "B", 25, true), mark("c", "C again", 40, false), mark("d", "D", 5, false)];
        let (d, p) = (desk.clone(), phone.clone());
        assert!(bookmarks(&mut desk, &p));
        assert!(bookmarks(&mut phone, &d));
        assert_eq!(sorted(desk.clone()), sorted(phone.clone()));
        let of = |url: &str| desk.iter().find(|b| b.url == url).unwrap().clone();
        assert!(!of("a").removed && of("b").removed && !of("c").removed && !of("d").removed);
        assert_eq!(of("c").title, "C again");
        // again: nothing new, nothing doubled
        let before = desk.clone();
        assert!(!bookmarks(&mut desk, &p) && !bookmarks(&mut desk, &phone));
        assert_eq!(desk, before);
    }

    #[test]
    fn an_old_copy_does_not_bring_a_removed_bookmark_back() {
        let mut mine = vec![mark("a", "A", 50, true)];
        assert!(!bookmarks(&mut mine, &[mark("a", "A", 40, false)]));
        assert!(mine[0].removed);
        // at the same moment removal wins, whichever side asks
        let (mut x, mut y) = (vec![mark("a", "A", 7, false)], vec![mark("a", "A", 7, true)]);
        let (ox, oy) = (x.clone(), y.clone());
        bookmarks(&mut x, &oy);
        bookmarks(&mut y, &ox);
        assert!(x == y && x[0].removed);
    }

    #[test]
    fn a_change_after_a_fast_clock_still_wins() {
        assert_eq!(change_time(100, 40), 100);
        assert_eq!(change_time(100, 500), 501);
    }

    #[test]
    fn history_merges_without_counting_twice() {
        let mut desk = vec![page("a", "A", 100, 3), page("b", "", 200, 1)];
        let phone = vec![page("a", "A new", 150, 2), page("b", "Bee", 90, 4), page("c", "C", 10, 1)];
        assert!(history(&mut desk, &phone, 0));
        assert_eq!(desk[0], page("a", "A new", 150, 3));
        assert_eq!(desk[1], page("b", "Bee", 200, 4));
        assert_eq!(desk.len(), 3);
        assert!(!history(&mut desk, &phone, 0));
        // the other order ends the same
        let mut other = phone.clone();
        history(&mut other, &[page("a", "A", 100, 3), page("b", "", 200, 1)], 0);
        other.sort_by(|a, b| a.url.cmp(&b.url));
        assert_eq!(other, desk);
    }

    #[test]
    fn cleared_history_stays_cleared() {
        let mut mine = Vec::new();
        assert!(history(&mut mine, &[page("old", "", 100, 1), page("new", "", 300, 1)], 200));
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].url, "new");
    }

    #[test]
    fn history_stays_within_bounds() {
        let mut mine: Vec<Visited> = (0..KEPT as u64).map(|i| page(&format!("m{i}"), "", i + 1, 1)).collect();
        history(&mut mine, &[page("fresh", "", 1_000_000, 1)], 0);
        assert!(mine.len() <= KEPT && mine.iter().any(|v| v.url == "fresh") && !mine.iter().any(|v| v.url == "m0"));
    }
}
