//! Second batch of the restyle (see improve_icons.rs): accessories-archiver, -calculator, -camera, -character-map, -clock,
//! -ebook-reader, -notes, -safe, -screenshot. Same composition as the Papirus original of each, on a saturated plate with a
//! large crisp symbol in glass. `improve_icons2 <prefix> [save]` writes `<prefix>-default.png` and `<prefix>-looks.png`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{GlassTune, Renderer};

include!("assets/improve_paths2.rs");
include!("assets/improve_kit.rs");

/// A zipper hanging from the top edge of a green plate (the original's tile): the track, the white teeth, the dark slider, the pull.
fn archiver() -> IconDoc {
    let mut d = new_doc("accessories-archiver", "#6AD677", "#259C47");
    // one unit is 9.6 px; the original's top edge (y 4) is the plate's top edge, the zipper's middle line (x 31) the plate's middle
    let t = "translate(256 0) scale(9.6) translate(-31 -4)";
    let teeth: String = [(31, 4), (28, 7), (31, 10), (28, 13), (31, 16), (28, 19), (31, 22), (28, 25)].iter().map(|(x, y)| format!("M{x} {y}h3v3h-3z")).collect::<Vec<_>>().join(" ");
    add(&mut d, "track", &format!("<path transform=\"{t}\" d=\"M26 4 H36 V34 H26 Z\" fill=\"#000000\"/>"), flat(), 0.16);
    add(&mut d, "teeth", &format!("<path transform=\"{t}\" d=\"{teeth}\" fill=\"#FFFFFF\"/>"), glass(0.5, 0.0, 0.2), 0.96);
    add(&mut d, "slider", &format!("<path transform=\"{t}\" d=\"{ARK_SLIDER}\" fill=\"#3F4A42\"/>"), glass(0.4, 0.0, 0.3), 0.95);
    add(&mut d, "pull", &format!("<path transform=\"{t}\" d=\"{ARK_PULL}\" fill=\"#FFFFFF\" fill-rule=\"evenodd\"/>"), glass(0.9, 0.1, 0.4), 0.98);
    add(&mut d, "handle", &format!("<path transform=\"{t}\" d=\"{ARK_HANDLE}\" fill=\"#8A938C\"/>"), flat(), 0.9);
    darken(&mut d, None, &[("teeth", "#7BE08A", 1.0), ("slider", "#4B4B4B", 1.0), ("pull", "#FFFFFF", 1.0), ("handle", "#909090", 1.0)]);
    plain_tinted(&mut d);
    d
}

/// Four glass keys (+ − ×) and the round equals key.
fn calculator() -> IconDoc {
    let mut d = new_doc("accessories-calculator", "#2AE2A9", "#08A074");
    let t = place(32.0, 31.0, 7.6);
    let quads = [
        ("keys top left", "M7 3 H31.55 V30.55 H4 V6 C4 4.34 5.34 3 7 3 Z", 0.62, "#A6A6A6"),
        ("keys top right", "M32.45 3 H57 C58.66 3 60 4.34 60 6 V30.55 H32.45 Z", 0.26, "#595959"),
        ("keys bottom left", "M4 31.45 H31.55 V59 H7 C5.34 59 4 57.66 4 56 Z", 0.42, "#8C8C8C"),
        ("keys bottom right", "M32.45 31.45 H60 V56 C60 57.66 58.66 59 57 59 H32.45 Z", 0.3, "#666666"),
    ];
    let mut dark: Vec<(&str, &str, f32)> = Vec::new();
    for (name, path, op, grey) in quads {
        add(&mut d, name, &format!("<path transform=\"{t}\" d=\"{path}\" fill=\"#FFFFFF\"/>"), glass(0.8, 0.3, 0.3), op);
        dark.push((name, grey, 1.0));
    }
    let signs = "M18 12 L18 18 L12 18 L12 20 L18 20 L18 26 L20 26 L20 20 L26 20 L26 18 L20 18 L20 12 Z M40 18 H52 V20 H40 Z M12.476562 39 L11 40.478516 L16.523438 46 L11 51.521484 L12.476562 53 L17.998047 47.476562 L23.521484 53 L25 51.521484 L19.474609 46 L25 40.478516 L23.521484 39 L17.998047 44.523438 Z";
    add(&mut d, "signs", &format!("<path transform=\"{t}\" d=\"{signs}\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"0.9\" stroke-linejoin=\"round\"/>"), glass(0.6, 0.0, 0.25), 0.97);
    add(&mut d, "equals key", &format!("<path transform=\"{t}\" d=\"{}\" fill=\"#FFFFFF\"/>", disc(46.0, 46.0, 16.0)), glass(0.9, 0.15, 0.4), 0.97);
    add(&mut d, "equals sign", &format!("<path transform=\"{t}\" d=\"M39.5 41.4H52.5V44H39.5Z M39.5 47.6H52.5V50.2H39.5Z\" fill=\"#0E9F72\"/>"), flat(), 0.95);
    dark.extend([("equals key", "#07CE8E", 1.0), ("equals sign", "#FFFFFF", 1.0)]);
    darken(&mut d, None, &dark);
    plain_tinted(&mut d);
    d
}

