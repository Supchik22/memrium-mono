//! The Metro games' icons, by the pictures Steam gives them: the cut M of the series worn in each game's colours, and the soldier's mask of the first game.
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

fn last_light() -> IconDoc {
    let m = letter([58.0, 70.0, 396.0], 1.2);
    // (the paint ran down from the slants)
    let drips: String = [(182.0, 300.0, 70.0), (196.0, 322.0, 40.0), (212.0, 340.0, 96.0), (318.0, 330.0, 62.0), (334.0, 306.0, 36.0)].iter().map(|(x, y, l)| format!("<path d=\"M{x} {y} v{l}\" stroke=\"#D9981C\" stroke-width=\"5\" stroke-linecap=\"round\"/>")).collect();
    icon("steam_icon_43160", ["#26221D", "#050403"], vec![
        ("drips", drips, Made::Paint),
        ("letter", down("g", [70.0, 440.0], &["#FFC832", "#F2AC1E", "#D88A14"]) + &clouds("a", 0.012, 7, [0.55, 0.28, 0.05], 4.0, 0.52) + &clouds("b", 0.03, 17, [1.0, 0.88, 0.45], 4.0, 0.56) + &format!("<path d=\"{m}\" fill=\"url(#g)\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#a)\" opacity=\"0.8\"/><path d=\"{m}\" fill=\"#fff\" filter=\"url(#b)\" opacity=\"0.5\"/>"), Made::Piece),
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

/// The first game: the soldier's helmet and gas mask in red on black, the year down the side.
fn metro_2033() -> IconDoc {
    let digits = ["M0 0 H40 V30 H0 V60 H40", "M0 0 H40 V60 H0 Z", "M0 0 H40 V60 H0 M10 30 H40", "M0 0 H40 V60 H0 M10 30 H40"];
    let year: String = digits.iter().enumerate().map(|(i, d)| format!("<path d=\"{d}\" transform=\"translate(456 {}) rotate(90)\"/>", 112 + i * 82)).collect();
    let lens = ["M54 176 Q118 140 196 168 Q220 178 216 206 Q208 272 150 288 Q92 296 62 252 Q36 206 54 176 Z", "M246 176 Q300 158 344 184 Q360 196 356 226 Q346 288 308 306 Q272 304 252 262 Q234 212 246 176 Z"];
    let glass: String = lens.iter().map(|d| format!("<path d=\"{d}\" fill=\"url(#l)\" stroke=\"#3A0503\" stroke-width=\"30\"/><path d=\"{d}\" fill=\"none\" stroke=\"url(#r)\" stroke-width=\"13\"/>")).collect();
    let star = "M452 -14 L468 58 L540 62 L478 100 L498 172 L440 124 L380 160 L406 94 L356 48 L426 54 Z";
    icon("steam_icon_43110", ["#2A0605", "#050202"], vec![
        ("night", clouds("a", 0.016, 8, [0.62, 0.05, 0.03], 5.0, 0.52) + &cracks("k", 0.013, 4, [0.75, 0.7, 0.68], 30.0) + &full("fill=\"#fff\" filter=\"url(#a)\"", "opacity=\"0.4\"") + &format!("<path d=\"{star}\" fill=\"#7C0D08\" stroke=\"#C81E12\" stroke-width=\"7\"/>") + &full("fill=\"#fff\" filter=\"url(#k)\"", "opacity=\"0.22\""), Made::Paint),
        ("mask", down("g", [120.0, 512.0], &["#8E120B", "#5A0A07", "#1A0302"]) + &blur("s", 7.0)
            + "<path d=\"M-10 130 L352 142 Q384 214 350 308 Q330 372 296 412 Q250 520 200 530 L-10 530 Z\" fill=\"url(#g)\"/>\
               <g filter=\"url(#s)\"><path d=\"M20 300 Q40 350 34 440\" stroke=\"#FF7A5E\" stroke-width=\"16\" fill=\"none\"/><path d=\"M228 190 Q224 270 262 330\" stroke=\"#E8412C\" stroke-width=\"14\" fill=\"none\"/></g>", Made::Paint),
        ("glasses", "<radialGradient id=\"l\" cx=\"0.45\" cy=\"0.4\" r=\"0.75\"><stop offset=\"0\" stop-color=\"#5E0C08\"/><stop offset=\"0.6\" stop-color=\"#1C0302\"/><stop offset=\"1\" stop-color=\"#050101\"/></radialGradient><linearGradient id=\"r\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD9CC\"/><stop offset=\"0.45\" stop-color=\"#E0301E\"/><stop offset=\"0.75\" stop-color=\"#8C0F09\"/><stop offset=\"1\" stop-color=\"#FF9A82\"/></linearGradient>".to_string()
            + &blur("t", 3.0) + &glass
            + "<path d=\"M82 206 Q128 186 186 212 L180 200 Q128 172 84 194 Z\" fill=\"#C02A1A\" opacity=\"0.75\" filter=\"url(#t)\"/><path d=\"M96 222 Q132 206 172 222 Q140 238 96 222 Z\" fill=\"#D9604A\"/><circle cx=\"140\" cy=\"219\" r=\"9\" fill=\"#120202\"/><circle cx=\"143\" cy=\"216\" r=\"2.5\" fill=\"#FFE9E0\"/><path d=\"M86 262 Q120 280 158 264 Q122 268 86 262 Z\" fill=\"#FF8A70\" opacity=\"0.5\"/><path d=\"M262 190 L292 180 L276 262 L262 236 Z\" fill=\"#FF9A82\" opacity=\"0.35\"/><path d=\"M304 178 L316 178 L294 282 L286 276 Z\" fill=\"#FF9A82\" opacity=\"0.25\"/>", Made::Paint),
        ("filter", "<linearGradient id=\"c\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FF8A70\"/><stop offset=\"0.4\" stop-color=\"#C41C10\"/><stop offset=\"1\" stop-color=\"#3A0503\"/></linearGradient><circle cx=\"214\" cy=\"408\" r=\"76\" fill=\"url(#c)\"/><circle cx=\"214\" cy=\"408\" r=\"60\" fill=\"#8E130B\" stroke=\"#4A0705\" stroke-width=\"6\"/><g fill=\"#240302\"><circle cx=\"190\" cy=\"366\" r=\"7.5\"/><circle cx=\"214\" cy=\"366\" r=\"7.5\"/><circle cx=\"238\" cy=\"366\" r=\"7.5\"/><circle cx=\"178\" cy=\"387\" r=\"7.5\"/><circle cx=\"202\" cy=\"387\" r=\"7.5\"/><circle cx=\"226\" cy=\"387\" r=\"7.5\"/><circle cx=\"250\" cy=\"387\" r=\"7.5\"/><circle cx=\"166\" cy=\"408\" r=\"7.5\"/><circle cx=\"190\" cy=\"408\" r=\"7.5\"/><circle cx=\"214\" cy=\"408\" r=\"7.5\"/><circle cx=\"238\" cy=\"408\" r=\"7.5\"/><circle cx=\"262\" cy=\"408\" r=\"7.5\"/><circle cx=\"178\" cy=\"429\" r=\"7.5\"/><circle cx=\"202\" cy=\"429\" r=\"7.5\"/><circle cx=\"226\" cy=\"429\" r=\"7.5\"/><circle cx=\"250\" cy=\"429\" r=\"7.5\"/><circle cx=\"190\" cy=\"450\" r=\"7.5\"/><circle cx=\"214\" cy=\"450\" r=\"7.5\"/><circle cx=\"238\" cy=\"450\" r=\"7.5\"/></g>".into(), Made::Piece),
        ("helmet", "<radialGradient id=\"h\" gradientUnits=\"userSpaceOnUse\" cx=\"226\" cy=\"34\" r=\"260\"><stop offset=\"0\" stop-color=\"#FFF3EC\"/><stop offset=\"0.22\" stop-color=\"#FF9C84\"/><stop offset=\"0.55\" stop-color=\"#D42415\"/><stop offset=\"1\" stop-color=\"#7A0B07\"/></radialGradient>".to_string()
            + &clouds("w", 0.05, 6, [0.35, 0.03, 0.02], 7.0, 0.6)
            + "<path id=\"dome\" d=\"M-10 118 V-10 H300 Q350 30 362 104 L374 146 Q200 96 -10 140 Z\" fill=\"url(#h)\"/><path d=\"M-10 118 V-10 H300 Q350 30 362 104 L374 146 Q200 96 -10 140 Z\" fill=\"#fff\" filter=\"url(#w)\" opacity=\"0.6\"/><path d=\"M-10 112 Q200 70 366 118\" fill=\"none\" stroke=\"#5E0906\" stroke-width=\"9\"/><path d=\"M-10 140 Q200 96 374 146\" fill=\"none\" stroke=\"#FFB8A6\" stroke-width=\"6\"/>", Made::Piece),
        ("year", format!("<g fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"17\" stroke-linejoin=\"miter\">{year}</g>"), Made::Paint),
    ])
}

fn main() {
    let docs = [
        metro_2033(),
        redux("steam_icon_286690", ["#D8232A", "#B8141C", "#8E0C12"], [0.95, 0.3, 0.25], [0.2, 0.01, 0.02]),
        last_light(),
        redux("steam_icon_287390", ["#FFC61A", "#F0AC0C", "#C98208"], [1.0, 0.85, 0.35], [0.4, 0.22, 0.02]),
        exodus("steam_icon_412020"),
        exodus("steam_icon_1449560"),
        awakening(),
        metro_2039(),
    ];
    sheet(&docs, 4);
}
