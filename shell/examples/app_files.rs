//! The files of office and drawing programs as things of their own, two ideas a type, to choose from: `app_files <sheet.png>`.
//! GIMP's mascot is the pack's own picture, read from Papirus when the sheet is drawn; Krita's is our icon of the program without its
//! plate; Blender's has the outline its makers gave it (`assets/logos`). `save` keeps the chosen ones (`chosen`) and Blender itself.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconContext, IconDoc, Kind, Node, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

#[path = "file_objects.rs"]
#[allow(dead_code)]
pub mod file_objects;
use file_objects::*;

/// A program's picture from the icon pack, over the whole canvas.
fn mascot(name: &str, app: &str) -> IconDoc {
    let path = format!("{}/.local/share/icons/Papirus/64x64/apps/{app}.svg", std::env::var("HOME").unwrap());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no app icon {app}"));
    let start = text.find("<svg").unwrap();
    let inner = &text[start + text[start..].find('>').unwrap() + 1..text.rfind("</svg>").unwrap()];
    thing(name, vec![("mascot", format!("<svg x=\"0\" y=\"0\" width=\"512\" height=\"512\" viewBox=\"2 2 60 60\">{inner}</svg>"), lit(0.5, 0.45))])
}

/// Blender's mark, `w` wide in the middle: the body, the white of the eye seen through it, the pupil.
pub fn blender(w: f32) -> Vec<Part> {
    let text = include_str!("../../assets/logos/blender.svg");
    let d = text.split(" d=\"").nth(1).unwrap().split('"').next().unwrap();
    let at = d.find("M7.35").expect("the mark is a pupil and a body");
    let s = w / 24.0;
    let put = |body: &str| format!("<g transform=\"translate({} {}) scale({s})\">{body}</g>", 256.0 - 12.0 * s, 256.0 - 11.8 * s);
    vec![
        ("white", put("<ellipse cx=\"15.7\" cy=\"13.1\" rx=\"5.7\" ry=\"5.5\" fill=\"#FFFFFF\"/>"), flat()),
        ("body", grad(false, 2.0, 21.5, &["#FFA63D", "#EA7600"]) + &put(&format!("<path fill-rule=\"evenodd\" d=\"{}\" fill=\"url(#g)\"/>", &d[at..])), lit(0.6, 0.45)),
        ("pupil", grad(false, 9.0, 17.0, &["#3F86CC", "#205083"]) + &put(&format!("<path d=\"{}Z\" fill=\"url(#g)\"/>", &d[..at])), lit(0.4, 0.25)),
    ]
}

/// The program itself: its mark on white (on black in the dark look), as Godot's.
fn blender_app() -> IconDoc {
    let mut d = thing("steam_icon_365670", blender(420.0));
    d.context = IconContext::App;
    let glass = Glass { enabled: true, specular: 1.0, shadow_amount: 0.4, ..Glass::default() };
    let plate = Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: [0.992; 3], bottom: [0.894, 0.902, 0.894], glass };
    d.background = Variants::new(plate);
    d.background.set(Appearance::Dark, Background { top: [0.13, 0.14, 0.16], bottom: [0.03, 0.03, 0.04], ..plate }, &|_, d| *d);
    d
}

/// Our icon of a program with its plate taken away and its picture a little larger, the same in every look.
pub fn bare(name: &str, program: &str, larger: f32) -> IconDoc {
    fn plain(n: &mut Node) {
        let props = n.props().default;
        *n.props_mut() = Variants::new(props);
        if let Kind::Group(g) = &mut n.kind {
            g.children.iter_mut().for_each(plain);
        }
    }
    let mut d = icondoc::load(&icondoc::doc_path(program)).unwrap_or_else(|e| panic!("no icon of {program}: {e:?}"));
    d.name = name.into();
    d.context = IconContext::MimeType;
    d.margin = 0.0;
    d.background = Variants::new(Background::default());
    for n in &mut d.nodes {
        plain(n);
        let mut props = n.props().default;
        props.scale *= larger;
        props.offset = props.offset.map(|v| v * larger);
        *n.props_mut() = Variants::new(props);
    }
    d
}

