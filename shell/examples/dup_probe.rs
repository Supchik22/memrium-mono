//! Counts the saved documents that are copies of each other (the same but for the name).
use memrium_de::icondoc;
use std::collections::HashMap;

fn main() {
    let docs = icondoc::saved_docs();
    let mut groups: HashMap<Vec<u8>, Vec<String>> = HashMap::new();
    for d in &docs {
        let mut c = d.clone();
        c.name = String::new();
        groups.entry(icondoc::encode(&c)).or_default().push(d.name.clone());
    }
    let dup: usize = groups.values().map(|g| g.len() - 1).sum();
    println!("{} documents, {} different, {dup} are copies", docs.len(), groups.len());
    for g in groups.values().filter(|g| g.len() > 1).take(12) {
        println!("  {}", g.join(", "));
    }
}
