//! Redraws ten icons in the glass style of the Viber icon: a saturated (or white) plate, a large crisp symbol on it, the same
//! composition as the original (Papirus / the app's own icon) of each: applications-games, GMail, Notion, Monero, FreeCAD,
//! Prism Launcher, preferences-desktop-icons, preferences-desktop-emoticons, PosteRazor, Rare.
//! `improve_icons <prefix> [save]` writes `<prefix>-default.png` and `<prefix>-looks.png`; with `save` it also saves the documents
//! (use MEMRIUM_FORCE_SAVE=1 to replace documents that were not drawn by a tool; the old ones are copied to icons-backup).
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{GlassTune, Renderer};

include!("assets/improve_paths.rs");

include!("assets/improve_kit.rs");

// ---------------------------------------------------------------------------------------------------------------------

/// A game controller: an amber plate, the pad in white with the cross and the four buttons cut out, the grip behind it paler.
fn games() -> IconDoc {
    let mut d = new_doc("applications-games", "#FFCB3D", "#FF8A1E");
    let t = place(31.5, 32.0, 8.2);
    let plus = "M17.5 16 H20.5 A1.5 1.5 0 0 1 22 17.5 V23 H26.5 A1.5 1.5 0 0 1 28 24.5 V27.5 A1.5 1.5 0 0 1 26.5 29 H22 V32.5 A1.5 1.5 0 0 1 20.5 34 H17.5 A1.5 1.5 0 0 1 16 32.5 V29 H11.5 A1.5 1.5 0 0 1 10 27.5 V24.5 A1.5 1.5 0 0 1 11.5 23 H16 V17.5 A1.5 1.5 0 0 1 17.5 16 Z";
    let buttons: String = [(45.0, 19.0), (39.0, 25.0), (51.0, 25.0), (45.0, 31.0)].iter().map(|&(x, y)| disc(x, y, 3.3)).collect::<Vec<_>>().join(" ");
    add(&mut d, "grip", &format!("<path transform=\"{t}\" d=\"{GAMES_GRIP}\" fill=\"#FFFFFF\"/>"), glass(0.5, 0.35, 0.2), 0.55);
    add(&mut d, "controller", &format!("<path transform=\"{t}\" d=\"{GAMES_BODY} {plus} {buttons}\" fill=\"#FFFFFF\" fill-rule=\"evenodd\"/>"), glass(0.85, 0.12, 0.35), 0.97);
    darken(&mut d, None, &[("grip", "#E8590C", 1.0), ("controller", "#FFB300", 1.0)]);
    d
}

/// Gmail's M in its own colours on a white plate.
fn gmail() -> IconDoc {
    let mut d = white_doc("GMail-mail.google.com");
    let t = place(32.0, 32.5, 8.3);
    for (name, path, fill) in [("left", GMAIL_BLUE, "#4285F4"), ("right", GMAIL_GREEN, "#34A853"), ("middle", GMAIL_RED, "#EA4335"), ("left corner", GMAIL_DRED, "#C5221F"), ("right corner", GMAIL_YELLOW, "#FBBC04")] {
        add(&mut d, name, &format!("<path transform=\"{t}\" d=\"{path}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"0.15\" stroke-linejoin=\"round\"/>"), glass(0.5, 0.0, 0.25), 1.0);
    }
    darken(&mut d, None, &[]);
    plain_tinted(&mut d);
    d
}

/// Notion: a big black serif N on a white plate (white on black in the dark look).
fn notion() -> IconDoc {
    let mut d = white_doc("Notion");
    let t = place(32.0, 32.0, 10.2);
    add(&mut d, "N", &format!("<path transform=\"{t}\" d=\"{NOTION_N}\" fill=\"#2B2B2B\" stroke=\"#2B2B2B\" stroke-width=\"0.5\" stroke-linejoin=\"round\"/>"), glass(0.7, 0.0, 0.35), 0.97);
    darken(&mut d, None, &[("N", "#F2F2F2", 1.0)]);
    d
}

