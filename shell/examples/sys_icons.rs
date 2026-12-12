//! The "system" icons of Papirus (preferences-system-*, system-*): each original next to its restyled version.
//! `sys_icons <prefix> [save]` writes `<prefix>-1.png`, `<prefix>-2.png` (originals on the left, Default and Dark of the restyle on the
//! right) and prints the numbers. With `save` it saves the documents (aliases of one original get the same drawing under their name).
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{effective_props, set_background, set_node_props, GlassTune, Renderer};
use memrium_de::{apps, svgedit};

include!("assets/improve_kit.rs");


const NAMES: &str = "preferences-system-bluetooth preferences-system-brightness-lock preferences-system-network preferences-system-notifications \
preferences-system-notifications-rtl preferences-system-parental-controls preferences-system-power preferences-system-privacy \
preferences-system-privacy-housekeeping preferences-system-search preferences-system-services preferences-system-session \
preferences-system-sharing preferences-system-splash preferences-system-tabbox preferences-system-time preferences-system-users \
preferences-system-windows preferences-system-windows-effect-flipswitch system-config-date system-config-display \
system-config-keyboard system-config-printer system-config-samba system-error system-help system-hibernate system-installer \
system-keyboard-mx system-lock-screen system-log-out system-reboot system-save-session system-shut-down system-software-install \
system-software-update system-suspend system-suspend-hibernate system-switch-user systemtray x-system-software-sources \
xfce-system-lock xfce4-system-lock";

struct Entry {
    names: Vec<String>,
    svg: String,
    doc: IconDoc,
    kind: &'static str,
}


/// What one layer of an imported icon covers (as iconstyle measures it).
struct Cover { id: u32, share: f32, colour: [f32; 3], solid: f32, bounds: [u32; 4], fill: f32, middle: bool }

const N: u32 = 64;

fn measure(doc: &IconDoc, r: &mut Renderer) -> Vec<Cover> {
    let mut out = Vec::new();
    for node in doc.layers() {
        let Kind::Layer(layer) = &node.kind else { continue };
        let p = effective_props(node, Appearance::Default);
        let img = r.raster(layer, &p, doc, Appearance::Default, N);
        let (mut area, mut solid, mut sum) = (0.0f32, 0.0f32, [0.0f32; 3]);
        let mut bounds = [N, N, 0u32, 0u32];
        for (x, y, px) in img.enumerate_pixels() {
            let a = px[3] as f32 / 255.0;
            if a > 0.08 {
                area += 1.0;
                solid += a;
                for k in 0..3 { sum[k] += px[k] as f32 / 255.0; }
                bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
            }
        }
        if area < 1.0 { continue; }
        let (w, h) = ((bounds[2] - bounds[0] + 1) as f32, (bounds[3] - bounds[1] + 1) as f32);
        let (mx, my) = ((bounds[0] + bounds[2]) / 2, (bounds[1] + bounds[3]) / 2);
        out.push(Cover { id: node.id, share: area / (N * N) as f32, colour: sum.map(|v| v / area), solid: solid / area, bounds, fill: area / (w * h), middle: img.get_pixel(mx.min(N - 1), my.min(N - 1))[3] > 128 });
    }
    out
}

fn lum(c: [f32; 3]) -> f32 { 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] }
fn sat(c: [f32; 3]) -> f32 { c.iter().cloned().fold(0.0f32, f32::max) - c.iter().cloned().fold(1.0f32, f32::min) }
fn mix(c: [f32; 3], to: f32, k: f32) -> [f32; 3] { c.map(|v| v + (to - v) * k) }
fn hex(h: &str) -> [f32; 3] { rgb(h) }

/// What becomes of the icon's biggest shape (its own tile or disc).
#[derive(Clone, Copy, PartialEq)]
enum Body { /// a disc stays as a frosted pane, a tile is taken out
    Auto, Pane, Remove, /// stays as it is, with the rest
    Keep }

/// How the shapes on it are painted.
#[derive(Clone, Copy, PartialEq)]
enum Mark { /// white ones as white glass, the others in their colours
    Auto, /// all white
    White }

#[derive(Clone, Copy)]
struct Spec { plate: Option<(&'static str, &'static str)>, body: Body, mark: Mark, scale: Option<f32> }

const WHITE: (&str, &str) = ("#FDFDFD", "#E4E6E4");

