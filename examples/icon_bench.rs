//! Times the icon renderer on the saved documents and (with a folder) keeps the pictures, to compare two versions of it:
//! `icon_bench [cpu|gpu|mix] [out dir or -] [max docs] [threads] [looks]`. Every look of the theme in every size, as a
//! theme build draws them; `mix` is the card with the processor taking over whenever it is busy, as a build does it; `looks`
//! keeps only the looks whose theme name has that text in it ("Tinted-L", "Clear", ...).
use memrium_de::iconrender::{GlassTune, Renderer, THEME_LOOKS};
use memrium_de::{icondoc, iconrender};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cpu = args.get(1).is_some_and(|a| a == "cpu");
    let out = args.get(2).filter(|a| a.as_str() != "-").map(std::path::PathBuf::from);
    let max: usize = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(usize::MAX);
    let threads: usize = args.get(4).and_then(|a| a.parse().ok()).unwrap_or(1);
    let (mix, only) = (args.get(1).is_some_and(|a| a == "mix"), args.get(5));
    let mut docs = icondoc::saved_docs();
    docs.truncate(max);
    if let Some(o) = &out {
        std::fs::create_dir_all(o).unwrap();
    }
    let tune = GlassTune::load();
    // the first picture also starts the card
    let t = Instant::now();
    let mut first = Renderer::new();
    first.tune = tune;
    first.cpu = cpu;
    first.render(&docs[0], icondoc::Appearance::Default, 48);
    println!("the first picture: {:.2} s", t.elapsed().as_secs_f32());
    for p in &iconrender::PROF {
        p.store(0, Relaxed);
    }

    let (next, count, draw, save) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let sizes = [48u32, 64, 128, 256];
    let by_size = [const { AtomicU64::new(0) }; 4];
    let all = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut r = Renderer::new();
                r.tune = tune;
                r.cpu = cpu;
                r.share_card = mix;
                while let Some(doc) = docs.get(next.fetch_add(1, Relaxed)) {
                    for (look, suffix) in THEME_LOOKS {
                        if suffix == iconrender::ICON_TINT_SUFFIX || only.is_some_and(|o| !suffix.contains(o.as_str())) {
                            continue;
                        }
                        for bare in [false, true] {
                            if bare && !iconrender::is_live_look(look) {
                                continue;
                            }
                            r.bare = bare;
                            for (k, n) in sizes.into_iter().enumerate() {
                                let t = Instant::now();
                                let img = r.render(doc, look, n);
                                let d = t.elapsed().as_nanos() as u64;
                                draw.fetch_add(d, Relaxed);
                                by_size[k].fetch_add(d, Relaxed);
                                count.fetch_add(1, Relaxed);
                                let t = Instant::now();
                                let mut png = Vec::new();
                                img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
                                save.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
                                if let Some(o) = &out {
                                    std::fs::write(o.join(format!("{}{suffix}{}-{n}.png", doc.name, if bare { "-live" } else { "" })), &png).unwrap();
                                }
                            }
                        }
                    }
                    r.forget_layers();
                }
            });
        }
    });
    let secs = |a: &AtomicU64| a.load(Relaxed) as f32 / 1e9;
    println!("{} documents ({} layers), {} pictures on {threads} threads in {:.2} s", docs.len(), docs.iter().map(|d| d.layers().len()).sum::<usize>(), count.load(Relaxed), all.elapsed().as_secs_f32());
    println!("  summed over the threads: drawing {:.2} s, PNG {:.2} s", secs(&draw), secs(&save));
    let prof = &iconrender::PROF;
    println!("  SVGs {:.2} s, buffers on the card {:.2} s, the card {:.2} s, composite on the processor {:.2} s", secs(&prof[0]), secs(&prof[1]), secs(&prof[2]), secs(&prof[3]));
    for (k, n) in sizes.into_iter().enumerate() {
        println!("  {n:>4} px: {:.2} s", secs(&by_size[k]));
    }
}
