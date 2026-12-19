//! The document as an arena of nodes: each knows its parent, its first and last child and its neighbours.

pub const NIL: usize = usize::MAX;

/// The number of a node in its [`Tree`].
pub type NodeId = usize;

/// How a table column is aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

/// The kinds of the boxes GitHub makes of a quote that begins with `[!NOTE]` and the like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// What a list item or list is made of: kept on both, as the items of one list must agree with it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ListData {
    pub ordered: bool,
    /// `-`, `+` or `*` of a bullet list
    pub bullet: char,
    /// the number the list begins with
    pub start: u32,
    /// `.` or `)` of an ordered list
    pub delimiter: char,
    /// no blank line between its items or the blocks of an item
    pub tight: bool,
    /// a task list item: whether its box is ticked
    pub task: Option<bool>,
    pub(crate) padding: usize,
    pub(crate) marker_offset: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Document,
    BlockQuote,
    List(ListData),
    Item(ListData),
    CodeBlock { info: String, literal: String },
    HtmlBlock(String),
    Paragraph,
    Heading(u8),
    ThematicBreak,
    Text(String),
    SoftBreak,
    LineBreak,
    Code(String),
    HtmlInline(String),
    Emph,
    Strong,
    Link { dest: String, title: String },
    Image { dest: String, title: String },
    /// `~struck~` (extension)
    Strike,
    /// a table (extension): the alignment of each column; its children are rows, the first the header
    Table(Vec<Align>),
    TableRow { header: bool },
    TableCell(Align),
    /// `[^label]: …` (extension): the blocks of the note; they are written at the end of the document
    FootnoteDef { label: String },
    /// `[^label]` where there is a note: its number, and which use of the note this is (1 for the first)
    FootnoteRef { label: String, number: usize, occurrence: usize },
    /// a quote that begins with `[!NOTE]` and the like
    Alert(AlertKind),
}

impl Kind {
    pub fn is_block(&self) -> bool {
        matches!(self, Kind::Document | Kind::BlockQuote | Kind::List(_) | Kind::Item(_) | Kind::CodeBlock { .. } | Kind::HtmlBlock(_) | Kind::Paragraph | Kind::Heading(_) | Kind::ThematicBreak | Kind::Table(_) | Kind::TableRow { .. } | Kind::TableCell(_) | Kind::FootnoteDef { .. } | Kind::Alert(_))
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    pub parent: NodeId,
    pub first_child: NodeId,
    pub last_child: NodeId,
    pub prev: NodeId,
    pub next: NodeId,
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

impl Tree {
    pub fn new_node(&mut self, kind: Kind) -> NodeId {
        self.nodes.push(Node { kind, parent: NIL, first_child: NIL, last_child: NIL, prev: NIL, next: NIL });
        self.nodes.len() - 1
    }

    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        self.unlink(child);
        let last = self.nodes[parent].last_child;
        self.nodes[child].parent = parent;
        self.nodes[child].prev = last;
        if last == NIL {
            self.nodes[parent].first_child = child;
        } else {
            self.nodes[last].next = child;
        }
        self.nodes[parent].last_child = child;
    }

    pub fn insert_after(&mut self, node: NodeId, new: NodeId) {
        self.unlink(new);
        let next = self.nodes[node].next;
        let parent = self.nodes[node].parent;
        self.nodes[new].parent = parent;
        self.nodes[new].prev = node;
        self.nodes[new].next = next;
        self.nodes[node].next = new;
        if next == NIL {
            if parent != NIL {
                self.nodes[parent].last_child = new;
            }
        } else {
            self.nodes[next].prev = new;
        }
    }

    pub fn unlink(&mut self, node: NodeId) {
        let (parent, prev, next) = (self.nodes[node].parent, self.nodes[node].prev, self.nodes[node].next);
        if prev != NIL {
            self.nodes[prev].next = next;
        } else if parent != NIL {
            self.nodes[parent].first_child = next;
        }
        if next != NIL {
            self.nodes[next].prev = prev;
        } else if parent != NIL {
            self.nodes[parent].last_child = prev;
        }
        let n = &mut self.nodes[node];
        n.parent = NIL;
        n.prev = NIL;
        n.next = NIL;
    }

    pub fn children(&self, node: NodeId) -> Children<'_> {
        Children { tree: self, at: self.nodes[node].first_child }
    }
}

pub struct Children<'a> {
    tree: &'a Tree,
    at: NodeId,
}

impl Iterator for Children<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        if self.at == NIL {
            return None;
        }
        let now = self.at;
        self.at = self.tree.nodes[now].next;
        Some(now)
    }
}
