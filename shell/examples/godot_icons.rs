//! Icons for the Godot editor and for its files, ideas to choose from: `godot_icons <sheet.png> [save]`. The robot keeps the shape its makers
//! gave it. The first row is the editor on its plates, the next ones the files, two ideas a type; the last the shells.
use memrium_de::icondoc::{Appearance, Background, FillKind, Glass, IconContext, IconDoc, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

#[path = "file_objects.rs"]
#[allow(dead_code)]
mod file_objects;
use file_objects::*;

const SKULL: &str = "M25 55 C8.66 52.9 8 44.5 8 44.5 V25 L4 21 L9 14 L14 17 L18 13 V7 L26 4 L28 9 H36 L38 4 L46 7 V13 L50 17 L55 14 L60 21 L56 25 V44.5 C56 44.5 55.5 54.8 39 55 Z";
const MOUTH: &str = "M8 42 H17 V46.4 H27 V42 H37 V46.4 H47 V42 H56";
const BLUE: [&str; 2] = ["#63B3EA", "#2C74AE"];
const INK: &str = "#2B3440";

/// The robot, `w` wide about (cx, cy): its skull in `paint`, the whites of its eyes, nose and mouth in `white`.
struct Robot {
    cx: f32,
    cy: f32,
    w: f32,
}

impl Robot {
    fn put(&self, body: &str) -> String {
        let s = self.w / 56.0;
        format!("<g transform=\"translate({} {}) scale({s})\">{body}</g>", self.cx - 32.0 * s, self.cy - 29.5 * s)
    }
    fn skull(&self, colours: &[&str]) -> String {
        grad(false, 4.0, 55.0, colours) + &self.put(&format!("<path d=\"{SKULL}\" fill=\"url(#g)\" stroke=\"url(#g)\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>"))
    }
    fn eyes(&self, white: &str, pupil: &str) -> String {
        self.put(&(dot(20.0, 29.0, 6.6, white) + &dot(44.0, 29.0, 6.6, white) + &dot(20.8, 29.4, 4.1, pupil) + &dot(43.2, 29.4, 4.1, pupil)))
    }
    fn mouth(&self, white: &str) -> String {
        self.put(&(line("M32 28.4 V35.4", 4.0, white) + &format!("<path d=\"{MOUTH}\" fill=\"none\" stroke=\"{white}\" stroke-width=\"2.5\" stroke-linejoin=\"round\"/>")))
    }
    fn whole(&self) -> Vec<Part> {
        vec![("skull", self.skull(&BLUE), lit(0.6, 0.45)), ("mouth", self.mouth("#FFFFFF"), lit(0.2, 0.15)), ("eyes", self.eyes("#FFFFFF", INK), lit(0.2, 0.15))]
    }
}

fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
    [16, 8, 0].map(|k| (v >> k & 255) as f32 / 255.0)
}

fn app(name: &str, plate: [&str; 2], specular: f32, parts: Vec<Part>) -> IconDoc {
    let mut d = thing(name, parts);
    d.context = IconContext::App;
    let plate = Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: rgb(plate[0]), bottom: rgb(plate[1]), glass: Glass { enabled: true, specular, shadow_amount: 0.4, ..Glass::default() } };
    d.background = Variants::new(plate);
    // the dark look: the same robot on black
    d.background.set(Appearance::Dark, Background { top: [0.13, 0.14, 0.16], bottom: [0.03, 0.03, 0.04], ..plate }, &|_, d| *d);
    d
}