/// A webcam: a white glass body, a deep ring, the cyan iris and a bright lens, on a stand.
fn camera() -> IconDoc {
    let mut d = new_doc("accessories-camera", "#43DDF0", "#0793B4");
    let t = place(32.0, 32.0, 8.0);
    let stand = "m 32,47.4 c 0,0 17,4.2 17,7 v 2.8 C 49,58.7512 47.736333,60 46.166667,60 H 17.833333 C 16.263667,60 15,58.7512 15,57.2 v -2.8 c 0,-2.8 17,-7 17,-7 z";
    add(&mut d, "stand", &format!("<path transform=\"{t}\" d=\"{stand}\" fill=\"#FFFFFF\"/>"), glass(0.7, 0.1, 0.3), 0.78);
    add(&mut d, "body", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"29\" r=\"25\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.15, 0.35), 0.94);
    add(&mut d, "ring", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"29\" r=\"18\" fill=\"#0A6070\"/>"), glass(0.5, 0.0, 0.2), 0.9);
    add(&mut d, "iris", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"29\" r=\"14\" fill=\"#17C3D8\"/>"), glass(0.6, 0.0, 0.2), 1.0);
    add(&mut d, "lens", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"29\" r=\"8\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.1, 0.3), 0.96);
    darken(&mut d, None, &[("stand", "#3F3F3F", 1.0), ("body", "#4F4F4F", 1.0), ("ring", "#2F2F2F", 1.0), ("iris", "#00B1C4", 1.0), ("lens", "#70F4FF", 1.0)]);
    plain_tinted(&mut d);
    d
}

/// Two keys, the light one in front (à), the dark one behind (ë).
fn character_map() -> IconDoc {
    let mut d = new_doc("accessories-character-map", "#8B7FFF", "#4B41DF");
    let t = place(32.0, 31.5, 7.2);
    add(&mut d, "back key", &format!("<rect transform=\"{t}\" x=\"22\" y=\"4\" width=\"38\" height=\"38\" rx=\"5\" fill=\"#1D1A4F\"/>"), glass(0.8, 0.25, 0.35), 0.74);
    add(&mut d, "back letter", &format!("<path transform=\"{t}\" d=\"{CMAP_WHITE}\" fill=\"#FFFFFF\"/>"), glass(0.5, 0.0, 0.2), 0.97);
    add(&mut d, "front key", &format!("<rect transform=\"{t}\" x=\"4\" y=\"21\" width=\"38\" height=\"38\" rx=\"5\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.1, 0.4), 0.97);
    add(&mut d, "front letter", &format!("<path transform=\"{t}\" d=\"{CMAP_DARK}\" fill=\"#2B2A55\"/>"), glass(0.5, 0.0, 0.2), 0.92);
    darken(&mut d, None, &[("back key", "#4F4F4F", 1.0), ("front key", "#E4E4E4", 1.0), ("front letter", "#3F3F3F", 1.0)]);
    plain_tinted(&mut d);
    d
}

/// A clock: a white face with grey hands and a red second hand, on an orange plate (the orange ring shows in the dark look).
fn clock() -> IconDoc {
    let mut d = new_doc("accessories-clock", "#FFB43D", "#F27800");
    let t = place(32.0, 32.0, 8.9);
    add(&mut d, "ring", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"32\" r=\"26.8\" fill=\"#FF9800\"/>"), flat(), 0.0);
    add(&mut d, "face", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"32\" r=\"22\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.12, 0.4), 0.97);
    add(&mut d, "second hand", &format!("<path transform=\"{t}\" d=\"m 32.476562,31.484376 -0.953124,1.031248 16.148438,14.902344 c 0.327038,-0.332382 0.635842,-0.682648 0.941406,-1.035156 z\" fill=\"#FF4747\" stroke=\"#FF4747\" stroke-width=\"0.4\" stroke-linejoin=\"round\"/>"), glass(0.4, 0.0, 0.2), 0.97);
    add(&mut d, "minute hand", &format!("<path transform=\"{t}\" d=\"M15.4 40.6 L32 32\" fill=\"none\" stroke=\"#4F4F4F\" stroke-width=\"3.4\" stroke-linecap=\"round\"/>"), glass(0.5, 0.0, 0.25), 0.95);
    add(&mut d, "hour hand", &format!("<path transform=\"{t}\" d=\"M32 32 L39.9 18.1\" fill=\"none\" stroke=\"#4F4F4F\" stroke-width=\"5\" stroke-linecap=\"round\"/>"), glass(0.5, 0.0, 0.25), 0.95);
    add(&mut d, "hub", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"32\" r=\"4\" fill=\"#4F4F4F\"/>"), glass(0.5, 0.0, 0.25), 0.97);
    add(&mut d, "pin", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"32\" r=\"2\" fill=\"#FFFFFF\"/>"), flat(), 1.0);
    // (the ring is hidden in the default look: opacity 0, full in the dark look)
    darken(&mut d, None, &[("ring", "#FF9800", 1.0)]);
    plain_tinted(&mut d);
    d
}

