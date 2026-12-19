//! Markdown on screen: the tree of `memrium-markdown` laid out in lines and drawn with the toolkit's own text, so a
//! program shows a README, a note or a description without a web engine.
//!
//! ```ignore
//! // state
//! let mut readme = markdown::MarkdownView::new(&text);
//! // in draw: a scrolling view; Some(url) when a link to somewhere else was clicked
//! if let Some(url) = readme.show(ui, [x, y, w, h]) { open(&url) }
//! // or inside a page of your own that scrolls by itself: the height first, then draw
//! let h = readme.height(ui, width);
//! readme.draw(ui, x, y, width, [view_top, view_bottom]);
//! ```
//!
//! What it shows: headings (with the names GitHub links them by, so `[x](#install)` scrolls), paragraphs, emphasis,
//! strikethrough, links, inline code and code blocks, quotes, GitHub's alerts (`> [!NOTE]`), bullet, numbered and task
//! lists, tables (with the columns' alignment), rules, footnotes and pictures a program has handed over
//! ([`MarkdownView::set_image`]; others show their description). Raw HTML is shown as the text inside it.
//!
//! Not done: selecting and copying text, syntax colours in code blocks, italic (emphasis is a little tinted: the
//! painters have bold only).

use crate::draw::Align;
use crate::picture::Pic;
use crate::ui::{Cursor, Ui};
use crate::widgets;
use memrium_markdown::{AlertKind, Align as Column, Document, Kind, NodeId, Options};
use std::collections::HashMap;
use std::sync::Arc;

/// Colours are chosen when drawing, so the theme can change under a laid page.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tone {
    Ink,
    Accent,
    Rgb([f32; 3]),
}

