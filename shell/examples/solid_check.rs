//! The icons with 3D objects drawn on the card against the same drawn on the processor, and how long each takes:
//! `solid_check [size ...]` (128 and 512 by default); `ONLY=text`: the documents with it in their names; `OUT=folder`: the
//! two pictures of each that differs, side by side.
use memrium_de::{icondoc::{self, Appearance, Kind}, iconrender::{self, Renderer}, solid::Solid};

fn main() {
    let mut sizes: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    if sizes.is_empty() {
        sizes = vec![128, 512];
    }
    let only = std::env::var("ONLY").unwrap_or_default();
    let docs: Vec<_> = icondoc::saved_docs().into_iter().filter(|d| d.name.contains(&only) && d.layers().iter().any(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg)))).collect();
    if !iconrender::wait_for_card(std::time::Duration::from_secs(90)) {
        return println!("no card to compare with");
    }
    let (mut card, mut cpu) = (Renderer::new(), Renderer::new());
    (cpu.cpu, cpu.all_cores, card.all_cores) = (true, true, true);
    // an object turned, frame after frame (what lies under it is kept from the last one), against the same drawn from nothing
    // (two pictures at once are)
    for n in [300, 740] {
        for d in &docs {
            let ids: Vec<u32> = d.layers().iter().filter(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg))).map(|l| l.id).collect();
            let (mut off, mut frames) = (0, 0);
            for id in ids {
                let mut d = d.clone();
                for k in 0..5 {
                    if let Some(Kind::Layer(l)) = d.find_mut(id).map(|l| &mut l.kind) {
                        let mut s = Solid::from_svg(&l.svg).unwrap();
                        s.turn += k as f32 * 3.0;
                        l.svg = s.to_svg().into();
                    }
                    let a = card.render(&d, Appearance::Default, n);
                    let want = || iconrender::Want { look: Appearance::Default, bare: false, tint: None, n };
                    let b = card.render_many(&d, &[want(), want()]).pop().unwrap();
                    frames += 1;
                    off += (a != b) as u32;
                }
            }
            println!("{n} px, {} turned: {off} of {frames} frames differ from the same drawn from nothing", d.name);
        }
    }
    for n in sizes {
        let (mut tg, mut tc, mut far, mut worst) = (0.0, 0.0, 0, Vec::new());
        let mut count = 0;
        for d in &docs {
            for look in [Appearance::Default, Appearance::ClearDark] {
                let t = std::time::Instant::now();
                let a = card.render(d, look, n);
                tg += t.elapsed().as_secs_f32() * 1e3;
                let t = std::time::Instant::now();
                let b = cpu.render(d, look, n);
                tc += t.elapsed().as_secs_f32() * 1e3;
                count += 1;
                // (premultiplied: the colour of a clear pixel says nothing)
                let diff = |p: &image::Rgba<u8>, q: &image::Rgba<u8>| (0..4).map(|c| { let v = |x: &image::Rgba<u8>| if c == 3 { x[3] as f32 } else { x[c] as f32 * x[3] as f32 / 255.0 }; (v(p) - v(q)).abs() as u32 }).max().unwrap();
                let ds: Vec<u32> = a.pixels().zip(b.pixels()).map(|(p, q)| diff(p, q)).collect();
                let off = ds.iter().filter(|&&d| d > 2).count() as f32 / ds.len() as f32 * 100.0;
                let mean = ds.iter().sum::<u32>() as f32 / ds.len() as f32;
                if off > 0.2 {
                    far += 1;
                    if let Ok(out) = std::env::var("OUT") {
                        let mut both = image::RgbaImage::new(n * 2, n);
                        image::imageops::replace(&mut both, &a, 0, 0);
                        image::imageops::replace(&mut both, &b, n as i64, 0);
                        let _ = both.save(format!("{out}/{}-{look:?}-{n}.png", d.name));
                    }
                }
                worst.push((off, mean, ds.iter().max().copied().unwrap_or(0), format!("{} {look:?}", d.name)));
            }
        }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{n} px, {count} pictures: card {:.1} ms, processor {:.1} ms a picture; {far} with over 0.2 % of the pixels more than 2/255 off", tg / count as f32, tc / count as f32);
        for (off, mean, max, name) in worst.iter().take(12) {
            println!("  {off:6.2} % off, mean {mean:.3}, most {max:3}  {name}");
        }
    }
}
