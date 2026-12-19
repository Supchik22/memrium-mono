//! The second half of reading: the spans inside a paragraph or a heading (emphasis, code, links, images, raw HTML, line
//! breaks, escapes and references), and the definitions of links that open a paragraph.

use crate::scan::{entity_at, html_tag, is_escapable, is_punctuation, is_unicode_whitespace, normalize_reference, normalize_uri, unescape_string};
use crate::tree::{Kind, NodeId, Tree, NIL};
use crate::Options;
use std::collections::HashMap;

/// The footnotes of a document while its spans are read: which are defined, and which have been used, in the order of
/// their first use (that is their number).
#[derive(Default)]
pub struct Notes {
    /// by label as it is looked up: the label as written, and the definition's node
    pub defs: HashMap<String, (String, NodeId)>,
    pub order: Vec<NodeId>,
    pub uses: HashMap<NodeId, usize>,
}

impl Notes {
    /// A use of the note `label`: its label as defined, its number, and which use this is.
    fn used(&mut self, label: &str) -> Option<(String, usize, usize)> {
        let (written, def) = self.defs.get(&normalize_reference(label))?.clone();
        if !self.uses.contains_key(&def) {
            self.order.push(def);
        }
        let times = self.uses.entry(def).or_insert(0);
        *times += 1;
        let number = self.order.iter().position(|&d| d == def)? + 1;
        Some((written, number, *times))
    }
}

/// The link definitions of a document: the label as it is looked up, and the address and title.
pub type RefMap = HashMap<String, (String, String)>;

// ---- pieces that read a link's parts, used by the spans and by the definitions -----------------------------------

fn char_len_at(s: &str, i: usize) -> usize {
    s[i..].chars().next().map_or(1, char::len_utf8)
}

/// Spaces and tabs, at most one line end, spaces and tabs.
fn spnl(s: &str, pos: &mut usize) {
    let b = s.as_bytes();
    let skip = |pos: &mut usize| {
        while *pos < b.len() && (b[*pos] == b' ' || b[*pos] == b'\t') {
            *pos += 1;
        }
    };
    skip(pos);
    if *pos < b.len() && b[*pos] == b'\n' {
        *pos += 1;
        skip(pos);
    }
}

/// The length of a link label (`[…]`) at `pos`, brackets included; 0: there is none.
fn link_label(s: &str, pos: usize) -> usize {
    let b = s.as_bytes();
    if b.get(pos) != Some(&b'[') {
        return 0;
    }
    let (mut i, mut items) = (pos + 1, 0);
    loop {
        match b.get(i) {
            None | Some(b'[') => return 0,
            Some(b']') => return if items > 1000 { 0 } else { i + 1 - pos },
            Some(b'\\') => {
                i += 1;
                if i >= b.len() {
                    return 0;
                }
                i += char_len_at(s, i);
            }
            Some(_) => i += char_len_at(s, i),
        }
        items += 1;
    }
}

/// A link's address, with `<…>` or without; moves `pos` past it.
fn link_destination(s: &str, pos: &mut usize) -> Option<String> {
    let b = s.as_bytes();
    if b.get(*pos) == Some(&b'<') {
        let mut i = *pos + 1;
        loop {
            match b.get(i) {
                None | Some(b'<' | b'\n' | 0) => break,
                Some(b'>') => {
                    let inner = &s[*pos + 1..i];
                    *pos = i + 1;
                    return Some(normalize_uri(&unescape_string(inner)));
                }
                Some(b'\\') => {
                    i += 1;
                    match s[i..].chars().next() {
                        Some(c) if is_escapable(c) => i += c.len_utf8(),
                        _ => {}
                    }
                }
                Some(_) => i += char_len_at(s, i),
            }
        }
        return None;
    }
    let start = *pos;
    let (mut i, mut parens) = (start, 0usize);
    while let Some(&c) = b.get(i) {
        if c == b'\\' && b.get(i + 1).is_some_and(|&n| is_escapable(n as char)) {
            i += 2;
        } else if c == b'(' {
            parens += 1;
            i += 1;
        } else if c == b')' {
            if parens < 1 {
                break;
            }
            parens -= 1;
            i += 1;
        } else if c <= 0x20 {
            break;
        } else {
            i += 1;
        }
    }
    if i == start && b.get(i) != Some(&b')') {
        return None;
    }
    if parens != 0 {
        return None;
    }
    *pos = i;
    Some(normalize_uri(&unescape_string(&s[start..i])))
}

