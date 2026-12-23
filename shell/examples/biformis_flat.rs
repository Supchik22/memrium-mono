//! Flat icon variants for Biformis (one code for the CPU and the GPU): drawn shapes with glass, no 3D objects.
//! One sheet, nothing saved: `biformis_flat <out.png> [dark]`; ONLY=1,4 N=600; SAVE=name,... writes documents.
use memrium_de::icondoc::{Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use std::f32::consts::{PI, TAU};

const CPU: &str = "#0A84FF";
const GPU: &str = "#30D158";
const WHITE: &str = "#FFFFFF";

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn doc(name: &str, (top, bottom): (u32, u32)) -> IconDoc {
    let mut d = IconDoc::new(name);
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(top), bottom: hex(bottom), glass: Glass { enabled: true, specular: 0.7, shadow_amount: 0.4, ..Glass::default() } });
    d
}

fn glass(translucency: f32) -> Glass {
    Glass { enabled: true, specular: 0.8, blur: 0.15, refraction: 0.5, translucency, shadow_amount: 0.4, bevel: 0.0, bevel_width: 0.45, ..Glass::default() }
}

/// a layer of the drawing `body` (in a 512 square), under glass
fn add(d: &mut IconDoc, name: &str, body: String, translucency: f32) {
    let id = d.fresh_id();
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>");
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props { glass: glass(translucency), ..Props::default() }) }) });
}

fn stroke(d: &str, colour: &str, w: f32) -> String {
    format!("<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{w}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>")
}

fn fill(d: &str, colour: &str) -> String {
    format!("<path d=\"{d}\" fill=\"{colour}\" fill-rule=\"evenodd\"/>")
}

fn poly_d(d: &str, colour: &str) -> String {
    format!("<path d=\"{d}\" fill=\"{colour}\" stroke=\"{colour}\" stroke-width=\"18\" stroke-linejoin=\"round\"/>")
}

fn circle(cx: f32, cy: f32, r: f32, colour: &str) -> String {
    format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{colour}\"/>")
}

fn rect(x: f32, y: f32, w: f32, h: f32, rx: f32, colour: &str) -> String {
    format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\" fill=\"{colour}\"/>")
}

/// `body` seen only left (or right) of x
fn half(body: &str, x: f32, left: bool, id: &str) -> String {
    let (x0, w) = if left { (0.0, x) } else { (x, 512.0 - x) };
    format!("<defs><clipPath id=\"{id}\"><rect x=\"{x0}\" y=\"0\" width=\"{w}\" height=\"512\"/></clipPath></defs><g clip-path=\"url(#{id})\">{body}</g>")
}

/// `body` seen only above (or below) y
fn half_y(body: &str, y: f32, top: bool, id: &str) -> String {
    let (y0, h) = if top { (0.0, y) } else { (y, 512.0 - y) };
    format!("<defs><clipPath id=\"{id}\"><rect x=\"0\" y=\"{y0}\" width=\"512\" height=\"{h}\"/></clipPath></defs><g clip-path=\"url(#{id})\">{body}</g>")
}

/// a blue to green gradient from the top left to the bottom right of the square
fn grad(id: &str) -> String {
    format!("<defs><linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"96\" y1=\"96\" x2=\"416\" y2=\"416\"><stop offset=\"0\" stop-color=\"{CPU}\"/><stop offset=\"1\" stop-color=\"{GPU}\"/></linearGradient></defs>")
}

const B: &str = "M140 76H300C384 76 420 124 420 182C420 222 400 250 368 262C412 276 436 312 436 360C436 424 388 448 316 448H140ZM214 140V230H290C326 230 344 212 344 184C344 156 326 140 290 140ZM214 292V384H300C338 384 360 366 360 338C360 310 338 292 300 292Z";

const GRAPHITE: (u32, u32) = (0x4A4C54, 0x16171B);
const PAPER: (u32, u32) = (0xFDFDFD, 0xE2E4E6);
const NIGHT: (u32, u32) = (0x2B2F66, 0x0B0C24);
const INDIGO: (u32, u32) = (0x7676FA, 0x2E2C9E);
const TEAL: (u32, u32) = (0x34C7B8, 0x0C7F84);
const ORANGE: (u32, u32) = (0xFFA83A, 0xEB5A10);
const CORAL_PLATE: (u32, u32) = (0xFF8A7A, 0xE5484D);
const VIOLET_PLATE: (u32, u32) = (0xA67CFF, 0x5B2BD6);
const SKY_PLATE: (u32, u32) = (0x6CD0FF, 0x1A84DA);
const AMBER: &str = "#FF9F0A";
const VIOLET: &str = "#8E5CF7";
const CORAL: &str = "#FF6B5E";
const SEA: &str = "#2EC4B6";
const GOLD: &str = "#FFD60A";

