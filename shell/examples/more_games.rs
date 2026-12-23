//! Icons of more games, by the pictures Steam gives them: Sven Co-op, The Forest, Besiege, Left 4 Dead, Portal, shapez, The Lab, Undertale, both
//! Bindings of Isaac, every Wolfenstein; and the Heroic launcher. The marks in `assets/games` are traced from the games' own logos (the faces of 32 px
//! are the pixels themselves). `more_games <out.png> [save]`.
#[path = "game_icons.rs"]
#[allow(dead_code)]
mod game_icons;
use game_icons::stalker_icons::{blur, clouds, rough};
use game_icons::Made::{Bare, Paint, Piece};
use game_icons::{disc, down, icon, lambda, ring, sheet};
use memrium_de::icondoc::IconDoc;

const NIGHT: [&str; 2] = ["#2E2E30", "#050506"];

/// A traced mark `h` high with its middle at (x, y).
fn mark(text: &str, [x, y, h]: [f32; 3], paint: &str) -> String {
    let size: Vec<f32> = text.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect();
    let from = text.find('>').unwrap() + 1;
    let s = h / size[3];
    format!("<g fill=\"{paint}\" transform=\"translate({} {}) scale({s})\">{}</g>", x - size[2] / 2.0 * s, y - h / 2.0, &text[from..text.rfind("</svg>").unwrap()])
}

fn full(paint: &str, opacity: f32) -> String {
    format!("<rect width=\"512\" height=\"512\" {paint} opacity=\"{opacity}\"/>")
}

/// The plate's own colours as the ground of a layer of mist: mist alone gets an edge of its own round every cloud.
fn ground([top, bottom]: [&str; 2]) -> String {
    down("ground", [0.0, 512.0], &[top, bottom]) + &full("fill=\"url(#ground)\"", 1.0)
}

fn polygons(shapes: &[&[(f32, f32)]], [x, y, s]: [f32; 3], paint: &str) -> String {
    shapes.iter().map(|p| format!("<polygon points=\"{}\" fill=\"{paint}\"/>", p.iter().map(|(a, b)| format!("{:.1},{:.1} ", x + a * s, y + b * s)).collect::<String>())).collect()
}