fn editor() -> Vec<IconDoc> {
    let big = Robot { cx: 256.0, cy: 258.0, w: 412.0 };
    let white = app("godot-white", ["#FDFDFD", "#E4E6E4"], 1.0, big.whole());
    let glass = app("godot-glass", ["#6CC0F5", "#235F96"], 0.8, vec![
        ("skull", big.skull(&["#FFFFFF", "#DCEBF8"]), lit(0.8, 0.45)),
        ("mouth", big.mouth("#2F78B4"), flat()),
        ("eyes", big.eyes("#2F78B4", "#FFFFFF"), flat()),
    ]);
    let grid: String = (1..8).map(|i| { let k = i * 64; format!("M{k} 0 V512 M0 {k} H512 ") }).collect();
    let print = app("godot-print", ["#34536F", "#152536"], 0.8, {
        let mut v: Vec<Part> = vec![("grid", line(&grid, 3.0, "#8CC4EC55"), flat())];
        v.extend(big.whole());
        v
    });
    // the plate itself is the head
    let mut face = app("godot-face", ["#6CBBF0", "#2A6FA8"], 0.8, vec![
        ("mouth", "<path d=\"M0 366 H112 V414 H212 V366 H300 V414 H400 V366 H512\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"28\" stroke-linejoin=\"round\"/>".into(), lit(0.3, 0.3)),
        ("nose", bar(236.0, 202.0, 40.0, 104.0, "#FFFFFF"), lit(0.3, 0.3)),
        ("eyes", dot(128.0, 208.0, 76.0, "#FFFFFF") + &dot(384.0, 208.0, 76.0, "#FFFFFF"), lit(0.4, 0.35)),
        ("pupils", dot(136.0, 212.0, 46.0, INK) + &dot(376.0, 212.0, 46.0, INK) + &dot(120.0, 194.0, 14.0, "#FFFFFF") + &dot(360.0, 194.0, 14.0, "#FFFFFF"), flat()),
    ]);
    let night = Background { top: rgb("#2C6A9C"), bottom: rgb("#0E2438"), ..face.background.default };
    face.background.set(Appearance::Dark, night, &|_, d| *d);
    // the floor of the 3D view, with its red and blue axes
    let floor: String = (-7..=7).map(|i| format!("M{} 330 L{} 520 ", 256 + i * 44, 256 + i * 150)).chain([352, 384, 432, 500].iter().map(|y| format!("M-40 {y} H552 "))).collect();
    let stand = Robot { cx: 256.0, cy: 226.0, w: 372.0 };
    let view = app("godot-view", ["#8FD0F7", "#EAF5FC"], 0.9, {
        let mut v: Vec<Part> = vec![
            ("floor", grad(false, 326.0, 512.0, &["#5D7C96", "#34495C"]) + "<rect x=\"-10\" y=\"328\" width=\"532\" height=\"200\" fill=\"url(#g)\"/>", flat()),
            ("lines", line(&floor, 4.0, "#C8E2F566"), flat()),
            ("axes", line("M256 330 L256 520", 8.0, "#4C9BFF") + &line("M-40 432 H552", 8.0, "#FF5A67"), flat()),
        ];
        v.extend(stand.whole());
        v
    });
    let lower = Robot { cx: 256.0, cy: 284.0, w: 412.0 };
    let upper = Robot { cx: 256.0, cy: 244.0, w: 412.0 };
    let thick = app("godot-thick", ["#FFFFFF", "#CFE4F4"], 1.0, {
        let mut v: Vec<Part> = vec![("side", lower.skull(&["#1F5A8C", "#174468"]), lit(0.3, 0.5))];
        v.extend(upper.whole());
        v
    });
    vec![white, glass, print, face, view, thick]
}

/// A page with a folded corner, in `colours`.
fn paper(colours: &[&str; 2], fold: &str) -> Vec<Part> {
    vec![
        ("page", grad(false, 24.0, 488.0, colours) + "<path d=\"M124 24 H318 L424 130 V452 Q424 488 388 488 H124 Q88 488 88 452 V60 Q88 24 124 24 Z\" fill=\"url(#g)\"/>", lit(0.5, 0.45)),
        ("fold", format!("<path d=\"M318 24 V102 Q318 130 346 130 H424 Z\" fill=\"{fold}\"/>"), lit(0.3, 0.3)),
    ]
}

fn code(x: f32, y: f32, gap: f32, h: f32, rows: &[(f32, f32, &str)]) -> String {
    rows.iter().enumerate().map(|(i, (dx, w, c))| bar(x + dx, y + i as f32 * gap, *w, h, c)).collect()
}