enum Item {
    Text { x: f32, y: f32, text: String, size: f32, bold: bool, mono: bool, tone: Tone, alpha: f32 },
    Fill { r: [f32; 4], radius: f32, tone: Tone, alpha: f32 },
    Glyph { cx: f32, cy: f32, size: f32, icon: &'static str, tone: Tone, alpha: f32 },
    Picture { r: [f32; 4], pic: Arc<Pic> },
}

impl Item {
    /// The top and bottom edge, to leave out what is not in view.
    fn span(&self) -> (f32, f32) {
        match self {
            Item::Text { y, size, .. } => (y - size * 1.2, y + size * 0.6),
            Item::Fill { r, .. } | Item::Picture { r, .. } => (r[1] - 1.0, r[1] + r[3] + 1.0),
            Item::Glyph { cy, size, .. } => (cy - size, cy + size),
        }
    }
}

/// A page laid out for one width.
#[derive(Default)]
struct Laid {
    items: Vec<Item>,
    /// where links are, and where they go
    links: Vec<([f32; 4], String)>,
    /// where headings and footnotes begin (by the name a `#link` uses)
    anchors: HashMap<String, f32>,
    height: f32,
}

#[derive(Clone, PartialEq, Default)]
struct Look {
    bold: bool,
    emphasis: bool,
    mono: bool,
    strike: bool,
    sup: bool,
    dim: bool,
    link: Option<usize>,
}

struct Word {
    text: String,
    w: f32,
    look: Look,
    /// a space follows it
    space: bool,
    /// a line ends after it
    end: bool,
}

/// The nesting of spans beyond which the rest is shown flat (a page made to be deep must not take the stack with it).
const DEEPEST: usize = 48;
/// The narrowest a column of text is made.
const NARROWEST: f32 = 48.0;

struct Lay<'a, 'u> {
    ui: &'a mut Ui<'u>,
    doc: &'a Document,
    images: &'a HashMap<String, Arc<Pic>>,
    heading_ids: HashMap<NodeId, String>,
    size: f32,
    out: Laid,
    urls: Vec<String>,
    /// inside a quote: the text is quieter
    quiet: bool,
}

fn colour_of(kind: AlertKind) -> ([f32; 3], &'static str, &'static str) {
    match kind {
        AlertKind::Note => ([0.25, 0.52, 1.0], "info", "Note"),
        AlertKind::Tip => ([0.2, 0.7, 0.38], "info", "Tip"),
        AlertKind::Important => ([0.62, 0.42, 0.95], "info", "Important"),
        AlertKind::Warning => ([0.92, 0.66, 0.1], "triangle-alert", "Warning"),
        AlertKind::Caution => ([0.93, 0.33, 0.33], "triangle-alert", "Caution"),
    }
}

/// The text inside a piece of raw HTML: no tags (a picture or a rule in it is lost).
fn without_tags(html: &str) -> String {
    // (comments go first, whole: what is in one is not shown, even a `>`)
    let mut text = String::new();
    let mut rest = html;
    while let Some(at) = rest.find("<!--") {
        text.push_str(&rest[..at]);
        rest = rest[at..].find("-->").map_or("", |end| &rest[at + end + 3..]);
    }
    text.push_str(rest);
    let (mut out, mut inside) = (String::new(), false);
    for c in text.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl<'a, 'u> Lay<'a, 'u> {
    fn line_height(&self, size: f32) -> f32 {
        (size * 1.55).round()
    }

    fn width_of(&mut self, text: &str, size: f32, look: &Look) -> f32 {
        if look.mono {
            self.ui.d.measure_mono(text, size * 0.92)
        } else {
            self.ui.measure_raw(text, if look.sup { size * 0.7 } else { size }, look.bold)
        }
    }

    fn space(&mut self, size: f32) -> f32 {
        (self.ui.measure_raw("a a", size, false) - self.ui.measure_raw("aa", size, false)).max(size * 0.22)
    }

    // ---- spans ----

    /// The words of the spans inside `node`, each with how it is to look.
    fn words(&mut self, node: NodeId, size: f32, base: &Look) -> Vec<Word> {
        let mut words = Vec::new();
        let mut pending = false;
        for child in self.doc.children(node) {
            self.span(child, size, base, 0, &mut words, &mut pending);
        }
        words
    }

    fn push(&mut self, words: &mut Vec<Word>, pending: &mut bool, text: &str, size: f32, look: &Look) {
        if *pending {
            if let Some(last) = words.last_mut() {
                last.space = true;
            }
            *pending = false;
        }
        let w = self.width_of(text, size, look);
        words.push(Word { text: text.to_string(), w, look: look.clone(), space: false, end: false });
    }

    fn text_words(&mut self, text: &str, size: f32, look: &Look, words: &mut Vec<Word>, pending: &mut bool) {
        if text.starts_with(char::is_whitespace) {
            *pending = true;
        }
        for piece in text.split_whitespace() {
            self.push(words, pending, piece, size, look);
            *pending = true;
        }
        if !text.ends_with(char::is_whitespace) {
            // (the next word follows with no space: `a*b*c`)
            *pending = false;
        }
    }

    fn span(&mut self, node: NodeId, size: f32, look: &Look, depth: usize, words: &mut Vec<Word>, pending: &mut bool) {
        match self.doc.kind(node).clone() {
            Kind::Text(t) => self.text_words(&t, size, look, words, pending),
            Kind::Code(c) => {
                let l = Look { mono: true, ..look.clone() };
                self.text_words(&c, size, &l, words, pending);
            }
            Kind::SoftBreak => *pending = true,
            Kind::LineBreak => {
                if let Some(last) = words.last_mut() {
                    last.end = true;
                }
                *pending = false;
            }
            Kind::HtmlInline(h) => {
                let tag = h.trim().trim_start_matches('<').trim_start_matches('/').to_ascii_lowercase();
                if tag.starts_with("br") {
                    if let Some(last) = words.last_mut() {
                        last.end = true;
                    }
                    *pending = false;
                }
            }
            Kind::FootnoteRef { label, number, .. } => {
                self.urls.push(format!("#fn-{label}"));
                let l = Look { sup: true, link: Some(self.urls.len() - 1), ..look.clone() };
                *pending = false;
                self.push(words, pending, &number.to_string(), size, &l);
            }
            Kind::Image { dest, .. } => {
                let alt = self.doc.plain_text(node);
                let l = Look { dim: true, ..look.clone() };
                let text = if alt.trim().is_empty() { "image".to_string() } else { alt };
                let _ = dest;
                self.text_words(&format!("[{}]", text.trim()), size, &l, words, pending);
            }
            kind => {
                let mut l = look.clone();
                match kind {
                    Kind::Emph => l.emphasis = true,
                    Kind::Strong => l.bold = true,
                    Kind::Strike => l.strike = true,
                    Kind::Link { dest, .. } => {
                        self.urls.push(dest);
                        l.link = Some(self.urls.len() - 1);
                    }
                    _ => {}
                }
                if depth >= DEEPEST {
                    let flat = self.doc.plain_text(node);
                    self.text_words(&flat, size, &l, words, pending);
                    return;
                }
                for child in self.doc.children(node) {
                    self.span(child, size, &l, depth + 1, words, pending);
                }
            }
        }
    }

    /// A word wider than a whole line, cut into pieces that fit.
    fn cut(&mut self, words: Vec<Word>, size: f32, w: f32) -> Vec<Word> {
        let mut out = Vec::with_capacity(words.len());
        for word in words {
            if word.w <= w {
                out.push(word);
                continue;
            }
            let (space, end, look) = (word.space, word.end, word.look.clone());
            let mut piece = String::new();
            for c in word.text.chars() {
                piece.push(c);
                if self.width_of(&piece, size, &look) > w && piece.chars().count() > 1 {
                    piece.pop();
                    let width = self.width_of(&piece, size, &look);
                    out.push(Word { text: std::mem::take(&mut piece), w: width, look: look.clone(), space: false, end: true });
                    piece.push(c);
                }
            }
            let width = self.width_of(&piece, size, &look);
            out.push(Word { text: piece, w: width, look, space, end });
        }
        out
    }

    /// Lines of words from `x`, `w` wide, starting at `y`: puts them in the page and says how far down it came.
    #[allow(clippy::too_many_arguments)]
    fn flow(&mut self, words: Vec<Word>, x: f32, y: f32, w: f32, size: f32, bold: bool, align: Column) -> f32 {
        let w = w.max(8.0);
        let mut words = self.cut(words, size, w);
        if bold {
            for word in &mut words {
                word.look.bold = true;
            }
        }
        let sp = self.space(size);
        let lh = self.line_height(size);
        // which words go on which line
        let mut lines: Vec<(usize, usize)> = Vec::new();
        let (mut start, mut at) = (0, 0.0_f32);
        for (i, word) in words.iter().enumerate() {
            if i > start && at + word.w > w + 0.5 {
                lines.push((start, i));
                (start, at) = (i, 0.0);
            }
            at += word.w + if word.space { sp } else { 0.0 };
            if word.end {
                lines.push((start, i + 1));
                (start, at) = (i + 1, 0.0);
            }
        }
        if start < words.len() {
            lines.push((start, words.len()));
        }
        let mut top = y;
        for (from, to) in lines {
            let mut width = 0.0;
            for (i, word) in words[from..to].iter().enumerate() {
                width += word.w + if from + i + 1 < to && word.space { sp } else { 0.0 };
            }
            let mut cx = x + match align {
                Column::Center => (w - width) / 2.0,
                Column::Right => w - width,
                _ => 0.0,
            };
            let base = top + lh / 2.0 + size * 0.34;
            // runs of one look
            let mut run: Option<(usize, f32)> = None;
            for i in from..=to {
                let ends = i == to || run.is_some_and(|(s, _)| words[s].look != words[i].look);
                if ends {
                    if let Some((s, rx)) = run.take() {
                        let e = i;
                        let mut text = String::new();
                        for (k, word) in words[s..e].iter().enumerate() {
                            text.push_str(&word.text);
                            if s + k + 1 < e && word.space {
                                text.push(' ');
                            }
                        }
                        let rw = cx - rx - if words[e - 1].space { sp } else { 0.0 };
                        self.run(&text, rx, rw, base, size, lh, &words[s].look);
                    }
                }
                if i == to {
                    break;
                }
                if run.is_none() {
                    run = Some((i, cx));
                }
                cx += words[i].w + if words[i].space { sp } else { 0.0 };
            }
            top += lh;
        }
        top
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, text: &str, x: f32, w: f32, base: f32, size: f32, lh: f32, look: &Look) {
        let quiet = look.dim || self.quiet;
        let (tone, alpha) = if look.link.is_some() {
            (Tone::Accent, 1.0)
        } else if look.emphasis {
            (Tone::Accent, 0.8)
        } else if quiet {
            (Tone::Ink, 0.62)
        } else {
            (Tone::Ink, 0.92)
        };
        if look.mono {
            self.out.items.push(Item::Fill { r: [x - 3.0, base - size * 0.95, w + 6.0, size * 1.35], radius: 4.0, tone: Tone::Ink, alpha: 0.09 });
        }
        let (size_now, base_now) = if look.sup { (size * 0.7, base - size * 0.4) } else if look.mono { (size * 0.92, base) } else { (size, base) };
        self.out.items.push(Item::Text { x, y: base_now, text: text.to_string(), size: size_now, bold: look.bold, mono: look.mono, tone, alpha });
        if look.strike {
            self.out.items.push(Item::Fill { r: [x, base - size * 0.3, w, 1.2], radius: 0.0, tone, alpha });
        }
        if let Some(link) = look.link {
            if !look.sup {
                self.out.items.push(Item::Fill { r: [x, base + 2.0, w, 1.0], radius: 0.0, tone: Tone::Accent, alpha: 0.5 });
            }
            let url = self.urls[link].clone();
            self.out.links.push(([x - 1.0, base - lh * 0.62, w + 2.0, lh * 0.9], url));
        }
    }

    // ---- blocks ----

    /// The blocks that are children of `parent`, one under the other, from `y`. Gives the bottom.
    fn blocks(&mut self, parent: NodeId, x: f32, mut y: f32, w: f32, tight: bool) -> f32 {
        let gap = if tight { 3.0 } else { (self.size * 0.8).round() };
        let mut first = true;
        for child in self.doc.children(parent).collect::<Vec<_>>() {
            if matches!(self.doc.kind(child), Kind::FootnoteDef { .. }) {
                continue;
            }
            let before = self.out.items.len();
            let top = if first { y } else { y + gap };
            let bottom = self.block(child, x, top, w);
            if bottom > top || self.out.items.len() > before {
                y = bottom;
                first = false;
            }
        }
        y
    }

    fn block(&mut self, node: NodeId, x: f32, y: f32, w: f32) -> f32 {
        let size = self.size;
        match self.doc.kind(node).clone() {
            Kind::Paragraph => {
                let kids: Vec<NodeId> = self.doc.children(node).collect();
                if let [only] = kids[..] {
                    if let Kind::Image { dest, .. } = self.doc.kind(only) {
                        if let Some(pic) = self.images.get(dest).cloned() {
                            return self.picture(pic, x, y, w);
                        }
                    }
                }
                let words = self.words(node, size, &Look::default());
                self.flow(words, x, y, w, size, false, Column::None)
            }
            Kind::Heading(level) => {
                let scale = [1.85, 1.5, 1.28, 1.12, 1.0, 0.92][(level as usize).clamp(1, 6) - 1];
                if let Some(id) = self.heading_ids.get(&node).cloned() {
                    self.out.anchors.insert(id, y);
                }
                let words = self.words(node, size * scale, &Look { bold: true, ..Look::default() });
                let mut bottom = self.flow(words, x, y, w, size * scale, true, Column::None);
                if level <= 2 {
                    bottom += 5.0;
                    self.out.items.push(Item::Fill { r: [x, bottom, w, 1.0], radius: 0.0, tone: Tone::Ink, alpha: 0.14 });
                    bottom += 1.0;
                }
                bottom
            }
            Kind::CodeBlock { info, literal } => self.code(&info, &literal, x, y, w),
            Kind::BlockQuote => {
                let was = self.quiet;
                self.quiet = true;
                let bottom = self.blocks(node, x + 15.0, y, w - 15.0, false);
                self.quiet = was;
                self.out.items.push(Item::Fill { r: [x, y, 3.0, (bottom - y).max(0.0)], radius: 1.5, tone: Tone::Ink, alpha: 0.25 });
                bottom
            }
            Kind::Alert(kind) => {
                let (rgb, icon, title) = colour_of(kind);
                let lh = self.line_height(size);
                self.out.items.push(Item::Glyph { cx: x + 22.0, cy: y + lh / 2.0, size: size * 0.95, icon, tone: Tone::Rgb(rgb), alpha: 1.0 });
                self.out.items.push(Item::Text { x: x + 36.0, y: y + lh / 2.0 + size * 0.34, text: title.to_string(), size, bold: true, mono: false, tone: Tone::Rgb(rgb), alpha: 1.0 });
                let bottom = self.blocks(node, x + 15.0, y + lh + 3.0, w - 15.0, false);
                self.out.items.push(Item::Fill { r: [x, y, 3.0, bottom - y], radius: 1.5, tone: Tone::Rgb(rgb), alpha: 1.0 });
                bottom
            }
            Kind::List(data) => {
                let mut y = y;
                let mut number = data.start;
                let items: Vec<NodeId> = self.doc.children(node).collect();
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        y += if data.tight { 3.0 } else { (size * 0.6).round() };
                    }
                    y = self.list_item(*item, &data, number, x, y, w);
                    number += 1;
                }
                y
            }
            Kind::ThematicBreak => {
                self.out.items.push(Item::Fill { r: [x, y + 6.0, w, 1.5], radius: 0.7, tone: Tone::Ink, alpha: 0.18 });
                y + 13.0
            }
            Kind::HtmlBlock(h) => {
                let text = without_tags(&h);
                if text.is_empty() {
                    return y;
                }
                let words = self.words_of_text(&text, size, &Look { dim: true, ..Look::default() });
                self.flow(words, x, y, w, size, false, Column::None)
            }
            Kind::Table(aligns) => self.table(node, &aligns, x, y, w),
            _ => y,
        }
    }

