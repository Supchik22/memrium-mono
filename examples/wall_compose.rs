//! A wallpaper (a layered `.parallax` pack too) as one picture: `wall_compose <path> <out.png> [max width]`.
//! For programs that take only a plain image (`memrium_compositor --wallpaper`).
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let width = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2560);
    let img = memrium_de::wallpapers::load(std::path::Path::new(&args[1]), width).expect("cannot read the wallpaper");
    img.save(&args[2]).unwrap();
    println!("{}x{}", img.width(), img.height());
}
