//! The first half of reading: the blocks. The text goes in line by line; each line first finds which of the open
//! containers (quotes, list items) it continues, then which new blocks it begins, and what is left is added to the block
//! that is open at the end of it. The raw text of the paragraphs and headings is kept for the second half (`inline`).

use crate::inline::{parse_reference, RefMap};
use crate::scan::{html_block_end, html_block_start, is_space_or_tab, unescape_string};
use crate::table::{delimiter_row, split_row};
use crate::tree::{Kind, ListData, NodeId, Tree, NIL};
use crate::Options;

/// What is known of a block only while it is read.
#[derive(Clone, Default)]
pub struct Open {
    open: bool,
    last_line_blank: bool,
    start_line: usize,
    /// the raw text of the paragraph, heading or code
    pub content: String,
    fenced: bool,
    fence_char: u8,
    fence_len: usize,
    fence_offset: usize,
    html_type: u8,
}

enum Cont {
    Matched,
    NotMatched,
    /// the line is used up (the end of a fenced code block)
    Consumed,
}

enum Start {
    No,
    Container,
    Leaf,
}

pub struct Blocks {
    opts: Options,
    pub tree: Tree,
    pub open: Vec<Open>,
    pub refmap: RefMap,
    doc: NodeId,
    tip: NodeId,
    oldtip: NodeId,
    last_matched: NodeId,
    all_closed: bool,
    line_number: usize,
    offset: usize,
    column: usize,
    next_nonspace: usize,
    next_nonspace_column: usize,
    indent: usize,
    indented: bool,
    blank: bool,
    partially_consumed_tab: bool,
}

fn accepts_lines(kind: &Kind) -> bool {
    matches!(kind, Kind::Paragraph | Kind::CodeBlock { .. } | Kind::HtmlBlock(_))
}

fn can_contain(parent: &Kind, child: &Kind) -> bool {
    match parent {
        Kind::Document | Kind::BlockQuote | Kind::Item(_) | Kind::FootnoteDef { .. } => !matches!(child, Kind::Item(_) | Kind::TableRow { .. }),
        Kind::List(_) => matches!(child, Kind::Item(_)),
        Kind::Table(_) => matches!(child, Kind::TableRow { .. }),
        _ => false,
    }
}

/// Where the last run of line ends (each with the spaces after it) begins: what comes before it is the text.
fn cut_trailing(content: &str) -> usize {
    let kept = content.trim_end_matches([' ', '\n']).len();
    match content[kept..].find('\n') {
        Some(at) => kept + at,
        None => content.len(),
    }
}

/// How many containers deep a block nests: past this, a quote or a list marker is only text, so that a hostile
/// document cannot make the tree deeper than a program can walk.
const MOST_DEEP: usize = 100;

fn maybe_special(s: &str) -> bool {
    s.as_bytes().first().is_some_and(|c| b"#`~*+_=<>0123456789-".contains(c))
}

/// Reads `text` into its blocks.
pub fn parse_blocks(text: &str, opts: &Options) -> Blocks {
    let mut tree = Tree::default();
    let doc = tree.new_node(Kind::Document);
    let mut p = Blocks {
        opts: opts.clone(),
        tree,
        open: vec![Open { open: true, ..Default::default() }],
        refmap: RefMap::new(),
        doc,
        tip: doc,
        oldtip: doc,
        last_matched: doc,
        all_closed: true,
        line_number: 0,
        offset: 0,
        column: 0,
        next_nonspace: 0,
        next_nonspace_column: 0,
        indent: 0,
        indented: false,
        blank: false,
        partially_consumed_tab: false,
    };
    let text = text.replace('\0', "\u{fffd}");
    let mut lines: Vec<&str> = Vec::new();
    let mut start = 0;
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            lines.push(&text[start..i]);
            if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    for line in &lines {
        p.incorporate_line(line);
    }
    while p.tip != NIL {
        let tip = p.tip;
        p.finalize(tip, lines.len());
    }
    p
}