    fn words_of_text(&mut self, text: &str, size: f32, look: &Look) -> Vec<Word> {
        let (mut words, mut pending) = (Vec::new(), false);
        self.text_words(text, size, look, &mut words, &mut pending);
        words
    }

    fn picture(&mut self, pic: Arc<Pic>, x: f32, y: f32, w: f32) -> f32 {
        let (pw, ph) = (pic.w.max(1) as f32, pic.h.max(1) as f32);
        let scale = (w / pw).min(1.0);
        let r = [x, y, pw * scale, ph * scale];
        self.out.items.push(Item::Picture { r, pic });
        y + r[3]
    }

    fn code(&mut self, info: &str, literal: &str, x: f32, y: f32, w: f32) -> f32 {
        let size = self.size * 0.9;
        let cw = self.ui.d.measure_mono("0", size).max(1.0);
        let pad = 11.0;
        let per = (((w - pad * 2.0) / cw).floor() as usize).max(8);
        let lh = (size * 1.5).round();
        let mut lines: Vec<String> = Vec::new();
        for line in literal.trim_end_matches('\n').split('\n') {
            let chars: Vec<char> = line.replace('\t', "    ").chars().collect();
            if chars.is_empty() {
                lines.push(String::new());
            }
            for piece in chars.chunks(per) {
                lines.push(piece.iter().collect());
            }
        }
        let h = lines.len() as f32 * lh + pad * 2.0 - 4.0;
        self.out.items.push(Item::Fill { r: [x, y, w, h], radius: 8.0, tone: Tone::Ink, alpha: 0.075 });
        for (i, line) in lines.iter().enumerate() {
            if !line.is_empty() {
                let base = y + pad - 2.0 + i as f32 * lh + lh / 2.0 + size * 0.33;
                self.out.items.push(Item::Text { x: x + pad, y: base, text: line.clone(), size, bold: false, mono: true, tone: Tone::Ink, alpha: 0.9 });
            }
        }
        if let Some(lang) = info.split_whitespace().next() {
            self.out.items.push(Item::Text { x: x + w - 9.0, y: y + 15.0, text: lang.to_string(), size: size * 0.8, bold: false, mono: false, tone: Tone::Ink, alpha: 0.4 });
            // (right edge: drawn as left text moved by its width)
            if let Some(Item::Text { x: tx, size: ts, text, .. }) = self.out.items.last_mut() {
                *tx -= self.ui.d.measure(text, *ts, false);
            }
        }
        y + h
    }

