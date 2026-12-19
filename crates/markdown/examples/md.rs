//! cargo run -p memrium-markdown --example md -- file.md : the HTML of a file (or of what is piped in)
use std::io::Read;
fn main() {
    let mut text = String::new();
    match std::env::args().nth(1) {
        Some(path) => text = std::fs::read_to_string(path).expect("read the file"),
        None => {
            std::io::stdin().read_to_string(&mut text).expect("read stdin");
        }
    }
    print!("{}", memrium_markdown::to_html_with(&text, &memrium_markdown::Options::github()));
}
