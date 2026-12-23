//! Draws the icons of the things in Files: folders (in several colours, and the home folders with a mark pressed into
//! the front), archives and files. They have no plate: the object itself is the icon, as Finder draws it.
//! `kind_icons <sheet.png> [save]` writes a sheet (light row in the Default look, dark row in the Dark look); `save`
//! keeps every icon as a document (`icondoc::save_generated`, the user's own edits are not overwritten).
use memrium_de::icondoc::{self, Appearance, Background, Glass, IconContext, IconDoc, Kind, Layer, Node, Props, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

// types drawn as things of their own (a printer for a log, a key for `.env`)
#[path = "file_objects.rs"]
#[allow(dead_code)]
mod file_objects;
#[path = "app_files.rs"]
#[allow(dead_code)]
mod app_files;
#[path = "godot_icons.rs"]
#[allow(dead_code)]
mod godot_icons;

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn grad(id: &str, top: &str, bottom: &str) -> String {
    format!("<defs><linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{top}\"/><stop offset=\"1\" stop-color=\"{bottom}\"/></linearGradient></defs>")
}

fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn hex(c: [f32; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", (c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8)
}

/// `c` mixed towards white (t > 0) or black (t < 0)
fn shade(h: &str, t: f32) -> String {
    let c = rgb(h);
    let to = if t > 0.0 { 1.0 } else { 0.0 };
    let t = t.abs();
    hex([c[0] + (to - c[0]) * t, c[1] + (to - c[1]) * t, c[2] + (to - c[2]) * t])
}

/// The inner elements of a Lucide icon (24x24 strokes), placed in a box of `size` at (`x`, `y`) in `colour`.
fn lucide(name: &str, x: f32, y: f32, size: f32, colour: &str, width: f32) -> String {
    let path = format!("{}/../chebrium/assets/lucide-all/{name}.svg", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no lucide icon {name}"));
    let start = text.find("<svg").unwrap();
    let open_end = start + text[start..].find('>').unwrap() + 1;
    let close = text.rfind("</svg>").unwrap();
    let inner = &text[open_end..close];
    let s = size / 24.0;
    format!("<g transform=\"translate({x} {y}) scale({s})\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{inner}</g>")
}

struct Doc(IconDoc);

impl Doc {
    fn new(name: &str, context: IconContext) -> Doc {
        let mut d = IconDoc::new(name);
        d.context = context;
        d.margin = 0.0;
        d.background = Variants::new(Background::default());
        Doc(d)
    }
    fn layer(&mut self, name: &str, body: String, props: Props) -> &mut Doc {
        let id = self.0.next_id;
        self.0.next_id += 1;
        self.0.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (svg(&body)).into(), props: Variants::new(props) }) });
        self
    }
    /// the Dark look of a layer: painted in one colour
    fn dark_fill(&mut self, name: &str, colour: &str) -> &mut Doc {
        for n in &mut self.0.nodes {
            if n.name == name {
                let new = Props { fill: Some(rgb(colour)), ..n.props().default };
                n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
            }
        }
        self
    }

    /// the Dark look of a layer: its own picture swapped for `body`
    fn dark(&mut self, name: &str, opacity: f32) -> &mut Doc {
        for n in &mut self.0.nodes {
            if n.name == name {
                let new = Props { opacity, ..n.props().default };
                n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
            }
        }
        self
    }
}

fn glass(specular: f32, shadow: f32) -> Props {
    Props { glass: Glass { enabled: true, specular, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: shadow, ..Glass::default() }, ..Props::default() }
}

fn flat() -> Props {
    Props::default()
}

/// A folder colour: the front (top, bottom) and the back.
struct Hue {
    name: &'static str,
    top: &'static str,
    bottom: &'static str,
}

const HUES: [Hue; 9] = [
    Hue { name: "blue", top: "#7CC6FB", bottom: "#3F9CF0" },
    Hue { name: "red", top: "#FF8A80", bottom: "#E5484D" },
    Hue { name: "orange", top: "#FFC07A", bottom: "#F5852A" },
    Hue { name: "yellow", top: "#FFE27A", bottom: "#F5BE2A" },
    Hue { name: "green", top: "#8BE39A", bottom: "#33B85A" },
    Hue { name: "teal", top: "#7FE0DA", bottom: "#1FAFB0" },
    Hue { name: "violet", top: "#C3A6FF", bottom: "#8A5CF0" },
    Hue { name: "pink", top: "#FFA3D1", bottom: "#EC4C9C" },
    Hue { name: "grey", top: "#C9CDD3", bottom: "#8E959E" },
];

/// A folder in `hue`, with an optional Lucide mark pressed into the front.
fn folder_flat(name: &str, hue: &Hue, mark: Option<&str>) -> IconDoc {
    let back_top = shade(hue.bottom, -0.08);
    let back_bottom = shade(hue.bottom, -0.22);
    let mut d = Doc::new(name, IconContext::Place);
    // the back with its tab, a sheet of paper peeking out, the front
    d.layer(
        "back",
        format!(
            "{}<path d=\"M58 96 H196 Q212 96 222 108 L240 128 H442 Q462 128 462 148 V410 Q462 430 442 430 H70 Q50 430 50 410 V104 Q50 96 58 96 Z\" fill=\"url(#b)\" stroke=\"url(#b)\" stroke-width=\"16\" stroke-linejoin=\"round\"/>",
            grad("b", &back_top, &back_bottom)
        ),
        glass(0.25, 0.35),
    );
    d.layer("paper", "<rect x=\"84\" y=\"150\" width=\"344\" height=\"160\" rx=\"14\" fill=\"#FFFFFF\"/>".into(), Props { opacity: 0.95, ..flat() });
    d.layer(
        "front",
        format!("{}<rect x=\"42\" y=\"176\" width=\"428\" height=\"262\" rx=\"30\" fill=\"url(#f)\"/>", grad("f", hue.top, hue.bottom)),
        glass(0.55, 0.0),
    );
    if let Some(mark) = mark {
        let ink = shade(hue.bottom, -0.32);
        d.layer("mark", lucide(mark, 186.0, 237.0, 140.0, &ink, 2.4), Props { opacity: 0.7, ..flat() });
        d.dark("mark", 0.8);
    }
    d.0
}

/// Where the front of a folder begins, in the 512 grid. Files lays the pictures of the things in a folder between the back and
/// the front by this line (`thumbs::FOLDER_FRONT`): keep the two the same.
const FRONT_TOP: f32 = 216.0;

