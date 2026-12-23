//! Text files drawn as minimaps on their type icons (as Files shows them), side by side on light and dark:
//! `code_thumbs <out.png> <file>...`
use memrium_de::fsops::{self, Kind};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let index = memrium_de::apps::IconIndex::build_mime();
    let files = &args[2..];
    let n = 128u32;
    let gap = 24u32;
    let mut out = image::RgbaImage::new(files.len() as u32 * (n + gap) + gap, 2 * (n + 2 * gap));
    for (half, bg) in [[246u8, 246, 248], [30, 30, 34]].into_iter().enumerate() {
        for y in 0..n + 2 * gap {
            for x in 0..out.width() {
                out.put_pixel(x, y + half as u32 * (n + 2 * gap), image::Rgba([bg[0], bg[1], bg[2], 255]));
            }
        }
    }
    for (i, f) in files.iter().enumerate() {
        let path = std::path::Path::new(f);
        let entry = fsops::Entry {
            name: path.file_name().unwrap().to_string_lossy().to_string(),
            path: path.to_path_buf(),
            is_dir: false,
            size: 0,
            modified: 0,
            hidden: false,
            kind: fsops::kind_of(&path.file_name().unwrap().to_string_lossy(), false),
            app: None,
        };
        let base = fsops::icon_names(&entry).into_iter().find_map(|nm| index.load(nm, n)).expect("an icon");
        // (as Files: only text and code get the minimap)
        let written = matches!(entry.kind, Kind::Text | Kind::Code);
        let img = written.then(|| memrium_de::thumbs::code_preview(&base, path, entry.kind == Kind::Text)).flatten();
        let img = if entry.kind == Kind::Audio { memrium_de::thumbs::audio_preview(Some(&base), path) } else { img }.unwrap_or(base);
        for half in 0..2 {
            image::imageops::overlay(&mut out, &img, (gap + i as u32 * (n + gap)) as i64, (gap + half * (n + 2 * gap)) as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
