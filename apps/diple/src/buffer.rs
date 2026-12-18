//! The text of one document: lines, a caret, a selection and an undo history. Positions are (line, character).
//! Nothing here knows about drawing; moving by rows of a wrapped line is the view's job (`view.rs`).

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

impl Pos {
    pub fn new(line: usize, col: usize) -> Pos {
        Pos { line, col }
    }
}

/// What made an edit, so that typing a word or holding Backspace is one step of Undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Type,
    Back,
    Forward,
    Other,
}

/// One step of history: `removed` stood at `at` and `inserted` took its place.
#[derive(Clone, Debug)]
struct Edit {
    at: Pos,
    removed: String,
    inserted: String,
    before: (Pos, Option<Pos>),
    kind: Kind,
}

pub struct Doc {
    pub lines: Vec<String>,
    pub cur: Pos,
    pub anchor: Option<Pos>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// the file used `\r\n`: it is written back the same way
    pub crlf: bool,
    /// one tab is written as this (`"\t"` when the file indents with tabs)
    pub indent: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// changes with every edit: the view lays the text out again when it moves
    pub version: u64,
}

pub fn byte(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map_or(s.len(), |(i, _)| i)
}

pub fn len(s: &str) -> usize {
    s.chars().count()
}

/// Letters, digits and `_` make a word; everything else is a word of its own kind, so Ctrl+Arrow stops at punctuation.
fn class(c: char) -> u8 {
    if c.is_alphanumeric() || c == '_' {
        2
    } else if c.is_whitespace() {
        0
    } else {
        1
    }
}

/// Where the text `text` placed at `at` ends.
fn end_of(at: Pos, text: &str) -> Pos {
    let mut parts = text.split('\n');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    match rest.last() {
        None => Pos::new(at.line, at.col + len(first)),
        Some(last) => Pos::new(at.line + rest.len(), len(last)),
    }
}

impl Doc {
    pub fn new() -> Doc {
        Doc { lines: vec![String::new()], cur: Pos::default(), anchor: None, undo: Vec::new(), redo: Vec::new(), crlf: false, indent: "    ".into(), path: None, dirty: false, version: 0 }
    }

    pub fn from_text(text: &str) -> Doc {
        let mut d = Doc::new();
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        d.crlf = text.contains("\r\n");
        d.lines = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
        let tabs = d.lines.iter().filter(|l| l.starts_with('\t')).count();
        let spaces = d.lines.iter().filter(|l| l.starts_with("  ")).count();
        if tabs > spaces {
            d.indent = "\t".into();
        } else if let Some(n) = d.lines.iter().filter_map(|l| l.chars().take_while(|c| *c == ' ').count().checked_sub(0).filter(|n| *n > 0)).min() {
            d.indent = " ".repeat(n.clamp(2, 8));
        }
        d
    }

    pub fn text(&self) -> String {
        self.lines.join(if self.crlf { "\r\n" } else { "\n" })
    }

    pub fn is_empty(&self) -> bool {
        self.lines.len() == 1 && self.lines[0].is_empty()
    }

    pub fn line_len(&self, line: usize) -> usize {
        len(&self.lines[line])
    }

    pub fn clamp(&self, p: Pos) -> Pos {
        let line = p.line.min(self.lines.len() - 1);
        Pos::new(line, p.col.min(self.line_len(line)))
    }

    pub fn end(&self) -> Pos {
        let l = self.lines.len() - 1;
        Pos::new(l, self.line_len(l))
    }

    pub fn words(&self) -> usize {
        self.lines.iter().map(|l| l.split_whitespace().count()).sum()
    }

    pub fn chars(&self) -> usize {
        self.lines.iter().map(|l| len(l)).sum::<usize>() + self.lines.len() - 1
    }

    // ---- reading

