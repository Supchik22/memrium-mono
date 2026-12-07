//! Gives every saved icon with a white plate the same plate: Stardew Valley's / Apple Health's (top #FDFDFD fading to
//! #E4E6E4, a bright rim (specular 1.0), a soft neutral shadow 0.4). `white_plates` only lists what would change;
//! `white_plates apply` saves the documents. Plates with a tint of their own (blue, cyan, yellow) are left alone.
use memrium_de::icondoc::{self, IconContext, Shape, ShadowKind};

fn lum(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn spread(c: [f32; 3]) -> f32 {
    c.iter().cloned().fold(0.0, f32::max) - c.iter().cloned().fold(1.0, f32::min)
}

fn main() {
    let apply = std::env::args().nth(1).as_deref() == Some("apply");
    let (top, bottom) = ([0.992, 0.992, 0.992], [0.894, 0.902, 0.894]);
    for mut doc in icondoc::saved_docs() {
        // folders and kinds of file are the object itself: they never get a plate
        if doc.context != IconContext::App {
            continue;
        }
        let b = doc.background.default;
        // a white plate: a shape, light, and (nearly) colourless at the top
        let white = b.shape != Shape::None && lum(b.top) >= 0.95 && spread(b.top) < 0.04 && lum(b.bottom) >= 0.8 && spread(b.bottom) < 0.08;
        if !white {
            continue;
        }
        let mut n = b;
        n.top = top;
        n.bottom = bottom;
        n.glass.enabled = true;
        n.glass.specular = 1.0;
        n.glass.shadow = ShadowKind::Neutral;
        n.glass.shadow_amount = 0.4;
        n.glass.bevel = 0.0;
        // the two plates the user holds up as the reference are never touched, and what is already as good as the same stays
        let close = |a: [f32; 3], c: [f32; 3]| (0..3).all(|i| (a[i] - c[i]).abs() < 0.01);
        let same = close(b.top, n.top) && close(b.bottom, n.bottom) && b.glass.enabled && (b.glass.specular - 1.0).abs() < 0.05 && (b.glass.shadow_amount - 0.4).abs() < 0.03 && b.glass.bevel == 0.0;
        if same || matches!(doc.name.as_str(), "memrium-packages" | "steam_icon_413150" | "arduino-ide" | "brave-browser") {
            continue;
        }
        println!("{}  {}  (shadow {:.2} -> 0.40, specular {:.2} -> 1.00, bottom {:.2},{:.2},{:.2})", if apply { "changed " } else { "would   " }, doc.name, b.glass.shadow_amount, b.glass.specular, b.bottom[0], b.bottom[1], b.bottom[2]);
        if apply {
            doc.background.default = n;
            icondoc::save(&icondoc::doc_path(&doc.name), &doc).expect("saving");
        }
    }
}
