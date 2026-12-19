//! The document written as HTML, the way the specification's examples show it (and the extensions' examples, for the
//! parts that are theirs).

use crate::scan::{escape_html, normalize_uri};
use crate::tree::{AlertKind, Align, Kind, NodeId, Tree, NIL};
use crate::{Note, Options};
use std::collections::HashMap;

struct Out<'a> {
    text: String,
    /// inside an image's description: only the text is written, no tags
    plain: usize,
    opts: &'a Options,
    anchors: &'a HashMap<NodeId, String>,
    /// the links back from a note, to be written at the end of this paragraph
    backrefs: Option<(NodeId, String)>,
}

impl Out<'_> {
    fn cr(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
    }

    fn tag(&mut self, name: &str, attrs: &[(&str, String)], self_closing: bool) {
        if self.plain > 0 {
            return;
        }
        self.text.push('<');
        self.text.push_str(name);
        for (k, v) in attrs {
            self.text.push(' ');
            self.text.push_str(k);
            self.text.push_str("=\"");
            self.text.push_str(v);
            self.text.push('"');
        }
        if self_closing {
            self.text.push_str(" /");
        }
        self.text.push('>');
    }

    /// Raw HTML as it is, but with the tags GitHub does not allow (`<script>`, `<iframe>`…) made text.
    fn raw(&mut self, html: &str) {
        if !self.opts.tagfilter {
            self.text.push_str(html);
            return;
        }
        const FILTERED: [&str; 9] = ["title", "textarea", "style", "xmp", "iframe", "noembed", "noframes", "script", "plaintext"];
        let mut rest = html;
        while let Some(at) = rest.find('<') {
            self.text.push_str(&rest[..at]);
            let tag = rest[at + 1..].strip_prefix('/').unwrap_or(&rest[at + 1..]);
            let len = tag.bytes().take_while(|c| c.is_ascii_alphanumeric()).count();
            let after = tag.as_bytes().get(len).copied();
            let hit = FILTERED.iter().any(|t| t.eq_ignore_ascii_case(&tag[..len])) && matches!(after, None | Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0c | b'/' | b'>'));
            self.text.push_str(if hit { "&lt;" } else { "<" });
            rest = &rest[at + 1..];
        }
        self.text.push_str(rest);
    }
}

fn esc(s: &str) -> String {
    let mut out = String::new();
    escape_html(&mut out, s);
    out
}

pub fn to_html(tree: &Tree, root: NodeId, opts: &Options, notes: &[Note], anchors: &HashMap<NodeId, String>) -> String {
    let mut out = Out { text: String::new(), plain: 0, opts, anchors, backrefs: None };
    walk(tree, root, &mut out);
    if !notes.is_empty() {
        out.cr();
        out.text.push_str("<section class=\"footnotes\" data-footnotes>\n<ol>\n");
        for (i, note) in notes.iter().enumerate() {
            footnote(tree, note, i + 1, &mut out);
        }
        out.text.push_str("</ol>\n</section>\n");
    }
    out.text
}

fn footnote(tree: &Tree, note: &Note, number: usize, out: &mut Out) {
    let id = esc(&normalize_uri(&note.label));
    out.text.push_str(&format!("<li id=\"fn-{id}\">\n"));
    let mut links = Vec::new();
    for k in 1..=note.refs.max(1) {
        links.push(if k == 1 {
            format!("<a href=\"#fnref-{id}\" class=\"footnote-backref\" data-footnote-backref data-footnote-backref-idx=\"{number}\" aria-label=\"Back to reference {number}\">\u{21a9}</a>")
        } else {
            format!("<a href=\"#fnref-{id}-{k}\" class=\"footnote-backref\" data-footnote-backref data-footnote-backref-idx=\"{number}-{k}\" aria-label=\"Back to reference {number}-{k}\">\u{21a9}<sup class=\"footnote-ref\">{k}</sup></a>")
        });
    }
    let links = links.join(" ");
    let kids: Vec<NodeId> = tree.children(note.def).collect();
    let last_is_paragraph = kids.last().is_some_and(|&k| matches!(tree.nodes[k].kind, Kind::Paragraph));
    if last_is_paragraph {
        out.backrefs = Some((*kids.last().unwrap_or(&NIL), links.clone()));
    }
    for &k in &kids {
        walk(tree, k, out);
    }
    if !last_is_paragraph {
        out.cr();
        out.text.push_str(&links);
        out.text.push('\n');
    }
    out.backrefs = None;
    out.text.push_str("</li>\n");
}

