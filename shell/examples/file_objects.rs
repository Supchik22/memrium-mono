//! File types drawn as things of their own (a scroll, a terminal, a snake, a box, a key) instead of a coloured page with a
//! mark: four ideas for each of five types. The ones the user chose (`chosen`) are the icons of the theme; `kind_icons` takes them from here.
//! `file_objects <sheet.png> [save]`: a row per type, the Default look on a light window, then the Dark look on a dark one; under
//! each picture the same one at 48, 32, 24 and 16 pixels.
use memrium_de::icondoc::{Appearance, Background, Glass, IconContext, IconDoc, Kind, Layer, Node, Props, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

pub type Part = (&'static str, String, Props);

pub fn lit(specular: f32, shadow: f32) -> Props {
    Props { glass: Glass { enabled: true, specular, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: shadow, ..Glass::default() }, ..Props::default() }
}

pub fn flat() -> Props {
    Props::default()
}

pub fn thing(name: &str, parts: Vec<Part>) -> IconDoc {
    let mut d = IconDoc::new(name);
    d.context = IconContext::MimeType;
    d.margin = 0.0;
    d.background = Variants::new(Background::default());
    for (name, body, props) in parts {
        let id = d.next_id;
        d.next_id += 1;
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>");
        d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(props) }) });
    }
    d
}

/// A gradient `g` through evenly spaced colours, downwards or across, in the coordinates of the canvas.
pub fn grad(across: bool, from: f32, to: f32, colours: &[&str]) -> String {
    let stops: String = colours.iter().enumerate().map(|(i, c)| format!("<stop offset=\"{}\" stop-color=\"{c}\"/>", i as f32 / (colours.len() - 1) as f32)).collect();
    let line = if across { format!("x1=\"{from}\" y1=\"0\" x2=\"{to}\" y2=\"0\"") } else { format!("x1=\"0\" y1=\"{from}\" x2=\"0\" y2=\"{to}\"") };
    format!("<defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" {line}>{stops}</linearGradient></defs>")
}

/// A rounded box painted downwards through `colours`.
pub fn slab(x: f32, y: f32, w: f32, h: f32, r: f32, colours: &[&str]) -> String {
    format!("{}<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{r}\" fill=\"url(#g)\"/>", grad(false, y, y + h, colours))
}

pub fn bar(x: f32, y: f32, w: f32, h: f32, colour: &str) -> String {
    format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{}\" fill=\"{colour}\"/>", h.min(w) / 2.0)
}

pub fn dot(x: f32, y: f32, r: f32, colour: &str) -> String {
    format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{colour}\"/>")
}

pub fn line(path: &str, width: f32, paint: &str) -> String {
    format!("<path d=\"{path}\" fill=\"none\" stroke=\"{paint}\" stroke-width=\"{width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>")
}

pub fn fill(path: &str, paint: &str) -> String {
    format!("<path d=\"{path}\" fill=\"{paint}\" stroke=\"{paint}\" stroke-width=\"12\" stroke-linejoin=\"round\"/>")
}

/// `>_` with its corner at (x, y), `s` high.
fn prompt(x: f32, y: f32, s: f32, width: f32, colour: &str) -> String {
    line(&format!("M{x} {y} l{} {} l{} {} M{} {} h{}", s * 0.5, s * 0.5, -s * 0.5, s * 0.5, x + s * 0.8, y + s, s * 0.75), width, colour)
}

/// Lines of a log: a coloured dot and a bar each.
fn entries(x: f32, y: f32, gap: f32, h: f32, widths: &[f32], ink: &str) -> String {
    let dots = ["#35B95B", "#35B95B", "#F2A51E", "#35B95B", "#EA4B4B"];
    widths.iter().enumerate().map(|(i, w)| { let y = y + i as f32 * gap; dot(x + h / 2.0, y + h / 2.0, h * 0.62, dots[i % 5]) + &bar(x + h * 1.9, y, *w, h, ink) }).collect()
}

