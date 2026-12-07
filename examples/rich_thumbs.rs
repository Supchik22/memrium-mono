//! Thumbnails of PDFs, songs, text and folders as Files draws them, side by side, with the time each took (run twice:
//! the second time they come from the disk cache): `rich_thumbs <out.png> <file or folder>...`
use memrium_de::fsops::{self, Kind};
use memrium_de::thumbs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let index = memrium_de::apps::IconIndex::build_mime();
    let files = &args[2..];
    let (n, gap) = (128u32, 24u32);
    let mut out = image::RgbaImage::from_pixel(files.len() as u32 * (n + gap) + gap, n + 2 * gap, image::Rgba([246, 246, 248, 255]));
    for (i, f) in files.iter().enumerate() {
        let path = std::path::Path::new(f);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let e = fsops::Entry { name: name.clone(), path: path.to_path_buf(), is_dir: path.is_dir(), size: 0, modified: 0, hidden: false, kind: fsops::kind_of(&name, path.is_dir()), app: None };
        let t = std::time::Instant::now();
        let mut names = fsops::icon_names(&e);
        let emblem = if e.is_dir { fsops::folder_emblem(path) } else { None };
        if let Some(em) = emblem {
            names.insert(0, em);
        }
        let base = names.iter().find_map(|nm| index.load(nm, n));
        let img = if name.to_lowercase().ends_with(".pdf") {
            thumbs::pdf_preview(path)
        } else if e.kind == Kind::Audio {
            thumbs::audio_preview(base.as_ref(), path)
        } else if matches!(e.kind, Kind::Code | Kind::Text) {
            base.as_ref().and_then(|b| thumbs::code_preview(b, path, e.kind == Kind::Text))
        } else {
            None
        }
        .or(base);
        println!("{name}: {:?} emblem {emblem:?}", t.elapsed());
        if let Some(img) = img {
            image::imageops::overlay(&mut out, &img, (gap + i as u32 * (n + gap)) as i64, gap as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
