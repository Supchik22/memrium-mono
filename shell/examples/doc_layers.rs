//! Prints the SVG of every layer of a saved icon document: `doc_layers <icon name>`.
use memrium_de::icondoc::{self, Kind, Node};

fn show(n: &Node) {
    match &n.kind {
        Kind::Layer(l) => println!("--- {}\n{}", n.name, l.svg),
        Kind::Group(_) => {
            println!("--- group {}", n.name);
            for c in n.children() { show(c); }
        }
    }
}

fn main() {
    let name = std::env::args().nth(1).unwrap();
    let doc = icondoc::saved_docs().into_iter().find(|d| d.name == name).expect("no such document");
    for n in &doc.nodes { show(n); }
}
