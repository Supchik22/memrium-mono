//! Alternative drawings of the Memrium sound mixer icon, never saved unless `save <A-H>`;
//! `mixer_variants <sheet.png> [save A]`; `VARS=ABCD` picks some, `LOOKS=1` draws four looks per row.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// a rounded polygon: the fill with a stroke of the same colour
fn poly(points: &str, fill: &str, round: u32) -> String {
    svg(&format!("<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>"))
}


/// The dark look: the icon's own colours on a black plate (not the grey glass the automatic dark look makes of a white symbol).
fn darken(doc: &mut IconDoc, set: &[(&str, &str, f32)]) {
    let rgb = |h: &str| -> [f32; 3] { let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap(); [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0] };
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = set.iter().find(|s| s.0 == n.name) {
            let new = Props { fill: Some(rgb(colour)), opacity: *op, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
}

fn plate(top: [f32; 3], bottom: [f32; 3]) -> Background {
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() } }
}
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }



/// a vertical track with its knob: x of the centre, y of the knob's centre
fn fader(x: f32, y: f32, track: &str, knob: &str) -> (String, String) {
    (format!("<rect x=\"{}\" y=\"96\" width=\"36\" height=\"320\" rx=\"18\" fill=\"{track}\"/>", x - 18.0),
     format!("<rect x=\"{}\" y=\"{}\" width=\"104\" height=\"62\" rx=\"26\" fill=\"{knob}\"/>", x - 52.0, y - 31.0))
}

fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new("memrium-mixer");
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    match v {
        // A: three vertical faders in white glass, on blue
        'A' => {
            doc.background = Variants::new(plate([0.34, 0.58, 1.0], [0.12, 0.24, 0.80]));
            for (k, (x, y)) in [(140.0, 300.0), (256.0, 190.0), (372.0, 250.0)].into_iter().enumerate() {
                let (t, n) = fader(x, y, "#FFFFFF", "#FFFFFF");
                layers.push((format!("track {k}"), svg(&t), pr(g(0.4, 0.5), 0.45, 1.08)));
                layers.push((format!("knob {k}"), svg(&n), pr(g(0.8, 0.3), 0.95, 1.08)));
            }
            dark = vec![("track 0", "#5C84FF", 0.6), ("track 1", "#5C84FF", 0.6), ("track 2", "#5C84FF", 0.6), ("knob 0", "#BFD0FF", 1.0), ("knob 1", "#BFD0FF", 1.0), ("knob 2", "#BFD0FF", 1.0)];
        }
        // B: three horizontal volume rows, as the per-app list of the mixer, on coral
        'B' => {
            doc.background = Variants::new(plate([1.0, 0.56, 0.42], [0.86, 0.20, 0.30]));
            for (k, (y, x)) in [(150.0f32, 330.0f32), (256.0, 210.0), (362.0, 380.0)].into_iter().enumerate() {
                layers.push((format!("row {k}"), svg(&format!("<rect x=\"82\" y=\"{}\" width=\"348\" height=\"36\" rx=\"18\" fill=\"#FFFFFF\"/>", y - 18.0)), pr(g(0.4, 0.5), 0.42, 1.06)));
                layers.push((format!("filled {k}"), svg(&format!("<rect x=\"82\" y=\"{}\" width=\"{}\" height=\"36\" rx=\"18\" fill=\"#FFFFFF\"/>", y - 18.0, x - 82.0)), pr(g(0.6, 0.35), 0.8, 1.06)));
                layers.push((format!("dot {k}"), svg(&format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"40\" fill=\"#FFFFFF\"/>")), pr(g(0.9, 0.25), 1.0, 1.06)));
            }
            dark = vec![("filled 0", "#FF8A6A", 1.0), ("filled 1", "#FF8A6A", 1.0), ("filled 2", "#FF8A6A", 1.0), ("dot 0", "#FFD2C4", 1.0), ("dot 1", "#FFD2C4", 1.0), ("dot 2", "#FFD2C4", 1.0)];
        }
        // C: equalizer bars of different heights, one lit, on near black
        'C' => {
            doc.background = Variants::new(plate([0.20, 0.22, 0.36], [0.03, 0.03, 0.09]));
            let bars = [(84.0, 150.0, "#5CE0FF"), (160.0, 250.0, "#6C9BFF"), (236.0, 330.0, "#9B7CFF"), (312.0, 220.0, "#D86CFF"), (388.0, 290.0, "#FF6CB4")];
            for (k, (x, h, c)) in bars.into_iter().enumerate() {
                layers.push((format!("bar {k}"), svg(&format!("<rect x=\"{x}\" y=\"{}\" width=\"58\" height=\"{h}\" rx=\"29\" fill=\"{c}\"/>", 440.0 - h)), pr(g(0.7, 0.2), 0.95, 1.0)));
            }
        }
        // D: white plate, three faders with red, green and blue knobs (three apps)
        'D' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            for (k, ((x, y), c)) in [((140.0, 300.0), "#FF4D4F"), ((256.0, 190.0), "#2FD16A"), ((372.0, 250.0), "#3B82F6")].into_iter().enumerate() {
                let (t, n) = fader(x, y, "#C9CED8", c);
                layers.push((format!("track {k}"), svg(&t), pr(flat.clone(), 1.0, 1.08)));
                layers.push((format!("knob {k}"), svg(&n), pr(g(0.9, 0.2), 1.0, 1.08)));
            }
        }
        // E: a chrome rotary knob with a lit arc, on graphite
        'E' => {
            doc.background = Variants::new(plate([0.34, 0.35, 0.40], [0.08, 0.08, 0.11]));
            layers.push(("arc".into(), svg("<path d=\"M120 380A180 180 0 1 1 392 380\" fill=\"none\" stroke=\"#3A3D4A\" stroke-width=\"26\" stroke-linecap=\"round\"/><path d=\"M120 380A180 180 0 0 1 150 160\" fill=\"none\" stroke=\"#FF8A3D\" stroke-width=\"26\" stroke-linecap=\"round\"/>"), pr(flat.clone(), 1.0, 1.0)));
            layers.push(("knob".into(), svg("<defs><linearGradient id=\"k\" x1=\".2\" y1=\"0\" x2=\".8\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#B8BECC\"/><stop offset=\"1\" stop-color=\"#555C70\"/></linearGradient><radialGradient id=\"t\" cx=\".4\" cy=\".3\" r=\".9\"><stop offset=\"0\" stop-color=\"#F4F6FA\"/><stop offset=\"1\" stop-color=\"#8E95A8\"/></radialGradient></defs><circle cx=\"256\" cy=\"270\" r=\"122\" fill=\"url(#k)\"/><circle cx=\"256\" cy=\"270\" r=\"102\" fill=\"url(#t)\"/><rect x=\"244\" y=\"172\" width=\"24\" height=\"64\" rx=\"12\" fill=\"#FF8A3D\"/>"), pr(Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.6, ..Glass::default() }, 1.0, 1.0)));
        }
        // F: a speaker with two sliders under it (volume of apps), on teal
        'F' => {
            doc.background = Variants::new(plate([0.30, 0.84, 0.78], [0.04, 0.44, 0.54]));
            layers.push(("speaker".into(), svg("<path d=\"M92 168H152L236 100V300L152 232H92Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"26\" stroke-linejoin=\"round\"/><path d=\"M290 150Q340 200 290 250\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"30\" stroke-linecap=\"round\"/><path d=\"M336 108Q432 200 336 292\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"30\" stroke-linecap=\"round\" opacity=\".7\"/>"), pr(g(0.8, 0.35), 0.95, 1.0)));
            layers.push(("slider 1".into(), svg("<rect x=\"92\" y=\"364\" width=\"328\" height=\"28\" rx=\"14\" fill=\"#FFFFFF\"/>"), pr(g(0.4, 0.5), 0.5, 1.0)));
            layers.push(("slider 2".into(), svg("<rect x=\"92\" y=\"432\" width=\"328\" height=\"28\" rx=\"14\" fill=\"#FFFFFF\"/>"), pr(g(0.4, 0.5), 0.5, 1.0)));
            layers.push(("knobs".into(), svg("<circle cx=\"300\" cy=\"378\" r=\"34\" fill=\"#FFFFFF\"/><circle cx=\"196\" cy=\"446\" r=\"34\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("speaker", "#4FE6D6", 1.0), ("knobs", "#BFF5EE", 1.0)];
        }
        // G: a waveform of bars with one slider knob riding it, on violet
        'G' => {
            doc.background = Variants::new(plate([0.66, 0.46, 1.0], [0.30, 0.12, 0.74]));
            let hs = [90.0, 170.0, 250.0, 330.0, 230.0, 150.0, 80.0];
            for (k, h) in hs.into_iter().enumerate() {
                let x = 62.0 + k as f32 * 58.0;
                layers.push((format!("wave {k}"), svg(&format!("<rect x=\"{x}\" y=\"{}\" width=\"36\" height=\"{h}\" rx=\"18\" fill=\"#FFFFFF\"/>", 256.0 - h / 2.0)), pr(g(0.7, 0.3), if k == 3 { 0.95 } else { 0.7 }, 1.0)));
            }
            layers.push(("rail".into(), svg("<rect x=\"54\" y=\"236\" width=\"404\" height=\"40\" rx=\"20\" fill=\"#FFFFFF\"/>"), pr(g(0.4, 0.5), 0.0, 1.0)));
            dark = vec![("wave 0", "#8B7CFF", 0.8), ("wave 1", "#8B7CFF", 0.9), ("wave 2", "#B6A8FF", 1.0), ("wave 3", "#E2DAFF", 1.0), ("wave 4", "#B6A8FF", 1.0), ("wave 5", "#8B7CFF", 0.9), ("wave 6", "#8B7CFF", 0.8)];
        }
        // H: a ring dial with a lit arc and a round knob, on green
        'H' => {
            doc.background = Variants::new(plate([0.52, 0.90, 0.46], [0.08, 0.58, 0.40]));
            // the track is only what is left to go (a little short of the start, as in Material 3), straight: under the wavy
            // part there is nothing, so no grey shows beside the waves
            let at = |deg: f32| { let a = deg.to_radians(); (256.0 + 170.0 * a.cos(), 256.0 + 170.0 * a.sin()) };
            let ((x1, y1), (x2, y2)) = (at(154.6), at(262.0));
            layers.push(("ring".into(), svg(&format!("<path d=\"M{x1:.1} {y1:.1}A170 170 0 0 1 {x2:.1} {y2:.1}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"40\" stroke-linecap=\"round\"/>")), pr(Glass { shadow_amount: 0.0, ..g(0.5, 0.5) }, 0.4, 1.0)));
            // the lit arc is wavy, as the progress of Material 3: a sine along the circle, flat at both ends
            let (from, to, waves, amp) = (-90.0f32.to_radians(), 154.6f32.to_radians(), 7.0f32, 9.0f32);
            let mut d = String::new();
            for i in 0..=240 {
                let t = i as f32 / 240.0;
                let (a, r) = (from + (to - from) * t, 170.0 + amp * (std::f32::consts::PI * 2.0 * waves * t).sin() * (std::f32::consts::PI * t).sin().sqrt());
                d.push_str(&format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, 256.0 + r * a.cos(), 256.0 + r * a.sin()));
            }
            layers.push(("lit".into(), svg(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"40\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>")), pr(Glass { shadow_amount: 0.0, ..g(0.8, 0.3) }, 0.95, 1.0)));
            layers.push(("knob".into(), svg("<circle cx=\"100\" cy=\"330\" r=\"44\" fill=\"#FFFFFF\"/><circle cx=\"100\" cy=\"330\" r=\"18\" fill=\"#0E7A55\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            layers.push(("note".into(), svg("<circle cx=\"256\" cy=\"256\" r=\"74\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.4), 0.7, 1.0)));
            dark = vec![("lit", "#5BE08A", 1.0), ("knob", "#D8FBE4", 1.0), ("note", "#5BE08A", 0.5)];
        }
        _ => unreachable!(),
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &dark);
    doc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "save") {
        let doc = build(args[3].chars().next().unwrap());
        match icondoc::save_generated(&doc).unwrap() { true => println!("saved"), false => eprintln!("edited since, not overwritten (see icons-proposed/)") }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCDEFGH".into()).chars().collect();
    let n: u32 = std::env::var("SIZE").ok().and_then(|s| s.parse().ok()).unwrap_or(256);
    let looks: Vec<Appearance> = if std::env::var("LOOKS").is_ok() { vec![Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight] } else { vec![Appearance::Default] };
    // one variant, one look: the icon alone, on a transparent background
    if vs.len() == 1 && looks.len() == 1 {
        r.render(&build(vs[0]), looks[0], n).save(&args[1]).unwrap();
        return;
    }
    let (cols, rows) = if looks.len() > 1 { (looks.len() as u32, vs.len() as u32) } else { (4, (vs.len() as u32 + 3) / 4) };
    let mut out = image::RgbaImage::from_pixel(cols * (n + 20) + 20, rows * (n + 20) + 20, image::Rgba([70, 80, 100, 255]));
    for (i, v) in vs.iter().enumerate() {
        let doc = build(*v);
        for (k, look) in looks.iter().enumerate() {
            let (c, row) = if looks.len() > 1 { (k as u32, i as u32) } else { (i as u32 % 4, i as u32 / 4) };
            let img = r.render(&doc, *look, n);
            image::imageops::overlay(&mut out, &img, 20 + c as i64 * (n as i64 + 20), 20 + row as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