fn spec(name: &str) -> Spec {
    let d = Spec { plate: None, body: Body::Auto, mark: Mark::Auto, scale: None };
    let keep = |plate: (&'static str, &'static str), scale: f32| Spec { plate: Some(plate), body: Body::Keep, scale: Some(scale), ..d };
    match name {
        "preferences-system-bluetooth" => Spec { plate: Some(("#58A4FF", "#2160E6")), ..d },
        "preferences-system-network" => Spec { plate: Some(("#93A9C0", "#566C84")), body: Body::Remove, ..d },
        "preferences-system-notifications" | "preferences-system-notifications-rtl" => keep(WHITE, 1.0),
        "preferences-system-privacy-housekeeping" => keep(("#7FCBFF", "#3A98E8"), 1.2),
        "preferences-system-windows" => keep(("#8F9BFF", "#4F5BE6"), 1.0),
        "system-config-display" => keep(WHITE, 1.05),
        "system-config-printer" => keep(("#6FB7FF", "#2A7BE0"), 1.0),
        "system-installer" => keep(("#63C46A", "#2F8C3E"), 1.05),
        "system-software-install" => keep(WHITE, 1.1),
        "system-software-update" => keep(("#59606E", "#2B303B"), 1.0),
        "system-help" => keep(("#57C7FA", "#0A86D2"), 1.0),
        "xfce-system-lock" => keep(WHITE, 1.05),
        _ => d,
    }
}