fn logs() -> Vec<IconDoc> {
    let roll = ["#D9B97E", "#FFF4D8", "#F0D7A2", "#C39A58"];
    let scroll = thing("log-scroll", vec![
        ("sheet", slab(112.0, 84.0, 288.0, 344.0, 8.0, &["#E9D3A3", "#FBF0D6", "#FBF0D6", "#E3C68F"]), lit(0.2, 0.3)),
        ("lines", entries(144.0, 156.0, 47.0, 22.0, &[176.0, 128.0, 160.0, 104.0, 144.0], "#8B734A"), flat()),
        ("top", slab(64.0, 48.0, 384.0, 72.0, 36.0, &roll) + &dot(84.0, 84.0, 13.0, "#A47B3E") + &dot(428.0, 84.0, 13.0, "#A47B3E"), lit(0.4, 0.5)),
        ("bottom", slab(64.0, 392.0, 384.0, 72.0, 36.0, &roll) + &dot(84.0, 428.0, 13.0, "#A47B3E") + &dot(428.0, 428.0, 13.0, "#A47B3E"), lit(0.4, 0.5)),
    ]);
    let mut torn = String::from("M116 340 V64");
    torn += &" l20 -22 l20 22".repeat(7);
    torn += " V340 Z";
    let receipt = thing("log-printer", vec![
        ("back", slab(44.0, 268.0, 424.0, 100.0, 40.0, &["#8792A3", "#5D6878"]), lit(0.4, 0.3)),
        ("slot", bar(92.0, 300.0, 328.0, 26.0, "#20262F"), flat()),
        ("paper", grad(false, 40.0, 320.0, &["#FFFFFF", "#F3F5F8", "#C9D0DA"]) + &format!("<path d=\"{torn}\" fill=\"url(#g)\"/>"), lit(0.2, 0.4)),
        ("lines", entries(148.0, 92.0, 44.0, 20.0, &[168.0, 120.0, 150.0, 96.0, 136.0], "#8D97A6"), flat()),
        ("front", slab(44.0, 316.0, 424.0, 152.0, 44.0, &["#7B8798", "#4B5563"]), lit(0.5, 0.4)),
        ("lamp", dot(404.0, 392.0, 16.0, "#4ADE80") + &bar(100.0, 380.0, 130.0, 24.0, "#39424F"), flat()),
    ]);
    let rings: String = (0..6).map(|i| bar(64.0, 96.0 + i as f32 * 60.0, 76.0, 22.0, "url(#g)")).collect();
    let book = thing("log-book", vec![
        ("pages", slab(108.0, 60.0, 336.0, 400.0, 34.0, &["#FFFFFF", "#CDD4DE"]), lit(0.2, 0.4)),
        ("cover", slab(100.0, 48.0, 328.0, 400.0, 38.0, &["#5B7FD6", "#2E4C9E"]), lit(0.5, 0.3)),
        ("label", slab(168.0, 112.0, 216.0, 208.0, 20.0, &["#FFFFFF", "#EEF1F6"]), lit(0.2, 0.3)),
        ("lines", entries(190.0, 142.0, 44.0, 20.0, &[128.0, 92.0, 116.0, 76.0], "#8D97A6"), flat()),
        ("rings", grad(false, 90.0, 430.0, &["#F4F6F9", "#A9B2BF"]) + &rings, lit(0.6, 0.5)),
    ]);
    let bark = line("M84 206 H250 M120 246 H300 M76 292 H206 M250 300 H320 M110 338 H280", 12.0, "#6B3F1D");
    let wood = thing("log-wood", vec![
        ("trunk", grad(false, 140.0, 384.0, &["#B97A45", "#9A5F30", "#6F3F1B"]) + "<path d=\"M104 140 H380 V384 H104 C60 384 40 330 40 262 C40 194 60 140 104 140 Z\" fill=\"url(#g)\"/>", lit(0.4, 0.4)),
        ("bark", bark, Props { opacity: 0.75, ..flat() }),
        ("twig", line("M214 150 L188 92", 40.0, "#A5693A") + "<ellipse cx=\"186\" cy=\"84\" rx=\"21\" ry=\"15\" transform=\"rotate(-24 186 84)\" fill=\"#F0CB95\"/>", lit(0.3, 0.2)),
        ("end", "<ellipse cx=\"388\" cy=\"262\" rx=\"84\" ry=\"122\" fill=\"#8A5228\"/>".into(), lit(0.3, 0.3)),
        ("cut", grad(false, 156.0, 368.0, &["#FBE0B4", "#E5B878"]) + "<ellipse cx=\"388\" cy=\"262\" rx=\"70\" ry=\"107\" fill=\"url(#g)\"/>", flat()),
        ("years", [(52.0, 80.0), (34.0, 53.0), (16.0, 26.0)].iter().map(|(a, b)| format!("<ellipse cx=\"388\" cy=\"262\" rx=\"{a}\" ry=\"{b}\" fill=\"none\" stroke=\"#B97F43\" stroke-width=\"9\"/>")).collect(), flat()),
    ]);
    vec![scroll, receipt, book, wood]
}

