//! Draws one saved icon in one look at any size: `render_icon <icon name> <default|dark|clear|tinted> <size> <out.png>`.
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = icondoc::load(&icondoc::doc_path(&a[1])).expect("a saved document of that name");
    let look = match a[2].as_str() {
        "dark" => Appearance::Dark,
        "clear" => Appearance::ClearLight,
        "tinted" => Appearance::TintedLight,
        _ => Appearance::Default,
    };
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    r.render(&doc, look, a[3].parse().unwrap()).save(&a[4]).unwrap();
}