/// The restyle: the biggest shape (the icon's own tile or disc) gives its colour to the plate, the rest is drawn big in glass.
fn vibe(name: &str, svg: &str, sp: Spec) -> Option<(IconDoc, &'static str)> {
    let mut doc = memrium_de::iconrender::import_svg(name, svg).ok()?;
    let mut r = Renderer::new();
    let covers = measure(&doc, &mut r);
    // shadows and highlights drawn in the icon: faint
    for c in covers.iter().filter(|c| c.solid < 0.4) {
        doc.remove(c.id);
    }
    let live: Vec<&Cover> = covers.iter().filter(|c| c.solid >= 0.4).collect();
    let big = live.iter().filter(|c| c.share > 0.30 && c.solid > 0.7 && c.middle).max_by(|a, b| a.share.partial_cmp(&b.share).unwrap()).copied();
    let body = match (sp.body, big) {
        (Body::Keep, _) | (_, None) => None,
        (Body::Auto, Some(b)) => Some((b, if b.fill < 0.86 { Body::Pane } else { Body::Remove })),
        (m, Some(b)) => Some((b, m)),
    };
    let mut kind = "art";
    let plate_colour = match (sp.plate, body) {
        (Some((a, b)), _) => Some((hex(a), hex(b))),
        (None, Some((b, _))) => {
            let c = b.colour;
            Some(if lum(c) > 0.9 { (hex(WHITE.0), hex(WHITE.1)) } else { (mix(c, 1.0, 0.16), c.map(|v| v * 0.86)) })
        }
        _ => Some((hex(WHITE.0), hex(WHITE.1))),
    };
    let (top, bottom) = plate_colour.unwrap();
    let white_plate = lum(top) > 0.9;
    let accent = mix(bottom, 1.0, 0.25);
    set_background(&mut doc, Appearance::Default, Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: if white_plate { 1.0 } else { 0.5 }, shadow_amount: if white_plate { 0.4 } else { 0.35 }, ..Glass::default() } });
    doc.background.set(Appearance::Dark, Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default }, &|_, d| *d);

    let mut pane_id = None;
    if let Some((b, how)) = body {
        kind = if how == Body::Pane { "pane" } else { "tile" };
        match how {
            Body::Pane => {
                pane_id = Some(b.id);
                if let Some(n) = doc.find_mut(b.id) {
                    n.props_mut().default = Props { fill: Some([1.0, 1.0, 1.0]), opacity: 0.24, glass: glass(0.9, 0.4, 0.35), ..Props::default() };
                }
            }
            _ => { doc.remove(b.id); }
        }
    }
    let rest: Vec<&Cover> = live.iter().filter(|c| body.map_or(true, |(b, _)| b.id != c.id)).copied().collect();
    let (mut x0, mut y0, mut x1, mut y1) = (N, N, 0, 0);
    for c in &rest {
        x0 = x0.min(c.bounds[0]); y0 = y0.min(c.bounds[1]); x1 = x1.max(c.bounds[2]); y1 = y1.max(c.bounds[3]);
    }
    let (w, h) = ((x1.saturating_sub(x0) + 1) as f32 / N as f32, (y1.saturating_sub(y0) + 1) as f32 / N as f32);
    let target = if kind == "pane" { 0.62 } else if kind == "tile" { 0.7 } else { 0.78 };
    let scale = sp.scale.unwrap_or_else(|| (target / w.max(h).max(0.1)).clamp(0.9, 1.7));
    let centre = [((x0 + x1) as f32 / 2.0 + 0.5) / N as f32, ((y0 + y1) as f32 / 2.0 + 0.5) / N as f32];
    let offset = [-(centre[0] - 0.5) * scale, -(centre[1] - 0.5) * scale];
    let many = rest.len() > 5;
    let mut dark: Vec<(u32, [f32; 3])> = Vec::new();
    for c in &rest {
        let white = lum(c.colour) > 0.8 && sat(c.colour) < 0.2;
        let white_glass = white || sp.mark == Mark::White;
        if let Some(n) = doc.find_mut(c.id) {
            let g = if white_glass { glass(0.9, 0.12, 0.35) } else if many { flat() } else { glass(0.6, 0.0, 0.25) };
            n.props_mut().default = Props { fill: (sp.mark == Mark::White).then_some([1.0, 1.0, 1.0]), opacity: if white_glass { 0.97 } else { 1.0 }, scale, offset, glass: g, ..Props::default() };
            if white_glass && !white_plate { dark.push((c.id, accent)); }
        }
    }
    for (id, col) in dark {
        if let Some(n) = doc.find_mut(id) {
            let new = Props { fill: Some(col), ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
    if let Some(id) = pane_id {
        if let Some(n) = doc.find_mut(id) {
            let new = Props { fill: Some(bottom), opacity: 1.0, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
    plain_tinted(&mut doc);
    let _ = (Layer { svg: String::new(), props: Variants::new(Props::default()) }, set_node_props as fn(&mut Node, Appearance, Props));
    Some((doc, kind))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let index = apps::IconIndex::build_pack("Papirus");
    let mut entries: Vec<Entry> = Vec::new();
    let mut keys: Vec<std::path::PathBuf> = Vec::new();
    for name in NAMES.split_whitespace() {
        let Some(path) = index.find(name, 128).filter(|p| p.extension().is_some_and(|e| e == "svg")) else { eprintln!("{name}: no svg"); continue };
        let real = std::fs::canonicalize(&path).unwrap_or(path.clone());
        if let Some(i) = keys.iter().position(|k| *k == real) {
            entries[i].names.push(name.to_string());
            continue;
        }
        let svg = std::fs::read_to_string(&path).unwrap();
        let clock = (name == "preferences-system-time").then(|| icondoc::saved_docs().into_iter().find(|d| d.name == "accessories-clock")).flatten();
        let Some((doc, kind)) = clock.map(|d| (d, "clock")).or_else(|| vibe(name, &svg, spec(name))) else { eprintln!("{name}: nothing to draw"); continue };
        keys.push(real);
        entries.push(Entry { names: vec![name.to_string()], svg, doc, kind });
    }
    for (i, e) in entries.iter().enumerate() {
        println!("{:2} {:?} {}", i + 1, e.kind, e.names.join(", "));
    }
    if args.get(2).is_some_and(|a| a == "save") {
        for e in &entries {
            for name in &e.names {
                let mut d = e.doc.clone();
                d.name = name.clone();
                match icondoc::save_generated(&d).unwrap() { true => println!("saved {name}"), false => eprintln!("{name}: edited since, not overwritten") }
            }
        }
    }
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let bg = image::Rgba([70, 80, 100, 255]);
    let per = 20usize;
    for (sheet, chunk) in entries.chunks(per).enumerate() {
        let (cols, cw, ch) = (5usize, 64 + 128 + 128 + 30, 128 + 14);
        let rows = (chunk.len() + cols - 1) / cols;
        let mut out = image::RgbaImage::from_pixel((cols * cw + 10) as u32, (rows * ch + 10) as u32, bg);
        for (i, e) in chunk.iter().enumerate() {
            let (x, y) = (10 + (i % cols) * cw, 10 + (i / cols) * ch);
            if let Some(img) = svgedit::rasterize(&e.svg, 64) {
                image::imageops::overlay(&mut out, &img, x as i64, (y + 32) as i64);
            }
            image::imageops::overlay(&mut out, &r.render(&e.doc, Appearance::Default, 128), (x + 74) as i64, y as i64);
            image::imageops::overlay(&mut out, &r.render(&e.doc, Appearance::Dark, 128), (x + 74 + 134) as i64, y as i64);
        }
        out.save(format!("{}-{}.png", args[1], sheet + 1)).unwrap();
    }
}