/// The pictures that became the icons of their types.
pub fn chosen() -> Vec<IconDoc> {
    let named = |d: &IconDoc, name: &str| IconDoc { name: name.into(), ..d.clone() };
    let (office, drawing) = (office(), drawing());
    vec![
        bare("application-x-krita", "krita", 1.12),
        thing("application-x-blender", blender(500.0)),
        named(&office[5], "application-vnd.oasis.opendocument.presentation"),
        named(&drawing[1], "image-vnd.adobe.photoshop"),
        named(&drawing[3], "application-illustrator"),
    ]
}

/// A thing drawn upright about (0, 0), its point down, put at (x, y) and turned.
pub fn placed(x: f32, y: f32, turn: f32, body: &str) -> String {
    format!("<g transform=\"translate({x} {y}) rotate({turn})\">{body}</g>")
}

pub fn brush(x: f32, y: f32, turn: f32, paint: [&str; 2]) -> Vec<Part> {
    vec![
        ("handle", placed(x, y, turn, &(grad(true, -30.0, 30.0, &["#F0A45C", "#B5642A"]) + "<path d=\"M-14 -236 Q0 -252 14 -236 Q34 -110 24 20 H-24 Q-34 -110 -14 -236 Z\" fill=\"url(#g)\"/>")), lit(0.4, 0.45)),
        ("ferrule", placed(x, y, turn, &(grad(true, -30.0, 30.0, &["#8D98A8", "#FFFFFF", "#8D98A8"]) + "<path d=\"M-25 12 H25 L32 76 H-32 Z\" fill=\"url(#g)\"/>")), lit(0.4, 0.3)),
        ("bristles", placed(x, y, turn, &(grad(false, 70.0, 190.0, &paint) + "<path d=\"M-33 74 H33 Q50 124 10 160 Q-4 174 -16 190 Q-22 164 -36 142 Q-54 112 -33 74 Z\" fill=\"url(#g)\"/>")), lit(0.4, 0.35)),
    ]
}