fn designs() -> Vec<IconDoc> {
    let mut v = Vec::new();
    // 1 two squircles over each other, blue and green
    let mut d = doc("squares", GRAPHITE);
    add(&mut d, "Blue", rect(92.0, 92.0, 220.0, 220.0, 70.0, CPU), 0.35);
    add(&mut d, "Green", rect(200.0, 200.0, 220.0, 220.0, 70.0, GPU), 0.35);
    v.push(d);
    // 2 a B, its left half blue and its right half green
    let mut d = doc("b halves", PAPER);
    add(&mut d, "B blue", half(&fill(B, CPU), 288.0, true, "l"), 0.2);
    add(&mut d, "B green", half(&fill(B, GPU), 288.0, false, "r"), 0.2);
    v.push(d);
    // 3 two halves of a round, each with a dot of the other
    let mut d = doc("halves", NIGHT);
    let t = "transform=\"translate(56 56) scale(4)\"";
    add(&mut d, "Blue", format!("<g {t}><path d=\"M50 5A45 45 0 0 0 50 95A22.5 22.5 0 0 1 50 50A22.5 22.5 0 0 0 50 5Z\" fill=\"{CPU}\"/><circle cx=\"50\" cy=\"72.5\" r=\"7\" fill=\"{CPU}\"/></g>"), 0.25);
    add(&mut d, "Green", format!("<g {t}><path d=\"M50 5A45 45 0 0 1 50 95A22.5 22.5 0 0 1 50 50A22.5 22.5 0 0 0 50 5Z M50 72.5m-7 0a7 7 0 1 0 14 0a7 7 0 1 0 -14 0Z\" fill=\"{GPU}\" fill-rule=\"evenodd\"/></g>"), 0.25);
    add(&mut d, "Green dot", format!("<g {t}><circle cx=\"50\" cy=\"27.5\" r=\"7\" fill=\"{GPU}\"/></g>"), 0.25);
    v.push(d);
    // 4 a chip, its die half blue, half green
    let mut d = doc("chip", PAPER);
    let mut pins = String::new();
    for i in 0..5 {
        let o = 176.0 + i as f32 * 40.0;
        pins += &stroke(&format!("M{o} 112V144M{o} 368V400M112 {o}H144M368 {o}H400"), "#C7CAD1", 18.0);
    }
    add(&mut d, "Pins", pins, 0.0);
    add(&mut d, "Chip", rect(140.0, 140.0, 232.0, 232.0, 40.0, "#2C2C30"), 0.0);
    add(&mut d, "Blue", rect(184.0, 184.0, 72.0, 144.0, 18.0, CPU), 0.2);
    add(&mut d, "Green", rect(256.0, 184.0, 72.0, 144.0, 18.0, GPU), 0.2);
    v.push(d);
    // 5 braces, blue and green
    let mut d = doc("braces", NIGHT);
    let brace = "M220 112C180 112 172 132 172 172V212C172 238 160 256 132 256C160 256 172 274 172 300V340C172 380 180 400 220 400";
    add(&mut d, "Left", stroke(brace, CPU, 40.0), 0.25);
    add(&mut d, "Right", format!("<g transform=\"translate(512 0) scale(-1 1)\">{}</g>", stroke(brace, GPU, 40.0)), 0.25);
    add(&mut d, "Dot", circle(256.0, 256.0, 26.0, WHITE), 0.1);
    v.push(d);
    // 6 one stem forking in two, a blue end and a green one
    let mut d = doc("fork", INDIGO);
    add(&mut d, "Stem", stroke("M256 400V300C256 240 160 220 150 140M256 300C256 240 352 220 362 140", WHITE, 34.0), 0.1);
    add(&mut d, "Root", circle(256.0, 404.0, 40.0, WHITE), 0.1);
    add(&mut d, "Blue", circle(150.0, 130.0, 52.0, CPU), 0.25);
    add(&mut d, "Green", circle(362.0, 130.0, 52.0, GPU), 0.25);
    v.push(d);
    // 7 an endless loop, half blue, half green
    let mut d = doc("loop", GRAPHITE);
    let inf = "M256 256C216 186 106 176 106 256C106 336 216 326 256 256C296 186 406 176 406 256C406 336 296 326 256 256Z";
    add(&mut d, "Blue", half(&stroke(inf, CPU, 46.0), 256.0, true, "l"), 0.25);
    add(&mut d, "Green", half(&stroke(inf, GPU, 46.0), 256.0, false, "r"), 0.25);
    v.push(d);
    // 8 two rings through each other
    let mut d = doc("rings", PAPER);
    add(&mut d, "Green", format!("<circle cx=\"308\" cy=\"256\" r=\"110\" fill=\"none\" stroke=\"{GPU}\" stroke-width=\"40\"/>"), 0.2);
    add(&mut d, "Blue", format!("<circle cx=\"204\" cy=\"256\" r=\"110\" fill=\"none\" stroke=\"{CPU}\" stroke-width=\"40\"/>"), 0.2);
    add(&mut d, "Green over", format!("<path d=\"M232 175A110 110 0 0 1 283 149\" fill=\"none\" stroke=\"{GPU}\" stroke-width=\"40\"/>"), 0.2);
    v.push(d);
    // 9 a B and its mirror back to back
    let mut d = doc("mirror b", TEAL);
    add(&mut d, "Mirrored", format!("<g transform=\"translate(256 262) scale(-0.6 0.6) translate(-140 -262)\">{}</g>", fill(B, CPU)), 0.2);
    add(&mut d, "B", format!("<g transform=\"translate(256 262) scale(0.6 0.6) translate(-140 -262)\">{}</g>", fill(B, GPU)), 0.2);
    v.push(d);
    // 10 two rounds over each other
    let mut d = doc("venn", PAPER);
    add(&mut d, "Blue", circle(200.0, 256.0, 132.0, CPU), 0.4);
    add(&mut d, "Green", circle(312.0, 256.0, 132.0, GPU), 0.4);
    v.push(d);
    // 11 a square and the same square turned
    let mut d = doc("star square", NIGHT);
    add(&mut d, "Blue", rect(146.0, 146.0, 220.0, 220.0, 36.0, CPU), 0.35);
    add(&mut d, "Green", format!("<g transform=\"rotate(45 256 256)\">{}</g>", rect(146.0, 146.0, 220.0, 220.0, 36.0, GPU)), 0.35);
    v.push(d);
    // 12 a round cut in two halves, slid apart
    let mut d = doc("split", ORANGE);
    add(&mut d, "Blue", fill("M244 104A152 152 0 0 0 244 408Z", CPU), 0.2);
    add(&mut d, "Green", fill("M268 104A152 152 0 0 1 268 408Z", GPU), 0.2);
    v.push(d);
    // 13 a code tag, < blue, > green
    let mut d = doc("tag", GRAPHITE);
    add(&mut d, "Left", stroke("M190 166L106 256L190 346", CPU, 42.0), 0.25);
    add(&mut d, "Right", stroke("M322 166L406 256L322 346", GPU, 42.0), 0.25);
    add(&mut d, "Slash", stroke("M288 136L224 376", WHITE, 36.0), 0.1);
    v.push(d);
    // 14 a white B on a blue to green tile
    let mut d = doc("tile b", PAPER);
    add(&mut d, "Tile", format!("{}<rect x=\"96\" y=\"96\" width=\"320\" height=\"320\" rx=\"96\" fill=\"url(#g)\"/>", grad("g")), 0.2);
    add(&mut d, "B", format!("<g transform=\"translate(256 256) scale(0.55) translate(-288 -262)\">{}</g>", fill(B, WHITE)), 0.05);
    v.push(d);
    // 15 a capsule, half blue, half green
    let mut d = doc("capsule", PAPER);
    let pill = rect(180.0, 92.0, 152.0, 328.0, 76.0, CPU);
    add(&mut d, "Blue", format!("<g transform=\"rotate(45 256 256)\">{}</g>", half_y(&pill, 256.0, true, "t")), 0.2);
    add(&mut d, "Green", format!("<g transform=\"rotate(45 256 256)\">{}</g>", half_y(&pill.replace(CPU, GPU), 256.0, false, "b")), 0.2);
    v.push(d);
    // 16 a lightning bolt, half and half
    let mut d = doc("bolt", NIGHT);
    let bolt = "M296 64L128 292H244L212 448L384 212H268Z";
    add(&mut d, "Blue", half(&fill(bolt, CPU), 256.0, true, "l"), 0.2);
    add(&mut d, "Green", half(&fill(bolt, GPU), 256.0, false, "r"), 0.2);
    v.push(d);
    // 17 two layers, one over the other
    let mut d = doc("layers", PAPER);
    add(&mut d, "Green", fill("M256 236L416 316L256 396L96 316Z", GPU), 0.25);
    add(&mut d, "Blue", fill("M256 116L416 196L256 276L96 196Z", CPU), 0.25);
    v.push(d);
    // 18 two chevrons, onwards
    let mut d = doc("chevrons", NIGHT);
    add(&mut d, "Blue", stroke("M132 148L240 256L132 364", CPU, 50.0), 0.25);
    add(&mut d, "Green", stroke("M272 148L380 256L272 364", GPU, 50.0), 0.25);
    v.push(d);
    // 19 a hexagon in two halves
    let mut d = doc("hexagon", GRAPHITE);
    add(&mut d, "Blue", fill("M248 84L101 169V343L248 428Z", CPU), 0.25);
    add(&mut d, "Green", fill("M264 84L411 169V343L264 428Z", GPU), 0.25);
    v.push(d);
    // 20 a leaf, its two halves
    let mut d = doc("leaf", PAPER);
    let leaf = "M256 72C396 156 396 356 256 440C116 356 116 156 256 72Z";
    add(&mut d, "Blue", format!("<g transform=\"rotate(45 256 256)\">{}</g>", half(&fill(leaf, CPU), 250.0, true, "l")), 0.25);
    add(&mut d, "Green", format!("<g transform=\"rotate(45 256 256)\">{}</g>", half(&fill(leaf, GPU), 262.0, false, "r")), 0.25);
    v.push(d);
    // 21 a grid of dots, many at once: half blue, half green
    let mut d = doc("dots", NIGHT);
    let dots = |cols: [usize; 2], c: &str| (0..4).flat_map(|row| cols.map(|col| circle(148.0 + col as f32 * 72.0, 148.0 + row as f32 * 72.0, 25.0, c))).collect::<String>();
    add(&mut d, "Blue", dots([0, 1], CPU), 0.2);
    add(&mut d, "Green", dots([2, 3], GPU), 0.2);
    v.push(d);
    // 22 two corners making one square
    let mut d = doc("corners", ORANGE);
    add(&mut d, "Blue", fill("M112 212H196V316H300V400H112Z", CPU), 0.0);
    add(&mut d, "Green", fill("M400 300H316V196H212V112H400Z", GPU), 0.0);
    v.push(d);
    // 23 two rounds bound together
    let mut d = doc("bond", INDIGO);
    add(&mut d, "Bond", stroke("M170 342L342 170", WHITE, 30.0), 0.1);
    add(&mut d, "Blue", circle(160.0, 352.0, 74.0, CPU), 0.25);
    add(&mut d, "Green", circle(352.0, 160.0, 74.0, GPU), 0.25);
    v.push(d);
    // 24 a B going from blue to green
    let mut d = doc("gradient b", NIGHT);
    add(&mut d, "B", format!("{}<g transform=\"translate(256 256) scale(0.82) translate(-288 -262)\">{}</g>", grad("g"), fill(B, "url(#g)")), 0.2);
    v.push(d);
    // 25 a round whose shadow is a square
    let mut d = doc("shadow", PAPER);
    add(&mut d, "Shadow", format!("<rect x=\"206\" y=\"226\" width=\"210\" height=\"210\" rx=\"26\" fill=\"{VIOLET}\" fill-opacity=\"0.35\"/>"), 0.0);
    add(&mut d, "Round", circle(216.0, 216.0, 118.0, AMBER), 0.15);
    v.push(d);
    // 26 a square and a circle in one shape
    let mut d = doc("square round", CORAL_PLATE);
    add(&mut d, "Shape", fill("M256 112A144 144 0 0 1 256 400H112V112Z", WHITE), 0.1);
    v.push(d);
    // 27 a B with a square bowl over a round one
    let mut d = doc("two bowls b", VIOLET_PLATE);
    let b2 = "M140 76H380V248H316C392 248 436 296 436 350C436 410 388 448 316 448H140ZM214 140H316V196H214ZM214 300H300C334 300 358 320 358 346C358 372 334 392 300 392H214Z";
    add(&mut d, "B", format!("<g transform=\"translate(256 256) scale(0.82) translate(-288 -262)\">{}</g>", fill(b2, WHITE)), 0.1);
    v.push(d);
    // 28 a prism: one beam in, two out
    let mut d = doc("prism", NIGHT);
    add(&mut d, "Beam", stroke("M64 316L212 244", WHITE, 16.0), 0.0);
    add(&mut d, "Out", stroke("M312 238L452 176", AMBER, 18.0) + &stroke("M318 262L452 300", VIOLET, 18.0), 0.1);
    add(&mut d, "Prism", poly_d("M256 104L384 344H128Z", WHITE), 0.55);
    v.push(d);
    // 29 a sprout of two leaves
    let mut d = doc("sprout", PAPER);
    add(&mut d, "Stem", stroke("M256 430V262", "#2C2C30", 22.0), 0.0);
    add(&mut d, "Left", fill("M256 266C196 266 146 232 128 150C200 140 250 186 256 266Z", CORAL), 0.2);
    add(&mut d, "Right", fill("M256 266C316 266 366 232 384 150C312 140 262 186 256 266Z", SEA), 0.2);
    v.push(d);
    // 30 one round filled, its twin drawn
    let mut d = doc("fill and line", PAPER);
    add(&mut d, "Filled", circle(204.0, 256.0, 118.0, VIOLET), 0.2);
    add(&mut d, "Line", format!("<circle cx=\"308\" cy=\"256\" r=\"112\" fill=\"none\" stroke=\"{AMBER}\" stroke-width=\"30\"/>"), 0.2);
    v.push(d);
    // 31 a peak and its reflection
    let mut d = doc("reflection", NIGHT);
    add(&mut d, "Peak", fill("M256 104L388 290H124Z", AMBER), 0.1);
    add(&mut d, "Water", stroke("M100 306H412", WHITE, 8.0), 0.0);
    add(&mut d, "Reflection", fill("M124 322H388L256 446Z", SEA), 0.45);
    v.push(d);
    // 32 one start, a smooth wave and a square one
    let mut d = doc("waves", GRAPHITE);
    let sine: String = (0..=52).map(|i| { let x = 150.0 + i as f32 * 5.0; let y = 176.0 - 40.0 * ((x - 150.0) / 260.0 * TAU * 1.5).sin(); format!("{}{x} {y}", if i == 0 { "M" } else { "L" }) }).collect();
    add(&mut d, "Smooth", stroke(&format!("M104 256{}", sine.replacen('M', "L", 1)), CORAL, 26.0), 0.15);
    add(&mut d, "Square", stroke("M104 256L150 336V296H215V376H280V296H345V376H410", SEA, 26.0), 0.15);
    add(&mut d, "Start", circle(104.0, 256.0, 30.0, WHITE), 0.1);
    v.push(d);
    // 33 a square turning into a circle
    let mut d = doc("morph", NIGHT);
    add(&mut d, "Square", rect(66.0, 204.0, 108.0, 108.0, 8.0, AMBER), 0.15);
    add(&mut d, "Between", rect(202.0, 204.0, 108.0, 108.0, 34.0, CORAL), 0.15);
    add(&mut d, "Circle", circle(392.0, 258.0, 54.0, VIOLET), 0.15);
    v.push(d);
    // 34 a B, half filled, half drawn
    let mut d = doc("drawn b", TEAL);
    let bt = "transform=\"translate(256 256) scale(0.78) translate(-288 -262)\"";
    add(&mut d, "Filled", half(&format!("<g {bt}>{}</g>", fill(B, WHITE)), 282.0, true, "l"), 0.05);
    add(&mut d, "Drawn", half(&format!("<g {bt}><path d=\"{B}\" fill=\"none\" stroke=\"{WHITE}\" stroke-width=\"18\" stroke-linejoin=\"round\"/></g>"), 282.0, false, "r"), 0.05);
    v.push(d);
    // 35 a full moon and a crescent
    let mut d = doc("moons", NIGHT);
    add(&mut d, "Full", circle(188.0, 256.0, 108.0, WHITE), 0.2);
    add(&mut d, "Crescent", fill("M332 148A108 108 0 0 1 332 364A62 108 0 0 0 332 148Z", GOLD), 0.15);
    v.push(d);
    // 36 a cut gem, warm on one side, cool on the other
    let mut d = doc("gem", GRAPHITE);
    add(&mut d, "Left", fill("M176 144H256V404L108 216Z", AMBER), 0.2);
    add(&mut d, "Right", fill("M256 144H336L404 216L256 404Z", VIOLET), 0.2);
    add(&mut d, "Facets", stroke("M108 216H404M176 144L216 216L256 144L296 216L336 144M216 216L256 404L296 216", WHITE, 6.0), 0.0);
    v.push(d);
    // 37 one coin seen face on and edge on
    let mut d = doc("coins", INDIGO);
    add(&mut d, "Face", circle(200.0, 256.0, 118.0, GOLD) + &format!("<circle cx=\"200\" cy=\"256\" r=\"86\" fill=\"none\" stroke=\"#E0A800\" stroke-width=\"10\"/>"), 0.1);
    add(&mut d, "Edge", rect(356.0, 138.0, 52.0, 236.0, 26.0, "#E0A800"), 0.1);
    v.push(d);
    // 38 a cube and the square it is drawn from
    let mut d = doc("cube square", PAPER);
    let ct = "transform=\"translate(178 300) scale(0.9)\"";
    add(&mut d, "Cube", format!("<g {ct}>{}{}{}</g>", fill("M-96 -96L0 -144L96 -96L0 -48Z", "#FFC266"), fill("M-96 -96L0 -48V60L-96 12Z", AMBER), fill("M0 -48L96 -96V12L0 60Z", "#D9790A")), 0.05);
    add(&mut d, "Square", rect(306.0, 200.0, 126.0, 126.0, 18.0, VIOLET), 0.15);
    v.push(d);
    // 39 two triangles meeting at their tips
    let mut d = doc("hourglass", GRAPHITE);
    add(&mut d, "Top", fill("M136 112H376L256 252Z", CORAL), 0.2);
    add(&mut d, "Bottom", fill("M256 260L376 400H136Z", SEA), 0.2);
    v.push(d);
    // 40 two coloured squares, one turned into a diamond over the other
    let mut d = doc("square diamond", CORAL_PLATE);
    add(&mut d, "Square", rect(150.0, 150.0, 212.0, 212.0, 30.0, WHITE), 0.1);
    add(&mut d, "Diamond", format!("<g transform=\"rotate(45 256 256)\">{}</g>", rect(196.0, 196.0, 120.0, 120.0, 20.0, "#7A1F2B")), 0.1);
    v.push(d);
    // 41 two links of a chain
    let mut d = doc("links", PAPER);
    let link = |x: f32, y: f32, c: &str| format!("<rect x=\"{x}\" y=\"{y}\" width=\"200\" height=\"128\" rx=\"64\" fill=\"none\" stroke=\"{c}\" stroke-width=\"36\"/>");
    add(&mut d, "Violet", link(208.0, 208.0, VIOLET), 0.15);
    add(&mut d, "Amber", link(104.0, 176.0, AMBER), 0.15);
    add(&mut d, "Violet over", format!("<path d=\"M272 208H318\" stroke=\"{VIOLET}\" stroke-width=\"36\"/>"), 0.15);
    v.push(d);
    // 42 a square loop and a round one, touching
    let mut d = doc("square and ring", GRAPHITE);
    add(&mut d, "Square", format!("<rect x=\"104\" y=\"180\" width=\"150\" height=\"150\" rx=\"22\" fill=\"none\" stroke=\"{AMBER}\" stroke-width=\"34\"/>"), 0.15);
    add(&mut d, "Ring", format!("<circle cx=\"334\" cy=\"255\" r=\"76\" fill=\"none\" stroke=\"{VIOLET}\" stroke-width=\"34\"/>"), 0.15);
    v.push(d);
    // 43 a cylinder: square from the side, round from above
    let mut d = doc("cylinder", NIGHT);
    add(&mut d, "Side", fill("M156 176V348A100 36 0 0 0 356 348V176Z", AMBER), 0.1);
    add(&mut d, "Top", format!("<ellipse cx=\"256\" cy=\"176\" rx=\"100\" ry=\"36\" fill=\"{VIOLET}\"/>"), 0.1);
    v.push(d);
    // 44 a butterfly of two colours
    let mut d = doc("butterfly", PAPER);
    let wing = "M250 250C200 120 90 110 96 190C100 250 160 270 220 266C150 290 140 360 190 380C230 396 248 330 250 280Z";
    add(&mut d, "Left", fill(wing, CORAL), 0.2);
    add(&mut d, "Right", format!("<g transform=\"translate(512 0) scale(-1 1)\">{}</g>", fill(wing, SEA)), 0.2);
    add(&mut d, "Body", stroke("M256 196V352", "#2C2C30", 18.0), 0.0);
    v.push(d);
    // 45 a nucleus with two orbits
    let mut d = doc("atom", NIGHT);
    let orbit = |deg: f32, c: &str| format!("<ellipse cx=\"256\" cy=\"256\" rx=\"176\" ry=\"64\" fill=\"none\" stroke=\"{c}\" stroke-width=\"22\" transform=\"rotate({deg} 256 256)\"/>");
    add(&mut d, "Amber", orbit(30.0, AMBER), 0.15);
    add(&mut d, "Violet", orbit(-30.0, VIOLET), 0.15);
    add(&mut d, "Nucleus", circle(256.0, 256.0, 36.0, WHITE), 0.1);
    v.push(d);
    // 46 two arrows going round each other
    let mut d = doc("sync", GRAPHITE);
    add(&mut d, "Top", stroke("M130 236A126 126 0 0 1 382 236M350 206L382 244L414 206", AMBER, 30.0), 0.15);
    add(&mut d, "Bottom", stroke("M382 276A126 126 0 0 1 130 276M98 306L130 268L162 306", VIOLET, 30.0), 0.15);
    v.push(d);
    // 47 day and night in one round
    let mut d = doc("day night", SKY_PLATE);
    let rays: String = (0..7).map(|k| { let a = (110.0 + k as f32 * 23.3f32).to_radians(); format!("M{} {}L{} {}", 256.0 + 150.0 * a.cos(), 256.0 - 150.0 * a.sin(), 256.0 + 188.0 * a.cos(), 256.0 - 188.0 * a.sin()) }).collect();
    add(&mut d, "Rays", stroke(&rays, GOLD, 18.0), 0.1);
    add(&mut d, "Day", fill("M256 132A124 124 0 0 0 256 380Z", GOLD), 0.1);
    add(&mut d, "Night", fill("M256 132A124 124 0 0 1 256 380Z", "#1C2A5A"), 0.1);
    add(&mut d, "Stars", circle(300.0, 210.0, 9.0, WHITE) + &circle(330.0, 290.0, 6.0, WHITE) + &circle(290.0, 320.0, 5.0, WHITE), 0.0);
    v.push(d);
    // 48 a spiral of two arms
    let mut d = doc("spiral", NIGHT);
    let arm = |o: f32| -> String { (0..=90).map(|i| { let t = i as f32 / 90.0 * 2.3 * PI; let r = 16.0 + 26.0 * t; format!("{}{} {}", if i == 0 { "M" } else { "L" }, 256.0 + r * (t + o).cos(), 256.0 + r * (t + o).sin()) }).collect() };
    add(&mut d, "Amber", stroke(&arm(0.0), AMBER, 28.0), 0.15);
    add(&mut d, "Violet", stroke(&arm(PI), VIOLET, 28.0), 0.15);
    v.push(d);
    // 49 a domino: a round on one half, a square on the other
    let mut d = doc("domino", GRAPHITE);
    add(&mut d, "Tile", rect(176.0, 80.0, 160.0, 352.0, 36.0, WHITE), 0.05);
    add(&mut d, "Marks", stroke("M200 256H312", "#C7CAD1", 8.0) + &circle(256.0, 168.0, 46.0, CORAL) + &rect(210.0, 298.0, 92.0, 92.0, 12.0, SEA), 0.05);
    v.push(d);
    // 50 four tiles of two colours
    let mut d = doc("tiles", PAPER);
    add(&mut d, "Amber", rect(124.0, 124.0, 124.0, 124.0, 30.0, AMBER) + &rect(264.0, 264.0, 124.0, 124.0, 30.0, AMBER), 0.15);
    add(&mut d, "Violet", rect(264.0, 124.0, 124.0, 124.0, 30.0, VIOLET) + &rect(124.0, 264.0, 124.0, 124.0, 30.0, VIOLET), 0.15);
    v.push(d);
    // 51 a gear on one side, a smooth wheel on the other
    let mut d = doc("gear", VIOLET_PLATE);
    add(&mut d, "Wheel", fill(&gear_d(), WHITE), 0.1);
    v.push(d);
    // 52 a flower of petals of two colours
    let mut d = doc("flower", PAPER);
    let petals = |odd: usize, c: &str| (0..8).filter(|k| k % 2 == odd).map(|k| format!("<ellipse cx=\"256\" cy=\"156\" rx=\"44\" ry=\"92\" fill=\"{c}\" transform=\"rotate({} 256 256)\"/>", k * 45)).collect::<String>();
    add(&mut d, "Coral", petals(0, CORAL), 0.2);
    add(&mut d, "Violet", petals(1, VIOLET), 0.2);
    add(&mut d, "Middle", circle(256.0, 256.0, 44.0, GOLD), 0.1);
    v.push(d);
    // 53 a round inside a square
    let mut d = doc("nested", NIGHT);
    add(&mut d, "Square", format!("<rect x=\"110\" y=\"110\" width=\"292\" height=\"292\" rx=\"40\" fill=\"none\" stroke=\"{AMBER}\" stroke-width=\"26\"/>"), 0.15);
    add(&mut d, "Ring", format!("<circle cx=\"256\" cy=\"256\" r=\"100\" fill=\"none\" stroke=\"{VIOLET}\" stroke-width=\"26\"/>"), 0.15);
    add(&mut d, "Dot", circle(256.0, 256.0, 36.0, WHITE), 0.1);
    v.push(d);
    // 54 a B of pixels
    let mut d = doc("pixel b", PAPER);
    add(&mut d, "Pixels", pixel_b(&[AMBER, "#F58A2E", CORAL, "#B66AD6", VIOLET]), 0.1);
    v.push(d);
    // 55 a round, pixels on one side, smooth on the other
    let mut d = doc("pixel round", NIGHT);
    add(&mut d, "Pixels", pixel_half(AMBER), 0.1);
    add(&mut d, "Smooth", fill("M262 76A180 180 0 0 1 262 436Z", VIOLET), 0.15);
    v.push(d);
    // 56 a ball, drawn as wires on one side, solid on the other
    let mut d = doc("wire ball", GRAPHITE);
    add(&mut d, "Wires", half(&wires(WHITE), 256.0, true, "l"), 0.05);
    add(&mut d, "Solid", fill("M256 101A155 155 0 0 1 256 411Z", SEA), 0.15);
    v.push(d);
    v
}