fn shells() -> Vec<IconDoc> {
    let window = thing("sh-window", vec![
        ("window", slab(36.0, 76.0, 440.0, 360.0, 56.0, &["#3A4150", "#171B23"]), lit(0.6, 0.45)),
        ("bar", grad(false, 76.0, 152.0, &["#6B7487", "#4A5263"]) + "<path d=\"M36 152 V132 A56 56 0 0 1 92 76 H420 A56 56 0 0 1 476 132 V152 Z\" fill=\"url(#g)\"/>", flat()),
        ("lights", dot(92.0, 115.0, 17.0, "#FF5F57") + &dot(144.0, 115.0, 17.0, "#FEBC2E") + &dot(196.0, 115.0, 17.0, "#28C840"), flat()),
        ("prompt", prompt(112.0, 212.0, 136.0, 38.0, "#5FE37A"), lit(0.2, 0.2)),
    ]);
    let tube = monitor("sh-tube", ["#12382A", "#06170F"], vec![("prompt", prompt(152.0, 158.0, 112.0, 32.0, "#6BFF9A"), lit(0.0, 0.0))]);
    let key = thing("sh-key", vec![
        ("skirt", slab(44.0, 52.0, 424.0, 416.0, 84.0, &["#4E9E33", "#24601A"]), lit(0.5, 0.45)),
        ("top", slab(84.0, 64.0, 344.0, 328.0, 68.0, &["#93DE6B", "#5DBB3C"]), lit(0.5, 0.15)),
        ("prompt", prompt(158.0, 156.0, 134.0, 40.0, "#FFFFFF"), lit(0.3, 0.25)),
    ]);
    // a scallop: an arc of bumps about the hinge
    let (cx, cy, r) = (256.0f32, 412.0f32, 312.0f32);
    let at = |i: f32, r: f32| { let a = (200.0 + i * 20.0).to_radians(); (cx + a.cos() * r * 0.76, cy + a.sin() * r) };
    let mut edge = format!("M{cx} {cy}");
    let mut ribs = String::new();
    for i in 0..=7 {
        let (x, y) = at(i as f32, r);
        edge += &if i == 0 { format!(" L{x} {y}") } else { format!(" A52 52 0 0 1 {x} {y}") };
        if i > 0 && i < 7 {
            let (a, b) = (at(i as f32, r * 0.97), at(i as f32, r * 0.2));
            ribs += &format!("M{} {} L{} {} ", a.0, a.1, b.0, b.1);
        }
    }
    edge += " Z";
    let sea = thing("sh-seashell", vec![
        ("hinge", grad(false, 380.0, 460.0, &["#F59A7C", "#CF5F4C"]) + "<path d=\"M172 452 L204 372 H308 L340 452 Q256 474 172 452 Z\" fill=\"url(#g)\" stroke=\"url(#g)\" stroke-width=\"14\" stroke-linejoin=\"round\"/>", lit(0.4, 0.4)),
        ("shell", grad(false, 70.0, 430.0, &["#FFE3D0", "#FFB597", "#EE7560"]) + &format!("<path d=\"{edge}\" fill=\"url(#g)\" stroke=\"url(#g)\" stroke-width=\"16\" stroke-linejoin=\"round\"/>"), lit(0.6, 0.4)),
        ("ribs", line(&ribs, 13.0, "#D9604C"), Props { opacity: 0.6, ..flat() }),
    ]);
    vec![window, tube, key, sea]
}

