//! Makes the default look of a saved icon the system's "tinted by icon" look: `doc_base <saved name>`.
use memrium_de::icondoc::{self, Appearance, Base};

fn main() {
    let name = std::env::args().nth(1).expect("the saved name");
    let path = icondoc::doc_path(&name);
    let mut doc = icondoc::load(&path).expect("a saved document of that name");
    let i = Appearance::ALL.iter().position(|a| *a == Appearance::Default).unwrap();
    doc.bases[i] = Base::TintedByIcon;
    icondoc::save(&path, &doc).unwrap();
    println!("{name}: the default look is now tinted by icon");
}
