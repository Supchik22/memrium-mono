//! Markdown, read the way CommonMark 0.31.2 says, into a tree of blocks and spans.
//!
//! Written from the specification and checked against all of its 652 examples (`tests/spec.rs`). The tree can be
//! walked to be drawn by a program of ours, or written as HTML as the examples show it.

mod block;
mod entities;
mod html;
mod inline;
mod scan;
mod tree;

pub use tree::{Kind, ListData, NodeId};
use tree::{Tree, NIL};

/// A read document.
#[derive(Debug, Clone)]
pub struct Document {
    tree: Tree,
}

/// Reads `text` as Markdown.
pub fn parse(text: &str) -> Document {
    let mut blocks = block::parse_blocks(text);
    let count = blocks.open.len();
    for id in 0..count {
        if matches!(blocks.tree.nodes[id].kind, Kind::Paragraph | Kind::Heading(_)) {
            let content = std::mem::take(&mut blocks.open[id].content);
            inline::parse_spans(&mut blocks.tree, id, &content, &blocks.refmap);
        }
    }
    Document { tree: blocks.tree }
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

    /// The HTML of the document.
    pub fn to_html(&self) -> String {
        html::to_html(&self.tree, self.root())
    }
}

/// Markdown to HTML in one step.
pub fn to_html(text: &str) -> String {
    parse(text).to_html()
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
        for text in ["", "\n", "\r\n\r\n", "\0", "[", "]", "![", "<", "&", "\\", "`", "* ", "1.", "> ", "    ", "\t", "- - -", "***", "[a]: ", "<!--", "```", "~~~ ~"] {
            let _ = to_html(text);
        }
    }

    #[test]
    fn big_and_nasty_inputs_stay_fast() {
        let started = std::time::Instant::now();
        for text in ["[a](b) ".repeat(20_000), "*a ".repeat(20_000), "_a_ ".repeat(20_000), "[".repeat(20_000), "`".repeat(20_000), "> ".repeat(300) + "x", "- ".repeat(300) + "x", "a\n".repeat(50_000)] {
            let _ = to_html(&text);
        }
        assert!(started.elapsed().as_secs() < 20, "took {:?}", started.elapsed());
    }
}