/// The old monitor of the shells: what is on its screen tells which one.
fn monitor(name: &str, screen: [&str; 2], picture: Vec<Part>) -> IconDoc {
    let mut parts = vec![
        ("foot", slab(132.0, 380.0, 248.0, 84.0, 30.0, &["#A89E88", "#7F7662"]), lit(0.4, 0.4)),
        ("case", slab(40.0, 44.0, 432.0, 372.0, 72.0, &["#F6EFDF", "#CFC4AC"]), lit(0.6, 0.4)),
        ("rim", slab(80.0, 84.0, 352.0, 262.0, 56.0, &["#8F8570", "#D8CEB8"]), flat()),
        ("screen", slab(92.0, 96.0, 328.0, 238.0, 48.0, &screen), flat()),
    ];
    parts.extend(picture);
    parts.push(("glare", "<path d=\"M116 176 V148 Q116 118 148 118 H352 Q240 124 116 176 Z\" fill=\"#FFFFFF\" fill-opacity=\"0.22\"/>".into(), flat()));
    parts.push(("lamp", dot(396.0, 382.0, 13.0, "#4ADE80") + &bar(116.0, 372.0, 88.0, 18.0, "#A89E88"), flat()));
    thing(name, parts)
}

/// A screen for each shell: sh and its `>`, bash and its `$`, zsh and its `%`, and a fish.
pub fn monitors() -> Vec<IconDoc> {
    let cursor = |colour: &str| line("M300 270 H362", 32.0, colour);
    let bash = line("M238 178 C222 158 158 160 160 192 C162 226 240 206 240 242 C240 276 172 276 154 252 M199 142 V290", 25.0, "#FFC24D") + &cursor("#FFC24D");
    let zsh = line("M250 160 L158 272", 25.0, "#7CC8FF") + "<g fill=\"none\" stroke=\"#7CC8FF\" stroke-width=\"21\"><circle cx=\"168\" cy=\"174\" r=\"24\"/><circle cx=\"240\" cy=\"258\" r=\"24\"/></g>" + &cursor("#7CC8FF");
    let water = "<path d=\"M92 286 Q133 266 174 286 T256 286 T338 286 T420 286 V286 A48 48 0 0 1 372 334 H140 A48 48 0 0 1 92 286 Z\" fill=\"#0A5B78\"/>".to_string() + &dot(372.0, 178.0, 13.0, "#BDF3FF99") + &dot(392.0, 142.0, 9.0, "#BDF3FF99") + &dot(384.0, 220.0, 8.0, "#BDF3FF99");
    let fins = fill("M196 214 L128 162 Q142 214 128 266 Z", "#F2731D") + &fill("M222 162 Q262 124 300 158 Z", "#F2731D") + &fill("M236 262 Q258 292 290 268 Z", "#F2731D");
    let body = grad(false, 146.0, 282.0, &["#FFC46B", "#FF8A2B"]) + "<path d=\"M176 214 C206 134 318 130 352 214 C318 298 206 294 176 214 Z\" fill=\"url(#g)\"/><path d=\"M250 156 Q276 214 250 272\" fill=\"none\" stroke=\"#FFF1DC\" stroke-width=\"18\" stroke-linecap=\"round\"/>";
    vec![
        monitor("sh", ["#12382A", "#06170F"], vec![("prompt", prompt(152.0, 158.0, 112.0, 32.0, "#6BFF9A"), lit(0.0, 0.0))]),
        monitor("bash", ["#40301A", "#1B1207"], vec![("prompt", bash, flat())]),
        monitor("zsh", ["#1B3560", "#0A1730"], vec![("prompt", zsh, flat())]),
        monitor("fish", ["#1D8FB0", "#0B4A68"], vec![("water", water, flat()), ("fins", fins, flat()), ("fish", body, lit(0.4, 0.3)), ("eye", dot(312.0, 200.0, 15.0, "#FFFFFF") + &dot(316.0, 200.0, 8.0, EYE), flat())]),
    ]
}

const EYE: &str = "#17212E";

