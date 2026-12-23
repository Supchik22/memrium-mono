//! Icons of games, close to the pictures Steam gives them: the Half-Life and Team Fortress families, Counter-Strike, Day of Defeat, Deadlock, LIMBO, CRUMB.
//! `game_icons <out.png> [save]`: every look of each, and small sizes of the first. (S.T.A.L.K.E.R.: stalker_icons.rs.)
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

#[path = "stalker_icons.rs"]
#[allow(dead_code)]
pub mod stalker_icons;
use stalker_icons::{blur, clouds, rough};

/// How a layer is made: a raised piece, paint with no glass of its own (the renderer dresses it lightly), or the bare picture (pixels must stay square).
#[derive(Clone, Copy, PartialEq)]
pub enum Made {
    Piece,
    Paint,
    #[allow(dead_code)]
    Bare,
}

/// An icon of `layers` (the insides of SVGs of 512) on a plate that goes from one colour to the other.
pub fn icon(name: &str, plate: [&str; 2], layers: Vec<(&str, String, Made)>) -> IconDoc {
    let rgb = |h: &str| -> [f32; 3] {
        let v = u32::from_str_radix(&h[1..], 16).unwrap();
        [16, 8, 0].map(|k| (v >> k & 255) as f32 / 255.0)
    };
    let mut doc = on_dark(name, plate.map(rgb), ["#FFFFFF", "#FFFFFF"], &[]);
    // (a plate of the game's own colour stays that in the dark look, a shade deeper)
    let under = doc.background.default;
    doc.background.set(Appearance::Dark, Background { top: under.top.map(|v| v * 0.8), bottom: under.bottom.map(|v| v * 0.7), ..under }, &|_, d| *d);
    for (layer, body, made) in layers {
        let glass = match made {
            Made::Piece => Glass { enabled: true, specular: 0.4, shadow_amount: 0.45, ..Glass::default() },
            Made::Bare => Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() },
            Made::Paint => Glass { enabled: false, ..Glass::default() },
        };
        let props = Props { glass, ..Props::default() };
        let id = doc.next_id;
        doc.next_id += 1;
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>");
        let mut node = Node { id, name: layer.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(props) }) };
        // the clear and tinted looks only recolour the picture
        let plain = Props { glass: Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() }, ..props };
        for look in [Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark] {
            node.props_mut().pin(look, plain);
        }
        doc.nodes.push(node);
    }
    doc
}

pub fn down(id: &str, y: [f32; 2], colours: &[&str]) -> String {
    let last = (colours.len() - 1).max(1) as f32;
    let stops: String = colours.iter().enumerate().map(|(i, c)| format!("<stop offset=\"{}\" stop-color=\"{c}\"/>", i as f32 / last)).collect();
    format!("<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{}\" x2=\"0\" y2=\"{}\">{stops}</linearGradient>", y[0], y[1])
}

pub fn disc(x: f32, y: f32, r: f32, paint: &str) -> String {
    format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{paint}\"/>")
}

pub fn ring(r: f32, width: f32, paint: &str) -> String {
    format!("<circle cx=\"256\" cy=\"256\" r=\"{r}\" fill=\"none\" stroke=\"{paint}\" stroke-width=\"{width}\"/>")
}

/// The lambda of Half-Life, drawn on the 32 squares of the first game's icon: its middle at (x, y), a square `s` wide, made `bolder` all round.
pub fn lambda(x: f32, y: f32, s: f32, bolder: f32, paint: &str) -> String {
    let points = [(12.1, 5.3), (15.9, 5.3), (22.5, 20.2), (24.4, 19.4), (25.3, 21.6), (21.2, 23.4), (16.5, 12.8), (11.3, 23.1), (8.1, 23.1), (15.2, 9.8), (14.3, 7.8), (12.1, 7.8)];
    let points: String = points.iter().map(|(a, b)| format!("{:.1},{:.1} ", x + (a - 16.0) * s, y + (b - 16.0) * s)).collect();
    format!("<polygon points=\"{points}\" fill=\"{paint}\" stroke=\"{paint}\" stroke-width=\"{bolder}\"/>")
}