/// Monero: the orange disc with the white M and the grey base, large, on a charcoal plate.
fn monero() -> IconDoc {
    let mut d = new_doc("org.getmonero.Monero", "#34343A", "#121214");
    let t = place(32.0, 32.0, 8.3);
    let clip = "<defs><clipPath id=\"c\"><circle cx=\"32\" cy=\"32\" r=\"27.9\"/></clipPath></defs>";
    add(&mut d, "disc", &format!("{clip}<path transform=\"{t}\" clip-path=\"url(#c)\" d=\"M0 0H64V44.5H0Z\" fill=\"#FF6600\"/>"), glass(0.7, 0.0, 0.3), 1.0);
    add(&mut d, "base", &format!("{clip}<path transform=\"{t}\" clip-path=\"url(#c)\" d=\"m5 44h12v-20l15 15 15-15v20h13v18h-55z\" fill=\"#4D4D4D\"/>"), glass(0.5, 0.0, 0.2), 1.0);
    add(&mut d, "M", &format!("{clip}<path transform=\"{t}\" clip-path=\"url(#c)\" d=\"m3 41h11v-24l18 18 18-18v24h12v6h-18v-15l-12 12-12-12v15h-17z\" fill=\"#F2F2F2\"/>"), glass(0.8, 0.0, 0.3), 1.0);
    darken(&mut d, None, &[]);
    plain_tinted(&mut d);
    d
}

/// FreeCAD: the red F with the blue gear, big on a dark plate.
fn freecad() -> IconDoc {
    let mut d = new_doc("org.freecad.FreeCAD", "#2E2F37", "#0F1015");
    let t = place(12.0, 12.0, 17.2);
    let gear = "m 22,3.9997423 -3.999742,4.0002581 h -8 V 10.999806 H 14 v 4.000259 h -3.999742 v 4.999678 L 5.9999997,24 h 4.0503843 c 0.30326,-1e-6 0.571883,-0.195269 0.66559,-0.48369 l 0.723985,-2.22828 c 0.06925,-0.213087 0.236489,-0.379833 0.449583,-0.449065 l 0.556553,-0.180868 c 0.213108,-0.06926 0.446577,-0.03248 0.627866,0.09922 l 1.894968,1.377173 c 0.245331,0.178232 0.57787,0.178229 0.823203,0 l 1.698598,-1.234547 c 0.245363,-0.178242 0.347963,-0.493948 0.254247,-0.782378 l -0.723984,-2.22828 c -0.06926,-0.213109 -0.03197,-0.446575 0.09974,-0.627866 l 0.344164,-0.473355 c 0.131697,-0.181276 0.34179,-0.288856 0.565855,-0.28887 l 2.343001,5.1e-4 c 0.303278,10e-6 0.571885,-0.19577 0.66559,-0.484207 l 0.649054,-1.996771 c 0.0937,-0.288413 -0.0089,-0.60465 -0.254247,-0.782895 L 19.538664,11.858666 C 19.357381,11.726957 19.250306,11.516889 19.250311,11.292812 V 10.70732 c 1.9e-5,-0.224072 0.107062,-0.434681 0.288353,-0.566372 L 21.711646,8.5622376 C 21.892924,8.4305313 21.999999,8.219938 22,7.9958659 Z";
    let red_light = "m 18,0 -4,4 h 4 V 8 L 22,4 V 0 Z M 6,16 2,20 v 4 h 4 l 4,-4 H 6 Z";
    let red_dark = "M 6,0 2,4 V 20 L 6,16 V 4 h 8 l 4,-4 z";
    let letter = "M 5.9999997,19.999743 H 10.000258 V 15.000065 H 14 V 10.999806 H 10.000258 V 8.0000004 h 8 V 3.9997423 H 5.9999997 Z";
    for (name, path, fill) in [("gear", gear, "#418FDE"), ("red edge", red_light, "#FF585D"), ("red side", red_dark, "#CB333B"), ("F", letter, "#FEFEFE")] {
        add(&mut d, name, &format!("<path transform=\"{t}\" d=\"{path}\" fill=\"{fill}\" fill-rule=\"evenodd\" stroke=\"{fill}\" stroke-width=\"0.06\" stroke-linejoin=\"round\"/>"), glass(0.55, 0.0, 0.3), 1.0);
    }
    darken(&mut d, None, &[]);
    plain_tinted(&mut d);
    d
}

