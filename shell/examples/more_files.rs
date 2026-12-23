//! Ideas for the rest of the file types (music, 3D printing, code, games, archives, office): `more_files <folder>` draws three sheets
//! into the folder and prints where each picture stands (`LABEL <sheet> <x> <y> <name>`), to write the names over them.
//! The marks of programs are their makers' (`assets/logos`, simple-icons) or our own icons without their plates.
use memrium_de::icondoc::{self, IconDoc, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

#[path = "app_files.rs"]
#[allow(dead_code)]
mod app_files;
use app_files::file_objects::*;
use app_files::{bare, placed, tile};

fn hex(c: [f32; 3]) -> String {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// The outline of a mark from `assets/logos`.
fn outline(slug: &str) -> String {
    let path = format!("{}/../assets/logos/{slug}.svg", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no logo {slug}"));
    text.split(" d=\"").nth(1).unwrap().split('"').next().unwrap().to_string()
}

/// A mark `w` wide in the middle of the canvas, painted downwards through `colours`.
fn mark(slug: &str, w: f32, colours: &[&str]) -> String {
    let s = w / 24.0;
    grad(false, 0.0, 24.0, colours) + &format!("<g transform=\"translate({0} {0}) scale({s})\"><path d=\"{1}\" fill=\"url(#g)\"/></g>", 256.0 - w / 2.0, outline(slug))
}

/// A mark alone, with what shows through its holes under it.
fn alone(name: &str, slug: &str, colours: &[&str], under: &str) -> IconDoc {
    thing(name, vec![("under", under.to_string(), flat()), ("mark", mark(slug, 440.0, colours), lit(0.6, 0.45))])
}

const PAGE: &str = "M124 24 H318 L424 130 V452 Q424 488 388 488 H124 Q88 488 88 452 V60 Q88 24 124 24 Z";

/// A page in two colours, its corner folded.
fn page(top: &str, bottom: &str, fold: &str) -> Vec<Part> {
    vec![
        ("page", grad(false, 24.0, 488.0, &[top, bottom]) + &format!("<path d=\"{PAGE}\" fill=\"url(#g)\"/>"), lit(0.5, 0.45)),
        ("fold", format!("<path d=\"M318 24 V102 Q318 130 346 130 H424 Z\" fill=\"{fold}\"/>"), lit(0.3, 0.3)),
    ]
}

/// Our icon of a program with the page for its plate: the plate's own colours, the mark on it.
fn plated(name: &str, program: &str, size: f32) -> IconDoc {
    let icon = icondoc::load(&icondoc::doc_path(program)).unwrap_or_else(|e| panic!("no icon of {program}: {e:?}"));
    let plate = icon.background.default;
    let fold = plate.top.map(|v| v + (1.0 - v) * 0.45);
    let mut d = thing(name, page(&hex(plate.top), &hex(plate.bottom), &hex(fold)));
    for mut n in icon.nodes {
        let mut p = n.props().default;
        p.scale *= size;
        p.offset = [p.offset[0] * size, p.offset[1] * size + 0.06];
        *n.props_mut() = Variants::new(p);
        n.id = d.next_id;
        d.next_id += 1;
        d.nodes.push(n);
    }
    d
}

fn ring(x: f32, y: f32, r: f32, width: f32, colour: &str) -> String {
    format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{width}\"/>")
}

fn rect(x: f32, y: f32, w: f32, h: f32, r: f32, colour: &str) -> String {
    format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{r}\" fill=\"{colour}\"/>")
}

/// A cube seen from a corner; (x, y) is the middle of its top.
fn cube(x: f32, y: f32, w: f32, [top, left, right]: [&str; 3]) -> String {
    let (h, d) = (w * 0.5, w * 1.08);
    let face = |p: [(f32, f32); 4], c: &str| {
        let pts: String = p.iter().map(|(a, b)| format!("{a},{b} ")).collect();
        format!("<polygon points=\"{pts}\" fill=\"{c}\" stroke=\"{c}\" stroke-width=\"4\" stroke-linejoin=\"round\"/>")
    };
    face([(x - w, y), (x, y + h), (x, y + h + d), (x - w, y + d)], left) + &face([(x + w, y), (x, y + h), (x, y + h + d), (x + w, y + d)], right) + &face([(x, y - h), (x + w, y), (x, y + h), (x - w, y)], top)
}

fn music() -> Vec<IconDoc> {
    let white: String = (0..5).map(|i| rect(56.0 + i as f32 * 81.0, 150.0, 76.0, 286.0, 16.0, "url(#g)")).collect();
    let black: String = [0.0, 1.0, 3.0].iter().map(|i| rect(108.0 + i * 81.0, 142.0, 52.0, 168.0, 12.0, "url(#g)")).collect();
    let piano = thing("mid 1", vec![
        ("case", slab(32.0, 72.0, 448.0, 384.0, 52.0, &["#4A5262", "#171B22"]), lit(0.6, 0.45)),
        ("lamps", dot(84.0, 110.0, 12.0, "#FF5F6D") + &dot(120.0, 110.0, 12.0, "#5FE37A") + &rect(300.0, 98.0, 136.0, 24.0, 12.0, "#0D1014"), flat()),
        ("white", grad(false, 150.0, 436.0, &["#FFFFFF", "#D9DEE6"]) + &white, lit(0.3, 0.3)),
        ("black", grad(false, 142.0, 310.0, &["#3A4150", "#0E1116"]) + &black, lit(0.5, 0.45)),
    ]);
    let pins: String = [180.0f32, 225.0, 270.0, 315.0, 360.0].iter().map(|a| { let r = a.to_radians(); dot(256.0 + r.cos() * 112.0, 262.0 + r.sin() * 112.0, 25.0, "url(#g)") }).collect();
    let plug = thing("mid 2", vec![
        ("shell", grad(false, 36.0, 476.0, &["#F4F6F9", "#8793A3"]) + &dot(256.0, 256.0, 220.0, "url(#g)"), lit(0.6, 0.45)),
        ("face", grad(false, 80.0, 432.0, &["#3A4150", "#14181F"]) + &dot(256.0, 256.0, 176.0, "url(#g)"), lit(0.2, 0.0)),
        ("pins", grad(false, 140.0, 290.0, &["#FFE9A6", "#D99A1E"]) + &pins, lit(0.5, 0.4)),
        ("key", rect(216.0, 372.0, 80.0, 74.0, 20.0, "#B4BECB"), lit(0.3, 0.2)),
    ]);
    let grooves: String = [198.0, 176.0, 154.0, 132.0].iter().map(|r| ring(256.0, 256.0, *r, 5.0, "#FFFFFF22")).collect();
    let record = thing("audio 1", vec![
        ("disc", grad(false, 36.0, 476.0, &["#3B414D", "#0C0E12"]) + &dot(256.0, 256.0, 220.0, "url(#g)"), lit(0.6, 0.45)),
        ("grooves", grooves + "<path d=\"M256 256 L110 92 A220 220 0 0 1 200 44 Z M256 256 L402 420 A220 220 0 0 1 312 468 Z\" fill=\"#FFFFFF\" fill-opacity=\"0.13\"/>", flat()),
        ("label", grad(false, 164.0, 348.0, &["#FF8A5C", "#E8386B"]) + &dot(256.0, 256.0, 92.0, "url(#g)"), lit(0.4, 0.2)),
        ("hole", dot(256.0, 256.0, 17.0, "#FFFFFF"), flat()),
    ]);
    let reel = |x: f32| ring(x, 238.0, 32.0, 18.0, "#FFFFFF") + &(0..3).map(|i| format!("<rect x=\"{}\" y=\"216\" width=\"8\" height=\"44\" fill=\"#FFFFFF\" transform=\"rotate({} {x} 238)\"/>", x - 4.0, i * 60)).collect::<String>();
    let tape = thing("audio 2", vec![
        ("shell", slab(28.0, 92.0, 456.0, 328.0, 44.0, &["#4A5262", "#1B2028"]), lit(0.6, 0.45)),
        ("label", slab(68.0, 128.0, 376.0, 202.0, 24.0, &["#FFB36B", "#EE4F7B"]) + &rect(68.0, 162.0, 376.0, 14.0, 0.0, "#FFFFFF99"), lit(0.3, 0.2)),
        ("window", rect(118.0, 186.0, 276.0, 104.0, 52.0, "#20252E") + &reel(174.0) + &reel(338.0), flat()),
        ("foot", grad(false, 344.0, 420.0, &["#69748A", "#3A4252"]) + "<path d=\"M144 420 L166 348 H346 L368 420 Z\" fill=\"url(#g)\"/>" + &dot(204.0, 390.0, 11.0, "#14181F") + &dot(308.0, 390.0, 11.0, "#14181F"), lit(0.3, 0.2)),
    ]);
    let ticks: String = (0..11).map(|i| format!("<rect x=\"249\" y=\"30\" width=\"14\" height=\"40\" rx=\"7\" transform=\"rotate({} 256 270)\" fill=\"{}\"/>", -135 + i * 27, if i < 8 { "#FF9A3C" } else { "#8A95A6" })).collect();
    let knob = thing("fxp 1", vec![
        ("ticks", ticks, lit(0.3, 0.2)),
        ("skirt", grad(false, 100.0, 450.0, &["#69748A", "#262C37"]) + &dot(256.0, 270.0, 172.0, "url(#g)"), lit(0.5, 0.5)),
        ("cap", grad(false, 140.0, 400.0, &["#565F70", "#2E3542"]) + &dot(256.0, 264.0, 130.0, "url(#g)"), lit(0.6, 0.3)),
        ("hand", "<rect x=\"244\" y=\"142\" width=\"24\" height=\"84\" rx=\"12\" transform=\"rotate(54 256 264)\" fill=\"#FFFFFF\"/>".into(), lit(0.2, 0.2)),
    ]);
    let small = |x: f32, turn: f32, c: &str| dot(x, 356.0, 46.0, "#59647A") + &format!("<rect x=\"{}\" y=\"314\" width=\"12\" height=\"34\" rx=\"6\" transform=\"rotate({turn} {x} 356)\" fill=\"{c}\"/>", x - 6.0);
    let synth = thing("fxp 2", vec![
        ("panel", slab(36.0, 52.0, 440.0, 408.0, 72.0, &["#7C5CFF", "#3A1FA8"]), lit(0.6, 0.45)),
        ("screen", slab(80.0, 96.0, 352.0, 160.0, 30.0, &["#1B1240", "#0B0720"]), flat()),
        ("wave", line("M106 176 L146 122 V230 L206 122 V230 C236 120 266 120 286 176 S336 232 366 176 L406 176", 15.0, "#7CF5D6"), lit(0.2, 0.1)),
        ("knobs", small(128.0, -60.0, "#7CF5D6") + &small(256.0, 20.0, "#FFD23F") + &small(384.0, 70.0, "#FF7C9C"), lit(0.6, 0.4)),
    ]);
    vec![
        alone("mmpz 1", "lmms", &["#4FD68A", "#1E9A55"], &rect(60.0, 60.0, 392.0, 392.0, 20.0, "#FFFFFF")),
        plated("mmpz 2", "lmms", 0.62),
        piano, plug, record, tape, knob, synth,
        bare("aup3 1", "org.audacityteam.Audacity", 1.08),
        plated("aup3 2", "org.audacityteam.Audacity", 0.6),
    ]
}

fn printing() -> Vec<IconDoc> {
    let layers: String = (0..5).map(|i| rect(196.0 + i as f32 * 7.0, 338.0 - i as f32 * 26.0, 120.0 - i as f32 * 14.0, 24.0, 11.0, if i % 2 == 0 { "#FF9A3C" } else { "#FFB566" })).collect();
    let printer = thing("stl 1", vec![
        ("frame", grad(false, 36.0, 476.0, &["#5A6678", "#232A35"]) + "<path fill-rule=\"evenodd\" d=\"M92 36 H420 Q464 36 464 80 V432 Q464 476 420 476 H92 Q48 476 48 432 V80 Q48 36 92 36 Z M116 92 Q100 92 100 108 V384 Q100 400 116 400 H396 Q412 400 412 384 V108 Q412 92 396 92 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("rail", rect(92.0, 136.0, 328.0, 20.0, 10.0, "#A9B4C3"), lit(0.3, 0.3)),
        ("part", layers, lit(0.4, 0.3)),
        ("bed", slab(118.0, 362.0, 276.0, 24.0, 12.0, &["#DCE3EC", "#98A4B4"]), lit(0.4, 0.3)),
        ("head", grad(false, 110.0, 228.0, &["#5AB4FF", "#1F6FD0"]) + "<path d=\"M212 112 H300 Q312 112 312 124 V178 L270 204 V226 H242 V204 L200 178 V124 Q200 112 212 112 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("lamp", dot(256.0, 438.0, 12.0, "#5FE37A"), flat()),
    ]);
    let turns: String = (0..7).map(|i| rect(150.0 + i as f32 * 31.0, 112.0, 27.0, 288.0, 13.0, if i % 2 == 0 { "url(#g)" } else { "#F2731D" })).collect();
    let flange = |x: f32| slab(x, 44.0, 64.0, 424.0, 32.0, &["#4A5262", "#1B2028"]);
    let spool = thing("stl 2", vec![
        ("thread", line("M352 392 C420 420 392 484 470 470", 18.0, "#FF9A3C"), lit(0.2, 0.2)),
        ("turns", grad(false, 112.0, 400.0, &["#FFC46B", "#FF8A2B", "#D9620F"]) + &turns, lit(0.4, 0.3)),
        ("left", flange(94.0), lit(0.6, 0.45)),
        ("right", flange(354.0), lit(0.6, 0.45)),
    ]);
    let ball = "<defs><radialGradient id=\"b\" cx=\"0.38\" cy=\"0.3\" r=\"0.8\"><stop offset=\"0\" stop-color=\"#5E9BE6\"/><stop offset=\"0.6\" stop-color=\"#1F4F95\"/><stop offset=\"1\" stop-color=\"#0B2347\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"212\" fill=\"url(#b)\"/>";
    let hole = |x: f32, y: f32, rx: f32, ry: f32, turn: f32| format!("<ellipse cx=\"{x}\" cy=\"{y}\" rx=\"{rx}\" ry=\"{ry}\" transform=\"rotate({turn} {x} {y})\" fill=\"url(#g)\"/>");
    let scad = thing("scad 1", vec![
        ("ball", ball.into(), lit(0.5, 0.45)),
        ("holes", grad(false, 60.0, 440.0, &["#8A92A6", "#F6F7FF", "#A9B2C8"]) + &hole(256.0, 96.0, 104.0, 42.0, 0.0) + &hole(118.0, 336.0, 52.0, 88.0, 32.0) + &hole(394.0, 336.0, 52.0, 88.0, -32.0), lit(0.3, 0.2)),
    ]);
    let cut = thing("scad 2", vec![
        ("cube", cube(256.0, 160.0, 188.0, ["#FFE27A", "#F2B21C", "#C98A10"]), lit(0.5, 0.45)),
        ("cut", grad(false, 110.0, 220.0, &["#7A4E06", "#C98A10"]) + "<ellipse cx=\"256\" cy=\"160\" rx=\"98\" ry=\"50\" fill=\"url(#g)\"/>", flat()),
        ("ghost", "<path d=\"M158 44 V160 A98 50 0 0 0 354 160 V44\" fill=\"#5AB4FF\" fill-opacity=\"0.3\" stroke=\"#2F86E8\" stroke-width=\"9\" stroke-dasharray=\"24 16\"/><ellipse cx=\"256\" cy=\"58\" rx=\"98\" ry=\"42\" fill=\"#5AB4FF\" fill-opacity=\"0.35\" stroke=\"#2F86E8\" stroke-width=\"9\" stroke-dasharray=\"24 16\"/>".into(), flat()),
    ]);
    let points = [(256.0, 58.0), (440.0, 152.0), (256.0, 246.0), (72.0, 152.0), (72.0, 356.0), (256.0, 450.0), (440.0, 356.0)];
    let net = thing("obj 1", vec![
        ("faces", "<path d=\"M256 58 L440 152 V356 L256 450 L72 356 V152 Z\" fill=\"#5AB4FF\" fill-opacity=\"0.28\"/>".into(), lit(0.3, 0.3)),
        ("edges", line("M256 58 L440 152 V356 L256 450 L72 356 V152 Z M72 152 L256 246 L440 152 M256 246 V450 M256 58 V246 M72 356 L256 246 M440 356 L256 246", 14.0, "#2F86E8"), lit(0.3, 0.3)),
        ("points", points.iter().map(|(x, y)| dot(*x, *y, 27.0, "#FFFFFF") + &ring(*x, *y, 27.0, 10.0, "#FF8A2B")).collect(), lit(0.4, 0.35)),
    ]);
    let rim: Vec<(f32, f32)> = (0..6).map(|i| { let a = (i as f32 * 60.0 - 90.0).to_radians(); (256.0 + a.cos() * 214.0, 256.0 + a.sin() * 214.0) }).collect();
    let mid: Vec<(f32, f32)> = (0..3).map(|i| { let a = (i as f32 * 120.0 - 90.0).to_radians(); (256.0 + a.cos() * 124.0, 256.0 + a.sin() * 124.0) }).collect();
    let tri = |a: (f32, f32), b: (f32, f32), c: (f32, f32), colour: &str| format!("<path d=\"M{} {} L{} {} L{} {} Z\" fill=\"{colour}\" stroke=\"{colour}\" stroke-width=\"5\" stroke-linejoin=\"round\"/>", a.0, a.1, b.0, b.1, c.0, c.1);
    let shades = ["#C9B8FF", "#A48BFF", "#8E72FA", "#6D4FE0", "#5A3DC8", "#4A2FB0", "#5F43D0", "#7F63F0", "#9C82FF"];
    let mut facets = tri(mid[0], mid[1], mid[2], "#B09BFF");
    for i in 0..3 {
        let r = |k: usize| rim[(i * 2 + k) % 6];
        facets += &(tri(mid[i], r(0), r(1), shades[i * 3]) + &tri(mid[i], r(1), mid[(i + 1) % 3], shades[i * 3 + 1]) + &tri(mid[(i + 1) % 3], r(1), r(2), shades[i * 3 + 2]));
    }
    let poly = thing("obj 2", vec![("facets", facets, lit(0.6, 0.45))]);
    vec![printer, spool, scad, cut, net, poly]
}

fn code() -> Vec<IconDoc> {
    let holes: String = (0..9).map(|i| (150 + i * 32, 92)).chain((0..9).map(|i| (150 + i * 32, 420))).map(|(x, y)| dot(x as f32, y as f32, 9.0, "#0A3F44")).collect();
    let board = thing("ino 2", vec![
        ("board", slab(60.0, 56.0, 416.0, 400.0, 40.0, &["#2CC4CC", "#077C86"]), lit(0.6, 0.45)),
        ("tracks", line("M150 104 V170 H230 M438 104 V200 H380 M182 408 V350 H238 M406 408 V330 H380", 8.0, "#8FF0F2"), Props08::get()),
        ("rows", rect(130.0, 74.0, 316.0, 36.0, 10.0, "#1B2028") + &rect(130.0, 402.0, 316.0, 36.0, 10.0, "#1B2028") + &holes.replace("#0A3F44", "#E9C46A"), lit(0.2, 0.2)),
        ("usb", slab(28.0, 136.0, 124.0, 92.0, 14.0, &["#F4F6F9", "#97A2B1"]), lit(0.5, 0.4)),
        ("power", slab(36.0, 300.0, 100.0, 76.0, 16.0, &["#3A4150", "#14181F"]), lit(0.4, 0.4)),
        ("chip", slab(222.0, 190.0, 168.0, 132.0, 16.0, &["#3A4150", "#12161C"]) + &dot(248.0, 216.0, 9.0, "#8A95A6") + &line("M268 256 C284 232 304 232 306 256 C308 280 328 280 344 256 C328 232 308 232 306 256 C304 280 284 280 268 256", 9.0, "#FFFFFF"), lit(0.4, 0.4)),
    ]);
    let braces = "M196 72 Q128 72 128 140 V198 Q128 256 74 256 Q128 256 128 314 V372 Q128 440 196 440 M316 72 Q384 72 384 140 V198 Q384 256 438 256 Q384 256 384 314 V372 Q384 440 316 440";
    let json = thing("json 1", vec![
        ("braces", grad(false, 50.0, 460.0, &["#FFD76B", "#F09A1A"]) + &line(braces, 58.0, "url(#g)"), lit(0.6, 0.45)),
        ("dots", dot(196.0, 256.0, 25.0, "#5AB4FF") + &dot(256.0, 256.0, 25.0, "#FF6B81") + &dot(316.0, 256.0, 25.0, "#45CF8A"), lit(0.4, 0.3)),
    ]);
    let small = "<g transform=\"translate(256 256) scale(0.62) translate(-256 -256)\">".to_string() + &line(braces, 52.0, "INK") + &dot(256.0, 188.0, 30.0, "INK") + "<path d=\"M256 300 V330\" stroke=\"INK\" stroke-width=\"54\" stroke-linecap=\"round\"/></g>";
    let json_tile = tile("json 2", &["#4B2E8F", "#22104F"], "#C9B0FF", &small);
    let nodes = [(96.0, 150.0), (96.0, 362.0), (256.0, 84.0), (256.0, 256.0), (256.0, 428.0), (416.0, 256.0)];
    let mut links = String::new();
    for a in &nodes[..2] {
        for b in &nodes[2..5] {
            links += &format!("M{} {} L{} {} ", a.0, a.1, b.0, b.1);
        }
    }
    for b in &nodes[2..5] {
        links += &format!("M{} {} L416 256 ", b.0, b.1);
    }
    let brain = thing("pt 2", vec![
        ("links", line(&links, 11.0, "#A6B1C0"), lit(0.2, 0.2)),
        ("nodes", nodes.iter().zip(["#5AB4FF", "#5AB4FF", "#FF9A3C", "#FF6B4A", "#EE4C2C", "#45CF8A"]).map(|((x, y), c)| dot(*x, *y, 50.0, c)).collect(), lit(0.6, 0.45)),
    ]);
    let (a, b) = (["#8FD3EC", "#4DABCF", "#3585A8"], ["#7C9BE8", "#4D77CF", "#34569E"]);
    let mut blocks = String::new();
    for z in (0..3).rev() {
        for (i, j) in [(0, 0), (1, 0), (0, 1), (2, 0), (1, 1), (0, 2), (2, 1), (1, 2), (2, 2)] {
            let (x, y) = (256.0 + (i as f32 - j as f32) * 66.0, 104.0 + (i + j) as f32 * 33.0 + z as f32 * 71.0);
            blocks += &cube(x, y, 61.0, if (i + j + z) % 2 == 0 { a } else { b });
        }
    }
    let array = thing("npy 2", vec![("blocks", blocks, lit(0.4, 0.45))]);

    // a block of earth: pixels on three faces
    let pick = |i: i32, j: i32, k: i32, c: [&'static str; 4]| c[((i * 7 + j * 13 + k * 5 + i * j * 3) % 4).unsigned_abs() as usize];
    let px = |i: i32, j: i32, c: &str| format!("<rect x=\"{}\" y=\"{}\" width=\"12.9\" height=\"12.9\" fill=\"{c}\"/>", i as f32 * 12.5, j as f32 * 12.5);
    let (green, earth) = (["#7CC74A", "#6BB53B", "#8AD658", "#5FA634"], ["#8B5E3C", "#7A5033", "#9C6B45", "#6B452B"]);
    let side = |k: i32| (0..64).map(|n| { let (i, j) = (n % 8, n / 8); let grass = j < 2 + (i * 5 + k * 3) % 2; px(i, j, if grass { pick(i, j, k, green) } else { pick(i, j, k, earth) }) }).collect::<String>();
    let top: String = (0..64).map(|n| px(n % 8, n / 8, pick(n % 8, n / 8, 1, green))).collect();
    let block = thing("mca 1", vec![
        ("left", format!("<g transform=\"matrix(1.92 0.96 0 2.06 64 158)\">{}</g>", side(0)), lit(0.3, 0.45)),
        ("right", format!("<g transform=\"matrix(1.92 -0.96 0 2.06 256 254)\">{}</g>", side(1)), lit(0.3, 0.45)),
        ("shade", "<path d=\"M256 254 L448 158 V364 L256 460 Z\" fill=\"#000000\" fill-opacity=\"0.25\"/>".into(), flat()),
        ("top", format!("<g transform=\"matrix(1.92 0.96 -1.92 0.96 256 62)\">{top}</g>"), lit(0.4, 0.0)),
    ]);
    let land = |i: i32, j: i32| { let d = ((i as f32 - 5.2).powi(2) + (j as f32 - 4.6).powi(2)).sqrt() + ((i * 3 + j * 5) % 3) as f32 * 0.35; if d < 1.6 { "#DDE3EA" } else if d < 3.0 { "#4F9A3A" } else if d < 4.2 { "#7CC74A" } else if d < 4.9 { "#F0DC9A" } else { ["#3F8EE8", "#4A98F0"][((i + j) % 2) as usize] } };
    let tiles: String = (0..144).map(|n| { let (i, j) = (n % 12, n / 12); format!("<rect x=\"{}\" y=\"{}\" width=\"32.6\" height=\"32.6\" fill=\"{}\"/>", 64 + i * 32, 64 + j * 32, land(i, j)) }).collect();
    let map = thing("mca 2", vec![
        ("frame", slab(32.0, 32.0, 448.0, 448.0, 40.0, &["#F3DDB8", "#C9A163"]), lit(0.5, 0.45)),
        ("land", tiles, lit(0.0, 0.0)),
        ("here", fill("M256 246 L222 176 A44 44 0 1 1 290 176 Z", "#FF4B4B") + &dot(256.0, 152.0, 17.0, "#FFFFFF"), lit(0.5, 0.4)),
    ]);
    let cup = thing("jar 1", vec![
        ("steam", line("M196 176 C156 136 236 112 196 48 M276 176 C236 136 316 112 276 48", 26.0, "#F29130"), lit(0.3, 0.25)),
        ("handle", ring(368.0, 304.0, 62.0, 34.0, "#3F78B8"), lit(0.5, 0.4)),
        ("cup", grad(false, 214.0, 420.0, &["#7DB6EA", "#2B62A0"]) + "<path d=\"M84 214 H388 V318 Q388 420 286 420 H186 Q84 420 84 318 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("saucer", slab(52.0, 430.0, 368.0, 42.0, 21.0, &["#7DB6EA", "#2B62A0"]), lit(0.5, 0.4)),
    ]);
    let bean = |x: f32, y: f32, t: f32| format!("<g transform=\"translate({x} {y}) rotate({t})\"><ellipse rx=\"40\" ry=\"28\" fill=\"#7A4A28\"/><path d=\"M-34 0 Q-10 -14 4 0 T34 0\" fill=\"none\" stroke=\"#3E2110\" stroke-width=\"8\"/></g>");
    let beans: String = [(150.0, 410.0, 10.0), (232.0, 420.0, -20.0), (312.0, 412.0, 30.0), (366.0, 400.0, 70.0), (148.0, 352.0, -50.0), (210.0, 362.0, 40.0), (284.0, 354.0, 0.0), (350.0, 340.0, -30.0), (170.0, 296.0, 20.0), (244.0, 304.0, -60.0), (318.0, 292.0, 15.0), (212.0, 250.0, -10.0), (280.0, 244.0, 50.0)].iter().map(|(x, y, t)| bean(*x, *y, *t)).collect();
    let jar = thing("jar 2", vec![
        ("back", rect(96.0, 124.0, 320.0, 344.0, 72.0, "#CFE6F5"), lit(0.3, 0.45)),
        ("beans", beans, lit(0.2, 0.35)),
        ("glass", "<rect x=\"96\" y=\"124\" width=\"320\" height=\"344\" rx=\"72\" fill=\"#DFF1FC\" fill-opacity=\"0.22\" stroke=\"#FFFFFF\" stroke-opacity=\"0.8\" stroke-width=\"12\"/><rect x=\"124\" y=\"176\" width=\"26\" height=\"196\" rx=\"13\" fill=\"#FFFFFF\" fill-opacity=\"0.6\"/>".into(), lit(0.5, 0.0)),
        ("lid", slab(108.0, 44.0, 296.0, 92.0, 28.0, &["#FF9A5C", "#D9541E"]), lit(0.6, 0.45)),
    ]);
    vec![alone("ino 1", "arduino", &["#2CC4CC", "#078891"], ""), board, json, json_tile, alone("pt 1", "pytorch", &["#FF8A5C", "#EE4C2C"], ""), brain, alone("npy 1", "numpy", &["#7CC7E8", "#4D77CF"], ""), array, block, map, cup, jar]
}

/// (the tracks of a board are faint)
struct Props08;
impl Props08 {
    fn get() -> memrium_de::icondoc::Props {
        memrium_de::icondoc::Props { opacity: 0.7, ..flat() }
    }
}

fn languages() -> Vec<IconDoc> {
    let white = rect(60.0, 60.0, 392.0, 392.0, 10.0, "#FFFFFF");
    let shield = "<path d=\"M96 80 H416 L386 400 L256 440 L126 400 Z\" fill=\"#FFFFFF\"/>";
    vec![
        alone("js", "javascript", &["#FFE94D", "#F2CC0C"], &rect(60.0, 60.0, 392.0, 392.0, 10.0, "#22252B")),
        alone("ts", "typescript", &["#4C9BEA", "#2A66AE"], &white),
        alone("html", "html5", &["#FF7A45", "#DB3F17"], shield),
        alone("css", "css3", &["#45A4F0", "#1560A8"], shield),
        alone("java", "openjdk", &["#F7A23B", "#D9641E"], ""),
        alone("c", "c", &["#8FA8E8", "#3F56A8"], ""),
        alone("cpp", "cplusplus", &["#4C9BE0", "#0A4C8A"], &(dot(256.0, 256.0, 150.0, "#FFFFFF") + &rect(330.0, 220.0, 112.0, 72.0, 8.0, "#FFFFFF"))),
        alone("rs", "rust", &["#F0884E", "#B5431C"], ""),
        alone("lua", "lua", &["#6A78F0", "#2A329E"], &dot(254.0, 256.0, 160.0, "#FFFFFF")),
        alone("sql", "sqlite", &["#5AB4E8", "#0F5A8A"], ""),
    ]
}

/// An office letter in front of its page.
fn office(name: &str, letter: &str, light: &str, deep: &str, body: String) -> IconDoc {
    thing(name, vec![
        ("page", slab(128.0, 32.0, 340.0, 448.0, 44.0, &["#FFFFFF", "#DCE3EC"]), lit(0.5, 0.45)),
        ("body", body, flat()),
        ("tile", slab(28.0, 146.0, 252.0, 252.0, 56.0, &[light, deep]), lit(0.6, 0.5)),
        ("letter", format!("<g transform=\"translate(-10 122) scale(0.64)\">{letter}</g>").replace("INK", "#FFFFFF"), lit(0.2, 0.2)),
    ])
}

fn rest() -> Vec<IconDoc> {
    let teeth: String = (0..13).map(|i| rect(if i % 2 == 0 { 232.0 } else { 256.0 }, 122.0 + i as f32 * 26.0, 24.0, 15.0, 5.0, "#8A5A12")).collect();
    let folder = thing("zip 5", vec![
        ("back", grad(false, 70.0, 460.0, &["#F0B53A", "#CF8D16"]) + "<path d=\"M72 74 H196 Q212 74 222 86 L244 110 H440 Q476 110 476 146 V424 Q476 460 440 460 H72 Q36 460 36 424 V110 Q36 74 72 74 Z\" fill=\"url(#g)\"/>", lit(0.4, 0.45)),
        ("front", slab(28.0, 146.0, 456.0, 318.0, 44.0, &["#FFE08A", "#F7B52B"]), lit(0.6, 0.2)),
        ("band", rect(226.0, 110.0, 60.0, 354.0, 0.0, "#FFF1C9") + &teeth, flat()),
        ("pull", grad(false, 250.0, 420.0, &["#FFFFFF", "#9AA5B4"]) + "<path fill-rule=\"evenodd\" d=\"M226 262 H286 Q298 262 298 274 V390 Q298 422 256 422 Q214 422 214 390 V274 Q214 262 226 262 Z M240 340 V378 Q240 394 256 394 Q272 394 272 378 V340 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
    ]);
    let suitcase = thing("zip 6", vec![
        ("sleeve", fill("M330 366 L486 402 L470 460 L326 446 Z", "#5AB4FF"), lit(0.3, 0.35)),
        ("handle", line("M184 124 V88 Q184 54 218 54 H294 Q328 54 328 88 V124", 32.0, "#6B3A17"), lit(0.4, 0.4)),
        ("case", slab(28.0, 116.0, 456.0, 336.0, 72.0, &["#D98A4E", "#93501F"]), lit(0.6, 0.45)),
        ("seam", rect(28.0, 270.0, 456.0, 16.0, 0.0, "#6B3A17"), flat()),
        ("belts", rect(108.0, 116.0, 48.0, 336.0, 0.0, "#6B3A17") + &rect(356.0, 116.0, 48.0, 336.0, 0.0, "#6B3A17"), lit(0.2, 0.2)),
        ("buckles", slab(94.0, 246.0, 76.0, 64.0, 16.0, &["#FFF1C2", "#D9A12E"]) + &rect(342.0, 246.0, 76.0, 64.0, 16.0, "url(#g)"), lit(0.6, 0.4)),
    ]);
    let (w, x, p) = (
        line("M104 150 L176 366 L256 178 L336 366 L408 150", 44.0, "INK"),
        line("M150 146 L362 366 M362 146 L150 366", 46.0, "INK"),
        line("M182 372 V146 H262 A68 68 0 0 1 262 282 H182", 44.0, "INK"),
    );
    let text = |c: &str| [88.0, 132.0].iter().map(|y| bar(180.0, *y, 236.0, 20.0, c)).collect::<String>() + &[176.0, 220.0, 264.0, 308.0, 352.0].iter().map(|y| bar(308.0, *y, 116.0, 20.0, c)).collect::<String>() + &bar(180.0, 422.0, 200.0, 20.0, c);
    let grid = |c: &str| line("M144 122 H452 M300 214 H452 M300 306 H452 M144 418 H452 M374 48 V464", 12.0, c);
    let chart = dot(372.0, 162.0, 72.0, "#F5A06B") + "<path d=\"M372 162 V90 A72 72 0 0 1 444 162 Z\" fill=\"#D2492A\"/>" + &bar(312.0, 280.0, 120.0, 20.0, "#E9B49C") + &bar(312.0, 324.0, 90.0, 20.0, "#E9B49C");
    let reader = "<g transform=\"translate(96 96) scale(13.33)\"><path d=\"".to_string() + &outline("adobeacrobatreader") + "\" fill=\"INK\"/></g>";
    let pdf = thing("pdf 1", vec![("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, &["#FF5A4A", "#B3140B"]), lit(0.6, 0.45)), ("mark", reader.replace("INK", "#FFFFFF"), lit(0.3, 0.3))]);
    let letters = "M124 360 V292 H146 A21 21 0 0 1 146 334 H124 M224 360 V292 H240 A34 34 0 0 1 240 360 Z M332 360 V292 H372 M332 326 H364";
    let mut ribbon = page("#FFFFFF", "#DCE3EC", "#C2CCD8");
    ribbon.extend([
        ("lines", [(130.0, 150.0), (130.0, 194.0), (130.0, 426.0)].iter().map(|(x, y)| bar(*x, *y, if *y < 160.0 { 160.0 } else { 236.0 }, 20.0, "#B4BFCC")).collect(), flat()),
        ("band", slab(48.0, 250.0, 416.0, 152.0, 34.0, &["#FF5A4A", "#C21C10"]), lit(0.6, 0.45)),
        ("letters", format!("<g transform=\"translate(-3 0)\">{}</g>", line(letters, 24.0, "#FFFFFF")), lit(0.1, 0.1)),
    ]);
    let aa = thing("ttf 1", vec![
        ("big", grad(false, 90.0, 430.0, &["#7CC0FF", "#2A6FD6"]) + &line("M52 408 L166 104 L280 408 M96 304 H236", 58.0, "url(#g)"), lit(0.6, 0.45)),
        ("small", grad(false, 210.0, 430.0, &["#FF9A5C", "#E8386B"]) + &line("M446 240 V408 M446 324 A66 82 0 1 0 446 325", 50.0, "url(#g)"), lit(0.6, 0.45)),
    ]);
    let sort = thing("ttf 2", vec![
        ("block", cube(256.0, 150.0, 190.0, ["#F4F6F9", "#A9B4C3", "#76818F"]), lit(0.5, 0.45)),
        ("letter", format!("<g transform=\"matrix(0.38 0.19 -0.38 0.19 256 53)\">{}</g>", line("M110 400 L256 100 L402 400 M160 300 H352", 74.0, "#2B3440")), lit(0.4, 0.35)),
        ("nick", "<path d=\"M66 300 L256 395 V425 L66 330 Z\" fill=\"#76818F\"/><path d=\"M446 300 L256 395 V425 L446 330 Z\" fill=\"#535D6A\"/>".into(), flat()),
    ]);
    let cd = |x: f32, y: f32, r: f32| -> Vec<Part> {
        let shine = |a: f32, c: &str| { let (p, q) = ((a - 15.0).to_radians(), (a + 15.0).to_radians()); format!("<path d=\"M{x} {y} L{} {} A{r} {r} 0 0 1 {} {} Z\" fill=\"{c}\" fill-opacity=\"0.5\"/>", x + p.cos() * r, y + p.sin() * r, x + q.cos() * r, y + q.sin() * r) };
        vec![
            ("disc", grad(false, y - r, y + r, &["#F6F8FB", "#AEB8C6"]) + &dot(x, y, r, "url(#g)"), lit(0.6, 0.45)),
            ("shine", [(230.0, "#7CE0FF"), (255.0, "#B79BFF"), (280.0, "#FF9AC8"), (50.0, "#FFE07A"), (75.0, "#8BF0B0"), (100.0, "#7CC8FF")].iter().map(|(a, c)| shine(*a, c)).collect(), flat()),
            ("hub", dot(x, y, r * 0.34, "#DCE2EA") + &ring(x, y, r * 0.34, 5.0, "#94A0B0") + &dot(x, y, r * 0.13, "#5A6678"), lit(0.3, 0.2)),
        ]
    };
    let mut boxed: Vec<Part> = vec![("case", slab(40.0, 44.0, 432.0, 424.0, 32.0, &["#4A5262", "#1B2028"]), lit(0.5, 0.45)), ("spine", rect(40.0, 44.0, 54.0, 424.0, 24.0, "#0E1116"), flat())];
    boxed.extend(cd(284.0, 256.0, 166.0));
    let drum = |y: f32, c: [&str; 2], lid: &str| grad(true, 60.0, 452.0, &[c[0], c[1]]) + &format!("<path d=\"M64 {y} V{} A192 58 0 0 0 448 {} V{y} Z\" fill=\"url(#g)\"/><ellipse cx=\"256\" cy=\"{y}\" rx=\"192\" ry=\"58\" fill=\"{lid}\"/>", y + 84.0, y + 84.0);
    let base = thing("db 1", vec![
        ("low", drum(338.0, ["#FFC24D", "#D9860F"], "#FFDC8A"), lit(0.5, 0.45)),
        ("middle", drum(222.0, ["#5AB4FF", "#1F6FD0"], "#A6D6FF"), lit(0.5, 0.4)),
        ("top", drum(106.0, ["#45CF8A", "#168A56"], "#A5F0C8"), lit(0.5, 0.4)),
    ]);
    let drawer = |y: f32| slab(104.0, y, 304.0, 120.0, 20.0, &["#A6D6FF", "#5C9EDD"]) + &rect(206.0, y + 24.0, 100.0, 26.0, 8.0, "#FFFFFF") + &rect(196.0, y + 70.0, 120.0, 20.0, 10.0, "#1F4E85");
    let cabinet = thing("db 2", vec![("body", slab(72.0, 28.0, 368.0, 456.0, 44.0, &["#3F86D0", "#1C4C86"]), lit(0.6, 0.45)), ("one", drawer(58.0), lit(0.4, 0.3)), ("two", drawer(196.0), lit(0.4, 0.3)), ("three", drawer(334.0), lit(0.4, 0.3))]);
    let magnet = thing("torrent 1", vec![
        ("arc", grad(false, 40.0, 420.0, &["#FF6B6B", "#C41E3A"]) + "<path d=\"M52 372 V236 A204 204 0 0 1 460 236 V372 H336 V236 A80 80 0 0 0 176 236 V372 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("poles", slab(52.0, 372.0, 124.0, 92.0, 14.0, &["#FFFFFF", "#AEB8C6"]) + &rect(336.0, 372.0, 124.0, 92.0, 14.0, "url(#g)"), lit(0.5, 0.35)),
        ("pull", line("M256 474 V356 M216 434 L256 474 L296 434", 26.0, "#5AB4FF"), lit(0.3, 0.25)),
    ]);
    let glass = |x: f32, y: f32, c: [&str; 2], o: f32| (grad(false, y, y + 270.0, &c) + &rect(x, y, 270.0, 270.0, 78.0, "url(#g)"), memrium_de::icondoc::Props { opacity: o, ..lit(0.8, 0.45) });
    let (l1, l2, l3) = (glass(36.0, 36.0, ["#7FE3A0", "#1E9A55"], 1.0), glass(121.0, 121.0, ["#8FD0FF", "#2F86E8"], 0.86), glass(206.0, 206.0, ["#FFFFFF", "#DDE8F4"], 0.86));
    let panes = thing("sommerso 2", vec![("green", l1.0, l1.1), ("blue", l2.0, l2.1), ("white", l3.0, l3.1), ("marks", dot(296.0, 306.0, 30.0, "#2F86E8") + &fill("M382 278 L410 330 H354 Z", "#45CF8A") + &rect(264.0, 372.0, 62.0, 62.0, 14.0, "#FF8A2B") + &rect(352.0, 372.0, 62.0, 62.0, 31.0, "#A06BFF"), lit(0.3, 0.25))]);
    let eye = ["_bbggrr_", "_bbwwrr_", "bbwmmwrr", "bbwmmwrr", "bbwwwwrr", "bbbggrrr", "mbbggrrm", "_mmmmmm_"];
    let pixels: String = eye.iter().enumerate().flat_map(|(j, row)| row.chars().enumerate().map(move |(i, c)| (i, j, c))).filter(|(.., c)| *c != '_').map(|(i, j, c)| { let c = match c { 'b' => "#3E7BC8", 'g' => "#3DB36B", 'r' => "#B02A4E", 'w' => "#E2E4C4", _ => "#460818" }; format!("<rect x=\"{}\" y=\"{}\" width=\"56.6\" height=\"56.6\" fill=\"{c}\"/>", 32 + i * 56, 32 + j * 56) }).collect();
    vec![
        folder, suitcase,
        tile("docx 1", &["#2F7BE6", "#123F8F"], "#FFFFFF", &w), office("docx 2", &w, "#4C95F2", "#1A4FA8", text("#A9C6EE")),
        tile("xlsx 1", &["#2FAE66", "#0D5A30"], "#FFFFFF", &x), office("xlsx 2", &x, "#3FC078", "#126B3A", grid("#9AD6B4")),
        tile("pptx 1", &["#F0713F", "#A32D10"], "#FFFFFF", &p), office("pptx 2", &p, "#F58A5C", "#C03E1A", chart),
        pdf, thing("pdf 2", ribbon), aa, sort,
        thing("iso 1", cd(256.0, 256.0, 220.0)), thing("iso 2", boxed), base, cabinet, magnet, alone("torrent 2", "bittorrent", &["#9A7BFF", "#5A2FD0"], ""),
        plated("sommerso 1", "memrium-icons", 0.62), panes,
        thing("pxo 1", vec![("pixels", pixels, lit(0.2, 0.45))]), plated("pxo 2", "pixelorama", 0.8),
        plated("xcf 3", "org.gimp.GIMP", 0.62),
    ]
}

/// The pictures the user picked, under the names Files asks for.
pub fn chosen() -> Vec<IconDoc> {
    let all: Vec<IconDoc> = [music(), printing(), code(), languages(), rest(), again(), third()].concat();
    [
        ("mmpz 2", "application-x-lmms-project"),
        ("mid 1", "audio-midi"),
        ("fxp 2", "application-x-synth-preset"),
        ("aup3 2", "application-x-audacity-project"),
        ("stl 1", "model-stl"),
        ("obj 2", "model-obj"),
        ("ino 1", "text-x-arduino"),
        ("pt 1", "application-x-pytorch"),
        ("npy 1", "application-x-numpy"),
        ("mca 2", "application-x-minecraft-region"),
        ("jar 1", "application-x-java-archive"),
        ("js", "text-javascript"),
        ("ts", "text-x-typescript"),
        ("html", "text-html"),
        ("css", "text-css"),
        ("c", "text-x-csrc"),
        ("cpp", "text-x-c++src"),
        ("rs", "text-rust"),
        ("lua", "text-x-lua"),
        ("sql", "text-x-sql"),
        ("docx 2", "application-msword"),
        ("xlsx 2", "application-vnd.ms-excel"),
        ("pptx 2", "application-vnd.ms-powerpoint"),
        ("pdf 2", "application-pdf"),
        ("ttf 2", "font-x-generic"),
        ("db 2", "application-vnd.sqlite3"),
        ("torrent 1", "application-x-bittorrent"),
        ("sommerso 1", "application-x-sommerso"),
        ("pxo 2", "application-x-pixelorama"),
        ("audio 11", "audio-x-generic"),
        ("scad 9", "application-x-openscad"),
        ("xcf 3", "image-x-xcf"),
        ("json 3", "application-json"),
        ("java 4", "text-x-java"),
        ("odt 3", "application-vnd.oasis.opendocument.text"),
        ("ods 3", "application-vnd.oasis.opendocument.spreadsheet"),
    ]
    .map(|(idea, name)| IconDoc { name: name.into(), ..all.iter().find(|d| d.name == idea).unwrap_or_else(|| panic!("no idea {idea}")).clone() })
    .to_vec()
}

/// More ideas for the types none was picked for.
fn again() -> Vec<IconDoc> {
    // songs
    let note = "M190 372 V128 L420 80 V324";
    let notes = thing("audio 3", vec![
        ("stems", grad(false, 60.0, 460.0, &["#FF8AC0", "#E8386B"]) + &format!("<path d=\"{note}\" fill=\"none\" stroke=\"url(#g)\" stroke-width=\"44\" stroke-linejoin=\"round\"/><path d=\"M168 106 L442 48 V150 L168 208 Z\" fill=\"url(#g)\" stroke=\"url(#g)\" stroke-width=\"16\" stroke-linejoin=\"round\"/><ellipse cx=\"140\" cy=\"386\" rx=\"76\" ry=\"58\" transform=\"rotate(-18 140 386)\" fill=\"url(#g)\"/><ellipse cx=\"370\" cy=\"338\" rx=\"76\" ry=\"58\" transform=\"rotate(-18 370 338)\" fill=\"url(#g)\"/>"), lit(0.6, 0.45)),
    ]);
    let bars: String = [90.0, 190.0, 300.0, 220.0, 340.0, 150.0, 240.0, 110.0].iter().enumerate().map(|(i, h)| rect(44.0 + i as f32 * 55.0, 256.0 - h / 2.0, 38.0, *h, 19.0, "url(#g)")).collect();
    let wave = thing("audio 4", vec![("bars", grad(true, 40.0, 470.0, &["#5AB4FF", "#8A7BFF", "#FF6BA8", "#FF9A3C"]) + &bars, lit(0.6, 0.45))]);
    let speaker = thing("audio 5", vec![
        ("box", slab(84.0, 28.0, 344.0, 456.0, 56.0, &["#5A6678", "#1E242D"]), lit(0.6, 0.45)),
        ("rims", dot(256.0, 326.0, 122.0, "#12161C") + &dot(256.0, 122.0, 58.0, "#12161C"), lit(0.2, 0.0)),
        ("cones", grad(false, 60.0, 440.0, &["#FFB36B", "#EE4F7B"]) + &dot(256.0, 326.0, 98.0, "url(#g)") + &dot(256.0, 122.0, 40.0, "url(#g)"), lit(0.6, 0.35)),
        ("caps", dot(256.0, 326.0, 40.0, "#2A313C") + &dot(256.0, 122.0, 15.0, "#2A313C"), lit(0.5, 0.35)),
    ]);
    let mut sung = page("#FF7FB2", "#D9315E", "#FFC2DB");
    sung.push(("note", format!("<g transform=\"translate(256 298) scale(0.5) translate(-268 -240)\">{}</g>", line(note, 46.0, "#FFFFFF") + &line("M190 170 L420 122", 60.0, "#FFFFFF") + "<ellipse cx=\"140\" cy=\"386\" rx=\"76\" ry=\"58\" transform=\"rotate(-18 140 386)\" fill=\"#FFFFFF\"/><ellipse cx=\"370\" cy=\"338\" rx=\"76\" ry=\"58\" transform=\"rotate(-18 370 338)\" fill=\"#FFFFFF\"/>"), lit(0.5, 0.35)));

    // discs
    let shine = |x: f32, y: f32, r: f32| [(230.0, "#7CE0FF"), (255.0, "#B79BFF"), (280.0, "#FF9AC8"), (50.0, "#FFE07A"), (75.0, "#8BF0B0"), (100.0, "#7CC8FF")].iter().map(|(a, c): &(f32, &str)| { let (p, q) = ((a - 15.0).to_radians(), (a + 15.0).to_radians()); format!("<path d=\"M{x} {y} L{} {} A{r} {r} 0 0 1 {} {} Z\" fill=\"{c}\" fill-opacity=\"0.5\"/>", x + p.cos() * r, y + p.sin() * r, x + q.cos() * r, y + q.sin() * r) }).collect::<String>();
    let disc = |x: f32, y: f32, r: f32| grad(false, y - r, y + r, &["#F6F8FB", "#AEB8C6"]) + &dot(x, y, r, "url(#g)") + &shine(x, y, r) + &dot(x, y, r * 0.3, "#DCE2EA") + &dot(x, y, r * 0.12, "#5A6678");
    let sleeve = thing("iso 3", vec![
        ("disc", disc(256.0, 190.0, 162.0), lit(0.6, 0.45)),
        ("sleeve", grad(false, 200.0, 480.0, &["#6DB9F7", "#2467BE"]) + "<path d=\"M60 236 H168 A92 92 0 0 0 344 236 H452 Q472 236 472 256 V440 Q472 480 432 480 H80 Q40 480 40 440 V256 Q40 236 60 236 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("label", bar(96.0, 392.0, 180.0, 24.0, "#FFFFFFDD") + &bar(96.0, 432.0, 110.0, 18.0, "#FFFFFF99"), flat()),
    ]);
    let tray = thing("iso 4", vec![
        ("disc", grad(false, 120.0, 330.0, &["#FFFFFF", "#AEB8C6"]) + "<ellipse cx=\"256\" cy=\"216\" rx=\"196\" ry=\"118\" fill=\"url(#g)\"/><path d=\"M256 216 L120 132 A196 118 0 0 1 210 101 Z\" fill=\"#B79BFF\" fill-opacity=\"0.6\"/><path d=\"M256 216 L392 300 A196 118 0 0 0 440 256 Z\" fill=\"#7CE0FF\" fill-opacity=\"0.6\"/><ellipse cx=\"256\" cy=\"216\" rx=\"56\" ry=\"34\" fill=\"#DCE2EA\"/><ellipse cx=\"256\" cy=\"216\" rx=\"22\" ry=\"13\" fill=\"#5A6678\"/>", lit(0.6, 0.45)),
        ("drive", slab(32.0, 268.0, 448.0, 176.0, 44.0, &["#69748A", "#262C37"]), lit(0.6, 0.45)),
        ("slot", bar(80.0, 312.0, 352.0, 22.0, "#12161C") + &dot(410.0, 392.0, 13.0, "#5FE37A") + &bar(96.0, 382.0, 90.0, 20.0, "#3A4252"), flat()),
    ]);
    let mut burnt = page("#8A95FF", "#4A44C8", "#C9CEFF");
    burnt.push(("disc", disc(256.0, 312.0, 122.0), lit(0.6, 0.4)));
    let stick = thing("iso 6", vec![
        ("plug", slab(176.0, 28.0, 160.0, 150.0, 18.0, &["#F4F6F9", "#97A2B1"]) + &rect(206.0, 68.0, 34.0, 34.0, 6.0, "#4A5262") + &rect(272.0, 68.0, 34.0, 34.0, 6.0, "#4A5262"), lit(0.5, 0.4)),
        ("stick", slab(132.0, 154.0, 248.0, 330.0, 60.0, &["#5A6678", "#1E242D"]), lit(0.6, 0.45)),
        ("disc", disc(256.0, 322.0, 94.0), lit(0.6, 0.35)),
    ]);

    // OpenSCAD
    let round = |cx: f32, cy: f32, r: f32, a: &str, b: &str, c: &str| format!("<defs><radialGradient id=\"b\" cx=\"0.36\" cy=\"0.28\" r=\"0.85\"><stop offset=\"0\" stop-color=\"{a}\"/><stop offset=\"0.6\" stop-color=\"{b}\"/><stop offset=\"1\" stop-color=\"{c}\"/></radialGradient></defs><circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"url(#b)\"/>");
    let bitten = thing("scad 3", vec![
        ("cube", cube(228.0, 176.0, 184.0, ["#FFE27A", "#F2B21C", "#C98A10"]), lit(0.5, 0.45)),
        ("ball", round(362.0, 170.0, 116.0, "#A6D6FF", "#2F86E8", "#123F8F"), lit(0.6, 0.45)),
    ]);
    let bracket = thing("scad 4", vec![
        ("back", fill("M74 116 L176 64 V300 L74 352 Z", "#F2B21C") + &fill("M176 64 L214 84 V318 L176 300 Z", "#C98A10"), lit(0.5, 0.45)),
        ("foot", fill("M74 352 L176 300 L438 420 L336 472 Z", "#FFE27A") + &fill("M74 352 L336 472 V436 L112 332 Z", "#C98A10"), lit(0.5, 0.3)),
        ("holes", "<ellipse cx=\"124\" cy=\"186\" rx=\"24\" ry=\"42\" transform=\"rotate(14 124 186)\" fill=\"#7A4E06\"/><ellipse cx=\"312\" cy=\"406\" rx=\"44\" ry=\"22\" fill=\"#7A4E06\"/>".into(), flat()),
        ("size", line("M262 74 V270 M242 74 H282 M242 270 H282 M300 270 L464 346", 14.0, "#5AB4FF"), lit(0.3, 0.25)),
    ]);
    let mut modelled = page("#FFD95A", "#E09A12", "#FFF0B8");
    modelled.push(("ball", round(256.0, 306.0, 124.0, "#7FB6F5", "#1F4F95", "#0B2347"), lit(0.5, 0.45)));
    modelled.push(("holes", grad(false, 200.0, 420.0, &["#8A92A6", "#F6F7FF"]) + "<ellipse cx=\"256\" cy=\"212\" rx=\"60\" ry=\"24\" fill=\"url(#g)\"/><ellipse cx=\"176\" cy=\"352\" rx=\"30\" ry=\"50\" transform=\"rotate(32 176 352)\" fill=\"url(#g)\"/><ellipse cx=\"336\" cy=\"352\" rx=\"30\" ry=\"50\" transform=\"rotate(-32 336 352)\" fill=\"url(#g)\"/>", lit(0.3, 0.2)));
    let braces = "M196 72 Q128 72 128 140 V198 Q128 256 74 256 Q128 256 128 314 V372 Q128 440 196 440 M316 72 Q384 72 384 140 V198 Q384 256 438 256 Q384 256 384 314 V372 Q384 440 316 440";
    let written = thing("scad 6", vec![
        ("braces", grad(false, 50.0, 460.0, &["#8FA3BA", "#4A5A70"]) + &line(braces, 44.0, "url(#g)"), lit(0.6, 0.45)),
        ("cube", cube(256.0, 212.0, 92.0, ["#FFE27A", "#F2B21C", "#C98A10"]), lit(0.5, 0.4)),
    ]);

    // JSON
    let mut data = page("#FFCB5C", "#E8891A", "#FFE9B8");
    data.push(("braces", format!("<g transform=\"translate(256 304) scale(0.56) translate(-256 -256)\">{}</g>", line(braces, 56.0, "#FFFFFF") + &[196.0, 256.0, 316.0].iter().map(|x| dot(*x, 256.0, 26.0, "#FFFFFF")).collect::<String>()), lit(0.4, 0.3)));
    let pair = |y: f32, a: f32, b: f32, c: &str| slab(48.0, y, 416.0, 96.0, 36.0, &["#4A5668", "#2A323E"]) + &bar(80.0, y + 34.0, a, 28.0, "#8FD0FF") + &dot(104.0 + a, y + 36.0, 7.0, "#FFFFFF") + &dot(104.0 + a, y + 60.0, 7.0, "#FFFFFF") + &bar(130.0 + a, y + 34.0, b, 28.0, c);
    let pairs = thing("json 5", vec![
        ("one", pair(68.0, 92.0, 170.0, "#8BE39A"), lit(0.5, 0.4)),
        ("two", pair(208.0, 130.0, 80.0, "#FFB566"), lit(0.5, 0.4)),
        ("three", pair(348.0, 70.0, 210.0, "#FF9AC8"), lit(0.5, 0.4)),
    ]);
    let night = thing("json 6", vec![
        ("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, &["#3A4252", "#14181F"]), lit(0.6, 0.45)),
        ("braces", format!("<g transform=\"translate(256 256) scale(0.7) translate(-256 -256)\">{}</g>", grad(false, 60.0, 450.0, &["#FFD76B", "#F09A1A"]) + &line(braces, 54.0, "url(#g)") + &dot(196.0, 256.0, 26.0, "#5AB4FF") + &dot(256.0, 256.0, 26.0, "#FF6B81") + &dot(316.0, 256.0, 26.0, "#45CF8A")), lit(0.4, 0.3)),
    ]);

    // Java
    let bean = thing("java 2", vec![
        ("bean", grad(false, 60.0, 450.0, &["#B87444", "#5E321A"]) + "<ellipse cx=\"256\" cy=\"256\" rx=\"222\" ry=\"150\" transform=\"rotate(-38 256 256)\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("cleft", line("M96 392 C190 380 200 300 256 256 S330 140 416 120", 28.0, "#3A1C0C"), flat()),
    ]);
    let duke = thing("java 3", vec![
        ("body", format!("<g transform=\"translate(36 36) scale(18.33)\"><path d=\"{}\" fill=\"#FFFFFF\" fill-rule=\"nonzero\" stroke=\"#FFFFFF\" stroke-width=\"0.2\"/></g><path d=\"M236 210 H276 L330 300 Q352 390 348 450 Q300 424 256 446 Q206 470 164 454 Q166 380 190 300 Z\" fill=\"#FFFFFF\"/>", outline("openjdk")), lit(0.4, 0.4)),
        ("lines", mark("openjdk", 440.0, &["#2B3440", "#14181F"]), lit(0.4, 0.2)),
        ("nose", dot(256.0, 196.0, 52.0, "#F04438"), lit(0.6, 0.35)),
    ]);
    let cup = |k: &str| line("M196 176 C156 136 236 112 196 48 M276 176 C236 136 316 112 276 48", 28.0, if k.is_empty() { "#F29130" } else { k }) + &ring(368.0, 304.0, 62.0, 34.0, if k.is_empty() { "#3F78B8" } else { k }) + &format!("<path d=\"M84 214 H388 V318 Q388 420 286 420 H186 Q84 420 84 318 Z\" fill=\"{0}\"/><rect x=\"52\" y=\"438\" width=\"368\" height=\"40\" rx=\"20\" fill=\"{0}\"/>", if k.is_empty() { "#3F78B8" } else { k });
    let mut brewed = page("#F9A94B", "#D9581E", "#FFDDB0");
    brewed.push(("cup", format!("<g transform=\"translate(262 304) scale(0.52) translate(-256 -262)\">{}</g>", cup("#FFFFFF")), lit(0.5, 0.35)));
    let to_go = thing("java 5", vec![
        ("cup", grad(false, 130.0, 484.0, &["#FFFFFF", "#D3DAE4"]) + &fill("M124 132 H388 L356 474 H156 Z", "url(#g)"), lit(0.5, 0.45)),
        ("band", grad(false, 210.0, 380.0, &["#E8853A", "#B5521A"]) + "<path d=\"M126 212 H386 L371 376 H141 Z\" fill=\"url(#g)\"/>", lit(0.4, 0.25)),
        ("sign", format!("<g transform=\"translate(258 296) scale(0.27) translate(-256 -262)\">{}</g>", cup("#FFFFFF")), flat()),
        ("lid", slab(94.0, 84.0, 324.0, 58.0, 24.0, &["#5A6678", "#232A35"]) + &rect(130.0, 40.0, 252.0, 56.0, 22.0, "#4A5668"), lit(0.6, 0.45)),
    ]);

    // GIMP, by the outline its makers drew
    let whole = |w: f32, dy: f32, body: &str| { let s = w / 24.0; format!("<g transform=\"translate({} {}) scale({s})\">{body}</g>", 256.0 - w / 2.0, 256.0 - w / 2.0 + dy) };
    let face = |w: f32, dy: f32| -> Vec<Part> {
        vec![
            ("whites", whole(w, dy, "<circle cx=\"6.86\" cy=\"8.88\" r=\"2.05\" fill=\"#FFFFFF\"/><circle cx=\"13.05\" cy=\"8.65\" r=\"3.1\" fill=\"#FFFFFF\"/>"), flat()),
            ("fur", grad(false, 1.0, 23.0, &["#A08E74", "#5F513C"]) + &whole(w, dy, &format!("<path d=\"{}\" fill=\"url(#g)\"/>", outline("gimp"))), lit(0.6, 0.45)),
        ]
    };
    let mascot = thing("xcf 4", face(480.0, 0.0));
    let mut painted = page("#F7C873", "#D98A2B", "#FFE9C2");
    painted.extend(face(300.0, 46.0));
    let close = thing("xcf 6", vec![
        ("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, &["#A08E74", "#54472F"]), lit(0.6, 0.45)),
        ("eyes", dot(186.0, 190.0, 82.0, "#FFFFFF") + &dot(346.0, 190.0, 82.0, "#FFFFFF"), lit(0.4, 0.35)),
        ("pupils", dot(202.0, 200.0, 42.0, "#20242B") + &dot(330.0, 200.0, 42.0, "#20242B") + &dot(188.0, 184.0, 13.0, "#FFFFFF") + &dot(316.0, 184.0, 13.0, "#FFFFFF"), flat()),
        ("nose", "<ellipse cx=\"256\" cy=\"322\" rx=\"96\" ry=\"66\" fill=\"#20242B\"/><ellipse cx=\"228\" cy=\"298\" rx=\"30\" ry=\"14\" fill=\"#FFFFFF\" fill-opacity=\"0.4\"/>".into(), lit(0.6, 0.45)),
        ("mouth", line("M168 408 Q256 456 344 408", 18.0, "#2E2616"), flat()),
    ]);
    let brushes = thing("xcf 7", {
        let pot = |x: f32, turn: f32, c: &str| placed(x, 230.0, turn, &(rect(-15.0, -20.0, 30.0, 190.0, 12.0, "#C97B3A") + &rect(-20.0, -66.0, 40.0, 54.0, 6.0, "#C9D2DE") + &format!("<path d=\"M-22 -64 Q-40 -120 0 -176 Q40 -120 22 -64 Z\" fill=\"{c}\"/>")));
        vec![
            ("left", pot(178.0, -20.0, "#FF7C9C"), lit(0.5, 0.35)),
            ("right", pot(334.0, 20.0, "#5AB4FF"), lit(0.5, 0.35)),
            ("middle", pot(256.0, 0.0, "#FFC83D"), lit(0.5, 0.35)),
            ("cup", grad(false, 260.0, 480.0, &["#A08E74", "#5F513C"]) + &fill("M120 268 H392 L366 472 H146 Z", "url(#g)"), lit(0.6, 0.45)),
            ("eyes", dot(206.0, 352.0, 36.0, "#FFFFFF") + &dot(306.0, 352.0, 36.0, "#FFFFFF") + &dot(212.0, 356.0, 18.0, "#20242B") + &dot(300.0, 356.0, 18.0, "#20242B"), lit(0.2, 0.2)),
        ]
    });

    // texts and tables, beside the Office files picked
    let lines = line("M150 170 H362 M150 256 H362 M150 342 H290", 42.0, "INK");
    let rows = [88.0, 132.0].iter().map(|y| bar(180.0, *y, 236.0, 20.0, "#A9D3F2")).collect::<String>() + &[176.0, 220.0, 264.0, 308.0, 352.0].iter().map(|y| bar(308.0, *y, 116.0, 20.0, "#A9D3F2")).collect::<String>() + &bar(180.0, 422.0, 200.0, 20.0, "#A9D3F2");
    let quill = thing("odt 4", vec![
        ("pot", grad(false, 300.0, 480.0, &["#4C95F2", "#153F86"]) + "<path d=\"M150 300 H298 V332 Q372 352 372 414 V440 Q372 480 332 480 H116 Q76 480 76 440 V414 Q76 352 150 332 Z\" fill=\"url(#g)\"/>" + &rect(134.0, 274.0, 180.0, 42.0, 16.0, "#2B3440"), lit(0.6, 0.45)),
        ("quill", grad(false, 30.0, 330.0, &["#FFFFFF", "#B9D6F5"]) + "<path d=\"M240 316 C238 170 330 60 470 32 C478 150 420 262 290 270 Q262 280 254 316 Z\" fill=\"url(#g)\"/>", lit(0.5, 0.4)),
        ("shaft", line("M246 330 C262 220 330 130 430 72 M300 216 L370 214 M334 162 L410 158", 10.0, "#6FA3DB"), flat()),
    ]);
    let book = thing("odt 5", vec![
        ("pages", slab(92.0, 44.0, 360.0, 428.0, 40.0, &["#FFFFFF", "#CBD6E4"]), lit(0.4, 0.45)),
        ("cover", slab(60.0, 36.0, 360.0, 428.0, 44.0, &["#6DB9F7", "#1F5FB4"]), lit(0.6, 0.35)),
        ("spine", rect(60.0, 36.0, 62.0, 428.0, 30.0, "#174A90"), flat()),
        ("label", slab(166.0, 112.0, 206.0, 132.0, 20.0, &["#FFFFFF", "#E4ECF5"]) + &bar(192.0, 146.0, 154.0, 20.0, "#7FB2E8") + &bar(192.0, 188.0, 104.0, 20.0, "#B9D3EE"), lit(0.3, 0.3)),
        ("ribbon", "<path d=\"M312 36 H360 V350 L336 322 L312 350 Z\" fill=\"#FF5F6D\"/>".into(), lit(0.4, 0.3)),
    ]);
    let mut typed = page("#5FB0F5", "#1F5FB4", "#BFE0FF");
    typed.push(("lines", [(196.0, 232.0), (252.0, 180.0), (308.0, 232.0), (364.0, 208.0), (420.0, 130.0)].iter().map(|(y, w)| bar(140.0, *y, *w, 26.0, "#FFFFFF")).collect(), lit(0.4, 0.25)));
    let grid = line("M144 122 H452 M300 214 H452 M300 306 H452 M144 418 H452 M374 48 V464", 12.0, "#9AD6B4");
    let table = line("M110 110 H402 V402 H110 Z M110 208 H402 M110 305 H402 M208 110 V402", 34.0, "INK");
    let keys: String = (0..12).map(|i| rect(116.0 + (i % 3) as f32 * 72.0, 214.0 + (i / 3) as f32 * 62.0, 56.0, 46.0, 14.0, "#FFFFFF")).chain((0..4).map(|i| rect(340.0, 214.0 + i as f32 * 62.0, 56.0, 46.0, 14.0, if i == 3 { "#FFC02E" } else { "#8FE3AC" }))).collect();
    let counter = thing("ods 4", vec![
        ("case", slab(76.0, 28.0, 360.0, 456.0, 64.0, &["#45C46B", "#15703A"]), lit(0.6, 0.45)),
        ("screen", slab(116.0, 72.0, 280.0, 100.0, 24.0, &["#0E3D22", "#0A2C18"]) + &line("M250 104 H280 V122 H250 V140 H280 M310 104 V122 H340 V140 M340 104 V122", 9.0, "#8FF0B0"), flat()),
        ("keys", keys, lit(0.4, 0.35)),
    ]);
    let column = |x: f32, y: f32, c: [&str; 3]| { let (w, h) = (62.0, 31.0); format!("<path d=\"M{} {y} L{x} {} V{} L{} {} Z\" fill=\"{}\"/><path d=\"M{} {y} L{x} {} V{} L{} {} Z\" fill=\"{}\"/><path d=\"M{x} {} L{} {y} L{x} {} L{} {y} Z\" fill=\"{}\"/>", x - w, y + h, 420.0 + (x - 110.0) * 0.12, x - w, 389.0 + (x - 110.0) * 0.12, c[1], x + w, y + h, 420.0 + (x - 110.0) * 0.12, x + w, 389.0 + (x - 110.0) * 0.12, c[2], y - h, x + w, y + h, x - w, c[0]) };
    let chart = thing("ods 5", vec![
        ("low", column(110.0, 290.0, ["#A5F0C8", "#45CF8A", "#168A56"]), lit(0.5, 0.45)),
        ("middle", column(256.0, 190.0, ["#FFE9A6", "#FFC83D", "#C98A10"]), lit(0.5, 0.45)),
        ("high", column(402.0, 78.0, ["#A5F0C8", "#2FAE66", "#0D5A30"]), lit(0.5, 0.45)),
    ]);
    let mut counted = page("#58CF85", "#177A41", "#BDF0D0");
    counted.push(("cells", (0..12).map(|i| rect(130.0 + (i % 3) as f32 * 88.0, 182.0 + (i / 3) as f32 * 66.0, 76.0, 54.0, 12.0, if i < 3 { "#FFFFFF99" } else { "#FFFFFF" })).collect(), lit(0.3, 0.2)));
    vec![
        notes, wave, speaker, thing("audio 6", sung),
        sleeve, tray, thing("iso 5", burnt), stick,
        bitten, bracket, thing("scad 5", modelled), written,
        thing("json 3", data), alone("json 4", "json", &["#B79BFF", "#5A3DC8"], ""), pairs, night,
        bean, duke, thing("java 4", brewed), to_go,
        mascot, thing("xcf 5", painted), close, brushes,
        office("odt 3", &lines, "#5FB0F5", "#1F5FB4", rows), quill, book, thing("odt 6", typed),
        office("ods 3", &table, "#58CF85", "#177A41", grid), counter, chart, thing("ods 6", counted),
    ]
}

/// The record of Endorphin's icon (our player) at `size` of the canvas, moved by `at`, between what lies under it and over it.
fn record(name: &str, under: Vec<Part>, size: f32, at: [f32; 2], over: Vec<Part>) -> IconDoc {
    let mut d = thing(name, under);
    let top = thing("", over);
    let program = bare("", "memrium-endorphin", 1.0).nodes.into_iter().map(|mut n| {
        let mut p = n.props().default;
        p.scale *= size;
        p.offset = [p.offset[0] * size + at[0], p.offset[1] * size + at[1]];
        *n.props_mut() = Variants::new(p);
        n
    });
    for mut n in program.chain(top.nodes).collect::<Vec<_>>() {
        n.id = d.next_id;
        d.next_id += 1;
        d.nodes.push(n);
    }
    d
}

fn moved(x: f32, y: f32, scale: f32, body: &str) -> String {
    format!("<g transform=\"translate({x} {y}) scale({scale}) translate(-256 -256)\">{body}</g>")
}

/// A disc of silver, 440 wide in the middle of the canvas.
fn silver() -> String {
    let wedge = |a: f32, c: &str| {
        let (p, q) = ((a - 13.0).to_radians(), (a + 13.0).to_radians());
        format!("<path d=\"M256 256 L{} {} A220 220 0 0 1 {} {} Z\" fill=\"{c}\" fill-opacity=\"0.55\"/>", 256.0 + p.cos() * 220.0, 256.0 + p.sin() * 220.0, 256.0 + q.cos() * 220.0, 256.0 + q.sin() * 220.0)
    };
    let shine: String = [(218.0, "#7CE0FF"), (240.0, "#8FA5FF"), (262.0, "#C79BFF"), (284.0, "#FF9AC8"), (38.0, "#FFB37C"), (60.0, "#FFE07A"), (82.0, "#8BF0B0"), (104.0, "#7CC8FF")].iter().map(|(a, c)| wedge(*a, c)).collect();
    grad(false, 36.0, 476.0, &["#F8FAFC", "#AEB8C6"]) + &dot(256.0, 256.0, 220.0, "url(#g)") + &shine + &dot(256.0, 256.0, 70.0, "#E3E8EF") + &ring(256.0, 256.0, 70.0, 5.0, "#94A0B0") + &dot(256.0, 256.0, 28.0, "#5A6678")
}

/// The ball of OpenSCAD with its three holes, 424 wide in the middle of the canvas.
fn holed() -> String {
    "<defs><radialGradient id=\"b\" cx=\"0.38\" cy=\"0.3\" r=\"0.8\"><stop offset=\"0\" stop-color=\"#6FA9EE\"/><stop offset=\"0.6\" stop-color=\"#1F4F95\"/><stop offset=\"1\" stop-color=\"#0B2347\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"212\" fill=\"url(#b)\"/>".to_string()
        + "<ellipse cx=\"256\" cy=\"96\" rx=\"104\" ry=\"42\" fill=\"#C4CADB\"/><ellipse cx=\"118\" cy=\"336\" rx=\"52\" ry=\"88\" transform=\"rotate(32 118 336)\" fill=\"#E9ECF6\"/><ellipse cx=\"394\" cy=\"336\" rx=\"52\" ry=\"88\" transform=\"rotate(-32 394 336)\" fill=\"#E9ECF6\"/>"
}

/// GIMP's Wilber by its makers' outline, `w` wide with the middle at (x, y): the whites of the eyes, then the fur.
fn wilber(x: f32, y: f32, w: f32, fur: [&str; 2]) -> Vec<Part> {
    let place = |body: &str| format!("<g transform=\"translate({} {}) scale({})\">{body}</g>", x - w / 2.0, y - w / 2.0, w / 24.0);
    vec![
        ("whites", place("<circle cx=\"6.86\" cy=\"8.88\" r=\"2.05\" fill=\"#FFFFFF\"/><circle cx=\"13.05\" cy=\"8.65\" r=\"3.1\" fill=\"#FFFFFF\"/>"), flat()),
        ("fur", grad(false, 1.0, 23.0, &fur) + &place(&format!("<path d=\"{}\" fill=\"url(#g)\"/>", outline("gimp"))), lit(0.5, 0.4)),
    ]
}

/// The third round: songs (with the record of Endorphin), discs, OpenSCAD, GIMP.
fn third() -> Vec<IconDoc> {
    let wave = |x: f32, y: f32, w: f32, c: &str| -> String { [30.0, 64.0, 100.0, 52.0, 120.0, 78.0, 40.0, 90.0, 56.0, 28.0].iter().enumerate().map(|(i, h)| rect(x + i as f32 * w / 10.0, y - h / 2.0, w / 17.0, *h, w / 34.0, c)).collect() };
    let sleeve = |c: &[&str]| vec![
        ("sleeve", slab(24.0, 66.0, 340.0, 380.0, 28.0, c), lit(0.6, 0.5)),
        ("print", dot(194.0, 312.0, 118.0, "#FFFFFF22") + &dot(194.0, 312.0, 78.0, "#FFFFFF33") + &dot(194.0, 312.0, 38.0, "#FFFFFF55") + &bar(64.0, 110.0, 180.0, 26.0, "#FFFFFFEE") + &bar(64.0, 152.0, 112.0, 18.0, "#FFFFFFAA"), flat()),
    ];
    let songs = vec![
        record("audio 7", vec![], 1.05, [0.0, 0.0], vec![]),
        record("audio 8", page("#FF8A9A", "#C22A58", "#FFD0D8"), 0.6, [0.0, 0.08], vec![]),
        record("audio 9", page("#FFFFFF", "#DCE3EC", "#C2CCD8"), 0.6, [0.0, 0.08], vec![]),
        record("audio 10", vec![], 0.84, [0.13, 0.0], sleeve(&["#FF9A6B", "#D92E62"])),
        record("audio 11", vec![
            ("page", slab(128.0, 32.0, 340.0, 448.0, 44.0, &["#FFFFFF", "#DCE3EC"]), lit(0.5, 0.45)),
            ("body", wave(196.0, 100.0, 236.0, "#FF8FA8") + &[190.0, 234.0, 278.0, 322.0].iter().map(|y| bar(330.0, *y, 100.0, 20.0, "#F6B9C6")).collect::<String>() + &bar(180.0, 422.0, 220.0, 20.0, "#F6B9C6"), flat()),
        ], 0.6, [-0.19, 0.03], vec![]),
        record("audio 12", vec![("deck", slab(24.0, 60.0, 464.0, 392.0, 56.0, &["#FF8A9A", "#C22A58"]), lit(0.6, 0.45))], 0.72, [-0.07, 0.0], vec![
            ("arm", ring(424.0, 122.0, 26.0, 16.0, "#FFFFFF") + &line("M424 148 V300 L352 356", 16.0, "#F1F4F8") + &line("M362 348 L338 366", 32.0, "#3A4150"), lit(0.6, 0.5)),
            ("knob", dot(424.0, 398.0, 22.0, "#FFFFFF"), lit(0.5, 0.4)),
        ]),
    ];

    let mut plain = page("#FFFFFF", "#DCE3EC", "#C2CCD8");
    plain.push(("disc", moved(256.0, 304.0, 0.62, &silver()), lit(0.6, 0.45)));
    let discs = vec![
        thing("iso 7", plain),
        thing("iso 8", vec![
            ("page", slab(128.0, 32.0, 340.0, 448.0, 44.0, &["#FFFFFF", "#DCE3EC"]), lit(0.5, 0.45)),
            ("body", [88.0, 132.0].iter().map(|y| bar(180.0, *y, 236.0, 20.0, "#C3C8F5")).collect::<String>() + &[190.0, 234.0, 278.0, 322.0].iter().map(|y| bar(330.0, *y, 100.0, 20.0, "#C3C8F5")).collect::<String>() + &bar(180.0, 422.0, 200.0, 20.0, "#C3C8F5"), flat()),
            ("tile", slab(28.0, 146.0, 252.0, 252.0, 56.0, &["#8A95FF", "#4A44C8"]), lit(0.6, 0.5)),
            ("disc", moved(154.0, 272.0, 0.43, &silver()), lit(0.5, 0.4)),
        ]),
        thing("iso 9", vec![
            ("disc", moved(256.0, 176.0, 0.68, &silver()), lit(0.6, 0.45)),
            ("box", slab(48.0, 226.0, 416.0, 248.0, 36.0, &["#F0B878", "#B9702E"]), lit(0.6, 0.45)),
            ("tape", rect(222.0, 226.0, 68.0, 96.0, 0.0, "#FFE3B8"), flat()),
            ("down", line("M256 352 V432 M218 398 L256 436 L294 398", 24.0, "#FFFFFF"), lit(0.2, 0.2)),
        ]),
        thing("iso 10", vec![
            ("disk", grad(false, 40.0, 472.0, &["#5A78E8", "#2A3FA0"]) + "<path d=\"M84 40 H388 L472 124 V428 Q472 472 428 472 H84 Q40 472 40 428 V84 Q40 40 84 40 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
            ("shutter", slab(140.0, 40.0, 220.0, 142.0, 14.0, &["#F4F6F9", "#A3AEBC"]) + &rect(286.0, 66.0, 44.0, 90.0, 8.0, "#3A4252"), lit(0.4, 0.35)),
            ("label", slab(96.0, 236.0, 320.0, 236.0, 20.0, &["#FFFFFF", "#E4E9F0"]) + &rect(96.0, 236.0, 320.0, 44.0, 14.0, "#FF7A8A") + &bar(130.0, 320.0, 250.0, 18.0, "#B9C3D0") + &bar(130.0, 366.0, 250.0, 18.0, "#B9C3D0") + &bar(130.0, 412.0, 160.0, 18.0, "#B9C3D0"), lit(0.2, 0.2)),
        ]),
        thing("iso 11", vec![
            ("base", slab(44.0, 404.0, 424.0, 72.0, 34.0, &["#4A5262", "#1B2028"]), lit(0.6, 0.45)),
            ("stack", (0..5).rev().map(|i| { let y = 200.0 + i as f32 * 42.0; let c = ["#E9EEF5", "#C8B4FF", "#9CD4FF", "#A6EBC2", "#FFD59A"][i]; format!("<path d=\"M72 {y} V{0} A184 62 0 0 0 440 {0} V{y} Z\" fill=\"#8D99AA\"/><ellipse cx=\"256\" cy=\"{y}\" rx=\"184\" ry=\"62\" fill=\"{c}\"/>", y + 14.0) }).collect(), lit(0.4, 0.4)),
            ("shine", "<path d=\"M256 200 L110 162 A184 62 0 0 1 200 141 Z M256 200 L402 238 A184 62 0 0 1 312 259 Z\" fill=\"#8FA5FF\" fill-opacity=\"0.55\"/><ellipse cx=\"256\" cy=\"200\" rx=\"52\" ry=\"18\" fill=\"#AEB8C6\"/>".into(), flat()),
            ("spindle", slab(238.0, 74.0, 36.0, 132.0, 18.0, &["#FFFFFF", "#98A4B4"]), lit(0.6, 0.4)),
        ]),
        thing("iso 12", vec![("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, &["#3A4252", "#14181F"]), lit(0.6, 0.45)), ("disc", moved(256.0, 256.0, 0.78, &silver()), lit(0.6, 0.45))]),
    ];

    let yellow = ["#FFE27A", "#F2B21C", "#C98A10"];
    let mut clean = page("#FFFFFF", "#DCE3EC", "#C2CCD8");
    clean.push(("ball", moved(256.0, 306.0, 0.62, &holed()), lit(0.5, 0.45)));
    let mut plan = page("#3F7FD6", "#173F86", "#A9CCF7");
    plan.push(("grid", line("M128 190 H384 M128 262 H384 M128 334 H384 M128 406 H384 M184 150 V450 M256 150 V450 M328 150 V450", 4.0, "#FFFFFF33"), flat()));
    plan.push(("cube", line("M256 190 L356 240 V356 L256 408 L156 356 V240 Z M156 240 L256 292 L356 240 M256 292 V408", 16.0, "#FFFFFF"), lit(0.3, 0.25)));
    let mut night = page("#4A5262", "#1B2028", "#8D99AA");
    night.push(("cube", cube(256.0, 262.0, 104.0, yellow), lit(0.5, 0.45)));
    let teeth: String = (0..10).map(|i| format!("<rect x=\"222\" y=\"40\" width=\"68\" height=\"80\" rx=\"14\" transform=\"rotate({} 256 256)\" fill=\"url(#g)\"/>", i * 36)).collect();
    let models = vec![
        thing("scad 7", clean),
        thing("scad 8", vec![
            ("page", slab(128.0, 32.0, 340.0, 448.0, 44.0, &["#FFFFFF", "#DCE3EC"]), lit(0.5, 0.45)),
            ("body", bar(180.0, 88.0, 90.0, 20.0, "#E8A81A") + &bar(284.0, 88.0, 130.0, 20.0, "#A9B8CC") + &bar(204.0, 126.0, 180.0, 20.0, "#8FB6E8") + &[(320.0, 190.0, 110.0, "#A9B8CC"), (320.0, 234.0, 80.0, "#E8A81A"), (320.0, 278.0, 116.0, "#8FB6E8"), (320.0, 322.0, 70.0, "#A9B8CC"), (180.0, 422.0, 150.0, "#A9B8CC")].iter().map(|(x, y, w, c)| bar(*x, *y, *w, 20.0, c)).collect::<String>(), flat()),
            ("tile", slab(28.0, 146.0, 252.0, 252.0, 56.0, &["#FFD95A", "#E09A12"]), lit(0.6, 0.5)),
            ("ball", moved(154.0, 272.0, 0.43, &holed()), lit(0.4, 0.4)),
        ]),
        thing("scad 9", plan),
        thing("scad 10", night),
        thing("scad 11", vec![
            ("teeth", grad(false, 40.0, 470.0, &["#FFE27A", "#D9960F"]) + &teeth, lit(0.5, 0.45)),
            ("wheel", grad(false, 90.0, 420.0, &["#FFE27A", "#E0A016"]) + "<path fill-rule=\"evenodd\" d=\"M256 88 A168 168 0 1 1 255.9 88 Z M256 176 A80 80 0 1 0 256.1 176 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.2)),
            ("ball", moved(256.0, 256.0, 0.34, &holed()), lit(0.5, 0.35)),
        ]),
        thing("scad 12", vec![("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, &["#FFD95A", "#E09A12"]), lit(0.6, 0.45)), ("ball", moved(256.0, 256.0, 0.78, &holed()), lit(0.5, 0.45))]),
    ];

    let fur = ["#A08E74", "#54472F"];
    let with = |mut under: Vec<Part>, x: f32, y: f32, w: f32, fur: [&str; 2]| { under.extend(wilber(x, y, w, fur)); under };
    let picture = |x: f32, y: f32, w: f32, h: f32| rect(x, y, w, h, 18.0, "#9CD4FF") + &dot(x + w * 0.74, y + h * 0.28, h * 0.12, "#FFE07A") + &fill(&format!("M{x} {} L{} {} L{} {} L{} {} L{} {} V{} H{x} Z", y + h * 0.8, x + w * 0.3, y + h * 0.42, x + w * 0.52, y + h * 0.7, x + w * 0.7, y + h * 0.52, x + w, y + h * 0.82, y + h), "#45B877");
    let sheet = |x: f32, y: f32, c: &[&str]| slab(x, y, 330.0, 330.0, 48.0, c);
    let gimps = vec![
        thing("xcf 8", with(page("#FFFFFF", "#DCE3EC", "#C2CCD8"), 256.0, 306.0, 300.0, fur)),
        thing("xcf 9", with(vec![
            ("page", slab(128.0, 32.0, 340.0, 448.0, 44.0, &["#FFFFFF", "#DCE3EC"]), lit(0.5, 0.45)),
            ("body", picture(172.0, 72.0, 252.0, 360.0), flat()),
            ("tile", slab(28.0, 146.0, 252.0, 252.0, 56.0, &["#FFF6E3", "#E8CF9F"]), lit(0.6, 0.5)),
        ], 154.0, 272.0, 210.0, fur)),
        thing("xcf 10", with(page("#5E5342", "#2A241A", "#A3957D"), 256.0, 306.0, 300.0, ["#F3E3C4", "#C4A672"])),
        thing("xcf 11", with(vec![("tile", slab(36.0, 36.0, 440.0, 440.0, 100.0, &["#FFF6E3", "#E8CF9F"]), lit(0.6, 0.45))], 256.0, 256.0, 370.0, fur)),
        thing("xcf 12", with(vec![
            ("low", sheet(36.0, 36.0, &["#FF9AB4", "#E0466E"]), lit(0.6, 0.45)),
            ("middle", sheet(91.0, 91.0, &["#8FD0FF", "#2F86E8"]), lit(0.6, 0.45)),
            ("top", sheet(146.0, 146.0, &["#FFFFFF", "#DCE3EC"]), lit(0.6, 0.45)),
        ], 311.0, 311.0, 270.0, fur)),
        thing("xcf 13", with(vec![
            ("easel", line("M150 480 L206 340 M362 480 L306 340 M256 40 V90", 26.0, "#B5743A"), lit(0.4, 0.4)),
            ("canvas", slab(40.0, 72.0, 432.0, 316.0, 24.0, &["#D99A5A", "#9C5F28"]) + &rect(64.0, 96.0, 384.0, 268.0, 10.0, "#FFFDF7"), lit(0.5, 0.45)),
            ("ledge", slab(96.0, 380.0, 320.0, 30.0, 15.0, &["#D99A5A", "#9C5F28"]), lit(0.4, 0.4)),
        ], 256.0, 232.0, 262.0, fur)),
    ];
    [songs, discs, models, gimps].concat()
}

fn main() {
    let folder = std::env::args().nth(1).expect("more_files <folder>");
    let mut r = Renderer::new();
    r.tune = load_tune();
    let rows = |d: Vec<IconDoc>| d.chunks(6).map(<[IconDoc]>::to_vec).collect::<Vec<_>>();
    let mut first = music();
    first.extend(printing());
    let mut second = rows(code());
    second.extend(rows(languages()));
    for (name, rows) in [("music-3d", rows(first)), ("code", second), ("rest", rows(rest())), ("third", rows(third())), ("again", again().chunks(4).map(<[IconDoc]>::to_vec).collect())] {
        sheet(&mut r, &rows, &format!("{folder}/{name}.png"));
        for (j, row) in rows.iter().enumerate() {
            for (i, d) in row.iter().enumerate() {
                let half = rows.iter().map(Vec::len).max().unwrap_or(0) * 230 + 80;
                println!("LABEL {name} {} {} {half} {}", 62 + i * 230, 32 + j * 290, d.name);
            }
        }
    }
}