/// The folder of our theme: a back with its tab, papers fanned out of it and a front with the mark of the folder pressed in.
/// `papers: false` is the empty folder: the same shape, the inside of the back left bare (a hollow). Files draws the real
/// files of a folder over the empty one (`thumbs::folder_contents`), so the line of the front is the same in both.
fn folder_fan(name: &str, hue: &Hue, mark: Option<&str>, papers: bool) -> IconDoc {
    let mut d = Doc::new(name, IconContext::Place);
    let (top, bottom) = (hue.top, hue.bottom);
    let deep = shade(bottom, -0.22);
    let back_path = "M58 96 H196 Q212 96 222 108 L240 128 H442 Q462 128 462 148 V410 Q462 430 442 430 H70 Q50 430 50 410 V104 Q50 96 58 96 Z";
    d.layer(
        "back",
        format!("{}<path d=\"{back_path}\" fill=\"url(#b)\" stroke=\"url(#b)\" stroke-width=\"16\" stroke-linejoin=\"round\"/>", grad("b", &shade(bottom, -0.06), &deep)),
        glass(0.25, 0.35),
    );
    if papers {
        d.layer(
            "papers",
            format!(
                "<g transform=\"rotate(-11 256 340)\"><rect x=\"128\" y=\"92\" width=\"256\" height=\"230\" rx=\"14\" fill=\"{}\"/></g><g transform=\"rotate(10 256 340)\"><rect x=\"128\" y=\"90\" width=\"256\" height=\"230\" rx=\"14\" fill=\"{}\"/></g><rect x=\"128\" y=\"100\" width=\"256\" height=\"230\" rx=\"14\" fill=\"#FFFFFF\"/><rect x=\"158\" y=\"136\" width=\"150\" height=\"12\" rx=\"6\" fill=\"#C9CED6\"/><rect x=\"158\" y=\"162\" width=\"196\" height=\"12\" rx=\"6\" fill=\"#DDE1E7\"/>",
                shade(top, 0.55),
                shade(top, 0.78)
            ),
            glass(0.2, 0.3),
        );
    } else {
        // the hollow: the back seen from the front, darker toward the bottom where the front shades it
        d.layer("inside", format!("{}<rect x=\"70\" y=\"140\" width=\"372\" height=\"90\" rx=\"16\" fill=\"url(#i)\"/>", grad("i", &shade(bottom, -0.3), &shade(bottom, -0.5))), Props { opacity: 0.55, ..flat() });
    }
    d.layer("front", format!("{}<rect x=\"42\" y=\"{FRONT_TOP}\" width=\"428\" height=\"222\" rx=\"30\" fill=\"url(#f)\"/>", grad("f", top, bottom)), glass(0.55, 0.15));
    if let Some(mark) = mark {
        d.layer("mark", lucide(mark, 190.0, 252.0, 132.0, &shade(bottom, -0.32), 2.4), Props { opacity: 0.7, ..flat() });
        d.dark("mark", 0.8);
    }
    d.0
}

/// The folder as the theme has it (`FOLDER_FAN=0` brings back the flat one).
fn folder(name: &str, hue: &Hue, mark: Option<&str>) -> IconDoc {
    if std::env::var("FOLDER_FAN").as_deref() == Ok("0") {
        folder_flat(name, hue, mark)
    } else {
        folder_fan(name, hue, mark, true)
    }
}

/// A folder and its empty twin (`<name>-empty`), which Files uses for a folder with nothing in it and as the ground for the
/// real files of one that has some.
fn push_folder(docs: &mut Vec<IconDoc>, name: &str, hue: &Hue, mark: Option<&str>) {
    docs.push(folder(name, hue, mark));
    docs.push(folder_fan(&format!("{name}-empty"), hue, mark, false));
}

/// Other ways a folder could look, to choose from (`FOLDER_VARIANTS=1 kind_icons sheet.png`): 0 the one we have, 1 a frosted glass
/// front over papers, 2 a file folder with its tab at the right and a label, 3 a full folder with papers fanned out of it,
/// 4 a thick slab with a big lifted mark, 5 the folder with a round sticker stuck on it.
fn folder_variant(name: &str, v: u8, hue: &Hue, mark: &str) -> IconDoc {
    if v == 0 {
        return folder_flat(name, hue, Some(mark));
    }
    if v == 6 {
        return folder_fan(name, hue, Some(mark), false);
    }
    if v == 7 {
        return folder_fan(name, hue, Some(mark), true);
    }
    let mut d = Doc::new(name, IconContext::Place);
    let (top, bottom) = (hue.top, hue.bottom);
    let deep = shade(bottom, -0.22);
    let back_path = "M58 96 H196 Q212 96 222 108 L240 128 H442 Q462 128 462 148 V410 Q462 430 442 430 H70 Q50 430 50 410 V104 Q50 96 58 96 Z";
    let back = |d: &mut Doc, path: &str| {
        d.layer("back", format!("{}<path d=\"{path}\" fill=\"url(#b)\" stroke=\"url(#b)\" stroke-width=\"16\" stroke-linejoin=\"round\"/>", grad("b", &shade(bottom, -0.06), &deep)), glass(0.25, 0.35));
    };
    match v {
        1 => {
            back(&mut d, back_path);
            d.layer("sheets", format!("<rect x=\"92\" y=\"150\" width=\"330\" height=\"170\" rx=\"14\" fill=\"#FFFFFF\"/><rect x=\"92\" y=\"150\" width=\"330\" height=\"170\" rx=\"14\" fill=\"{}\" transform=\"rotate(-4 256 320)\"/>", shade(top, 0.35)), Props { opacity: 0.95, ..flat() });
            d.layer(
                "front",
                format!("{}<rect x=\"42\" y=\"186\" width=\"428\" height=\"252\" rx=\"34\" fill=\"url(#f)\"/>", grad("f", top, bottom)),
                Props { opacity: 0.8, glass: Glass { enabled: true, specular: 0.75, bevel: 0.35, blur: 0.6, refraction: 0.2, translucency: 0.55, shadow_amount: 0.2, ..Glass::default() }, ..Props::default() },
            );
            d.layer("mark", lucide(mark, 186.0, 247.0, 140.0, "#FFFFFF", 2.2), glass(0.6, 0.25));
        }
        2 => {
            back(&mut d, "M60 150 Q60 128 82 128 H330 Q344 128 352 116 L364 102 Q370 94 384 94 H430 Q452 94 452 116 V408 Q452 430 430 430 H82 Q60 430 60 408 Z");
            d.layer("label", "<rect x=\"382\" y=\"104\" width=\"56\" height=\"15\" rx=\"7.5\" fill=\"#FFFFFF\"/>".into(), Props { opacity: 0.9, ..flat() });
            d.layer("front", format!("{}<rect x=\"48\" y=\"168\" width=\"416\" height=\"272\" rx=\"30\" fill=\"url(#f)\"/>", grad("f", top, bottom)), glass(0.55, 0.0));
            d.layer("mark", lucide(mark, 186.0, 236.0, 140.0, &shade(bottom, -0.32), 2.4), Props { opacity: 0.7, ..flat() });
        }
        3 => {
            back(&mut d, back_path);
            d.layer(
                "papers",
                format!(
                    "<g transform=\"rotate(-11 256 340)\"><rect x=\"128\" y=\"92\" width=\"256\" height=\"230\" rx=\"14\" fill=\"{}\"/></g><g transform=\"rotate(10 256 340)\"><rect x=\"128\" y=\"90\" width=\"256\" height=\"230\" rx=\"14\" fill=\"{}\"/></g><rect x=\"128\" y=\"100\" width=\"256\" height=\"230\" rx=\"14\" fill=\"#FFFFFF\"/><rect x=\"158\" y=\"136\" width=\"150\" height=\"12\" rx=\"6\" fill=\"#C9CED6\"/><rect x=\"158\" y=\"162\" width=\"196\" height=\"12\" rx=\"6\" fill=\"#DDE1E7\"/>",
                    shade(top, 0.55),
                    shade(top, 0.78)
                ),
                glass(0.2, 0.3),
            );
            d.layer("front", format!("{}<rect x=\"42\" y=\"216\" width=\"428\" height=\"222\" rx=\"30\" fill=\"url(#f)\"/>", grad("f", top, bottom)), glass(0.55, 0.15));
            d.layer("mark", lucide(mark, 190.0, 252.0, 132.0, &shade(bottom, -0.32), 2.4), Props { opacity: 0.7, ..flat() });
        }
        4 => {
            back(&mut d, back_path);
            d.layer("slab", format!("{}<rect x=\"42\" y=\"196\" width=\"428\" height=\"246\" rx=\"46\" fill=\"url(#s)\"/>", grad("s", &shade(bottom, -0.2), &shade(bottom, -0.42))), glass(0.2, 0.3));
            d.layer(
                "front",
                format!("{}<rect x=\"42\" y=\"168\" width=\"428\" height=\"246\" rx=\"46\" fill=\"url(#f)\"/>", grad("f", top, bottom)),
                Props { glass: Glass { enabled: true, specular: 0.9, bevel: 0.6, shadow_amount: 0.0, ..Glass::default() }, ..Props::default() },
            );
            d.layer("mark", lucide(mark, 172.0, 206.0, 168.0, "#FFFFFF", 2.1), glass(0.7, 0.3));
        }
        _ => {
            back(&mut d, back_path);
            d.layer("paper", "<rect x=\"84\" y=\"150\" width=\"344\" height=\"160\" rx=\"14\" fill=\"#FFFFFF\"/>".into(), Props { opacity: 0.95, ..flat() });
            d.layer("front", format!("{}<rect x=\"42\" y=\"176\" width=\"428\" height=\"262\" rx=\"30\" fill=\"url(#f)\"/>", grad("f", top, bottom)), glass(0.55, 0.0));
            d.layer("sticker", "<g transform=\"rotate(-8 372 360)\"><circle cx=\"372\" cy=\"360\" r=\"72\" fill=\"#FFFFFF\"/></g>".into(), glass(0.6, 0.4));
            d.layer("mark", lucide(mark, 336.0, 324.0, 72.0, &shade(bottom, -0.18), 2.4), flat());
        }
    }
    d.0
}