/// The four quarters of the Team Fortress sign, turned by `turn` degrees.
fn quarters(rim: f32, middle: f32, gap: f32, turn: f32, paint: &str) -> String {
    let (far, near) = ((rim * rim - gap * gap).sqrt(), (middle * middle - gap * gap).max(0.0).sqrt().max(gap));
    let inner = if middle > gap * 1.5 { format!("L{near:.1} {gap} A{middle} {middle} 0 0 1 {gap} {near:.1}") } else { format!("L{gap} {gap}") };
    let start = if middle > gap * 1.5 { near } else { gap };
    (0..4).map(|i| format!("<path d=\"M{gap} {start:.1} L{gap} {far:.1} A{rim} {rim} 0 0 0 {far:.1} {gap} {inner} Z\" transform=\"translate(256 256) rotate({})\" fill=\"{paint}\" stroke=\"{paint}\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", turn + i as f32 * 90.0)).collect()
}

/// A big circle drawn out to a small one ([x, y, radius] each): straight sides that touch both.
fn drop(big: [f32; 3], small: [f32; 3]) -> String {
    let (dx, dy) = (small[0] - big[0], small[1] - big[1]);
    let (along, off) = (dy.atan2(dx), ((big[2] - small[2]) / dx.hypot(dy)).acos());
    let at = |c: [f32; 3], a: f32| format!("{:.1} {:.1}", c[0] + a.cos() * c[2], c[1] + a.sin() * c[2]);
    let (left, right) = (along - off, along + off);
    format!("M{} L{} A{} {} 0 0 1 {} L{} A{} {} 0 1 1 {} Z", at(big, left), at(small, left), small[2], small[2], at(small, right), at(big, right), big[2], big[2], at(big, left))
}

/// A smooth closed line through `points`.
pub fn smooth(points: &[(f32, f32)]) -> String {
    let n = points.len();
    let mut d = format!("M{} {} ", points[0].0, points[0].1);
    for i in 0..n {
        let (a, b, c, e) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n], points[(i + 2) % n]);
        d += &format!("C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} ", b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0, c.0 - (e.0 - b.0) / 6.0, c.1 - (e.1 - b.1) / 6.0, c.0, c.1);
    }
    d + "Z"
}

/// The soldier of the first Counter-Strikes, `h` high, his box's middle at (x, y).
fn soldier(x: f32, y: f32, h: f32, paint: &str) -> String {
    let text = include_str!("../../assets/logos/counterstrike-classic.svg");
    let size: Vec<f32> = text.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect();
    let body = &text[text.find("<g").unwrap()..text.find("</svg>").unwrap()];
    let s = h / size[3];
    // (he stands in the left part of the box: the logo's next letter was beside him)
    // (cut out of the paint: a gradient of the canvas would be scaled with him)
    format!("<mask id=\"man\"><g fill=\"#fff\" transform=\"translate({} {}) scale({s})\">{body}</g></mask><rect width=\"512\" height=\"512\" fill=\"{paint}\" mask=\"url(#man)\"/>", x - size[2] * 0.48 * s, y - size[3] * 0.5 * s)
}