fn pythons() -> Vec<IconDoc> {
    // Python's own mark, a snake a layer
    let text = include_str!("../../assets/logos/python.svg");
    let d = text.split(" d=\"").nth(1).unwrap().split('"').next().unwrap();
    let split = two_snakes(d);
    let snake = |path: &str, colours: &[&str]| grad(false, 0.0, 24.0, colours) + &format!("<g transform=\"translate(28 28) scale(19)\"><path d=\"{path}\" fill=\"url(#g)\"/></g>");
    let mark = thing("py-mark", vec![
        ("blue", snake(&split.0, &["#6DB3EE", "#2F6CA8", "#2F6CA8"]), lit(0.7, 0.4)),
        ("yellow", snake(&split.1, &["#FFE37A", "#FFDA55", "#F2B21C"]), lit(0.7, 0.4)),
    ]);
    let blue = ["#74B9F2", "#2B68A6"];
    let yellow = ["#FFE680", "#F0AE17"];
    let coil = thing("py-coil", vec![
        ("low", slab(40.0, 360.0, 432.0, 108.0, 54.0, &blue), lit(0.5, 0.4)),
        ("middle", slab(76.0, 278.0, 360.0, 104.0, 52.0, &yellow), lit(0.5, 0.4)),
        ("high", slab(116.0, 200.0, 280.0, 100.0, 50.0, &blue), lit(0.5, 0.4)),
        ("tongue", line("M404 128 H440 M440 128 L462 112 M440 128 L462 144", 12.0, "#EA4B4B"), flat()),
        ("head", grad(false, 50.0, 250.0, &blue) + &line("M216 236 C160 190 176 104 250 104 H350", 100.0, "url(#g)"), lit(0.5, 0.35)),
        ("eye", dot(340.0, 88.0, 20.0, "#FFFFFF") + &dot(346.0, 88.0, 10.0, EYE), flat()),
    ]);
    let body = "M352 118 C260 40 116 84 132 178 C148 268 372 236 384 330 C394 424 240 470 128 398";
    let ess = thing("py-snake", vec![
        ("tongue", line("M392 154 L424 186 M424 186 L424 214 M424 186 L452 186", 12.0, "#EA4B4B"), flat()),
        ("body", grad(false, 50.0, 460.0, &["#74B9F2", "#3B7DBD", "#2B68A6"]) + &line(body, 96.0, "url(#g)"), lit(0.6, 0.45)),
        ("spots", format!("<path d=\"{body}\" fill=\"none\" stroke=\"#FFD84D\" stroke-width=\"30\" stroke-linecap=\"round\" stroke-dasharray=\"1 74\" stroke-dashoffset=\"-104\"/>"), flat()),
        ("eye", dot(344.0, 100.0, 19.0, "#FFFFFF") + &dot(350.0, 104.0, 10.0, EYE), flat()),
    ]);
    let code = [(150.0, 96.0, 96.0, "#3B7DBD"), (182.0, 138.0, 130.0, "#AAB4C2"), (182.0, 236.0, 84.0, "#F0AE17"), (182.0, 278.0, 140.0, "#AAB4C2"), (150.0, 404.0, 120.0, "#3B7DBD")];
    let hug = thing("py-page", vec![
        ("tail", grad(false, 330.0, 440.0, &yellow) + &line("M92 330 C70 372 92 392 130 380", 50.0, "url(#g)"), lit(0.3, 0.2)),
        ("page", slab(112.0, 40.0, 288.0, 432.0, 40.0, &["#FFFFFF", "#DFE4EB"]), lit(0.4, 0.4)),
        ("code", code.iter().map(|(x, y, w, c)| bar(*x, *y, *w, 22.0, c)).collect(), flat()),
        ("low", grad(true, 80.0, 430.0, &["#F0AE17", "#FFE680", "#F0AE17"]) + &line("M92 330 C190 392 320 372 424 312", 62.0, "url(#g)"), lit(0.5, 0.45)),
        ("high", grad(true, 80.0, 430.0, &["#2B68A6", "#6DB3EE", "#2B68A6"]) + &line("M88 214 C190 262 330 236 404 166", 68.0, "url(#g)"), lit(0.5, 0.45)),
        ("head", grad(false, 90.0, 210.0, &blue) + "<ellipse cx=\"414\" cy=\"150\" rx=\"62\" ry=\"50\" transform=\"rotate(-42 414 150)\" fill=\"url(#g)\"/>", lit(0.5, 0.3)),
        ("eyes", dot(404.0, 128.0, 14.0, "#FFFFFF") + &dot(406.0, 126.0, 7.0, EYE) + &dot(440.0, 158.0, 14.0, "#FFFFFF") + &dot(442.0, 156.0, 7.0, EYE), flat()),
    ]);
    vec![mark, coil, ess, hug]
}

