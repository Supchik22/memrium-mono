//! The Memrium Myelin icon (document `memrium-myelin`) and the variants it was chosen from.
//! `notes_icon <out.png> looks N | save N`, N as numbered in the collage (`<folder> all` draws each to a file).
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{GlassTune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn doc(top: &str, bottom: &str, layers: Vec<(&str, String, Props)>, dark: &[(&str, &str, f32)]) -> IconDoc {
    let mut doc = IconDoc::new("memrium-myelin");
    doc.margin = 0.0;
    doc.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: rgb(top), bottom: rgb(bottom), glass: Glass { enabled: true, specular: 0.7, shadow_amount: 0.4, ..Glass::default() } });
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: body, props: Variants::new(props) }) });
    }
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = dark.iter().find(|s| s.0 == n.name) {
            let new = Props { fill: Some(rgb(colour)), opacity: *op, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
    doc
}

/// Frosted glass for a big shape.
fn frost(op: f32, translucency: f32) -> Props {
    Props { glass: Glass { enabled: true, specular: 0.7, bevel: 0.0, blur: 0.25, refraction: 0.5, translucency, shadow_amount: 0.4, ..Glass::default() }, opacity: op, ..Props::default() }
}

/// A small solid part: only a light edge and a shadow.
fn solid(shadow: f32) -> Props {
    Props { glass: Glass { enabled: true, specular: 0.4, bevel: 0.0, shadow_amount: shadow, ..Glass::default() }, ..Props::default() }
}

fn rect(x: i32, y: i32, w: i32, h: i32, r: i32, fill: &str) -> String {
    svg(&format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{r}\" fill=\"{fill}\"/>"))
}

fn lines(x: i32, ys: &[(i32, i32)], thick: i32, colour: &str) -> String {
    svg(&ys.iter().map(|(y, w)| format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{thick}\" rx=\"{}\" fill=\"{colour}\"/>", thick / 2)).collect::<String>())
}

/// A pencil lying from lower left to upper right, its point at `(x, y)`.
fn pencil(x: i32, y: i32, body: &str, tip: &str) -> [String; 2] {
    let g = |inner: String| svg(&format!("<g transform=\"translate({x} {y}) rotate(-45)\">{inner}</g>"));
    [
        g(format!("<path d=\"M0 0 L58 -34 L58 34 Z\" fill=\"{tip}\" stroke=\"{tip}\" stroke-width=\"8\" stroke-linejoin=\"round\"/>")),
        g(format!("<path d=\"M66 -38 H270 Q298 -38 298 -10 V10 Q298 38 270 38 H66 Z\" fill=\"{body}\"/><rect x=\"230\" y=\"-38\" width=\"18\" height=\"76\" fill=\"#FFFFFF\" opacity=\".55\"/>")),
    ]
}

fn variants() -> Vec<IconDoc> {
    // 1: a white page with a yellow head and ruled lines
    let paper = doc(
        "#FDFDFD",
        "#E4E6E4",
        vec![
            ("head", svg("<path d=\"M0 0 H512 V150 H0 Z\" fill=\"#FFC62B\"/>"), solid(0.35)),
            ("holes", svg(&(0..9).map(|i| format!("<circle cx=\"{}\" cy=\"178\" r=\"8\" fill=\"#C9C9C4\"/>", 72 + i * 46)).collect::<String>()), Props::default()),
            ("lines", lines(60, &[(236, 392), (312, 392), (388, 250)], 22, "#C4C6C4"), Props::default()),
        ],
        &[("holes", "#55555A", 1.0), ("lines", "#55555A", 1.0)],
    );
    // 2: a sheet of frosted glass with a folded corner, on yellow
    let sheet = doc(
        "#FFD54A",
        "#F59E0B",
        vec![
            ("sheet", svg("<path d=\"M130 72 H306 L418 184 V404 Q418 440 382 440 H130 Q94 440 94 404 V108 Q94 72 130 72 Z\" fill=\"#FFFFFF\"/>"), frost(0.95, 0.3)),
            ("fold", svg("<path d=\"M306 72 L418 184 H334 Q306 184 306 156 Z\" fill=\"#FFFFFF\"/>"), frost(0.75, 0.5)),
            ("text", lines(146, &[(236, 220), (298, 220), (360, 134)], 30, "#F2A918"), solid(0.15)),
        ],
        &[("sheet", "#F6B01E", 1.0), ("fold", "#FFD873", 1.0), ("text", "#FFF4D6", 1.0)],
    );
    // 3: a page and a big pencil writing on it
    let [tip, body] = pencil(214, 372, "#FF8A00", "#7A3E00");
    let writing = doc(
        "#FFDA57",
        "#F7A913",
        vec![
            ("page", rect(78, 66, 310, 380, 44, "#FFFFFF"), frost(0.93, 0.3)),
            ("text", lines(128, &[(138, 204), (204, 150), (270, 96)], 28, "#F2B230"), Props::default()),
            ("pencil", body, solid(0.65)),
            ("point", tip, solid(0.5)),
        ],
        &[("page", "#2E2E33", 1.0), ("text", "#FFC83A", 1.0), ("point", "#FFE3B0", 1.0)],
    );
    // 4: two sticky notes, one over the other
    let stickies = doc(
        "#5A6275",
        "#2C3140",
        vec![
            ("under", svg("<rect x=\"96\" y=\"92\" width=\"290\" height=\"290\" rx=\"34\" fill=\"#FF9F43\" transform=\"rotate(-11 241 237)\"/>"), solid(0.5)),
            ("note", svg("<path d=\"M168 132 H398 Q432 132 432 166 V352 L348 436 H168 Q134 436 134 402 V166 Q134 132 168 132 Z\" fill=\"#FFD93D\"/>"), solid(0.6)),
            ("curl", svg("<path d=\"M432 352 L348 436 V378 Q348 352 374 352 Z\" fill=\"#FFF0A8\"/>"), solid(0.35)),
            ("text", lines(182, &[(202, 196), (260, 196), (318, 118)], 28, "#9A6B00"), Props::default()),
        ],
        &[],
    );
    // 5: a spiral notepad
    let pad = doc(
        "#FFCF3F",
        "#EF8E0A",
        vec![
            ("pad", rect(92, 104, 328, 344, 46, "#FFFFFF"), frost(0.96, 0.25)),
            ("rings", svg(&(0..5).map(|i| format!("<rect x=\"{}\" y=\"62\" width=\"26\" height=\"92\" rx=\"13\" fill=\"#8A4B00\"/>", 135 + i * 54)).collect::<String>()), solid(0.5)),
            ("text", lines(144, &[(218, 224), (288, 224), (358, 140)], 30, "#F0A81C"), solid(0.15)),
        ],
        &[("pad", "#F6B01E", 1.0), ("rings", "#FFE7B0", 1.0), ("text", "#FFF4D6", 1.0)],
    );
    vec![paper, sheet, writing, stickies, pad]
}