/// Prism Launcher: the hexagon of six colours with the white cube, crisp, on a white plate.
fn prism() -> IconDoc {
    let mut d = white_doc("org.prismlauncher.PrismLauncher");
    let t = place(6.35, 6.35, 38.0);
    let facets = [
        ("m3.8292 4.8948-2.5203 4.3656c0.29104 0.5041 4.459 2.9104 5.041 2.9104v-5.8208l-2.5208-1.4552z", "#4D3F33"),
        ("m1.309 3.4396c-0.29104 0.5041-0.29104 5.3167 0 5.8208l5.041-2.9104v-2.9104h-5.041z", "#7A573B"),
        ("m6.35 0.52917c-0.58208-2e-8 -4.75 2.4063-5.041 2.9104l5.041 2.9104v-5.8208z", "#99CD61"),
        ("m6.35 0.52917-2.5208 4.3656 2.5208 1.4552 2.5203-1.4552 0.10955-3.0996c-1.1511-0.66459-2.3388-1.2661-2.6298-1.2661z", "#DF6277"),
        ("m8.9798 1.7952-2.6298 4.5548 2.5203 1.4552 2.5208-4.3656c-0.14552-0.25205-1.2601-0.97975-2.4112-1.6443z", "#FB9168"),
        ("m11.391 3.4396-5.041 2.9104 2.5203 1.4552 2.7389-1.4552c0-1.3292-0.072554-2.6584-0.21808-2.9104z", "#F3DB6C"),
        ("m6.35 6.35v2.9104h5.041c0.14552-0.25205 0.21807-1.5812 0.21808-2.9104h-5.2591z", "#7AB392"),
        ("m6.35 6.35v2.9104l2.6298 1.6443c1.1511-0.66459 2.2657-1.3923 2.4112-1.6443l-5.041-2.9104z", "#4B7CBC"),
        ("m6.35 6.35-2.5208 1.4552 2.5208 4.3656c0.29104 0 1.4787-0.60148 2.6298-1.2661l-2.6298-4.5548z", "#6F488C"),
    ];
    let hex: String = facets.iter().map(|(p, c)| format!("<path d=\"{p}\" fill=\"{c}\" stroke=\"{c}\" stroke-width=\"0.05\" stroke-linejoin=\"round\"/>")).collect();
    add(&mut d, "hexagon", &format!("<g transform=\"{t}\">{hex}</g>"), glass(0.5, 0.0, 0.3), 1.0);
    let cube = "<path d=\"m3.8299 4.8948c-0.14551 0.25205-0.14553 2.6584 0 2.9104 0.14553 0.25204 2.2292 1.4552 2.5203 1.4552v-2.9104z\" fill=\"#D6D2D2\"/>\
        <g transform=\"matrix(.88 0 0 .88 -10.906 -1.2421)\"><g transform=\"translate(13.26 2.2776)\"><path transform=\"matrix(.96975 0 0 .96975 .1921 .1921)\" d=\"m6.3498 2.9393c-0.34105 0-2.7827 1.4099-2.9532 1.7052l2.9532 5.1157 2.9538-5.1157c-0.17052-0.29535-2.6127-1.7052-2.9538-1.7052z\" fill=\"#FFFFFF\"/></g>\
        <path d=\"m16.746 6.9737 2.8639 4.9609c0.33073 0 2.6991-1.3672 2.8644-1.6536 0.16536-0.28642 0.16536-3.0209 0-3.3073l-2.8644 1.6536z\" fill=\"#DFDFDF\"/></g>";
    add(&mut d, "cube", &format!("<g transform=\"{t}\">{cube}</g>"), glass(0.3, 0.0, 0.15), 1.0);
    darken(&mut d, None, &[]);
    plain_tinted(&mut d);
    d
}

/// The desktop's icon grid: five white tiles (2 + 2 + 1) on a blue plate.
fn icons_page() -> IconDoc {
    let mut d = new_doc("preferences-desktop-icons", "#4AA8FA", "#1664D6");
    let t = place(24.0, 32.0, 9.6);
    let tiles: String = [(10.0, 10.0), (26.0, 10.0), (10.0, 26.0), (26.0, 26.0), (10.0, 42.0)].iter().map(|&(x, y): &(f32, f32)| format!("M{} {y} H{} A2.8 2.8 0 0 1 {} {} V{} A2.8 2.8 0 0 1 {} {} H{} A2.8 2.8 0 0 1 {x} {} V{} A2.8 2.8 0 0 1 {} {y} Z", x + 2.8, x + 9.2, x + 12.0, y + 2.8, y + 9.2, x + 9.2, y + 12.0, x + 2.8, y + 9.2, y + 2.8, x + 2.8)).collect::<Vec<_>>().join(" ");
    add(&mut d, "tiles", &format!("<path transform=\"{t}\" d=\"{tiles}\" fill=\"#FFFFFF\"/>"), glass(0.85, 0.05, 0.35), 0.98);
    darken(&mut d, None, &[("tiles", "#4DA3FF", 1.0)]);
    d
}