    fn list_item(&mut self, item: NodeId, list: &memrium_markdown::ListData, number: u32, x: f32, y: f32, w: f32) -> f32 {
        let size = self.size;
        let lh = self.line_height(size);
        let task = match self.doc.kind(item) {
            Kind::Item(d) => d.task,
            _ => None,
        };
        let indent = if list.ordered { 30.0 } else { 24.0 };
        let mid = y + lh / 2.0;
        if let Some(done) = task {
            let d = size * 1.15;
            if done {
                self.out.items.push(Item::Fill { r: [x + 1.0, mid - d / 2.0, d, d], radius: 4.0, tone: Tone::Accent, alpha: 1.0 });
                self.out.items.push(Item::Glyph { cx: x + 1.0 + d / 2.0, cy: mid, size: d * 0.78, icon: "check", tone: Tone::Rgb([1.0; 3]), alpha: 1.0 });
            } else {
                self.out.items.push(Item::Glyph { cx: x + 1.0 + d / 2.0, cy: mid, size: d * 1.15, icon: "square", tone: Tone::Ink, alpha: 0.5 });
            }
        } else if list.ordered {
            let text = format!("{number}.");
            let tw = self.ui.measure_raw(&text, size, false);
            self.out.items.push(Item::Text { x: x + indent - 8.0 - tw, y: mid + size * 0.34, text, size, bold: false, mono: false, tone: Tone::Ink, alpha: 0.55 });
        } else {
            self.out.items.push(Item::Fill { r: [x + 6.0, mid - 2.5, 5.0, 5.0], radius: 2.5, tone: Tone::Ink, alpha: 0.6 });
        }
        let bottom = self.blocks(item, x + indent, y, w - indent, list.tight);
        bottom.max(y + lh)
    }