/// Writes `root` and what is inside it, without recursion: a document may be nested as deep as it likes.
fn walk(tree: &Tree, root: NodeId, out: &mut Out) {
    let (mut at, mut entering) = (root, true);
    loop {
        let mut descend = true;
        if entering {
            descend = enter(tree, at, out);
            if descend && tree.nodes[at].first_child != NIL {
                at = tree.nodes[at].first_child;
                continue;
            }
        }
        leave(tree, at, out);
        let _ = descend;
        if at == root {
            break;
        }
        if tree.nodes[at].next != NIL {
            at = tree.nodes[at].next;
            entering = true;
        } else {
            at = tree.nodes[at].parent;
            entering = false;
        }
    }
}

fn is_tight_paragraph(tree: &Tree, id: NodeId) -> bool {
    let parent = tree.nodes[id].parent;
    let grand = if parent == NIL { NIL } else { tree.nodes[parent].parent };
    grand != NIL && matches!(&tree.nodes[grand].kind, Kind::List(l) if l.tight)
}

fn align_attr(align: Align) -> Vec<(&'static str, String)> {
    match align {
        Align::None => Vec::new(),
        Align::Left => vec![("align", "left".into())],
        Align::Center => vec![("align", "center".into())],
        Align::Right => vec![("align", "right".into())],
    }
}

fn alert_name(kind: AlertKind) -> (&'static str, &'static str) {
    match kind {
        AlertKind::Note => ("note", "Note"),
        AlertKind::Tip => ("tip", "Tip"),
        AlertKind::Important => ("important", "Important"),
        AlertKind::Warning => ("warning", "Warning"),
        AlertKind::Caution => ("caution", "Caution"),
    }
}

/// Writes the opening of a node; false: what is inside it is not written here.
fn enter(tree: &Tree, id: NodeId, out: &mut Out) -> bool {
    match &tree.nodes[id].kind {
        Kind::Document => {}
        Kind::Text(t) => escape_html(&mut out.text, t),
        Kind::SoftBreak => out.text.push('\n'),
        Kind::LineBreak => {
            out.tag("br", &[], true);
            out.cr();
        }
        Kind::Code(c) => {
            out.tag("code", &[], false);
            escape_html(&mut out.text, c);
            out.tag("/code", &[], false);
        }
        Kind::HtmlInline(h) => out.raw(h),
        Kind::Emph => out.tag("em", &[], false),
        Kind::Strong => out.tag("strong", &[], false),
        Kind::Strike => out.tag("del", &[], false),
        Kind::Link { dest, title } => {
            let mut attrs = vec![("href", esc(dest))];
            if !title.is_empty() {
                attrs.push(("title", esc(title)));
            }
            out.tag("a", &attrs, false);
        }
        Kind::Image { dest, .. } => {
            if out.plain == 0 {
                out.text.push_str("<img src=\"");
                out.text.push_str(&esc(dest));
                out.text.push_str("\" alt=\"");
            }
            out.plain += 1;
        }
        Kind::Paragraph => {
            if !is_tight_paragraph(tree, id) {
                out.cr();
                out.tag("p", &[], false);
            }
            // (the box of a task list item stands at the start of its first paragraph)
            let parent = tree.nodes[id].parent;
            if parent != NIL && tree.nodes[parent].first_child == id {
                if let Kind::Item(data) = &tree.nodes[parent].kind {
                    if let Some(checked) = data.task {
                        out.text.push_str(if checked { "<input type=\"checkbox\" checked=\"\" disabled=\"\" /> " } else { "<input type=\"checkbox\" disabled=\"\" /> " });
                    }
                }
            }
        }
        Kind::Heading(level) => {
            out.cr();
            let attrs: Vec<(&str, String)> = out.anchors.get(&id).map(|a| ("id", esc(a))).into_iter().collect();
            out.tag(&format!("h{level}"), &attrs, false);
        }
        Kind::CodeBlock { info, literal } => {
            let word = info.split([' ', '\t', '\n']).find(|w| !w.is_empty());
            let attrs: Vec<(&str, String)> = word.map(|w| ("class", format!("language-{}", esc(w)))).into_iter().collect();
            out.cr();
            out.tag("pre", &[], false);
            out.tag("code", &attrs, false);
            escape_html(&mut out.text, literal);
            out.tag("/code", &[], false);
            out.tag("/pre", &[], false);
            out.cr();
        }
        Kind::HtmlBlock(h) => {
            out.cr();
            out.raw(h);
            out.cr();
        }
        Kind::ThematicBreak => {
            out.cr();
            out.tag("hr", &[], true);
            out.cr();
        }
        Kind::BlockQuote => {
            out.cr();
            out.tag("blockquote", &[], false);
            out.cr();
        }
        Kind::Alert(kind) => {
            let (class, title) = alert_name(*kind);
            out.cr();
            out.text.push_str(&format!("<div class=\"markdown-alert markdown-alert-{class}\">\n<p class=\"markdown-alert-title\">{title}</p>\n"));
        }
        Kind::List(data) => {
            let attrs: Vec<(&str, String)> = if data.ordered && data.start != 1 { vec![("start", data.start.to_string())] } else { Vec::new() };
            out.cr();
            out.tag(if data.ordered { "ol" } else { "ul" }, &attrs, false);
            out.cr();
        }
        Kind::Item(_) => out.tag("li", &[], false),
        Kind::Table(_) => {
            out.cr();
            out.tag("table", &[], false);
            out.cr();
        }
        Kind::TableRow { header } => {
            let first_body = !*header && tree.nodes[id].prev != NIL && matches!(tree.nodes[tree.nodes[id].prev].kind, Kind::TableRow { header: true });
            if *header {
                out.tag("thead", &[], false);
                out.cr();
            } else if first_body {
                out.tag("tbody", &[], false);
                out.cr();
            }
            out.tag("tr", &[], false);
            out.cr();
        }
        Kind::TableCell(align) => {
            let header = matches!(tree.nodes[tree.nodes[id].parent].kind, Kind::TableRow { header: true });
            out.tag(if header { "th" } else { "td" }, &align_attr(*align), false);
        }
        Kind::FootnoteDef { .. } => return false,
        Kind::FootnoteRef { label, number, occurrence } => {
            let l = esc(&normalize_uri(label));
            let suffix = if *occurrence > 1 { format!("-{occurrence}") } else { String::new() };
            out.text.push_str(&format!("<sup class=\"footnote-ref\"><a href=\"#fn-{l}\" id=\"fnref-{l}{suffix}\" data-footnote-ref>{number}</a></sup>"));
        }
    }
    true
}

