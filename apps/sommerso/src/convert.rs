//! `--convert <folder> <to>`: documents of the old format written in the new one into another folder, read back, and both
//! drawn in all six looks, each by a renderer of its own, to see how alike they are. The old files are only read.
//!
//! In `<to>`: the documents, `report.csv` (a row for each) and `report.png` (the least alike: the old one, the new one and
//! what differs, eight times stronger).

use image::{imageops, Rgba, RgbaImage};
use memrium_core::icondoc::{self, Appearance, IconDoc};
use memrium_core::iconrender::{GlassTune, Renderer};
use memrium_core::sommerso;
use std::path::{Path, PathBuf};

const SIDE: u32 = 256;

struct Row {
    file: String,
    /// the bytes of the old file and of the new one
    size: [usize; 2],
    /// every setting and drawing came back the same
    same: bool,
    /// the largest difference of a pixel's channel (0 to 255) and the mean of all, in the least alike look
    worst: u8,
    mean: f64,
    look: Appearance,
}

fn difference(a: &RgbaImage, b: &RgbaImage) -> (u8, f64) {
    let (mut worst, mut sum) = (0, 0u64);
    for (x, y) in a.as_raw().iter().zip(b.as_raw()) {
        let d = x.abs_diff(*y);
        worst = worst.max(d);
        sum += d as u64;
    }
    (worst, sum as f64 / a.as_raw().len().max(1) as f64)
}

/// Writes one document and compares what is read back with what was there.
fn one(path: &Path, to: &Path, old: &mut Renderer, new: &mut Renderer) -> Result<(Row, IconDoc), String> {
    let doc = icondoc::load(path)?;
    let bytes = sommerso::encode(&doc)?;
    let out = to.join(path.file_name().unwrap_or_default()).with_extension(sommerso::EXTENSION);
    crate::files::write(&out, &bytes)?;
    let back = icondoc::load(&out)?;
    let mut row = Row {
        file: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        size: [std::fs::metadata(path).map_or(0, |m| m.len() as usize), bytes.len()],
        same: back == doc,
        worst: 0,
        mean: 0.0,
        look: Appearance::Default,
    };
    for look in Appearance::ALL {
        let (worst, mean) = difference(&old.render(&doc, look, SIDE), &new.render(&back, look, SIDE));
        if (worst, mean) > (row.worst, row.mean) {
            (row.worst, row.mean, row.look) = (worst, mean, look);
        }
    }
    Ok((row, back))
}

pub fn command(args: &[String]) -> Result<(), String> {
    let [from, to] = args else { return Err("usage: --convert <folder of .memicon files> <folder to write to>".into()) };
    let (from, to) = (Path::new(from), Path::new(to));
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    if std::fs::read_dir(to).map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("{} is not empty", to.display()));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "memicon")).collect();
    files.sort();
    // (each with its own memory of drawings, or the second would only be shown the picture of the first)
    let mut pair = [Renderer::new(), Renderer::new()];
    pair.iter_mut().for_each(|r| r.tune = GlassTune::load());
    let [old, new] = &mut pair;
    let (mut rows, mut failed) = (Vec::new(), Vec::new());
    for path in &files {
        match one(path, to, old, new) {
            Ok((row, _)) => rows.push(row),
            Err(e) => failed.push(format!("{}: {e}", path.display())),
        }
    }
    rows.sort_by(|a, b| (b.worst, !b.same).cmp(&(a.worst, !a.same)).then(b.mean.total_cmp(&a.mean)).then(a.file.cmp(&b.file)));

    let csv: String = std::iter::once("file,settings identical,largest difference (of 255),mean difference,in the look,old bytes,new bytes\n".to_string())
        .chain(rows.iter().map(|r| format!("\"{}\",{},{},{:.6},{},{},{}\n", r.file.replace('"', "\"\""), r.same, r.worst, r.mean, r.look.label(), r.size[0], r.size[1])))
        .collect();
    crate::files::write(&to.join("report.csv"), csv.as_bytes())?;

    const SHOWN: u32 = 12;
    let step = SIDE + 12;
    let mut sheet = RgbaImage::from_pixel(6 * step + 12, SHOWN.div_ceil(2) * step + 12, Rgba([110, 114, 122, 255]));
    for (i, r) in rows.iter().take(SHOWN as usize).enumerate() {
        let path = from.join(&r.file);
        let a = old.render(&icondoc::load(&path)?, r.look, SIDE);
        let b = new.render(&icondoc::load(&to.join(&r.file).with_extension(sommerso::EXTENSION))?, r.look, SIDE);
        let d = RgbaImage::from_fn(SIDE, SIDE, |x, y| {
            let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
            let v = |k: usize| p[k].abs_diff(q[k]).max(p[3].abs_diff(q[3])).saturating_mul(8);
            Rgba([v(0), v(1), v(2), 255])
        });
        for (k, img) in [a, b, d].iter().enumerate() {
            let at = |n: u32| (12 + n * step) as i64;
            imageops::overlay(&mut sheet, img, at(i as u32 % 2 * 3 + k as u32), at(i as u32 / 2));
        }
    }
    sheet.save(to.join("report.png")).map_err(|e| e.to_string())?;

    let total = |k: usize| rows.iter().map(|r| r.size[k]).sum::<usize>() as f64 / 1024.0;
    println!("{} documents converted, {} failed", rows.len(), failed.len());
    println!("settings and drawings identical: {}", rows.iter().filter(|r| r.same).count());
    println!("pictures identical in all {} looks: {}", Appearance::ALL.len(), rows.iter().filter(|r| r.worst == 0).count());
    println!("largest difference: {} of 255", rows.first().map_or(0, |r| r.worst));
    println!("size: {:.0} KB before, {:.0} KB now", total(0), total(1));
    failed.iter().for_each(|f| println!("  {f}"));
    if failed.is_empty() { Ok(()) } else { Err("some documents were not converted".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_difference_is_seen() {
        let a = RgbaImage::from_pixel(4, 4, Rgba([10, 20, 30, 255]));
        let mut b = a.clone();
        assert_eq!(difference(&a, &b), (0, 0.0));
        b.get_pixel_mut(1, 1)[2] = 36;
        assert_eq!(difference(&a, &b), (6, 6.0 / 64.0));
    }
}