    fn table(&mut self, node: NodeId, aligns: &[Column], x: f32, y: f32, w: f32) -> f32 {
        let size = self.size;
        let cols = aligns.len().max(1);
        let pad = 10.0;
        let rows: Vec<NodeId> = self.doc.children(node).collect();
        // what each cell would take on one line, and its longest word
        let (mut natural, mut least) = (vec![0.0_f32; cols], vec![0.0_f32; cols]);
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in self.doc.children(*row).enumerate().take(cols) {
                let look = Look { bold: r == 0, ..Look::default() };
                let words = self.words(cell, size, &look);
                let sp = self.space(size);
                let total: f32 = words.iter().map(|k| k.w + if k.space { sp } else { 0.0 }).sum();
                natural[c] = natural[c].max(total);
                least[c] = least[c].max(words.iter().map(|k| k.w).fold(0.0, f32::max).min(w / cols as f32 * 1.6));
            }
        }
        let room = (w - pad * 2.0 * cols as f32).max(NARROWEST);
        let want: f32 = natural.iter().sum();
        let mut width = natural.clone();
        if want > room {
            let floor: f32 = least.iter().sum();
            if floor >= room {
                for (c, v) in width.iter_mut().enumerate() {
                    *v = least[c] * room / floor;
                }
            } else {
                let extra = room - floor;
                let more: f32 = natural.iter().zip(&least).map(|(n, l)| (n - l).max(0.0)).sum();
                for (c, v) in width.iter_mut().enumerate() {
                    *v = least[c] + (natural[c] - least[c]).max(0.0) * extra / more.max(1.0);
                }
            }
        }
        let total_w: f32 = width.iter().sum::<f32>() + pad * 2.0 * cols as f32;
        let mut top = y;
        let mut band = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let head = r == 0;
            let mut cx = x;
            let mut bottom = top;
            let first_item = self.out.items.len();
            for (c, cell) in self.doc.children(*row).enumerate().take(cols) {
                let look = Look { bold: head, ..Look::default() };
                let words = self.words(cell, size, &look);
                let b = self.flow(words, cx + pad, top + 7.0, width[c], size, head, aligns[c]);
                bottom = bottom.max(b);
                cx += width[c] + pad * 2.0;
            }
            bottom += 7.0;
            band.push((first_item, [x, top, total_w, bottom - top], head, r));
            top = bottom;
        }
        // the bands go under the text laid for their rows
        let mut under = Vec::new();
        for (first, rect, head, r) in &band {
            if *head {
                under.push((*first, Item::Fill { r: *rect, radius: 0.0, tone: Tone::Ink, alpha: 0.075 }));
            } else if r % 2 == 0 {
                under.push((*first, Item::Fill { r: *rect, radius: 0.0, tone: Tone::Ink, alpha: 0.035 }));
            }
        }
        for (shift, (first, item)) in under.into_iter().enumerate() {
            self.out.items.insert(first + shift, item);
        }
        for (_, rect, _, r) in &band {
            if *r > 0 {
                self.out.items.push(Item::Fill { r: [rect[0], rect[1], rect[2], 1.0], radius: 0.0, tone: Tone::Ink, alpha: if *r == 1 { 0.22 } else { 0.1 } });
            }
        }
        self.out.items.push(Item::Fill { r: [x, y, total_w, 1.0], radius: 0.0, tone: Tone::Ink, alpha: 0.18 });
        self.out.items.push(Item::Fill { r: [x, top - 1.0, total_w, 1.0], radius: 0.0, tone: Tone::Ink, alpha: 0.18 });
        top
    }

    /// The footnotes, after a rule.
    fn notes(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let notes: Vec<_> = self.doc.notes().to_vec();
        if notes.is_empty() {
            return y;
        }
        y += 14.0;
        self.out.items.push(Item::Fill { r: [x, y, w, 1.0], radius: 0.0, tone: Tone::Ink, alpha: 0.18 });
        y += 12.0;
        let size = self.size * 0.92;
        let saved = std::mem::replace(&mut self.size, size);
        for (i, note) in notes.iter().enumerate() {
            self.out.anchors.insert(format!("fn-{}", note.label), y);
            let text = format!("{}.", i + 1);
            let tw = self.ui.measure_raw(&text, size, false);
            self.out.items.push(Item::Text { x: x + 24.0 - 8.0 - tw, y: y + self.line_height(size) / 2.0 + size * 0.34, text, size, bold: false, mono: false, tone: Tone::Ink, alpha: 0.55 });
            y = self.blocks(note.def, x + 24.0, y, w - 24.0, true) + 6.0;
        }
        self.size = saved;
        y
    }
}

