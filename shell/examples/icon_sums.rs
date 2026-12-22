//! A sum of every picture of every document of the library, to see whether a change of the engine changed a picture:
//! `icon_sums <out.txt>` before and after, then `diff`. Every look, at 128 pixels (`SIDE=` another size).
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};
use std::fmt::Write;

fn main() {
    let out = std::env::args().nth(1).expect("icon_sums <out.txt>");
    let side = std::env::var("SIDE").ok().and_then(|s| s.parse().ok()).unwrap_or(128);
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let mut text = String::new();
    for doc in icondoc::saved_docs() {
        for look in Appearance::ALL {
            let sum = r.render(&doc, look, side).as_raw().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3));
            writeln!(text, "{} | {} | {sum:016x}", doc.name, look.label()).unwrap();
        }
    }
    std::fs::write(&out, text).unwrap();
}
