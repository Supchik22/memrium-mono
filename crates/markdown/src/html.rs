//! The document written as HTML, the way the specification's examples show it.

use crate::scan::escape_html;
use crate::tree::{Kind, NodeId, Tree, NIL};

struct Out {
    text: String,
    /// inside an image's description: only the text is written, no tags
    plain: usize,
}

impl Out {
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
}

fn esc(s: &str) -> String {
    let mut out = String::new();
    escape_html(&mut out, s);
    out
}

pub fn to_html(tree: &Tree, root: NodeId) -> String {
    let mut out = Out { text: String::new(), plain: 0 };
    // (walked without recursion: a document may be nested as deep as it likes)
    let (mut at, mut entering) = (root, true);
    loop {
        if entering {
            enter(tree, at, &mut out);
            if tree.nodes[at].first_child != NIL {
                at = tree.nodes[at].first_child;
                continue;
            }
        }
        leave(tree, at, &mut out);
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
    out.text
}

fn is_tight_paragraph(tree: &Tree, id: NodeId) -> bool {
    let parent = tree.nodes[id].parent;
    let grand = if parent == NIL { NIL } else { tree.nodes[parent].parent };
    grand != NIL && matches!(&tree.nodes[grand].kind, Kind::List(l) if l.tight)
}

fn enter(tree: &Tree, id: NodeId, out: &mut Out) {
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
        Kind::HtmlInline(h) => out.text.push_str(h),
        Kind::Emph => out.tag("em", &[], false),
        Kind::Strong => out.tag("strong", &[], false),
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
        }
        Kind::Heading(level) => {
            out.cr();
            out.tag(&format!("h{level}"), &[], false);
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
            out.text.push_str(h);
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
        Kind::List(data) => {
            let attrs: Vec<(&str, String)> = if data.ordered && data.start != 1 { vec![("start", data.start.to_string())] } else { Vec::new() };
            out.cr();
            out.tag(if data.ordered { "ol" } else { "ul" }, &attrs, false);
            out.cr();
        }
        Kind::Item(_) => out.tag("li", &[], false),
    }
}

fn leave(tree: &Tree, id: NodeId, out: &mut Out) {
    match &tree.nodes[id].kind {
        Kind::Emph => out.tag("/em", &[], false),
        Kind::Strong => out.tag("/strong", &[], false),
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
        Kind::List(data) => {
            out.cr();
            out.tag(if data.ordered { "/ol" } else { "/ul" }, &[], false);
            out.cr();
        }
        Kind::Item(_) => {
            out.tag("/li", &[], false);
            out.cr();
        }
        _ => {}
    }
}