/// A smiley: a yellow plate, a paler glass face, dark eyes and a thick smile.
fn emoticons() -> IconDoc {
    let mut d = new_doc("preferences-desktop-emoticons", "#FFD94D", "#F4A81A");
    add(&mut d, "face", "<circle cx=\"256\" cy=\"256\" r=\"206\" fill=\"#FFFFFF\"/>", glass(0.9, 0.3, 0.3), 0.38);
    add(&mut d, "eyes", "<ellipse cx=\"184\" cy=\"206\" rx=\"27\" ry=\"34\" fill=\"#3A2D0F\"/><ellipse cx=\"328\" cy=\"206\" rx=\"27\" ry=\"34\" fill=\"#3A2D0F\"/>", glass(0.5, 0.0, 0.2), 0.92);
    add(&mut d, "smile", "<path d=\"M160 296 Q256 398 352 296\" fill=\"none\" stroke=\"#3A2D0F\" stroke-width=\"28\" stroke-linecap=\"round\"/>", glass(0.5, 0.0, 0.2), 0.92);
    darken(&mut d, None, &[("face", "#FFC93C", 1.0)]);
    d
}

/// A razor blade: a bright steel blade with its slots cut out, on a slate plate.
fn posterazor() -> IconDoc {
    let mut d = new_doc("PosteRazor", "#3B4252", "#14171F");
    let t = place(32.0, 32.0, 8.3);
    let blade = "M11.3 16 H52.7 A2.3 2.3 0 0 1 55 18.3 V23 H58.1 A1.9 1.9 0 0 1 60 24.9 V39.1 A1.9 1.9 0 0 1 58.1 41 H55 V45.7 A2.3 2.3 0 0 1 52.7 48 H11.3 A2.3 2.3 0 0 1 9 45.7 V41 H5.9 A1.9 1.9 0 0 1 4 39.1 V24.9 A1.9 1.9 0 0 1 5.9 23 H9 V18.3 A2.3 2.3 0 0 1 11.3 16 Z";
    add(&mut d, "blade", &format!("<path transform=\"{t}\" d=\"{blade} {POSTE_HOLE}\" fill=\"#FFFFFF\" fill-rule=\"evenodd\"/>"), glass(0.9, 0.1, 0.4), 0.96);
    darken(&mut d, None, &[("blade", "#C9CEDA", 1.0)]);
    d
}