/// A link's title in `"…"`, `'…'` or `(…)`; moves `pos` past it.
fn link_title(s: &str, pos: &mut usize) -> Option<String> {
    let b = s.as_bytes();
    let open = *b.get(*pos)?;
    let close = match open {
        b'"' => b'"',
        b'\'' => b'\'',
        b'(' => b')',
        _ => return None,
    };
    let mut i = *pos + 1;
    loop {
        let c = *b.get(i)?;
        if c == b'\\' && b.get(i + 1).is_some_and(|&n| is_escapable(n as char)) {
            i += 2;
        } else if c == close {
            let title = unescape_string(&s[*pos + 1..i]);
            *pos = i + 1;
            return Some(title);
        } else if c == 0 || (open == b'(' && c == b'(') {
            return None;
        } else {
            i += char_len_at(s, i);
        }
    }
}

/// Spaces, then a line end or the end of the text; moves `pos` past them. False (and `pos` as it was): something else.
fn space_at_end_of_line(s: &str, pos: &mut usize) -> bool {
    let b = s.as_bytes();
    let mut i = *pos;
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    if i >= b.len() {
        *pos = i;
        true
    } else if b[i] == b'\n' {
        *pos = i + 1;
        true
    } else {
        false
    }
}

/// Reads one link definition (`[label]: address "title"`) from the start of a paragraph's text into `refmap`; how many
/// bytes it took, 0: the text does not begin with one.
pub fn parse_reference(content: &str, refmap: &mut RefMap) -> usize {
    let s = content;
    let n = link_label(s, 0);
    if n == 0 {
        return 0;
    }
    let raw = &s[1..n - 1];
    let mut pos = n;
    if s.as_bytes().get(pos) != Some(&b':') {
        return 0;
    }
    pos += 1;
    spnl(s, &mut pos);
    let Some(dest) = link_destination(s, &mut pos) else { return 0 };
    let before_title = pos;
    spnl(s, &mut pos);
    let mut title = if pos != before_title { link_title(s, &mut pos) } else { None };
    if title.is_none() {
        title = Some(String::new());
        pos = before_title;
    }
    let mut title = title.unwrap_or_default();
    let mut at_end = space_at_end_of_line(s, &mut pos);
    if !at_end {
        if title.is_empty() {
            return 0;
        }
        title.clear();
        pos = before_title;
        at_end = space_at_end_of_line(s, &mut pos);
    }
    if !at_end {
        return 0;
    }
    let label = normalize_reference(raw);
    if label.is_empty() {
        return 0;
    }
    refmap.entry(label).or_insert((dest, title));
    pos
}

// ---- autolinks ---------------------------------------------------------------------------------------------------

/// `<name@host>`: the address inside, and the length with the brackets.
fn email_autolink(s: &str) -> Option<(&str, usize)> {
    let end = s.find('>')?;
    let inner = s.get(1..end)?;
    let (local, domain) = inner.split_once('@')?;
    if local.is_empty() || !local.bytes().all(|c| c.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&c)) {
        return None;
    }
    for label in domain.split('.') {
        let l = label.as_bytes();
        if l.is_empty() || l.len() > 63 || !l[0].is_ascii_alphanumeric() || !l[l.len() - 1].is_ascii_alphanumeric() || !l.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-') {
            return None;
        }
    }
    Some((inner, end + 1))
}

/// `<scheme:rest>`: the address inside, and the length with the brackets.
fn uri_autolink(s: &str) -> Option<(&str, usize)> {
    let b = s.as_bytes();
    if !b.get(1)?.is_ascii_alphabetic() {
        return None;
    }
    let scheme = 1 + b[1..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-')).count();
    if !(2..=32).contains(&(scheme - 1)) || b.get(scheme) != Some(&b':') {
        return None;
    }
    let mut i = scheme + 1;
    while i < b.len() && !matches!(b[i], b'<' | b'>') && b[i] > 0x20 {
        i += 1;
    }
    (b.get(i) == Some(&b'>')).then(|| (&s[1..i], i + 1))
}

// ---- the spans ---------------------------------------------------------------------------------------------------

struct Delim {
    cc: u8,
    num: usize,
    orig: usize,
    node: NodeId,
    prev: usize,
    next: usize,
    can_open: bool,
    can_close: bool,
}

struct Bracket {
    node: NodeId,
    prev_delim: usize,
    /// where the text of the label begins
    index: usize,
    image: bool,
    active: bool,
    bracket_after: bool,
    prev: usize,
}

struct Spans<'a> {
    opts: &'a Options,
    notes: &'a mut Notes,
    s: &'a str,
    pos: usize,
    tree: &'a mut Tree,
    parent: NodeId,
    refmap: &'a RefMap,
    delims: Vec<Delim>,
    top: usize,
    brackets: Vec<Bracket>,
    btop: usize,
}

