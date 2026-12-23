//! Variants of the Memrium logo on its pink plate, for choosing one: `memrium_logos <sheet.png> [ONLY=k] [save]`.
//! `FLAT=1` (or a folder for the SVGs): flat logos, white on black and black on white. `SCHEMES=1`: every symbol in
//! seven colourings. The sheet is numbered left to right, the default look above the dark one; `save` (with ONLY) keeps the chosen
//! one as the document `memrium` (the one there is moved to icons-backup first).
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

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

/// A colouring of a logo: the plate, and what the white symbol and its pink details become.
struct Scheme {
    top: &'static str,
    bottom: &'static str,
    symbol: &'static str,
    accent: &'static str,
}

const SCHEMES: &[Scheme] = &[
    // pink, as now
    Scheme { top: "#FF7DB9", bottom: "#EC3F8C", symbol: "#FFFFFF", accent: "#EC3F8C" },
    // white plate, pink symbol
    Scheme { top: "#FDFDFD", bottom: "#E4E6E4", symbol: "#EC3F8C", accent: "#FFFFFF" },
    // one tone of pink
    Scheme { top: "#FF7DB9", bottom: "#EC3F8C", symbol: "#FFC4DF", accent: "#C42F70" },
    // black on pink
    Scheme { top: "#FF7DB9", bottom: "#EC3F8C", symbol: "#1A1A1D", accent: "#FF7DB9" },
    // black on white
    Scheme { top: "#FDFDFD", bottom: "#E4E6E4", symbol: "#1A1A1D", accent: "#FFFFFF" },
    // white on black
    Scheme { top: "#2A2A2E", bottom: "#050506", symbol: "#FFFFFF", accent: "#1A1A1D" },
    // colour: sunset to violet
    Scheme { top: "#FFB347", bottom: "#8A3CFF", symbol: "#FFFFFF", accent: "#C04A9A" },
];

fn coloured(layers: &[L], sc: &Scheme) -> Vec<L> {
    layers.iter().map(|(n, body, op, g, d)| (*n, body.replace(W, "#SYMBOL").replace(PINK, sc.accent).replace("#SYMBOL", sc.symbol), *op, *g, *d)).collect()
}

fn doc_in(layers: &[L], sc: &Scheme) -> IconDoc {
    let mut doc = doc_of(&coloured(layers, sc));
    doc.background.default.top = rgb(sc.top);
    doc.background.default.bottom = rgb(sc.bottom);
    doc
}

/// Every colour of a layer turned to the plate's, and every shape grown by a gap: drawn under the next layer, it
/// cuts it free of the ones behind (a flat logo has no transparency to tell overlapping shapes apart).
fn gap_of(body: &str, plate: &str, gap: u32) -> String {
    let mut out = String::new();
    for el in body.split_inclusive("/>") {
        let mut e = el.to_string();
        // every colour is the plate's
        let mut k = 0;
        while let Some(i) = e[k..].find("'#") {
            let at = k + i + 1;
            e.replace_range(at..at + 7, plate);
            k = at + 7;
        }
        if let Some(i) = e.find("stroke-width='") {
            let from = i + 14;
            let to = from + e[from..].find('\'').unwrap();
            let w: u32 = e[from..to].parse().unwrap();
            e.replace_range(from..to, &(w + 2 * gap).to_string());
        } else if let Some(i) = e.rfind("/>") {
            let join = if e.contains("class='pixel'") { "miter" } else { "round" };
            e.insert_str(i, &format!(" stroke='{plate}' stroke-width='{}' stroke-linejoin='{join}'", 2 * gap));
        }
        out += &e;
    }
    out
}

/// A logo flat in two colours, as a plain SVG: `ink` shapes on a `plate` squircle, the details cut out, nothing
/// see-through, no glass and no shadow (for print, a site, a sticker).
fn flat_svg(layers: &[L], plate: &str, ink: &str) -> String {
    // the squircle as a superellipse (|x|^5 + |y|^5 = 1), a hair inside the canvas
    let mut d = String::new();
    for k in 0..256 {
        let t = k as f64 / 256.0 * std::f64::consts::TAU;
        let (c, s) = (t.cos(), t.sin());
        let x = 256.0 + 252.0 * c.signum() * c.abs().powf(0.4);
        let y = 256.0 + 252.0 * s.signum() * s.abs().powf(0.4);
        d += &format!("{}{x:.1} {y:.1} ", if k == 0 { "M" } else { "L" });
    }
    let mut out = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 512 512'><path d='{d}Z' fill='{plate}'/>");
    for (k, (_, body, _, _, _)) in layers.iter().enumerate() {
        // (a detail cut out in the plate's colour needs no gap of its own: it would only grow thick)
        if k > 0 && body.contains(W) {
            out += &gap_of(body, plate, 16);
        }
        out += &body.replace(W, "#INK000").replace(PINK, plate).replace("#INK000", ink);
    }
    out + "</svg>"
}

fn raster(svg: &str, n: u32) -> image::RgbaImage {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).unwrap();
    let mut pm = resvg::tiny_skia::Pixmap::new(n, n).unwrap();
    let k = n as f32 / 512.0;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    let mut img = image::RgbaImage::new(n, n);
    for (p, q) in img.pixels_mut().zip(pm.pixels()) {
        let c = q.demultiply();
        *p = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    img
}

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
        doc.nodes.push(Node { id, name: (*name).into(), kind: Kind::Layer(Layer { svg: (svg(body)).into(), props: Variants::new(props) }) });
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

/// Squares of the pixel bee's grid (8 by 7, 52 px each): (column, row, width, height).
fn cells(list: &[(i32, i32, i32, i32)], colour: &str) -> String {
    // one path, so the dark look's colour reaches every square; `class='pixel'` keeps the flat gap square-cornered
    let d: String = list.iter().map(|(c, r, w, h)| format!("M{} {} h{} v{} h-{} Z ", 48 + c * 52, 74 + r * 52, w * 52, h * 52, w * 52)).collect();
    format!("<path class='pixel' d='{d}' fill='{colour}'/>")
}