fn valve() -> Vec<IconDoc> {
    let steel = "<linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#8FB4EE\"/><stop offset=\"0.2\" stop-color=\"#F2F7FF\"/><stop offset=\"0.38\" stop-color=\"#5F7FBE\"/><stop offset=\"0.55\" stop-color=\"#C9DBFA\"/><stop offset=\"0.72\" stop-color=\"#6C8CCB\"/><stop offset=\"0.86\" stop-color=\"#EAF2FF\"/><stop offset=\"1\" stop-color=\"#5473B4\"/></linearGradient>";
    let four = include_str!("assets/games/l4d-four.svg");
    let splat = include_str!("assets/games/l4d-splat.svg");
    // (the logo's letters bit into the splat: filled up again, and all of it cut out of one paint)
    let patches = [
        rough(&[(20.0, 236.0), (52.0, 206.0), (92.0, 214.0), (118.0, 178.0), (170.0, 170.0), (180.0, 330.0), (150.0, 392.0), (104.0, 372.0), (76.0, 326.0), (36.0, 292.0)], 6.0, 5),
        rough(&[(420.0, 120.0), (452.0, 150.0), (446.0, 186.0), (476.0, 214.0), (464.0, 250.0), (480.0, 288.0), (450.0, 318.0), (420.0, 330.0)], 6.0, 8),
    ].concat();
    // (and what is left of the letters at the left taken away)
    let bite = rough(&[(-20.0, 90.0), (128.0, 90.0), (120.0, 176.0), (84.0, 206.0), (46.0, 216.0), (30.0, 252.0), (40.0, 292.0), (22.0, 330.0), (-20.0, 330.0)], 6.0, 3);
    let blood = "<mask id=\"m\">".to_string() + &mark(splat, [240.0, 262.0, 420.0], "#fff") + &format!("<path d=\"{patches}\" fill=\"#fff\"/><path d=\"{bite}\"/></mask><rect width=\"512\" height=\"512\" fill=\"url(#g)\" mask=\"url(#m)\"/>");
    let left = |name: &str, plate: [&str; 2], dirt: String| icon(name, plate, vec![
        ("dirt", ground(plate) + &dirt, Paint),
        ("blood", down("g", [40.0, 490.0], &["#E0301C", "#B3170C"]) + &blood, Piece),
        ("four", mark(four, [286.0, 252.0, 356.0], "#FFFFFF"), Piece),
    ]);
    let ellipse = |rx: f32, ry: f32, more: &str| format!("<ellipse cx=\"256\" cy=\"256\" rx=\"{rx}\" ry=\"{ry}\" transform=\"rotate(11 256 256)\" {more}/>");
    let portal2 = include_str!("assets/games/portal2.svg");
    vec![
        icon("steam_icon_225840", NIGHT, vec![
            ("glow", blur("b", 14.0) + "<g filter=\"url(#b)\" opacity=\"0.7\">" + &ring(200.0, 36.0, "#3D66C4") + &lambda(256.0, 256.0, 13.6, 14.0, "#3D66C4") + "</g>", Paint),
            ("ring", steel.to_string() + &ring(198.0, 36.0, "url(#g)"), Piece),
            ("lambda", down("g", [90.0, 380.0], &["#FFFFFF", "#D6E4FF"]) + &lambda(256.0, 256.0, 13.6, 8.0, "url(#g)"), Piece),
        ]),
        left("steam_icon_500", ["#4A4B49", "#1B1C1B"], clouds("a", 0.02, 5, [0.05, 0.05, 0.05], 4.0, 0.5) + &full("fill=\"#fff\" filter=\"url(#a)\"", 0.55)),
        left("steam_icon_550", ["#C0A326", "#59560F"], clouds("a", 0.02, 5, [0.18, 0.2, 0.03], 4.0, 0.5) + &clouds("c", 0.014, 19, [0.95, 0.82, 0.25], 4.0, 0.55) + &full("fill=\"#fff\" filter=\"url(#c)\"", 0.6) + &full("fill=\"#fff\" filter=\"url(#a)\"", 0.6)),
        icon("steam_icon_400", ["#3A3D42", "#0A0B0D"], vec![
            ("glow", blur("b", 16.0) + "<radialGradient id=\"d\" cx=\"0.5\" cy=\"0.5\" r=\"0.5\"><stop offset=\"0.5\" stop-color=\"#05080A\"/><stop offset=\"1\" stop-color=\"#0E3A46\"/></radialGradient>" + &ellipse(124.0, 208.0, "fill=\"none\" stroke=\"#22B9DA\" stroke-width=\"40\" filter=\"url(#b)\" opacity=\"0.85\"") + &ellipse(124.0, 208.0, "fill=\"url(#d)\""), Paint),
            ("portal", "<linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#C9FBFF\"/><stop offset=\"0.5\" stop-color=\"#54DDF2\"/><stop offset=\"1\" stop-color=\"#A5F4FF\"/></linearGradient>".to_string() + &ellipse(124.0, 208.0, "fill=\"none\" stroke=\"url(#g)\" stroke-width=\"27\""), Piece),
            ("light", blur("t", 2.0) + "<g filter=\"url(#t)\" fill=\"none\" stroke=\"#FFFFFF\" stroke-linecap=\"round\" opacity=\"0.8\">" + &ellipse(127.0, 211.0, "stroke-width=\"6\" stroke-dasharray=\"260 180 120 520\"") + "</g>", Paint),
        ]),
        icon("steam_icon_620", ["#3E4650", "#0B0D10"], vec![
            // the mark is one picture: the two on the left of the wall, the runner from the wall on
            ("two", "<clipPath id=\"k\"><rect width=\"282\" height=\"512\"/></clipPath><g clip-path=\"url(#k)\">".to_string() + &mark(portal2, [256.0, 256.0, 440.0], "#F4F6F8") + "</g>", Piece),
            ("runner", "<clipPath id=\"k\"><rect x=\"282\" width=\"230\" height=\"512\"/></clipPath><g clip-path=\"url(#k)\">".to_string() + &mark(portal2, [256.0, 256.0, 440.0], "#27B0E8") + "</g>", Piece),
        ]),
        icon("steam_icon_450390", NIGHT, vec![
            ("disc", down("g", [44.0, 468.0], &["#FFFFFF", "#D7D9DC", "#A9ACB1"]) + &disc(256.0, 256.0, 212.0, "url(#g)"), Piece),
            ("orbit", "<g fill=\"none\" stroke=\"#1A1B1D\" stroke-width=\"15\"><ellipse cx=\"256\" cy=\"262\" rx=\"196\" ry=\"70\" transform=\"rotate(41 256 262)\" stroke-dasharray=\"44 20\"/><path d=\"M262 254 L398 98\"/></g>".to_string() + &disc(256.0, 262.0, 21.0, "#1A1B1D") + &disc(256.0, 262.0, 8.0, "#F2F2F3"), Paint),
        ]),
    ]
}

