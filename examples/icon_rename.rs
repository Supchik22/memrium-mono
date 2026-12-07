//! Copies a saved icon document under a new icon name: `icon_rename <old> <new>`. The old document stays (the program
//! that still asks for the old name keeps its icon); the new one is what a theme build will take from now on.

use memrium_de::icondoc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [old, new] = &args[..] else { return eprintln!("usage: icon_rename <old> <new>") };
    let mut doc = icondoc::load(&icondoc::doc_path(old)).expect("the old document");
    doc.name = new.clone();
    let to = icondoc::doc_path(new);
    if to.exists() {
        return eprintln!("{} already exists, not overwritten", to.display());
    }
    icondoc::save(&to, &doc).expect("saving");
    println!("{} -> {}", old, to.display());
}
