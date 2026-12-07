//! Compares our rendering of an icon document with a reference picture (a screenshot of an icon on black).
//! `ref_compare <reference.png> <doc.memicon> <out.png>`: the reference is cut to the plate (our plates keep a margin
//! of PLATE_MARGIN round them) and put in the sheet next to our Default look and the difference (amplified 4x), and the
//! mean difference is printed. `ref_compare <reference.png> --probe fx,fy ...` prints the reference's colour at points of
//! the plate (0..1 across it).
use memrium_de::icondoc::{self, Appearance};
use memrium_de::iconrender::{GlassTune, Renderer, PLATE_MARGIN};

/// The box of the plate in a screenshot on black: the columns and rows with plenty of lit pixels (a mouse pointer or a
/// stray mark in a corner does not count).
fn plate_box(img: &image::RgbaImage) -> (u32, u32, u32, u32) {
    // (the plate's own colour: Tahoe's grey one-pixel outline round it does not count)
    let lit = |p: &image::Rgba<u8>| p[0].max(p[1]).max(p[2]) > 100;
    let mut cols = vec![0u32; img.width() as usize];
    let mut rows = vec![0u32; img.height() as usize];
    for (x, y, p) in img.enumerate_pixels() {
        if lit(p) {
            cols[x as usize] += 1;
            rows[y as usize] += 1;
        }
    }
    let first = |v: &[u32]| v.iter().position(|c| *c > 60).unwrap_or(0) as u32;
    let last = |v: &[u32]| v.iter().rposition(|c| *c > 60).unwrap_or(0) as u32;
    (first(&cols), first(&rows), last(&cols), last(&rows))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let reference = image::open(&args[0]).expect("reference").to_rgba8();
    let (x0, y0, x1, y1) = plate_box(&reference);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    eprintln!("plate in the reference: x {x0}..{x1}, y {y0}..{y1} ({w} x {h})");
    if args.get(1).map(String::as_str) == Some("--line") {
        // `--line x0,y0,x1,y1`: the reference's pixels (absolute) along a line, to read an edge's profile
        let v: Vec<f32> = args[2].split(',').map(|t| t.parse().unwrap()).collect();
        let steps = (v[2] - v[0]).abs().max((v[3] - v[1]).abs()) as u32;
        for k in 0..=steps {
            let t = k as f32 / steps.max(1) as f32;
            let (x, y) = ((v[0] + (v[2] - v[0]) * t) as u32, (v[1] + (v[3] - v[1]) * t) as u32);
            let p = reference.get_pixel(x, y);
            println!("({x:3},{y:3}) #{:02X}{:02X}{:02X}  {:3} {:3} {:3}", p[0], p[1], p[2], p[0], p[1], p[2]);
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("--probe") {
        for pt in &args[2..] {
            let (fx, fy) = pt.split_once(',').expect("fx,fy");
            let (fx, fy): (f32, f32) = (fx.parse().unwrap(), fy.parse().unwrap());
            let p = reference.get_pixel(x0 + (fx * w as f32) as u32, y0 + (fy * h as f32) as u32);
            println!("{pt}: #{:02X}{:02X}{:02X}  ({:.3}, {:.3}, {:.3})", p[0], p[1], p[2], p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        }
        return;
    }
    let n = 512u32;
    // the square that holds the plate with our margin round it, cut from the reference and scaled to n
    let side = (w.max(h) as f32 / (1.0 - 2.0 * PLATE_MARGIN)).round() as u32;
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let mut square = image::RgbaImage::from_pixel(side, side, image::Rgba([0, 0, 0, 255]));
    for y in 0..side {
        for x in 0..side {
            let (sx, sy) = (cx as i64 - side as i64 / 2 + x as i64, cy as i64 - side as i64 / 2 + y as i64);
            if sx >= 0 && sy >= 0 && (sx as u32) < reference.width() && (sy as u32) < reference.height() {
                square.put_pixel(x, y, *reference.get_pixel(sx as u32, sy as u32));
            }
        }
    }
    let theirs = image::imageops::resize(&square, n, n, image::imageops::FilterType::Lanczos3);
    let doc = icondoc::load(std::path::Path::new(&args[1])).expect("document");
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    r.tune.dress = false; // the recreated icon is painted by hand: nothing is to be dressed in glass
    let img = r.render(&doc, Appearance::Default, n);
    let mut ours = image::RgbaImage::from_pixel(n, n, image::Rgba([0, 0, 0, 255]));
    image::imageops::overlay(&mut ours, &img, 0, 0);
    let mut diff = image::RgbaImage::new(n, n);
    let mut sum = 0.0f64;
    for (x, y, p) in diff.enumerate_pixels_mut() {
        let (a, b) = (theirs.get_pixel(x, y), ours.get_pixel(x, y));
        let d: Vec<f32> = (0..3).map(|i| (a[i] as f32 - b[i] as f32).abs()).collect();
        sum += d.iter().sum::<f32>() as f64 / 3.0;
        *p = image::Rgba([(d[0] * 4.0).min(255.0) as u8, (d[1] * 4.0).min(255.0) as u8, (d[2] * 4.0).min(255.0) as u8, 255]);
    }
    println!("mean difference {:.2} / 255", sum / (n * n) as f64);
    // `--at fx,fy ...` after the output path: both colours at those points of the plate
    if args.get(3).map(String::as_str) == Some("--at") {
        let hex = |p: &image::Rgba<u8>| format!("#{:02X}{:02X}{:02X}", p[0], p[1], p[2]);
        let edge = PLATE_MARGIN;
        for pt in &args[4..] {
            let (fx, fy) = pt.split_once(',').expect("fx,fy");
            let (fx, fy): (f32, f32) = (fx.parse().unwrap(), fy.parse().unwrap());
            let (x, y) = (((edge + fx * (1.0 - 2.0 * edge)) * n as f32) as u32, ((edge + fy * (1.0 - 2.0 * edge)) * n as f32) as u32);
            println!("{pt:10} reference {}  ours {}", hex(theirs.get_pixel(x, y)), hex(ours.get_pixel(x, y)));
        }
    }
    // `--shape` after the output path: where the plate's left edge is, row by row from the top (plate fractions), both
    if args.get(3).map(String::as_str) == Some("--shape") {
        let first = |img: &image::RgbaImage, y: u32| (0..n).find(|x| { let p = img.get_pixel(*x, y); p[0].max(p[1]).max(p[2]) > 100 }).unwrap_or(n);
        let (top_ref, top_ours) = ((0..n).find(|y| { let p = theirs.get_pixel(n / 2, *y); p[0].max(p[1]).max(p[2]) > 100 }).unwrap_or(0), (0..n).find(|y| { let p = ours.get_pixel(n / 2, *y); p[0].max(p[1]).max(p[2]) > 100 }).unwrap_or(0));
        let (x_ref, x_ours) = (first(&theirs, n / 2), first(&ours, n / 2));
        println!("top at the middle: reference y {top_ref}, ours y {top_ours}; left at the middle: reference x {x_ref}, ours x {x_ours}");
        for k in 0..=12u32 {
            let y = top_ref + k * (n / 2 - top_ref) / 12;
            // the distance in from the straight left edge, as a fraction of the plate's size
            let size = (n as f32) * (1.0 - 2.0 * PLATE_MARGIN);
            println!("y {:.3}: reference in by {:.3}   ours {:.3}", (y - top_ref) as f32 / size, (first(&theirs, y) - x_ref) as f32 / size, (first(&ours, y) as i32 - x_ours as i32) as f32 / size);
        }
    }
    // `--cut fx0,fy0,fx1,fy1` (plate fractions) after the output path: a profile, reference and ours side by side
    if args.get(3).map(String::as_str) == Some("--cut") {
        let v: Vec<f32> = args[4].split(',').map(|t| t.parse().unwrap()).collect();
        let to = |f: f32| (PLATE_MARGIN + f * (1.0 - 2.0 * PLATE_MARGIN)) * n as f32;
        let steps = (to(v[2]) - to(v[0])).abs().max((to(v[3]) - to(v[1])).abs()) as u32;
        for k in 0..=steps {
            let t = k as f32 / steps.max(1) as f32;
            let (x, y) = ((to(v[0]) + (to(v[2]) - to(v[0])) * t) as u32, (to(v[1]) + (to(v[3]) - to(v[1])) * t) as u32);
            let (a, b) = (theirs.get_pixel(x, y), ours.get_pixel(x, y));
            println!("({x:3},{y:3}) reference {:3} {:3} {:3}   ours {:3} {:3} {:3}", a[0], a[1], a[2], b[0], b[1], b[2]);
        }
    }
    let mut sheet = image::RgbaImage::new(n * 3, n);
    image::imageops::overlay(&mut sheet, &theirs, 0, 0);
    image::imageops::overlay(&mut sheet, &ours, n as i64, 0);
    image::imageops::overlay(&mut sheet, &diff, 2 * n as i64, 0);
    sheet.save(&args[2]).unwrap();
}