const WINGS: &[(i32, i32, i32, i32)] = &[(0, 0, 2, 4), (3, 2, 4, 2)];
const BODY: &[(i32, i32, i32, i32)] = &[(1, 4, 6, 3), (7, 5, 1, 1)];
const STRIPES: &[(i32, i32, i32, i32)] = &[(1, 4, 1, 1), (3, 4, 1, 1), (5, 4, 1, 3)];
const EYES: &[(i32, i32, i32, i32)] = &[(1, 5, 1, 1), (3, 5, 1, 1)];
const MOUTH: &[(i32, i32, i32, i32)] = &[(1, 6, 3, 1)];

/// The pixel bee in its own colours (the user's drawing): blue wings, an orange body with yellow stripes.
fn bee_in_colour() -> Vec<L> {
    vec![
        ("wings", cells(WINGS, "#00A8FF"), 1.0, glass(0.8, 0.12), ""),
        ("body", cells(BODY, "#FF8A00"), 1.0, glass(0.85, 0.15), ""),
        ("stripes", cells(STRIPES, "#FFC20E"), 1.0, detail(), ""),
        ("eyes", cells(EYES, "#0A0A0A"), 1.0, detail(), ""),
        ("mouth", cells(MOUTH, "#FF1A1A"), 1.0, detail(), ""),
    ]
}

fn green(mut doc: IconDoc) -> IconDoc {
    doc.background.default.top = rgb("#B4E22C");
    doc.background.default.bottom = rgb("#1FD15F");
    doc
}

