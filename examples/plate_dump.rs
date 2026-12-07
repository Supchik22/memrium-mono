//! Lists the plate of every saved icon document (the Default look): colours, shadow, specular, glass. `plate_dump [min-luminance]`
//! lists only plates at least that light (0.85 finds the white ones).
use memrium_de::icondoc;

fn main() {
    let min: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0.0);
    let mut docs = icondoc::saved_docs();
    docs.sort_by(|a, b| a.name.cmp(&b.name));
    for d in docs {
        let b = d.background.default;
        let lum = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        if lum(b.top) < min {
            continue;
        }
        println!(
            "{:44} {:?} {:?} top {:.2},{:.2},{:.2} bottom {:.2},{:.2},{:.2} glass {} shadow {:?} {:.2} spec {:.2} bevel {:.2} inner {:.2} margin {:.2}",
            d.name, d.context, b.shape, b.top[0], b.top[1], b.top[2], b.bottom[0], b.bottom[1], b.bottom[2], b.glass.enabled, b.glass.shadow, b.glass.shadow_amount, b.glass.specular, b.glass.bevel, b.glass.inner_shadow, d.margin
        );
    }
}