fn leave(tree: &Tree, id: NodeId, out: &mut Out) {
    match &tree.nodes[id].kind {
        Kind::Emph => out.tag("/em", &[], false),
        Kind::Strong => out.tag("/strong", &[], false),
        Kind::Strike => out.tag("/del", &[], false),
        Kind::Link { .. } => out.tag("/a", &[], false),
        Kind::Image { title, .. } => {
            out.plain -= 1;
            if out.plain == 0 {
                if !title.is_empty() {
                    out.text.push_str("\" title=\"");
                    out.text.push_str(&esc(title));
                }
                out.text.push_str("\" />");
            }
        }
        Kind::Paragraph => {
            if let Some((node, links)) = out.backrefs.clone() {
                if node == id {
                    out.text.push(' ');
                    out.text.push_str(&links);
                    out.backrefs = None;
                }
            }
            if !is_tight_paragraph(tree, id) {
                out.tag("/p", &[], false);
                out.cr();
            }
        }
        Kind::Heading(level) => {
            out.tag(&format!("/h{level}"), &[], false);
            out.cr();
        }
        Kind::BlockQuote => {
            out.cr();
            out.tag("/blockquote", &[], false);
            out.cr();
        }
        Kind::Alert(_) => {
            out.cr();
            out.text.push_str("</div>\n");
        }
        Kind::List(data) => {
            out.cr();
            out.tag(if data.ordered { "/ol" } else { "/ul" }, &[], false);
            out.cr();
        }
        Kind::Item(_) => {
            out.tag("/li", &[], false);
            out.cr();
        }
        Kind::Table(_) => {
            let last = tree.nodes[id].last_child;
            if last != NIL && matches!(tree.nodes[last].kind, Kind::TableRow { header: false }) {
                out.tag("/tbody", &[], false);
                out.cr();
            }
            out.tag("/table", &[], false);
            out.cr();
        }
        Kind::TableRow { header } => {
            out.tag("/tr", &[], false);
            out.cr();
            if *header {
                out.tag("/thead", &[], false);
                out.cr();
            }
        }
        Kind::TableCell(_) => {
            let header = matches!(tree.nodes[tree.nodes[id].parent].kind, Kind::TableRow { header: true });
            out.tag(if header { "/th" } else { "/td" }, &[], false);
            out.cr();
        }
        _ => {}
    }
}