fn games() -> Vec<IconDoc> {
    use Made::*;
    let night = ["#2E2E30", "#050506"];
    let mut list = vec![half_life(), IconDoc { name: "steam_icon_280".into(), ..half_life() }];

    let green = down("g", [40.0, 472.0], &["#7DF07A", "#1FD52E"]);
    list.push(icon("steam_icon_50", night, vec![
        ("glow", down("p", [0.0, 512.0], &["#202421", "#040605"]) + &blur("b", 16.0) + "<rect width=\"512\" height=\"512\" fill=\"url(#p)\"/><g filter=\"url(#b)\" opacity=\"0.75\">" + &ring(200.0, 40.0, "#12A61E") + &lambda(256.0, 256.0, 14.4, 14.0, "#12A61E") + "</g>", Paint),
        ("ring", green.clone() + &ring(200.0, 31.0, "url(#g)"), Piece),
        ("lambda", green + &lambda(256.0, 256.0, 14.4, 2.0, "url(#g)"), Piece),
    ]));
    list.push(icon("steam_icon_130", night, vec![
        ("disc", down("g", [40.0, 472.0], &["#5CB0FF", "#1F74EA"]) + &disc(256.0, 256.0, 212.0, "url(#g)"), Piece),
        ("lambda", lambda(256.0, 262.0, 15.2, 16.0, "#060A14"), Paint),
    ]));

    // Half-Life 2: a badge drawn out to its number; the deathmatch has the same one, brighter
    let badge = |name: &str, steel: [&str; 2], gold: [&str; 3]| icon(name, night, vec![
        ("steel", down("g", [70.0, 480.0], &steel) + &format!("<path d=\"{}\" fill=\"url(#g)\"/>", drop([226.0, 284.0, 184.0], [418.0, 128.0, 54.0])), Piece),
        ("gold", down("g", [120.0, 440.0], &gold) + &disc(226.0, 284.0, 156.0, "#1C1A17") + &disc(226.0, 284.0, 149.0, "url(#g)"), Piece),
        ("lambda", lambda(228.0, 288.0, 10.6, 9.0, "#2A2218"), Paint),
        ("two", "<path d=\"M394 118 Q396 92 420 92 Q444 93 441 117 Q438 134 395 170 H443\" fill=\"none\" stroke=\"#F3CF4A\" stroke-width=\"17\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>".into(), Paint),
    ]);
    list.push(badge("steam_icon_220", ["#8B8B88", "#4C4C4B"], ["#F0CE5E", "#E2AB1E", "#C98A08"]));
    list.push(badge("steam_icon_320", ["#A2A2A0", "#565655"], ["#FFE070", "#F8BC22", "#E89A08"]));

    list.push(team_fortress());
    let gold = quarters(212.0, 0.0, 56.0, 0.0, "url(#g)");
    let old = |id: &str, seed: u32, rgb: [f32; 3], cut: f32| clouds(id, 0.03, seed, rgb, 4.0, cut) + &quarters(212.0, 0.0, 56.0, 0.0, "#fff").replacen("<path", &format!("<g filter=\"url(#{id})\"><path"), 1) + "</g>";
    list.push(icon("steam_icon_20", night, vec![("quarters", down("g", [44.0, 468.0], &["#E3BE4E", "#C8962A"]) + &gold, Piece), ("rust", old("n", 5, [0.24, 0.18, 0.04], 0.54) + &old("m", 12, [1.0, 0.92, 0.55], 0.6), Paint)]));
    list.push(icon("steam_icon_3545060", ["#5B341C", "#2A120A"], vec![("quarters", down("g", [60.0, 452.0], &["#F4EBC4", "#E2D3A0"]) + &quarters(200.0, 88.0, 30.0, 8.0, "url(#g)"), Piece)]));

    // Deadlock: the wheel with an eye
    let spokes: String = (0..8).map(|i| format!("<path d=\"M0 -40 V-186\" transform=\"translate(256 256) rotate({})\" stroke=\"#2B221C\" stroke-width=\"8\"/>", i * 45)).collect();
    list.push(icon("steam_icon_1422450", ["#39414F", "#15181F"], vec![
        ("wheel", down("g", [40.0, 472.0], &["#FFF4DC", "#EAD5AC"]) + &disc(256.0, 256.0, 212.0, "url(#g)"), Piece),
        ("spokes", ring(184.0, 9.0, "#2B221C") + &spokes + "<path d=\"M112 256 Q186 172 256 172 Q326 172 400 256 Q326 340 256 340 Q186 340 112 256 Z\" fill=\"#241A19\"/>", Paint),
        ("eye", ring(41.0, 17.0, "#FFF4DC") + &disc(256.0, 256.0, 30.0, "#0B0808"), Paint),
    ]));

    // Day of Defeat: half a star, half a cross
    let side = "M326 232 H404 Q470 226 530 176 V-20 H372 Q332 50 326 120 Z";
    list.push(icon("steam_icon_30", ["#0A5A14", "#003A06"], vec![
        ("fields", down("a", [0.0, 512.0], &["#0E6B1A", "#003A06"]) + "<radialGradient id=\"r\" cx=\"0.4\" cy=\"0.5\" r=\"0.75\"><stop offset=\"0\" stop-color=\"#FF2A20\"/><stop offset=\"1\" stop-color=\"#A80505\"/></radialGradient><rect width=\"256\" height=\"512\" fill=\"url(#a)\"/><rect x=\"256\" width=\"256\" height=\"512\" fill=\"#0A0A0A\"/>" + &format!("<path d=\"{side}\" fill=\"url(#r)\" stroke=\"#FFF1EE\" stroke-width=\"13\" stroke-linejoin=\"round\"/><g transform=\"matrix(1 0 0 -1 0 512)\"><path d=\"{side}\" fill=\"url(#r)\" stroke=\"#FFF1EE\" stroke-width=\"13\" stroke-linejoin=\"round\"/></g>"), Paint),
        ("star", down("g", [20.0, 490.0], &["#FFFFFF", "#DDE4DD"]) + "<path d=\"M256 24 V338 L62 474 L132 280 L16 182 L170 180 Z\" fill=\"url(#g)\"/>", Piece),
    ]));

    // LIMBO: the boy in the fog
    let boy = smooth(&[(191.0, 530.0), (208.0, 469.0), (238.0, 438.0), (211.0, 405.0), (151.0, 362.0), (95.0, 314.0), (70.0, 262.0), (65.0, 215.0), (76.0, 171.0), (103.0, 139.0), (147.0, 107.0), (207.0, 79.0), (238.0, 70.0), (274.0, 69.0), (318.0, 48.0), (354.0, 60.0), (390.0, 72.0), (419.0, 99.0), (403.0, 112.0), (398.0, 143.0), (374.0, 171.0), (386.0, 215.0), (400.0, 270.0), (401.0, 318.0), (382.0, 358.0), (342.0, 398.0), (320.0, 431.0), (338.0, 465.0), (358.0, 530.0)]);
    list.push(icon("steam_icon_48000", ["#6E6E6E", "#3A3A3A"], vec![
        ("fog", blur("b", 7.0) + "<radialGradient id=\"g\" cx=\"0.55\" cy=\"0.45\" r=\"0.72\"><stop offset=\"0\" stop-color=\"#A2A2A2\"/><stop offset=\"0.55\" stop-color=\"#6C6C6C\"/><stop offset=\"1\" stop-color=\"#262626\"/></radialGradient><rect width=\"512\" height=\"512\" fill=\"url(#g)\"/>" + &format!("<path d=\"{boy}\" fill=\"#000\" filter=\"url(#b)\" opacity=\"0.7\"/><path d=\"{boy}\" fill=\"#050505\"/><g fill=\"#fff\"><g filter=\"url(#b)\"><circle cx=\"284\" cy=\"274\" r=\"22\"/><circle cx=\"371\" cy=\"246\" r=\"19\"/></g><circle cx=\"284\" cy=\"274\" r=\"15\"/><circle cx=\"371\" cy=\"246\" r=\"13\"/></g>"), Paint),
    ]));

    // CRUMB: a chip on its legs
    let leg = |x: f32, y: f32, to: f32| format!("<path d=\"M{x} {y} V{to}\" stroke=\"#FFFFFF\" stroke-width=\"18\" stroke-linecap=\"round\"/>");
    let shoulder = |x: f32, y: f32| format!("<path d=\"M{x} {y} l64 17 l-4 34 l-9 8 v26 q-16 8 -34 -4 v-28 l-15 -14 Z\" fill=\"#FFFFFF\"/>");
    let chip = "<path d=\"M133 258 L165 330 L407 398 L410 338 Z\" fill=\"#C9D3DA\"/><path d=\"M406 248 L496 170 L512 220 L508 318 L408 398 Z\" fill=\"#EDF3F7\"/><path d=\"M153 177 L406 248 L410 338 L133 258 Z\" fill=\"#F6FAFC\"/><path d=\"M153 177 L185 150 Q206 154 214 143 L216 125 L246 97 L496 170 L406 248 Z\" fill=\"#FFFFFF\"/><path d=\"M153 177 L406 248 L496 170\" fill=\"none\" stroke=\"#C3D2DC\" stroke-width=\"3\"/>";
    let place = |body: String| format!("<g transform=\"translate(256 256) scale(0.9) translate(-326 -322)\">{body}</g>");
    list.push(icon("steam_icon_2198800", ["#0A86C2", "#00567E"], vec![
        ("far legs", place(leg(515.0, 228.0, 412.0) + &leg(442.0, 360.0, 392.0)), Piece),
        ("chip", place(chip.to_string()), Piece),
        ("legs", place((0..4).map(|i| { let (x, y) = (126.0 + i as f32 * 76.0, 256.0 + i as f32 * 21.0); shoulder(x, y) + &leg(x + 24.0, y + 40.0, 478.0 + i as f32 * 21.0) }).collect()), Piece),
    ]));

    // Counter-Strike 2: traced from the 512 px picture the game keeps (`game/csgo/resource/game-icon.bmp`); the yellow goes on a little under the soldier
    let part = |text: &str| text[text.find("<g").unwrap()..text.find("</svg>").unwrap()].to_string();
    list.push(icon("steam_icon_730", ["#2A3A80", "#2A3A80"], vec![
        ("yellow half", part(include_str!("assets/cs2/yellow.svg")), Paint),
        ("soldier", part(include_str!("assets/cs2/soldier.svg")), Paint),
    ]));

    // Counter-Strike and Counter-Strike: Source
    list.push(icon("steam_icon_10", ["#FFFFFF", "#D3D5D8"], vec![("soldier", down("g", [40.0, 480.0], &["#26345A", "#121A33"]) + &soldier(262.0, 260.0, 440.0, "url(#g)"), Piece)]));
    let sky = rough(&(0..72).map(|i| { let a = (i as f32 * 5.0).to_radians(); (256.0 + a.cos() * 210.0, 256.0 + a.sin() * 210.0) }).collect::<Vec<_>>(), 0.6, 4);
    list.push(icon("steam_icon_240", night, vec![
        ("disc", down("g", [50.0, 462.0], &["#D6D08E", "#EDEBD2", "#FFFFFF", "#B4A8E6", "#5A48C0"]) + &clouds("n", 0.012, 6, [0.36, 0.28, 0.78], 3.0, 0.56) + &clouds("m", 0.014, 15, [1.0, 1.0, 1.0], 3.0, 0.55) + &format!("<linearGradient id=\"f\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0.5\" stop-color=\"#000\"/><stop offset=\"0.8\" stop-color=\"#fff\"/></linearGradient><mask id=\"k\"><rect width=\"512\" height=\"512\" fill=\"url(#f)\"/></mask><path d=\"{sky}\" fill=\"url(#g)\"/><path d=\"{sky}\" fill=\"#fff\" filter=\"url(#m)\" opacity=\"0.7\"/><g mask=\"url(#k)\" opacity=\"0.7\"><path d=\"{sky}\" fill=\"#fff\" filter=\"url(#n)\"/></g>"), Piece),
        ("soldier", down("g", [60.0, 440.0], &["#808080", "#6A6A6A", "#080808", "#000000"]) + &soldier(260.0, 256.0, 396.0, "url(#g)"), Piece),
    ]));
    list
}