/// A frosted book with a spine and a bookmark, on a teal plate.
fn ebook() -> IconDoc {
    let mut d = new_doc("accessories-ebook-reader", "#2FD5C2", "#00897B");
    let t = place(32.0, 32.0, 7.6);
    add(&mut d, "cover", &format!("<rect transform=\"{t}\" x=\"10\" y=\"4\" width=\"44\" height=\"56\" rx=\"5\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.45, 0.35), 0.5);
    add(&mut d, "spine", &format!("<path transform=\"{t}\" d=\"M15 4 C12 4 10 6 10 9 V55 C10 58 12 60 15 60 H18 V4 Z\" fill=\"#00574D\"/>"), flat(), 0.35);
    add(&mut d, "bookmark", &format!("<path transform=\"{t}\" d=\"M38 4 V32 L42 28 L46 32 V4 Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"0.8\" stroke-linejoin=\"round\"/>"), glass(0.85, 0.15, 0.3), 0.96);
    darken(&mut d, None, &[("cover", "#009587", 1.0), ("spine", "#006B60", 0.9), ("bookmark", "#D8D8D8", 1.0)]);
    d
}

/// A clipboard: a frosted board, a white sheet, the clip and four lines, on a warm brown plate.
fn notes() -> IconDoc {
    let mut d = new_doc("accessories-notes", "#B17E64", "#6C4133");
    let t = place(32.0, 32.0, 7.6);
    add(&mut d, "board", &format!("<rect transform=\"{t}\" x=\"7\" y=\"10\" width=\"50\" height=\"50\" rx=\"5\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.4, 0.35), 0.22);
    add(&mut d, "sheet", &format!("<rect transform=\"{t}\" x=\"13\" y=\"16\" width=\"38\" height=\"38\" rx=\"2.5\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.08, 0.4), 0.97);
    add(&mut d, "lines", &format!("<path transform=\"{t}\" d=\"M24 26h16v3H24z M24 32h16v3H24z M24 38h16v3H24z M24 44h10v3H24z\" fill=\"#8A5B48\"/>"), flat(), 0.6);
    add(&mut d, "clip", &format!("<path transform=\"{t}\" d=\"{NOTES_CLIP}\" fill=\"#D5D8DF\" fill-rule=\"evenodd\"/>"), glass(0.8, 0.0, 0.35), 0.98);
    darken(&mut d, None, &[("board", "#795548", 1.0), ("lines", "#B5B5B5", 1.0), ("clip", "#B5B5B5", 1.0)]);
    plain_tinted(&mut d);
    d
}

/// A safe: a silver glass door with the dial and two hinges, on a graphite plate (the safe's body).
fn safe() -> IconDoc {
    let mut d = new_doc("accessories-safe", "#808797", "#3B4050");
    let t = place(30.5, 32.0, 9.2);
    add(&mut d, "hinges", &format!("<path transform=\"{t}\" d=\"M8.5 18H11.5A1.5 1.5 0 0 1 13 19.5V28.5A1.5 1.5 0 0 1 11.5 30H8.5A1.5 1.5 0 0 1 7 28.5V19.5A1.5 1.5 0 0 1 8.5 18Z M8.5 35H11.5A1.5 1.5 0 0 1 13 36.5V45.5A1.5 1.5 0 0 1 11.5 47H8.5A1.5 1.5 0 0 1 7 45.5V36.5A1.5 1.5 0 0 1 8.5 35Z\" fill=\"#FFFFFF\"/>"), glass(0.8, 0.3, 0.3), 0.6);
    add(&mut d, "door", &format!("<rect transform=\"{t}\" x=\"10\" y=\"10\" width=\"44\" height=\"44\" rx=\"5.5\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.1, 0.4), 0.96);
    add(&mut d, "dial", &format!("<path transform=\"{t}\" d=\"{} {}\" fill=\"#9AA1B0\" fill-rule=\"evenodd\"/>", disc(32.0, 32.0, 12.0), disc(32.0, 32.0, 5.0)), glass(0.6, 0.0, 0.3), 0.95);
    let ticks: String = (0..24).map(|k| { let a = k as f32 * std::f32::consts::TAU / 24.0; format!("M{:.2} {:.2} L{:.2} {:.2}", 32.0 + 7.0 * a.cos(), 32.0 + 7.0 * a.sin(), 32.0 + 11.0 * a.cos(), 32.0 + 11.0 * a.sin()) }).collect::<Vec<_>>().join(" ");
    add(&mut d, "ticks", &format!("<path transform=\"{t}\" d=\"{ticks}\" fill=\"none\" stroke=\"#4E5566\" stroke-width=\"1.1\"/>"), flat(), 0.55);
    darken(&mut d, None, &[("hinges", "#8E8E8E", 1.0), ("door", "#D9D9D9", 1.0), ("dial", "#8E8E8E", 1.0), ("ticks", "#5C5C5C", 0.8)]);
    plain_tinted(&mut d);
    d
}

/// The aperture of the screenshot tool: a frosted disc with the six white blades, on a teal plate.
fn screenshot() -> IconDoc {
    let mut d = new_doc("accessories-screenshot", "#34D5CF", "#008890");
    let t = place(32.0, 32.0, 7.9);
    add(&mut d, "disc", &format!("<circle transform=\"{t}\" cx=\"32\" cy=\"32\" r=\"28\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.35, 0.35), 0.22);
    add(&mut d, "aperture", &format!("<path transform=\"{t}\" d=\"{SHOT_APERTURE}\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.1, 0.35), 0.97);
    darken(&mut d, None, &[("disc", "#009688", 1.0), ("aperture", "#FFFFFF", 1.0)]);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = [archiver(), calculator(), camera(), character_map(), clock(), ebook(), notes(), safe(), screenshot()];
    if args.get(2).is_some_and(|a| a == "save") {
        for d in &docs {
            match icondoc::save_generated(d).unwrap() { true => println!("saved {}", d.name), false => eprintln!("{}: edited since, not overwritten (the new drawing is in icons-proposed/{}.memicon)", d.name, d.name) }
        }
    }
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let bg = image::Rgba([70, 80, 100, 255]);
    let n = 256u32;
    let mut out = image::RgbaImage::from_pixel(5 * (n + 20) + 20, 2 * (n + 20) + 20, bg);
    for (k, d) in docs.iter().enumerate() {
        let img = r.render(d, Appearance::Default, n);
        image::imageops::overlay(&mut out, &img, 20 + (k % 5) as i64 * (n as i64 + 20), 20 + (k / 5) as i64 * (n as i64 + 20));
    }
    out.save(format!("{}-default.png", args[1])).unwrap();
    let n = 128u32;
    let looks = [Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let mut out = image::RgbaImage::from_pixel(9 * (n + 12) + 12, 3 * (n + 12) + 12, bg);
    for (row, look) in looks.iter().enumerate() {
        for (k, d) in docs.iter().enumerate() {
            let img = r.render(d, *look, n);
            image::imageops::overlay(&mut out, &img, 12 + k as i64 * (n as i64 + 12), 12 + row as i64 * (n as i64 + 12));
        }
    }
    out.save(format!("{}-looks.png", args[1])).unwrap();
}
