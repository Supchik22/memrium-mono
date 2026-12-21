//! A 4K collage of the best Memrium icons: the apps' own icons and the reference favourites, on a wallpaper, each drawn
//! at full size in the glass look. `icon_collage_4k <out.png> [default|dark|clear|tinted] [wallpaper name]`.
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};
use memrium_de::wallpapers;
use std::sync::Arc;

/// In the order they are laid out (rows of eight): the apps first, then the favourites.
const NAMES: &[&str] = &[
    "memrium-files", "memrium-maps", "memrium-web", "memrium-myelin", "memrium-endorphin", "memrium-blink", "memrium-term", "memrium-paint",
    "memrium-calc", "memrium-packages", "memrium-icons", "memrium-legramium", "memrium-diple", "memrium-monitor", "memrium-secrets", "memrium-pictures",
    "memrium-archive", "memrium-convert", "steam", "firefox", "memrium-chess", "memrium-snake", "memrium-lightsout", "memrium-tictactoe",
    "discord", "viber", "gvim", "kwalletmanager", "org.prismlauncher.PrismLauncher", "elisa", "accessories-clock", "GMail-mail.google.com",
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let look = match args.get(2).map(String::as_str) {
        Some("dark") => Appearance::Dark,
        Some("clear") => Appearance::ClearLight,
        Some("tinted") => Appearance::TintedLight,
        _ => Appearance::Default,
    };
    let docs = icondoc::saved_docs();
    let walls = wallpapers::scan();
    let pick = args.get(3).and_then(|n| wallpapers::named(n)).or_else(|| wallpapers::named("Scarlet Tree")).unwrap_or_else(|| walls[0].clone());
    eprintln!("wallpaper: {}", pick.0);
    let (w, h) = (3840u32, 2160u32);
    let wall = wallpapers::load(&pick.1, 4200).expect("wallpaper");
    let mut out = image::DynamicImage::ImageRgba8(wall).resize_to_fill(w, h, image::imageops::FilterType::Lanczos3).to_rgba8();
    let (cols, rows, n, gap) = (8u32, 4u32, 360u32, 110u32);
    let (mx, my) = ((w - cols * n - (cols - 1) * gap) / 2, (h - rows * n - (rows - 1) * gap) / 2);
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    for (i, name) in NAMES.iter().enumerate() {
        let Some(doc) = docs.iter().find(|d| d.name == *name) else {
            eprintln!("no icon {name}");
            continue;
        };
        let (x, y) = (mx + (i as u32 % cols) * (n + gap), my + (i as u32 / cols) * (n + gap));
        r.backdrop = Some(Arc::new(image::imageops::crop_imm(&out, x, y, n, n).to_image()));
        let img = r.render(doc, look, n);
        image::imageops::overlay(&mut out, &img, x as i64, y as i64);
        eprintln!("{:2} {name}", i + 1);
    }
    out.save(&args[1]).unwrap();
}
