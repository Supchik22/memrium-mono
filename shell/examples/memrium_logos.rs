//! Variants of the Memrium logo on its pink plate, for choosing one: `memrium_logos <sheet.png> [ONLY=k] [save]`.
//! The sheet is numbered left to right, the default look above the dark one; `save` (with ONLY) keeps the chosen
//! one as the document `memrium` (the one there is moved to icons-backup first).
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{GlassTune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn glass(specular: f32, translucency: f32) -> Glass {
    Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() }
}

fn detail() -> Glass {
    Glass { enabled: true, specular: 0.35, bevel: 0.0, bevel_width: 0.4, shadow_amount: 0.15, ..Glass::default() }
}

const PINK: &str = "#EC3F8C";
const W: &str = "#FFFFFF";

/// (name, svg body, opacity, glass, colour in the dark look or "" for its own)
type L = (&'static str, String, f32, Glass, &'static str);

fn doc_of(layers: &[L]) -> IconDoc {
    let mut doc = IconDoc::new("memrium");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: rgb("#FF7DB9"),
        bottom: rgb("#EC3F8C"),
        glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() },
    });
    for (name, body, op, g, _) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        let props = Props { glass: *g, opacity: *op, ..Props::default() };
        doc.nodes.push(Node { id, name: (*name).into(), kind: Kind::Layer(Layer { svg: svg(body), props: Variants::new(props) }) });
    }
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for (n, (_, _, _, _, dark)) in doc.nodes.iter_mut().zip(layers) {
        if dark.is_empty() {
            continue;
        }
        let new = Props { fill: Some(rgb(dark)), opacity: 1.0, ..n.props().default };
        n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
    }
    doc
}

fn stroke(d: &str, colour: &str, width: u32) -> String {
    format!("<path d='{d}' fill='none' stroke='{colour}' stroke-width='{width}' stroke-linecap='round' stroke-linejoin='round'/>")
}

