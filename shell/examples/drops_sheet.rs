//! 3D objects with drops of water sprayed on them: `drops_sheet out.png [px] [drops [wet.memicon]]`; the ice of the saved icon
//! `ice-heart-blue` first, dry and wet, then other forms and materials.
use memrium_de::icondoc::{self, Appearance, Kind};
use memrium_de::iconrender::{wait_for_card, load_tune, Renderer};
use memrium_de::solid::{touch, Form, Material, Solid, View};

fn spray(s: &mut Solid, many: usize) {
    let view = View { centre: [500.0; 2], unit: 430.0, samples: 1, plate: [0.0, 1000.0], card: false, shadow: false };
    let mut seed = 7u32;
    let mut next = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / (1 << 24) as f32 };
    let at: Vec<[f32; 2]> = (0..many).map(|_| [next() * 1000.0, next() * 1000.0]).collect();
    for spot in touch(memrium_de::iconrender::engine(), s, &view, &at).into_iter().flatten() {
        s.wet(spot[0], spot[1], 0.007 + 0.055 * next().powi(5));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u32 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(512);
    let many: usize = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(900);
    let doc = icondoc::saved_docs().into_iter().find(|d| d.name == "ice-heart-blue").expect("the icon ice-heart-blue");
    let id = doc.layers().iter().find(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg))).unwrap().id;
    let of = |s: Option<Solid>, wet: bool| {
        let mut d = doc.clone();
        if let Some(Kind::Layer(l)) = d.find_mut(id).map(|l| &mut l.kind) {
            let mut s = s.unwrap_or_else(|| Solid::from_svg(&l.svg).unwrap());
            if wet { spray(&mut s, many) }
            l.svg = s.to_svg().into();
        }
        d
    };
    let docs = [of(None, false), of(None, true), of(Some(Solid { material: Material::Crystal, colour: [0.6, 0.85, 1.0], ior: 1.4, dispersion: 0.0, rough: 0.0, ..Solid::of(Form::Sphere) }), true), of(Some(Solid { material: Material::Plastic, colour: [0.9, 0.3, 0.3], ..Solid::of(Form::Cylinder) }), true), of(Some(Solid::of(Form::Torus)), true), of(Some(Solid { material: Material::Metal, ..Solid::of(Form::Cube) }), true)];
    if let Some(to) = args.get(4) {
        icondoc::save(std::path::Path::new(to), &docs[1]).unwrap();
    }
    let card = wait_for_card(std::time::Duration::from_secs(90));
    let mut r = Renderer::new();
    r.tune = load_tune();
    let mut sheet = image::RgbaImage::new(n * 3, n * 2);
    for (k, d) in docs.iter().enumerate() {
        r.render(d, Appearance::Default, n);
        let t = std::time::Instant::now();
        let img = r.render(d, Appearance::Default, n);
        eprintln!("{k}: {:.1} ms (card: {card})", t.elapsed().as_secs_f32() * 1e3);
        // (the processor draws the same, but for the grain of a rough glass)
        let mut cpu = Renderer::new();
        (cpu.cpu, cpu.tune) = (true, r.tune);
        let same = cpu.render(d, Appearance::Default, n);
        let off = img.pixels().zip(same.pixels()).filter(|(a, b)| (0..4).any(|c| a[c].abs_diff(b[c]) > 12)).count();
        eprintln!("   {:.2} % of the pixels differ from the processor's", off as f32 * 100.0 / (n * n) as f32);
        image::imageops::overlay(&mut sheet, &img, (k as u32 % 3 * n) as i64, (k as u32 / 3 * n) as i64);
    }
    // (on white: the shadow round the plate is seen as it is)
    for p in sheet.pixels_mut() {
        let a = p[3] as f32 / 255.0;
        *p = image::Rgba([0, 1, 2].map(|c| (p[c] as f32 * a + 255.0 * (1.0 - a)) as u8).into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap());
    }
    sheet.save(&args[1]).unwrap();
}
