//! The Gallery view: square photo tiles edge to edge, grouped by the day or month of the file, the folders as a row of
//! cards on top. The layout is plain arithmetic over the groups of the entries (in the order they are shown), so the
//! drawing, the rubber band, the arrow keys and the zoom's glide all ask the same rectangles.

use memrium_core::files::ViewMode;
use memrium_core::fsops::{self, Entry};
use std::path::Path;

pub const GAP: f32 = 3.0;
pub const HEAD: f32 = 36.0;
pub const CARD: f32 = 44.0;
const CARD_W: f32 = 190.0;
const CARD_GAP: f32 = 8.0;
pub const MIN_COLS: u32 = 3;
pub const MAX_COLS: u32 = 10;

/// The heading an entry stands under.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Folder,
    Today,
    Yesterday,
    /// year, month (0 = January)
    Month(i32, u32),
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

impl Group {
    pub fn title(self) -> String {
        let tr = |s: &'static str| chebrium::i18n::tr(s).into_owned();
        match self {
            Group::Folder => String::new(),
            Group::Today => tr("Today"),
            Group::Yesterday => tr("Yesterday"),
            Group::Month(y, m) => format!("{} {y}", tr(MONTHS[m.min(11) as usize])),
        }
    }
}

/// (year, month from 0, day) of a time, in local time.
pub fn local_date(secs: u64) -> (i32, u32, u32) {
    let t = secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    (tm.tm_year + 1900, tm.tm_mon as u32, tm.tm_mday as u32)
}

/// The group of a file changed at `modified`, seen at `now`; `date` turns a time into a calendar day.
pub fn group_of(modified: u64, now: u64, date: impl Fn(u64) -> (i32, u32, u32)) -> Group {
    let d = date(modified);
    let today = date(now);
    if d == today {
        return Group::Today;
    }
    // the day before: the first earlier time that falls on another date (a day may have 23 or 25 hours)
    let yesterday = (1..=26).map(|h| date(now.saturating_sub(h * 3600))).find(|x| *x != today);
    if yesterday == Some(d) {
        return Group::Yesterday;
    }
    Group::Month(d.0, d.1)
}

pub fn groups(entries: &[Entry], shown: &[usize]) -> Vec<Group> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    shown.iter().map(|&i| if entries[i].is_dir { Group::Folder } else { group_of(entries[i].modified, now, local_date) }).collect()
}

/// The order of the gallery: the folders first (as they were), then the files, the newest first.
pub fn order(entries: &[Entry], shown: &mut [usize]) {
    shown.sort_by_key(|&i| if entries[i].is_dir { (0, 0) } else { (1, u64::MAX - entries[i].modified) });
}

#[derive(Default, Debug)]
pub struct Layout {
    /// one rectangle per shown entry, x from the left of the tiles and y from the top of the content
    pub rects: Vec<[f32; 4]>,
    pub heads: Vec<(f32, Group)>,
    pub height: f32,
}

/// Lay out entries with these groups (folders first, equal groups together) in `width`, `cols` tiles a row.
pub fn layout(groups: &[Group], width: f32, cols: u32) -> Layout {
    let cols = cols.max(1) as usize;
    let side = ((width - GAP * (cols - 1) as f32) / cols as f32).max(8.0);
    let mut l = Layout { rects: Vec::with_capacity(groups.len()), ..Default::default() };
    let mut y = 4.0;
    let folders = groups.iter().take_while(|g| **g == Group::Folder).count();
    if folders > 0 {
        let n = ((width / CARD_W).floor() as usize).max(1);
        let w = (width - CARD_GAP * (n - 1) as f32) / n as f32;
        for i in 0..folders {
            l.rects.push([(i % n) as f32 * (w + CARD_GAP), y + (i / n) as f32 * (CARD + CARD_GAP), w, CARD]);
        }
        y += folders.div_ceil(n) as f32 * (CARD + CARD_GAP);
    }
    let (mut group, mut col) = (None, 0);
    for g in &groups[folders..] {
        if group != Some(*g) {
            if col > 0 {
                y += side + GAP;
            }
            l.heads.push((y, *g));
            y += HEAD;
            (group, col) = (Some(*g), 0);
        }
        l.rects.push([col as f32 * (side + GAP), y, side, side]);
        col += 1;
        if col == cols {
            y += side + GAP;
            col = 0;
        }
    }
    if col > 0 {
        y += side + GAP;
    }
    l.height = y + 6.0;
    l
}