fn variants() -> Vec<(&'static str, Vec<L>)> {
    let m = "M112 396 V132 L256 300 L400 132 V396";
    vec![
        // 1: the M as it is now
        ("the M", vec![("M", stroke(m, W, 78), 0.97, glass(0.85, 0.25), "#FF6FB0")]),
        // 2: a lowercase m of soft arches, like jelly
        ("jelly m", vec![("m", stroke("M108 404 V246 A74 74 0 0 1 256 246 V404 M256 246 A74 74 0 0 1 404 246 V404", W, 74), 0.97, glass(0.85, 0.25), "#FF6FB0")]),
        // 3: a drop of glass with an M in it
        ("drop", vec![
            ("drop", format!("<path d='M256 42 C 330 150 430 232 430 326 A174 174 0 0 1 82 326 C 82 232 182 150 256 42 Z' fill='{W}'/>"), 0.92, glass(0.85, 0.3), "#FF6FB0"),
            ("M", stroke("M186 396 V292 L256 362 L326 292 V396", PINK, 34), 0.95, detail(), "#3A0A22"),
        ]),
        // 4: windows stacked, back to front
        ("stack", vec![
            ("back", format!("<rect x='60' y='60' width='262' height='262' rx='72' fill='{W}'/>"), 0.42, glass(0.6, 0.45), "#8A2253"),
            ("middle", format!("<rect x='125' y='125' width='262' height='262' rx='72' fill='{W}'/>"), 0.66, glass(0.7, 0.35), "#C23A7C"),
            ("front", format!("<rect x='190' y='190' width='262' height='262' rx='72' fill='{W}'/>"), 0.97, glass(0.85, 0.2), "#FF7DB9"),
        ]),
        // 5: a loop without end: what is kept (memory)
        ("loop", vec![
            ("left loop", stroke("M256 256 C 200 168 84 168 84 256 C 84 344 200 344 256 256", W, 60), 0.62, glass(0.7, 0.4), "#B0306E"),
            ("right loop", stroke("M256 256 C 312 168 428 168 428 256 C 428 344 312 344 256 256", W, 60), 0.97, glass(0.85, 0.25), "#FF7DB9"),
        ]),
        // 6: a cut gem (an element, -ium)
        ("gem", vec![
            ("pavilion", format!("<polygon points='76,196 436,196 256,440' fill='{W}' stroke='{W}' stroke-width='16' stroke-linejoin='round'/>"), 0.72, glass(0.7, 0.35), "#C23A7C"),
            ("crown", format!("<polygon points='166,84 346,84 436,196 76,196' fill='{W}' stroke='{W}' stroke-width='16' stroke-linejoin='round'/>"), 0.97, glass(0.9, 0.2), "#FF8CC6"),
            ("facets", stroke("M166 84 L212 196 L256 84 L300 196 L346 84 M212 196 L256 440 L300 196", PINK, 10), 0.6, detail(), "#3A0A22"),
        ]),
        // 7: four petals of glass
        ("petals", (0..4)
            .map(|k| {
                let names = ["petal 1", "petal 2", "petal 3", "petal 4"];
                let darks = ["#8A2253", "#B0306E", "#D9468E", "#FF7DB9"];
                (names[k], format!("<ellipse cx='256' cy='256' rx='76' ry='184' fill='{W}' transform='rotate({} 256 256)'/>", k * 45), 0.45 + 0.17 * k as f32, glass(0.75, 0.35), darks[k])
            })
            .collect()),
        // 8: the M in a ring
        ("ring", vec![
            ("ring", format!("<circle cx='256' cy='256' r='186' fill='none' stroke='{W}' stroke-width='38'/>"), 0.6, glass(0.7, 0.35), "#C23A7C"),
            ("M", stroke("M162 344 V176 L256 286 L350 176 V344", W, 56), 0.97, glass(0.85, 0.25), "#FF7DB9"),
        ]),
        // 9: two Ms, one behind the other: glass in depth
        ("echo", vec![
            ("M behind", stroke("M90 372 V120 L222 276 L354 120 V372", W, 64), 0.45, glass(0.6, 0.45), "#9C2A62"),
            ("M", stroke("M158 420 V168 L290 324 L422 168 V420", W, 64), 0.97, glass(0.85, 0.25), "#FF7DB9"),
        ]),
        // 10: bubbles of jelly
        ("bubbles", vec![
            ("big", format!("<circle cx='214' cy='300' r='146' fill='{W}'/>"), 0.85, glass(0.85, 0.35), "#E8509A"),
            ("middle", format!("<circle cx='352' cy='176' r='88' fill='{W}'/>"), 0.95, glass(0.9, 0.25), "#FF8CC6"),
            ("small", format!("<circle cx='372' cy='362' r='50' fill='{W}'/>"), 0.7, glass(0.8, 0.4), "#B0306E"),
        ]),
        // 11: a white tile with the M cut in pink
        ("badge", vec![
            ("tile", format!("<rect x='70' y='70' width='372' height='372' rx='104' fill='{W}'/>"), 0.96, glass(0.85, 0.2), "#FF7DB9"),
            ("M", stroke("M158 350 V170 L256 284 L354 170 V350", PINK, 54), 0.95, detail(), "#3A0A22"),
        ]),
        // 12: a planet with a ring (an element of its own, -ium)
        ("planet", vec![
            ("ring behind", stroke("M72 330 C 40 270 220 180 380 160 C 470 150 480 190 440 222", W, 24), 0.55, glass(0.6, 0.4), "#9C2A62"),
            ("planet", format!("<circle cx='256' cy='256' r='136' fill='{W}'/>"), 0.95, glass(0.9, 0.3), "#FF7DB9"),
            ("ring before", stroke("M440 222 C 400 262 300 312 200 340 C 120 362 84 352 72 330", W, 24), 0.85, glass(0.75, 0.3), "#E8509A"),
        ]),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let only: Option<usize> = std::env::var("ONLY").ok().and_then(|v| v.parse().ok());
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let all: Vec<_> = variants().into_iter().enumerate().filter(|(k, _)| only.is_none_or(|o| o == k + 1)).collect();
    let n = 256u32;
    let pad = 24i64;
    let cols = all.len().min(6) as i64;
    let rows = (all.len() as i64 + cols - 1) / cols;
    let cell = n as i64 + pad;
    let mut sheet = image::RgbaImage::from_pixel((cell * cols + pad) as u32, ((2 * n as i64 + pad * 3) * rows) as u32, image::Rgba([132, 134, 140, 255]));
    for (j, (k, (name, layers))) in all.iter().enumerate() {
        let doc = doc_of(layers);
        let x = pad + (j as i64 % cols) * cell;
        let y = (j as i64 / cols) * (2 * n as i64 + pad * 3);
        image::imageops::overlay(&mut sheet, &r.render(&doc, Appearance::Default, n), x, y + pad);
        image::imageops::overlay(&mut sheet, &r.render(&doc, Appearance::Dark, n), x, y + pad * 2 + n as i64);
        println!("{}: {name}", k + 1);
        if only.is_some() && args.get(2).is_some_and(|a| a == "save") {
            let path = icondoc::doc_path("memrium");
            if path.exists() {
                let backup = dirs_backup().join(format!("memrium.memicon.before-logo-{}", k + 1));
                std::fs::rename(&path, backup).unwrap();
            }
            icondoc::save(&path, &doc).unwrap();
            println!("saved as memrium");
        }
    }
    sheet.save(&args[1]).unwrap();
}

fn dirs_backup() -> std::path::PathBuf {
    let p = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/memrium/icons-backup");
    std::fs::create_dir_all(&p).unwrap();
    p
}
