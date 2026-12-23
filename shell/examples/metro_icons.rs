//! The Metro games' icons, by the pictures Steam gives them: the cut M of the series worn in each game's colours: each Redux is its first edition with the colours changed over.
//! `metro_icons <out.png> [save]`.
#[path = "game_icons.rs"]
#[allow(dead_code)]
mod game_icons;
use game_icons::stalker_icons::{blur, clouds, rough};
use game_icons::{down, icon, sheet, Made};
use memrium_de::icondoc::{Appearance, IconDoc, Props};

/// The M, `w` wide, its upper left corner at (x, y): the left post is cut off along the slant. The edge is worn by `worn`.
fn letter([x, y, w]: [f32; 3], worn: f32) -> String {
    let s = w / 550.0;
    let place = |points: &[(f32, f32)], seed| rough(&points.iter().map(|(a, b)| (x + a * s, y + b * s)).collect::<Vec<_>>(), worn, seed);
    place(&[(0.0, 0.0), (155.0, 0.0), (275.0, 193.0), (395.0, 0.0), (550.0, 0.0), (550.0, 510.0), (408.0, 510.0), (408.0, 217.0), (275.0, 415.0)], 3) + &place(&[(0.0, 40.0), (141.0, 252.0), (141.0, 510.0), (0.0, 510.0)], 8)
}

/// Thin cracks of one colour over what is painted with it.
fn cracks(id: &str, grain: f32, seed: u32, [r, g, b]: [f32; 3], sharp: f32) -> String {
    format!("<filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"512\" height=\"512\" color-interpolation-filters=\"sRGB\"><feTurbulence type=\"turbulence\" baseFrequency=\"{grain}\" numOctaves=\"2\" seed=\"{seed}\"/><feColorMatrix type=\"matrix\" values=\"0 0 0 0 {r} 0 0 0 0 {g} 0 0 0 0 {b} -{sharp} 0 0 0 1\" result=\"c\"/><feComposite in=\"c\" in2=\"SourceGraphic\" operator=\"in\"/></filter>")
}

fn full(paint: &str, more: &str) -> String {
    format!("<rect width=\"512\" height=\"512\" {paint} {more}/>")
}

/// The black M on a painted wall of one colour (the two Redux games).
fn redux(name: &str, wall: [&str; 3], light: [f32; 3], dark: [f32; 3]) -> IconDoc {
    let m = letter([74.0, 88.0, 364.0], 1.0);
    let mut doc = icon(name, [wall[0], wall[2]], vec![
        ("wall", down("g", [0.0, 512.0], &wall) + &clouds("a", 0.012, 4, light, 4.0, 0.5) + &clouds("b", 0.035, 9, dark, 3.0, 0.54) + &full("fill=\"url(#g)\"", "") + &full("fill=\"#fff\" filter=\"url(#a)\"", "opacity=\"0.45\"") + &full("fill=\"#fff\" filter=\"url(#b)\"", "opacity=\"0.45\""), Made::Paint),
        ("letter", clouds("n", 0.1, 6, light, 9.0, 0.7) + &format!("<path d=\"{m}\" fill=\"#0B0908\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.75\"/>"), Made::Paint),
    ]);
    // the looks without colour go by lightness, and red is as dark as the letter there: a light wall for them
    let props = doc.nodes[0].props_mut();
    for look in [Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark] {
        let now = props.get(look);
        props.pin(look, Props { fill: Some([0.93, 0.93, 0.93]), ..now });
    }
    doc
}

/// The M over the snow and the rails.
fn exodus(name: &str) -> IconDoc {
    let m = letter([56.0, 70.0, 400.0], 0.7);
    let rails = "<g stroke=\"#8E97A6\" stroke-linecap=\"round\" fill=\"none\"><path d=\"M246 300 L40 512\" stroke-width=\"12\"/><path d=\"M266 300 L472 512\" stroke-width=\"12\"/><g stroke-width=\"7\" opacity=\"0.45\"><path d=\"M214 344 H298\"/><path d=\"M184 376 H328\"/><path d=\"M146 416 H366\"/><path d=\"M96 466 H416\"/></g></g>";
    icon(name, ["#F4F6FA", "#C9D0DC"], vec![
        ("snow", blur("s", 3.0) + &down("g", [0.0, 512.0], &["#BCC5D3", "#F6F8FB", "#FFFFFF", "#DDE3EC"]) + &clouds("a", 0.02, 11, [0.55, 0.6, 0.7], 4.0, 0.55) + &full("fill=\"url(#g)\"", "") + &full("fill=\"#fff\" filter=\"url(#a)\"", "opacity=\"0.55\"") + &format!("<g filter=\"url(#s)\">{rails}</g>"), Made::Paint),
        ("letter", clouds("n", 0.08, 21, [0.93, 0.95, 0.98], 9.0, 0.66) + &cracks("k", 0.017, 5, [0.93, 0.95, 0.98], 26.0) + &format!("<path d=\"{m}\" fill=\"#08090B\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#n)\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#k)\" opacity=\"0.6\"/>"), Made::Paint),
    ])
}