/// An icon of orange `shapes` (the inside of an SVG, painted with `url(#g)`) on a dark plate.
fn on_dark(name: &str, [top, bottom]: [[f32; 3]; 2], [light, deep]: [&str; 2], shapes: &[(&str, String)]) -> IconDoc {
    let mut doc = IconDoc::new(name);
    doc.margin = 0.0;
    doc.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.7, shadow_amount: 0.4, ..Glass::default() } });
    let paint = format!("<defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"40\" x2=\"0\" y2=\"472\"><stop offset=\"0\" stop-color=\"{light}\"/><stop offset=\"1\" stop-color=\"{deep}\"/></linearGradient></defs>");
    let glass = Glass { enabled: true, specular: 0.45, shadow_amount: 0.4, ..Glass::default() };
    for (layer, body) in shapes {
        let id = doc.next_id;
        doc.next_id += 1;
        let props = Props { glass, ..Props::default() };
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{paint}{body}</svg>");
        let mut node = Node { id, name: layer.to_string(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(props) }) };
        // the tinted looks only change the colour: glass would wash the thin lines out
        let plain = Props { glass: Glass { specular: 0.0, shadow_amount: 0.0, ..glass }, ..props };
        for look in [Appearance::TintedLight, Appearance::TintedDark] {
            node.props_mut().pin(look, plain);
        }
        doc.nodes.push(node);
    }
    doc
}

