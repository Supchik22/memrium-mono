//! Times the icon renderer on the saved documents and (with a folder) keeps the pictures, to compare two versions of it:
//! `icon_bench [cpu|gpu|mix] [out dir or -] [max docs] [threads] [looks]`. Every look of the theme in every size, as a
//! theme build draws them; `mix` is the card with the processor taking over whenever it is busy, as a build does it; `looks`
//! (`SINGLE=1`: one picture a trip to the card, not all of an icon at once) keeps only the looks whose theme name has that text in it ("Tinted-L", "Clear", ...).
use memrium_de::iconrender::{GlassTune, Renderer, Want, THEME_LOOKS};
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
    // (`ONLY=text`: the documents with that in their name)
    if let Ok(o) = std::env::var("ONLY") {
        docs.retain(|d| d.name.contains(&o));
    }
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
    let single = std::env::var_os("SINGLE").is_some();
    let all = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut r = Renderer::new();
                r.tune = tune;
                r.cpu = cpu;
                r.share_card = mix;
                while let Some(doc) = docs.get(next.fetch_add(1, Relaxed)) {
                    let mut wants = Vec::new();
                    for (look, suffix) in THEME_LOOKS {
                        if suffix == iconrender::ICON_TINT_SUFFIX || only.is_some_and(|o| !suffix.contains(o.as_str())) {
                            continue;
                        }
                        for bare in [false, true] {
                            if !bare || iconrender::is_live_look(look) {
                                wants.extend(sizes.map(|n| (Want { look, bare, n, tint: None }, suffix)));
                            }
                        }
                    }
                    let t = Instant::now();
                    let drawn = if single {
                        wants.iter().map(|(w, _)| { r.bare = w.bare; r.render(doc, w.look, w.n) }).collect()
                    } else {
                        r.render_many(doc, &wants.iter().map(|w| w.0).collect::<Vec<_>>())
                    };
                    let ms = t.elapsed().as_millis();
                    if ms > 400 {
                        println!("  {} took {ms} ms, done at {:.2} s", doc.name, all.elapsed().as_secs_f32());
                    }
                    draw.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
                    count.fetch_add(drawn.len(), Relaxed);
                    let t = Instant::now();
                    for (img, (w, suffix)) in drawn.iter().zip(&wants) {
                        let mut png = Vec::new();
                        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
                        if let Some(o) = &out {
                            std::fs::write(o.join(format!("{}{suffix}{}-{}.png", doc.name, if w.bare { "-live" } else { "" }, w.n)), &png).unwrap();
                        }
                    }
                    save.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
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
}
