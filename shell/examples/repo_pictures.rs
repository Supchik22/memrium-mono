//! The pictures of the READMEs of the split repositories, from the saved icon documents with the user's own glass:
//! `repo_pictures <sheet.png> [save]` for every folder of split/ (and `memrium-desktop`, into <DESKTOP> when it is set).
//! The sheet shows, over white and over GitHub's dark, what is there now and what comes instead: light and dark look.
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer};
use std::path::PathBuf;

/// the icon of a repository whose name is not its icon's
fn document(repo: &str) -> &str {
    match repo {
        "sommerso" => "memrium-icons",
        "memrium-view" => "memrium-pictures",
        "memrium-music" => "memrium-endorphin",
        r => r,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let save = args.get(2).is_some_and(|a| a == "save");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir("split").unwrap().map(|e| e.unwrap().path()).collect();
    dirs.extend(std::env::var_os("DESKTOP").map(PathBuf::from));
    dirs.sort();
    let docs = icondoc::saved_docs();
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let across = 4;
    let (w, h) = (4 * 132 + 20, 140);
    let mut sheet = image::RgbaImage::from_pixel(w * across, h * dirs.len().div_ceil(across as usize) as u32, image::Rgba([255; 4]));
    for (k, dir) in dirs.iter().enumerate() {
        let repo = dir.file_name().unwrap().to_string_lossy().to_string();
        let (x, y) = (k as u32 % across * w, k as u32 / across * h);
        for (px, py) in (0..h).flat_map(|py| (0..w - 20).map(move |px| (px, py))) {
            if px / 132 % 2 == 1 {
                sheet.put_pixel(x + px, y + py, image::Rgba([13, 17, 23, 255]));
            }
        }
        let doc = docs.iter().find(|d| d.name == document(&repo));
        if doc.is_none() {
            println!("{k} {repo}: no document, its pictures stay");
        } else {
            println!("{k} {repo}");
        }
        for (j, (file, look)) in [("icon.png", Appearance::Default), ("icon-dark.png", Appearance::Dark)].into_iter().enumerate() {
            let small = |i: &image::RgbaImage| image::imageops::resize(i, 128, 128, image::imageops::FilterType::Triangle);
            if let Ok(old) = image::open(dir.join(file)) {
                image::imageops::overlay(&mut sheet, &small(&old.to_rgba8()), (x + 2 + j as u32 * 132) as i64, y as i64 + 6);
            }
            if let Some(doc) = doc {
                let new = r.render(doc, look, 256);
                image::imageops::overlay(&mut sheet, &small(&new), (x + 266 + j as u32 * 132) as i64, y as i64 + 6);
                if save {
                    new.save(dir.join(file)).unwrap();
                }
            }
        }
    }
    sheet.save(&args[1]).unwrap();
}