impl Layout {
    /// The entry in the next row below (or above) `from` that is nearest sideways; `from` itself at the end.
    pub fn step(&self, from: usize, down: bool) -> usize {
        let Some(a) = self.rects.get(from) else { return from };
        let cx = a[0] + a[2] / 2.0;
        let row = self.rects.iter().map(|r| r[1]).filter(|&y| if down { y > a[1] + 1.0 } else { y < a[1] - 1.0 });
        let Some(y) = row.reduce(|p, q| if down { p.min(q) } else { p.max(q) }) else { return from };
        let far = |r: &[f32; 4]| (r[0] + r[2] / 2.0 - cx).abs();
        (0..self.rects.len()).filter(|&i| (self.rects[i][1] - y).abs() < 1.0).min_by(|&i, &j| far(&self.rects[i]).total_cmp(&far(&self.rects[j]))).unwrap_or(from)
    }
}

/// The gallery's own state in the window.
#[derive(Default)]
pub struct State {
    /// the view to go back to, while the gallery was put on by the folder (not chosen): this is what stays saved
    pub saved: Option<ViewMode>,
    /// the columns as last drawn (0: not drawn yet), those being left, and how far the glide between them is
    pub cols: u32,
    pub from: u32,
    pub t: f32,
    /// the scroll shown last, and the one the glide started at
    pub offset: f32,
    pub from_offset: f32,
    pub layout: Layout,
}

/// Folders of photos open in the gallery by themselves: ~/Pictures and a phone's photos.
pub fn suits(dir: &Path) -> bool {
    let photos = fsops::is_phone(dir) && dir.components().any(|c| matches!(c.as_os_str().to_str(), Some("Photos" | "DCIM")));
    photos || dir.starts_with(memrium_core::userdirs::path(memrium_core::userdirs::Dir::Pictures))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86400;

    /// a calendar of 30-day months
    fn date(s: u64) -> (i32, u32, u32) {
        let d = s / DAY;
        (2000 + (d / 360) as i32, (d % 360 / 30) as u32, (d % 30) as u32 + 1)
    }

    #[test]
    fn files_are_grouped_by_day_then_month() {
        let now = 400 * DAY + 100;
        assert_eq!(group_of(400 * DAY, now, date), Group::Today);
        assert_eq!(group_of(400 * DAY - 1, now, date), Group::Yesterday);
        assert_eq!(group_of(398 * DAY, now, date), Group::Month(2001, 1));
        assert_eq!(group_of(10 * DAY, now, date), Group::Month(2000, 0));
    }

    #[test]
    fn folders_make_cards_and_each_group_a_heading() {
        use Group::*;
        let g = [Folder, Folder, Today, Today, Today, Today, Month(2026, 10)];
        let l = layout(&g, 303.0, 3);
        assert_eq!(l.rects.len(), g.len());
        // one card a row in this width
        assert_eq!(l.rects[1][1] - l.rects[0][1], CARD + CARD_GAP);
        assert_eq!(l.heads.len(), 2);
        // three tiles fill the width, the fourth starts a row, the next month a heading below it
        assert_eq!(l.rects[2][2], 99.0);
        assert!((l.rects[4][0] + l.rects[4][2] - 303.0).abs() < 0.01);
        assert_eq!(l.rects[5][0], 0.0);
        assert_eq!(l.heads[1].0, l.rects[5][1] + 99.0 + GAP);
        assert_eq!(l.rects[6][1], l.heads[1].0 + HEAD);
        assert!(l.height > l.rects[6][1] + 99.0);
    }

    #[test]
    fn the_arrows_go_between_rows_and_headings() {
        use Group::*;
        let l = layout(&[Today, Today, Today, Today, Month(2026, 10), Month(2026, 10), Month(2026, 10)], 303.0, 3);
        assert_eq!(l.step(2, true), 3);
        assert_eq!(l.step(3, true), 4);
        assert_eq!(l.step(5, false), 3);
        assert_eq!(l.step(6, true), 6);
        assert_eq!(l.step(1, false), 1);
    }
}
