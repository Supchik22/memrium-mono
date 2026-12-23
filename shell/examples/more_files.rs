//! Ideas for the rest of the file types (music, 3D printing, code, games, archives, office): `more_files <folder>` draws three sheets
//! into the folder and prints where each picture stands (`LABEL <sheet> <x> <y> <name>`), to write the names over them.
//! The marks of programs are their makers' (`assets/logos`, simple-icons) or our own icons without their plates.
use memrium_de::icondoc::{self, IconDoc, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

#[path = "app_files.rs"]
#[allow(dead_code)]
mod app_files;
use app_files::file_objects::*;
use app_files::{bare, tile};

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

fn main() {
    let folder = std::env::args().nth(1).expect("more_files <folder>");
    let mut r = Renderer::new();
    r.tune = load_tune();
    let rows = |d: Vec<IconDoc>| d.chunks(6).map(<[IconDoc]>::to_vec).collect::<Vec<_>>();
    let mut first = music();
    first.extend(printing());
    let mut second = rows(code());
    second.extend(rows(languages()));
    for (name, rows) in [("music-3d", rows(first)), ("code", second), ("rest", rows(rest()))] {
        sheet(&mut r, &rows, &format!("{folder}/{name}.png"));
        for (j, row) in rows.iter().enumerate() {
            for (i, d) in row.iter().enumerate() {
                println!("LABEL {name} {} {} {}", 62 + i * 230, 32 + j * 290, d.name);
            }
        }
    }
}
