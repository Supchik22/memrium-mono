//! Plain data of the messenger: chats, messages and the stores the UI reads. No network, no drawing.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    User,
    Bot,
    Group,
    Channel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Photo,
    Sticker,
    Video,
    Voice,
    File,
    Other,
}

/// What a message carries besides text: enough to lay it out before the picture arrives.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaInfo {
    pub kind: MediaKind,
    pub w: u32,
    pub h: u32,
    /// a file name, the emoji of a sticker, a duration
    pub label: String,
}

/// A chat folder of Telegram: which chats it shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub id: i32,
    pub name: String,
    pub contacts: bool,
    pub non_contacts: bool,
    pub groups: bool,
    pub broadcasts: bool,
    pub bots: bool,
    pub exclude_muted: bool,
    pub exclude_read: bool,
    pub include: Vec<i64>,
    pub exclude: Vec<i64>,
}

impl Folder {
    pub fn matches(&self, c: &Chat) -> bool {
        if self.exclude.contains(&c.id) {
            return false;
        }
        if (self.exclude_muted && c.muted) || (self.exclude_read && c.unread == 0) {
            return false;
        }
        if self.include.contains(&c.id) {
            return true;
        }
        match c.kind {
            Kind::User => if c.contact { self.contacts } else { self.non_contacts },
            Kind::Bot => self.bots,
            Kind::Group => self.groups,
            Kind::Channel => self.broadcasts,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chat {
    /// packed Telegram peer id (unique across users, groups and channels)
    pub id: i64,
    pub title: String,
    pub last: String,
    /// unix seconds of the last message (0 = none)
    pub date: i64,
    pub unread: u32,
    pub pinned: bool,
    pub group: bool,
    pub muted: bool,
    pub kind: Kind,
    /// a saved contact (for the folder rules)
    pub contact: bool,
    /// the line under the name in the header ("online", "last seen recently", "group")
    pub status: String,
    /// the last message is ours, and whether the other side has read it
    pub last_out: bool,
    pub last_read: bool,
    /// the other side has read up to this message id
    pub read_out: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub id: i32,
    pub out: bool,
    pub text: String,
    pub date: i64,
    pub sender: String,
    pub sender_id: i64,
    /// a message we sent that the server has not confirmed yet
    pub pending: bool,
    pub media: Option<MediaInfo>,
    /// the message this one answers
    pub reply: Option<i32>,
}

/// The chat list, ordered the way Telegram shows it: pinned first, then newest first.
#[derive(Default)]
pub struct Chats {
    pub list: Vec<Chat>,
}

impl Chats {
    pub fn set(&mut self, list: Vec<Chat>) {
        self.list = list;
        self.sort();
    }

    pub fn sort(&mut self) {
        self.list.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.date.cmp(&a.date)));
    }

    pub fn get(&self, id: i64) -> Option<&Chat> {
        self.list.iter().find(|c| c.id == id)
    }

    pub fn index(&self, id: i64) -> Option<usize> {
        self.list.iter().position(|c| c.id == id)
    }

    /// A new message arrived in `id`: update the preview and the badge, move the chat up.
    pub fn bump(&mut self, id: i64, text: &str, date: i64, unread_add: u32) {
        if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
            c.last = one_line(text);
            c.date = date.max(c.date);
            c.unread += unread_add;
            self.sort();
        }
    }

    pub fn clear_unread(&mut self, id: i64) {
        if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
            c.unread = 0;
        }
    }
}

/// The preview of a message: one line, no control characters.
pub fn one_line(text: &str) -> String {
    let s: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Messages of each chat, ordered by id, without duplicates.
#[derive(Default)]
pub struct History {
    pub by_chat: HashMap<i64, Vec<Message>>,
    /// bumped on every change of a chat, so cached layouts know to rebuild
    pub rev: HashMap<i64, u64>,
}

impl History {
    pub fn get(&self, chat: i64) -> &[Message] {
        self.by_chat.get(&chat).map_or(&[], |v| v.as_slice())
    }

    pub fn rev(&self, chat: i64) -> u64 {
        self.rev.get(&chat).copied().unwrap_or(0)
    }

    /// Merge `msgs` (any order) into the chat. An entry with the same id replaces the old one.
    pub fn merge(&mut self, chat: i64, msgs: Vec<Message>) {
        let v = self.by_chat.entry(chat).or_default();
        for m in msgs {
            // a confirmed echo of something we sent replaces the pending copy with the same text
            if !m.pending && m.out {
                if let Some(p) = v.iter().position(|x| x.pending && x.text == m.text) {
                    v.remove(p);
                }
            }
            match v.binary_search_by(|x| cmp_msg(x, &m)) {
                Ok(i) => v[i] = m,
                Err(i) => v.insert(i, m),
            }
        }
        *self.rev.entry(chat).or_default() += 1;
    }

    /// Drop one message (a pending bubble that was confirmed or failed).
    pub fn remove(&mut self, chat: i64, id: i32) {
        if let Some(v) = self.by_chat.get_mut(&chat) {
            v.retain(|m| m.id != id);
            *self.rev.entry(chat).or_default() += 1;
        }
    }

    pub fn oldest_id(&self, chat: i64) -> Option<i32> {
        self.get(chat).iter().find(|m| !m.pending).map(|m| m.id)
    }
}

/// Pending messages (negative local ids) sort after everything confirmed.
fn cmp_msg(a: &Message, b: &Message) -> std::cmp::Ordering {
    a.pending.cmp(&b.pending).then(a.id.cmp(&b.id))
}

/// Initials for an avatar: the first letters of the first two words ("Ada Lovelace" -> "AL").
pub fn initials(name: &str) -> String {
    let mut it = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let a = it.next();
    let b = it.next();
    match (a, b) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_uppercase()),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "?".into(),
    }
}

