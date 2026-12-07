//! Which file Files would take for a folder or file icon (the theme as the desktop's settings say): `mime_find <icon name>...`.
fn main() {
    let index = memrium_de::apps::IconIndex::build_mime();
    for name in std::env::args().skip(1) {
        println!("{name}: {:?}", index.find(&name, 128));
    }
}
