//! Icons for the repositories that had none: the phone window, Link, the phone launcher, the desk widgets, the toolkit,
//! its Qt style, the shared core, the shell and the whole desktop. Each is a white frosted-glass symbol on a coloured
//! squircle, with a dark look of its own colours on black.
//!
//! `repo_icons <sheet.png> [save <split-dir>]`: the sheet shows the default and dark looks of every icon; `save` keeps
//! the documents (never over an existing one) and writes `icon.png` / `icon-dark.png` (256 px) into `<split-dir>/<repo>/`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// a rounded rectangle as path data (to put several in one path)
fn rounded(x: i32, y: i32, w: i32, h: i32, r: i32) -> String {
    format!("M{} {y} H{} A{r} {r} 0 0 1 {} {} V{} A{r} {r} 0 0 1 {} {} H{} A{r} {r} 0 0 1 {x} {} V{} A{r} {r} 0 0 1 {} {y} Z", x + r, x + w - r, x + w, y + r, y + h - r, x + w - r, y + h, x + r, y + h - r, y + r, x + r)
}

fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

/// frosted white glass, as the other program icons have
fn glass(specular: f32, translucency: f32) -> Glass {
    Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() }
}

/// a small detail in the plate's colour: little glass, a soft shadow
fn detail() -> Glass {
    Glass { enabled: true, specular: 0.35, bevel: 0.0, bevel_width: 0.4, shadow_amount: 0.15, ..Glass::default() }
}

struct Icon {
    repo: &'static str,
    top: &'static str,
    bottom: &'static str,
    /// (name, svg body, opacity, glass, colour in the dark look, "" for its own colours)
    layers: Vec<(&'static str, String, f32, Glass, &'static str)>,
}

fn doc_of(icon: &Icon) -> IconDoc {
    let mut doc = IconDoc::new(icon.repo);
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: rgb(icon.top),
        bottom: rgb(icon.bottom),
        glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, ..Glass::default() },
    });
    for (name, body, op, g, _) in &icon.layers {
        let id = doc.next_id;
        doc.next_id += 1;
        let props = Props { glass: *g, opacity: *op, ..Props::default() };
        doc.nodes.push(Node { id, name: (*name).into(), kind: Kind::Layer(Layer { svg: (svg(body)).into(), props: Variants::new(props) }) });
    }
    // the dark look: the icon's own colours on a black plate
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for (n, (_, _, _, _, dark)) in doc.nodes.iter_mut().zip(&icon.layers) {
        // ("" keeps the layer's own colours: an override recolours only the first shape of a layer)
        if dark.is_empty() {
            continue;
        }
        let new = Props { fill: Some(rgb(dark)), opacity: 1.0, ..n.props().default };
        n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
    }
    doc
}