/// Reads the spans of `content` into children of `parent`.
pub fn parse_spans(tree: &mut Tree, parent: NodeId, content: &str, refmap: &RefMap, opts: &Options, notes: &mut Notes) {
    let text = content.trim_matches([' ', '\t', '\n']);
    let mut p = Spans { opts, notes, s: text, pos: 0, tree, parent, refmap, delims: Vec::new(), top: NIL, brackets: Vec::new(), btop: NIL };
    while p.pos < text.len() {
        p.parse_one();
    }
    p.process_emphasis(NIL);
    merge_text(p.tree, parent);
    if opts.autolink {
        crate::autolink::linkify(p.tree, parent);
    }
}

/// Neighbouring pieces of text become one, all the way down (without recursion).
fn merge_text(tree: &mut Tree, parent: NodeId) {
    let mut parents = vec![parent];
    while let Some(p) = parents.pop() {
        let mut at = tree.nodes[p].first_child;
        while at != NIL {
            let next = tree.nodes[at].next;
            if next != NIL && matches!((&tree.nodes[at].kind, &tree.nodes[next].kind), (Kind::Text(_), Kind::Text(_))) {
                let add = match std::mem::replace(&mut tree.nodes[next].kind, Kind::SoftBreak) {
                    Kind::Text(t) => t,
                    _ => String::new(),
                };
                if let Kind::Text(t) = &mut tree.nodes[at].kind {
                    t.push_str(&add);
                }
                tree.unlink(next);
                continue;
            }
            if tree.nodes[at].first_child != NIL {
                parents.push(at);
            }
            at = next;
        }
    }
}