/// A sheet of paper with a folded corner; `body` is drawn on it (in page coordinates: x 104..408, y 40..472).
/// A sheet of paper that stands out from the window behind it: graphite in the light look (a white page on a white
/// window is lost), white in the dark look. A `paper` of its own (kraft) is the same in both.
fn page(name: &str, paper: (&str, &str), body: Vec<(&str, String, Props)>) -> IconDoc {
    if paper != PAPER {
        page_with(name, (paper.0, paper.1, "#D2D5DA", "#E3E6EA"), None, body)
    } else {
        page_with(name, (GRAPHITE.0, GRAPHITE.1, "#202227", "#5C616A"), Some(("#FBFCFD", "#E3E6EA")), body)
    }
}

/// `a` mixed towards `b` by `t`
fn mix(a: &str, b: &str, t: f32) -> String {
    let (x, y) = (rgb(a), rgb(b));
    hex([x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t])
}

/// How a page of a file with a colour of its own is drawn (`PAGE_STYLE`: `o` the old graphite/white page with a coloured
/// badge, `a` the page itself deeply tinted in the light look and pale in the dark one, `b` a vivid page with a white badge,
/// `c` a vivid page with a deeper badge).
fn page_style() -> char {
    std::env::var("PAGE_STYLE").ok().and_then(|s| s.chars().next()).unwrap_or('d')
}

/// How a big filled logo (Python, Rust ...) lies on the page: frosted glass that lets the colour of the page through
/// (`MARK_GLASS`: 1, the default, only a little; 2 and 3 clearer, which the user did not like; 0 solid white glass like the
/// thin strokes).
fn thick_mark_glass() -> Props {
    let (opacity, specular, blur, refraction, translucency, bevel, inner, shadow) = match std::env::var("MARK_GLASS").as_deref() {
        Ok("0") => return glass(0.55, 0.3),
        Ok("3") => (0.65, 0.9, 0.6, 0.5, 0.85, 0.55, 0.2, 0.3),
        Ok("2") => (0.8, 0.85, 0.45, 0.35, 0.65, 0.45, 0.12, 0.3),
        _ => (0.92, 0.8, 0.3, 0.25, 0.45, 0.35, 0.0, 0.28),
    };
    Props { opacity, glass: Glass { enabled: true, specular, blur, refraction, translucency, bevel, bevel_width: 0.45, inner_shadow: inner, shadow_amount: shadow, ..Glass::default() }, ..Props::default() }
}

/// A page of the file type that has `colour` (and a mark on a badge), drawn after `page_style`.
fn hued_page(name: &str, colour: &str, mark: Mark) -> IconDoc {
    match page_style() {
        'a' => {
            let c = (mix(colour, GRAPHITE.0, 0.6), mix(colour, GRAPHITE.1, 0.72), mix(colour, "#101216", 0.8), mix(colour, "#5C616A", 0.55));
            let dark = (mix(colour, "#FFFFFF", 0.84), mix(colour, "#FFFFFF", 0.7));
            page_with(name, (&c.0, &c.1, &c.2, &c.3), Some((&dark.0, &dark.1)), badge(colour, mark))
        }
        'b' => {
            let ink = match mark {
                Mark::Logo(_, i) if i != "#FFFFFF" => shade(colour, -0.35),
                _ => shade(colour, -0.1),
            };
            let drawn = match mark {
                Mark::Lucide(n) => lucide(n, 196.0, 264.0, 120.0, &ink, 2.4),
                Mark::Logo(s, _) => logo(s, 198.0, 266.0, 116.0, &ink),
                Mark::Letter(c) => letter(c, 196.0, 264.0, 120.0, &ink),
            };
            let body = vec![
                ("badge", format!("{}<rect x=\"148\" y=\"236\" width=\"216\" height=\"176\" rx=\"36\" fill=\"url(#g)\"/>", grad("g", "#FFFFFF", "#E9EDF3")), glass(0.5, 0.15)),
                ("mark", drawn, flat()),
            ];
            page_with(name, (&shade(colour, 0.16), &shade(colour, -0.14), &shade(colour, -0.45), &shade(colour, 0.5)), None, body)
        }
        'c' => page_with(name, (&shade(colour, 0.16), &shade(colour, -0.14), &shade(colour, -0.45), &shade(colour, 0.5)), None, badge(&shade(colour, -0.3), mark)),
        // no badge: the mark lies on the page itself, big. `d` as glass lifted off the paper, `e` pressed into it like the
        // mark of a folder
        s @ ('d' | 'e') => {
            let ink = if s == 'd' { "#FFFFFF".to_string() } else { shade(colour, -0.42) };
            let drawn = match mark {
                Mark::Lucide(n) => lucide(n, 160.0, 206.0, 192.0, &ink, 2.0),
                Mark::Logo(sl, _) => logo(sl, 164.0, 210.0, 184.0, &ink),
                Mark::Letter(c) => letter(c, 160.0, 206.0, 192.0, &ink),
            };
            let props = if s == 'e' {
                Props { opacity: 0.78, ..flat() }
            } else if matches!(mark, Mark::Logo(..)) {
                thick_mark_glass()
            } else {
                glass(0.55, 0.3)
            };
            page_with(name, (&shade(colour, 0.16), &shade(colour, -0.14), &shade(colour, -0.45), &shade(colour, 0.5)), None, vec![("mark", drawn, props)])
        }
        _ => page(name, PAPER, badge(colour, mark)),
    }
}

fn page_with(name: &str, (top, bottom, edge, fold): (&str, &str, &str, &str), dark: Option<(&str, &str)>, body: Vec<(&str, String, Props)>) -> IconDoc {
    let mut d = Doc::new(name, IconContext::MimeType);
    d.layer(
        "page",
        format!(
            "{}<path d=\"M128 40 H316 L408 132 V448 Q408 472 384 472 H128 Q104 472 104 448 V64 Q104 40 128 40 Z\" fill=\"url(#p)\" stroke=\"{edge}\" stroke-width=\"3\"/>",
            grad("p", top, bottom)
        ),
        glass(0.35, 0.4),
    );
    d.layer("fold", format!("<path d=\"M316 40 L408 132 H340 Q316 132 316 108 Z\" fill=\"{fold}\" stroke=\"{edge}\" stroke-width=\"3\" stroke-linejoin=\"round\"/>"), flat());
    if let Some((page_dark, fold_dark)) = dark {
        d.dark_fill("page", page_dark).dark_fill("fold", fold_dark);
    }
    for (n, b, p) in body {
        d.layer(n, b, p);
    }
    d.0
}

/// the paper of the light look
const GRAPHITE: (&str, &str) = ("#41454D", "#2B2E34");

const PAPER: (&str, &str) = ("#FFFFFF", "#F1F3F6");