fn icons() -> Vec<Icon> {
    let w = "#FFFFFF";
    vec![
        // the phone's screen as a window on the desktop
        Icon {
            repo: "memrium-phone",
            top: "#34D9B4",
            bottom: "#0B947A",
            layers: vec![
                ("stand", format!("<rect x='196' y='318' width='64' height='54' fill='{w}'/><rect x='136' y='362' width='184' height='30' rx='15' fill='{w}'/>"), 0.7, glass(0.4, 0.3), "#0E9E83"),
                ("monitor", format!("<rect x='40' y='92' width='376' height='240' rx='34' fill='{w}'/>"), 0.72, glass(0.7, 0.35), "#16C29F"),
                ("phone in the window", "<rect x='120' y='122' width='92' height='180' rx='20' fill='#0E9E83'/><rect x='134' y='140' width='64' height='130' rx='10' fill='#5CE6C8'/>".into(), 0.9, detail(), ""),
                ("phone", format!("<rect x='296' y='176' width='172' height='292' rx='40' fill='{w}'/>"), 0.97, glass(0.8, 0.2), "#4CF0CC"),
                ("phone screen", "<rect x='318' y='208' width='128' height='228' rx='22' fill='#0E9E83'/>".into(), 0.95, detail(), "#0B5A4B"),
            ],
        },
        // two links of a chain: the phone and the computer joined
        Icon {
            repo: "memrium-link",
            top: "#7584FF",
            bottom: "#3540D2",
            layers: vec![
                ("link one", format!("<rect x='58' y='178' width='250' height='156' rx='78' fill='none' stroke='{w}' stroke-width='54' transform='rotate(-38 183 256)'/>"), 0.8, glass(0.7, 0.35), "#6B78FF"),
                ("link two", format!("<rect x='204' y='178' width='250' height='156' rx='78' fill='none' stroke='{w}' stroke-width='54' transform='rotate(-38 329 256)'/>"), 0.97, glass(0.8, 0.25), "#A9B2FF"),
            ],
        },
        // the phone launcher: a phone with its programs and dock
        Icon {
            repo: "memrium-mobile",
            top: "#FFAA40",
            bottom: "#F0621B",
            layers: vec![
                ("phone", format!("<rect x='132' y='28' width='248' height='456' rx='56' fill='{w}'/>"), 0.95, glass(0.8, 0.25), "#FFB461"),
                ("screen", "<rect x='152' y='56' width='208' height='400' rx='38' fill='#E85A12'/>".into(), 0.92, detail(), "#2A1206"),
                ("programs", {
                    let mut s = String::new();
                    for row in 0..4 {
                        for col in 0..3 {
                            s += &format!("<rect x='{}' y='{}' width='46' height='46' rx='14' fill='#FFFFFF'/>", 176 + col * 60, 92 + row * 62);
                        }
                    }
                    s
                }, 0.92, glass(0.6, 0.25), ""),
                ("dock", "<rect x='170' y='380' width='172' height='52' rx='22' fill='#FFFFFF'/>".into(), 0.5, glass(0.5, 0.4), ""),
            ],
        },
        // widgets on the desk: a clock, the weather, a chart
        Icon {
            repo: "memrium-widgets",
            top: "#A2E352",
            bottom: "#43A81C",
            layers: vec![
                ("clock", format!("<rect x='64' y='64' width='180' height='180' rx='44' fill='{w}'/>"), 0.95, glass(0.8, 0.25), "#2F7A17"),
                // (one path each, so the dark look can recolour the whole detail: it recolours a layer's first shape)
                ("clock hands", "<path d='M154 96 A58 58 0 1 1 153.9 96 Z M154 154 V114 M154 154 L184 170' fill='none' stroke='#4DB321' stroke-width='14' stroke-linecap='round' stroke-linejoin='round'/>".into(), 0.95, detail(), "#D2F7A6"),
                ("weather", format!("<rect x='268' y='64' width='180' height='180' rx='44' fill='{w}'/>"), 0.78, glass(0.7, 0.35), "#245F12"),
                ("sun", "<circle cx='358' cy='154' r='42' fill='#FFC23A'/>".into(), 0.95, detail(), "#FFD45E"),
                ("chart", format!("<rect x='64' y='268' width='384' height='180' rx='44' fill='{w}'/>"), 0.86, glass(0.75, 0.3), "#2A6C15"),
                ("bars", format!("<path d='{}' fill='#4DB321'/>", [(120, 350, 56), (190, 318, 88), (260, 300, 106), (330, 336, 70)].iter().map(|&(x, y, h)| rounded(x, y, 40, h, 12)).collect::<String>()), 0.95, detail(), "#D2F7A6"),
            ],
        },
        // the toolkit: a panel of controls (a switch, a button, a slider)
        Icon {
            repo: "chebrium",
            top: "#9277FF",
            bottom: "#5536DC",
            layers: vec![
                ("panel", format!("<rect x='48' y='84' width='416' height='344' rx='56' fill='{w}'/>"), 0.5, glass(0.6, 0.45), "#4A35B8"),
                ("switch", format!("<rect x='96' y='140' width='166' height='86' rx='43' fill='{w}'/>"), 0.97, glass(0.8, 0.2), "#B3A2FF"),
                ("switch knob", "<circle cx='219' cy='183' r='32' fill='#6545E6'/>".into(), 0.95, detail(), "#F2EEFF"),
                ("button", format!("<rect x='290' y='140' width='126' height='86' rx='28' fill='{w}'/>"), 0.82, glass(0.7, 0.3), "#8A72FF"),
                ("slider", format!("<rect x='96' y='300' width='320' height='22' rx='11' fill='{w}'/>"), 0.85, glass(0.5, 0.3), "#8A72FF"),
                ("slider knob", format!("<circle cx='300' cy='311' r='40' fill='{w}'/>"), 0.98, glass(0.9, 0.2), "#D6CCFF"),
            ],
        },
        // the Qt style: a window painted by a brush
        Icon {
            repo: "chebrium-qtstyle",
            top: "#52DB6E",
            bottom: "#189B3A",
            layers: vec![
                ("window", format!("<rect x='44' y='132' width='320' height='280' rx='44' fill='{w}'/>"), 0.62, glass(0.6, 0.4), "#1FA244"),
                ("window lines", "<rect x='88' y='200' width='180' height='28' rx='14' fill='#1FA244'/><rect x='88' y='256' width='232' height='28' rx='14' fill='#1FA244'/><rect x='88' y='312' width='140' height='28' rx='14' fill='#1FA244'/>".into(), 0.8, detail(), ""),
                // the brush drawn upright on its axis (x 367) and turned as one, so its parts stay in line
                ("brush handle", format!("<rect x='339' y='22' width='56' height='214' rx='28' fill='{w}' transform='rotate(38 367 149)'/>"), 0.97, glass(0.8, 0.2), "#7CEB92"),
                ("brush ferrule", "<rect x='333' y='218' width='68' height='46' rx='10' fill='#DDE3EA' transform='rotate(38 367 149)'/><rect x='333' y='232' width='68' height='8' fill='#AEB7C2' transform='rotate(38 367 149)'/>".into(), 0.98, detail(), ""),
                ("brush tip", "<path d='M336 260 H398 C 404 300 392 336 367 384 C 342 336 330 300 336 260 Z' fill='#FFD447' transform='rotate(38 367 149)'/>".into(), 0.98, detail(), "#FFD447"),
            ],
        },
        // what the programs share: three layers of one stack
        Icon {
            repo: "memrium-core",
            top: "#7A93B8",
            bottom: "#344868",
            layers: {
                let slab = |cy: i32| {
                    format!(
                        "<polygon points='80,{a} 256,{b} 256,{c} 80,{d}' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='18' stroke-linejoin='round' opacity='0.7'/><polygon points='256,{b} 432,{a} 432,{d} 256,{c}' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='18' stroke-linejoin='round' opacity='0.85'/><polygon points='256,{t} 432,{a} 256,{b} 80,{a}' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='18' stroke-linejoin='round'/>",
                        t = cy - 96,
                        a = cy,
                        b = cy + 96,
                        c = cy + 128,
                        d = cy + 32
                    )
                };
                vec![
                    ("bottom layer", slab(318), 0.55, glass(0.5, 0.45), ""),
                    ("middle layer", slab(228), 0.75, glass(0.65, 0.35), ""),
                    ("top layer", slab(138), 0.97, glass(0.85, 0.2), ""),
                ]
            },
        },
        // the shell: an M of jelly glass
        Icon {
            repo: "memrium",
            top: "#FF7DB9",
            bottom: "#EC3F8C",
            layers: vec![
                ("M", format!("<path d='M112 396 V132 L256 300 L400 132 V396' fill='none' stroke='{w}' stroke-width='78' stroke-linecap='round' stroke-linejoin='round'/>"), 0.97, glass(0.85, 0.25), "#FF6FB0"),
            ],
        },
        // extensions: a piece of a puzzle, with two knobs and two sockets
        Icon {
            repo: "memrium-plugins",
            top: "#52C8FF",
            bottom: "#0A6FEE",
            layers: vec![
                ("piece", format!("<path transform='translate(256 256) scale(1.2) translate(-252 -258)' d='M125 176 H186 A46 46 0 1 1 246 176 H302 A34 34 0 0 1 336 210 V266 A46 46 0 1 1 336 326 V382 A34 34 0 0 1 302 416 H246 A46 46 0 1 0 186 416 H130 A34 34 0 0 1 96 382 V326 A46 46 0 1 0 96 266 V210 A34 34 0 0 1 130 176 Z' fill='{w}'/>"), 0.96, glass(0.85, 0.25), "#46B4FF"),
            ],
        },
        // the whole desktop: a screen with a window and the dock
        Icon {
            repo: "memrium-desktop",
            top: "#FF7DB9",
            bottom: "#EC3F8C",
            layers: vec![
                ("stand", format!("<rect x='222' y='356' width='68' height='52' fill='{w}'/><rect x='150' y='398' width='212' height='32' rx='16' fill='{w}'/>"), 0.72, glass(0.4, 0.3), "#D9468E"),
                ("screen", format!("<rect x='40' y='74' width='432' height='292' rx='38' fill='{w}'/>"), 0.6, glass(0.65, 0.4), "#B8357A"),
                ("window", format!("<rect x='84' y='112' width='224' height='158' rx='22' fill='{w}'/>"), 0.95, glass(0.8, 0.2), "#FFB8D9"),
                ("small M", "<path d='M146 236 V156 L196 212 L246 156 V236' fill='none' stroke='#E53F8B' stroke-width='22' stroke-linecap='round' stroke-linejoin='round'/>".into(), 0.95, detail(), "#6A1240"),
                ("dock", format!("<rect x='156' y='298' width='200' height='44' rx='22' fill='{w}'/>"), 0.97, glass(0.8, 0.2), "#FF8CC6"),
                ("dock icons", "<circle cx='196' cy='320' r='12' fill='#FF4F9A'/><circle cx='236' cy='320' r='12' fill='#FF8A3D'/><circle cx='276' cy='320' r='12' fill='#4F8CFF'/><circle cx='316' cy='320' r='12' fill='#34C98B'/>".into(), 0.95, detail(), ""),
            ],
        },
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let save = args.get(2).is_some_and(|a| a == "save");
    let mut r = Renderer::new();
    r.tune = load_tune();
    let all = icons();
    let n = 256u32;
    let pad = 24i64;
    let mut sheet = image::RgbaImage::from_pixel((n as i64 + pad) as u32 * all.len() as u32 + pad as u32, (n as i64 + pad) as u32 * 2 + pad as u32, image::Rgba([132, 134, 140, 255]));
    for (k, icon) in all.iter().enumerate() {
        let doc = doc_of(icon);
        let light = r.render(&doc, Appearance::Default, n);
        let dark = r.render(&doc, Appearance::Dark, n);
        let x = pad + k as i64 * (n as i64 + pad);
        image::imageops::overlay(&mut sheet, &light, x, pad);
        image::imageops::overlay(&mut sheet, &dark, x, pad * 2 + n as i64);
        if save {
            let dir = format!("{}/{}", args[3], icon.repo);
            std::fs::create_dir_all(&dir).unwrap();
            light.save(format!("{dir}/icon.png")).unwrap();
            dark.save(format!("{dir}/icon-dark.png")).unwrap();
            let path = icondoc::doc_path(icon.repo);
            if path.exists() {
                println!("{} kept: a document of that name is there", icon.repo);
            } else {
                icondoc::save(&path, &doc).unwrap();
                println!("{} saved", icon.repo);
            }
        }
    }
    sheet.save(&args[1]).unwrap();
}