/// a wheel with teeth on its left half and smooth on its right, a hole in the middle
fn gear_d() -> String {
    let rim: String = (0..=360).map(|k| { let a = (k as f32).to_radians(); let r = if a.cos() < 0.0 { if (a * 16.0).sin() > 0.0 { 168.0 } else { 136.0 } } else { 152.0 }; format!("{}{} {}", if k == 0 { "M" } else { "L" }, 256.0 + r * a.cos(), 256.0 + r * a.sin()) }).collect();
    format!("{rim}ZM256 206A50 50 0 1 0 256.1 206Z")
}

/// a B of 5 by 7 pixels, coloured by column
fn pixel_b(hues: &[&str; 5]) -> String {
    let bits = ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."];
    bits.iter().enumerate().flat_map(|(row, line)| line.chars().enumerate().filter(|(_, c)| *c == '#').map(move |(col, _)| rect(129.0 + col as f32 * 52.0, 77.0 + row as f32 * 52.0, 46.0, 46.0, 10.0, hues[col]))).collect()
}

/// the left half of a round as pixels
fn pixel_half(c: &str) -> String {
    let mut cells = String::new();
    for i in 0..5 {
        for j in 0..10 {
            let (x, y) = (256.0 - 36.0 * (i + 1) as f32, 76.0 + 36.0 * j as f32);
            if ((x + 18.0 - 256.0).powi(2) + (y + 18.0 - 256.0).powi(2)).sqrt() < 152.0 {
                cells += &rect(x + 2.0, y + 2.0, 32.0, 32.0, 6.0, c);
            }
        }
    }
    cells
}