impl Blocks {
    fn depth(&self, mut id: NodeId) -> usize {
        let mut depth = 0;
        while id != NIL && depth <= MOST_DEEP {
            depth += 1;
            id = self.tree.nodes[id].parent;
        }
        depth
    }

    fn kind(&self, id: NodeId) -> &Kind {
        &self.tree.nodes[id].kind
    }

    fn new_block(&mut self, kind: Kind) -> NodeId {
        let id = self.tree.new_node(kind);
        self.open.push(Open { open: true, start_line: self.line_number, ..Default::default() });
        id
    }

    fn peek(&self, ln: &str, at: usize) -> Option<u8> {
        ln.as_bytes().get(at).copied()
    }

    fn find_next_nonspace(&mut self, ln: &str) {
        let b = ln.as_bytes();
        let (mut i, mut cols) = (self.offset, self.column);
        while i < b.len() {
            match b[i] {
                b' ' => {
                    i += 1;
                    cols += 1;
                }
                b'\t' => {
                    i += 1;
                    cols += 4 - (cols % 4);
                }
                _ => break,
            }
        }
        self.blank = i >= b.len();
        self.next_nonspace = i;
        self.next_nonspace_column = cols;
        self.indent = cols - self.column;
        self.indented = self.indent >= 4;
    }

    fn advance_next_nonspace(&mut self) {
        self.offset = self.next_nonspace;
        self.column = self.next_nonspace_column;
        self.partially_consumed_tab = false;
    }

    fn advance_offset(&mut self, ln: &str, mut count: usize, columns: bool) {
        while count > 0 {
            let Some(c) = self.peek(ln, self.offset) else { break };
            if c == b'\t' {
                let to_tab = 4 - (self.column % 4);
                if columns {
                    self.partially_consumed_tab = to_tab > count;
                    let advance = to_tab.min(count);
                    self.column += advance;
                    if !self.partially_consumed_tab {
                        self.offset += 1;
                    }
                    count -= advance;
                } else {
                    self.partially_consumed_tab = false;
                    self.column += to_tab;
                    self.offset += 1;
                    count -= 1;
                }
            } else {
                self.partially_consumed_tab = false;
                self.offset += 1;
                self.column += 1;
                count -= 1;
            }
        }
    }

    fn add_line(&mut self, ln: &str) {
        let mut text = String::new();
        let mut from = self.offset;
        if self.partially_consumed_tab {
            from += 1;
            let to_tab = 4 - (self.column % 4);
            text.push_str(&" ".repeat(to_tab));
        }
        text.push_str(ln.get(from..).unwrap_or(""));
        text.push('\n');
        self.open[self.tip].content.push_str(&text);
    }

    fn add_child(&mut self, kind: Kind) -> NodeId {
        while !can_contain(self.kind(self.tip), &kind) {
            let tip = self.tip;
            self.finalize(tip, self.line_number - 1);
        }
        let node = self.new_block(kind);
        self.tree.append_child(self.tip, node);
        self.tip = node;
        node
    }

    fn close_unmatched_blocks(&mut self) {
        if !self.all_closed {
            while self.oldtip != self.last_matched {
                let parent = self.tree.nodes[self.oldtip].parent;
                let old = self.oldtip;
                self.finalize(old, self.line_number - 1);
                self.oldtip = parent;
            }
            self.all_closed = true;
        }
    }

    fn ends_with_blank_line(&self, mut block: NodeId) -> bool {
        while block != NIL {
            if self.open[block].last_line_blank {
                return true;
            }
            if matches!(self.kind(block), Kind::List(_) | Kind::Item(_)) {
                block = self.tree.nodes[block].last_child;
            } else {
                break;
            }
        }
        false
    }