    pub fn between(&self, a: Pos, b: Pos) -> String {
        let (a, b) = (self.clamp(a.min(b)), self.clamp(a.max(b)));
        if a.line == b.line {
            let l = &self.lines[a.line];
            return l[byte(l, a.col)..byte(l, b.col)].to_string();
        }
        let mut out = self.lines[a.line][byte(&self.lines[a.line], a.col)..].to_string();
        for l in &self.lines[a.line + 1..b.line] {
            out.push('\n');
            out.push_str(l);
        }
        out.push('\n');
        let l = &self.lines[b.line];
        out.push_str(&l[..byte(l, b.col)]);
        out
    }

    pub fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        (a != self.cur).then(|| (a.min(self.cur), a.max(self.cur)))
    }

    pub fn selected_text(&self) -> String {
        self.selection().map(|(a, b)| self.between(a, b)).unwrap_or_default()
    }

    // ---- the one way text changes

    fn apply(&mut self, from: Pos, to: Pos, text: &str) -> Pos {
        let head = self.lines[from.line][..byte(&self.lines[from.line], from.col)].to_string();
        let tail = self.lines[to.line][byte(&self.lines[to.line], to.col)..].to_string();
        let mut fresh: Vec<String> = text.split('\n').map(str::to_string).collect();
        let end = end_of(from, text);
        fresh[0] = head + &fresh[0];
        let last = fresh.len() - 1;
        fresh[last].push_str(&tail);
        self.lines.splice(from.line..=to.line, fresh);
        self.version += 1;
        self.dirty = true;
        end
    }

    /// Replace `from..to` with `text`, record it, put the caret after it.
    fn replace(&mut self, from: Pos, to: Pos, text: &str, kind: Kind) {
        let (from, to) = (self.clamp(from.min(to)), self.clamp(from.max(to)));
        let removed = self.between(from, to);
        if removed.is_empty() && text.is_empty() {
            return;
        }
        let before = (self.cur, self.anchor);
        let end = self.apply(from, to, text);
        self.cur = end;
        self.anchor = None;
        self.redo.clear();
        // typing letters one after another, or Backspace held down, is one step
        if let Some(last) = self.undo.last_mut() {
            let same = |a: char, b: char| class(a) == class(b);
            let merged = match kind {
                Kind::Type if last.kind == Kind::Type && last.removed.is_empty() && removed.is_empty() && end_of(last.at, &last.inserted) == from && last.inserted.len() < 60 => {
                    if same(last.inserted.chars().last().unwrap_or(' '), text.chars().next().unwrap_or(' ')) {
                        last.inserted.push_str(text);
                        true
                    } else {
                        false
                    }
                }
                Kind::Back if last.kind == Kind::Back && last.inserted.is_empty() && text.is_empty() && !removed.contains('\n') && end_of(from, &removed) == last.at => {
                    last.removed.insert_str(0, &removed);
                    last.at = from;
                    true
                }
                Kind::Forward if last.kind == Kind::Forward && last.inserted.is_empty() && text.is_empty() && !removed.contains('\n') && from == last.at => {
                    last.removed.push_str(&removed);
                    true
                }
                _ => false,
            };
            if merged {
                return;
            }
        }
        self.undo.push(Edit { at: from, removed, inserted: text.to_string(), before, kind });
        if self.undo.len() > 5000 {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(e) = self.undo.pop() else { return false };
        let end = end_of(e.at, &e.inserted);
        self.apply(e.at, end, &e.removed);
        (self.cur, self.anchor) = e.before;
        self.cur = self.clamp(self.cur);
        self.redo.push(e);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(e) = self.redo.pop() else { return false };
        let end = end_of(e.at, &e.removed);
        let after = self.apply(e.at, end, &e.inserted);
        self.cur = after;
        self.anchor = None;
        self.undo.push(e);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // ---- editing

    pub fn insert(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let (a, b) = self.selection().unwrap_or((self.cur, self.cur));
        let kind = if text.chars().count() == 1 && !text.contains('\n') && a == b { Kind::Type } else { Kind::Other };
        self.replace(a, b, &text, kind);
    }

    /// Enter: the new line starts with the indentation of this one.
    pub fn newline(&mut self) {
        let (a, _) = self.selection().unwrap_or((self.cur, self.cur));
        let line = &self.lines[a.line];
        let lead: String = line.chars().take(a.col).take_while(|c| *c == ' ' || *c == '\t').collect();
        let (x, y) = self.selection().unwrap_or((self.cur, self.cur));
        self.replace(x, y, &format!("\n{lead}"), Kind::Other);
    }

    pub fn backspace(&mut self, word: bool) {
        if let Some((a, b)) = self.selection() {
            return self.replace(a, b, "", Kind::Other);
        }
        let p = self.cur;
        if p == Pos::default() {
            return;
        }
        let from = if word { self.word_left(p) } else { self.left(p) };
        // in the indentation Backspace takes one indent step
        let line = &self.lines[p.line];
        let from = if !word && p.col > 0 && line.chars().take(p.col).all(|c| c == ' ') && self.indent != "\t" {
            let step = len(&self.indent);
            Pos::new(p.line, (p.col - 1) / step * step)
        } else {
            from
        };
        self.replace(from, p, "", Kind::Back);
    }

    pub fn delete(&mut self, word: bool) {
        if let Some((a, b)) = self.selection() {
            return self.replace(a, b, "", Kind::Other);
        }
        let p = self.cur;
        let to = if word { self.word_right(p) } else { self.right(p) };
        self.replace(p, to, "", Kind::Forward);
    }

    /// Tab: with a selection over several lines, indent them; else insert one step.
    pub fn tab(&mut self, out: bool) {
        let multi = self.selection().is_some_and(|(a, b)| a.line != b.line);
        if multi || out {
            return self.indent_lines(out);
        }
        let step = self.indent.clone();
        // spaces stop at the next multiple of the step
        let col = self.selection().map_or(self.cur.col, |(a, _)| a.col);
        let text = if step == "\t" { step } else { " ".repeat(len(&step) - col % len(&step)) };
        let (a, b) = self.selection().unwrap_or((self.cur, self.cur));
        self.replace(a, b, &text, Kind::Other);
    }

    fn lines_touched(&self) -> (usize, usize) {
        match self.selection() {
            Some((a, b)) => (a.line, if b.col == 0 && b.line > a.line { b.line - 1 } else { b.line }),
            None => (self.cur.line, self.cur.line),
        }
    }

    /// One edit over whole lines: `f` makes the new text of the block.
    fn rewrite_lines(&mut self, a: usize, b: usize, new: Vec<String>) -> (Pos, Pos) {
        let from = Pos::new(a, 0);
        let to = Pos::new(b, self.line_len(b));
        let (c0, a0) = (self.cur, self.anchor);
        self.replace(from, to, &new.join("\n"), Kind::Other);
        let _ = (c0, a0);
        (from, Pos::new(a + new.len() - 1, len(new.last().map_or("", |s| s))))
    }

    pub fn indent_lines(&mut self, out: bool) {
        let (a, b) = self.lines_touched();
        let step = self.indent.clone();
        let (cur, anchor) = (self.cur, self.anchor);
        let mut moved = [0i64; 2];
        let new: Vec<String> = (a..=b)
            .map(|i| {
                let l = &self.lines[i];
                let (text, d) = if out {
                    let cut = if l.starts_with('\t') { 1 } else { l.chars().take(len(&step)).take_while(|c| *c == ' ').count() };
                    (l.chars().skip(cut).collect::<String>(), -(cut as i64))
                } else if l.is_empty() {
                    (String::new(), 0)
                } else {
                    (format!("{step}{l}"), len(&step) as i64)
                };
                if i == cur.line {
                    moved[0] = d;
                }
                if Some(i) == anchor.map(|p| p.line) {
                    moved[1] = d;
                }
                text
            })
            .collect();
        self.rewrite_lines(a, b, new);
        let shift = |p: Pos, d: i64| Pos::new(p.line, (p.col as i64 + d).max(0) as usize);
        self.cur = self.clamp(shift(cur, moved[0]));
        self.anchor = anchor.map(|p| self.clamp(shift(p, moved[1])));
    }

    pub fn duplicate(&mut self) {
        let (a, b) = self.lines_touched();
        let block: Vec<String> = self.lines[a..=b].to_vec();
        let at = Pos::new(b, self.line_len(b));
        let (cur, anchor) = (self.cur, self.anchor);
        let n = block.len();
        self.replace(at, at, &format!("\n{}", block.join("\n")), Kind::Other);
        self.cur = Pos::new(cur.line + n, cur.col);
        self.anchor = anchor.map(|p| Pos::new(p.line + n, p.col));
    }

    pub fn delete_lines(&mut self) {
        let (a, b) = self.lines_touched();
        if b + 1 < self.lines.len() {
            self.replace(Pos::new(a, 0), Pos::new(b + 1, 0), "", Kind::Other);
        } else if a > 0 {
            self.replace(Pos::new(a - 1, self.line_len(a - 1)), Pos::new(b, self.line_len(b)), "", Kind::Other);
        } else {
            self.replace(Pos::new(0, 0), Pos::new(b, self.line_len(b)), "", Kind::Other);
        }
        self.cur = self.clamp(Pos::new(a, self.cur.col));
    }

    /// Alt+Up / Alt+Down: the touched lines trade places with the one above or below.
    pub fn move_lines(&mut self, down: bool) {
        let (a, b) = self.lines_touched();
        if (!down && a == 0) || (down && b + 1 >= self.lines.len()) {
            return;
        }
        let (cur, anchor) = (self.cur, self.anchor);
        let (lo, hi) = if down { (a, b + 1) } else { (a - 1, b) };
        let mut block: Vec<String> = self.lines[lo..=hi].to_vec();
        if down {
            block.rotate_left(b - a + 1);
        } else {
            block.rotate_right(b - a + 1);
        }
        self.rewrite_lines(lo, hi, block);
        let d = if down { 1 } else { -1 };
        let shift = |p: Pos| Pos::new((p.line as i64 + d) as usize, p.col);
        self.cur = shift(cur);
        self.anchor = anchor.map(shift);
    }

    // ---- moving

    pub fn left(&self, p: Pos) -> Pos {
        if p.col > 0 {
            Pos::new(p.line, p.col - 1)
        } else if p.line > 0 {
            Pos::new(p.line - 1, self.line_len(p.line - 1))
        } else {
            p
        }
    }

    pub fn right(&self, p: Pos) -> Pos {
        if p.col < self.line_len(p.line) {
            Pos::new(p.line, p.col + 1)
        } else if p.line + 1 < self.lines.len() {
            Pos::new(p.line + 1, 0)
        } else {
            p
        }
    }

    pub fn word_left(&self, p: Pos) -> Pos {
        let mut p = p;
        loop {
            if p.col == 0 {
                return if p.line == 0 { p } else { self.left(p) };
            }
            let cs: Vec<char> = self.lines[p.line].chars().collect();
            let mut i = p.col;
            while i > 0 && class(cs[i - 1]) == 0 {
                i -= 1;
            }
            if i == 0 {
                p.col = 0;
                continue;
            }
            let k = class(cs[i - 1]);
            while i > 0 && class(cs[i - 1]) == k {
                i -= 1;
            }
            return Pos::new(p.line, i);
        }
    }

    pub fn word_right(&self, p: Pos) -> Pos {
        let cs: Vec<char> = self.lines[p.line].chars().collect();
        if p.col >= cs.len() {
            return self.right(p);
        }
        let mut i = p.col;
        let k = class(cs[i]);
        while i < cs.len() && class(cs[i]) == k {
            i += 1;
        }
        while i < cs.len() && class(cs[i]) == 0 {
            i += 1;
        }
        Pos::new(p.line, i)
    }

    /// Move the caret; with `select` the selection grows from where it was.
    pub fn go(&mut self, to: Pos, select: bool) {
        let to = self.clamp(to);
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cur);
            }
        } else {
            self.anchor = None;
        }
        self.cur = to;
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(Pos::default());
        self.cur = self.end();
    }

    pub fn select_word(&mut self, p: Pos) {
        let p = self.clamp(p);
        let cs: Vec<char> = self.lines[p.line].chars().collect();
        if cs.is_empty() {
            return;
        }
        let at = p.col.min(cs.len() - 1);
        let k = class(cs[at]);
        let (mut a, mut b) = (at, at + 1);
        while a > 0 && class(cs[a - 1]) == k {
            a -= 1;
        }
        while b < cs.len() && class(cs[b]) == k {
            b += 1;
        }
        self.anchor = Some(Pos::new(p.line, a));
        self.cur = Pos::new(p.line, b);
    }

    pub fn select_line(&mut self, line: usize) {
        let line = line.min(self.lines.len() - 1);
        self.anchor = Some(Pos::new(line, 0));
        self.cur = if line + 1 < self.lines.len() { Pos::new(line + 1, 0) } else { Pos::new(line, self.line_len(line)) };
    }

    /// Where the first non-blank character of the line is.
    pub fn first_word(&self, line: usize) -> usize {
        self.lines[line].chars().take_while(|c| *c == ' ' || *c == '\t').count()
    }

    // ---- searching

    /// Every match of `needle`, in order. Lines are searched one at a time: a match never spans a newline.
    pub fn find_all(&self, needle: &str, case: bool) -> Vec<(Pos, Pos)> {
        let pat: Vec<char> = needle.chars().map(|c| fold(c, case)).collect();
        let mut out = Vec::new();
        if pat.is_empty() {
            return out;
        }
        for (li, line) in self.lines.iter().enumerate() {
            let cs: Vec<char> = line.chars().map(|c| fold(c, case)).collect();
            let mut i = 0;
            while i + pat.len() <= cs.len() {
                if cs[i..i + pat.len()] == pat[..] {
                    out.push((Pos::new(li, i), Pos::new(li, i + pat.len())));
                    i += pat.len();
                } else {
                    i += 1;
                }
            }
        }
        out
    }

    /// Replace one match, or all of them in one step of Undo.
    pub fn replace_range(&mut self, a: Pos, b: Pos, text: &str) {
        self.replace(a, b, text, Kind::Other);
    }

    pub fn replace_all(&mut self, needle: &str, with: &str, case: bool) -> usize {
        let found = self.find_all(needle, case);
        if found.is_empty() {
            return 0;
        }
        let n = found.len();
        // one edit from the first match to the last, so Undo brings them all back
        let (from, to) = (found[0].0, found[n - 1].1);
        let old = self.between(from, to);
        let mut out = String::new();
        let mut at = from;
        let mut rest: &str = &old;
        for (a, b) in &found {
            let before = self.between(at, *a);
            out.push_str(&before);
            out.push_str(with);
            let skip = self.between(*a, *b).len();
            let used = before.len() + skip;
            rest = &rest[used.min(rest.len())..];
            at = *b;
        }
        out.push_str(rest);
        self.replace(from, to, &out, Kind::Other);
        n
    }
}

