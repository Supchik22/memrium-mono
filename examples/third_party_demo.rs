//! The Memrium icons of some third-party programs in all six looks over a wallpaper, one row per look:
//! `third_party_demo <out.png> [size] [wallpaper name]`. The icons are the user's saved documents (nothing is changed).
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};
use memrium_de::wallpapers;
use std::sync::Arc;

/// (document name, what it is)
const APPS: [(&str, &str); 11] = [
    ("memrium-blink", "Blink"),
    ("brave-browser", "Brave"),
    ("preferences-system", "Preferences"),
    ("discord", "Discord"),
    ("lmms", "LMMS"),
    ("kdenlive", "Kdenlive"),
    ("nix-snowflake", "NixOS Manual"),
    ("ai.storyteller.deckcraft", "DeckCraft"),
    ("ai.storyteller.cadcraft", "CadCraft"),
    ("kate", "Kate"),
    ("kwrite", "KWrite"),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(160);
    let wall_name = args.get(3).map(String::as_str).unwrap_or("Scarlet Tree");
    let docs = icondoc::saved_docs();
    let picked: Vec<_> = APPS
        .iter()
        .filter_map(|(name, label)| match docs.iter().find(|d| d.name == *name) {
            Some(d) => Some((label, d)),
            None => {
                eprintln!("no saved document for {name} ({label})");
                None
            }
        })
        .collect();
    let wall = wallpapers::load(&wallpapers::named(wall_name).unwrap_or_else(|| wallpapers::scan().remove(0)).1, 2400).expect("wallpaper");
    let gap = n / 8;
    let looks = Appearance::ALL;
    let (w, h) = ((n + gap) * picked.len() as u32 + gap, (n + gap) * looks.len() as u32 + gap);
    let mut out = image::DynamicImage::ImageRgba8(wall).resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8();
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    for (row, look) in looks.iter().enumerate() {
        for (col, (_, doc)) in picked.iter().enumerate() {
            let (x, y) = (gap + col as u32 * (n + gap), gap + row as u32 * (n + gap));
            // glass bends and frosts what is behind it: the wallpaper under this icon
            r.backdrop = Some(Arc::new(image::imageops::crop_imm(&out, x, y, n, n).to_image()));
            let img = r.render(doc, *look, n);
            image::imageops::overlay(&mut out, &img, x as i64, y as i64);
        }
    }
    out.save(&args[1]).unwrap();
    for (i, (label, doc)) in picked.iter().enumerate() {
        println!("{:2} {label} ({})", i + 1, doc.name);
    }
}