/// A Markdown text on screen.
pub struct MarkdownView {
    text: String,
    doc: Document,
    images: HashMap<String, Arc<Pic>>,
    version: u64,
    laid: Option<((u32, u32, u64), Laid)>,
    /// how far down the scrolling view is (a target; 0 = the top)
    pub scroll: f32,
    /// the size of the letters of a paragraph
    pub size: f32,
}

impl MarkdownView {
    /// Shows `text` the way GitHub reads it.
    pub fn new(text: &str) -> MarkdownView {
        MarkdownView { text: text.to_string(), doc: memrium_markdown::parse_with(text, &Options::github()), images: HashMap::new(), version: 0, laid: None, scroll: 0.0, size: 15.0 }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Shows another text (the view goes back to the top when it is another one).
    pub fn set_text(&mut self, text: &str) {
        if self.text != text {
            self.text = text.to_string();
            self.doc = memrium_markdown::parse_with(text, &Options::github());
            self.laid = None;
            self.scroll = 0.0;
        }
    }

    pub fn set_size(&mut self, size: f32) {
        if (self.size - size).abs() > 0.01 {
            self.size = size;
            self.laid = None;
        }
    }

    /// Hands over a picture the text names (`![logo](logo.png)`): one that stands alone in a paragraph is drawn.
    pub fn set_image(&mut self, url: &str, pic: Arc<Pic>) {
        self.images.insert(url.to_string(), pic);
        self.version += 1;
        self.laid = None;
    }

    /// The addresses of the pictures the text names that have not been handed over, for the program to load.
    pub fn images_wanted(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![self.doc.root()];
        while let Some(n) = stack.pop() {
            if let Kind::Image { dest, .. } = self.doc.kind(n) {
                if !self.images.contains_key(dest) && !out.contains(dest) {
                    out.push(dest.clone());
                }
            }
            stack.extend(self.doc.children(n));
        }
        out
    }

    /// The document that was read, to walk it for something else (a table of contents).
    pub fn document(&self) -> &Document {
        &self.doc
    }

    fn lay(&mut self, ui: &mut Ui<'_>, width: f32) {
        let key = (width.to_bits(), self.size.to_bits(), self.version ^ u64::from(ui.dark));
        if self.laid.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let width = width.max(NARROWEST);
        let mut lay = Lay { ui, doc: &self.doc, images: &self.images, heading_ids: self.doc.heading_anchors(), size: self.size, out: Laid::default(), urls: Vec::new(), quiet: false };
        let y = lay.blocks(self.doc.root(), 0.0, 0.0, width, false);
        let y = lay.notes(0.0, y, width);
        lay.out.height = y;
        let out = std::mem::take(&mut lay.out);
        self.laid = Some((key, out));
    }

    /// How tall the text is at `width`.
    pub fn height(&mut self, ui: &mut Ui<'_>, width: f32) -> f32 {
        self.lay(ui, width);
        self.laid.as_ref().map_or(0.0, |(_, l)| l.height)
    }

    /// Where the heading or footnote named `anchor` (`install`, `fn-1`; no `#`) begins, down from the top of the text.
    pub fn anchor(&self, anchor: &str) -> Option<f32> {
        self.laid.as_ref()?.1.anchors.get(anchor.trim_start_matches('#')).copied()
    }

    /// Scrolls to an anchor. False if the text has none of that name.
    pub fn jump(&mut self, anchor: &str) -> bool {
        match self.anchor(anchor) {
            Some(y) => {
                self.scroll = (y - 8.0).max(0.0);
                true
            }
            None => false,
        }
    }

    /// Draws the text at (`x`, `y`) `width` wide, with no scrolling of its own: for a page that scrolls by itself.
    /// `view` is the part of the screen that shows (top and bottom) so the rest is left out. Gives the address of a
    /// link that was clicked; `#name` ones for this text are answered by [`MarkdownView::jump`] (or ignored).
    pub fn draw(&mut self, ui: &mut Ui<'_>, x: f32, y: f32, width: f32, view: [f32; 2]) -> Option<String> {
        self.lay(ui, width);
        let (_, laid) = self.laid.as_ref()?;
        paint(ui, laid, x, y, view);
        let mut clicked = None;
        for (r, url) in &laid.links {
            let r = [r[0] + x, r[1] + y, r[2], r[3]];
            if ui.hit(r) && r[1] + r[3] > view[0] && r[1] < view[1] {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    clicked = Some(url.clone());
                }
            }
        }
        clicked
    }

