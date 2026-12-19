//! Markdown, read the way CommonMark 0.31.2 says, into a tree of blocks and spans; and, when asked for, the extensions
//! GitHub adds to it: tables, task lists, strikethrough, autolinks of plain text, the filter of dangerous tags,
//! footnotes and alerts (`> [!NOTE]`).
//!
//! Written from the specifications and checked against all of the 652 examples of CommonMark (`tests/spec.rs`) and
//! those of GitHub's extensions (`tests/gfm.rs`). The tree can be walked to be drawn by a program of ours, or written
//! as HTML as the examples show it.

mod autolink;
mod block;
mod entities;
mod html;
mod inline;
mod scan;
mod table;
mod tree;

use std::collections::HashMap;
pub use tree::{AlertKind, Align, Kind, ListData, NodeId};
use tree::{Tree, NIL};

/// Which extensions are read. [`Options::default`] is plain CommonMark.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// `| a | b |` tables
    pub tables: bool,
    /// `- [x] done`
    pub tasklist: bool,
    /// `~struck~` and `~~struck~~`
    pub strikethrough: bool,
    /// `www.example.com`, `https://…` and `name@host.tld` in plain text become links
    pub autolink: bool,
    /// the HTML writer makes `<script>`, `<iframe>` and some other tags harmless text
    pub tagfilter: bool,
    /// `[^note]` and `[^note]: text`
    pub footnotes: bool,
    /// `> [!NOTE]` boxes
    pub alerts: bool,
    /// the HTML writer gives headings the `id` GitHub gives them (`## Install it` is `install-it`)
    pub heading_ids: bool,
}

impl Options {
    /// Everything GitHub does.
    pub fn github() -> Options {
        Options { tables: true, tasklist: true, strikethrough: true, autolink: true, tagfilter: true, footnotes: true, alerts: true, heading_ids: true }
    }
}

/// A footnote that is used, in the order of its number (the first used is 1).
#[derive(Clone, Debug)]
pub struct Note {
    pub label: String,
    /// the node of its definition (a [`Kind::FootnoteDef`]), whose children are its text
    pub def: NodeId,
    /// how many times it is used
    pub refs: usize,
}

/// A read document.
#[derive(Debug, Clone)]
pub struct Document {
    tree: Tree,
    options: Options,
    notes: Vec<Note>,
}

/// Reads `text` as plain CommonMark.
pub fn parse(text: &str) -> Document {
    parse_with(text, &Options::default())
}

/// Reads `text` with the extensions that `options` asks for.
pub fn parse_with(text: &str, options: &Options) -> Document {
    let mut blocks = block::parse_blocks(text, options);
    let count = blocks.open.len();
    if options.alerts {
        make_alerts(&mut blocks, count);
    }
    let mut notes = inline::Notes::default();
    for id in 0..count {
        if let Kind::FootnoteDef { label } = &blocks.tree.nodes[id].kind {
            notes.defs.entry(scan::normalize_reference(label)).or_insert((label.clone(), id));
        }
    }
    for id in 0..count {
        match blocks.tree.nodes[id].kind.clone() {
            Kind::Paragraph | Kind::Heading(_) => {
                let mut content = std::mem::take(&mut blocks.open[id].content);
                if options.tasklist && matches!(blocks.tree.nodes[id].kind, Kind::Paragraph) {
                    let item = blocks.tree.nodes[id].parent;
                    if item != NIL && blocks.tree.nodes[item].first_child == id {
                        if let Some((checked, rest)) = task_marker(&content) {
                            if let Kind::Item(data) = &mut blocks.tree.nodes[item].kind {
                                data.task = Some(checked);
                                content = rest;
                            }
                        }
                    }
                }
                inline::parse_spans(&mut blocks.tree, id, &content, &blocks.refmap, options, &mut notes);
            }
            Kind::TableRow { header } => {
                let table = blocks.tree.nodes[id].parent;
                let Kind::Table(aligns) = blocks.tree.nodes[table].kind.clone() else { continue };
                let cells = table::split_row(&blocks.open[id].content);
                let _ = header;
                for (i, align) in aligns.iter().enumerate() {
                    let cell = blocks.tree.new_node(Kind::TableCell(*align));
                    blocks.tree.append_child(id, cell);
                    inline::parse_spans(&mut blocks.tree, cell, cells.get(i).map_or("", String::as_str), &blocks.refmap, options, &mut notes);
                }
            }
            _ => {}
        }
    }
    let list = notes.order.iter().map(|&def| {
        let label = match &blocks.tree.nodes[def].kind {
            Kind::FootnoteDef { label } => label.clone(),
            _ => String::new(),
        };
        Note { label, def, refs: notes.uses.get(&def).copied().unwrap_or(0) }
    });
    Document { notes: list.collect(), tree: blocks.tree, options: options.clone() }
}