/// Rare: the infinity loop with the controller marks, white glass on a cyan plate (cyan on navy in the dark look).
fn rare() -> IconDoc {
    let mut d = new_doc("Rare", "#3FD8FF", "#0B8EE6");
    let t = place(32.5, 31.5, 8.7);
    let loops = "M7 31.7 C7 31.7 7 20 19 20 31 20 36 43 47 43 58 43 58 31.3 58 31.3 M7 31.3 C7 31.3 7 43 19 43 31 43 36 20 47 20 58 20 58 31.7 58 31.7";
    let marks = "M14.5 31.5 H22.5 M18.5 27.5 V35.5 M47.5 27.5 v1 M43.5 31.5 h1 M50.5 31.5 h1 M47.5 34.5 v1";
    add(&mut d, "loop", &format!("<path transform=\"{t}\" d=\"{loops}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), glass(0.9, 0.2, 0.35), 0.97);
    add(&mut d, "marks", &format!("<path transform=\"{t}\" d=\"{marks}\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"3.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), glass(0.7, 0.1, 0.25), 0.95);
    darken(&mut d, Some(([0.20, 0.24, 0.36], [0.05, 0.06, 0.11])), &[("loop", "#26CBFC", 1.0), ("marks", "#26CBFC", 1.0)]);
    d
}

/// The address book ("account"): a frosted book with three white bands and a darker spine, on an amber plate.
fn account() -> IconDoc {
    let mut d = new_doc("account", "#FFD43F", "#F5A100");
    let t = place(16.0, 16.0, 14.2);
    let cover = "m27 28.5v-25c0-0.831-0.669-1.5-1.5-1.5h-19c-0.831 0-1.5 0.669-1.5 1.5v25c0 0.831 0.669 1.5 1.5 1.5h19c0.831 0 1.5-0.669 1.5-1.5z";
    add(&mut d, "cover", &format!("<path transform=\"{t}\" d=\"{cover}\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.45, 0.35), 0.5);
    add(&mut d, "bands", &format!("<path transform=\"{t}\" d=\"M5 6 H27 V10 H5 Z M5 14 H27 V18 H5 Z M5 22 H27 V26 H5 Z\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.25, 0.3), 0.93);
    add(&mut d, "spine", &format!("<path transform=\"{t}\" d=\"M23 2 H25.5 C26.331 2 27 2.669 27 3.5 V28.5 C27 29.331 26.331 30 25.5 30 H23 Z\" fill=\"#C77700\"/>"), flat(), 0.38);
    darken(&mut d, None, &[("cover", "#FFB900", 1.0), ("bands", "#FFF0C4", 0.8), ("spine", "#8A4F00", 0.6)]);
    d
}

/// The feed sign: the original's frosted orange tile (square with one big round corner) on an orange plate, the dot and two waves on it.
fn rss() -> IconDoc {
    let mut d = new_doc("RSS_feeds", "#FFA648", "#EE6E0C");
    let t = place(32.0, 32.0, 7.7);
    let tile = "m 57.9992,50.200151 c 0,-25.9996 -18.19972,-44.1993194 -44.19932,-44.1993194 -3.8999397,0 -7.7998796,3.8999399 -7.7998796,7.7998794 l 0,36.39944 c 0,3.89994 3.8999399,7.79988 7.7998796,7.79988 l 36.39944,0 c 3.89994,0 7.79988,-3.89994 7.79988,-7.79988 z";
    add(&mut d, "tile", &format!("<path transform=\"{t}\" d=\"{tile}\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.4, 0.35), 0.45);
    add(&mut d, "waves", &format!("<path transform=\"{t}\" d=\"{RSS_WAVES}\" fill=\"#FFFFFF\"/>"), glass(0.9, 0.15, 0.35), 0.97);
    darken(&mut d, None, &[("tile", "#F59335", 1.0), ("waves", "#FFFFFF", 1.0)]);
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = [games(), gmail(), notion(), monero(), freecad(), prism(), icons_page(), emoticons(), posterazor(), rare(), account(), rss()];
    if args.get(2).is_some_and(|a| a == "save") {
        for d in &docs {
            match icondoc::save_generated(d).unwrap() { true => println!("saved {}", d.name), false => eprintln!("{}: edited since, not overwritten (the new drawing is in icons-proposed/{}.memicon)", d.name, d.name) }
        }
    }
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    let bg = image::Rgba([70, 80, 100, 255]);
    // sheet 1: the default looks, five a row
    let n = 256u32;
    let mut out = image::RgbaImage::from_pixel(6 * (n + 20) + 20, 2 * (n + 20) + 20, bg);
    for (k, d) in docs.iter().enumerate() {
        let img = r.render(d, Appearance::Default, n);
        image::imageops::overlay(&mut out, &img, 20 + (k % 6) as i64 * (n as i64 + 20), 20 + (k / 6) as i64 * (n as i64 + 20));
    }
    out.save(format!("{}-default.png", args[1])).unwrap();
    // sheet 2: dark, clear, tinted light, ten a row
    let n = 128u32;
    let looks = [Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let mut out = image::RgbaImage::from_pixel(12 * (n + 12) + 12, 3 * (n + 12) + 12, bg);
    for (row, look) in looks.iter().enumerate() {
        for (k, d) in docs.iter().enumerate() {
            let img = r.render(d, *look, n);
            image::imageops::overlay(&mut out, &img, 12 + k as i64 * (n as i64 + 12), 12 + row as i64 * (n as i64 + 12));
        }
    }
    out.save(format!("{}-looks.png", args[1])).unwrap();
}