/// a ball drawn as its wires
fn wires(c: &str) -> String {
    format!("<g fill=\"none\" stroke=\"{c}\" stroke-width=\"10\"><circle cx=\"256\" cy=\"256\" r=\"150\"/><ellipse cx=\"256\" cy=\"256\" rx=\"75\" ry=\"150\"/><path d=\"M106 256H406M126 181H386M126 331H386\"/></g>")
}

/// a gradient from `a` at the top left to `b` at the bottom right
fn grad2(id: &str, a: &str, b: &str) -> String {
    format!("<defs><linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"96\" y1=\"96\" x2=\"416\" y2=\"416\"><stop offset=\"0\" stop-color=\"{a}\"/><stop offset=\"1\" stop-color=\"{b}\"/></linearGradient></defs>")
}

const MOTIFS: usize = 16;

/// motif `k` drawn in the colours `a`, `b` and the neutral `ink`
fn motif(d: &mut IconDoc, k: usize, a: &str, b: &str, ink: &str) {
    let bt = "transform=\"translate(256 256) scale(0.78) translate(-288 -262)\"";
    match k {
        0 => {
            add(d, "A", half(&fill(B, a), 288.0, true, "l"), 0.2);
            add(d, "B", half(&fill(B, b), 288.0, false, "r"), 0.2);
        }
        1 => {
            let pins: String = (0..5).map(|i| { let o = 176.0 + i as f32 * 40.0; stroke(&format!("M{o} 112V144M{o} 368V400M112 {o}H144M368 {o}H400"), "#C7CAD1", 18.0) }).collect();
            add(d, "Pins", pins, 0.0);
            add(d, "Chip", rect(140.0, 140.0, 232.0, 232.0, 40.0, "#2C2C30"), 0.0);
            add(d, "A", rect(184.0, 184.0, 72.0, 144.0, 18.0, a), 0.2);
            add(d, "B", rect(256.0, 184.0, 72.0, 144.0, 18.0, b), 0.2);
        }
        2 => {
            add(d, "A", stroke("M190 166L106 256L190 346", a, 42.0), 0.25);
            add(d, "B", stroke("M322 166L406 256L322 346", b, 42.0), 0.25);
            add(d, "Slash", stroke("M288 136L224 376", ink, 36.0), 0.1);
        }
        3 => {
            add(d, "Tile", format!("{}<rect x=\"96\" y=\"96\" width=\"320\" height=\"320\" rx=\"96\" fill=\"url(#g)\"/>", grad2("g", a, b)), 0.2);
            add(d, "B", format!("<g transform=\"translate(256 256) scale(0.55) translate(-288 -262)\">{}</g>", fill(B, "#FFFFFF")), 0.05);
        }
        4 => {
            let bolt = "M296 64L128 292H244L212 448L384 212H268Z";
            add(d, "A", half(&fill(bolt, a), 256.0, true, "l"), 0.2);
            add(d, "B", half(&fill(bolt, b), 256.0, false, "r"), 0.2);
        }
        5 => {
            let dots = |cols: [usize; 2], c: &str| (0..4).flat_map(|row| cols.map(|col| circle(148.0 + col as f32 * 72.0, 148.0 + row as f32 * 72.0, 25.0, c))).collect::<String>();
            add(d, "A", dots([0, 1], a), 0.2);
            add(d, "B", dots([2, 3], b), 0.2);
        }
        6 => {
            add(d, "A", half(&fill("M256 112A144 144 0 0 1 256 400H112V112Z", a), 256.0, true, "l"), 0.1);
            add(d, "B", half(&fill("M256 112A144 144 0 0 1 256 400H112V112Z", b), 256.0, false, "r"), 0.1);
        }
        7 => {
            let sine: String = (0..=52).map(|i| { let x = 150.0 + i as f32 * 5.0; let y = 176.0 - 40.0 * ((x - 150.0) / 260.0 * TAU * 1.5).sin(); format!("L{x} {y}") }).collect();
            add(d, "A", stroke(&format!("M104 256{sine}"), a, 26.0), 0.15);
            add(d, "B", stroke("M104 256L150 336V296H215V376H280V296H345V376H410", b, 26.0), 0.15);
            add(d, "Start", circle(104.0, 256.0, 30.0, ink), 0.1);
        }
        8 => {
            add(d, "Face", circle(200.0, 256.0, 118.0, a) + &format!("<circle cx=\"200\" cy=\"256\" r=\"86\" fill=\"none\" stroke=\"{b}\" stroke-width=\"10\"/>"), 0.1);
            add(d, "Edge", rect(356.0, 138.0, 52.0, 236.0, 26.0, b), 0.1);
        }
        9 => add(d, "Pixels", pixel_b(&[a, a, b, b, b]), 0.1),
        10 => {
            add(d, "Pixels", pixel_half(a), 0.1);
            add(d, "Smooth", fill("M262 76A180 180 0 0 1 262 436Z", b), 0.15);
        }
        11 => {
            add(d, "Wheel", half(&fill(&gear_d(), a), 256.0, true, "l"), 0.1);
            add(d, "Smooth", half(&fill(&gear_d(), b), 256.0, false, "r"), 0.1);
        }
        12 => {
            add(d, "Wires", half(&wires(a), 256.0, true, "l"), 0.05);
            add(d, "Solid", fill("M256 101A155 155 0 0 1 256 411Z", b), 0.15);
        }
        13 => {
            add(d, "A", stroke("M130 236A126 126 0 0 1 382 236M350 206L382 244L414 206", a, 30.0), 0.15);
            add(d, "B", stroke("M382 276A126 126 0 0 1 130 276M98 306L130 268L162 306", b, 30.0), 0.15);
        }
        14 => {
            add(d, "A", fill("M248 84L101 169V343L248 428Z", a), 0.25);
            add(d, "B", fill("M264 84L411 169V343L264 428Z", b), 0.25);
        }
        _ => {
            add(d, "Filled", half(&format!("<g {bt}>{}</g>", fill(B, a)), 282.0, true, "l"), 0.05);
            add(d, "Drawn", half(&format!("<g {bt}><path d=\"{B}\" fill=\"none\" stroke=\"{b}\" stroke-width=\"18\" stroke-linejoin=\"round\"/></g>"), 282.0, false, "r"), 0.05);
        }
    }
}