fn half_life() -> IconDoc {
    // (the lambda is drawn on the 32 squares of the original)
    on_dark("half-life", [[0.23, 0.23, 0.24], [0.02, 0.02, 0.02]], ["#FF7A1F", "#FF5200"], &[
        ("ring", "<circle cx=\"256\" cy=\"256\" r=\"200\" fill=\"none\" stroke=\"url(#g)\" stroke-width=\"33\"/>".into()),
        ("lambda", {
            let points = [(12.1, 5.3), (15.9, 5.3), (22.5, 20.2), (24.4, 19.4), (25.3, 21.6), (21.2, 23.4), (16.5, 12.8), (11.3, 23.1), (8.1, 23.1), (15.2, 9.8), (14.3, 7.8), (12.1, 7.8)];
            let points: String = points.iter().map(|(x, y)| format!("{:.1},{:.1} ", 256.0 + (x - 16.0) * 14.4, 256.0 + (y - 16.0) * 14.4)).collect();
            format!("<polygon points=\"{points}\" fill=\"url(#g)\"/>")
        }),
    ])
}

fn team_fortress() -> IconDoc {
    // the proportions of the sign in the game's logo: a quarter from the middle's edge to the rim, straight gaps between
    let (rim, middle, gap) = (212.0f32, 90.0f32, 27.0f32);
    let (far, near) = ((rim * rim - gap * gap).sqrt(), (middle * middle - gap * gap).sqrt());
    let quarters: String = (0..4).map(|i| format!("<path d=\"M{gap} {near:.1} L{gap} {far:.1} A{rim} {rim} 0 0 0 {far:.1} {gap} L{near:.1} {gap} A{middle} {middle} 0 0 1 {gap} {near:.1} Z\" transform=\"translate(256 256) rotate({})\" fill=\"#fff\" stroke=\"#fff\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", 8 + i * 90)).collect();
    // (cut out of one gradient, or each quarter would turn it with itself)
    let sign = format!("<mask id=\"m\">{quarters}</mask><rect width=\"512\" height=\"512\" fill=\"url(#g)\" mask=\"url(#m)\"/>");
    on_dark("steam_icon_440", [[0.25, 0.23, 0.22], [0.07, 0.06, 0.06]], ["#E27B2C", "#BC5413"], &[("quarters", sign)])
}

fn main() {
    sheet(&games(), 5);
}

/// Every look of each of `docs`, `across` in a row, into the picture named by the first argument; `save` as the second one keeps the documents.
pub fn sheet(docs: &[IconDoc], across: usize) {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "save") {
        for d in docs {
            println!("{}: saved {}", d.name, icondoc::save_generated(d).unwrap());
        }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Dark, Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark];
    let mut out = image::RgbaImage::from_pixel(across as u32 * 370 + 20, docs.len().div_ceil(across) as u32 * 500 + 20, image::Rgba([70, 80, 100, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let (x, y) = (20 + (i % across) as i64 * 370, 20 + (i / across) as i64 * 500);
        image::imageops::overlay(&mut out, &r.render(doc, Appearance::Default, 350), x, y);
        for (j, look) in looks.into_iter().enumerate() {
            image::imageops::overlay(&mut out, &r.render(doc, look, 64), x + j as i64 * 70, y + 356);
        }
        let mut sx = x;
        for n in [48u32, 32, 24, 16] {
            image::imageops::overlay(&mut out, &r.render(doc, Appearance::Default, n), sx, y + 430);
            sx += n as i64 + 14;
        }
    }
    out.save(&args[1]).unwrap();
}