/// `[ ] ` or `[x] ` at the start of a list item's text: whether it is ticked, and the text after it.
fn task_marker(content: &str) -> Option<(bool, String)> {
    let b = content.as_bytes();
    if b.len() >= 4 && b[0] == b'[' && b[2] == b']' && matches!(b[1], b' ' | b'x' | b'X') && matches!(b[3], b' ' | b'\t' | b'\n') {
        return Some((b[1] != b' ', content[4..].to_string()));
    }
    None
}

/// A quote whose first line is `[!NOTE]` (or TIP, IMPORTANT, WARNING, CAUTION) becomes an alert.
fn make_alerts(blocks: &mut block::Blocks, count: usize) {
    for id in 0..count {
        if !matches!(blocks.tree.nodes[id].kind, Kind::BlockQuote) {
            continue;
        }
        let first = blocks.tree.nodes[id].first_child;
        if first == NIL || !matches!(blocks.tree.nodes[first].kind, Kind::Paragraph) {
            continue;
        }
        let content = blocks.open[first].content.clone();
        let (line, rest) = content.split_once('\n').unwrap_or((&content, ""));
        let kind = match line.trim().to_ascii_uppercase().as_str() {
            "[!NOTE]" => AlertKind::Note,
            "[!TIP]" => AlertKind::Tip,
            "[!IMPORTANT]" => AlertKind::Important,
            "[!WARNING]" => AlertKind::Warning,
            "[!CAUTION]" => AlertKind::Caution,
            _ => continue,
        };
        if rest.trim().is_empty() {
            blocks.tree.unlink(first);
        } else {
            blocks.open[first].content = rest.to_string();
        }
        blocks.tree.nodes[id].kind = Kind::Alert(kind);
    }
}

impl Document {
    /// The document itself, the top of the tree.
    pub fn root(&self) -> NodeId {
        0
    }

    pub fn kind(&self, node: NodeId) -> &Kind {
        &self.tree.nodes[node].kind
    }

    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        Some(self.tree.nodes[node].parent).filter(|&p| p != NIL)
    }

    pub fn children(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.tree.children(node)
    }

    /// The footnotes that are used, in the order of their numbers. Their text is the children of `Note::def`; the
    /// definitions are in the tree too, but a program that draws the tree leaves them out and draws these at the end.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The text a node and what is in it make: no marks, no tags.
    pub fn plain_text(&self, node: NodeId) -> String {
        let mut out = String::new();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            match &self.tree.nodes[n].kind {
                Kind::Text(t) | Kind::Code(t) => out.push_str(t),
                Kind::SoftBreak | Kind::LineBreak => out.push(' '),
                _ => {}
            }
            let kids: Vec<NodeId> = self.tree.children(n).collect();
            stack.extend(kids.into_iter().rev());
        }
        out
    }

    /// The names GitHub gives the headings to be linked to (`#install-it`): lower case, no punctuation, dashes for
    /// spaces, and `-1`, `-2` after a name that is used again.
    pub fn heading_anchors(&self) -> HashMap<NodeId, String> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut out = HashMap::new();
        let mut stack = vec![self.root()];
        while let Some(n) = stack.pop() {
            if matches!(self.tree.nodes[n].kind, Kind::Heading(_)) {
                let slug: String = self.plain_text(n).to_lowercase().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).map(|c| if c == ' ' { '-' } else { c }).collect();
                let times = seen.entry(slug.clone()).or_insert(0);
                out.insert(n, if *times == 0 { slug } else { format!("{slug}-{times}") });
                *times += 1;
                continue;
            }
            let kids: Vec<NodeId> = self.tree.children(n).filter(|&c| self.tree.nodes[c].kind.is_block()).collect();
            stack.extend(kids.into_iter().rev());
        }
        out
    }

    /// The HTML of the document.
    pub fn to_html(&self) -> String {
        let anchors = if self.options.heading_ids { self.heading_anchors() } else { HashMap::new() };
        html::to_html(&self.tree, self.root(), &self.options, &self.notes, &anchors)
    }
}