/// The shapes (pencil, sheet, pad) in one colour: the plate's top and bottom, the ink on the page, the pencil and its point.
fn coloured(c: [&str; 5]) -> [IconDoc; 3] {
    let [top, bottom, ink, pen, point] = c;
    let [tip, body] = pencil(214, 372, pen, point);
    let writing = doc(top, bottom, vec![("page", rect(78, 66, 310, 380, 44, "#FFFFFF"), frost(0.95, 0.25)), ("text", lines(128, &[(138, 204), (204, 150), (270, 96)], 28, ink), Props::default()), ("pencil", body, solid(0.65)), ("point", tip, solid(0.5))], &[]);
    let sheet = doc(top, bottom, vec![("sheet", svg("<path d=\"M130 72 H306 L418 184 V404 Q418 440 382 440 H130 Q94 440 94 404 V108 Q94 72 130 72 Z\" fill=\"#FFFFFF\"/>"), frost(0.96, 0.25)), ("fold", svg("<path d=\"M306 72 L418 184 H334 Q306 184 306 156 Z\" fill=\"#FFFFFF\"/>"), frost(0.75, 0.5)), ("text", lines(146, &[(236, 220), (298, 220), (360, 134)], 30, ink), solid(0.15))], &[]);
    let pad = doc(top, bottom, vec![("pad", rect(92, 104, 328, 344, 46, "#FFFFFF"), frost(0.96, 0.25)), ("rings", svg(&(0..5).map(|i| format!("<rect x=\"{}\" y=\"62\" width=\"26\" height=\"92\" rx=\"13\" fill=\"{point}\"/>", 135 + i * 54)).collect::<String>()), solid(0.5)), ("text", lines(144, &[(218, 224), (288, 224), (358, 140)], 30, ink), solid(0.15))], &[]);
    [writing, sheet, pad]
}

/// light grey, graphite, white, blue, pink, green, violet
const COLOURS: [[&str; 5]; 7] = [
    ["#C9CDD4", "#8B919C", "#8B919C", "#4A505C", "#23262D"],
    ["#5B616D", "#2A2E37", "#7C838F", "#FF9F1C", "#6B3A00"],
    ["#FDFDFD", "#E4E6E4", "#9AA0A8", "#4A505C", "#23262D"],
    ["#5FB0FF", "#1F63E0", "#3D84F0", "#12367F", "#0A1F4D"],
    ["#FF7AB8", "#E0287A", "#EF4A94", "#8C1048", "#4D0828"],
    ["#5FD98A", "#178A4C", "#27A862", "#0C5A30", "#06331B"],
    ["#A98BFF", "#5B34D6", "#7B55E8", "#321A80", "#1B0D4A"],
];

/// A path filled (and its corners rounded by a stroke of the same colour).
fn shape(d: &str, fill: &str, round: u32) -> String {
    svg(&format!("<path d=\"{d}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>"))
}