fn others() -> Vec<IconDoc> {
    let skull = rough(&[(150.0, 96.0), (206.0, 56.0), (276.0, 46.0), (340.0, 66.0), (392.0, 112.0), (420.0, 176.0), (428.0, 246.0), (446.0, 300.0), (430.0, 352.0), (382.0, 372.0), (358.0, 398.0), (346.0, 440.0), (318.0, 446.0), (300.0, 470.0), (272.0, 458.0), (244.0, 474.0), (222.0, 452.0), (196.0, 456.0), (176.0, 412.0), (146.0, 388.0), (112.0, 366.0), (84.0, 318.0), (92.0, 262.0), (96.0, 194.0), (114.0, 138.0)], 3.0, 5);
    let holes = [
        rough(&[(130.0, 300.0), (150.0, 268.0), (192.0, 262.0), (226.0, 280.0), (228.0, 316.0), (200.0, 346.0), (156.0, 344.0), (134.0, 326.0)], 2.5, 9),
        rough(&[(288.0, 284.0), (322.0, 262.0), (368.0, 266.0), (392.0, 296.0), (386.0, 330.0), (350.0, 350.0), (308.0, 344.0), (288.0, 318.0)], 2.5, 11),
        rough(&[(256.0, 322.0), (276.0, 356.0), (284.0, 384.0), (262.0, 390.0), (238.0, 384.0), (240.0, 354.0)], 2.0, 13),
    ].concat();
    let teeth: String = [206.0, 226.0, 248.0, 270.0, 292.0, 314.0].iter().map(|x| format!("<path d=\"M{x} 420 v34\" stroke=\"#15120A\" stroke-width=\"5\"/>")).collect();
    let quarter = |x: f32, y: f32, dx: f32, dy: f32, r: f32| format!("<path d=\"M{x} {y} L{} {y} A{r} {r} 0 0 1 {x} {} Z\" stroke-linejoin=\"round\" stroke=\"url(#g)\" stroke-width=\"8\" fill=\"url(#g)\"/>", x + dx * r, y + dy * r);
    let heart: String = [(0, 1, 4), (0, 11, 4), (1, 0, 6), (1, 10, 6), (2, 0, 7), (2, 9, 7), (3, 0, 7), (3, 9, 7), (4, 0, 16), (5, 0, 16), (6, 0, 16), (7, 0, 16), (8, 0, 16), (9, 0, 16), (10, 2, 12), (11, 2, 12), (12, 4, 8), (13, 4, 8), (14, 6, 4), (15, 6, 4)].iter().map(|(y, x, w)| format!("M{} {} h{} v24.5 h-{} Z ", 64 + x * 24, 68 + y * 24, w * 24, w * 24)).collect();
    // The Binding of Isaac (the first one): k outline, p skin, d skin in shade, w and t the eyes' light and tears
    let isaac = [
        "................", ".....kkkkkk.....", "....kppppppk....", "...kppppppppk...", "..kppppppppppk..", "..kpwkppppwkpk..", "..kpkkppppkkpk..", "..kpttkkkkttpk..",
        "...ktdkrrkdtk...", "....kddddddk....", "...kdkkkkkkdk...", "...kkkppppkkk...", ".....kpppdk.....", ".....kpkkpk.....", ".....kk..kk.....", "................",
    ];
    let boy: String = isaac.iter().enumerate().flat_map(|(y, row)| row.chars().enumerate().filter(|(_, c)| *c != '.').map(move |(x, c)| {
        let paint = match c { 'k' => "#120608", 'p' => "#F2BDBB", 'd' => "#D99E9E", 'w' => "#FFFFFF", 't' => "#BFE3EA", _ => "#4A1014" };
        format!("<rect x=\"{}\" y=\"{}\" width=\"32\" height=\"32\" fill=\"{paint}\"/>", x * 32, y * 32)
    })).collect();
    let specks: String = [(1, 4, 2, 2), (3, 6, 1, 1), (29, 4, 2, 2), (28, 6, 1, 1), (1, 18, 2, 2), (3, 17, 1, 1), (29, 18, 2, 2), (28, 17, 1, 1), (2, 23, 2, 3), (28, 23, 2, 3)].iter().map(|(x, y, w, h)| format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#CFCDB4\" opacity=\"0.7\"/>", x * 16, y * 16, w * 16, h * 16)).collect();
    let heroic = include_str!("assets/games/heroic.svg");
    let (from, cut) = (heroic.find('>').unwrap() + 1, heroic.match_indices("<path").nth(1).unwrap().0);
    let place = |body: &str| format!("<g transform=\"translate(256 256) scale(1.1) translate(-146 -196.5)\">{body}</g>");
    vec![
        icon("steam_icon_242760", ["#1C1D16", "#040403"], vec![
            ("skull", "<radialGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" cx=\"226\" cy=\"170\" r=\"330\"><stop offset=\"0\" stop-color=\"#B7A878\"/><stop offset=\"0.5\" stop-color=\"#8A7B50\"/><stop offset=\"1\" stop-color=\"#3E3620\"/></radialGradient>".to_string() + &clouds("a", 0.028, 7, [0.16, 0.13, 0.06], 5.0, 0.5) + &clouds("b", 0.05, 3, [0.86, 0.8, 0.6], 5.0, 0.6) + &format!("<path d=\"{skull}\" fill=\"url(#g)\"/><path d=\"{skull}\" fill=\"#fff\" filter=\"url(#a)\" opacity=\"0.75\"/><path d=\"{skull}\" fill=\"#fff\" filter=\"url(#b)\" opacity=\"0.5\"/>"), Piece),
            ("holes", blur("s", 7.0) + &format!("<path d=\"{holes}\" fill=\"#1A150A\" filter=\"url(#s)\"/><path d=\"{holes}\" fill=\"#080703\"/>{teeth}<path d=\"M124 262 Q176 226 236 266 M284 268 Q340 228 398 264\" fill=\"none\" stroke=\"#CDBF90\" stroke-width=\"9\" opacity=\"0.55\" filter=\"url(#s)\"/>"), Paint),
        ]),
        icon("steam_icon_346010", ["#C7D6D3", "#7F8F74"], vec![
            ("rod", "<path d=\"M70 84 H442\" stroke=\"#1D1B1A\" stroke-width=\"15\" stroke-linecap=\"round\"/><circle cx=\"68\" cy=\"84\" r=\"17\" fill=\"#1D1B1A\"/><circle cx=\"444\" cy=\"84\" r=\"17\" fill=\"#1D1B1A\"/>".into(), Piece),
            ("banner", down("g", [60.0, 470.0], &["#E3203C", "#C1102C", "#8E0820"]) + "<path d=\"M106 66 H150 V92 H190 V66 H234 V92 H278 V66 H322 V92 H362 V66 H406 V330 L382 346 L384 372 L352 378 L346 404 L314 410 L300 436 L278 440 L256 470 L234 440 L212 436 L198 410 L166 404 L160 378 L128 372 L130 346 L106 330 Z\" fill=\"url(#g)\"/>", Piece),
            ("castle", "<path d=\"M190 142 H216 V164 H240 V142 H272 V164 H296 V142 H322 V186 L304 206 H208 L190 186 Z M212 218 H300 V236 L294 246 L304 290 H318 V366 H284 V322 Q256 296 228 322 V366 H194 V290 H208 L218 246 L212 236 Z\" fill=\"#FFFFFF\"/>".into(), Piece),
        ]),
        icon("steam_icon_1318690", ["#3B4350", "#22272F"], vec![
            ("white", down("g", [40.0, 480.0], &["#FFFFFF", "#E3E7F0"]) + &quarter(238.0, 238.0, -1.0, -1.0, 190.0) + &quarter(274.0, 274.0, 1.0, 1.0, 190.0), Piece),
            ("violet", down("g", [40.0, 480.0], &["#A2A8D8", "#7C83B8"]) + "<rect x=\"272\" y=\"46\" width=\"194\" height=\"194\" rx=\"6\" fill=\"url(#g)\"/><rect x=\"112\" y=\"272\" width=\"128\" height=\"128\" rx=\"6\" fill=\"url(#g)\"/>", Piece),
        ]),
        icon("steam_icon_2162800", ["#3C4556", "#1C212B"], vec![
            ("shape", down("g", [44.0, 468.0], &["#FFFFFF", "#D3DEEE"]) + "<path d=\"M256 44 A212 212 0 0 1 468 256 V452 Q468 468 452 468 H256 A212 212 0 0 1 256 44 Z\" fill=\"url(#g)\"/>", Piece),
            ("lens", blur("s", 7.0) + "<radialGradient id=\"d\"><stop offset=\"0\" stop-color=\"#EAF6FF\"/><stop offset=\"0.45\" stop-color=\"#9CCBFA\"/><stop offset=\"1\" stop-color=\"#5E93DC\"/></radialGradient><path d=\"M256 48 V150 M256 362 V464 M48 256 H150 M362 256 H464\" stroke=\"#8FA3BF\" stroke-width=\"7\"/>" + &disc(256.0, 256.0, 112.0, "#7F9CC6") + &disc(256.0, 256.0, 100.0, "url(#d)") + "<ellipse cx=\"256\" cy=\"256\" rx=\"88\" ry=\"15\" fill=\"#FFFFFF\" filter=\"url(#s)\"/><path d=\"M256 158 V354\" stroke=\"#FFFFFF\" stroke-width=\"4\" opacity=\"0.5\"/>", Paint),
        ]),
        icon("steam_icon_391540", ["#1A1A1C", "#000000"], vec![("heart", down("g", [68.0, 450.0], &["#FF1E1E", "#F00000"]) + &format!("<path d=\"{heart}\" fill=\"url(#g)\"/>"), Piece)]),
        icon("steam_icon_113200", ["#8A6A50", "#54402F"], vec![
            ("floor", ground(["#8A6A50", "#54402F"]) + &clouds("a", 0.02, 4, [0.3, 0.32, 0.14], 4.0, 0.5) + &clouds("b", 0.03, 9, [0.24, 0.14, 0.1], 4.0, 0.52) + &full("fill=\"#fff\" filter=\"url(#a)\"", 0.5) + &full("fill=\"#fff\" filter=\"url(#b)\"", 0.6) + &specks, Paint),
            ("isaac", format!("<g shape-rendering=\"crispEdges\">{boy}</g>"), Bare),
        ]),
        // (the pixels of the icon the game installs)
        icon("steam_icon_250900", ["#A87650", "#6E4527"], vec![("isaac", mark(include_str!("assets/games/isaac-rebirth.svg"), [256.0, 256.0, 448.0], "#000"), Bare)]),
        // the launcher's icon since 2026: a dark shield with a golden sword (the blue one is older)
        icon("com.heroicgameslauncher.hgl", ["#FFD35A", "#E8920F"], vec![
            ("shield", down("g", [0.0, 393.0], &["#2A2212", "#0D0A03"]) + &place(&heroic[from..cut].replace("#FFBF00", "url(#g)")), Piece),
            ("sword", down("g", [30.0, 370.0], &["#FFD04A", "#F0AE2C", "#DC860C"]) + &place(&heroic[cut..heroic.rfind("</svg>").unwrap()].replace("#020619", "url(#g)")), Piece),
        ]),
    ]
}

fn wolfenstein() -> Vec<IconDoc> {
    let eagle = |name: &str, h: f32, inside: &str, worn: f32| {
        let (shape, lines) = (include_str!("assets/games/wolf-eagle.svg"), include_str!("assets/games/wolf-eagle-lines.svg"));
        icon(name, ["#262626", "#040404"], vec![("eagle", clouds("n", 0.06, 8, [0.1, 0.02, 0.02], 8.0, 0.62) + &mark(shape, [256.0, 270.0, h], inside) + &format!("<g filter=\"url(#n)\" opacity=\"{worn}\">{}</g>", mark(shape, [256.0, 270.0, h], "#fff")) + &mark(lines, [256.0, 270.0, h], "#FFFFFF"), Piece)])
    };
    // the emblem of the later games, on the 352 units of the picture it was measured on
    let emblem: [&[(f32, f32)]; 8] = [
        &[(20.0, 84.0), (80.0, 91.0), (134.0, 91.0), (134.0, 80.0), (157.0, 68.0), (157.0, 113.0), (72.0, 113.0)],
        &[(163.0, 54.0), (176.0, 42.0), (190.0, 54.0), (190.0, 113.0), (163.0, 113.0)],
        &[(196.0, 68.0), (219.0, 80.0), (219.0, 91.0), (273.0, 91.0), (333.0, 84.0), (281.0, 113.0), (196.0, 113.0)],
        &[(106.0, 119.0), (157.0, 119.0), (157.0, 252.0), (130.0, 272.0), (130.0, 142.0)],
        &[(163.0, 119.0), (190.0, 119.0), (190.0, 258.0), (163.0, 278.0)],
        &[(196.0, 119.0), (247.0, 119.0), (223.0, 142.0), (223.0, 238.0), (196.0, 257.0)],
        &[(156.0, 236.0), (164.0, 230.0), (164.0, 247.0), (156.0, 253.0)],
        &[(189.0, 234.0), (197.0, 228.0), (197.0, 256.0), (189.0, 259.0)],
    ];
    let order = |name: &str, plate: [&str; 2], at: [f32; 3], colours: &[&str], frame: Option<&str>| icon(name, plate, vec![
        ("plate", ground(plate) + &clouds("a", 0.012, 6, [0.2, 0.0, 0.0], 3.0, 0.5) + &full("fill=\"#fff\" filter=\"url(#a)\"", 0.4) + &frame.map(|c| format!("<rect x=\"34\" y=\"34\" width=\"444\" height=\"444\" rx=\"86\" fill=\"none\" stroke=\"{c}\" stroke-width=\"7\" opacity=\"0.75\"/>")).unwrap_or_default(), Paint),
        ("emblem", down("g", [90.0, 440.0], colours) + &polygons(&emblem, at, "url(#g)"), Piece),
    ]);
    let letter = |paint: &str| mark(include_str!("assets/games/wolf-w.svg"), [240.0, 262.0, 404.0], paint) + &format!("<polygon points=\"388,60 474,60 396,122 388,122\" fill=\"{paint}\"/>");
    let pixels = |text: &str| mark(text, [256.0, 256.0, 512.0], "#000");
    vec![
        icon("steam_icon_2270", ["#4A4A4C", "#1E1E20"], vec![("face", pixels(include_str!("assets/games/wolf-face.svg")), Bare)]),
        icon("steam_icon_9000", ["#4C4C50", "#232326"], vec![("spear", pixels(include_str!("assets/games/wolf-spear.svg")), Bare)]),
        eagle("steam_icon_9010", 290.0, "#A8262A", 0.7),
        eagle("steam_icon_1873030", 303.0, "#CE2A24", 0.0),
        order("steam_icon_10170", ["#C4120F", "#6E0504"], [4.0, 26.0, 1.43], &["#F0D3A8", "#C79A6C", "#E8C596"], Some("#E8A08C")),
        order("steam_icon_201810", ["#CF1B26", "#A20E18"], [-10.0, 20.0, 1.51], &["#FFFFFF", "#ECE6E6"], None),
        icon("steam_icon_350080", ["#D42024", "#86090D"], vec![
            ("paper", ground(["#D42024", "#86090D"]) + &clouds("a", 0.012, 11, [0.25, 0.0, 0.0], 4.0, 0.5) + &full("fill=\"#fff\" filter=\"url(#a)\"", 0.6), Paint),
            ("words", format!("<g transform=\"rotate(-3 256 256)\">{}</g>", mark(include_str!("assets/games/old-blood.svg"), [256.0, 258.0, 384.0], "#FCEFD2")), Piece),
        ]),
        order("steam_icon_612880", ["#EE0F12", "#B00305"], [-18.0, 10.0, 1.56], &["#FFFFFF", "#F4EEEE"], None),
        icon("steam_icon_1056960", ["#1A0504", "#E23424"], vec![("letter", letter("#FFFFFF"), Piece)]),
        // (no icon of its own: Youngblood's letter in the colours of its cover)
        icon("steam_icon_1056970", ["#1B2A7A", "#E0246E"], vec![
            ("glow", blur("b", 18.0) + "<g filter=\"url(#b)\" opacity=\"0.6\">" + &letter("#FF3E7E") + "</g>", Paint),
            ("letter", letter("#FFFFFF"), Piece),
        ]),
    ]
}

fn main() {
    let docs: Vec<IconDoc> = valve().into_iter().chain(others()).chain(wolfenstein()).collect();
    sheet(&docs, 6);
}