    /// A view of its own: the text in `rect`, scrolled by the wheel and a bar. Gives the address of a link that was
    /// clicked, except the ones to a place in this text, which scroll to it.
    pub fn show(&mut self, ui: &mut Ui<'_>, rect: [f32; 4]) -> Option<String> {
        let width = rect[2] - widgets::BAR_ZONE;
        self.lay(ui, width);
        let height = self.laid.as_ref().map_or(0.0, |(_, l)| l.height);
        let scrolled = widgets::scroll_area(ui, rect, height + 16.0, &mut self.scroll);
        let top = scrolled.y(0.0);
        let clicked = if ui.hit(rect) { self.draw(ui, rect[0], top, width, [rect[1], rect[1] + rect[3]]) } else {
            let (_, laid) = self.laid.as_ref()?;
            paint(ui, laid, rect[0], top, [rect[1], rect[1] + rect[3]]);
            None
        };
        scrolled.end(ui);
        let url = clicked?;
        if let Some(name) = url.strip_prefix('#') {
            self.jump(name);
            return None;
        }
        Some(url)
    }
}

fn colour(ui: &Ui<'_>, tone: Tone) -> [f32; 3] {
    match tone {
        Tone::Ink => ui.ink,
        Tone::Accent => ui.accent,
        Tone::Rgb(c) => c,
    }
}