/// A line drawn with a round pen.
fn stroke(d: &str, colour: &str, width: u32) -> String {
    svg(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"))
}

/// Twelve more ideas, each in its own colour.
fn more() -> Vec<IconDoc> {
    let page = || rect(78, 66, 356, 380, 52, "#FFFFFF");
    let one = |top, bottom, layers| doc(top, bottom, layers, &[]);
    let checklist = one("#4FD1C5", "#0F8F86", vec![
        ("page", page(), frost(0.96, 0.2)),
        ("done", svg("<circle cx=\"150\" cy=\"156\" r=\"34\" fill=\"#12A094\"/><circle cx=\"150\" cy=\"256\" r=\"34\" fill=\"#12A094\"/>"), solid(0.25)),
        ("ticks", stroke("M134 157 L146 169 L168 144 M134 257 L146 269 L168 244", "#FFFFFF", 14), Props::default()),
        ("open", svg("<circle cx=\"150\" cy=\"356\" r=\"28\" fill=\"none\" stroke=\"#A9B4BD\" stroke-width=\"12\"/>"), Props::default()),
        ("text", lines(212, &[(141, 168), (241, 134), (341, 168)], 30, "#A9B4BD"), Props::default()),
    ]);
    let book = one("#EDEAE4", "#CFCBC2", vec![
        ("cover", rect(104, 60, 308, 392, 40, "#3A3F4B"), solid(0.7)),
        ("spine", shape("M104 100 Q104 60 144 60 H164 V452 H144 Q104 452 104 412 Z", "#2A2E37", 0), Props::default()),
        ("band", rect(336, 60, 32, 392, 0, "#FF9F1C"), solid(0.35)),
        ("label", rect(194, 146, 112, 66, 16, "#F4F1EA"), solid(0.3)),
    ]);
    let quill = one("#3B3F8F", "#1A1C4A", vec![
        ("feather", shape("M424 70 C300 74 190 150 160 266 L140 352 L226 330 C340 300 420 196 424 70 Z", "#FFFFFF", 12), frost(0.96, 0.2)),
        ("quill", stroke("M104 424 C170 320 258 220 360 134", "#7C83E8", 20), solid(0.4)),
        ("ink", stroke("M120 438 C180 412 226 450 282 426 S368 418 404 430", "#FFFFFF", 20), solid(0.3)),
    ]);
    let [tip, body] = pencil(96, 416, "#FFFFFF", "#FFE0B2");
    let big = |s: String| s.replace("rotate(-45)", "rotate(-45) scale(1.48)");
    let alone = one("#FF8A5B", "#E8431F", vec![
        ("pencil", big(body), frost(0.97, 0.15)),
        ("point", big(tip), solid(0.4)),
        ("trace", stroke("M96 438 H390", "#FFFFFF", 22), frost(0.8, 0.3)),
    ]);
    let pinned = one("#8E97A6", "#555D6B", vec![
        ("note", shape("M110 108 H402 V348 L322 428 H110 Z", "#FFFFFF", 36), frost(0.97, 0.15)),
        ("curl", shape("M402 348 L322 428 V366 Q322 348 340 348 Z", "#D5DAE2", 14), solid(0.4)),
        ("text", lines(154, &[(206, 204), (270, 204), (334, 112)], 28, "#8E97A6"), Props::default()),
        ("pin", svg("<circle cx=\"256\" cy=\"104\" r=\"48\" fill=\"#F2495C\"/>"), solid(0.8)),
        ("shine", svg("<circle cx=\"240\" cy=\"89\" r=\"14\" fill=\"#FFB0B8\"/>"), Props::default()),
    ]);
    let journal = one("#C98B5C", "#8A5330", vec![
        ("left", shape("M72 128 C140 104 204 114 244 146 V420 C204 392 140 382 72 402 Z", "#FFFFFF", 20), frost(0.97, 0.12)),
        ("right", shape("M440 128 C372 104 308 114 268 146 V420 C308 392 372 382 440 402 Z", "#FFFFFF", 20), frost(0.97, 0.12)),
        ("text", stroke("M108 188 C140 180 176 184 208 198 M108 248 C140 240 176 244 208 258 M108 308 C132 302 152 304 170 310 M304 198 C336 184 372 180 404 188 M304 258 C336 244 372 240 404 248", "#C0956F", 22), Props::default()),
        ("ribbon", shape("M330 108 H378 V250 L354 224 L330 250 Z", "#F2495C", 8), solid(0.5)),
    ]);
    let letters = one("#FDFDFD", "#E4E6E4", vec![
        ("A", stroke("M92 324 L168 132 L244 324 M122 254 H214", "#23262D", 40), solid(0.25)),
        ("a", stroke("M390 220 V324 M390 272 C390 238 366 220 338 220 C308 220 288 244 288 272 C288 302 308 324 338 324 C366 324 390 306 390 272", "#23262D", 36), solid(0.25)),
        ("caret", rect(420, 116, 18, 228, 9, "#FF4F9A"), solid(0.35)),
        ("rule", lines(92, &[(388, 328)], 22, "#C4C8CF"), Props::default()),
    ]);
    let clip = one("#7FB2FF", "#3366D6", vec![
        ("page", rect(88, 92, 336, 356, 48, "#FFFFFF"), frost(0.96, 0.2)),
        ("text", lines(138, &[(232, 236), (300, 236), (368, 136)], 30, "#8FB0EA"), Props::default()),
        ("clip", stroke("M314 190 V92 C314 56 370 56 370 92 V210 C370 270 282 270 282 210 V110", "#2B3A55", 20), solid(0.7)),
    ]);
    let marked = one("#4A4E57", "#1E2025", vec![
        ("page", page(), frost(0.97, 0.12)),
        ("text", lines(124, &[(190, 190), (266, 264), (342, 150)], 32, "#9AA0AA"), Props::default()),
        ("ribbon", shape("M322 66 H388 V220 L355 188 L322 220 Z", "#FF9F1C", 10), solid(0.6)),
    ]);
    let cards = one("#B79CFF", "#6C3FE0", vec![
        ("back", rect(138, 62, 236, 200, 36, "#FFFFFF"), frost(0.5, 0.4)),
        ("middle", rect(112, 108, 288, 220, 40, "#FFFFFF"), frost(0.7, 0.35)),
        ("front", rect(80, 162, 352, 284, 48, "#FFFFFF"), frost(0.97, 0.15)),
        ("text", lines(128, &[(222, 256), (292, 256), (362, 150)], 32, "#9B7BF0"), Props::default()),
    ]);
    let nib = one("#2F333D", "#101216", vec![
        ("nib", shape("M256 442 L150 262 L188 128 H324 L362 262 Z", "#F5C660", 24), solid(0.7)),
        ("facet", shape("M256 442 L362 262 L324 128 H256 Z", "#D99C2B", 0), Props::default()),
        ("slit", stroke("M256 288 V430", "#5A3C08", 14), Props::default()),
        ("hole", svg("<circle cx=\"256\" cy=\"266\" r=\"30\" fill=\"#5A3C08\"/>"), Props::default()),
        ("collar", rect(172, 66, 168, 48, 14, "#C9CDD4"), solid(0.5)),
    ]);
    let scribble = one("#FF86C0", "#E03082", vec![
        ("page", page(), frost(0.96, 0.2)),
        ("hand", stroke("M126 200 C150 132 190 134 182 194 C176 238 196 238 220 188 C240 146 266 156 258 198 C252 232 280 232 300 194 C316 166 348 164 386 188", "#E8368A", 24), solid(0.3)),
        ("heart", shape("M256 392 C170 336 176 282 218 278 C240 276 252 292 256 302 C260 292 272 276 294 278 C336 282 342 336 256 392 Z", "#FF5BA6", 8), solid(0.4)),
    ]);
    vec![checklist, book, quill, alone, pinned, journal, letters, clip, marked, cards, nib, scribble]
}

/// And twelve more.
fn third() -> Vec<IconDoc> {
    let one = |top, bottom, layers| doc(top, bottom, layers, &[]);
    let bulb = one("#2E3A8C", "#141A45", vec![
        ("glow", svg("<circle cx=\"256\" cy=\"204\" r=\"168\" fill=\"#FFD84A\" opacity=\".16\"/>"), Props::default()),
        ("glass", shape("M256 70 C176 70 124 128 124 202 C124 252 152 280 176 308 C192 328 196 344 198 364 H314 C316 344 320 328 336 308 C360 280 388 252 388 202 C388 128 336 70 256 70 Z", "#FFD84A", 8), solid(0.6)),
        ("wire", stroke("M218 220 L238 244 L256 220 L274 244 L294 220 M256 244 V356", "#B27B00", 14), Props::default()),
        ("base", svg("<rect x=\"196\" y=\"378\" width=\"120\" height=\"30\" rx=\"15\" fill=\"#E7EAF2\"/><rect x=\"212\" y=\"418\" width=\"88\" height=\"30\" rx=\"15\" fill=\"#E7EAF2\"/>"), solid(0.4)),
    ]);
    let clipboard = one("#66C7FF", "#1B86D6", vec![
        ("board", rect(100, 92, 312, 362, 46, "#FFFFFF"), frost(0.97, 0.12)),
        ("clip", shape("M190 70 H322 Q336 70 336 84 V138 H176 V84 Q176 70 190 70 Z", "#2D3B52", 16), solid(0.6)),
        ("hole", svg("<circle cx=\"256\" cy=\"98\" r=\"16\" fill=\"#8FA3BF\"/>"), Props::default()),
        ("text", lines(150, &[(206, 212), (278, 212), (350, 128)], 32, "#74B8EC"), Props::default()),
    ]);
    let monogram = one("#23262D", "#0E0F13", vec![
        ("n", stroke("M132 372 C156 300 166 210 176 148 C208 214 268 332 318 368 C330 300 338 204 384 136", "#FFFFFF", 48), frost(0.98, 0.1)),
        ("dot", svg("<circle cx=\"398\" cy=\"378\" r=\"30\" fill=\"#FF4F9A\"/>"), solid(0.5)),
    ]);
    let marker = one("#FDFDFD", "#E4E6E4", vec![
        ("mark", stroke("M100 380 H300", "#FFE04D", 66), Props::default()),
        ("text", stroke("M100 156 H300 M100 268 H210 M100 380 H260", "#5A606B", 28), Props::default()),
        ("body", svg("<g transform=\"translate(268 346) rotate(-48)\"><rect x=\"52\" y=\"-46\" width=\"178\" height=\"92\" rx=\"22\" fill=\"#FFC400\"/></g>"), solid(0.65)),
        ("tip", svg("<g transform=\"translate(268 346) rotate(-48)\"><path d=\"M0 8 L52 -30 V30 L16 30 Z\" fill=\"#3A3F4B\" stroke=\"#3A3F4B\" stroke-width=\"8\" stroke-linejoin=\"round\"/></g>"), solid(0.4)),
    ]);
    let bubble = one("#5FD98A", "#178A4C", vec![
        ("bubble", shape("M144 96 H368 Q428 96 428 156 V304 Q428 364 368 364 H238 L142 434 L158 364 H144 Q84 364 84 304 V156 Q84 96 144 96 Z", "#FFFFFF", 8), frost(0.97, 0.15)),
        ("text", lines(142, &[(160, 228), (220, 228), (280, 132)], 32, "#4FBF7D"), Props::default()),
    ]);
    let quote = one("#FF9A62", "#D9455F", vec![
        ("first", shape("M120 270 C120 190 158 140 224 122 L236 156 C196 174 180 196 178 224 C210 218 238 242 238 280 C238 316 212 340 178 340 C142 340 120 314 120 270 Z", "#FFFFFF", 14), frost(0.97, 0.15)),
        ("second", shape("M284 270 C284 190 322 140 388 122 L400 156 C360 174 344 196 342 224 C374 218 402 242 402 280 C402 316 376 340 342 340 C306 340 284 314 284 270 Z", "#FFFFFF", 14), frost(0.97, 0.15)),
        ("rule", lines(150, &[(392, 212)], 24, "#FFFFFF"), frost(0.7, 0.3)),
    ]);
    let bars = one("#6E7684", "#373C47", vec![
        ("first", rect(96, 126, 320, 66, 33, "#FFFFFF"), frost(0.98, 0.1)),
        ("second", rect(96, 223, 320, 66, 33, "#FFFFFF"), frost(0.8, 0.25)),
        ("third", rect(96, 320, 196, 66, 33, "#FF9F1C"), solid(0.5)),
    ]);
    let photo = one("#D9A066", "#A66A36", vec![
        ("card", svg("<rect x=\"98\" y=\"88\" width=\"316\" height=\"364\" rx=\"22\" fill=\"#FDFBF6\" transform=\"rotate(-5 256 270)\"/>"), solid(0.7)),
        ("sky", svg("<rect x=\"128\" y=\"120\" width=\"256\" height=\"216\" rx=\"10\" fill=\"#7CC4F2\" transform=\"rotate(-5 256 270)\"/>"), Props::default()),
        ("hills", svg("<g transform=\"rotate(-5 256 270)\"><path d=\"M128 336 V286 L200 214 L262 280 L306 244 L384 316 V336 Z\" fill=\"#2F9E6A\"/><circle cx=\"320\" cy=\"176\" r=\"28\" fill=\"#FFE27A\"/></g>"), Props::default()),
        ("writing", svg("<path d=\"M150 398 C180 366 190 420 220 392 S268 370 288 396 S338 384 360 378\" fill=\"none\" stroke=\"#4A4F5C\" stroke-width=\"15\" stroke-linecap=\"round\" transform=\"rotate(-5 256 270)\"/>"), Props::default()),
        ("tape", svg("<rect x=\"196\" y=\"62\" width=\"128\" height=\"54\" fill=\"#FFE9A8\" opacity=\".85\" transform=\"rotate(4 260 89)\"/>"), solid(0.3)),
    ]);
    let voice = doc("#FF6F7D", "#C81E4A", vec![
        ("page", rect(78, 66, 356, 380, 52, "#FFFFFF"), frost(0.96, 0.18)),
        ("wave", stroke("M132 176 V196 M176 150 V222 M220 124 V248 M264 158 V214 M308 134 V238 M352 164 V208", "#E8365C", 26), solid(0.25)),
        // (one path each: a look's own colour reaches only one shape of a layer)
        ("text", stroke("M139 315 H373 M139 383 H279", "#EE8FA0", 30), Props::default()),
    ], &[("page", "#E8365C", 1.0), ("wave", "#FFFFFF", 1.0), ("text", "#FFC4CF", 1.0)]);
    // in the glass and tinted looks everything is made pale: the writing stays plain there, so that it can be read
    let mut voice = voice;
    let none = Glass { enabled: true, specular: 0.0, refraction: 0.0, shadow_amount: 0.0, ..Glass::default() };
    for n in voice.nodes.iter_mut().filter(|n| n.name != "page") {
        let base = n.props().default;
        for look in [Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark] {
            let fill = match look {
                Appearance::TintedLight => Some(rgb("#000000")),
                Appearance::ClearLight => Some(rgb("#44444C")),
                _ => Some(rgb("#FFFFFF")),
            };
            n.props_mut().pin(look, Props { glass: none, fill, ..base });
        }
    }
    let ink = one("#EAF2FF", "#BFD3F5", vec![
        ("drop", shape("M256 70 C256 70 130 224 130 312 C130 386 186 440 256 440 C326 440 382 386 382 312 C382 224 256 70 256 70 Z", "#2557D6", 12), solid(0.6)),
        ("shine", stroke("M180 312 C180 356 208 386 244 392", "#9DBBFF", 26), Props::default()),
    ]);
    let torn = one("#3E4A5C", "#1F2632", vec![
        ("paper", shape("M104 112 L134 92 L166 116 L198 94 L230 118 L262 92 L294 116 L326 94 L358 118 L390 96 L408 110 V420 Q408 440 388 440 H124 Q104 440 104 420 Z", "#FFF6D8", 12), solid(0.7)),
        ("margin", stroke("M166 150 V418", "#F2808A", 10), Props::default()),
        ("text", lines(192, &[(186, 180), (250, 180), (314, 180), (378, 110)], 22, "#8FA6C4"), Props::default()),
    ]);
    let pocket = one("#FFC857", "#E8890C", vec![
        ("back", rect(76, 116, 360, 300, 44, "#B86400"), solid(0.4)),
        ("first", svg("<rect x=\"112\" y=\"74\" width=\"212\" height=\"264\" rx=\"22\" fill=\"#FFF1CC\" transform=\"rotate(-8 218 206)\"/>"), solid(0.45)),
        ("second", svg("<rect x=\"200\" y=\"84\" width=\"212\" height=\"264\" rx=\"22\" fill=\"#FFFFFF\" transform=\"rotate(7 306 216)\"/>"), solid(0.45)),
        ("front", shape("M76 232 H436 V384 Q436 440 380 440 H132 Q76 440 76 384 Z", "#FFFFFF", 8), frost(0.82, 0.3)),
    ]);
    vec![bulb, clipboard, monogram, marker, bubble, quote, bars, photo, voice, ink, torn, pocket]
}

/// A drawing with its own light: gradients given as `(id, stops from top to bottom)`.
fn lit(grads: &[(&str, &[&str])], body: &str) -> String {
    let defs: String = grads.iter().map(|(id, stops)| {
        let n = (stops.len() - 1).max(1);
        let stops: String = stops.iter().enumerate().map(|(i, c)| format!("<stop offset=\"{}\" stop-color=\"{c}\"/>", i as f32 / n as f32)).collect();
        format!("<linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">{stops}</linearGradient>")
    }).collect();
    svg(&format!("<defs>{defs}</defs>{body}"))
}

/// Objects as they are: paint carries the light, the renderer gives only the shadow under each part.
fn real() -> Vec<IconDoc> {
    let cast = |a: f32| Props { glass: Glass { enabled: true, specular: 0.0, refraction: 0.0, shadow_amount: a, ..Glass::default() }, ..Props::default() };
    let flat = || cast(0.0);
    let one = |top, bottom, layers| doc(top, bottom, layers, &[]);
    let turn = |body: &str| format!("<g transform=\"translate(124 430) rotate(-52)\">{body}</g>");

    let legal = one("#B9854F", "#7A4E27", vec![
        ("pages", svg("<rect x=\"112\" y=\"92\" width=\"296\" height=\"364\" rx=\"18\" fill=\"#D9C77A\"/>"), cast(0.7)),
        ("sheet", lit(&[("p", &["#FFF29A", "#FFE15C"])], "<rect x=\"104\" y=\"84\" width=\"296\" height=\"358\" rx=\"18\" fill=\"url(#p)\"/>"), cast(0.3)),
        ("rules", svg("<path d=\"M104 204 H400 M104 252 H400 M104 300 H400 M104 348 H400 M104 396 H400\" stroke=\"#7FB4D8\" stroke-width=\"7\"/><path d=\"M160 144 V442\" stroke=\"#E8707A\" stroke-width=\"7\"/>"), flat()),
        ("binding", lit(&[("b", &["#B4343E", "#7E1B25"])], "<path d=\"M104 102 Q104 62 146 62 H358 Q400 62 400 102 V146 H104 Z\" fill=\"url(#b)\"/>"), cast(0.45)),
    ]);
    let leather = one("#F4F1EA", "#D8D3C8", vec![
        ("block", lit(&[("e", &["#FFFDF4", "#CFC8B2"])], "<rect x=\"128\" y=\"84\" width=\"286\" height=\"376\" rx=\"26\" fill=\"url(#e)\"/>"), cast(0.8)),
        ("cover", lit(&[("c", &["#A5603A", "#6A3318"])], "<rect x=\"104\" y=\"60\" width=\"290\" height=\"380\" rx=\"30\" fill=\"url(#c)\"/>"), cast(0.5)),
        ("stitch", svg("<rect x=\"128\" y=\"84\" width=\"242\" height=\"332\" rx=\"16\" fill=\"none\" stroke=\"#E9BE8C\" stroke-width=\"7\" stroke-dasharray=\"20 16\"/>"), flat()),
        ("strap", lit(&[("s", &["#3C2417", "#24130B"])], "<rect x=\"306\" y=\"54\" width=\"40\" height=\"394\" rx=\"8\" fill=\"url(#s)\"/>"), cast(0.5)),
        ("mark", lit(&[("g", &["#FFE9A8", "#C8942F"])], "<circle cx=\"208\" cy=\"250\" r=\"44\" fill=\"url(#g)\"/>"), cast(0.35)),
    ]);
    let pencil3d = one("#4B9BFF", "#1747B8", vec![
        ("sheet", lit(&[("p", &["#FFFFFF", "#DCE6F5"])], "<rect x=\"92\" y=\"78\" width=\"300\" height=\"370\" rx=\"28\" fill=\"url(#p)\"/>"), cast(0.7)),
        ("rules", lines(134, &[(146, 214), (204, 214), (262, 130)], 20, "#B5C4DC"), flat()),
        ("wood", lit(&[("w", &["#F6D7A7", "#E2B476", "#B98A4E"])], &turn("<path d=\"M0 0 L86 -42 V42 Z\" fill=\"url(#w)\"/>")), cast(0.6)),
        ("lead", svg(&turn("<path d=\"M0 0 L30 -15 V15 Z\" fill=\"#33363E\"/>")), flat()),
        ("body", svg(&turn("<rect x=\"86\" y=\"-42\" width=\"224\" height=\"28\" fill=\"#FFD54A\"/><rect x=\"86\" y=\"-14\" width=\"224\" height=\"28\" fill=\"#F5B312\"/><rect x=\"86\" y=\"14\" width=\"224\" height=\"28\" fill=\"#C98A00\"/>")), cast(0.6)),
        ("metal", lit(&[("m", &["#F4F6F8", "#B9C0C9", "#7D858F"])], &turn("<rect x=\"310\" y=\"-45\" width=\"48\" height=\"90\" fill=\"url(#m)\"/><path d=\"M326 -45 V45 M342 -45 V45\" stroke=\"#6B737D\" stroke-width=\"6\"/>")), cast(0.4)),
        ("rubber", lit(&[("r", &["#FFB3BE", "#F4788A", "#C94A60"])], &turn("<path d=\"M358 -42 H384 Q412 -42 412 -14 V14 Q412 42 384 42 H358 Z\" fill=\"url(#r)\"/>")), cast(0.4)),
    ]);
    let sticky = one("#59606F", "#2A2F3A", vec![
        ("note", lit(&[("y", &["#FFEF8A", "#FFD21F"])], "<path d=\"M96 96 H416 V330 C396 384 358 416 300 424 H96 Z\" fill=\"url(#y)\"/>"), cast(0.9)),
        ("curl", lit(&[("c", &["#FFF8C4", "#E7B400"])], "<path d=\"M416 330 C376 340 340 338 318 328 C328 356 322 396 300 424 C358 416 396 384 416 330 Z\" fill=\"url(#c)\"/>"), cast(0.6)),
        ("writing", stroke("M142 196 C170 164 188 220 220 192 S270 170 296 194 S346 190 366 176 M142 270 C176 244 206 292 248 264 S310 258 330 268", "#4A4F66", 17), flat()),
        ("tape", svg("<rect x=\"194\" y=\"66\" width=\"124\" height=\"60\" fill=\"#FFFFFF\" opacity=\".55\" transform=\"rotate(-4 256 96)\"/>"), cast(0.25)),
    ]);
    let composition = one("#7ED3A0", "#1E8F57", vec![
        ("block", lit(&[("e", &["#FFFFFF", "#C9CCC4"])], "<rect x=\"122\" y=\"78\" width=\"294\" height=\"376\" rx=\"20\" fill=\"url(#e)\"/>"), cast(0.8)),
        ("cover", lit(&[("c", &["#3A3D44", "#15171B"])], "<rect x=\"100\" y=\"58\" width=\"296\" height=\"380\" rx=\"24\" fill=\"url(#c)\"/>"), cast(0.45)),
        ("speckles", svg(&(0..130).map(|i| format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#E8E8E2\" opacity=\".55\"/>", 166 + (i * 73 + i * i * 7) % 216, 74 + (i * 131 + i * i * 3) % 348, 2 + i % 4)).collect::<String>()), flat()),
        ("spine", lit(&[("s", &["#26282E", "#101114"])], "<path d=\"M100 82 Q100 58 124 58 H150 V438 H124 Q100 438 100 414 Z\" fill=\"url(#s)\"/>"), cast(0.35)),
        ("label", lit(&[("l", &["#FFFFFF", "#E6E4DA"])], "<rect x=\"186\" y=\"120\" width=\"172\" height=\"112\" rx=\"16\" fill=\"url(#l)\"/><path d=\"M208 160 H336 M208 196 H300\" stroke=\"#6B6F78\" stroke-width=\"12\" stroke-linecap=\"round\"/>"), cast(0.45)),
    ]);
    let spiral = one("#FF8DC3", "#D8277C", vec![
        ("back", svg("<rect x=\"110\" y=\"110\" width=\"300\" height=\"346\" rx=\"26\" fill=\"#3A3F4B\"/>"), cast(0.8)),
        ("sheet", lit(&[("p", &["#FFFFFF", "#E8EAEE"])], "<rect x=\"102\" y=\"102\" width=\"300\" height=\"340\" rx=\"24\" fill=\"url(#p)\"/>"), cast(0.3)),
        ("rules", lines(144, &[(216, 216), (282, 216), (348, 140)], 22, "#BFC4CE"), flat()),
        ("holes", svg(&(0..6).map(|i| format!("<circle cx=\"{}\" cy=\"142\" r=\"13\" fill=\"#50555F\"/>", 137 + i * 46)).collect::<String>()), flat()),
        ("wire", lit(&[("w", &["#FFFFFF", "#AEB6C1", "#646C78"])], &(0..6).map(|i| format!("<rect x=\"{}\" y=\"62\" width=\"20\" height=\"88\" rx=\"10\" fill=\"url(#w)\"/>", 127 + i * 46)).collect::<String>()), cast(0.6)),
    ]);
    let fountain = one("#FDFDFD", "#E4E6E4", vec![
        ("ink", stroke("M92 420 C140 384 170 446 214 416 S280 400 306 420", "#1F4FC4", 16), flat()),
        ("nib", lit(&[("g", &["#FFE9A8", "#E0AE3C", "#A8761A"])], &turn("<path d=\"M0 0 L92 -34 V34 Z\" fill=\"url(#g)\"/><path d=\"M10 0 H60\" stroke=\"#6B4A0A\" stroke-width=\"6\"/><circle cx=\"62\" cy=\"0\" r=\"9\" fill=\"#6B4A0A\"/>")), cast(0.5)),
        ("grip", lit(&[("d", &["#5A606E", "#2A2E37", "#14161B"])], &turn("<path d=\"M92 -34 L150 -44 V44 L92 34 Z\" fill=\"url(#d)\"/>")), cast(0.55)),
        ("ring", lit(&[("r", &["#FFF0C0", "#C99A30"])], &turn("<rect x=\"150\" y=\"-48\" width=\"22\" height=\"96\" fill=\"url(#r)\"/>")), cast(0.3)),
        ("barrel", lit(&[("b", &["#5C86F0", "#2250C8", "#10286E"])], &turn("<path d=\"M172 -50 H392 Q434 -50 434 -8 V8 Q434 50 392 50 H172 Z\" fill=\"url(#b)\"/>")), cast(0.6)),
    ]);
    let stack = one("#8A74E8", "#42289E", vec![
        ("third", svg("<rect x=\"108\" y=\"130\" width=\"300\" height=\"300\" rx=\"26\" fill=\"#7EC8F2\" transform=\"rotate(10 258 280)\"/>"), cast(0.7)),
        ("second", svg("<rect x=\"104\" y=\"118\" width=\"300\" height=\"300\" rx=\"26\" fill=\"#FF9FB8\" transform=\"rotate(-8 254 268)\"/>"), cast(0.7)),
        ("first", lit(&[("p", &["#FFFFFF", "#E9E6F5"])], "<rect x=\"106\" y=\"108\" width=\"300\" height=\"300\" rx=\"26\" fill=\"url(#p)\"/>"), cast(0.8)),
        ("text", lines(152, &[(198, 208), (260, 208), (322, 124)], 28, "#8A74E8"), flat()),
    ]);
    vec![legal, leather, pencil3d, sticky, composition, spiral, fountain, stack]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let all = variants();
    let numbered = || more().into_iter().chain(third()).chain(real()).chain(variants()).chain(COLOURS.iter().flat_map(|c| coloured(*c)));
    // `save N` and `looks N` take the number the collage gives; 21, the voice note, is the one in use
    if args.get(2).is_some_and(|a| a == "save" || a == "looks") {
        let n: usize = args[3].parse().expect("which one");
        let d = numbered().nth(n - 1).expect("no such number");
        if args[2] == "save" {
            icondoc::save(&icondoc::doc_path(&d.name), &d).unwrap();
            println!("saved {n}");
        }
        let mut r = Renderer::new();
        r.tune = GlassTune::load();
        let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight, Appearance::TintedDark];
        let mut out = image::RgbaImage::from_pixel(266 * 5 + 26, 308, image::Rgba([92, 104, 128, 255]));
        for (k, look) in looks.iter().enumerate() {
            image::imageops::overlay(&mut out, &r.render(&d, *look, 240), 26 + k as i64 * 266, 26);
        }
        out.save(&args[1]).unwrap();
        return;
    }
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    if args.get(2).is_some_and(|a| a == "all") {
        // every variant as its own file in the folder given, numbered as they are known: for a collage
        for (i, d) in numbered().enumerate() {
            r.render(&d, Appearance::Default, 240).save(format!("{}/{:02}.png", args[1], i + 1)).unwrap();
        }
        return;
    }
    if args.get(2).is_some_and(|a| a == "colours") {
        // a colour in each column, a shape in each row
        let n = 200u32;
        let step = n as i64 + 22;
        let mut out = image::RgbaImage::from_pixel((step * COLOURS.len() as i64 + 22) as u32, (step * 3 + 22) as u32, image::Rgba([92, 104, 128, 255]));
        for (i, c) in COLOURS.iter().enumerate() {
            for (k, d) in coloured(*c).iter().enumerate() {
                let img = r.render(d, Appearance::Default, n);
                image::imageops::overlay(&mut out, &img, 22 + i as i64 * step, 22 + k as i64 * step);
            }
        }
        out.save(&args[1]).unwrap();
        return;
    }
    if args.get(2).is_some_and(|a| a == "more" || a == "third" || a == "real") {
        let (n, cols) = (240u32, if args[2] == "real" { 4i64 } else { 6 });
        let step = n as i64 + 26;
        let all = match args[2].as_str() { "more" => more(), "third" => third(), _ => real() };
        let rows = (all.len() as i64 + cols - 1) / cols;
        let mut out = image::RgbaImage::from_pixel((step * cols + 26) as u32, (step * rows + 26) as u32, image::Rgba([92, 104, 128, 255]));
        for (i, d) in all.iter().enumerate() {
            let img = r.render(d, Appearance::Default, n);
            image::imageops::overlay(&mut out, &img, 26 + (i as i64 % cols) * step, 26 + (i as i64 / cols) * step);
        }
        out.save(&args[1]).unwrap();
        return;
    }
    let looks = [Appearance::Default, Appearance::Dark, Appearance::TintedLight];
    let n = 256u32;
    let step = n as i64 + 28;
    let mut out = image::RgbaImage::from_pixel((step * all.len() as i64 + 28) as u32, (step * looks.len() as i64 + 28) as u32, image::Rgba([92, 104, 128, 255]));
    for (i, d) in all.iter().enumerate() {
        for (k, look) in looks.iter().enumerate() {
            let img = r.render(d, *look, n);
            image::imageops::overlay(&mut out, &img, 28 + i as i64 * step, 28 + k as i64 * step);
        }
    }
    out.save(&args[1]).unwrap();
}