impl Spans<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.pos).copied()
    }

    fn text(&mut self, t: &str) -> NodeId {
        let n = self.tree.new_node(Kind::Text(t.to_string()));
        self.tree.append_child(self.parent, n);
        n
    }

    fn parse_one(&mut self) {
        let c = self.s.as_bytes()[self.pos];
        let done = match c {
            b'\n' => {
                self.newline();
                true
            }
            b'\\' => {
                self.backslash();
                true
            }
            b'`' => {
                self.backticks();
                true
            }
            b'*' | b'_' => self.delimiter(c),
            b'~' if self.opts.strikethrough => self.delimiter(c),
            b'[' => {
                self.open_bracket();
                true
            }
            b'!' => {
                self.bang();
                true
            }
            b']' => {
                self.close_bracket();
                true
            }
            b'<' => self.autolink() || self.html(),
            b'&' => self.entity(),
            _ => false,
        };
        if !done {
            // (a run of plain text; a lone special character that began nothing is text too)
            let b = self.s.as_bytes();
            let tilde = self.opts.strikethrough;
            let special = |c: u8| matches!(c, b'\n' | b'`' | b'[' | b']' | b'\\' | b'!' | b'<' | b'&' | b'*' | b'_') || (tilde && c == b'~');
            let mut end = self.pos + 1;
            if !special(c) {
                while end < b.len() && !special(b[end]) {
                    end += 1;
                }
            } else {
                end = self.pos + char_len_at(self.s, self.pos);
            }
            let piece = &self.s[self.pos..end];
            self.pos = end;
            self.text(piece);
        }
    }

    fn newline(&mut self) {
        self.pos += 1;
        let last = self.tree.nodes[self.parent].last_child;
        let mut hard = false;
        if last != NIL {
            if let Kind::Text(t) = &mut self.tree.nodes[last].kind {
                if t.ends_with(' ') {
                    hard = t.ends_with("  ");
                    let kept = t.trim_end_matches(' ').len();
                    t.truncate(kept);
                }
            }
        }
        let node = self.tree.new_node(if hard { Kind::LineBreak } else { Kind::SoftBreak });
        self.tree.append_child(self.parent, node);
        while self.peek() == Some(b' ') {
            self.pos += 1;
        }
    }

    fn backslash(&mut self) {
        self.pos += 1;
        if self.peek() == Some(b'\n') {
            self.pos += 1;
            let n = self.tree.new_node(Kind::LineBreak);
            self.tree.append_child(self.parent, n);
        } else if let Some(c) = self.s[self.pos..].chars().next().filter(|&c| is_escapable(c)) {
            self.pos += c.len_utf8();
            self.text(&c.to_string());
        } else {
            self.text("\\");
        }
    }

    fn backticks(&mut self) {
        let b = self.s.as_bytes();
        let open = b[self.pos..].iter().take_while(|&&c| c == b'`').count();
        self.pos += open;
        let after_open = self.pos;
        let mut i = after_open;
        while let Some(at) = self.s[i..].find('`') {
            let j = i + at;
            let run = b[j..].iter().take_while(|&&c| c == b'`').count();
            if run == open {
                let mut contents = self.s[after_open..j].replace('\n', " ");
                if contents.len() > 2 && contents.starts_with(' ') && contents.ends_with(' ') && contents.bytes().any(|c| c != b' ') {
                    contents = contents[1..contents.len() - 1].to_string();
                } else if contents.len() == 2 && contents.starts_with(' ') && contents.ends_with(' ') && false {
                    contents.clear();
                }
                let n = self.tree.new_node(Kind::Code(contents));
                self.tree.append_child(self.parent, n);
                self.pos = j + run;
                return;
            }
            i = j + run;
        }
        self.pos = after_open;
        self.text(&"`".repeat(open));
    }

    // ---- emphasis

    fn char_before(&self) -> char {
        self.s[..self.pos].chars().next_back().unwrap_or('\n')
    }

    fn delimiter(&mut self, cc: u8) -> bool {
        let start = self.pos;
        let before = self.char_before();
        let b = self.s.as_bytes();
        let num = b[start..].iter().take_while(|&&c| c == cc).count();
        if cc == b'~' && num > 2 {
            self.pos += num;
            self.text(&"~".repeat(num));
            return true;
        }
        let after = self.s[start + num..].chars().next().unwrap_or('\n');
        let (after_ws, before_ws) = (is_unicode_whitespace(after), is_unicode_whitespace(before));
        let (after_p, before_p) = (is_punctuation(after), is_punctuation(before));
        let left = !after_ws && (!after_p || before_ws || before_p);
        let right = !before_ws && (!before_p || after_ws || after_p);
        let (can_open, can_close) = if cc == b'_' { (left && (!right || before_p), right && (!left || after_p)) } else { (left, right) };
        self.pos += num;
        let node = self.text(&String::from_utf8_lossy(&vec![cc; num]));
        let id = self.delims.len();
        self.delims.push(Delim { cc, num, orig: num, node, prev: self.top, next: NIL, can_open, can_close });
        if self.top != NIL {
            self.delims[self.top].next = id;
        }
        self.top = id;
        true
    }

    fn remove_delimiter(&mut self, d: usize) {
        let (prev, next) = (self.delims[d].prev, self.delims[d].next);
        if prev != NIL {
            self.delims[prev].next = next;
        }
        if next == NIL {
            self.top = prev;
        } else {
            self.delims[next].prev = prev;
        }
    }

    fn process_emphasis(&mut self, stack_bottom: usize) {
        let mut bottoms = [[stack_bottom; 6]; 3];
        let mut closer = self.top;
        while closer != NIL && self.delims[closer].prev != stack_bottom {
            closer = self.delims[closer].prev;
        }
        while closer != NIL {
            if !self.delims[closer].can_close {
                closer = self.delims[closer].next;
                continue;
            }
            let (cc, c_open, c_orig) = (self.delims[closer].cc, self.delims[closer].can_open, self.delims[closer].orig);
            let which = match cc {
                b'_' => 0,
                b'*' => 1,
                _ => 2,
            };
            let idx = if c_open { 3 } else { 0 } + c_orig % 3;
            let bottom = bottoms[which][idx];
            let mut opener = self.delims[closer].prev;
            let mut found = false;
            while opener != NIL && opener != stack_bottom && opener != bottom {
                let o = &self.delims[opener];
                let odd = cc != b'~' && (c_open || o.can_close) && c_orig % 3 != 0 && (o.orig + c_orig) % 3 == 0;
                // (a struck run is closed by one of its own length)
                if o.cc == cc && o.can_open && !odd && (cc != b'~' || o.num == self.delims[closer].num) {
                    found = true;
                    break;
                }
                opener = o.prev;
            }
            let old_closer = closer;
            if !found {
                closer = self.delims[closer].next;
                bottoms[which][idx] = self.delims[old_closer].prev;
                if !self.delims[old_closer].can_open {
                    self.remove_delimiter(old_closer);
                }
                continue;
            }
            let use_delims = if cc == b'~' { self.delims[closer].num } else if self.delims[closer].num >= 2 && self.delims[opener].num >= 2 { 2 } else { 1 };
            let (open_node, close_node) = (self.delims[opener].node, self.delims[closer].node);
            self.delims[opener].num -= use_delims;
            self.delims[closer].num -= use_delims;
            for node in [open_node, close_node] {
                if let Kind::Text(t) = &mut self.tree.nodes[node].kind {
                    t.truncate(t.len() - use_delims);
                }
            }
            let emph = self.tree.new_node(if cc == b'~' { Kind::Strike } else if use_delims == 1 { Kind::Emph } else { Kind::Strong });
            let mut tmp = self.tree.nodes[open_node].next;
            while tmp != NIL && tmp != close_node {
                let next = self.tree.nodes[tmp].next;
                self.tree.append_child(emph, tmp);
                tmp = next;
            }
            self.tree.insert_after(open_node, emph);
            // (the delimiters between them are used up)
            if self.delims[opener].next != closer {
                self.delims[opener].next = closer;
                self.delims[closer].prev = opener;
            }
            if self.delims[opener].num == 0 {
                self.tree.unlink(open_node);
                self.remove_delimiter(opener);
            }
            if self.delims[closer].num == 0 {
                self.tree.unlink(close_node);
                let next = self.delims[closer].next;
                self.remove_delimiter(closer);
                closer = next;
            }
        }
        while self.top != NIL && self.top != stack_bottom {
            let t = self.top;
            self.remove_delimiter(t);
        }
    }

    // ---- links and images

    fn add_bracket(&mut self, node: NodeId, index: usize, image: bool) {
        if self.btop != NIL {
            self.brackets[self.btop].bracket_after = true;
        }
        let id = self.brackets.len();
        self.brackets.push(Bracket { node, prev_delim: self.top, index, image, active: true, bracket_after: false, prev: self.btop });
        self.btop = id;
    }

    /// `[^label]` of a note that is defined: a reference to it.
    fn footnote_reference(&mut self) -> bool {
        let rest = &self.s[self.pos..];
        if !self.opts.footnotes || !rest.starts_with("[^") {
            return false;
        }
        let Some(end) = rest.find(']') else { return false };
        let label = &rest[2..end];
        if label.is_empty() || label.contains(|c: char| c.is_whitespace() || c == '[') {
            return false;
        }
        let Some((label, number, occurrence)) = self.notes.used(label) else { return false };
        let n = self.tree.new_node(Kind::FootnoteRef { label, number, occurrence });
        self.tree.append_child(self.parent, n);
        self.pos += end + 1;
        true
    }

    fn open_bracket(&mut self) {
        if self.footnote_reference() {
            return;
        }
        let start = self.pos;
        self.pos += 1;
        let node = self.text("[");
        self.add_bracket(node, start, false);
    }

    fn bang(&mut self) {
        let start = self.pos;
        self.pos += 1;
        // (`![^note]` is an exclamation mark and a note, not a picture)
        if self.peek() == Some(b'[') && self.s[self.pos..].starts_with("[^") {
            let at = self.pos;
            if self.footnote_reference() {
                // the mark goes before the note that was just put in
                let note = self.tree.nodes[self.parent].last_child;
                let mark = self.tree.new_node(Kind::Text("!".into()));
                let prev = self.tree.nodes[note].prev;
                if prev == NIL {
                    self.tree.nodes[mark].parent = self.parent;
                    self.tree.nodes[mark].next = note;
                    self.tree.nodes[note].prev = mark;
                    self.tree.nodes[self.parent].first_child = mark;
                } else {
                    self.tree.insert_after(prev, mark);
                }
                return;
            }
            self.pos = at;
        }
        if self.peek() == Some(b'[') {
            self.pos += 1;
            let node = self.text("![");
            self.add_bracket(node, start + 1, true);
        } else {
            self.text("!");
        }
    }

    fn close_bracket(&mut self) {
        self.pos += 1;
        let start = self.pos;
        let opener = self.btop;
        if opener == NIL {
            self.text("]");
            return;
        }
        if !self.brackets[opener].active {
            self.text("]");
            self.btop = self.brackets[opener].prev;
            return;
        }
        let is_image = self.brackets[opener].image;
        let save = self.pos;
        let (mut matched, mut dest, mut title) = (false, String::new(), String::new());
        // an inline link: `(address "title")`
        if self.peek() == Some(b'(') {
            self.pos += 1;
            spnl(self.s, &mut self.pos);
            if let Some(d) = link_destination(self.s, &mut self.pos) {
                let after_dest = self.pos;
                spnl(self.s, &mut self.pos);
                let mut t = String::new();
                // (a title needs a space before it)
                if self.pos > after_dest {
                    if let Some(found) = link_title(self.s, &mut self.pos) {
                        t = found;
                    }
                }
                spnl(self.s, &mut self.pos);
                if self.peek() == Some(b')') {
                    self.pos += 1;
                    matched = true;
                    dest = d;
                    title = t;
                }
            }
            if !matched {
                self.pos = save;
            }
        }
        if !matched {
            // a reference: `[label]`, `[]`, or the text itself
            let before_label = self.pos;
            let n = link_label(self.s, self.pos);
            let mut label: Option<&str> = None;
            if n > 2 {
                label = Some(&self.s[before_label + 1..before_label + n - 1]);
                self.pos = before_label + n;
            } else if !self.brackets[opener].bracket_after {
                label = Some(&self.s[self.brackets[opener].index + 1..start - 1]);
                if n == 2 {
                    self.pos = before_label + n;
                }
            }
            if n == 0 {
                self.pos = save;
            }
            if let Some(label) = label {
                if let Some((d, t)) = self.refmap.get(&normalize_reference(label)) {
                    dest = d.clone();
                    title = t.clone();
                    matched = true;
                }
            }
        }
        if matched {
            let node = self.tree.new_node(if is_image { Kind::Image { dest, title } } else { Kind::Link { dest, title } });
            let open_node = self.brackets[opener].node;
            let mut tmp = self.tree.nodes[open_node].next;
            while tmp != NIL {
                let next = self.tree.nodes[tmp].next;
                self.tree.append_child(node, tmp);
                tmp = next;
            }
            self.tree.append_child(self.parent, node);
            let prev_delim = self.brackets[opener].prev_delim;
            self.process_emphasis(prev_delim);
            self.btop = self.brackets[opener].prev;
            self.tree.unlink(open_node);
            // (a link holds no other link: the earlier openers of links go quiet)
            if !is_image {
                let mut o = self.btop;
                while o != NIL {
                    if !self.brackets[o].image {
                        self.brackets[o].active = false;
                    }
                    o = self.brackets[o].prev;
                }
            }
        } else {
            self.btop = self.brackets[opener].prev;
            self.pos = start;
            self.text("]");
        }
    }

    // ---- raw things in angle brackets and entities

    fn autolink(&mut self) -> bool {
        let rest = &self.s[self.pos..];
        if let Some((inner, len)) = email_autolink(rest) {
            let node = self.tree.new_node(Kind::Link { dest: normalize_uri(&format!("mailto:{inner}")), title: String::new() });
            let t = self.tree.new_node(Kind::Text(inner.to_string()));
            self.tree.append_child(node, t);
            self.tree.append_child(self.parent, node);
            self.pos += len;
            return true;
        }
        if let Some((inner, len)) = uri_autolink(rest) {
            let node = self.tree.new_node(Kind::Link { dest: normalize_uri(inner), title: String::new() });
            let t = self.tree.new_node(Kind::Text(inner.to_string()));
            self.tree.append_child(node, t);
            self.tree.append_child(self.parent, node);
            self.pos += len;
            return true;
        }
        false
    }

    fn html(&mut self) -> bool {
        match html_tag(&self.s[self.pos..]) {
            Some(len) => {
                let n = self.tree.new_node(Kind::HtmlInline(self.s[self.pos..self.pos + len].to_string()));
                self.tree.append_child(self.parent, n);
                self.pos += len;
                true
            }
            None => false,
        }
    }

    fn entity(&mut self) -> bool {
        match entity_at(&self.s[self.pos..]) {
            Some((len, text)) => {
                self.pos += len;
                self.text(&text);
                true
            }
            None => false,
        }
    }
}