/// every motif in every palette: a row of a motif, a column of a palette
fn pack(part: usize) -> Vec<IconDoc> {
    let palettes: [(&str, &str, (u32, u32), &str); 8] = [
        (CPU, GPU, GRAPHITE, "#FFFFFF"),
        (AMBER, VIOLET, PAPER, "#2C2C30"),
        (CORAL, SEA, NIGHT, "#FFFFFF"),
        (GOLD, "#FFFFFF", INDIGO, "#FFFFFF"),
        ("#FFFFFF", "#FFD0C9", CORAL_PLATE, "#FFFFFF"),
        (VIOLET, "#FF6FB5", PAPER, "#2C2C30"),
        ("#FFFFFF", "#7FE3D6", TEAL, "#FFFFFF"),
        ("#1C1C1E", "#FFFFFF", (0xFFD84A, 0xEE940E), "#1C1C1E"),
    ];
    let half = MOTIFS / 2;
    let mut v = Vec::new();
    for k in part * half..(part + 1) * half {
        for (i, (a, b, plate, ink)) in palettes.iter().enumerate() {
            let mut d = doc(&format!("pack {} {}", k + 1, i + 1), *plate);
            motif(&mut d, k, a, b, ink);
            v.push(d);
        }
    }
    v
}

/// a layer with its own glass
fn add_g(d: &mut IconDoc, name: &str, body: String, g: Glass) {
    let id = d.fresh_id();
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>");
    d.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props { glass: g, ..Props::default() }) }) });
}