fn fold(c: char, case: bool) -> char {
    if case {
        c
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(s: &str) -> Doc {
        Doc::from_text(s)
    }

    #[test]
    fn text_round_trips_with_its_line_ends() {
        for s in ["a\nb\n", "a\r\nb\r\n", "", "one", "\n\n"] {
            assert_eq!(doc(s).text(), s);
        }
        assert!(doc("a\r\nb").crlf);
    }

    #[test]
    fn typing_a_word_is_one_undo_and_a_new_word_another() {
        let mut d = doc("");
        for c in "hello".chars() {
            d.insert(&c.to_string());
        }
        d.insert(" ");
        for c in "world".chars() {
            d.insert(&c.to_string());
        }
        assert_eq!(d.text(), "hello world");
        d.undo();
        assert_eq!(d.text(), "hello ");
        d.undo();
        assert_eq!(d.text(), "hello");
        d.undo();
        assert_eq!(d.text(), "");
        d.redo();
        d.redo();
        assert_eq!(d.text(), "hello ");
    }

    #[test]
    fn backspace_held_is_one_step() {
        let mut d = doc("abcdef");
        d.cur = Pos::new(0, 6);
        for _ in 0..3 {
            d.backspace(false);
        }
        assert_eq!(d.text(), "abc");
        d.undo();
        assert_eq!(d.text(), "abcdef");
        assert_eq!(d.cur, Pos::new(0, 6));
    }

    #[test]
    fn enter_keeps_the_indentation_and_joins_back_on_backspace() {
        let mut d = doc("    foo");
        d.cur = Pos::new(0, 7);
        d.newline();
        assert_eq!(d.lines, ["    foo", "    "]);
        assert_eq!(d.cur, Pos::new(1, 4));
        d.backspace(false);
        assert_eq!(d.lines, ["    foo", ""]);
        d.backspace(false);
        assert_eq!(d.lines, ["    foo"]);
    }

    #[test]
    fn selection_across_lines_is_replaced_and_restored() {
        let mut d = doc("one\ntwo\nthree");
        d.anchor = Some(Pos::new(0, 2));
        d.cur = Pos::new(2, 2);
        assert_eq!(d.selected_text(), "e\ntwo\nth");
        d.insert("X");
        assert_eq!(d.text(), "onXree");
        d.undo();
        assert_eq!(d.text(), "one\ntwo\nthree");
        assert_eq!(d.selection(), Some((Pos::new(0, 2), Pos::new(2, 2))));
    }

    #[test]
    fn paste_with_new_lines_puts_the_caret_at_its_end() {
        let mut d = doc("ab");
        d.cur = Pos::new(0, 1);
        d.insert("X\r\nYY\nZ");
        assert_eq!(d.lines, ["aX", "YY", "Zb"]);
        assert_eq!(d.cur, Pos::new(2, 1));
    }

    #[test]
    fn words_are_skipped_by_kind() {
        let d = doc("foo.bar  baz_1");
        assert_eq!(d.word_right(Pos::new(0, 0)), Pos::new(0, 3));
        assert_eq!(d.word_right(Pos::new(0, 3)), Pos::new(0, 4));
        assert_eq!(d.word_right(Pos::new(0, 4)), Pos::new(0, 9));
        assert_eq!(d.word_left(Pos::new(0, 14)), Pos::new(0, 9));
        assert_eq!(d.word_left(Pos::new(0, 9)), Pos::new(0, 4));
    }

    #[test]
    fn indent_outdent_and_move_lines() {
        let mut d = doc("a\nb\nc");
        d.anchor = Some(Pos::new(0, 0));
        d.cur = Pos::new(1, 1);
        d.tab(false);
        assert_eq!(d.lines, ["    a", "    b", "c"]);
        d.tab(true);
        assert_eq!(d.lines, ["a", "b", "c"]);
        d.move_lines(true);
        assert_eq!(d.lines, ["c", "a", "b"]);
    }

    #[test]
    fn duplicate_and_delete_lines() {
        let mut d = doc("a\nb");
        d.cur = Pos::new(0, 1);
        d.duplicate();
        assert_eq!(d.lines, ["a", "a", "b"]);
        assert_eq!(d.cur, Pos::new(1, 1));
        d.delete_lines();
        assert_eq!(d.lines, ["a", "b"]);
        d.cur = Pos::new(1, 0);
        d.delete_lines();
        assert_eq!(d.lines, ["a"]);
    }

    #[test]
    fn find_and_replace_all_in_one_undo() {
        let mut d = doc("Cat cat\nconcat");
        assert_eq!(d.find_all("cat", false).len(), 3);
        assert_eq!(d.find_all("cat", true).len(), 2);
        assert_eq!(d.replace_all("cat", "dog", false), 3);
        assert_eq!(d.text(), "dog dog\ncondog");
        d.undo();
        assert_eq!(d.text(), "Cat cat\nconcat");
    }

    #[test]
    fn unicode_columns_count_characters() {
        let mut d = doc("Привіт, світе");
        d.cur = Pos::new(0, 6);
        d.insert("!");
        assert_eq!(d.text(), "Привіт!, світе");
        assert_eq!(d.line_len(0), 14);
    }
}
