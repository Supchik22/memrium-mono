//! The folders of our theme with the real files of some folders laid in them, as Files draws them:
//! `folder_fan <out.png> <empty-folder.png> <folder>...` (the empty folder picture comes from `EXPORT=<dir> kind_icons`).
//! A row of the pictures of the folders on a light window, and the same on a dark one when `DARK=1`.
use memrium_de::thumbs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let base = image::open(&args[2]).unwrap().to_rgba8();
    let index = memrium_de::apps::IconIndex::build_mime();
    let dirs = &args[3..];
    let (n, gap) = (base.width(), 24u32);
    let bg = if std::env::var("DARK").is_ok() { [30u8, 30, 34] } else { [246, 246, 248] };
    let mut out = image::RgbaImage::from_pixel(dirs.len() as u32 * (n + gap) + gap, n + 2 * gap, image::Rgba([bg[0], bg[1], bg[2], 255]));
    for (i, d) in dirs.iter().enumerate() {
        let path = std::path::Path::new(d);
        let t = std::time::Instant::now();
        let img = thumbs::folder_contents(&base, path, &|p| thumbs::file_sheet(&index, p));
        println!("{d}: {:?} {}", t.elapsed(), if img.is_some() { "files" } else { "nothing to show" });
        let img = img.unwrap_or_else(|| base.clone());
        image::imageops::overlay(&mut out, &img, (gap + i as u32 * (n + gap)) as i64, gap as i64);
    }
    out.save(&args[1]).unwrap();
}