/// Markdown to HTML in one step (plain CommonMark).
pub fn to_html(text: &str) -> String {
    parse(text).to_html()
}

/// Markdown to HTML in one step, with the extensions `options` asks for.
pub fn to_html_with(text: &str, options: &Options) -> String {
    parse_with(text, options).to_html()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(doc: &Document, node: NodeId) -> Vec<String> {
        doc.children(node).map(|c| format!("{:?}", doc.kind(c)).split(['(', ' ', '{']).next().unwrap_or("").to_string()).collect()
    }

    #[test]
    fn the_tree_can_be_walked() {
        let doc = parse("# Title\n\nSome *text* and `code`.\n\n- one\n- two\n");
        assert_eq!(kinds(&doc, doc.root()), ["Heading", "Paragraph", "List"]);
        let para = doc.children(doc.root()).nth(1).unwrap();
        assert_eq!(kinds(&doc, para), ["Text", "Emph", "Text", "Code", "Text"]);
        assert_eq!(doc.parent(para), Some(doc.root()));
        assert_eq!(doc.parent(doc.root()), None);
        let list = doc.children(doc.root()).nth(2).unwrap();
        assert!(matches!(doc.kind(list), Kind::List(l) if l.tight && !l.ordered));
        assert_eq!(doc.children(list).count(), 2);
    }

    #[test]
    fn a_link_keeps_its_address_and_title_and_a_definition_is_no_block() {
        let doc = parse("[x][r]\n\n[r]: <http://a b> 'T'\n");
        assert_eq!(doc.children(doc.root()).count(), 1);
        let para = doc.children(doc.root()).next().unwrap();
        let link = doc.children(para).next().unwrap();
        assert_eq!(doc.kind(link), &Kind::Link { dest: "http://a%20b".into(), title: "T".into() });
    }

    #[test]
    fn nothing_breaks_on_odd_input() {
        for options in [Options::default(), Options::github()] {
            for text in ["", "\n", "\r\n\r\n", "\0", "[", "]", "![", "<", "&", "\\", "`", "* ", "1.", "> ", "    ", "\t", "- - -", "***", "[a]: ", "<!--", "```", "~~~ ~", "|", "| a |\n|-|", "[^", "[^a]:", "[^a]: x\n[^a]", "~", "~~a~", "www.", "a@", "@.", "> [!NOTE]", "- [ ]", "- [x]"] {
                let _ = to_html_with(text, &options);
            }
        }
    }

    #[test]
    fn big_and_nasty_inputs_stay_fast() {
        let started = std::time::Instant::now();
        let github = Options::github();
        for text in ["[a](b) ".repeat(20_000), "*a ".repeat(20_000), "_a_ ".repeat(20_000), "[".repeat(20_000), "`".repeat(20_000), "> ".repeat(300) + "x", "- ".repeat(300) + "x", "a\n".repeat(50_000), "~a ".repeat(20_000), "www.a.b ".repeat(20_000), "a@b.c ".repeat(20_000), "| a |\n|-|\n".to_string() + &"| x |\n".repeat(20_000), "> ".repeat(100_000), "- ".repeat(50_000), "[^a]: x\n".repeat(5_000)] {
            let _ = to_html_with(&text, &github);
        }
        assert!(started.elapsed().as_secs() < 30, "took {:?}", started.elapsed());
    }

    #[test]
    fn github_extras() {
        let html = to_html_with("# Install it\n\n## Install it\n\n> [!WARNING]\n> Careful.\n\n- [x] done\n- [ ] todo\n", &Options::github());
        assert!(html.contains("<h1 id=\"install-it\">") && html.contains("<h2 id=\"install-it-1\">"), "{html}");
        assert!(html.contains("<div class=\"markdown-alert markdown-alert-warning\">") && html.contains("Careful."), "{html}");
        assert!(html.contains("<input type=\"checkbox\" checked=\"\" disabled=\"\" /> done"), "{html}");
        // plain CommonMark does none of it
        let plain = to_html("- [x] done\n\n| a |\n|-|\n");
        assert!(plain.contains("[x] done") && !plain.contains("<table"), "{plain}");
    }
}
