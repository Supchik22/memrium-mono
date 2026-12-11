//! The values a style file works out to, as the shell adds them to `appearance.toml` (for trying the Qt style).
//!   cargo run -p chebrium --example style_export -- 0.95,0.45,0.15 [style.css]

use chebrium::stylesheet::Sheet;

fn main() {
    let mut args = std::env::args().skip(1);
    let n: Vec<f32> = args.next().unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
    let accent = if n.len() == 3 { [n[0], n[1], n[2]] } else { [0.23, 0.55, 1.0] };
    let text = match args.next() {
        Some(path) => {
            let (sheet, warnings) = Sheet::parse(&std::fs::read_to_string(path).expect("the style file"));
            warnings.iter().for_each(|w| eprintln!("not understood: {w}"));
            sheet.export(accent)
        }
        None => Sheet::memrium().export(accent),
    };
    print!("{text}");
}