/// The painted M on black (the first editions).
fn painted(name: &str, paint: [&str; 3], light: [f32; 3], dark: [f32; 3]) -> IconDoc {
    let m = letter([58.0, 70.0, 396.0], 1.2);
    // (the paint ran down from the slants)
    let drips: String = [(182.0, 300.0, 70.0), (196.0, 322.0, 40.0), (212.0, 340.0, 96.0), (318.0, 330.0, 62.0), (334.0, 306.0, 36.0)].iter().map(|(x, y, l)| format!("<path d=\"M{x} {y} v{l}\" stroke=\"{}\" stroke-width=\"5\" stroke-linecap=\"round\"/>", paint[1])).collect();
    icon(name, ["#26221D", "#050403"], vec![
        ("drips", drips, Made::Paint),
        ("letter", down("g", [70.0, 440.0], &paint) + &clouds("a", 0.012, 7, dark, 4.0, 0.52) + &clouds("b", 0.03, 17, light, 4.0, 0.56) + &format!("<path d=\"{m}\" fill=\"url(#g)\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#a)\" opacity=\"0.8\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#b)\" opacity=\"0.5\"/>"), Made::Piece),
    ])
}

fn awakening() -> IconDoc {
    let m = letter([96.0, 72.0, 320.0], 0.3);
    icon("steam_icon_2669410", ["#3A3A3C", "#1A0C0A"], vec![
        ("dark", clouds("a", 0.012, 3, [0.45, 0.45, 0.47], 3.0, 0.5) + "<radialGradient id=\"e\" cx=\"0.5\" cy=\"1.05\" r=\"0.6\"><stop offset=\"0\" stop-color=\"#A8431A\"/><stop offset=\"1\" stop-color=\"#A8431A\" stop-opacity=\"0\"/></radialGradient>" + &full("fill=\"#fff\" filter=\"url(#a)\"", "opacity=\"0.35\"") + &full("fill=\"url(#e)\"", "opacity=\"0.7\""), Made::Paint),
        ("letter", down("g", [72.0, 370.0], &["#FFFFFF", "#DAD8D6"]) + &cracks("k", 0.014, 9, [0.35, 0.33, 0.33], 34.0) + &format!("<path d=\"{m}\" fill=\"url(#g)\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#k)\" opacity=\"0.5\"/>"), Made::Piece),
        ("vr", "<g fill=\"none\" stroke=\"#E4E1DE\" stroke-width=\"12\" stroke-linejoin=\"miter\"><path d=\"M204 396 L229 446 L254 396\"/><path d=\"M270 452 V402 H292 Q304 402 304 414 Q304 426 292 426 H270 M288 426 L306 452\"/><path d=\"M98 425 H182 M330 425 H414\" stroke-width=\"6\" stroke-linecap=\"round\"/></g>".into(), Made::Paint),
    ])
}

fn metro_2039() -> IconDoc {
    let m = letter([82.0, 98.0, 348.0], 0.3);
    icon("steam_icon_2590240", ["#8A4A1C", "#3A2A26"], vec![
        ("fire", "<linearGradient id=\"g\" x1=\"0\" y1=\"0.75\" x2=\"1\" y2=\"0.25\"><stop offset=\"0\" stop-color=\"#F2A03C\"/><stop offset=\"0.35\" stop-color=\"#B85A14\"/><stop offset=\"0.7\" stop-color=\"#5A3422\"/><stop offset=\"1\" stop-color=\"#2C2626\"/></linearGradient>".to_string() + &clouds("a", 0.01, 13, [1.0, 0.72, 0.32], 4.0, 0.54) + &clouds("b", 0.014, 5, [0.12, 0.08, 0.07], 4.0, 0.5) + &full("fill=\"url(#g)\"", "") + &full("fill=\"#fff\" filter=\"url(#a)\"", "opacity=\"0.4\"") + &full("fill=\"#fff\" filter=\"url(#b)\"", "opacity=\"0.5\""), Made::Paint),
        ("letter", down("g", [98.0, 420.0], &["#FFFFFF", "#F1EDEA"]) + &format!("<path d=\"{m}\" fill=\"url(#g)\"/><g fill=\"none\" stroke=\"#6A3A1E\" stroke-width=\"4\" stroke-linejoin=\"round\"><path d=\"M334 98 L346 130 L338 152 L362 186 L352 206\"/><path d=\"M430 176 L404 188 L396 212 L372 222\"/><path d=\"M82 330 L112 318 L128 338 L172 326\"/><path d=\"M340 392 L372 372 L386 384 L430 360\"/></g>"), Made::Piece),
    ])
}

fn main() {
    let docs = [
        painted("steam_icon_43110", ["#F0323A", "#D41C24", "#A81018"], [1.0, 0.5, 0.42], [0.36, 0.02, 0.03]),
        redux("steam_icon_286690", ["#D8232A", "#B8141C", "#8E0C12"], [0.95, 0.3, 0.25], [0.2, 0.01, 0.02]),
        painted("steam_icon_43160", ["#FFC832", "#F2AC1E", "#D88A14"], [1.0, 0.88, 0.45], [0.55, 0.28, 0.05]),
        redux("steam_icon_287390", ["#FFC61A", "#F0AC0C", "#C98208"], [1.0, 0.85, 0.35], [0.4, 0.22, 0.02]),
        exodus("steam_icon_412020"),
        exodus("steam_icon_1449560"),
        awakening(),
        metro_2039(),
    ];
    sheet(&docs, 4);
}