/// the left half of a round of radius `r` as square cells of `cell` with `gap` between, corners `rx`; `fade`: paler away
/// from the middle
fn cells(c: &str, r: f32, cell: f32, gap: f32, rx: f32, fade: bool) -> String {
    let step = cell + gap;
    let mut out = String::new();
    let n = (r / step).ceil() as i32 + 1;
    for i in 0..n {
        for j in -n..n {
            let x = 256.0 - gap / 2.0 - step * (i + 1) as f32 + gap;
            let y = 256.0 + step * j as f32 + gap / 2.0;
            let (cx, cy) = (x + cell / 2.0, y + cell / 2.0);
            if ((cx - 256.0).powi(2) + (cy - 256.0).powi(2)).sqrt() < r {
                let o = if fade { 1.0 - 0.75 * (256.0 - cx) / r } else { 1.0 };
                out += &format!("<rect x=\"{x}\" y=\"{y}\" width=\"{cell}\" height=\"{cell}\" rx=\"{rx}\" fill=\"{c}\" fill-opacity=\"{o:.2}\"/>");
            }
        }
    }
    out
}

/// `a` mixed towards `b` by t (both "#RRGGBB")
fn mix(a: &str, b: &str, t: f32) -> String {
    let p = |c: &str, k: usize| u8::from_str_radix(&c[1 + 2 * k..3 + 2 * k], 16).unwrap() as f32;
    format!("#{:02X}{:02X}{:02X}", (p(a, 0) * (1.0 - t) + p(b, 0) * t) as u8, (p(a, 1) * (1.0 - t) + p(b, 1) * t) as u8, (p(a, 2) * (1.0 - t) + p(b, 2) * t) as u8)
}