/// What a badge shows: a Lucide symbol, a brand logo (white or dark on the colour), a letter of ours.
#[derive(Clone, Copy)]
enum Mark {
    Lucide(&'static str),
    /// a simple-icons logo (`assets/logos/<slug>.svg`) and the colour it is drawn in
    Logo(&'static str, &'static str),
    /// a letter drawn with strokes (W, X, P)
    Letter(char),
}

use Mark::{Letter, Logo};
const fn lu(name: &'static str) -> Mark {
    Mark::Lucide(name)
}
/// a white logo
const fn lg(slug: &'static str) -> Mark {
    Mark::Logo(slug, "#FFFFFF")
}

/// A simple-icons logo (24x24, one path or two) in a box of `size` at (`x`, `y`) painted in `colour`.
fn logo(slug: &str, x: f32, y: f32, size: f32, colour: &str) -> String {
    let path = format!("{}/../assets/logos/{slug}.svg", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no logo {slug}"));
    let start = text.find("<svg").unwrap();
    let open_end = start + text[start..].find('>').unwrap() + 1;
    let close = text.rfind("</svg>").unwrap();
    let mut inner = text[open_end..close].to_string();
    // (the title is not a picture)
    if let (Some(a), Some(b)) = (inner.find("<title>"), inner.find("</title>")) {
        inner.replace_range(a..b + "</title>".len(), "");
    }
    let s = size / 24.0;
    format!("<g transform=\"translate({x} {y}) scale({s})\" fill=\"{colour}\">{inner}</g>")
}

/// A letter drawn in 24x24 strokes, in a box of `size` at (`x`, `y`)
fn letter(c: char, x: f32, y: f32, size: f32, colour: &str) -> String {
    let d = match c {
        'W' => "M3 6 L7.5 19 L12 9.5 L16.5 19 L21 6",
        'X' => "M5 5 L19 19 M19 5 L5 19",
        'P' => "M8 20 V4 H13.2 A4.6 4.6 0 0 1 13.2 13.2 H8",
        _ => "",
    };
    let s = size / 24.0;
    format!("<g transform=\"translate({x} {y}) scale({s})\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"2.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{d}\"/></g>")
}

/// A coloured badge across the lower part of the page with a mark on it.
fn badge(colour: &str, mark: Mark) -> Vec<(&'static str, String, Props)> {
    let drawn = match mark {
        Mark::Lucide(name) => lucide(name, 196.0, 264.0, 120.0, "#FFFFFF", 2.2),
        Mark::Logo(slug, ink) => logo(slug, 198.0, 266.0, 116.0, ink),
        Mark::Letter(c) => letter(c, 196.0, 264.0, 120.0, "#FFFFFF"),
    };
    vec![
        ("badge", format!("{}<rect x=\"148\" y=\"236\" width=\"216\" height=\"176\" rx=\"36\" fill=\"url(#g)\"/>", grad("g", &shade(colour, 0.2), colour)), glass(0.5, 0.15)),
        ("mark", drawn, flat()),
    ]
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The glass pictures of the programs' own icons (our saved documents drawn in the Default and the Dark look), as the data
/// of a PNG each: by the name an icon pack gives the program. A program with no document of ours is not in it.
fn glass_apps() -> &'static std::collections::HashMap<&'static str, (String, String)> {
    static MADE: std::sync::OnceLock<std::collections::HashMap<&'static str, (String, String)>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let docs = icondoc::saved_docs();
        let mut r = Renderer::new();
        r.tune = load_tune();
        let mut out = std::collections::HashMap::new();
        for (app, doc_name) in [("libreoffice-writer", "libreoffice-writer"), ("libreoffice-calc", "libreoffice-calc"), ("libreoffice-impress", "libreoffice-impress"), ("gimp", "org.gimp.GIMP"), ("krita", "krita"), ("kdenlive", "kdenlive")] {
            let Some(doc) = docs.iter().find(|d| d.name == doc_name) else { continue };
            let mut png = |look| {
                let img = r.render(doc, look, 256);
                let mut buf = Vec::new();
                img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
                format!("data:image/png;base64,{}", base64(&buf))
            };
            let (light, dark) = (png(Appearance::Default), png(Appearance::Dark));
            out.insert(app, (light, dark));
        }
        out
    })
}

/// The page of a file that belongs to a program, with the program's own icon (an SVG of the installed icon pack) on it.
fn app_page(name: &str, app: &str) -> IconDoc {
    let path = format!("{}/.local/share/icons/Papirus/64x64/apps/{app}.svg", std::env::var("HOME").unwrap());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no app icon {app}"));
    let start = text.find("<svg").unwrap();
    let open_end = start + text[start..].find('>').unwrap() + 1;
    let close = text.rfind("</svg>").unwrap();
    let inner = &text[open_end..close];
    // `APP_PAGES=1`: the page in the colour of the program, its icon big on it (the page style `d` of the other files)
    if std::env::var("APP_PAGES").is_ok_and(|v| v == "1") {
        let colour = match app {
            "AdobePhotoshop" => "#1F6FE5",
            "AdobeIllustrator" => "#9A4A10",
            "gimp" => "#7A5C45",
            "krita" => "#6C4CE0",
            "blender" => "#3A6EA5",
            "kdenlive" => "#2F7BD6",
            "libreoffice-writer" => "#1F3F7A",
            "libreoffice-calc" => "#1E6B35",
            "libreoffice-impress" => "#B8460F",
            _ => "#5B6573",
        };
        let colours = (shade(colour, 0.16), shade(colour, -0.14), shade(colour, -0.45), shade(colour, 0.5));
        // our own glass icon of the program when we have drawn one (`APP_GLASS=0` keeps the pack's), else the pack's
        if let (Some((light, dark)), false) = (glass_apps().get(app), std::env::var("APP_GLASS").is_ok_and(|v| v == "0")) {
            let img = |href: &str| format!("<image href=\"{href}\" x=\"128\" y=\"188\" width=\"256\" height=\"256\"/>");
            let mut d = Doc(page_with(name, (&colours.0, &colours.1, &colours.2, &colours.3), None, vec![("app", img(light), flat()), ("app-dark", img(dark), Props { opacity: 0.0, ..flat() })]));
            d.dark("app", 0.0).dark("app-dark", 1.0);
            return d.0;
        }
        let body = format!("<svg x=\"134\" y=\"196\" width=\"244\" height=\"244\" viewBox=\"0 0 64 64\">{inner}</svg>");
        return page_with(name, (&colours.0, &colours.1, &colours.2, &colours.3), None, vec![("app", body, glass(0.0, 0.45))]);
    }
    let body = format!("<svg x=\"150\" y=\"226\" width=\"212\" height=\"212\" viewBox=\"0 0 64 64\">{inner}</svg>");
    page(name, PAPER, vec![("app", body, Props { ..glass(0.0, 0.3) })])
}

/// The page of a program whose own icon is a mark on a plate: the page is the plate, the mark of our icon lies on it.
fn plate_page(name: &str, program: &str, colours: (&str, &str, &str, &str)) -> IconDoc {
    let mut d = page_with(name, colours, None, vec![]);
    let icon = icondoc::load(&icondoc::doc_path(program)).unwrap_or_else(|e| panic!("no icon of {program}: {e:?}"));
    for mut n in icon.nodes {
        let mut p = n.props().default;
        p.scale *= 0.62;
        p.offset = [p.offset[0] * 0.62, p.offset[1] * 0.62 + 0.06];
        *n.props_mut() = Variants::new(p);
        n.id = d.next_id;
        d.next_id += 1;
        d.nodes.push(n);
    }
    d
}

fn lines(n: usize, top: f32, gap: f32, colour: &str) -> String {
    let mut s = String::new();
    for i in 0..n {
        let y = top + i as f32 * gap;
        let w = if i == n - 1 { 140.0 } else if i % 3 == 1 { 196.0 } else { 224.0 };
        s += &format!("<rect x=\"144\" y=\"{y}\" width=\"{w}\" height=\"14\" rx=\"7\" fill=\"{colour}\"/>");
    }
    s
}

fn files() -> Vec<IconDoc> {
    let text = || vec![("lines", lines(8, 176.0, 32.0, "#8E96A1"), flat())];
    let mut v = vec![
        {
            let mut t = page("text-x-generic", PAPER, text());
            let mut d = Doc(t);
            d.dark_fill("lines", "#B8BEC7");
            t = d.0;
            t
        },
        page("application-octet-stream", PAPER, vec![]),
        page(
            "image-x-generic",
            PAPER,
            vec![
                ("sky", format!("{}<rect x=\"140\" y=\"196\" width=\"232\" height=\"232\" rx=\"22\" fill=\"url(#s)\"/>", grad("s", "#7CC6FB", "#CDEBFF")), flat()),
                ("hills", "<clipPath id=\"c\"><rect x=\"140\" y=\"196\" width=\"232\" height=\"232\" rx=\"22\"/></clipPath><g clip-path=\"url(#c)\"><circle cx=\"318\" cy=\"250\" r=\"24\" fill=\"#FFD23F\"/><path d=\"M140 380 L214 300 L270 352 L310 316 L372 380 V428 H140 Z\" fill=\"#3DB868\"/></g>".into(), glass(0.4, 0.0)),
            ],
        ),
    ];
    for (name, colour, mark) in [
        ("audio-x-generic", "#FF3B6B", lu("music")),
        ("video-x-generic", "#7B5CF0", lu("clapperboard")),
        ("application-pdf", "#EE3F24", lg("adobeacrobatreader")),
        ("text-x-script", "#3F7FF0", lu("code")),
        ("text-rust", "#C8572B", lg("rust")),
        ("application-json", "#8A5CF0", lg("json")),
        ("text-markdown", "#5B6573", lg("markdown")),
        ("text-html", "#E34F26", lg("html5")),
        // the notes of a project, by name (README, LICENSE ...: `fsops::icon_names`)
        ("text-x-readme", "#3B82F6", lu("book-open")),
        ("text-x-copying", "#D69E2E", lu("scale")),
        ("text-x-changelog", "#0EA5A4", lu("history")),
        ("text-x-authors", "#8B5CF6", lu("users")),
        ("text-x-install", "#22A852", lu("package")),
        ("text-x-todo", "#E5484D", lu("list-checks")),
        // build files, tools and settings
        ("text-x-makefile", "#8D6E4F", lg("gnu")),
        ("text-x-cmake", "#2F7BC8", lg("cmake")),
        ("text-x-dockerfile", "#2496ED", lg("docker")),
        ("text-x-justfile", "#E0A030", lu("terminal")),
        ("text-x-gitignore", "#F05032", lg("git")),
        ("text-x-nix", "#5277C3", lg("nixos")),
        ("application-x-cargo", "#8C4A2F", lg("rust")),
        ("application-x-npm", "#CB3837", lg("npm")),
        ("application-x-yarn", "#2C8EBB", lg("yarn")),
        ("application-x-pnpm", "#F69220", lg("pnpm")),
        ("application-x-lock", "#6B7280", lu("lock")),
        ("application-toml", "#9C4221", lg("toml")),
        ("application-yaml", "#CB4B5A", lg("yaml")),
        ("text-x-ini", "#6B7C93", lu("settings")),
        // languages
        ("text-css", "#1572B6", lg("css3")),
        ("text-x-scss", "#CC6699", lg("sass")),
        ("text-xml", "#0F9D8F", lu("code-xml")),
        ("text-x-csrc", "#5C6BC0", lg("c")),
        ("text-x-chdr", "#8E6BC0", lg("c")),
        ("text-x-c++src", "#00599C", lg("cplusplus")),
        ("text-x-c++hdr", "#4E7FB0", lg("cplusplus")),
        ("text-javascript", "#F7DF1E", Logo("javascript", "#1B1B1B")),
        ("text-x-typescript", "#3178C6", lg("typescript")),
        ("text-x-go", "#00ADD8", lg("go")),
        ("text-x-java", "#ED8B00", lg("openjdk")),
        ("text-x-lua", "#3D4CC4", lg("lua")),
        ("application-x-php", "#777BB4", lg("php")),
        ("text-x-ruby", "#CC342D", lg("ruby")),
        ("text-x-perl", "#4B5BB0", lg("perl")),
        ("text-x-swift", "#F05138", lg("swift")),
        ("text-x-kotlin", "#7F52FF", lg("kotlin")),
        ("text-x-zig", "#F7A41D", lg("zig")),
        ("text-x-dart", "#0175C2", lg("dart")),
        ("text-x-haskell", "#7A62B4", lg("haskell")),
        ("text-x-sql", "#E8A33D", lu("database")),
        ("text-x-patch", "#2EA043", lu("git-compare")),
        ("text-x-tex", "#1F9D8F", lg("latex")),
        ("text-csv", "#22A852", lu("table")),
        ("application-x-ipynb+json", "#F37626", lg("jupyter")),
        ("application-wasm", "#654FF0", lg("webassembly")),
        // packages
        ("application-vnd.android.package-archive", "#2FB86E", lg("android")),
        ("application-vnd.debian.binary-package", "#A81D33", lg("debian")),
        ("application-x-rpm", "#C8102E", lg("redhat")),
        ("application-x-java-archive", "#ED8B00", lg("openjdk")),
        ("application-vnd.flatpak", "#4A90D9", lg("flatpak")),
        // office: Word, Excel and PowerPoint have no logo in the packs, so their letters
        ("application-msword", "#2B6BD6", Letter('W')),
        ("application-vnd.ms-excel", "#1D8A4F", Letter('X')),
        ("application-vnd.ms-powerpoint", "#D2492A", Letter('P')),
        ("x-office-document", "#2F6DE0", lu("text")),
        ("x-office-spreadsheet", "#22A852", lu("sheet")),
        ("x-office-presentation", "#F5852A", lu("presentation")),
    ] {
        v.push(hued_page(name, colour, mark));
    }
    v.extend(file_objects::chosen());
    v.extend(godot_icons::chosen_files());
    v.extend(app_files::chosen());
    v.push(plate_page("application-x-kdenlive", "kdenlive", ("#2A2D33", "#0B0C0E", "#000000", "#5A606A")));
    // files of a program carry the program's own icon
    for (name, app) in [
        ("application-vnd.oasis.opendocument.text", "libreoffice-writer"),
        ("application-vnd.oasis.opendocument.spreadsheet", "libreoffice-calc"),
        ("image-x-xcf", "gimp"),
    ] {
        v.push(app_page(name, app));
    }
    // other names for the same pictures (written as links in the theme)
    v.push(named(&v[0], "text-plain"));
    for (of, also) in [
        ("text-markdown", "text-x-markdown"),
        ("text-xml", "application-xml"),
        ("text-javascript", "application-javascript"),
        ("text-x-java", "text-x-java-source"),
        ("text-x-patch", "text-x-diff"),
        ("text-x-sql", "application-sql"),
        ("text-x-csrc", "text-x-c"),
        ("text-x-c++src", "text-x-cpp"),
        ("application-x-php", "text-x-php"),
        ("text-x-ruby", "application-x-ruby"),
        ("text-x-dart", "application-x-dart"),
        ("application-x-ipynb+json", "application-x-ipynb"),
        ("application-msword", "application-vnd.openxmlformats-officedocument.wordprocessingml.document"),
        ("application-vnd.ms-excel", "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        ("application-vnd.ms-powerpoint", "application-vnd.openxmlformats-officedocument.presentationml.presentation"),
    ] {
        if let Some(d) = v.iter().find(|d| d.name == of).cloned() {
            v.push(named(&d, also));
        }
    }
    v
}

fn named(d: &IconDoc, name: &str) -> IconDoc {
    IconDoc { name: name.into(), ..d.clone() }
}

/// A download still coming: a page drawn only in a dashed outline, half there, with a blue arrow down.
fn partial(name: &str) -> IconDoc {
    let mut d = Doc::new(name, IconContext::MimeType);
    let outline = "M128 40 H316 L408 132 V448 Q408 472 384 472 H128 Q104 472 104 448 V64 Q104 40 128 40 Z";
    d.layer("page", format!("<path d=\"{outline}\" fill=\"#FFFFFF\" fill-opacity=\"0.55\" stroke=\"#9AA3AE\" stroke-width=\"10\" stroke-dasharray=\"30 20\" stroke-linecap=\"round\"/>"), glass(0.2, 0.2));
    d.layer("fold", "<path d=\"M316 40 L408 132 H340 Q316 132 316 108 Z\" fill=\"#E3E6EA\" fill-opacity=\"0.8\"/>".into(), flat());
    d.layer("badge", format!("{}<circle cx=\"256\" cy=\"300\" r=\"92\" fill=\"url(#g)\"/>", grad("g", "#6FB6FF", "#2F7FF0")), glass(0.55, 0.2));
    d.layer("mark", lucide("arrow-down", 196.0, 240.0, 120.0, "#FFFFFF", 2.6), flat());
    d.0
}

/// A disc image: a silver disc, no page.
fn disc(name: &str) -> IconDoc {
    let mut d = Doc::new(name, IconContext::MimeType);
    d.layer("disc", format!("{}<circle cx=\"256\" cy=\"256\" r=\"206\" fill=\"url(#d)\" stroke=\"#B9BEC6\" stroke-width=\"3\"/>", grad("d", "#F4F6F9", "#C9CED6")), glass(0.7, 0.4));
    d.layer("sheen", "<path d=\"M256 256 L120 96 A206 206 0 0 1 256 50 Z\" fill=\"#9FD8FF\"/><path d=\"M256 256 L392 416 A206 206 0 0 1 256 462 Z\" fill=\"#FFB3E0\"/>".into(), Props { opacity: 0.45, ..flat() });
    d.layer("hole", "<circle cx=\"256\" cy=\"256\" r=\"58\" fill=\"#E1E4E9\" stroke=\"#B9BEC6\" stroke-width=\"3\"/><circle cx=\"256\" cy=\"256\" r=\"22\" fill=\"#8E959E\"/>".into(), glass(0.4, 0.0));
    d.0
}

/// The archive: a page in kraft paper with a zipper down the middle and a tag.
fn archive(name: &str, tag: &str) -> IconDoc {
    let mut teeth = String::new();
    for i in 0..8 {
        let y = 52.0 + i as f32 * 26.0;
        let x = if i % 2 == 0 { 230.0 } else { 256.0 };
        teeth += &format!("<rect x=\"{x}\" y=\"{y}\" width=\"26\" height=\"16\" rx=\"5\" fill=\"#7A5A36\"/>");
    }
    page(
        name,
        ("#F3DDB8", "#DDBB86"),
        vec![
            ("teeth", teeth, flat()),
            ("pull", "<rect x=\"214\" y=\"254\" width=\"84\" height=\"120\" rx=\"24\" fill=\"#B4B8BF\"/><rect x=\"236\" y=\"304\" width=\"40\" height=\"50\" rx=\"12\" fill=\"#6E737B\"/>".into(), glass(0.8, 0.3)),
            ("tag", format!("<rect x=\"170\" y=\"392\" width=\"172\" height=\"48\" rx=\"14\" fill=\"{tag}\"/>"), glass(0.4, 0.0)),
        ],
    )
}

// ---- the "default" icons: what Files shows for a file of no known type and for the machines around it -------------------------

/// A thing that is not a file or a folder (a drive, a stick, a phone): the object itself, no plate, like the folders.
fn device(name: &str, layers: Vec<(&str, String, Props)>) -> IconDoc {
    let mut d = Doc::new(name, IconContext::Place);
    for (n, body, props) in layers {
        d.layer(n, body, props);
    }
    d.0
}

/// The layers of a device moved down by `dy` (to centre a shape that is not).
fn shifted(dy: f32, layers: Vec<(&'static str, String, Props)>) -> Vec<(&'static str, String, Props)> {
    layers.into_iter().map(|(n, b, p)| (n, format!("<g transform=\"translate(0 {dy})\">{b}</g>"), p)).collect()
}

/// A lit lamp (a halo and a bright dot).
fn lamp(cx: f32, cy: f32, r: f32, colour: &str) -> String {
    format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{}\" fill=\"{colour}\" fill-opacity=\"0.28\"/><circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{}\"/><circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#FFFFFF\" fill-opacity=\"0.7\"/>", r * 2.1, colour, cx - r * 0.25, cy - r * 0.3, r * 0.35)
}

/// A disc drive or a hard disk lies like a slab: brushed light metal with a dark strip across the front.
const METAL: (&str, &str) = ("#F6F7FA", "#A7AFBC");

fn hard_disk(name: &str) -> IconDoc {
    let vents: String = (0..7).map(|i| format!("<rect x=\"{}\" y=\"338\" width=\"9\" height=\"26\" rx=\"4.5\" fill=\"#7C8696\"/>", 104 + i * 22)).collect();
    device(
        name,
        vec![
            ("body", format!("{}<rect x=\"44\" y=\"104\" width=\"424\" height=\"304\" rx=\"58\" fill=\"url(#m)\" stroke=\"#8A93A2\" stroke-width=\"3\"/>", grad("m", METAL.0, METAL.1)), glass(0.65, 0.45)),
            ("groove", "<rect x=\"100\" y=\"170\" width=\"312\" height=\"8\" rx=\"4\" fill=\"#7C8696\" fill-opacity=\"0.35\"/>".into(), flat()),
            ("strip", format!("{}<rect x=\"72\" y=\"320\" width=\"368\" height=\"62\" rx=\"31\" fill=\"url(#s)\"/>{vents}", grad("s", "#454C59", "#262B34")), glass(0.3, 0.0)),
            ("led", lamp(404.0, 351.0, 10.0, "#34D26B"), flat()),
        ],
    )
}

/// A flash stick, tilted: metal plug, coloured body, a loop for the strap.
fn usb_stick(name: &str) -> IconDoc {
    let tilt = |b: String| format!("<g transform=\"translate(256 256) scale(1.12) translate(-256 -256) rotate(-26 256 256)\">{b}</g>");
    device(
        name,
        vec![
            (
                "plug",
                tilt(format!(
                    "{}<rect x=\"36\" y=\"204\" width=\"170\" height=\"104\" rx=\"14\" fill=\"url(#m)\" stroke=\"#8A93A2\" stroke-width=\"3\"/><rect x=\"52\" y=\"220\" width=\"130\" height=\"72\" rx=\"7\" fill=\"#2B313B\"/><rect x=\"72\" y=\"238\" width=\"34\" height=\"15\" rx=\"3\" fill=\"#E9BC52\"/><rect x=\"126\" y=\"238\" width=\"34\" height=\"15\" rx=\"3\" fill=\"#E9BC52\"/>",
                    grad("m", METAL.0, METAL.1)
                )),
                glass(0.6, 0.2),
            ),
            (
                "body",
                tilt(format!("{}<rect x=\"184\" y=\"186\" width=\"296\" height=\"140\" rx=\"48\" fill=\"url(#b)\"/>", grad("b", "#74B6FF", "#2F6FE0"))),
                glass(0.7, 0.45),
            ),
            ("strap", tilt("<circle cx=\"432\" cy=\"256\" r=\"20\" fill=\"#17408F\" fill-opacity=\"0.55\"/><circle cx=\"432\" cy=\"256\" r=\"11\" fill=\"#0F2A63\" fill-opacity=\"0.6\"/>".into()), flat()),
            ("grip", tilt("<rect x=\"262\" y=\"214\" width=\"8\" height=\"84\" rx=\"4\" fill=\"#FFFFFF\" fill-opacity=\"0.55\"/><rect x=\"284\" y=\"214\" width=\"8\" height=\"84\" rx=\"4\" fill=\"#FFFFFF\" fill-opacity=\"0.55\"/><rect x=\"306\" y=\"214\" width=\"8\" height=\"84\" rx=\"4\" fill=\"#FFFFFF\" fill-opacity=\"0.55\"/>".into()), flat()),
        ],
    )
}

/// An SD card: dark body with a cut corner, a label, gold contacts.
fn sd_card(name: &str) -> IconDoc {
    let card = "M150 52 H316 L384 120 V436 Q384 460 360 460 H150 Q126 460 126 436 V76 Q126 52 150 52 Z";
    let contacts: String = (0..8).map(|i| format!("<rect x=\"{}\" y=\"392\" width=\"16\" height=\"46\" rx=\"4\" fill=\"url(#g)\"/>", 152 + i * 26)).collect();
    device(
        name,
        vec![
            ("body", format!("{}<path d=\"{card}\" fill=\"url(#c)\" stroke=\"#1B1F2A\" stroke-width=\"3\"/>", grad("c", "#5A6478", "#2D3442")), glass(0.55, 0.45)),
            ("label", format!("{}<rect x=\"158\" y=\"160\" width=\"196\" height=\"150\" rx=\"20\" fill=\"url(#l)\"/><rect x=\"158\" y=\"160\" width=\"196\" height=\"44\" rx=\"20\" fill=\"#35A0FF\"/><rect x=\"158\" y=\"184\" width=\"196\" height=\"20\" fill=\"#35A0FF\"/>", grad("l", "#FFFFFF", "#DDE3EC")), glass(0.4, 0.0)),
            ("lines", "<rect x=\"182\" y=\"232\" width=\"120\" height=\"12\" rx=\"6\" fill=\"#8E96A1\"/><rect x=\"182\" y=\"258\" width=\"148\" height=\"12\" rx=\"6\" fill=\"#B6BCC6\"/>".into(), flat()),
            ("pins", format!("{}{contacts}", grad("g", "#F5CE63", "#D79A2E")), flat()),
            ("lock", "<rect x=\"112\" y=\"120\" width=\"14\" height=\"48\" rx=\"4\" fill=\"#C9CED6\"/>".into(), flat()),
        ],
    )
}

/// A disc drive with a disc dropping into its slot.
fn optical_drive(name: &str) -> IconDoc {
    device(
        name,
        shifted(26.0, vec![
            ("disc", format!("{}<circle cx=\"256\" cy=\"192\" r=\"152\" fill=\"url(#d)\" stroke=\"#B9BEC6\" stroke-width=\"3\"/><path d=\"M256 192 L132 88 A152 152 0 0 1 256 40 Z\" fill=\"#9FD8FF\" fill-opacity=\"0.5\"/><path d=\"M256 192 L380 296 A152 152 0 0 1 256 344 Z\" fill=\"#FFB3E0\" fill-opacity=\"0.5\"/><circle cx=\"256\" cy=\"192\" r=\"42\" fill=\"#E6E9EE\" stroke=\"#B9BEC6\" stroke-width=\"3\"/><circle cx=\"256\" cy=\"192\" r=\"15\" fill=\"#8E959E\"/>", grad("d", "#F8F9FB", "#C4CAD3")), glass(0.7, 0.3)),
            ("body", format!("{}<rect x=\"40\" y=\"236\" width=\"432\" height=\"176\" rx=\"46\" fill=\"url(#m)\" stroke=\"#8A93A2\" stroke-width=\"3\"/>", grad("m", METAL.0, METAL.1)), glass(0.65, 0.45)),
            ("slot", format!("{}<rect x=\"92\" y=\"282\" width=\"328\" height=\"28\" rx=\"14\" fill=\"url(#s)\"/>", grad("s", "#2A2F38", "#14171C")), flat()),
            ("button", "<rect x=\"92\" y=\"348\" width=\"58\" height=\"18\" rx=\"9\" fill=\"#8C95A3\" fill-opacity=\"0.6\"/>".into(), flat()),
            ("led", lamp(424.0, 357.0, 9.0, "#3FA8FF"), flat()),
        ]),
    )
}

/// A rack server: three units, each with its lamp and the slots of its disks.
fn server(name: &str) -> IconDoc {
    let mut units = String::new();
    let mut slots = String::new();
    let mut lamps = String::new();
    for i in 0..3 {
        let y = 52.0 + i as f32 * 124.0;
        units += &format!("<rect x=\"64\" y=\"{y}\" width=\"384\" height=\"108\" rx=\"30\" fill=\"url(#u)\" stroke=\"#1B2230\" stroke-width=\"3\"/>");
        for k in 0..4 {
            slots += &format!("<rect x=\"{}\" y=\"{}\" width=\"36\" height=\"56\" rx=\"10\" fill=\"#0E131C\" fill-opacity=\"0.55\"/>", 188 + k * 56, y + 26.0);
        }
        lamps += &lamp(114.0, y + 54.0, 11.0, ["#34D26B", "#3FA8FF", "#34D26B"][i]);
    }
    device(
        name,
        vec![
            ("units", format!("{}{units}", grad("u", "#6C7A92", "#3A4457")), glass(0.55, 0.45)),
            ("slots", slots, flat()),
            ("lamps", lamps, flat()),
        ],
    )
}

/// A laptop, open: a dark lid with a lit screen and a light base.
fn laptop(name: &str) -> IconDoc {
    device(
        name,
        vec![
            ("lid", "<rect x=\"92\" y=\"76\" width=\"328\" height=\"246\" rx=\"30\" fill=\"#2A2E37\" stroke=\"#14171C\" stroke-width=\"3\"/>".into(), glass(0.4, 0.35)),
            ("screen", format!("{}<rect x=\"108\" y=\"92\" width=\"296\" height=\"214\" rx=\"16\" fill=\"url(#w)\"/><circle cx=\"230\" cy=\"310\" r=\"0\"/>", "<defs><linearGradient id=\"w\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#7BC4FF\"/><stop offset=\"0.55\" stop-color=\"#8F7BFF\"/><stop offset=\"1\" stop-color=\"#FF8FC4\"/></linearGradient></defs>"), glass(0.35, 0.0)),
            ("base", format!("{}<path d=\"M40 342 H472 V356 Q472 394 436 394 H76 Q40 394 40 356 Z\" fill=\"url(#m)\" stroke=\"#8A93A2\" stroke-width=\"3\"/><rect x=\"196\" y=\"342\" width=\"120\" height=\"13\" rx=\"6.5\" fill=\"#8C95A3\" fill-opacity=\"0.65\"/>", grad("m", METAL.0, METAL.1)), glass(0.65, 0.4)),
        ],
    )
}

/// A phone: a dark slab with a lit screen.
fn phone(name: &str) -> IconDoc {
    device(
        name,
        vec![
            ("body", "<rect x=\"150\" y=\"36\" width=\"212\" height=\"440\" rx=\"54\" fill=\"#2A2E37\" stroke=\"#14171C\" stroke-width=\"3\"/>".into(), glass(0.5, 0.4)),
            ("screen", "<defs><linearGradient id=\"w\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#7BC4FF\"/><stop offset=\"0.55\" stop-color=\"#8F7BFF\"/><stop offset=\"1\" stop-color=\"#FF8FC4\"/></linearGradient></defs><rect x=\"164\" y=\"50\" width=\"184\" height=\"412\" rx=\"42\" fill=\"url(#w)\"/>".into(), glass(0.35, 0.0)),
            ("island", "<rect x=\"222\" y=\"68\" width=\"68\" height=\"22\" rx=\"11\" fill=\"#0C0E12\"/>".into(), flat()),
        ],
    )
}

/// The default icons, each under the freedesktop name that asks for it.
fn defaults() -> Vec<IconDoc> {
    let mut v = vec![
        hued_page("application-octet-stream", "#6F7FA3", lu("binary")),
        hued_page("text-x-generic", "#4C86F0", lu("align-left")),
        hued_page("application-x-executable", "#5B58D6", lu("cpu")),
        hued_page("application-x-sharedlib", "#9A5CF0", lu("puzzle")),
        hued_page("inode-symlink", "#14A39A", lu("link")),
        hued_page("font-x-generic", "#E04A80", lu("type")),
        hued_page("application-vnd.appimage", "#2F8F6B", lu("package-open")),
        hued_page("model-x-generic", "#2BA0D4", lu("box")),
    ];
    v.extend([
        hard_disk("drive-harddisk"),
        usb_stick("drive-removable-media-usb"),
        sd_card("media-flash-sd-mmc"),
        optical_drive("drive-optical"),
        server("network-server"),
        laptop("computer-laptop"),
        phone("phone"),
        folder("folder-remote", &HUES[5], Some("cloud")),
    ]);
    v
}

/// `DEFAULTS=1 kind_icons <sheet.png>`: what the default icons are now (above, light), what they could be (below, light and
/// dark), a group of eight to a block. Nothing is saved.
fn defaults_sheet(out_path: &str) {
    let docs = defaults();
    let saved = icondoc::saved_docs();
    let papirus = memrium_de::apps::IconIndex::build_pack_all("Papirus");
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n: u32 = std::env::var("DEFAULTS_SIZE").ok().and_then(|s| s.parse().ok()).unwrap_or(144);
    let (gap, cols) = (n / 6, 8usize);
    let w = cols as u32 * (n + gap) + gap;
    // a block of one group: light band (now, new) then dark band (new)
    let band = n + gap;
    let block = band * 3 + gap;
    let groups = docs.chunks(cols).count() as u32;
    let mut out = image::RgbaImage::new(w, block * groups);
    for (g, chunk) in docs.chunks(cols).enumerate() {
        let top = g as u32 * block;
        for y in 0..band * 2 + gap / 2 {
            for x in 0..w {
                out.put_pixel(x, top + y, image::Rgba([246, 246, 248, 255]));
            }
        }
        for y in band * 2 + gap / 2..block {
            for x in 0..w {
                out.put_pixel(x, top + y, image::Rgba([30, 30, 34, 255]));
            }
        }
        for (i, d) in chunk.iter().enumerate() {
            let x = (gap + i as u32 * (n + gap)) as i64;
            // now: the document we have saved under this name, else the icon pack's
            let now = match saved.iter().find(|s| s.name == d.name) {
                Some(s) => Some(r.render(s, Appearance::Default, n)),
                None => papirus.load(&d.name, n * 2).map(|img| image::imageops::resize(&img, n, n, image::imageops::FilterType::Lanczos3)),
            };
            if let Some(now) = now {
                image::imageops::overlay(&mut out, &now, x, (top + gap / 2) as i64);
            }
            image::imageops::overlay(&mut out, &r.render(d, Appearance::Default, n), x, (top + band + gap / 2) as i64);
            image::imageops::overlay(&mut out, &r.render(d, Appearance::Dark, n), x, (top + band * 2 + gap) as i64);
        }
    }
    out.save(out_path).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if std::env::var("DEFAULTS").is_ok() {
        defaults_sheet(&args[1]);
        return;
    }
    let mut docs = Vec::new();
    push_folder(&mut docs, "folder", &HUES[0], None);
    for h in &HUES[1..] {
        push_folder(&mut docs, &format!("folder-{}", h.name), h, None);
    }
    for (name, mark) in [
        ("folder-documents", "file-text"),
        ("folder-download", "arrow-down"),
        ("folder-pictures", "image"),
        ("folder-music", "music"),
        ("folder-videos", "clapperboard"),
        ("user-desktop", "monitor"),
        ("user-home", "house"),
        ("folder-publicshare", "users"),
        ("folder-templates", "layout-template"),
        // a folder by what is in it (`fsops::folder_emblem`)
        ("folder-rust", "cog"),
        ("folder-node", "hexagon"),
        ("folder-python", "worm"),
        ("folder-nix", "snowflake"),
        ("folder-code", "code-xml"),
        ("folder-git", "git-branch"),
        ("folder-archive", "archive"),
    ] {
        push_folder(&mut docs, name, &HUES[0], Some(mark));
    }
    push_folder(&mut docs, "inode-directory", &HUES[0], None);
    let archives = [archive("application-x-archive", "#8E959E"), archive("application-zip", "#3F9CF0"), archive("application-x-compressed-tar", "#F5852A")];
    let grey = archives[0].clone();
    docs.extend(archives);
    for alias in ["package-x-generic", "application-x-7z-compressed", "application-vnd.rar"] {
        docs.push(named(&grey, alias));
    }
    docs.push(disc("application-x-cd-image"));
    docs.push(partial("application-x-partial-download"));
    docs.extend(files());

    // `FOLDER_VARIANTS=1`: only the folder designs to choose from, four colours each (nothing is saved)
    let variants = std::env::var("FOLDER_VARIANTS").is_ok();
    if variants {
        docs.clear();
        for v in [7u8, 6, 0] {
            for (h, mark) in [(0, "file-text"), (2, "arrow-down"), (4, "image"), (6, "music")] {
                docs.push(folder_variant(&format!("fv{v}-{}", HUES[h].name), v, &HUES[h], mark));
            }
        }
    }

    if !variants && args.get(2).is_some_and(|a| a == "save") {
        // (`ONLY=a,b,c` keeps just these)
        let only = std::env::var("ONLY").ok();
        docs.retain(|d| only.as_ref().is_none_or(|o| o.split(',').any(|n| n == d.name)));
        for d in &docs {
            if !icondoc::save_generated(d).unwrap() {
                eprintln!("{}: edited since, not overwritten", d.name);
            }
        }
        println!("saved {}", docs.len());
    }

    // (other names of one picture are drawn once on the sheet)
    let mut docs: Vec<&IconDoc> = docs.iter().filter(|d| !docs.iter().take_while(|e| !std::ptr::eq(*e, *d)).any(|e| IconDoc { name: d.name.clone(), ..e.clone() } == **d)).collect();
    // `ONLY=a,b,c`: a sheet of just these (to look at one kind of file closely)
    if let Ok(only) = std::env::var("ONLY") {
        let want: Vec<&str> = only.split(',').collect();
        docs.retain(|d| want.contains(&d.name.as_str()));
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let n = 128u32;
    let gap = 24u32;
    let per_row = std::env::var("COLS").ok().and_then(|s| s.parse().ok()).unwrap_or(9usize);
    let rows = docs.len().div_ceil(per_row);
    let w = per_row as u32 * (n + gap) + gap;
    let h = rows as u32 * (n + gap) + gap;
    let mut out = image::RgbaImage::new(w, h * 2);
    for (half, (look, bg)) in [(Appearance::Default, [246u8, 246, 248]), (Appearance::Dark, [30, 30, 34])].into_iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                out.put_pixel(x, y + half as u32 * h, image::Rgba([bg[0], bg[1], bg[2], 255]));
            }
        }
        for (i, d) in docs.iter().enumerate() {
            let img = r.render(d, look, n);
            // `EXPORT=<dir>`: each picture also as a file (`<name>-light.png` / `-dark.png`), for other tools to draw over
            if let Ok(dir) = std::env::var("EXPORT") {
                let _ = std::fs::create_dir_all(&dir);
                let _ = img.save(format!("{dir}/{}-{}.png", d.name, if half == 0 { "light" } else { "dark" }));
            }
            let x = gap + (i % per_row) as u32 * (n + gap);
            let y = gap + (i / per_row) as u32 * (n + gap) + half as u32 * h;
            image::imageops::overlay(&mut out, &img, x as i64, y as i64);
        }
    }
    out.save(&args[1]).unwrap();
}
