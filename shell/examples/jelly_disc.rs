//! The plate of Endorphin's icon as a round disc with nothing on it: what the play button is drawn with.
//!   cargo run --release --example jelly_disc -- OUT.png [SIZE]
use memrium_de::icondoc::{self, Appearance, Shape};
use memrium_de::iconrender::{load_tune, GlassTune, Renderer};

fn main() {
    let out = std::env::args().nth(1).expect("OUT.png");
    let n: u32 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(256);
    let mut doc = icondoc::load(&icondoc::doc_path("memrium-endorphin")).expect("the Endorphin icon document");
    eprintln!("background {:?}\nmargin {}", doc.background.default, doc.margin);
    doc.nodes.clear();
    doc.background.default.shape = Shape::Circle;
    let mut r = Renderer::new();
    r.tune = GlassTune { plate: Shape::Circle, ..load_tune() };
    let img = r.render_cpu(&doc, Appearance::Default, n);
    img.save(&out).unwrap();
}