/// The two snakes of the mark. The second begins with a relative move, so it is given an absolute one.
fn two_snakes(d: &str) -> (String, String) {
    let (first, second) = d.split_once("zm13.09 3.95").expect("the mark is made of two snakes");
    (format!("{first}z"), format!("M21.04 6.11{second}"))
}

fn archives() -> Vec<IconDoc> {
    let carton = thing("zip-carton", vec![
        ("left", grad(false, 150.0, 460.0, &["#D9A265", "#B87D42"]) + &fill("M66 164 L256 256 V462 L66 370 Z", "url(#g)"), lit(0.3, 0.45)),
        ("right", grad(false, 150.0, 460.0, &["#BF8649", "#94602E"]) + &fill("M446 164 L256 256 V462 L446 370 Z", "url(#g)"), lit(0.3, 0.45)),
        ("top", grad(false, 64.0, 256.0, &["#F3CD98", "#E3B276"]) + &fill("M256 70 L446 164 L256 256 L66 164 Z", "url(#g)"), lit(0.5, 0.0)),
        ("tape", "<path d=\"M140 122 L184 100 L374 193 V266 L330 288 V215 Z\" fill=\"#4EA3F2\"/><path d=\"M330 215 L374 193 V266 L330 288 Z\" fill=\"#2C7FD0\"/>".into(), lit(0.3, 0.15)),
    ]);
    let teeth: String = (0..14).map(|i| bar(84.0 + i as f32 * 25.0, if i % 2 == 0 { 156.0 } else { 172.0 }, 15.0, 28.0, "#F4F6F9")).collect();
    let pouch = thing("zip-pouch", vec![
        ("pouch", slab(40.0, 88.0, 432.0, 368.0, 84.0, &["#7CC6FB", "#2F86DE"]), lit(0.6, 0.45)),
        ("band", slab(40.0, 146.0, 432.0, 64.0, 0.0, &["#1F5FA8", "#2A74C6"]), flat()),
        ("teeth", teeth, lit(0.3, 0.2)),
        ("pull", grad(false, 140.0, 350.0, &["#FFFFFF", "#AEB7C4"]) + "<path fill-rule=\"evenodd\" d=\"M316 140 H384 Q396 140 396 152 V212 Q396 224 384 224 H378 V322 Q378 350 350 350 Q322 350 322 322 V224 H316 Q304 224 304 212 V152 Q304 140 316 140 Z M340 262 V318 Q340 330 350 330 Q360 330 360 318 V262 Q360 252 350 252 Q340 252 340 262 Z\" fill=\"url(#g)\"/>", lit(0.6, 0.5)),
    ]);
    let slabs = [(76.0, ["#FF9A8C", "#E5484D"]), (194.0, ["#FFE27A", "#F2B21C"]), (312.0, ["#8BE39A", "#2FAE55"])];
    let mut parts: Vec<Part> = slabs.iter().rev().map(|(y, c)| ("book", slab(44.0, *y, 424.0, 124.0, 34.0, c) + &bar(84.0, y + 76.0, 344.0, 14.0, "#FFFFFF66"), lit(0.5, 0.35))).collect();
    parts.push(("belt", grad(true, 206.0, 306.0, &["#4A2F1B", "#8A5A34", "#4A2F1B"]) + "<rect x=\"210\" y=\"60\" width=\"92\" height=\"392\" rx=\"16\" fill=\"url(#g)\"/>", lit(0.4, 0.45)));
    parts.push(("buckle", grad(false, 190.0, 322.0, &["#FFF1C2", "#D9A12E"]) + "<path fill-rule=\"evenodd\" d=\"M216 190 H296 Q324 190 324 218 V294 Q324 322 296 322 H216 Q188 322 188 294 V218 Q188 190 216 190 Z M226 222 V290 H286 V222 Z\" fill=\"url(#g)\"/>" + &bar(246.0, 206.0, 20.0, 92.0, "#E7B94A"), lit(0.6, 0.4)));
    let books = thing("zip-books", parts);
    let case = thing("zip-case", vec![
        ("body", slab(68.0, 160.0, 376.0, 300.0, 44.0, &["#F0974B", "#CF6A1E"]), lit(0.4, 0.45)),
        ("lid", slab(40.0, 72.0, 432.0, 120.0, 40.0, &["#FFC68A", "#F28D38"]), lit(0.6, 0.45)),
        ("handle", bar(188.0, 236.0, 136.0, 46.0, "#7E3B0C"), flat()),
        ("label", slab(156.0, 324.0, 200.0, 92.0, 18.0, &["#FFFFFF", "#F1E8DE"]) + &bar(180.0, 348.0, 152.0, 14.0, "#C9A88A") + &bar(180.0, 378.0, 100.0, 14.0, "#C9A88A"), lit(0.2, 0.2)),
    ]);
    vec![carton, pouch, books, case]
}

