//! Text wrapping and the vertical layout of a conversation. Pure: text width comes in as a closure, so it is tested
//! without a window.

use crate::model::{day_label, new_day, MediaKind, Message};

pub const BUBBLE_FONT: f32 = 14.0;
pub const LINE_H: f32 = 19.0;
pub const PAD_X: f32 = 12.0;
pub const PAD_Y: f32 = 7.0;
/// space between bubbles of one run / between runs
pub const GAP_IN: f32 = 2.0;
pub const GAP_OUT: f32 = 10.0;
pub const SEP_H: f32 = 30.0;
/// height of the sender-name line above the first bubble of a run in a group
pub const NAME_H: f32 = 15.0;
/// the quote of a reply above the text
pub const QUOTE_H: f32 = 40.0;
/// padding round a picture inside its bubble
pub const MP: f32 = 3.0;
/// room for the read ticks before the time of an outgoing message
pub const TICK_W: f32 = 17.0;

/// Break `text` into lines no wider than `max_w`. Explicit newlines stay; words wrap; a word wider than a line is cut
/// by characters.
pub fn wrap(text: &str, max_w: f32, width: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        if para.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if width(&candidate) <= max_w {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            // the word alone: fits, or has to be cut
            if width(word) <= max_w {
                line = word.to_string();
            } else {
                for ch in word.chars() {
                    let mut next = line.clone();
                    next.push(ch);
                    if width(&next) > max_w && !line.is_empty() {
                        out.push(std::mem::take(&mut line));
                    }
                    line.push(ch);
                }
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

pub enum Row {
    Day(String),
    Bubble(Bubble),
}

pub struct Bubble {
    /// index into the message slice
    pub msg: usize,
    pub lines: Vec<String>,
    /// bubble size (content + padding); the time stamp is part of it
    pub w: f32,
    pub h: f32,
    /// first / last bubble of a run by one sender
    pub first: bool,
    pub last: bool,
    /// draw the sender name above (first of a run of a received message in a group)
    pub name: bool,
    /// where the text starts, from the bubble's top
    pub top: f32,
    /// the picture's rectangle, relative to the bubble
    pub media: Option<[f32; 4]>,
    pub quote: bool,
    /// a sticker: no bubble round it
    pub bare: bool,
}

pub struct Thread {
    pub rows: Vec<(f32, Row)>,
    pub total: f32,
    pub width: f32,
}

/// Lay the messages out for a column `width` wide. `group` turns on sender names. `time_w` is the width of the time
/// stamp that sits at the bubble's bottom right.
pub fn layout(msgs: &[Message], width: f32, group: bool, now: i64, time_w: f32, measure: &mut dyn FnMut(&str) -> f32) -> Thread {
    let max_bubble = (width * 0.72).clamp(160.0, 520.0).min(width - 24.0);
    let mut rows = Vec::new();
    let mut y = 0.0;
    let mut prev: Option<&Message> = None;
    for (i, m) in msgs.iter().enumerate() {
        if prev.map_or(true, |p| new_day(p.date, m.date)) {
            rows.push((y, Row::Day(day_label(m.date, now))));
            y += SEP_H;
            prev = None;
        }
        let first = prev.map_or(true, |p| p.out != m.out || p.sender_id != m.sender_id || m.date - p.date > 300);
        let last = match msgs.get(i + 1) {
            Some(n) => n.out != m.out || n.sender_id != m.sender_id || n.date - m.date > 300 || new_day(m.date, n.date),
            None => true,
        };
        let name = group && !m.out && first;
        if first && prev.is_some() {
            y += GAP_OUT - GAP_IN;
        }
        if name {
            y += NAME_H;
        }
        // a picture (photo, video poster, sticker) is scaled into a box; the caption wraps to its width
        let vis = m.media.as_ref().filter(|x| matches!(x.kind, MediaKind::Photo | MediaKind::Video | MediaKind::Sticker));
        let bare = vis.is_some_and(|x| x.kind == MediaKind::Sticker);
        let (mut mw, mut mh) = (0.0f32, 0.0f32);
        if let Some(x) = vis {
            let (bw, bh) = if bare { (170.0, 170.0) } else { ((max_bubble - 2.0 * MP).min(340.0), 380.0) };
            let (sw, sh) = (x.w.max(1) as f32, x.h.max(1) as f32);
            let s = (bw / sw).min(bh / sh);
            (mw, mh) = ((sw * s).max(if bare { 60.0 } else { 120.0 }), (sh * s).max(60.0));
        }
        let quote = m.reply.is_some();
        let qh = if quote { QUOTE_H } else { 0.0 };
        let col_w = if vis.is_some() && !bare { mw + 2.0 * MP } else { max_bubble };
        let tw = time_w + if m.out { TICK_W } else { 0.0 };
        let inner = (col_w - 2.0 * PAD_X).max(60.0);
        let caption = !(vis.is_some() && m.text.is_empty());
        let lines = if caption { wrap(&m.text, inner, measure) } else { Vec::new() };
        let mut text_w = lines.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
        if name {
            text_w = text_w.max(measure(&m.sender));
        }
        if quote {
            text_w = text_w.max(150.0);
        }
        // the time stamp shares the last line when it fits, else it gets a line of its own
        let last_w = lines.last().map_or(0.0, |l| measure(l));
        let own_line = caption && last_w + 8.0 + tw > inner;
        let (media, top, w, h);
        if bare {
            media = Some([0.0, 0.0, mw, mh]);
            (top, w, h) = (mh, mw, mh);
        } else {
            let media_h = if vis.is_some() { mh + 2.0 * MP } else { 0.0 };
            media = vis.map(|_| [MP, qh + MP, mw, mh]);
            top = qh + media_h + PAD_Y;
            let body_w = text_w.max(if own_line { tw } else { last_w + 8.0 + tw }) + 2.0 * PAD_X;
            let mut bw = body_w.min(col_w).max(tw + 2.0 * PAD_X);
            if vis.is_some() {
                bw = col_w;
            }
            w = bw;
            h = if caption {
                top + lines.len() as f32 * LINE_H + PAD_Y + if own_line { 12.0 } else { 0.0 }
            } else {
                qh + media_h
            };
        }
        rows.push((y, Row::Bubble(Bubble { msg: i, lines, w, h, first, last, name, top, media, quote, bare })));
        y += h + GAP_IN;
        prev = Some(m);
    }
    Thread { rows, total: y, width }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> f32 {
        s.chars().count() as f32 * 7.0
    }

    #[test]
    fn wraps_words() {
        let l = wrap("hello brave new world", 7.0 * 11.0, &mut w);
        assert_eq!(l, ["hello brave", "new world"]);
        assert!(l.iter().all(|s| w(s) <= 77.0));
    }

    #[test]
    fn keeps_newlines_and_empty() {
        assert_eq!(wrap("a\n\nb", 100.0, &mut w), ["a", "", "b"]);
        assert_eq!(wrap("", 100.0, &mut w), [""]);
    }

    #[test]
    fn cuts_long_words() {
        let l = wrap("abcdefghijklmnop", 7.0 * 5.0, &mut w);
        assert_eq!(l, ["abcde", "fghij", "klmno", "p"]);
    }

    #[test]
    fn unicode_does_not_panic() {
        let l = wrap("Привіт, світе! 👋👋👋👋👋👋👋👋", 7.0 * 8.0, &mut w);
        assert!(l.len() >= 3);
        assert!(l.iter().all(|s| w(s) <= 56.0));
    }

    fn m(id: i32, out: bool, who: i64, date: i64, text: &str) -> Message {
        Message { id, out, text: text.into(), date, sender: format!("u{who}"), sender_id: who, pending: false, ..Default::default() }
    }

    #[test]
    fn runs_and_separators() {
        let now = 1_700_000_000;
        let msgs = vec![m(1, false, 1, now, "hi"), m(2, false, 1, now + 10, "there"), m(3, true, 0, now + 20, "yo")];
        let t = layout(&msgs, 600.0, true, now, 35.0, &mut w);
        // one day separator and three bubbles
        assert_eq!(t.rows.len(), 4);
        let flags: Vec<(bool, bool, bool)> = t.rows.iter().filter_map(|(_, r)| if let Row::Bubble(b) = r { Some((b.first, b.last, b.name)) } else { None }).collect();
        assert_eq!(flags, [(true, false, true), (false, true, false), (true, true, false)]);
        // rows are ordered top to bottom and fit in the total
        assert!(t.rows.windows(2).all(|p| p[0].0 < p[1].0));
        assert!(t.total > t.rows.last().unwrap().0);
    }

    #[test]
    fn bubble_never_wider_than_limit() {
        let now = 1_700_000_000;
        let long = "word ".repeat(200);
        let t = layout(&[m(1, false, 1, now, &long)], 500.0, false, now, 35.0, &mut w);
        for (_, r) in &t.rows {
            if let Row::Bubble(b) = r {
                assert!(b.w <= 500.0 * 0.72 + 0.1);
                assert!(b.lines.len() > 5);
            }
        }
    }
}