/// The left half of a round of radius `r` as pixels of `step`, drawn as ONE shape (so the glass rims only its outline,
/// not every pixel): each pixel's colour from `paint(column, row)`, the lines between them in `line` (none if 0 wide).
fn pixels_one(r: f32, step: f32, paint: &dyn Fn(i32, i32) -> String, line: &str, line_w: f32) -> String {
    let n = (r / step).ceil() as i32 + 1;
    let mut fills = String::new();
    let mut lines = String::new();
    for i in 0..n {
        for j in -n..n {
            let (x, y) = (256.0 - step * (i + 1) as f32, 256.0 + step * j as f32);
            if ((x + step / 2.0 - 256.0).powi(2) + (y + step / 2.0 - 256.0).powi(2)).sqrt() < r {
                // (a hair bigger, so that the pixels join without seams)
                fills += &format!("<rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", step + 0.6, step + 0.6, paint(i, j));
                if line_w > 0.0 {
                    lines += &format!("M{x} {y}h{step}M{x} {y}v{step}");
                }
            }
        }
    }
    if line_w > 0.0 {
        fills += &format!("<path d=\"{lines}\" stroke=\"{line}\" stroke-width=\"{line_w}\"/>");
    }
    fills
}

/// the pixel round made flatter, eight ways, in two palettes
fn flat_pixels() -> Vec<IconDoc> {
    let smooth = |b: &str| format!("<path d=\"M262 96A160 160 0 0 1 262 416Z\" fill=\"{b}\"/>");
    let mut v = Vec::new();
    for (a, b, plate, gapc) in [(CPU, GPU, GRAPHITE, "#1E1F24"), (AMBER, VIOLET, PAPER, "#F4F4F6")] {
        let mut next = 7u32;
        let mut rnd = move || { next ^= next << 13; next ^= next >> 17; next ^= next << 5; (next % 1000) as f32 / 1000.0 };
        let noise: Vec<f32> = (0..400).map(|_| rnd()).collect();
        let at = |i: i32, j: i32| noise[((i * 31 + j * 17).rem_euclid(400)) as usize];
        let shade = |t: f32| mix(a, "#000000", t);
        let ways: Vec<(&str, String)> = vec![
            ("old", cells(a, 160.0, 32.0, 4.0, 6.0, false)),
            ("lines dark", pixels_one(160.0, 36.0, &|_, _| a.to_string(), &shade(0.3), 4.0)),
            ("lines gap", pixels_one(160.0, 36.0, &|_, _| a.to_string(), gapc, 5.0)),
            ("checker", pixels_one(160.0, 36.0, &|i, j| if (i + j) % 2 == 0 { a.to_string() } else { mix(a, "#FFFFFF", 0.18) }, "", 0.0)),
            ("mosaic", pixels_one(160.0, 36.0, &|i, j| mix(a, if at(i, j) > 0.5 { "#FFFFFF" } else { "#000000" }, (at(i, j) - 0.5).abs() * 0.5), "", 0.0)),
            ("big", pixels_one(160.0, 54.0, &|_, _| a.to_string(), gapc, 6.0)),
            ("small", pixels_one(160.0, 24.0, &|_, _| a.to_string(), gapc, 3.0)),
            ("fade", pixels_one(160.0, 36.0, &|i, _| mix(a, gapc, i as f32 * 0.14), gapc, 4.0)),
        ];
        for (k, (name, px)) in ways.into_iter().enumerate() {
            let mut d = doc(&format!("pixels {} {name}", k + 1), plate);
            add(&mut d, "Pixels", px, 0.0);
            add(&mut d, "Smooth", smooth(b), 0.15);
            v.push(d);
        }
    }
    v
}