fn envs() -> Vec<IconDoc> {
    let gold = ["#FFE9A6", "#F4BE3C", "#C98A16"];
    // the key and its tag hang on one steel ring: half of it goes behind them, half over them
    let steel = grad(true, 170.0, 330.0, &["#8D98A8", "#F8FAFC", "#9AA5B4"]);
    let key = thing("env-key", vec![
        ("ring behind", steel.clone() + &line("M190 126 A70 70 0 0 0 302 210", 17.0, "url(#g)"), lit(0.3, 0.3)),
        ("key", grad(false, 40.0, 470.0, &gold) + "<g transform=\"rotate(24 180 150)\"><path fill-rule=\"evenodd\" d=\"M180 36 A112 112 0 0 1 214 255 V438 L180 472 L146 438 V424 L110 402 L146 376 V352 L110 330 L146 304 V255 A112 112 0 0 1 180 36 Z M180 84 A38 38 0 1 0 180.1 84 Z\" fill=\"url(#g)\" stroke=\"url(#g)\" stroke-width=\"8\" stroke-linejoin=\"round\"/></g>", lit(0.6, 0.5)),
        ("tag", grad(false, 170.0, 430.0, &["#7FE0B4", "#1F9E6C"]) + "<g transform=\"rotate(-30 302 210)\"><path fill-rule=\"evenodd\" d=\"M262 164 H342 Q376 164 376 198 V396 Q376 430 342 430 H262 Q228 430 228 396 V198 Q228 164 262 164 Z M302 188 A22 22 0 1 0 302.1 188 Z\" fill=\"url(#g)\"/>" + &bar(256.0, 290.0, 92.0, 20.0, "#FFFFFFDD") + &bar(256.0, 334.0, 62.0, 20.0, "#FFFFFFDD") + "</g>", lit(0.5, 0.5)),
        ("ring", steel + &line("M190 126 A70 70 0 0 1 302 210", 17.0, "url(#g)"), lit(0.6, 0.5)),
    ]);
    let lock = thing("env-lock", vec![
        ("shackle", grad(true, 130.0, 382.0, &["#9AA5B4", "#F6F8FB", "#9AA5B4", "#F6F8FB", "#8894A5"]) + &line("M152 260 V168 A104 104 0 0 1 360 168 V260", 52.0, "url(#g)"), lit(0.5, 0.4)),
        ("body", slab(76.0, 212.0, 360.0, 260.0, 64.0, &gold), lit(0.6, 0.45)),
        ("hole", dot(256.0, 322.0, 36.0, "#6B430A") + "<path d=\"M240 330 H272 L284 408 H228 Z\" fill=\"#6B430A\" stroke=\"#6B430A\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", flat()),
    ]);
    let tracks = [(156.0, 330.0, "#5FE37A"), (256.0, 180.0, "#FFC83D"), (356.0, 276.0, "#5AB4FF")];
    let sliders = thing("env-sliders", vec![
        ("panel", slab(40.0, 56.0, 432.0, 400.0, 84.0, &["#4B5364", "#1E232D"]), lit(0.6, 0.45)),
        ("tracks", tracks.iter().map(|(y, x, c)| bar(96.0, y - 13.0, 320.0, 26.0, "#0F1218") + &bar(96.0, y - 13.0, x - 96.0, 26.0, c)).collect(), flat()),
        ("knobs", grad(false, 116.0, 396.0, &["#FFFFFF", "#D3D9E2"]) + &tracks.iter().map(|(y, x, _)| dot(*x, *y, 38.0, "url(#g)")).collect::<String>(), lit(0.5, 0.5)),
    ]);
    let envelope = thing("env-letter", vec![
        ("back", slab(32.0, 100.0, 448.0, 324.0, 48.0, &["#F7F9FC", "#C6CFDB"]), lit(0.5, 0.45)),
        ("folds", line("M60 396 L204 268 M452 396 L308 268", 10.0, "#AEB9C8"), flat()),
        ("flap", grad(false, 100.0, 310.0, &["#FFFFFF", "#DDE4ED"]) + "<path d=\"M44 126 Q56 100 84 100 H428 Q456 100 468 126 L286 290 Q256 316 226 290 Z\" fill=\"url(#g)\"/>", lit(0.4, 0.4)),
        ("seal", grad(false, 190.0, 370.0, &["#45D08E", "#148A56"]) + "<circle cx=\"256\" cy=\"282\" r=\"86\" fill=\"url(#g)\"/>", lit(0.6, 0.45)),
        ("hole", dot(256.0, 264.0, 25.0, "#FFFFFF") + "<path d=\"M246 270 H266 L276 326 H236 Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"6\" stroke-linejoin=\"round\"/>", flat()),
    ]);
    vec![key, lock, sliders, envelope]
}