fn variants() -> Vec<(&'static str, Vec<L>)> {
    const J: &str = "stroke='#FFFFFF' stroke-linejoin='round'";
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
        // 13: a blob of jelly with a glint
        ("blob", vec![
            ("blob", format!("<path d='M256 64 C 366 62 448 142 442 252 C 436 366 376 448 252 446 C 128 444 68 362 70 250 C 72 140 150 66 256 64 Z' fill='{W}'/>"), 0.88, glass(0.85, 0.35), "#FF6FB0"),
            ("glint", format!("<ellipse cx='188' cy='162' rx='64' ry='30' fill='{PINK}' transform='rotate(-28 188 162)'/>"), 0.35, detail(), "#FFC4DF"),
        ]),
        // 14: two drops, a big and a small one
        ("twin drops", vec![
            ("big drop", format!("<path d='M200 96 C 262 184 330 246 330 318 A130 130 0 0 1 70 318 C 70 246 138 184 200 96 Z' fill='{W}'/>"), 0.95, glass(0.85, 0.3), "#FF7DB9"),
            ("small drop", format!("<path d='M362 196 C 400 250 442 290 442 334 A80 80 0 0 1 282 334 C 282 290 324 250 362 196 Z' fill='{W}'/>"), 0.7, glass(0.8, 0.4), "#C23A7C"),
        ]),
        // 15: a drop in a window
        ("window drop", vec![
            ("window", format!("<rect x='70' y='70' width='372' height='372' rx='112' fill='none' stroke='{W}' stroke-width='34'/>"), 0.6, glass(0.7, 0.35), "#B0306E"),
            ("drop", format!("<path d='M256 132 C 302 200 356 248 356 304 A100 100 0 0 1 156 304 C 156 248 210 200 256 132 Z' fill='{W}'/>"), 0.97, glass(0.85, 0.25), "#FF7DB9"),
        ]),
        // 16: the pointer
        ("pointer", vec![("pointer", format!("<polygon points='156,82 156,410 236,336 290,448 344,424 290,314 398,314' fill='{W}' stroke='{W}' stroke-width='34' stroke-linejoin='round'/>"), 0.97, glass(0.85, 0.25), "#FF7DB9")]),
        // 17: an M in a hexagon
        ("hexagon", vec![
            ("hexagon", format!("<polygon points='256,58 428,158 428,354 256,454 84,354 84,158' fill='{W}' stroke='{W}' stroke-width='30' stroke-linejoin='round'/>"), 0.95, glass(0.85, 0.25), "#FF7DB9"),
            ("M", stroke("M176 338 V190 L256 286 L336 190 V338", PINK, 50), 0.95, detail(), "#3A0A22"),
        ]),
        // 18: a window and the dock under it
        ("dock", vec![
            ("window", format!("<rect x='118' y='62' width='276' height='168' rx='40' fill='{W}'/>"), 0.55, glass(0.7, 0.4), "#B0306E"),
            ("dock", format!("<rect x='56' y='262' width='400' height='124' rx='62' fill='{W}'/>"), 0.97, glass(0.85, 0.25), "#FF7DB9"),
            ("programs", format!("<path d='M126 324 a34 34 0 1 0 68 0 a34 34 0 1 0 -68 0 Z M222 324 a34 34 0 1 0 68 0 a34 34 0 1 0 -68 0 Z M318 324 a34 34 0 1 0 68 0 a34 34 0 1 0 -68 0 Z' fill='{PINK}'/>"), 0.9, detail(), "#3A0A22"),
        ]),
        // 19: a sprout of two leaves
        ("sprout", vec![
            ("stem", stroke("M256 446 V258", W, 34), 0.8, glass(0.6, 0.3), "#C23A7C"),
            ("left leaf", format!("<path d='M246 318 C 160 318 96 258 96 170 C 184 170 246 226 246 318 Z' fill='{W}'/>"), 0.72, glass(0.75, 0.35), "#D9468E"),
            ("right leaf", format!("<path d='M266 262 C 266 168 330 92 424 92 C 424 194 360 262 266 262 Z' fill='{W}'/>"), 0.97, glass(0.85, 0.25), "#FF8CC6"),
        ]),
        // 20: two lenses overlapping
        ("lens", vec![
            ("left", format!("<circle cx='190' cy='256' r='146' fill='{W}'/>"), 0.55, glass(0.75, 0.4), "#B0306E"),
            ("right", format!("<circle cx='322' cy='256' r='146' fill='{W}'/>"), 0.85, glass(0.85, 0.3), "#FF7DB9"),
        ]),
        // 21: a spark (the Super key's diamond, grown)
        ("spark", vec![
            ("spark", format!("<path d='M236 52 C 256 190 302 236 440 256 C 302 276 256 322 236 460 C 216 322 170 276 32 256 C 170 236 216 190 236 52 Z' fill='{W}'/>"), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("small spark", format!("<path d='M400 58 C 406 100 420 112 462 118 C 420 124 406 136 400 178 C 394 136 380 124 338 118 C 380 112 394 100 400 58 Z' fill='{W}'/>"), 0.75, glass(0.8, 0.35), "#C23A7C"),
        ]),
        // 22: two peaks
        ("peaks", vec![
            ("far peak", format!("<polygon points='206,118 368,398 44,398' fill='{W}' stroke='{W}' stroke-width='44' stroke-linejoin='round'/>"), 0.55, glass(0.7, 0.4), "#B0306E"),
            ("near peak", format!("<polygon points='334,186 468,398 200,398' fill='{W}' stroke='{W}' stroke-width='44' stroke-linejoin='round'/>"), 0.97, glass(0.85, 0.25), "#FF7DB9"),
        ]),
        // 23: programs in a grid, one of them round
        ("grid", vec![
            ("first", format!("<rect x='72' y='72' width='168' height='168' rx='48' fill='{W}'/>"), 0.97, glass(0.85, 0.25), "#FF8CC6"),
            ("fourth", format!("<rect x='272' y='272' width='168' height='168' rx='48' fill='{W}'/>"), 0.97, glass(0.85, 0.25), "#FF7DB9"),
            ("round one", format!("<circle cx='356' cy='156' r='84' fill='{W}'/>"), 0.7, glass(0.8, 0.35), "#E8509A"),
            ("third", format!("<rect x='72' y='272' width='168' height='168' rx='48' fill='{W}'/>"), 0.6, glass(0.7, 0.4), "#B0306E"),
        ]),
        // 24: pebbles in balance
        ("pebbles", vec![
            ("bottom", format!("<ellipse cx='256' cy='378' rx='176' ry='72' fill='{W}'/>"), 0.6, glass(0.7, 0.4), "#B0306E"),
            ("middle", format!("<ellipse cx='246' cy='264' rx='124' ry='56' fill='{W}'/>"), 0.8, glass(0.8, 0.3), "#E0448F"),
            ("top", format!("<ellipse cx='264' cy='166' rx='78' ry='42' fill='{W}'/>"), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 25: a planet in its orbit with a moon
        ("orbit", vec![
            ("orbit", "<circle cx='256' cy='256' r='172' fill='none' stroke='#FFFFFF' stroke-width='30'/>".into(), 0.55, glass(0.7, 0.4), "#9C2A62"),
            ("planet", "<circle cx='256' cy='256' r='94' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("moon", "<circle cx='378' cy='134' r='42' fill='#FFFFFF'/>".into(), 0.9, glass(0.85, 0.3), "#FFB3D6"),
        ]),
        // 26: a crescent and a spark
        ("crescent", vec![
            ("crescent", "<path d='M286 62 A196 196 0 1 0 450 330 A150 150 0 1 1 286 62 Z' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("spark", "<path d='M380 120 C 386 162 400 174 442 180 C 400 186 386 198 380 240 C 374 198 360 186 318 180 C 360 174 374 162 380 120 Z' fill='#FFFFFF'/>".into(), 0.8, glass(0.8, 0.3), "#FFB3D6"),
        ]),
        // 27: an M of pills
        ("pill M", vec![
            ("middle", stroke("M150 166 L256 300 L362 166", W, 72), 0.65, glass(0.7, 0.4), "#B0306E"),
            ("sides", "<path d='M88 158 A39 39 0 0 1 166 158 V362 A39 39 0 0 1 88 362 Z M346 158 A39 39 0 0 1 424 158 V362 A39 39 0 0 1 346 362 Z' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 28: squircles inside each other
        ("nested", vec![
            ("outer", "<rect x='56' y='56' width='400' height='400' rx='132' fill='#FFFFFF'/>".into(), 0.38, glass(0.6, 0.45), "#6E1C45"),
            ("middle", "<rect x='118' y='118' width='276' height='276' rx='92' fill='#FFFFFF'/>".into(), 0.66, glass(0.75, 0.35), "#B0306E"),
            ("inner", "<rect x='180' y='180' width='152' height='152' rx='52' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 29: a jelly bean
        ("jelly bean", vec![
            ("bean", "<path d='M146 136 C 228 76 384 106 414 200 C 444 300 384 424 270 404 C 216 394 222 330 168 330 C 86 330 64 196 146 136 Z' fill='#FFFFFF'/>".into(), 0.9, glass(0.9, 0.35), "#FF6FB0"),
            ("glint", "<ellipse cx='210' cy='158' rx='56' ry='24' fill='#EC3F8C' transform='rotate(-18 210 158)'/>".into(), 0.35, detail(), "#FFC4DF"),
        ]),
        // 30: three waves
        ("waves", vec![
            ("far", stroke("M64 176 C 128 120 192 232 256 176 C 320 120 384 232 448 176", W, 40), 0.5, glass(0.6, 0.4), "#9C2A62"),
            ("middle", stroke("M64 256 C 128 200 192 312 256 256 C 320 200 384 312 448 256", W, 40), 0.75, glass(0.75, 0.35), "#D9468E"),
            ("near", stroke("M64 336 C 128 280 192 392 256 336 C 320 280 384 392 448 336", W, 40), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 31: a leaf
        ("leaf", vec![
            ("leaf", "<path d='M104 408 C 104 222 226 100 424 90 C 424 290 302 408 104 408 Z' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("vein", stroke("M138 374 C 218 294 298 214 384 128", PINK, 16), 0.9, detail(), "#3A0A22"),
        ]),
        // 32: a spiral
        ("spiral", vec![("spiral", stroke("M256 256 a30 30 0 0 1 60 0 a60 60 0 0 1 -120 0 a90 90 0 0 1 180 0 a120 120 0 0 1 -240 0 a150 150 0 0 1 300 0", W, 34), 0.97, glass(0.9, 0.25), "#FF7DB9")]),
        // 33: the Super key: a key cap with the diamond
        ("key cap", vec![
            ("cap", "<rect x='88' y='88' width='336' height='336' rx='84' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("diamond", "<polygon points='256,168 344,256 256,344 168,256' fill='#EC3F8C' stroke='#EC3F8C' stroke-width='26' stroke-linejoin='round'/>".into(), 0.95, detail(), "#3A0A22"),
        ]),
        // 34: a sun
        ("sun", vec![
            ("rays", stroke(&(0..8).map(|k| { let a = k as f64 * std::f64::consts::FRAC_PI_4; format!("M{:.0} {:.0} L{:.0} {:.0} ", 256.0 + 146.0 * a.cos(), 256.0 + 146.0 * a.sin(), 256.0 + 204.0 * a.cos(), 256.0 + 204.0 * a.sin()) }).collect::<String>(), W, 36), 0.72, glass(0.7, 0.35), "#C23A7C"),
            ("sun", "<circle cx='256' cy='256' r='104' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 35: a cloud
        ("cloud", vec![("cloud", "<path d='M146 388 A92 92 0 0 1 136 206 A124 124 0 0 1 366 172 A108 108 0 0 1 372 388 Z' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.3), "#FF7DB9")]),
        // 36: a snowflake (a crystal)
        ("snowflake", vec![("flake", stroke(&(0..6).map(|k| { let a = k as f64 * std::f64::consts::PI / 3.0 - std::f64::consts::FRAC_PI_2; let p = |r: f64, da: f64| (256.0 + r * (a + da).cos(), 256.0 + r * (a + da).sin()); let (x, y) = p(196.0, 0.0); let (bx, by) = p(120.0, 0.0); let (l, m) = p(160.0, -0.32); let (q, t) = p(160.0, 0.32); format!("M256 256 L{x:.0} {y:.0} M{bx:.0} {by:.0} L{l:.0} {m:.0} M{bx:.0} {by:.0} L{q:.0} {t:.0} ") }).collect::<String>(), W, 30), 0.97, glass(0.9, 0.25), "#FF7DB9")]),
        // 37: an M of pixels
        ("pixel M", vec![("pixels", {
            let rows = ["X...X", "XX.XX", "X.X.X", "X...X", "X...X"];
            let mut d = String::new();
            for (r, row) in rows.iter().enumerate() {
                for (c, ch) in row.chars().enumerate() {
                    if ch == 'X' {
                        let (x, y) = (86 + c as i32 * 70, 86 + r as i32 * 70);
                        d += &format!("M{} {y} H{} A14 14 0 0 1 {} {} V{} A14 14 0 0 1 {} {} H{} A14 14 0 0 1 {x} {} V{} A14 14 0 0 1 {} {y} Z ", x + 14, x + 46, x + 60, y + 14, y + 46, x + 46, y + 60, x + 14, y + 46, y + 14, x + 14);
                    }
                }
            }
            format!("<path d='{d}' fill='#FFFFFF'/>")
        }, 0.97, glass(0.85, 0.25), "#FF7DB9")]),
        // 38: a glass cube
        ("cube", vec![
            ("left", "<polygon points='92,166 256,260 256,446 92,352' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='24' stroke-linejoin='round'/>".into(), 0.6, glass(0.7, 0.4), "#9C2A62"),
            ("right", "<polygon points='256,260 420,166 420,352 256,446' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='24' stroke-linejoin='round'/>".into(), 0.8, glass(0.8, 0.3), "#D9468E"),
            ("top", "<polygon points='256,70 420,166 256,260 92,166' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='24' stroke-linejoin='round'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 39: a prism splitting a beam
        ("prism", vec![
            ("beams", stroke("M36 322 L196 262 M318 250 L476 176 M318 262 L476 256 M318 274 L476 336", W, 24), 0.75, glass(0.6, 0.3), "#C23A7C"),
            ("prism", "<polygon points='256,92 414,372 98,372' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='34' stroke-linejoin='round'/>".into(), 0.92, glass(0.9, 0.3), "#FF7DB9"),
        ]),
        // 40: a small m in a circle
        ("circle m", vec![
            ("circle", "<circle cx='256' cy='256' r='194' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("m", stroke("M160 344 V256 A48 48 0 0 1 256 256 V344 M256 256 A48 48 0 0 1 352 256 V344", PINK, 40), 0.95, detail(), "#3A0A22"),
        ]),
        // 41: an eye
        ("eye", vec![
            ("eye", "<path d='M52 256 C 146 124 366 124 460 256 C 366 388 146 388 52 256 Z' fill='#FFFFFF'/>".into(), 0.92, glass(0.9, 0.3), "#FF7DB9"),
            ("iris", "<circle cx='256' cy='256' r='86' fill='#EC3F8C'/>".into(), 0.95, detail(), "#3A0A22"),
            ("glint", "<circle cx='288' cy='224' r='24' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.2), "#FFC4DF"),
        ]),
        // 42: a butterfly
        ("butterfly", vec![
            ("lower left", "<ellipse cx='194' cy='336' rx='66' ry='86' fill='#FFFFFF' transform='rotate(25 194 336)'/>".into(), 0.65, glass(0.75, 0.35), "#B0306E"),
            ("lower right", "<ellipse cx='318' cy='336' rx='66' ry='86' fill='#FFFFFF' transform='rotate(-25 318 336)'/>".into(), 0.65, glass(0.75, 0.35), "#B0306E"),
            ("upper left", "<ellipse cx='176' cy='192' rx='96' ry='122' fill='#FFFFFF' transform='rotate(-32 176 192)'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("upper right", "<ellipse cx='336' cy='192' rx='96' ry='122' fill='#FFFFFF' transform='rotate(32 336 192)'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 43: a flower
        ("flower", vec![
            ("petals", format!("<path d='{}' fill='#FFFFFF'/>", (0..5).map(|k| { let a = k as f64 * std::f64::consts::TAU / 5.0 - std::f64::consts::FRAC_PI_2; let (x, y) = (256.0 + 116.0 * a.cos(), 256.0 + 116.0 * a.sin()); format!("M{:.0} {y:.0} a84 84 0 1 0 168 0 a84 84 0 1 0 -168 0 Z ", x - 84.0) }).collect::<String>()), 0.9, glass(0.85, 0.3), "#FF7DB9"),
            ("middle", "<circle cx='256' cy='256' r='60' fill='#EC3F8C'/>".into(), 0.95, detail(), "#3A0A22"),
        ]),
        // 44: a star with soft points
        ("star", vec![("star", format!("<polygon points='{}' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='44' stroke-linejoin='round'/>", (0..10).map(|k| { let a = k as f64 * std::f64::consts::PI / 5.0 - std::f64::consts::FRAC_PI_2; let r = if k % 2 == 0 { 188.0 } else { 86.0 }; format!("{:.0},{:.0} ", 256.0 + r * a.cos(), 272.0 + r * a.sin()) }).collect::<String>()), 0.97, glass(0.9, 0.25), "#FF7DB9")]),
        // 45: an M on a shield
        ("shield", vec![
            ("shield", "<path d='M256 56 L424 118 V250 C 424 352 352 424 256 458 C 160 424 88 352 88 250 V118 Z' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='20' stroke-linejoin='round'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("M", stroke("M180 334 V200 L256 290 L332 200 V334", PINK, 44), 0.95, detail(), "#3A0A22"),
        ]),
        // 46: a bolt
        ("bolt", vec![("bolt", "<polygon points='296,48 118,292 238,292 206,464 396,206 274,206' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='22' stroke-linejoin='round'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9")]),
        // 47: a seed
        ("seed", vec![
            ("seed", "<ellipse cx='256' cy='256' rx='118' ry='196' fill='#FFFFFF' transform='rotate(38 256 256)'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("line", stroke("M162 376 C 230 300 290 220 350 136", PINK, 18), 0.9, detail(), "#3A0A22"),
        ]),
        // 48: a window with tabs
        ("tabs", vec![
            ("tabs behind", "<path d='M64 196 V120 A32 32 0 0 1 96 88 H178 A32 32 0 0 1 210 120 V196 Z M224 196 V120 A32 32 0 0 1 256 88 H338 A32 32 0 0 1 370 120 V196 Z' fill='#FFFFFF'/>".into(), 0.55, glass(0.7, 0.4), "#9C2A62"),
            ("window", "<rect x='64' y='160' width='384' height='272' rx='44' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 49: a feather
        ("feather", vec![
            ("feather", "<path d='M412 66 C 266 84 152 218 140 378 L118 446 L164 422 C 326 410 430 258 412 66 Z' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("shaft", stroke("M142 420 C 232 302 302 202 386 104", PINK, 14), 0.9, detail(), "#3A0A22"),
        ]),
        // 50: an M of dots
        ("dot M", vec![("dots", format!("<path d='{}' fill='#FFFFFF'/>", [(124, 388), (124, 300), (124, 212), (124, 124), (190, 202), (256, 280), (322, 202), (388, 124), (388, 212), (388, 300), (388, 388)].iter().map(|(x, y)| format!("M{} {y} a34 34 0 1 0 68 0 a34 34 0 1 0 -68 0 Z ", x - 34)).collect::<String>()), 0.97, glass(0.9, 0.25), "#FF7DB9")]),
        // 51: the pixel bee in one colour, the eyes and a stripe cut out
        ("pixel bee", vec![
            ("body", cells(BODY, W), 0.97, glass(0.85, 0.25), "#FF7DB9"),
            ("wings", cells(WINGS, W), 0.6, glass(0.75, 0.4), "#B0306E"),
            ("eyes and stripe", cells(&[EYES, &[(5, 4, 1, 3)]].concat(), PINK), 0.95, detail(), "#3A0A22"),
        ]),
        // 52: an M folded of paper
        ("origami M", vec![
            ("left fold", "<polygon points='100,120 170,150 256,256 256,340' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='16' stroke-linejoin='round'/>".into(), 0.6, glass(0.7, 0.4), "#9C2A62"),
            ("right fold", "<polygon points='412,120 342,150 256,256 256,340' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='16' stroke-linejoin='round'/>".into(), 0.8, glass(0.8, 0.3), "#D9468E"),
            ("legs", "<path d='M100 410 V120 L170 150 V410 Z M412 410 V120 L342 150 V410 Z' fill='#FFFFFF' stroke='#FFFFFF' stroke-width='16' stroke-linejoin='round'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 53: two linked rings
        ("rings", vec![
            ("left ring", "<circle cx='196' cy='256' r='112' fill='none' stroke='#FFFFFF' stroke-width='44'/>".into(), 0.65, glass(0.75, 0.4), "#B0306E"),
            ("right ring", "<circle cx='316' cy='256' r='112' fill='none' stroke='#FFFFFF' stroke-width='44'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 54: a memory chip with an M
        ("chip", vec![
            ("pins", stroke(&[180, 230, 282, 332].iter().map(|v| format!("M{v} 136 V84 M{v} 376 V428 M136 {v} H84 M376 {v} H428 ")).collect::<String>(), W, 24), 0.65, glass(0.7, 0.35), "#B0306E"),
            ("chip", "<rect x='136' y='136' width='240' height='240' rx='44' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("M", stroke("M206 308 V204 L256 262 L306 204 V308", PINK, 30), 0.95, detail(), "#3A0A22"),
        ]),
        // 55: a window with an M
        ("window M", vec![
            ("window", "<rect x='64' y='92' width='384' height='328' rx='60' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("buttons", "<path d='M102 146 a16 16 0 1 0 32 0 a16 16 0 1 0 -32 0 Z M146 146 a16 16 0 1 0 32 0 a16 16 0 1 0 -32 0 Z M190 146 a16 16 0 1 0 32 0 a16 16 0 1 0 -32 0 Z' fill='#EC3F8C'/>".into(), 0.95, detail(), "#3A0A22"),
            ("M", stroke("M176 366 V242 L256 318 L336 242 V366", PINK, 40), 0.95, detail(), "#3A0A22"),
        ]),
        // 56: a pinwheel
        ("pinwheel", (0..4).map(|k| {
            let (op, dark) = [(0.97, "#FF8CC6"), (0.8, "#E0448F"), (0.62, "#B0306E"), (0.85, "#D9468E")][k];
            (["blade 1", "blade 2", "blade 3", "blade 4"][k], format!("<path d='M256 256 V72 A92 92 0 0 1 256 256 Z' fill='#FFFFFF' transform='rotate({} 256 256)'/>", k * 90), op, glass(0.85, 0.3), dark)
        }).collect()),
        // 57: a bookmark with an M
        ("bookmark", vec![
            ("bookmark", format!("<path d='M146 64 H366 A30 30 0 0 1 396 94 V448 L256 352 L116 448 V94 A30 30 0 0 1 146 64 Z' fill='#FFFFFF' {J} stroke-width='20'/>"), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("M", stroke("M196 254 V150 L256 216 L316 150 V254", PINK, 34), 0.95, detail(), "#3A0A22"),
        ]),
        // 58: an hourglass
        ("hourglass", vec![
            ("top", format!("<path d='M136 84 H376 L256 250 Z' fill='#FFFFFF' {J} stroke-width='30'/>"), 0.55, glass(0.7, 0.4), "#9C2A62"),
            ("sand", format!("<path d='M256 262 L376 428 H136 Z' fill='#FFFFFF' {J} stroke-width='30'/>"), 0.97, glass(0.9, 0.25), "#FF8CC6"),
            ("bars", stroke("M100 66 H412 M100 446 H412", W, 30), 0.85, glass(0.8, 0.3), "#D9468E"),
        ]),
        // 59: a speech bubble
        ("bubble", vec![
            ("bubble", "<path d='M136 92 H376 A76 76 0 0 1 452 168 V300 A76 76 0 0 1 376 376 H236 L148 444 V376 H136 A76 76 0 0 1 60 300 V168 A76 76 0 0 1 136 92 Z' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("dots", "<path d='M146 234 a28 28 0 1 0 56 0 a28 28 0 1 0 -56 0 Z M228 234 a28 28 0 1 0 56 0 a28 28 0 1 0 -56 0 Z M310 234 a28 28 0 1 0 56 0 a28 28 0 1 0 -56 0 Z' fill='#EC3F8C'/>".into(), 0.95, detail(), "#3A0A22"),
        ]),
        // 60: a magnet
        ("magnet", vec![
            ("magnet", "<path d='M140 150 V260 A116 116 0 0 0 372 260 V150' fill='none' stroke='#FFFFFF' stroke-width='96'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("tips", "<path d='M92 76 H188 V146 H92 Z M324 76 H420 V146 H324 Z' fill='#FFFFFF'/>".into(), 0.6, glass(0.7, 0.4), "#9C2A62"),
        ]),
        // 61: a crown
        ("crown", vec![
            ("crown", format!("<polygon points='96,388 78,156 178,256 256,108 334,256 434,156 416,388' fill='#FFFFFF' {J} stroke-width='30'/>"), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("gems", "<path d='M154 330 a22 22 0 1 0 44 0 a22 22 0 1 0 -44 0 Z M234 330 a22 22 0 1 0 44 0 a22 22 0 1 0 -44 0 Z M314 330 a22 22 0 1 0 44 0 a22 22 0 1 0 -44 0 Z' fill='#EC3F8C'/>".into(), 0.95, detail(), "#3A0A22"),
        ]),
        // 62: a heart of jelly
        ("heart", vec![
            ("heart", "<path d='M256 440 C 120 348 58 270 58 188 A100 100 0 0 1 256 150 A100 100 0 0 1 454 188 C 454 270 392 348 256 440 Z' fill='#FFFFFF'/>".into(), 0.93, glass(0.9, 0.3), "#FF6FB0"),
            ("glint", "<ellipse cx='150' cy='178' rx='44' ry='22' fill='#EC3F8C' transform='rotate(-36 150 178)'/>".into(), 0.35, detail(), "#FFC4DF"),
        ]),
        // 63: a lotus
        ("lotus", vec![
            ("sides", "<path d='M256 390 C 160 390 92 310 76 204 C 170 214 240 284 256 390 Z M256 390 C 352 390 420 310 436 204 C 342 214 272 284 256 390 Z' fill='#FFFFFF'/>".into(), 0.65, glass(0.75, 0.4), "#B0306E"),
            ("middle", "<path d='M256 88 C 322 168 322 306 256 392 C 190 306 190 168 256 88 Z' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 64: a tulip
        ("tulip", vec![
            ("stem and leaf", "<path d='M241 300 H271 V440 A15 15 0 0 1 241 440 Z M248 432 C 190 430 150 398 138 344 C 200 346 240 378 248 432 Z' fill='#FFFFFF'/>".into(), 0.65, glass(0.7, 0.4), "#9C2A62"),
            ("flower", format!("<path d='M150 96 L204 154 L256 86 L308 154 L362 96 V222 A106 106 0 0 1 150 222 Z' fill='#FFFFFF' {J} stroke-width='22'/>"), 0.97, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 65: a mushroom
        ("mushroom", vec![
            ("stem", "<path d='M196 262 H316 L334 414 A32 32 0 0 1 302 446 H210 A32 32 0 0 1 178 414 Z' fill='#FFFFFF'/>".into(), 0.7, glass(0.75, 0.35), "#B0306E"),
            ("cap", format!("<path d='M72 272 A184 176 0 0 1 440 272 Z' fill='#FFFFFF' {J} stroke-width='24'/>"), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("spots", "<path d='M164 196 a30 30 0 1 0 60 0 a30 30 0 1 0 -60 0 Z M274 152 a22 22 0 1 0 44 0 a22 22 0 1 0 -44 0 Z M332 226 a20 20 0 1 0 40 0 a20 20 0 1 0 -40 0 Z' fill='#EC3F8C'/>".into(), 0.9, detail(), "#3A0A22"),
        ]),
        // 66: a rainbow of three arcs
        ("arcs", vec![
            ("outer", stroke("M66 390 A190 190 0 0 1 446 390", W, 44), 0.5, glass(0.65, 0.4), "#9C2A62"),
            ("middle", stroke("M130 390 A126 126 0 0 1 382 390", W, 44), 0.75, glass(0.75, 0.35), "#D9468E"),
            ("inner", stroke("M194 390 A62 62 0 0 1 318 390", W, 44), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 67: a circle of two halves
        ("halves", vec![
            ("dim half", "<path d='M256 66 A190 190 0 0 1 256 446 A95 95 0 0 0 256 256 A95 95 0 0 1 256 66 Z' fill='#FFFFFF'/>".into(), 0.55, glass(0.7, 0.4), "#9C2A62"),
            ("bright half", "<path d='M256 66 A190 190 0 0 0 256 446 A95 95 0 0 0 256 256 A95 95 0 0 1 256 66 Z' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 68: a keyhole
        ("keyhole", vec![
            ("disc", "<circle cx='256' cy='256' r='194' fill='#FFFFFF'/>".into(), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("keyhole", "<path d='M256 132 A66 66 0 0 1 294 252 L322 380 H190 L218 252 A66 66 0 0 1 256 132 Z' fill='#EC3F8C' stroke='#EC3F8C' stroke-width='12' stroke-linejoin='round'/>".into(), 0.95, detail(), "#3A0A22"),
        ]),
        // 69: an M with a drop over it
        ("drop over M", vec![
            ("M", stroke("M112 428 V244 L256 376 L400 244 V428", W, 58), 0.97, glass(0.9, 0.25), "#FF7DB9"),
            ("drop", "<path d='M256 56 C 290 104 318 136 318 174 A62 62 0 0 1 194 174 C 194 136 222 104 256 56 Z' fill='#FFFFFF'/>".into(), 0.85, glass(0.85, 0.3), "#FFB3D6"),
        ]),
        // 70: four quarter circles
        ("quarters", vec![
            ("top left", "<path d='M96 96 H256 A160 160 0 0 1 96 256 Z' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
            ("top right", "<path d='M416 96 V256 A160 160 0 0 1 256 96 Z' fill='#FFFFFF'/>".into(), 0.6, glass(0.7, 0.4), "#9C2A62"),
            ("bottom left", "<path d='M96 416 V256 A160 160 0 0 1 256 416 Z' fill='#FFFFFF'/>".into(), 0.75, glass(0.8, 0.35), "#C23A7C"),
            ("bottom right", "<path d='M416 416 H256 A160 160 0 0 1 416 256 Z' fill='#FFFFFF'/>".into(), 0.88, glass(0.85, 0.3), "#E0448F"),
        ]),
        // 71: an open book
        ("book", vec![
            ("left page", "<path d='M248 144 C 196 108 130 98 66 114 V396 C 130 380 196 388 248 424 Z' fill='#FFFFFF'/>".into(), 0.7, glass(0.75, 0.35), "#B0306E"),
            ("right page", "<path d='M264 144 C 316 108 382 98 446 114 V396 C 382 380 316 388 264 424 Z' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 72: a tag
        ("tag", vec![
            ("tag", format!("<path d='M92 230 V112 A20 20 0 0 1 112 92 H230 L420 282 A28 28 0 0 1 420 322 L322 420 A28 28 0 0 1 282 420 Z' fill='#FFFFFF' {J} stroke-width='24'/>"), 0.95, glass(0.9, 0.25), "#FF7DB9"),
            ("hole", "<circle cx='176' cy='176' r='32' fill='#EC3F8C'/>".into(), 0.95, detail(), "#3A0A22"),
        ]),
        // 73: a bell
        ("bell", vec![
            ("clapper", "<circle cx='256' cy='412' r='38' fill='#FFFFFF'/>".into(), 0.7, glass(0.75, 0.35), "#B0306E"),
            ("bell", format!("<path d='M256 62 A30 30 0 0 1 286 92 C 362 110 386 176 386 256 V322 L428 374 H84 L126 322 V256 C 126 176 150 110 226 92 A30 30 0 0 1 256 62 Z' fill='#FFFFFF' {J} stroke-width='16'/>"), 0.97, glass(0.9, 0.25), "#FF7DB9"),
        ]),
        // 74: three chevrons
        ("chevrons", vec![
            ("top", stroke("M100 120 L256 230 L412 120", W, 50), 0.5, glass(0.65, 0.4), "#9C2A62"),
            ("middle", stroke("M100 210 L256 320 L412 210", W, 50), 0.75, glass(0.75, 0.35), "#D9468E"),
            ("bottom", stroke("M100 300 L256 410 L412 300", W, 50), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
        // 75: a comet
        ("comet", vec![
            ("tail", "<path d='M262 104 C 196 200 136 306 70 442 C 206 380 314 320 408 252 Z' fill='#FFFFFF'/>".into(), 0.5, glass(0.65, 0.45), "#9C2A62"),
            ("head", "<circle cx='334' cy='178' r='100' fill='#FFFFFF'/>".into(), 0.97, glass(0.9, 0.25), "#FF8CC6"),
        ]),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let only: Option<usize> = std::env::var("ONLY").ok().and_then(|v| v.parse().ok());
    let mut r = Renderer::new();
    r.tune = load_tune();
    // (FROM=13: only the variants from the 13th on)
    let from: usize = std::env::var("FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let all: Vec<_> = variants().into_iter().enumerate().filter(|(k, _)| only.is_none_or(|o| o == k + 1) && k + 1 >= from).collect();
    if std::env::var_os("BEE").is_some() {
        // the drawing as it is, then in glass on green (default, dark), in one colour on pink (default, dark), flat
        let n = 256u32;
        let pad = 20i64;
        let mono = &variants()[50].1;
        let coloured = bee_in_colour();
        let mut plain = String::new();
        for (_, body, _, _, _) in &coloured {
            plain += body;
        }
        let mut green_flat = flat_svg(&[], "#5BD84A", W);
        green_flat.insert_str(green_flat.len() - 6, &plain);
        let pics = [
            raster(&green_flat, n),
            r.render(&green(doc_of(&coloured)), Appearance::Default, n),
            r.render(&green(doc_of(&coloured)), Appearance::Dark, n),
            r.render(&doc_of(mono), Appearance::Default, n),
            r.render(&doc_of(mono), Appearance::Dark, n),
            raster(&flat_svg(mono, "#000000", W), n),
            raster(&flat_svg(mono, "#FFFFFF", "#000000"), n),
        ];
        let cell = n as i64 + pad;
        let mut sheet = image::RgbaImage::from_pixel((cell * pics.len() as i64 + pad) as u32, (n as i64 + 2 * pad) as u32, image::Rgba([132, 134, 140, 255]));
        for (k, img) in pics.iter().enumerate() {
            image::imageops::overlay(&mut sheet, img, pad + k as i64 * cell, pad);
        }
        sheet.save(&args[1]).unwrap();
        return;
    }
    if std::env::var_os("FLAT").is_some() {
        // white on black above, black on white below; six symbols a row (FLAT=<dir> also writes the SVGs there)
        let n = 200u32;
        let pad = 18i64;
        let cell = n as i64 + pad;
        let rows = (all.len() as i64 + 5) / 6;
        let mut sheet = image::RgbaImage::from_pixel((cell * 6 + pad) as u32, (cell * rows * 2 + pad * 2) as u32, image::Rgba([132, 134, 140, 255]));
        for (c, (plate, ink)) in [("#000000", "#FFFFFF"), ("#FFFFFF", "#000000")].iter().enumerate() {
            for (j, (_, (_, layers))) in all.iter().enumerate() {
                let svg = flat_svg(layers, plate, ink);
                if let Ok(dir) = std::env::var("FLAT") {
                    if dir != "1" {
                        std::fs::create_dir_all(&dir).unwrap();
                        std::fs::write(format!("{dir}/memrium-logo-{:02}-{}.svg", all[j].0 + 1, if c == 0 { "white-on-black" } else { "black-on-white" }), &svg).unwrap();
                    }
                }
                let img = raster(&svg, n);
                let y = pad + c as i64 * (cell * rows + pad) + (j as i64 / 6) * cell;
                image::imageops::overlay(&mut sheet, &img, pad + (j as i64 % 6) * cell, y);
            }
        }
        sheet.save(&args[1]).unwrap();
        return;
    }
    if std::env::var_os("SCHEMES").is_some() {
        let n = 160u32;
        let pad = 16i64;
        let cell = n as i64 + pad;
        let mut sheet = image::RgbaImage::from_pixel((cell * SCHEMES.len() as i64 + pad) as u32, (cell * all.len() as i64 + pad) as u32, image::Rgba([132, 134, 140, 255]));
        for (j, (_, (_, layers))) in all.iter().enumerate() {
            for (c, sc) in SCHEMES.iter().enumerate() {
                let img = r.render(&doc_in(layers, sc), Appearance::Default, n);
                image::imageops::overlay(&mut sheet, &img, pad + c as i64 * cell, pad + j as i64 * cell);
            }
        }
        sheet.save(&args[1]).unwrap();
        return;
    }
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
            // OUT=<dir>: the README pictures too (256 px, default and dark)
            if let Ok(dir) = std::env::var("OUT") {
                r.render(&doc, Appearance::Default, 256).save(format!("{dir}/icon.png")).unwrap();
                r.render(&doc, Appearance::Dark, 256).save(format!("{dir}/icon-dark.png")).unwrap();
            }
        }
    }
    sheet.save(&args[1]).unwrap();
}

fn dirs_backup() -> std::path::PathBuf {
    let p = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/memrium/icons-backup");
    std::fs::create_dir_all(&p).unwrap();
    p
}