fn files() -> Vec<Vec<IconDoc>> {
    let alone = Robot { cx: 256.0, cy: 256.0, w: 460.0 };
    let project = thing("project-robot", alone.whole());
    let mut p = paper(&["#FFFFFF", "#DCE6EF"], "#B9CBDA");
    p.extend(Robot { cx: 256.0, cy: 300.0, w: 270.0 }.whole());
    let on_page = thing("project-page", p);

    // a robot whose body is the script
    let peek = Robot { cx: 256.0, cy: 150.0, w: 300.0 };
    let lines = code(142.0, 302.0, 42.0, 22.0, &[(0.0, 96.0, "#FF7085"), (40.0, 150.0, "#9FB6CC"), (40.0, 104.0, "#FFD166"), (80.0, 128.0, "#6FE3C1")]);
    let robot_page = thing("gd-robot", vec![
        ("page", slab(92.0, 120.0, 328.0, 364.0, 44.0, &["#33475C", "#1A2634"]), lit(0.5, 0.45)),
        ("lines", lines, flat()),
        ("skull", peek.skull(&BLUE), lit(0.6, 0.5)),
        ("mouth", peek.mouth("#FFFFFF"), flat()),
        ("eyes", peek.eyes("#FFFFFF", INK), flat()),
    ]);
    let teeth: String = (0..8).map(|i| format!("<rect x=\"212\" y=\"22\" width=\"88\" height=\"120\" rx=\"24\" transform=\"rotate({} 256 256)\" fill=\"url(#g)\"/>", i * 45)).collect();
    let cog = thing("gd-cog", vec![
        ("cog", grad(false, 22.0, 490.0, &BLUE) + &teeth + &dot(256.0, 256.0, 186.0, "url(#g)"), lit(0.6, 0.45)),
        ("face", grad(false, 120.0, 392.0, &["#22364A", "#121D29"]) + &dot(256.0, 256.0, 136.0, "url(#g)"), lit(0.3, 0.0)),
        ("braces", line("M222 186 Q192 186 192 214 V236 Q192 256 172 256 Q192 256 192 276 V298 Q192 326 222 326 M290 186 Q320 186 320 214 V236 Q320 256 340 256 Q320 256 320 276 V298 Q320 326 290 326", 24.0, "#FFFFFF") + &dot(256.0, 256.0, 15.0, "#7FD0FF"), flat()),
    ]);

    // a scene: the clapper of a film with the robot's face; the tree of its nodes
    let stripes: String = (0..5).map(|i| { let x = 40 + i * 104; format!("<path d=\"M{x} 60 h56 l-40 76 h-56 Z\" fill=\"#FFFFFF\"/>") }).collect();
    let clapper = thing("tscn-clapper", vec![
        ("board", slab(40.0, 178.0, 432.0, 296.0, 48.0, &BLUE), lit(0.6, 0.45)),
        ("mouth", "<path d=\"M42 380 H142 V420 H214 V380 H298 V420 H370 V380 H470\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"17\" stroke-linejoin=\"round\"/>".to_string() + &bar(242.0, 262.0, 28.0, 66.0, "#FFFFFF"), flat()),
        ("eyes", [150.0, 362.0].iter().map(|x| dot(*x, 282.0, 46.0, "#FFFFFF") + &dot(*x + if *x < 256.0 { 5.0 } else { -5.0 }, 285.0, 28.0, INK)).collect(), lit(0.2, 0.15)),
        ("arm", format!("<g transform=\"rotate(-9 62 178) translate(0 40)\"><clipPath id=\"c\"><rect x=\"40\" y=\"60\" width=\"432\" height=\"76\" rx=\"22\"/></clipPath><rect x=\"40\" y=\"60\" width=\"432\" height=\"76\" rx=\"22\" fill=\"#22303F\"/><g clip-path=\"url(#c)\">{stripes}</g></g>"), lit(0.5, 0.4)),
    ]);
    let tree = thing("tscn-tree", vec![
        ("links", line("M130 132 V400 H300 M130 262 H300", 28.0, "#8A9BAD"), lit(0.3, 0.3)),
        ("root", slab(44.0, 40.0, 260.0, 124.0, 46.0, &BLUE) + &dot(110.0, 102.0, 24.0, "#FFFFFF") + &bar(152.0, 90.0, 112.0, 24.0, "#FFFFFFDD"), lit(0.6, 0.45)),
        ("second", slab(212.0, 202.0, 260.0, 118.0, 46.0, &["#FF9A94", "#E5535A"]) + &dot(276.0, 261.0, 23.0, "#FFFFFF") + &bar(318.0, 249.0, 112.0, 24.0, "#FFFFFFDD"), lit(0.6, 0.45)),
        ("third", slab(212.0, 354.0, 260.0, 118.0, 46.0, &["#93E2A5", "#37AE63"]) + &dot(276.0, 413.0, 23.0, "#FFFFFF") + &bar(318.0, 401.0, 84.0, 24.0, "#FFFFFFDD"), lit(0.6, 0.45)),
    ]);

    // a resource: a cube with the robot on one side and what the file is written in on the other: text or bits
    let box_of = |name: &str, [top, left, right]: [[&str; 2]; 3], ink: &str, said: String| {
        let robot = Robot { cx: 95.0, cy: 102.0, w: 156.0 };
        let on_left = |body: String| format!("<g transform=\"matrix(1 0.484 0 1 66 164)\">{body}</g>");
        thing(name, vec![
            ("left", grad(false, 150.0, 470.0, &left) + &fill("M66 164 L256 256 V462 L66 370 Z", "url(#g)"), lit(0.4, 0.45)),
            ("right", grad(false, 150.0, 470.0, &right) + &fill("M446 164 L256 256 V462 L446 370 Z", "url(#g)"), lit(0.4, 0.45)),
            ("top", grad(false, 64.0, 256.0, &top) + &fill("M256 70 L446 164 L256 256 L66 164 Z", "url(#g)"), lit(0.6, 0.0)),
            ("robot", on_left(robot.put(&format!("<path d=\"{SKULL}\" fill=\"#FFFFFF\"/>"))), lit(0.2, 0.25)),
            ("face", on_left(robot.eyes(ink, "#FFFFFF") + &robot.mouth(ink)), flat()),
            ("said", format!("<g transform=\"matrix(1 -0.484 0 1 256 256)\">{said}</g>"), lit(0.2, 0.25)),
        ])
    };
    let braces = line("M78 38 Q54 38 54 62 V84 Q54 103 34 103 Q54 103 54 122 V144 Q54 168 78 168 M112 38 Q136 38 136 62 V84 Q136 103 156 103 Q136 103 136 122 V144 Q136 168 112 168", 19.0, "#FFFFFF");
    let digit = |i: usize, row: usize, one: bool| {
        let (x, y) = (24.0 + i as f32 * 52.0, 28.0 + row as f32 * 84.0);
        if one { format!("M{} {} L{} {y} V{}", x + 6.0, y + 12.0, x + 21.0, y + 66.0) } else { format!("M{0} {1} a16 16 0 0 1 32 0 v34 a16 16 0 0 1 -32 0 Z", x + 3.0, y + 16.0) }
    };
    let bits: String = (0..6).map(|k| digit(k % 3, k / 3, k % 2 == 1)).collect();
    let cube = box_of("tres-cube", [["#A9DAFA", "#74BDEE"], ["#4C9CD6", "#2A6CA3"], ["#357FB9", "#1D5180"]], "#2F78B4", braces);
    let bit_cube = box_of("res-cube", [["#8FA3C4", "#647BA3"], ["#4A5F88", "#2B3A5C"], ["#354769", "#1B2640"]], "#33456B", line(&bits, 15.0, "#7CF0B4"));
    let gem = thing("tres-gem", vec![
        ("gem", grad(false, 70.0, 460.0, &["#7FE3D4", "#1F9C9A"]) + &fill("M148 78 H364 L468 204 L256 456 L44 204 Z", "url(#g)"), lit(0.6, 0.45)),
        ("crown", "<path d=\"M148 78 L176 204 H44 Z\" fill=\"#C8F8EF\" fill-opacity=\"0.75\"/><path d=\"M364 78 L336 204 H468 Z\" fill=\"#0E6F72\" fill-opacity=\"0.35\"/><path d=\"M148 78 H364 L336 204 H176 Z\" fill=\"#FFFFFF\" fill-opacity=\"0.35\"/>".into(), flat()),
        ("foot", "<path d=\"M44 204 H176 L256 456 Z\" fill=\"#FFFFFF\" fill-opacity=\"0.18\"/><path d=\"M468 204 H336 L256 456 Z\" fill=\"#0B4E55\" fill-opacity=\"0.35\"/>".into(), flat()),
    ]);

    // a shader: a ball in all colours; the same ball half still a net
    let ball = "<defs><clipPath id=\"b\"><circle cx=\"256\" cy=\"256\" r=\"216\"/></clipPath><radialGradient id=\"r\"><stop offset=\"0\" stop-color=\"#FF4F6D\"/><stop offset=\"1\" stop-color=\"#FF4F6D\" stop-opacity=\"0\"/></radialGradient><radialGradient id=\"y\"><stop offset=\"0\" stop-color=\"#FFD23F\"/><stop offset=\"1\" stop-color=\"#FFD23F\" stop-opacity=\"0\"/></radialGradient><radialGradient id=\"t\"><stop offset=\"0\" stop-color=\"#2BE0B5\"/><stop offset=\"1\" stop-color=\"#2BE0B5\" stop-opacity=\"0\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"216\" fill=\"#4A63F0\"/><g clip-path=\"url(#b)\"><circle cx=\"110\" cy=\"350\" r=\"260\" fill=\"url(#r)\"/><circle cx=\"230\" cy=\"90\" r=\"230\" fill=\"url(#y)\"/><circle cx=\"440\" cy=\"210\" r=\"230\" fill=\"url(#t)\"/></g>";
    let shade = "<defs><radialGradient id=\"s\" cx=\"0.36\" cy=\"0.28\" r=\"0.8\"><stop offset=\"0\" stop-color=\"#FFFFFF\" stop-opacity=\"0.75\"/><stop offset=\"0.3\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/><stop offset=\"0.62\" stop-color=\"#0A1030\" stop-opacity=\"0\"/><stop offset=\"1\" stop-color=\"#0A1030\" stop-opacity=\"0.6\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"216\" fill=\"url(#s)\"/>";
    let sphere = thing("shader-ball", vec![("ball", ball.into(), lit(0.5, 0.45)), ("shade", shade.into(), flat())]);
    let mut net = String::from("M256 40 A216 216 0 0 1 256 472 M256 40 V472 M256 256 H472 M256 144 H440 M256 368 H440 ");
    for rx in [76, 150] {
        net += &format!("M256 40 A{rx} 216 0 0 1 256 472 ");
    }
    let half = thing("shader-net", vec![
        ("dark", grad(false, 40.0, 472.0, &["#2E3F55", "#141E2B"]) + &dot(256.0, 256.0, 216.0, "url(#g)"), lit(0.5, 0.45)),
        ("net", line(&net, 9.0, "#7FD0FF"), flat()),
        ("half", format!("<defs><clipPath id=\"h\"><rect x=\"0\" y=\"0\" width=\"256\" height=\"512\"/></clipPath></defs><g clip-path=\"url(#h)\">{ball}{shade}</g>"), lit(0.3, 0.0)),
    ]);
    vec![vec![project, on_page, robot_page, cog, clapper, tree], vec![cube, gem, sphere, half, bit_cube]]
}