/// A sheet of `rows`: the Default look on a light window at the left, the Dark one on a dark window at the right; under each picture
/// the same one at 48, 32, 24 and 16 pixels.
pub fn sheet(r: &mut Renderer, rows: &[Vec<IconDoc>], path: &str) {
    let (cell, big, pad) = (230u32, 200u32, 40u32);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0) as u32;
    let (half, h) = (cell * columns + pad * 2, (cell + 60) * rows.len() as u32 + pad);
    let mut out = image::RgbaImage::new(half * 2, h);
    for (side, (look, bg)) in [(Appearance::Default, [248u8, 248, 250]), (Appearance::Dark, [28, 28, 31])].into_iter().enumerate() {
        let left = side as u32 * half;
        for (x, y) in (left..left + half).flat_map(|x| (0..h).map(move |y| (x, y))) {
            out.put_pixel(x, y, image::Rgba([bg[0], bg[1], bg[2], 255]));
        }
        for (j, row) in rows.iter().enumerate() {
            for (i, d) in row.iter().enumerate() {
                let (x, y) = (left + pad + i as u32 * cell, pad + j as u32 * (cell + 60));
                image::imageops::overlay(&mut out, &r.render(d, look, big), (x + 15) as i64, y as i64);
                let mut at = x + 34;
                for n in [48u32, 32, 24, 16] {
                    image::imageops::overlay(&mut out, &r.render(d, look, n), at as i64, (y + big + 8 + (48 - n) / 2) as i64);
                    at += n + 14;
                }
            }
        }
    }
    out.save(path).unwrap();
}

/// The ideas that became the icons of their types, under the names Files asks for.
pub fn chosen() -> Vec<IconDoc> {
    let pick = |row: Vec<IconDoc>, i: usize, name: &str| IconDoc { name: name.into(), ..row[i].clone() };
    vec![
        pick(logs(), 1, "text-x-log"),
        pick(monitors(), 0, "application-x-shellscript"),
        pick(monitors(), 1, "application-x-bashscript"),
        pick(monitors(), 2, "application-x-zshscript"),
        pick(monitors(), 3, "application-x-fishscript"),
        pick(pythons(), 0, "text-x-python"),
        pick(pythons(), 0, "text-x-python3"),
        pick(envs(), 0, "text-x-env"),
    ]
}

fn main() {
    let out_path = std::env::args().nth(1).expect("file_objects <sheet.png>");
    let mut r = Renderer::new();
    r.tune = load_tune();
    sheet(&mut r, &[logs(), shells(), pythons(), archives(), envs()], &out_path);
    if std::env::args().nth(2).is_some_and(|a| a == "save") {
        for d in chosen() {
            let done = memrium_de::icondoc::save_generated(&d).unwrap();
            println!("{}: {}", d.name, if done { "saved" } else { "edited since, not overwritten" });
        }
    }
}