/// the chosen checker pixels, varied: in its own colours (size, contrast, the lighter cells darker instead), then in
/// every palette
fn checkers() -> Vec<IconDoc> {
    let smooth = |b: &str| format!("<path d=\"M262 96A160 160 0 0 1 262 416Z\" fill=\"{b}\"/>");
    let checker = |a: &str, step: f32, other: String| { let a = a.to_string(); pixels_one(160.0, step, &move |i, j| if (i + j) % 2 == 0 { a.clone() } else { other.clone() }, "", 0.0) };
    let mut v = Vec::new();
    let ways: Vec<(&str, f32, String)> = vec![
        ("chosen", 36.0, mix(CPU, "#FFFFFF", 0.18)),
        ("softer", 36.0, mix(CPU, "#FFFFFF", 0.09)),
        ("stronger", 36.0, mix(CPU, "#FFFFFF", 0.32)),
        ("darker cells", 36.0, mix(CPU, "#000000", 0.22)),
        ("big", 48.0, mix(CPU, "#FFFFFF", 0.18)),
        ("small", 27.0, mix(CPU, "#FFFFFF", 0.18)),
        ("two blues", 36.0, "#5AC8FA".to_string()),
        ("blue and green", 36.0, mix(GPU, CPU, 0.5)),
    ];
    for (name, step, other) in ways {
        let mut d = doc(&format!("checker {name}"), GRAPHITE);
        add(&mut d, "Pixels", checker(CPU, step, other), 0.0);
        add(&mut d, "Smooth", smooth(GPU), 0.15);
        v.push(d);
    }
    let palettes: [(&str, &str, (u32, u32)); 8] = [
        (CPU, GPU, NIGHT),
        (AMBER, VIOLET, PAPER),
        (CORAL, SEA, NIGHT),
        (GOLD, "#FFFFFF", INDIGO),
        ("#FFFFFF", "#FFD0C9", CORAL_PLATE),
        (VIOLET, "#FF6FB5", PAPER),
        ("#FFFFFF", "#7FE3D6", TEAL),
        ("#1C1C1E", "#FFFFFF", (0xFFD84A, 0xEE940E)),
    ];
    for (k, (a, b, plate)) in palettes.into_iter().enumerate() {
        let mut d = doc(&format!("checker palette {}", k + 1), plate);
        let other = if a == "#1C1C1E" { mix(a, "#FFFFFF", 0.18) } else if a == "#FFFFFF" { mix(a, "#000000", 0.1) } else { mix(a, "#FFFFFF", 0.18) };
        add(&mut d, "Pixels", checker(a, 36.0, other), 0.0);
        add(&mut d, "Smooth", smooth(b), 0.15);
        v.push(d);
    }
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let look = if args.iter().skip(2).any(|a| a == "dark") { Appearance::Dark } else { Appearance::Default };
    let only: Option<Vec<usize>> = std::env::var("ONLY").ok().map(|s| s.split(',').filter_map(|v| v.parse().ok()).collect());
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = std::env::var_os("GPU").is_none();
    // PACK=1 or 2: half the motifs each, in all the palettes, a row of eight
    let pack_part: Option<usize> = std::env::var("PACK").ok().and_then(|v| v.parse().ok());
    let all = if std::env::var_os("CHECKER").is_some() { checkers() } else if std::env::var_os("FLATPX").is_some() { flat_pixels() } else { match pack_part { Some(p) => pack(p.saturating_sub(1)), None => designs() } };
    let docs: Vec<IconDoc> = all.into_iter().enumerate().filter(|(i, _)| only.as_ref().is_none_or(|o| o.contains(&(i + 1)))).map(|(_, d)| d).collect();
    let n: u32 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(320);
    let (gap, cols) = (34u32, if pack_part.is_some() || std::env::var_os("FLATPX").is_some() || std::env::var_os("CHECKER").is_some() { 8u32 } else { 4 });
    let rows = (docs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * (n + gap) + gap, rows * (n + gap) + gap, image::Rgba([236, 236, 240, 255]));
    for (i, doc) in docs.iter().enumerate() {
        let img = r.render(doc, look, n);
        let (x, y) = (gap + (i as u32 % cols) * (n + gap), gap + (i as u32 / cols) * (n + gap));
        image::imageops::overlay(&mut out, &img, x as i64, y as i64);
    }
    out.save(&args[1]).unwrap();
    if let Ok(names) = std::env::var("SAVE") {
        for (doc, name) in docs.iter().zip(names.split(',')) {
            let mut doc = doc.clone();
            doc.name = name.to_string();
            let path = memrium_de::icondoc::doc_path(name);
            if path.exists() {
                eprintln!("{name}: there is a document already, kept");
                continue;
            }
            memrium_de::icondoc::save(&path, &doc).unwrap();
            eprintln!("saved {}", path.display());
        }
    }
}