/// A stable avatar colour for a peer id (the palette Telegram's own clients use, roughly).
pub fn avatar_color(id: i64) -> [f32; 3] {
    const P: [[f32; 3]; 7] = [
        [0.90, 0.36, 0.34],
        [0.95, 0.60, 0.25],
        [0.62, 0.45, 0.85],
        [0.30, 0.72, 0.42],
        [0.25, 0.70, 0.78],
        [0.30, 0.55, 0.95],
        [0.90, 0.42, 0.65],
    ];
    P[(id.unsigned_abs() % P.len() as u64) as usize]
}

/// Local time pieces of a unix timestamp: (year, month 1-12, day, hour, minute, weekday 0=Sunday).
pub fn local_parts(ts: i64) -> (i32, u32, u32, u32, u32, u32) {
    let t = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    (tm.tm_year + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32, tm.tm_wday as u32)
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The time shown in a chat row: the clock today, the weekday within a week, else the date.
pub fn row_time(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let (y, mo, d, h, mi, wd) = local_parts(ts);
    let (ny, nmo, nd, ..) = local_parts(now);
    if (y, mo, d) == (ny, nmo, nd) {
        format!("{h:02}:{mi:02}")
    } else if now - ts < 6 * 86_400 && ts < now {
        DAYS[wd as usize].to_string()
    } else {
        format!("{d:02}.{mo:02}.{:02}", y % 100)
    }
}

pub fn clock(ts: i64) -> String {
    let (.., h, mi, _) = local_parts(ts);
    format!("{h:02}:{mi:02}")
}

/// The label of a day separator in the thread.
pub fn day_label(ts: i64, now: i64) -> String {
    let (y, mo, d, ..) = local_parts(ts);
    let (ny, nmo, nd, ..) = local_parts(now);
    let (yy, ymo, yd, ..) = local_parts(now - 86_400);
    if (y, mo, d) == (ny, nmo, nd) {
        "Today".into()
    } else if (y, mo, d) == (yy, ymo, yd) {
        "Yesterday".into()
    } else {
        const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        if y == ny { format!("{} {}", d, M[(mo - 1) as usize]) } else { format!("{} {} {}", d, M[(mo - 1) as usize], y) }
    }
}

/// Whether two timestamps fall on different local days.
pub fn new_day(a: i64, b: i64) -> bool {
    let (y, m, d, ..) = local_parts(a);
    let (y2, m2, d2, ..) = local_parts(b);
    (y, m, d) != (y2, m2, d2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: i32, out: bool, text: &str) -> Message {
        Message { id, out, text: text.into(), date: 1_000 + id as i64, sender: String::new(), sender_id: 0, pending: false, ..Default::default() }
    }

    #[test]
    fn merge_orders_and_dedupes() {
        let mut h = History::default();
        h.merge(1, vec![msg(3, false, "c"), msg(1, false, "a")]);
        h.merge(1, vec![msg(2, false, "b"), msg(3, false, "c2")]);
        let ids: Vec<i32> = h.get(1).iter().map(|m| m.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!(h.get(1)[2].text, "c2");
        assert_eq!(h.rev(1), 2);
        assert!(h.get(9).is_empty());
    }

    #[test]
    fn pending_is_replaced_by_echo() {
        let mut h = History::default();
        let mut p = msg(-1, true, "hello");
        p.pending = true;
        h.merge(1, vec![msg(5, false, "x"), p]);
        assert_eq!(h.get(1).len(), 2);
        assert!(h.get(1)[1].pending);
        h.merge(1, vec![msg(6, true, "hello")]);
        assert_eq!(h.get(1).len(), 2);
        assert!(h.get(1).iter().all(|m| !m.pending));
        assert_eq!(h.oldest_id(1), Some(5));
    }

    #[test]
    fn chats_sort_and_bump() {
        let c = |id, date, pinned| Chat { id, title: format!("c{id}"), last: String::new(), date, unread: 0, pinned, group: false, muted: false, ..Default::default() };
        let mut l = Chats::default();
        l.set(vec![c(1, 10, false), c(2, 30, false), c(3, 5, true)]);
        assert_eq!(l.list.iter().map(|c| c.id).collect::<Vec<_>>(), [3, 2, 1]);
        l.bump(1, "new\nline", 50, 2);
        assert_eq!(l.list[1].id, 1);
        assert_eq!(l.get(1).unwrap().last, "new line");
        assert_eq!(l.get(1).unwrap().unread, 2);
        l.clear_unread(1);
        assert_eq!(l.get(1).unwrap().unread, 0);
    }

    #[test]
    fn initials_work() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("  bob"), "B");
        assert_eq!(initials("@ ?"), "?");
        assert_eq!(initials("Іван Франко Іванович"), "ІФ");
        assert_eq!(initials(""), "?");
    }

    #[test]
    fn one_line_collapses() {
        assert_eq!(one_line("a\n\n b\t c"), "a b c");
    }

    #[test]
    fn times_are_sane() {
        let now = 1_700_000_000;
        assert_eq!(row_time(0, now), "");
        assert_eq!(row_time(now - 10, now).len(), 5);
        assert!(new_day(now, now - 3 * 86_400));
        assert_eq!(day_label(now, now), "Today");
        assert_eq!(day_label(now - 86_400, now), "Yesterday");
    }
}