/// A landscape in the box (x, y, w, h).
pub fn view(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let at = |a: f32, b: f32| format!("{} {}", x + w * a, y + h * b);
    grad(false, y, y + h, &["#6CC4FF", "#D8F1FF"])
        + &format!("<clipPath id=\"v\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{r}\"/></clipPath><g clip-path=\"url(#v)\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"url(#g)\"/>")
        + &dot(x + w * 0.74, y + h * 0.27, h * 0.11, "#FFD23F")
        + &format!("<path d=\"M{} L{} L{} L{} Z\" fill=\"#5AAE7E\"/><path d=\"M{} L{} L{} L{} L{} Z\" fill=\"#2F8F5B\"/></g>", at(0.3, 1.0), at(0.68, 0.46), at(1.0, 0.8), at(1.0, 1.0), at(0.0, 1.0), at(0.0, 0.74), at(0.3, 0.42), at(0.62, 0.86), at(0.72, 1.0))
}

fn office() -> Vec<IconDoc> {
    let mut v: Vec<Part> = vec![
        ("sheet", slab(44.0, 40.0, 344.0, 432.0, 48.0, &["#6DB9F7", "#2467BE"]), lit(0.6, 0.45)),
        ("lines", [(208.0, 116.0), (248.0, 172.0), (190.0, 228.0), (150.0, 284.0), (110.0, 340.0)].iter().map(|(w, y)| bar(92.0, *y, *w, 26.0, "#FFFFFFE6")).collect(), flat()),
    ];
    v.extend([
        ("barrel", placed(346.0, 250.0, 40.0, &(grad(true, -36.0, 36.0, &["#1B2C4A", "#46669C", "#14223A"]) + "<rect x=\"-36\" y=\"-226\" width=\"72\" height=\"276\" rx=\"32\" fill=\"url(#g)\"/>")), lit(0.5, 0.5)),
        ("nib", placed(346.0, 250.0, 40.0, &(grad(true, -32.0, 32.0, &["#D79A22", "#FFF0B8", "#D79A22"]) + "<path d=\"M-34 34 H34 V62 L16 134 L0 178 L-16 134 L-34 62 Z\" fill=\"url(#g)\"/><path d=\"M0 104 V160\" stroke=\"#7A5208\" stroke-width=\"7\"/>" + &dot(0.0, 98.0, 9.0, "#7A5208"))), lit(0.5, 0.4)),
    ]);
    let letter = thing("odt-pen", v);
    let keys: String = (0..3).flat_map(|r| (0..6 + r % 2).map(move |c| (r, c))).map(|(r, c)| dot(if r % 2 == 0 { 126.0 } else { 100.0 } + c as f32 * 52.0, 312.0 + r as f32 * 50.0, 18.0, "#FFFFFF")).collect();
    let typewriter = thing("odt-typewriter", vec![
        ("paper", slab(132.0, 32.0, 248.0, 230.0, 18.0, &["#FFFFFF", "#DFE5EC"]) + &bar(166.0, 72.0, 180.0, 18.0, "#8FA3BA") + &bar(166.0, 108.0, 140.0, 18.0, "#8FA3BA") + &bar(166.0, 144.0, 164.0, 18.0, "#8FA3BA"), lit(0.3, 0.4)),
        ("roller", slab(36.0, 178.0, 440.0, 66.0, 30.0, &["#5A6678", "#252D39"]), lit(0.5, 0.4)),
        ("body", grad(false, 226.0, 470.0, &["#6DB9F7", "#2467BE"]) + &fill("M96 232 H416 L468 420 Q474 458 434 462 H78 Q38 458 44 420 Z", "url(#g)"), lit(0.6, 0.45)),
        ("keys", keys, lit(0.3, 0.3)),
    ]);
    let cells: String = (0..4).flat_map(|r| (0..3).map(move |c| (r, c))).map(|(r, c)| format!("<rect x=\"{}\" y=\"{}\" width=\"114\" height=\"70\" rx=\"14\" fill=\"#FFFFFF\" fill-opacity=\"{}\"/>", 72 + c * 127, 92 + r * 84, if r == 0 { 0.45 } else { 0.95 })).collect();
    let table = thing("ods-table", vec![
        ("board", slab(36.0, 56.0, 440.0, 400.0, 64.0, &["#74D98A", "#1E9148"]), lit(0.6, 0.45)),
        ("cells", cells, lit(0.2, 0.15)),
        ("numbers", bar(92.0, 200.0, 62.0, 20.0, "#2FA85A") + &bar(92.0, 284.0, 74.0, 20.0, "#2FA85A") + &bar(92.0, 368.0, 50.0, 20.0, "#2FA85A") + &bar(346.0, 368.0, 74.0, 20.0, "#F29F1E"), flat()),
        ("chosen", "<rect x=\"199\" y=\"260\" width=\"114\" height=\"70\" rx=\"14\" fill=\"#E6F8EB\" stroke=\"#FFC02E\" stroke-width=\"16\"/>".into(), lit(0.3, 0.35)),
    ]);
    let rows = [(144.0, "#45C46B", [96.0, 150.0, 204.0, 362.0, 416.0]), (256.0, "#FFC83D", [96.0, 254.0, 308.0, 362.0, 416.0]), (368.0, "#F2625A", [96.0, 150.0, 204.0, 258.0, 416.0])];
    let abacus = thing("ods-abacus", vec![
        ("rods", grad(false, 130.0, 380.0, &["#B9C2CE", "#8792A2"]) + &rows.iter().map(|(y, ..)| bar(50.0, y - 7.0, 412.0, 14.0, "#9AA5B4")).collect::<String>(), flat()),
        ("beads", rows.iter().map(|(y, c, xs)| xs.iter().map(|x| format!("<rect x=\"{}\" y=\"{}\" width=\"48\" height=\"88\" rx=\"24\" fill=\"{c}\"/>", x - 24.0, y - 44.0)).collect::<String>()).collect(), lit(0.6, 0.4)),
        ("frame", grad(false, 40.0, 472.0, &["#D08A4C", "#8A4F22"]) + "<path fill-rule=\"evenodd\" d=\"M80 36 H432 Q480 36 480 84 V428 Q480 476 432 476 H80 Q32 476 32 428 V84 Q32 36 80 36 Z M90 84 Q72 84 72 102 V410 Q72 428 90 428 H422 Q440 428 440 410 V102 Q440 84 422 84 Z\" fill=\"url(#g)\"/>", lit(0.5, 0.45)),
    ]);
    let screen = thing("odp-screen", vec![
        ("legs", line("M256 340 V404 M256 392 L164 470 M256 392 L348 470", 26.0, "#6B7788"), lit(0.4, 0.4)),
        ("screen", slab(60.0, 70.0, 392.0, 290.0, 20.0, &["#FFFFFF", "#E8EBF0"]), lit(0.3, 0.45)),
        ("pie", dot(178.0, 226.0, 78.0, "#F5852A") + "<path d=\"M178 226 V148 A78 78 0 0 1 256 226 Z\" fill=\"#FFC24D\"/>" + &bar(292.0, 168.0, 120.0, 24.0, "#F5852A") + &bar(292.0, 214.0, 92.0, 24.0, "#B9C2CE") + &bar(292.0, 260.0, 108.0, 24.0, "#B9C2CE"), flat()),
        ("top", slab(36.0, 40.0, 440.0, 62.0, 30.0, &["#FFA35C", "#DB5F14"]), lit(0.6, 0.45)),
    ]);
    let rest = "M240 262 V72 A196 196 0 1 0 436 262 Z";
    let pie = thing("odp-pie", vec![
        ("side", format!("<g transform=\"translate(0 38)\">{}</g>", fill(rest, "#A63F08")), lit(0.3, 0.45)),
        ("rest", grad(false, 70.0, 460.0, &["#FFA35C", "#E8691C"]) + &fill(rest, "url(#g)"), lit(0.6, 0.0)),
        ("slice side", format!("<g transform=\"translate(0 34)\">{}</g>", fill("M284 220 V42 A178 178 0 0 1 462 220 Z", "#B87A0C")), lit(0.3, 0.4)),
        ("slice", grad(false, 40.0, 224.0, &["#FFE07A", "#F7B52B"]) + &fill("M284 220 V42 A178 178 0 0 1 462 220 Z", "url(#g)"), lit(0.6, 0.0)),
    ]);
    vec![letter, typewriter, table, abacus, screen, pie]
}

/// The two letters of a program on its tile.
pub fn tile(name: &str, plate: &[&str; 2], ink: &str, letters: &str) -> IconDoc {
    thing(name, vec![
        ("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, plate) + &format!("<rect x=\"50\" y=\"50\" width=\"412\" height=\"412\" rx=\"86\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"14\" stroke-opacity=\"0.85\"/>"), lit(0.5, 0.45)),
        ("letters", letters.replace("INK", ink), lit(0.2, 0.2)),
    ])
}

fn sheet_of_glass(y: f32, colours: &[&str; 2]) -> String {
    grad(false, y - 104.0, y + 104.0, colours) + &fill(&format!("M256 {} L468 {y} L256 {} L44 {y} Z", y - 104.0, y + 104.0), "url(#g)")
}

fn drawing() -> Vec<IconDoc> {
    let layers = thing("psd-layers", vec![
        ("low", sheet_of_glass(356.0, &["#2A5CC4", "#173C8C"]), lit(0.5, 0.45)),
        ("middle", sheet_of_glass(258.0, &["#4C9BF5", "#2A6FD6"]), lit(0.5, 0.45)),
        ("top", sheet_of_glass(158.0, &["#FFFFFF", "#D9ECFF"]), lit(0.6, 0.45)),
        ("picture", format!("<g transform=\"matrix(1.86 0.912 -1.86 0.912 256 66.8)\">{}</g>", view(4.0, 4.0, 92.0, 92.0, 6.0)), flat()),
    ]);
    let ps = tile("psd-tile", &["#0E3358", "#041A30"], "#54BEFF", &(line("M152 366 V150 H206 A62 62 0 0 1 206 274 H152", 38.0, "INK") + &line("M364 238 C342 214 294 216 296 250 C298 286 370 272 370 320 C370 362 310 366 286 336", 34.0, "INK")));
    let nib = placed(300.0, 206.0, 38.0, &(grad(false, -110.0, 210.0, &["#FFC46B", "#EE7B12"]) + "<path d=\"M-62 -96 H62 L112 34 L0 214 L-112 34 Z\" fill=\"url(#g)\" stroke=\"url(#g)\" stroke-width=\"14\" stroke-linejoin=\"round\"/>"));
    let vector = thing("ai-nib", vec![
        ("curve", line("M170 384 C250 500 410 480 466 330", 20.0, "#F29130"), lit(0.3, 0.3)),
        ("nib", nib, lit(0.6, 0.5)),
        ("collar", placed(300.0, 206.0, 38.0, &slab(-76.0, -170.0, 152.0, 82.0, 26.0, &["#5A6678", "#252D39"])), lit(0.5, 0.4)),
        ("slit", placed(300.0, 206.0, 38.0, &(line("M0 60 V196", 13.0, "#6B2F00") + &dot(0.0, 42.0, 27.0, "#6B2F00"))), flat()),
        ("anchors", "<rect x=\"140\" y=\"354\" width=\"56\" height=\"56\" rx=\"10\" fill=\"#FFFFFF\" stroke=\"#F29130\" stroke-width=\"13\"/><rect x=\"436\" y=\"302\" width=\"56\" height=\"56\" rx=\"10\" fill=\"#FFFFFF\" stroke=\"#F29130\" stroke-width=\"13\"/>".into(), lit(0.3, 0.35)),
    ]);
    let ai = tile("ai-tile", &["#4A2600", "#271300"], "#FFA32B", &(line("M118 366 L200 150 L282 366 M150 292 H250", 38.0, "INK") + &line("M362 238 V366", 38.0, "INK") + &dot(362.0, 168.0, 24.0, "INK")));
    let mut retouch: Vec<Part> = vec![
        ("photo", slab(28.0, 96.0, 416.0, 352.0, 40.0, &["#FFFFFF", "#DDE3EA"]), lit(0.5, 0.45)),
        ("view", view(60.0, 128.0, 352.0, 288.0, 18.0), flat()),
        ("stroke", line("M116 344 C160 296 200 384 250 336", 34.0, "#E94E77"), lit(0.2, 0.15)),
    ];
    retouch.extend(brush(334.0, 214.0, 42.0, ["#FF7C9C", "#D9315E"]));
    vec![layers, ps, vector, ai, mascot("xcf-wilber", "gimp"), thing("xcf-photo", retouch)]
}

fn studio() -> Vec<IconDoc> {
    let mut palette: Vec<Part> = vec![
        ("board", grad(false, 60.0, 460.0, &["#FBE3BC", "#D9A765"]) + "<path fill-rule=\"evenodd\" d=\"M244 64 C112 64 28 154 28 264 C28 384 132 456 230 456 C292 456 298 412 280 382 C260 346 288 314 334 314 H396 C448 314 474 282 474 236 C474 130 372 64 244 64 Z\" fill=\"url(#g)\"/>", lit(0.5, 0.45)),
        ("paint", dot(108.0, 250.0, 42.0, "#19C8E8") + &dot(160.0, 152.0, 42.0, "#E040C8") + &dot(272.0, 126.0, 42.0, "#FFD62E") + &dot(142.0, 356.0, 42.0, "#4875F0"), lit(0.5, 0.35)),
    ];
    palette.extend(brush(358.0, 232.0, 34.0, ["#7FA6FF", "#3C62E0"]));
    let cube = thing("blend-cube", vec![
        ("chosen", format!("<path d=\"M256 62 L438 156 V362 L256 454 L74 362 V156 Z\" fill=\"#FF9A1F\" stroke=\"#FF9A1F\" stroke-width=\"52\" stroke-linejoin=\"round\"/>"), lit(0.5, 0.45)),
        ("left", grad(false, 156.0, 454.0, &["#A9B0BA", "#79818D"]) + &fill("M74 156 L256 248 V454 L74 362 Z", "url(#g)"), flat()),
        ("right", grad(false, 156.0, 454.0, &["#7D8591", "#535B67"]) + &fill("M438 156 L256 248 V454 L438 362 Z", "url(#g)"), flat()),
        ("top", grad(false, 62.0, 248.0, &["#EDF0F4", "#C9CFD7"]) + &fill("M256 62 L438 156 L256 248 L74 156 Z", "url(#g)"), flat()),
        ("origin", dot(256.0, 258.0, 25.0, "#FF9A1F") + "<circle cx=\"256\" cy=\"258\" r=\"25\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"8\"/>", lit(0.2, 0.3)),
    ]);
    let holes: String = (0..6).map(|i| 66 + i * 67).flat_map(|x| [(x, 100), (x, 372)]).map(|(x, y)| format!("<rect x=\"{x}\" y=\"{y}\" width=\"44\" height=\"40\" rx=\"11\" fill=\"#E8EDF3\"/>")).collect();
    let film = thing("kden-film", vec![
        ("film", slab(36.0, 76.0, 440.0, 360.0, 48.0, &["#465160", "#1C222B"]), lit(0.6, 0.45)),
        ("holes", holes, flat()),
        ("frame", slab(66.0, 162.0, 380.0, 188.0, 24.0, &["#79C0FF", "#2B74D0"]), lit(0.4, 0.2)),
        ("play", fill("M222 206 L302 256 L222 306 Z", "#FFFFFF"), lit(0.3, 0.3)),
    ]);
    let tracks = [(96.0, 156.0, 150.0, "#5AB4FF"), (262.0, 156.0, 154.0, "#8A7BFF"), (96.0, 246.0, 214.0, "#45CF8A"), (326.0, 246.0, 90.0, "#FFC83D"), (96.0, 336.0, 118.0, "#FF7C9C"), (230.0, 336.0, 186.0, "#5AB4FF")];
    let timeline = thing("kden-timeline", vec![
        ("panel", slab(36.0, 76.0, 440.0, 384.0, 72.0, &["#4B5665", "#1C222B"]), lit(0.6, 0.45)),
        ("tracks", tracks.iter().map(|(x, y, w, c)| format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"70\" rx=\"18\" fill=\"{c}\"/>")).collect(), lit(0.4, 0.2)),
        ("head", line("M256 96 V440", 20.0, "#FF4B4B") + &fill("M212 44 H300 V84 L256 124 L212 84 Z", "#FF4B4B"), lit(0.5, 0.45)),
    ]);
    vec![bare("kra-disc", "krita", 1.12), thing("kra-palette", palette), thing("blend-mark", blender(500.0)), cube, film, timeline]
}

fn main() {
    let out_path = std::env::args().nth(1).expect("app_files <sheet.png>");
    let mut r = Renderer::new();
    r.tune = load_tune();
    if std::env::args().nth(2).is_some_and(|a| a == "save") {
        for d in chosen().iter().chain([&blender_app()]) {
            println!("{}: {}", d.name, if icondoc::save_generated(d).unwrap() { "saved" } else { "edited since, not overwritten" });
        }
    }
    sheet(&mut r, &[vec![blender_app()], office(), drawing(), studio()], &out_path);
}