fn paint(ui: &mut Ui<'_>, laid: &Laid, x: f32, y: f32, view: [f32; 2]) {
    for item in &laid.items {
        let (a, b) = item.span();
        if b + y < view[0] || a + y > view[1] {
            continue;
        }
        match item {
            Item::Text { x: tx, y: ty, text, size, bold, mono, tone, alpha } => {
                let c = colour(ui, *tone);
                if *mono {
                    ui.d.text_mono(x + tx, y + ty, text, *size, c, *alpha, Align::Left);
                } else {
                    ui.text_raw(x + tx, y + ty, text, *size, *bold, c, *alpha, Align::Left);
                }
            }
            Item::Fill { r, radius, tone, alpha } => {
                let c = colour(ui, *tone);
                ui.d.fill([r[0] + x, r[1] + y, r[2], r[3]], *radius, c, *alpha);
            }
            Item::Glyph { cx, cy, size, icon, tone, alpha } => {
                let c = colour(ui, *tone);
                ui.d.glyph(cx + x, cy + y, *size, icon, c, *alpha);
            }
            Item::Picture { r, pic } => {
                ui.d.picture([r[0] + x, r[1] + y, r[2], r[3]], pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::soft::{Gfx, SoftDraw};
    use crate::style::Style;
    use crate::ui::State;

    const SAMPLE: &str = "# Project `foo`\n\n> [!NOTE]\n> Needs Rust 1.80+.\n\nSome *emphasis*, **bold**, ~~gone~~ and a [link](https://example.com) with `code`, plus www.example.org and a note[^1].\n\n- [x] done\n- [ ] todo\n  1. nested\n  2. numbers\n\n| Option | Type | Default |\n|:--|:-:|--:|\n| `--jobs` | int | 4 |\n| `--quiet` | bool | false |\n\n```rust\nfn main() { println!(\"hello\"); }\n```\n\n---\n\n## Install\n\nText.\n\n[^1]: The footnote.\n";

    /// Draws `text` once into a buffer of `w` x `h` and gives it (premultiplied BGRA) with what the view says.
    fn frame(view: &mut MarkdownView, w: usize, h: usize, dark: bool) -> (Vec<u8>, f32) {
        frame_at(view, w, h, dark, 1.0)
    }

    /// The same on a buffer `scale` times larger (w and h are logical).
    fn frame_at(view: &mut MarkdownView, w: usize, h: usize, dark: bool, scale: f32) -> (Vec<u8>, f32) {
        let (pw, ph) = ((w as f32 * scale) as usize, (h as f32 * scale) as usize);
        let mut state = State::default();
        let mut gfx = Gfx::new();
        let mut buf = vec![0u8; pw * ph * 4];
        let mut canvas = Canvas::new(&mut buf, pw, ph);
        canvas.clear(if dark { [30, 30, 32] } else { [250, 250, 250] }, 1.0);
        let mut painter = SoftDraw::new(&mut canvas, &mut gfx).scaled(scale);
        let dt = state.begin_frame();
        let mut ui = Ui::new(&mut painter, &mut state, Style::new(dark, [0.23, 0.55, 1.0]), dt);
        view.show(&mut ui, [10.0, 10.0, w as f32 - 20.0, h as f32 - 20.0]);
        let height = view.height(&mut ui, w as f32 - 20.0 - widgets::BAR_ZONE);
        let seen = ui.edit_seen;
        state.end_frame(seen);
        (buf, height)
    }

    #[test]
    fn the_sample_is_laid_out_and_drawn_at_every_width() {
        let mut view = MarkdownView::new(SAMPLE);
        let mut last = 0.0;
        for w in [900, 600, 320, 140] {
            let (buf, h) = frame(&mut view, w, 900, false);
            assert!(h > 200.0, "{w}: {h}");
            // narrower is taller
            assert!(h >= last - 1.0, "{w}: {h} < {last}");
            last = h;
            assert!(buf.chunks(4).any(|p| p[0] < 120), "nothing dark was drawn at {w}");
        }
    }

    #[test]
    fn headings_and_notes_can_be_jumped_to() {
        let mut view = MarkdownView::new(SAMPLE);
        frame(&mut view, 600, 400, false);
        let install = view.anchor("install").expect("install");
        let note = view.anchor("fn-1").expect("fn-1");
        assert!(install > 100.0 && note > install, "{install} {note}");
        assert!(view.jump("#install") && (view.scroll - (install - 8.0)).abs() < 0.01);
        assert!(!view.jump("nowhere"));
    }

    #[test]
    fn comments_and_tags_leave_only_their_text() {
        assert_eq!(without_tags("<!-- a > b -->\n<p align=\"center\">Hi <b>there</b></p>"), "Hi there");
        assert_eq!(without_tags("<!-- never closed"), "");
        assert_eq!(without_tags("x <!-- c --> y"), "x y");
    }

    #[test]
    fn nothing_breaks_on_odd_text() {
        for text in ["", "\n\n", "|", "| a |\n|-|", &"> ".repeat(300), &"- ".repeat(300), &"*a ".repeat(3000), &"x".repeat(5000), "![](x)", "<div>only html</div>", "[^1]: lone"] {
            let mut view = MarkdownView::new(text);
            let (_, h) = frame(&mut view, 300, 300, true);
            assert!(h.is_finite() && h >= 0.0);
        }
    }

    /// `TMP_SHOT=path cargo test -p chebrium markdown_shot` saves the sample as a picture.
    #[test]
    fn markdown_shot() {
        let Ok(path) = std::env::var("TMP_SHOT") else { return };
        let mut view = MarkdownView::new(SAMPLE);
        let scale: f32 = std::env::var("TMP_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let (mut buf, _) = frame_at(&mut view, 760, 700, std::env::var("TMP_DARK").is_ok(), scale);
        for p in buf.chunks_mut(4) {
            p.swap(0, 2);
        }
        image::save_buffer(path, &buf, (760.0 * scale) as u32, (700.0 * scale) as u32, image::ColorType::Rgba8).expect("save");
    }
}