/// The pictures of the files, under the names Files asks for.
pub fn chosen_files() -> Vec<IconDoc> {
    let rows = files();
    [
        (0, 0, "application-x-godot-project"),
        (0, 2, "application-x-gdscript"),
        (0, 3, "application-x-godot-config"),
        (0, 4, "application-x-godot-scene"),
        (0, 5, "application-x-godot-binary-scene"),
        (1, 0, "application-x-godot-resource"),
        (1, 4, "application-x-godot-binary-resource"),
        (1, 3, "application-x-godot-shader"),
    ]
    .map(|(row, i, name)| IconDoc { name: name.into(), ..rows[row][i].clone() })
    .to_vec()
}

/// The editor: the robot on white (black in the dark look), under each name its launchers use.
fn chosen_editor() -> Vec<IconDoc> {
    let robot = editor().swap_remove(0);
    ["steam_icon_404790", "godot", "org.godotengine.Godot"].map(|name| IconDoc { name: name.into(), ..robot.clone() }).to_vec()
}

fn main() {
    let out_path = std::env::args().nth(1).expect("godot_icons <sheet.png>");
    let mut r = Renderer::new();
    r.tune = load_tune();
    if let Ok(path) = std::env::var("LOOKS") {
        // the editor's icon in every look, now and new
        let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark];
        let new = chosen_editor().swap_remove(0);
        let mut out = image::RgbaImage::from_pixel(looks.len() as u32 * 216 + 16, 448, image::Rgba([96, 108, 132, 255]));
        for (j, d) in memrium_de::icondoc::load(&memrium_de::icondoc::doc_path(&new.name)).iter().chain([&new]).enumerate() {
            for (i, look) in looks.iter().enumerate() {
                image::imageops::overlay(&mut out, &r.render(d, *look, 200), 16 + i as i64 * 216, 16 + j as i64 * 216);
            }
        }
        out.save(path).unwrap();
    }
    if std::env::args().nth(2).is_some_and(|a| a == "save") {
        for d in chosen_editor().iter().chain(&chosen_files()) {
            println!("{}: {}", d.name, if memrium_de::icondoc::save_generated(d).unwrap() { "saved" } else { "edited since, not overwritten" });
        }
    }
    let mut rows = vec![editor()];
    rows.extend(files());
    rows.push(monitors());
    sheet(&mut r, &rows, &out_path);
}