    fn finalize(&mut self, block: NodeId, _line: usize) {
        let above = self.tree.nodes[block].parent;
        self.open[block].open = false;
        match self.kind(block).clone() {
            Kind::Paragraph => {
                let mut content = std::mem::take(&mut self.open[block].content);
                let mut had_defs = false;
                while content.starts_with('[') {
                    let used = parse_reference(&content, &mut self.refmap);
                    if used == 0 {
                        break;
                    }
                    content.drain(..used);
                    had_defs = true;
                }
                if had_defs && content.bytes().all(|c| matches!(c, b' ' | b'\t' | b'\n')) {
                    self.tree.unlink(block);
                }
                self.open[block].content = content;
            }
            Kind::List(mut data) => {
                let mut tight = true;
                let mut item = self.tree.nodes[block].first_child;
                'outer: while item != NIL {
                    let next_item = self.tree.nodes[item].next;
                    if self.ends_with_blank_line(item) && next_item != NIL {
                        tight = false;
                        break;
                    }
                    let mut sub = self.tree.nodes[item].first_child;
                    while sub != NIL {
                        if self.ends_with_blank_line(sub) && (next_item != NIL || self.tree.nodes[sub].next != NIL) {
                            tight = false;
                            break 'outer;
                        }
                        sub = self.tree.nodes[sub].next;
                    }
                    item = next_item;
                }
                data.tight = tight;
                self.tree.nodes[block].kind = Kind::List(data);
            }
            Kind::CodeBlock { .. } => {
                let content = std::mem::take(&mut self.open[block].content);
                if self.open[block].fenced {
                    let (first, rest) = content.split_once('\n').unwrap_or((&content, ""));
                    let info = unescape_string(first.trim_matches(|c| c == ' ' || c == '\t'));
                    self.tree.nodes[block].kind = Kind::CodeBlock { info, literal: rest.to_string() };
                } else {
                    // (blank lines at the end are not code: the last run of line ends and spaces becomes one line end)
                    let literal = format!("{}\n", &content[..cut_trailing(&content)]);
                    self.tree.nodes[block].kind = Kind::CodeBlock { info: String::new(), literal };
                }
            }
            Kind::HtmlBlock(_) => {
                let content = std::mem::take(&mut self.open[block].content);
                self.tree.nodes[block].kind = Kind::HtmlBlock(content[..cut_trailing(&content)].to_string());
            }
            _ => {}
        }
        self.tip = above;
    }

    fn continue_block(&mut self, ln: &str, container: NodeId) -> Cont {
        match self.kind(container).clone() {
            Kind::Document | Kind::List(_) => Cont::Matched,
            Kind::BlockQuote => {
                if !self.indented && self.peek(ln, self.next_nonspace) == Some(b'>') {
                    self.advance_next_nonspace();
                    self.advance_offset(ln, 1, false);
                    if self.peek(ln, self.offset).is_some_and(is_space_or_tab) {
                        self.advance_offset(ln, 1, true);
                    }
                    Cont::Matched
                } else {
                    Cont::NotMatched
                }
            }
            Kind::Item(data) => {
                if self.blank {
                    if self.tree.nodes[container].first_child == NIL {
                        return Cont::NotMatched;
                    }
                    self.advance_next_nonspace();
                } else if self.indent >= data.marker_offset + data.padding {
                    self.advance_offset(ln, data.marker_offset + data.padding, true);
                } else {
                    return Cont::NotMatched;
                }
                Cont::Matched
            }
            Kind::Heading(_) | Kind::ThematicBreak => Cont::NotMatched,
            Kind::Table(_) => {
                if self.blank {
                    Cont::NotMatched
                } else {
                    Cont::Matched
                }
            }
            Kind::FootnoteDef { .. } => {
                if self.blank {
                    self.advance_next_nonspace();
                    Cont::Matched
                } else if self.indent >= 4 {
                    self.advance_offset(ln, 4, true);
                    Cont::Matched
                } else {
                    Cont::NotMatched
                }
            }
            Kind::CodeBlock { .. } => {
                let info = &self.open[container];
                if info.fenced {
                    let (fc, fl, fo) = (info.fence_char, info.fence_len, info.fence_offset);
                    if self.indent <= 3 && self.peek(ln, self.next_nonspace) == Some(fc) {
                        let rest = &ln[self.next_nonspace..];
                        let run = rest.bytes().take_while(|&c| c == fc).count();
                        if run >= fl && rest[run..].bytes().all(is_space_or_tab) {
                            self.finalize(container, self.line_number);
                            return Cont::Consumed;
                        }
                    }
                    let mut skip = fo;
                    while skip > 0 && self.peek(ln, self.offset).is_some_and(is_space_or_tab) {
                        self.advance_offset(ln, 1, true);
                        skip -= 1;
                    }
                } else if self.indent >= 4 {
                    self.advance_offset(ln, 4, true);
                } else if self.blank {
                    self.advance_next_nonspace();
                } else {
                    return Cont::NotMatched;
                }
                Cont::Matched
            }
            Kind::HtmlBlock(_) => {
                let t = self.open[container].html_type;
                if self.blank && (t == 6 || t == 7) {
                    Cont::NotMatched
                } else {
                    Cont::Matched
                }
            }
            Kind::Paragraph => {
                if self.blank {
                    Cont::NotMatched
                } else {
                    Cont::Matched
                }
            }
            _ => Cont::NotMatched,
        }
    }

    fn incorporate_line(&mut self, ln: &str) {
        let mut all_matched = true;
        self.oldtip = self.tip;
        self.offset = 0;
        self.column = 0;
        self.blank = false;
        self.partially_consumed_tab = false;
        self.line_number += 1;
        let mut container = self.doc;
        loop {
            let last = self.tree.nodes[container].last_child;
            if last == NIL || !self.open[last].open {
                break;
            }
            container = last;
            self.find_next_nonspace(ln);
            match self.continue_block(ln, container) {
                Cont::Matched => {}
                Cont::NotMatched => all_matched = false,
                Cont::Consumed => return,
            }
            if !all_matched {
                container = self.tree.nodes[container].parent;
                break;
            }
        }
        self.all_closed = container == self.oldtip;
        self.last_matched = container;
        let mut matched_leaf = !matches!(self.kind(container), Kind::Paragraph) && accepts_lines(self.kind(container));
        while !matched_leaf {
            self.find_next_nonspace(ln);
            let rest = &ln[self.next_nonspace..];
            let extension = (self.opts.tables && matches!(self.kind(container), Kind::Table(_) | Kind::Paragraph)) || (self.opts.footnotes && rest.starts_with("[^"));
            if !self.indented && !extension && !maybe_special(rest) {
                self.advance_next_nonspace();
                break;
            }
            let mut found = false;
            for which in 0..10 {
                match self.block_start(ln, which, container) {
                    Start::No => {}
                    Start::Container => {
                        container = self.tip;
                        found = true;
                        break;
                    }
                    Start::Leaf => {
                        container = self.tip;
                        matched_leaf = true;
                        found = true;
                        break;
                    }
                }
            }
            if !found {
                self.advance_next_nonspace();
                break;
            }
        }
        // a line that is no more than a lazy continuation of a paragraph
        if !self.all_closed && !self.blank && matches!(self.kind(self.tip), Kind::Paragraph) {
            self.add_line(ln);
        } else {
            self.close_unmatched_blocks();
            if self.blank {
                let last = self.tree.nodes[container].last_child;
                if last != NIL {
                    self.open[last].last_line_blank = true;
                }
            }
            let kind = self.kind(container).clone();
            let last_line_blank = self.blank
                && !(matches!(kind, Kind::BlockQuote)
                    || (matches!(kind, Kind::CodeBlock { .. }) && self.open[container].fenced)
                    || (matches!(kind, Kind::Item(_)) && self.tree.nodes[container].first_child == NIL && self.open[container].start_line == self.line_number));
            let mut cont = container;
            while cont != NIL {
                self.open[cont].last_line_blank = last_line_blank;
                cont = self.tree.nodes[cont].parent;
            }
            if accepts_lines(&kind) {
                self.add_line(ln);
                if matches!(kind, Kind::HtmlBlock(_)) {
                    let t = self.open[container].html_type;
                    if (1..=5).contains(&t) && html_block_end(t, ln.get(self.offset..).unwrap_or("")) {
                        self.finalize(container, self.line_number);
                    }
                }
            } else if self.offset < ln.len() && !self.blank {
                self.add_child(Kind::Paragraph);
                self.advance_next_nonspace();
                self.add_line(ln);
            }
        }
    }

    fn parse_list_marker(&mut self, ln: &str, container: NodeId) -> Option<ListData> {
        if self.indent >= 4 {
            return None;
        }
        let rest = &ln[self.next_nonspace..];
        let b = rest.as_bytes();
        let mut data = ListData { tight: true, marker_offset: self.indent, ..Default::default() };
        let marker_len;
        if matches!(b.first(), Some(b'*' | b'+' | b'-')) {
            marker_len = 1;
            data.bullet = b[0] as char;
        } else {
            let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 || digits > 9 || !matches!(b.get(digits), Some(b'.' | b')')) {
                return None;
            }
            let start: u32 = rest[..digits].parse().ok()?;
            if matches!(self.kind(container), Kind::Paragraph) && start != 1 {
                return None;
            }
            marker_len = digits + 1;
            data.ordered = true;
            data.start = start;
            data.delimiter = b[digits] as char;
        }
        if !matches!(b.get(marker_len), None | Some(b' ' | b'\t')) {
            return None;
        }
        if matches!(self.kind(container), Kind::Paragraph) && rest[marker_len..].bytes().all(is_space_or_tab) {
            return None;
        }
        self.advance_next_nonspace();
        self.advance_offset(ln, marker_len, true);
        let (spaces_start_col, spaces_start_offset) = (self.column, self.offset);
        loop {
            self.advance_offset(ln, 1, true);
            let next = self.peek(ln, self.offset);
            if !(self.column - spaces_start_col < 5 && next.is_some_and(is_space_or_tab)) {
                break;
            }
        }
        let blank_item = self.peek(ln, self.offset).is_none();
        let after = self.column - spaces_start_col;
        if after >= 5 || after < 1 || blank_item {
            data.padding = marker_len + 1;
            self.column = spaces_start_col;
            self.offset = spaces_start_offset;
            if self.peek(ln, self.offset).is_some_and(is_space_or_tab) {
                self.advance_offset(ln, 1, true);
            }
        } else {
            data.padding = marker_len + after;
        }
        Some(data)
    }

    fn block_start(&mut self, ln: &str, which: usize, container: NodeId) -> Start {
        let rest = &ln[self.next_nonspace..];
        match which {
            // block quote
            0 => {
                if !self.indented && rest.starts_with('>') && self.depth(container) < MOST_DEEP {
                    self.advance_next_nonspace();
                    self.advance_offset(ln, 1, false);
                    if self.peek(ln, self.offset).is_some_and(is_space_or_tab) {
                        self.advance_offset(ln, 1, true);
                    }
                    self.close_unmatched_blocks();
                    self.add_child(Kind::BlockQuote);
                    return Start::Container;
                }
                Start::No
            }
            // ATX heading
            1 => {
                if self.indented {
                    return Start::No;
                }
                let hashes = rest.bytes().take_while(|&c| c == b'#').count();
                if hashes == 0 || hashes > 6 {
                    return Start::No;
                }
                let after = rest.as_bytes().get(hashes).copied();
                if !(after.is_none() || after.is_some_and(is_space_or_tab)) {
                    return Start::No;
                }
                self.advance_next_nonspace();
                // (the hashes and the spaces after them)
                let spaces = rest[hashes..].bytes().take_while(|&c| is_space_or_tab(c)).count();
                self.advance_offset(ln, hashes + spaces, false);
                self.close_unmatched_blocks();
                let container = self.add_child(Kind::Heading(hashes as u8));
                let content = ln.get(self.offset..).unwrap_or("");
                // (a closing run of hashes is no part of the heading)
                let only_hashes = {
                    let t = content.trim_start_matches([' ', '\t']);
                    let h = t.trim_start_matches('#');
                    h.len() < t.len() && h.bytes().all(is_space_or_tab)
                };
                let text = if only_hashes {
                    String::new()
                } else {
                    let s1 = content.trim_end_matches([' ', '\t']);
                    let s2 = s1.trim_end_matches('#');
                    if s2.len() < s1.len() && s2.ends_with([' ', '\t']) {
                        s2.trim_end_matches([' ', '\t']).to_string()
                    } else {
                        content.to_string()
                    }
                };
                self.open[container].content = text;
                self.advance_offset(ln, ln.len() - self.offset, false);
                Start::Leaf
            }
            // fenced code
            2 => {
                if self.indented {
                    return Start::No;
                }
                let b = rest.as_bytes();
                let fence = match b.first() {
                    Some(&c @ (b'`' | b'~')) => c,
                    _ => return Start::No,
                };
                let run = b.iter().take_while(|&&c| c == fence).count();
                if run < 3 || (fence == b'`' && rest[run..].contains('`')) {
                    return Start::No;
                }
                self.close_unmatched_blocks();
                let container = self.add_child(Kind::CodeBlock { info: String::new(), literal: String::new() });
                let indent = self.indent;
                let info = &mut self.open[container];
                info.fenced = true;
                info.fence_char = fence;
                info.fence_len = run;
                info.fence_offset = indent;
                self.advance_next_nonspace();
                self.advance_offset(ln, run, false);
                Start::Leaf
            }
            // HTML block
            3 => {
                if self.indented || !rest.starts_with('<') {
                    return Start::No;
                }
                for kind in 1..=7u8 {
                    if html_block_start(kind, rest) && (kind < 7 || (!matches!(self.kind(container), Kind::Paragraph) && !(!self.all_closed && !self.blank && matches!(self.kind(self.tip), Kind::Paragraph)))) {
                        self.close_unmatched_blocks();
                        let b = self.add_child(Kind::HtmlBlock(String::new()));
                        self.open[b].html_type = kind;
                        return Start::Leaf;
                    }
                }
                Start::No
            }
            // setext heading
            4 => {
                if self.indented || !matches!(self.kind(container), Kind::Paragraph) {
                    return Start::No;
                }
                let b = rest.as_bytes();
                let c = match b.first() {
                    Some(&c @ (b'=' | b'-')) => c,
                    _ => return Start::No,
                };
                let run = b.iter().take_while(|&&x| x == c).count();
                if !rest[run..].bytes().all(is_space_or_tab) {
                    return Start::No;
                }
                self.close_unmatched_blocks();
                let mut content = std::mem::take(&mut self.open[container].content);
                while content.starts_with('[') {
                    let used = parse_reference(&content, &mut self.refmap);
                    if used == 0 {
                        break;
                    }
                    content.drain(..used);
                }
                if !content.is_empty() {
                    let heading = self.new_block(Kind::Heading(if c == b'=' { 1 } else { 2 }));
                    self.open[heading].content = content;
                    self.tree.insert_after(container, heading);
                    self.tree.unlink(container);
                    self.tip = heading;
                    self.advance_offset(ln, ln.len() - self.offset, false);
                    Start::Leaf
                } else {
                    self.open[container].content = content;
                    Start::No
                }
            }
            // thematic break
            5 => {
                if self.indented {
                    return Start::No;
                }
                let b = rest.as_bytes();
                let c = match b.first() {
                    Some(&c @ (b'*' | b'_' | b'-')) => c,
                    _ => return Start::No,
                };
                let mut count = 0;
                for &x in b {
                    if x == c {
                        count += 1;
                    } else if !is_space_or_tab(x) {
                        return Start::No;
                    }
                }
                if count < 3 {
                    return Start::No;
                }
                self.close_unmatched_blocks();
                self.add_child(Kind::ThematicBreak);
                self.advance_offset(ln, ln.len() - self.offset, false);
                Start::Leaf
            }
            // list item
            6 => {
                if (self.indented && !matches!(self.kind(container), Kind::List(_))) || self.depth(container) >= MOST_DEEP {
                    return Start::No;
                }
                let Some(data) = self.parse_list_marker(ln, container) else { return Start::No };
                self.close_unmatched_blocks();
                let same = match self.kind(self.tip) {
                    Kind::List(l) => l.ordered == data.ordered && l.delimiter == data.delimiter && l.bullet == data.bullet,
                    _ => false,
                };
                if !same {
                    self.add_child(Kind::List(data.clone()));
                }
                self.add_child(Kind::Item(data));
                Start::Container
            }
            // footnote definition (extension)
            8 => {
                if !self.opts.footnotes || self.indented || matches!(self.kind(container), Kind::Paragraph) || !rest.starts_with("[^") {
                    return Start::No;
                }
                let Some(end) = rest.find(']') else { return Start::No };
                let label = &rest[2..end];
                if label.is_empty() || label.contains(|c: char| c.is_whitespace() || c == '[') || rest.as_bytes().get(end + 1) != Some(&b':') {
                    return Start::No;
                }
                self.close_unmatched_blocks();
                self.advance_next_nonspace();
                self.advance_offset(ln, end + 2, false);
                self.add_child(Kind::FootnoteDef { label: label.to_string() });
                // (the spaces after the colon are no part of the note)
                self.find_next_nonspace(ln);
                if !self.blank {
                    self.advance_next_nonspace();
                }
                Start::Container
            }
            // table (extension): a row of one, or the delimiter row that makes the paragraph's last line its header
            9 => {
                if !self.opts.tables || self.indented {
                    return Start::No;
                }
                match self.kind(container).clone() {
                    Kind::Table(_) => {
                        if self.blank {
                            return Start::No;
                        }
                        self.close_unmatched_blocks();
                        let row = self.add_child(Kind::TableRow { header: false });
                        self.open[row].content = rest.to_string();
                        self.finalize(row, self.line_number);
                        self.advance_offset(ln, ln.len() - self.offset, false);
                        Start::Leaf
                    }
                    Kind::Paragraph => {
                        let Some(aligns) = delimiter_row(rest) else { return Start::No };
                        let content = self.open[container].content.clone();
                        let trimmed = content.trim_end_matches('\n');
                        let (before, header) = match trimmed.rfind('\n') {
                            Some(i) => (&trimmed[..=i], &trimmed[i + 1..]),
                            None => ("", trimmed),
                        };
                        if header.trim().is_empty() || split_row(header).len() != aligns.len() {
                            return Start::No;
                        }
                        self.close_unmatched_blocks();
                        let parent = self.tree.nodes[container].parent;
                        if before.is_empty() {
                            self.tree.unlink(container);
                            self.open[container].open = false;
                            self.open[container].content.clear();
                            self.tip = parent;
                        } else {
                            self.open[container].content = before.to_string();
                            self.finalize(container, self.line_number - 1);
                        }
                        let table = self.add_child(Kind::Table(aligns));
                        let head = self.new_block(Kind::TableRow { header: true });
                        self.open[head].content = header.to_string();
                        self.open[head].open = false;
                        self.tree.append_child(table, head);
                        self.advance_offset(ln, ln.len() - self.offset, false);
                        Start::Leaf
                    }
                    _ => Start::No,
                }
            }
            // indented code
            _ => {
                if self.indented && !matches!(self.kind(self.tip), Kind::Paragraph) && !self.blank {
                    self.advance_offset(ln, 4, true);
                    self.close_unmatched_blocks();
                    self.add_child(Kind::CodeBlock { info: String::new(), literal: String::new() });
                    return Start::Leaf;
                }
                Start::No
            }
        }
    }
}
