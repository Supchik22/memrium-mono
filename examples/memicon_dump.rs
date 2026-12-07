//! Prints a document's background and its layers' drawings: `memicon_dump <file.memicon>`.
use memrium_de::icondoc::{self, Kind, Node};

fn walk(nodes: &[Node], depth: usize) {
    for n in nodes {
        match &n.kind {
            Kind::Layer(l) => println!("{}LAYER {:?} props={:?}\n{}", "  ".repeat(depth), n.name, l.props.default, l.svg),
            Kind::Group(g) => {
                println!("{}GROUP {:?}", "  ".repeat(depth), n.name);
                walk(&g.children, depth + 1);
            }
            #[allow(unreachable_patterns)]
            _ => println!("{}OTHER {:?}", "  ".repeat(depth), n.name),
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("memicon_dump <file.memicon>");
    let d = icondoc::load(std::path::Path::new(&path)).unwrap();
    println!("BACKGROUND {:?}\nmargin {}", d.background.default, d.margin);
    walk(&d.nodes, 0);
}
