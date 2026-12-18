//! `cargo run -p plumule --example snap -- URL WIDTH HEIGHT out.png`: a page's picture, to look at what Plumule sees.

use plumule::snapshot;
use std::time::Duration;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(url), Some(w), Some(h), Some(out)) = (args.next(), args.next().and_then(|v| v.parse().ok()), args.next().and_then(|v| v.parse().ok()), args.next()) else {
        eprintln!("snap URL WIDTH HEIGHT out.png");
        std::process::exit(2);
    };
    let started = std::time::Instant::now();
    match snapshot::take(&url, w, h, 1.0, Duration::from_secs(40)) {
        Ok(s) => {
            let rgba: Vec<u8> = s.bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            image::save_buffer(&out, &rgba, s.w, s.h, image::ColorType::Rgba8).expect("write the picture");
            println!("{out}: {}x{} in {:.1}s", s.w, s.h, started.elapsed().as_secs_f32());
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
