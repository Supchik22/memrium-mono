//! Alternative drawings of the Settings (`preferences-system`) icon, never saved unless `save <A-F>`;
//! `settings_variants <sheet.png> [save A|B|C|D]`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// a rounded polygon: the fill with a stroke of the same colour
fn poly(points: &str, fill: &str, round: u32) -> String {
    svg(&format!("<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{fill}\" stroke-width=\"{round}\" stroke-linejoin=\"round\"/>"))
}


/// The dark look: the icon's own colours on a black plate (not the grey glass the automatic dark look makes of a white symbol).
fn darken(doc: &mut IconDoc, set: &[(&str, &str, f32)]) {
    let rgb = |h: &str| -> [f32; 3] { let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap(); [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0] };
    let plate = Background { top: [0.12, 0.12, 0.14], bottom: [0.02, 0.02, 0.03], ..doc.background.default };
    doc.background.set(Appearance::Dark, plate, &|_, d| *d);
    for n in &mut doc.nodes {
        if let Some((_, colour, op)) = set.iter().find(|s| s.0 == n.name) {
            let new = Props { fill: Some(rgb(colour)), opacity: *op, ..n.props().default };
            n.props_mut().set(Appearance::Dark, new, &|_, d| *d);
        }
    }
}

fn plate(top: [f32; 3], bottom: [f32; 3]) -> Background {
    Background { shape: Shape::Squircle, fill: FillKind::Gradient, top, bottom, glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() } }
}
fn g(specular: f32, translucency: f32) -> Glass { Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.5, translucency, shadow_amount: 0.3, ..Glass::default() } }




fn build(v: char) -> IconDoc {
    let mut doc = IconDoc::new("preferences-system");
    doc.margin = 0.0;
    let pr = |gl: Glass, op: f32, scale: f32| Props { glass: gl, opacity: op, scale, ..Props::default() };
    let flat = Glass { enabled: false, ..Glass::default() };
    let mut layers: Vec<(String, String, Props)> = vec![];
    let mut dark: Vec<(&str, &str, f32)> = vec![];
    match v {
        // A: a white glass gear on a grey-blue plate
        'A' => {
            doc.background = Variants::new(plate([0.62, 0.68, 0.80], [0.24, 0.28, 0.42]));
            layers.push(("gear".into(), svg("<path d=\"M402.6 224.2 L444.5 232.2 L444.5 279.8 L402.6 287.8 L382.1 337.2 L406.1 372.5 L372.5 406.1 L337.2 382.1 L287.8 402.6 L279.8 444.5 L232.2 444.5 L224.2 402.6 L174.8 382.1 L139.5 406.1 L105.9 372.5 L129.9 337.2 L109.4 287.8 L67.5 279.8 L67.5 232.2 L109.4 224.2 L129.9 174.8 L105.9 139.5 L139.5 105.9 L174.8 129.9 L224.2 109.4 L232.2 67.5 L279.8 67.5 L287.8 109.4 L337.2 129.9 L372.5 105.9 L406.1 139.5 L382.1 174.8Z M318 256A62 62 0 1 0 194 256A62 62 0 1 0 318 256Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\"/>"), pr(g(0.9, 0.4), 0.92, 1.0)));
            dark = vec![("gear", "#A8B4D0", 1.0)];
        }
        // B: three sliders
        'B' => {
            doc.background = Variants::new(plate([0.40, 0.58, 1.0], [0.16, 0.22, 0.78]));
            for (k, (y, x)) in [(130, 330), (256, 190), (382, 290)].iter().enumerate() {
                layers.push((format!("track {k}"), svg(&format!("<rect x=\"72\" y=\"{}\" width=\"368\" height=\"28\" rx=\"14\" fill=\"#FFFFFF\"/>", y - 14)), pr(g(0.6, 0.3), 0.5, 1.0)));
                layers.push((format!("knob {k}"), svg(&format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"50\" fill=\"#FFFFFF\"/>")), pr(g(0.9, 0.3), 0.97, 1.0)));
            }
            dark = vec![("track 0", "#3A4A98", 1.0), ("track 1", "#3A4A98", 1.0), ("track 2", "#3A4A98", 1.0), ("knob 0", "#6C8CFF", 1.0), ("knob 1", "#FF9F1C", 1.0), ("knob 2", "#3FE07A", 1.0)];
        }
        // C: a shaded metal gear (3D)
        'C' => {
            doc.background = Variants::new(plate([0.34, 0.38, 0.52], [0.06, 0.07, 0.14]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"h\" x1=\"0.1\" y1=\"0\" x2=\"0.9\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B4BED2\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><path d=\"M402.6 224.2 L444.5 232.2 L444.5 279.8 L402.6 287.8 L382.1 337.2 L406.1 372.5 L372.5 406.1 L337.2 382.1 L287.8 402.6 L279.8 444.5 L232.2 444.5 L224.2 402.6 L174.8 382.1 L139.5 406.1 L105.9 372.5 L129.9 337.2 L109.4 287.8 L67.5 279.8 L67.5 232.2 L109.4 224.2 L129.9 174.8 L105.9 139.5 L139.5 105.9 L174.8 129.9 L224.2 109.4 L232.2 67.5 L279.8 67.5 L287.8 109.4 L337.2 129.9 L372.5 105.9 L406.1 139.5 L382.1 174.8Z M318 256A62 62 0 1 0 194 256A62 62 0 1 0 318 256Z\" fill=\"url(#h)\" fill-rule=\"evenodd\" stroke=\"url(#h)\" stroke-width=\"16\" stroke-linejoin=\"round\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("shine".into(), svg("<path d=\"M128 190Q160 110 250 84Q190 130 168 214Z\" fill=\"#FFFFFF\" opacity=\".55\"/><circle cx=\"256\" cy=\"256\" r=\"66\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"6\" opacity=\".6\"/>"), pr(flat, 1.0, 1.0)));
        }
        // D: two toggle switches
        'D' => {
            doc.background = Variants::new(plate([0.60, 0.64, 0.74], [0.20, 0.22, 0.32]));
            layers.push(("switch on".into(), svg("<rect x=\"72\" y=\"110\" width=\"368\" height=\"150\" rx=\"75\" fill=\"#3DE07A\"/>"), pr(g(0.8, 0.2), 1.0, 1.0)));
            layers.push(("knob on".into(), svg("<circle cx=\"365\" cy=\"185\" r=\"60\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.1), 1.0, 1.0)));
            layers.push(("switch off".into(), svg("<rect x=\"72\" y=\"282\" width=\"368\" height=\"150\" rx=\"75\" fill=\"#FFFFFF\"/>"), pr(g(0.8, 0.4), 0.6, 1.0)));
            layers.push(("knob off".into(), svg("<circle cx=\"147\" cy=\"357\" r=\"60\" fill=\"#FFFFFF\"/>"), pr(g(0.9, 0.1), 1.0, 1.0)));
            dark = vec![("switch off", "#3A4058", 1.0)];
        }
        // E: two meshing gears on teal
        'E' => {
            doc.background = Variants::new(plate([0.30, 0.82, 0.76], [0.04, 0.42, 0.52]));
            layers.push(("big gear".into(), svg("<path d=\"M329.3 201.0 L362.8 207.2 L362.8 244.8 L329.3 251.0 L313.2 289.9 L332.5 317.9 L305.9 344.5 L277.9 325.2 L239.0 341.3 L232.8 374.8 L195.2 374.8 L189.0 341.3 L150.1 325.2 L122.1 344.5 L95.5 317.9 L114.8 289.9 L98.7 251.0 L65.2 244.8 L65.2 207.2 L98.7 201.0 L114.8 162.1 L95.5 134.1 L122.1 107.5 L150.1 126.8 L189.0 110.7 L195.2 77.2 L232.8 77.2 L239.0 110.7 L277.9 126.8 L305.9 107.5 L332.5 134.1 L313.2 162.1Z M260 226A46 46 0 1 0 168 226A46 46 0 1 0 260 226Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\"/>"), pr(g(0.9, 0.4), 0.92, 1.0)));
            layers.push(("small gear".into(), svg("<path d=\"M437.0 343.2 L460.7 348.0 L460.7 380.0 L437.0 384.8 L419.5 415.1 L427.2 438.0 L399.5 454.0 L383.5 435.9 L348.5 435.9 L332.5 454.0 L304.8 438.0 L312.5 415.1 L295.0 384.8 L271.3 380.0 L271.3 348.0 L295.0 343.2 L312.5 312.9 L304.8 290.0 L332.5 274.0 L348.5 292.1 L383.5 292.1 L399.5 274.0 L427.2 290.0 L419.5 312.9Z M396 364A30 30 0 1 0 336 364A30 30 0 1 0 396 364Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\"/>"), pr(g(0.9, 0.3), 1.0, 1.0)));
            dark = vec![("big gear", "#3FE0D0", 1.0), ("small gear", "#BFF5EE", 1.0)];
        }
        // G: one big wrench on a grey-blue plate
        'G' => {
            doc.background = Variants::new(plate([0.62, 0.68, 0.80], [0.24, 0.28, 0.42]));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256)\"><path d=\"M232 132 H280 V392 H232Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"8\"/><path d=\"M229 65.3L229 138L283 138L283 65.3A72 72 0 1 1 229 65.3Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M316 392A60 60 0 1 1 196 392A60 60 0 1 1 316 392Z M282 392A26 26 0 1 0 230 392A26 26 0 1 0 282 392Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"8\"/></g>"), pr(g(0.9, 0.4), 0.95, 1.0)));
            dark = vec![("wrench", "#A8B4D0", 1.0)];
        }
        // H: a wrench and a screwdriver crossed, on teal
        'H' => {
            doc.background = Variants::new(plate([0.30, 0.82, 0.76], [0.04, 0.42, 0.52]));
            layers.push(("screwdriver".into(), svg("<g transform=\"rotate(-45 256 256)\"><rect x=\"226\" y=\"270\" width=\"60\" height=\"170\" rx=\"28\" fill=\"#FFFFFF\"/><rect x=\"244\" y=\"110\" width=\"24\" height=\"170\" rx=\"8\" fill=\"#FFFFFF\"/><path d=\"M240 110L256 70L272 110Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"6\" stroke-linejoin=\"round\"/></g>"), pr(g(0.8, 0.3), 0.85, 1.0)));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256)\"><path d=\"M232 132 H280 V392 H232Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"8\"/><path d=\"M229 65.3L229 138L283 138L283 65.3A72 72 0 1 1 229 65.3Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M316 392A60 60 0 1 1 196 392A60 60 0 1 1 316 392Z M282 392A26 26 0 1 0 230 392A26 26 0 1 0 282 392Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"8\"/></g>"), pr(g(0.9, 0.4), 0.97, 1.0)));
            dark = vec![("screwdriver", "#2FC0B0", 1.0), ("wrench", "#BFF5EE", 1.0)];
        }
        // I: a gear with an orange wrench over it, on indigo
        'I' => {
            doc.background = Variants::new(plate([0.52, 0.46, 1.0], [0.22, 0.14, 0.66]));
            layers.push(("gear".into(), svg("<path d=\"M410.4 222.5 L454.4 230.9 L454.4 281.1 L410.4 289.5 L388.9 341.5 L414.0 378.6 L378.6 414.0 L341.5 388.9 L289.5 410.4 L281.1 454.4 L230.9 454.4 L222.5 410.4 L170.5 388.9 L133.4 414.0 L98.0 378.6 L123.1 341.5 L101.6 289.5 L57.6 281.1 L57.6 230.9 L101.6 222.5 L123.1 170.5 L98.0 133.4 L133.4 98.0 L170.5 123.1 L222.5 101.6 L230.9 57.6 L281.1 57.6 L289.5 101.6 L341.5 123.1 L378.6 98.0 L414.0 133.4 L388.9 170.5Z M320 256A64 64 0 1 0 192 256A64 64 0 1 0 320 256Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"16\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.6, 1.0)));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256)\"><path d=\"M232 132 H280 V392 H232Z\" fill=\"#FFB52E\" stroke=\"#FFB52E\" stroke-width=\"8\"/><path d=\"M229 65.3L229 138L283 138L283 65.3A72 72 0 1 1 229 65.3Z\" fill=\"#FFB52E\" stroke=\"#FFB52E\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M316 392A60 60 0 1 1 196 392A60 60 0 1 1 316 392Z M282 392A26 26 0 1 0 230 392A26 26 0 1 0 282 392Z\" fill=\"#FFB52E\" fill-rule=\"evenodd\" stroke=\"#FFB52E\" stroke-width=\"8\"/></g>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("gear", "#8B7CFF", 1.0)];
        }
        // J: a shaded metal wrench on a white plate (3D)
        'J' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            layers.push(("wrench".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#AEB8CE\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"rotate(45 256 256)\"><path d=\"M232 132 H280 V392 H232Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"8\"/><path d=\"M229 65.3L229 138L283 138L283 65.3A72 72 0 1 1 229 65.3Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M316 392A60 60 0 1 1 196 392A60 60 0 1 1 316 392Z M282 392A26 26 0 1 0 230 392A26 26 0 1 0 282 392Z\" fill=\"url(#m)\" fill-rule=\"evenodd\" stroke=\"url(#m)\" stroke-width=\"8\"/></g>"), pr(flat, 1.0, 1.0)));
        }
        // K: two crossed metal wrenches on a dark plate (3D)
        'K' => {
            doc.background = Variants::new(plate([0.34, 0.38, 0.52], [0.06, 0.07, 0.14]));
            layers.push(("wrench a".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#AEB8CE\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"rotate(45 256 256)\"><path d=\"M232 132 H280 V392 H232Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"8\"/><path d=\"M229 65.3L229 138L283 138L283 65.3A72 72 0 1 1 229 65.3Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M316 392A60 60 0 1 1 196 392A60 60 0 1 1 316 392Z M282 392A26 26 0 1 0 230 392A26 26 0 1 0 282 392Z\" fill=\"url(#m)\" fill-rule=\"evenodd\" stroke=\"url(#m)\" stroke-width=\"8\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("wrench b".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#AEB8CE\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"rotate(-45 256 256)\"><path d=\"M232 132 H280 V392 H232Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"8\"/><path d=\"M229 65.3L229 138L283 138L283 65.3A72 72 0 1 1 229 65.3Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M316 392A60 60 0 1 1 196 392A60 60 0 1 1 316 392Z M282 392A26 26 0 1 0 230 392A26 26 0 1 0 282 392Z\" fill=\"url(#m)\" fill-rule=\"evenodd\" stroke=\"url(#m)\" stroke-width=\"8\"/></g>"), pr(flat, 1.0, 1.0)));
        }
        // L: a hex nut with an allen key, on amber
        'L' => {
            doc.background = Variants::new(plate([1.0, 0.82, 0.30], [0.95, 0.50, 0.06]));
            layers.push(("nut".into(), svg("<path d=\"M411.9 346.0 L256.0 436.0 L100.1 346.0 L100.1 166.0 L256.0 76.0 L411.9 166.0Z M316 256A60 60 0 1 0 196 256A60 60 0 1 0 316 256Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"14\" stroke-linejoin=\"round\"/>"), pr(g(0.9, 0.4), 0.9, 1.0)));
            layers.push(("key".into(), svg("<path d=\"M150 120V320Q150 392 222 392H400\" fill=\"none\" stroke=\"#FFFFFF\" stroke-width=\"46\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("nut", "#FFB52E", 1.0), ("key", "#FFFFFF", 1.0)];
        }
        // M: one big wrench, white glass, grey-blue
        'M' => {
            doc.background = Variants::new(plate([0.62, 0.68, 0.8], [0.24, 0.28, 0.42]));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256) translate(256 256) scale(1.0) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>"), pr(g(0.9, 0.4), 0.95, 1.0)));
            dark = vec![("wrench", "#A8B4D0", 1.0)];
        }
        // N: wrench and screwdriver crossed, teal
        'N' => {
            doc.background = Variants::new(plate([0.3, 0.82, 0.76], [0.04, 0.42, 0.52]));
            layers.push(("screwdriver".into(), svg("<g transform=\"rotate(-45 256 256) translate(256 256) scale(1.0) translate(-256 -256)\"><rect x=\"216\" y=\"292\" width=\"80\" height=\"176\" rx=\"38\" fill=\"#FFFFFF\"/><rect x=\"248\" y=\"64\" width=\"16\" height=\"230\" rx=\"6\" fill=\"#FFFFFF\"/><path d=\"M246 80L256 44L266 80Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linejoin=\"round\"/><rect x=\"234\" y=\"270\" width=\"44\" height=\"30\" rx=\"10\" fill=\"#FFFFFF\"/><rect x=\"232\" y=\"316\" width=\"8\" height=\"128\" rx=\"4\" fill=\"#0E6E7A\" opacity=\"0.5\"/><rect x=\"252\" y=\"316\" width=\"8\" height=\"128\" rx=\"4\" fill=\"#0E6E7A\" opacity=\"0.5\"/><rect x=\"272\" y=\"316\" width=\"8\" height=\"128\" rx=\"4\" fill=\"#0E6E7A\" opacity=\"0.5\"/></g>"), pr(g(0.8, 0.3), 0.9, 1.0)));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256) translate(256 256) scale(0.95) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>"), pr(g(0.9, 0.4), 0.97, 1.0)));
            dark = vec![("screwdriver", "#2FC0B0", 1.0), ("wrench", "#BFF5EE", 1.0)];
        }
        // O: gear with a big orange wrench, indigo
        'O' => {
            doc.background = Variants::new(plate([0.52, 0.46, 1.0], [0.22, 0.14, 0.66]));
            layers.push(("gear".into(), svg("<path d=\"M412.4 222.1 L454.4 230.9 L454.4 281.1 L412.4 289.9 L390.6 342.6 L414.0 378.6 L378.6 414.0 L342.6 390.6 L289.9 412.4 L281.1 454.4 L230.9 454.4 L222.1 412.4 L169.4 390.6 L133.4 414.0 L98.0 378.6 L121.4 342.6 L99.6 289.9 L57.6 281.1 L57.6 230.9 L99.6 222.1 L121.4 169.4 L98.0 133.4 L133.4 98.0 L169.4 121.4 L222.1 99.6 L230.9 57.6 L281.1 57.6 L289.9 99.6 L342.6 121.4 L378.6 98.0 L414.0 133.4 L390.6 169.4Z M322 256A66 66 0 1 0 190 256A66 66 0 1 0 322 256Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"12\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.55, 1.0)));
            layers.push(("wrench".into(), svg("<defs><linearGradient id=\"o\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD27A\"/><stop offset=\".5\" stop-color=\"#FF9F1C\"/><stop offset=\"1\" stop-color=\"#C45A00\"/></linearGradient></defs><g transform=\"rotate(45 256 256) translate(256 256) scale(0.98) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"url(#o)\" stroke=\"url(#o)\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>"), pr(flat, 1.0, 1.0)));
            dark = vec![("gear", "#8B7CFF", 1.0)];
        }
        // P: 3D metal wrench with shine, white plate
        'P' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            layers.push(("wrench".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#58627C\"/></linearGradient></defs><g transform=\"rotate(45 256 256) translate(256 256) scale(1.0) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M236 186L242 186L244 340L238 340Z\" fill=\"#FFFFFF\" opacity=\".7\"/></g>"), pr(flat, 1.0, 1.0)));
        }
        // Q: two crossed 3D metal wrenches, dark
        'Q' => {
            doc.background = Variants::new(plate([0.34, 0.38, 0.52], [0.06, 0.07, 0.14]));
            layers.push(("wrench a".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#58627C\"/></linearGradient></defs><g transform=\"rotate(45 256 256) translate(256 256) scale(0.92) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M236 186L242 186L244 340L238 340Z\" fill=\"#FFFFFF\" opacity=\".7\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("wrench b".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#58627C\"/></linearGradient></defs><g transform=\"rotate(-45 256 256) translate(256 256) scale(0.92) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"url(#m)\" stroke=\"url(#m)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M236 186L242 186L244 340L238 340Z\" fill=\"#FFFFFF\" opacity=\".7\"/></g>"), pr(flat, 1.0, 1.0)));
        }
        // R: orange 3D wrench over a dark 3D gear, near black
        'R' => {
            doc.background = Variants::new(plate([0.2, 0.21, 0.28], [0.03, 0.03, 0.06]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"d\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#6A7290\"/><stop offset=\"1\" stop-color=\"#262B3C\"/></linearGradient></defs><path d=\"M418.2 220.8 L460.4 230.2 L460.4 281.8 L418.2 291.2 L395.6 345.8 L418.8 382.3 L382.3 418.8 L345.8 395.6 L291.2 418.2 L281.8 460.4 L230.2 460.4 L220.8 418.2 L166.2 395.6 L129.7 418.8 L93.2 382.3 L116.4 345.8 L93.8 291.2 L51.6 281.8 L51.6 230.2 L93.8 220.8 L116.4 166.2 L93.2 129.7 L129.7 93.2 L166.2 116.4 L220.8 93.8 L230.2 51.6 L281.8 51.6 L291.2 93.8 L345.8 116.4 L382.3 93.2 L418.8 129.7 L395.6 166.2Z M326 256A70 70 0 1 0 186 256A70 70 0 1 0 326 256Z\" fill=\"url(#d)\" fill-rule=\"evenodd\" stroke=\"url(#d)\" stroke-width=\"12\" stroke-linejoin=\"round\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("wrench".into(), svg("<defs><linearGradient id=\"o\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD27A\"/><stop offset=\".5\" stop-color=\"#FF9F1C\"/><stop offset=\"1\" stop-color=\"#C45A00\"/></linearGradient></defs><g transform=\"rotate(45 256 256) translate(256 256) scale(0.98) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"url(#o)\" stroke=\"url(#o)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M236 186L242 186L244 340L238 340Z\" fill=\"#FFFFFF\" opacity=\".7\"/></g>"), pr(flat, 1.0, 1.0)));
        }
        // S: an iOS-like settings gear: fine teeth, ring, spokes, grey
        'S' => {
            doc.background = Variants::new(plate([0.8, 0.82, 0.86], [0.46, 0.48, 0.54]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#58627C\"/></linearGradient></defs><path d=\"M441.6 243.5 L461.8 247.7 L461.8 264.3 L441.6 268.5 L440.1 282.4 L459.1 290.7 L455.6 306.9 L434.9 306.8 L430.6 320.1 L447.4 332.2 L440.7 347.3 L420.5 342.9 L413.5 355.0 L427.4 370.3 L417.7 383.7 L398.8 375.2 L389.4 385.6 L399.9 403.4 L387.6 414.5 L370.9 402.2 L359.6 410.5 L366.1 430.1 L351.7 438.4 L338.0 422.9 L325.2 428.7 L327.5 449.2 L311.7 454.3 L301.5 436.3 L287.8 439.3 L285.8 459.8 L269.3 461.6 L263.0 441.9 L249.0 441.9 L242.7 461.6 L226.2 459.8 L224.2 439.3 L210.5 436.3 L200.3 454.3 L184.5 449.2 L186.8 428.7 L174.0 422.9 L160.3 438.4 L145.9 430.1 L152.4 410.5 L141.1 402.2 L124.4 414.5 L112.1 403.4 L122.6 385.6 L113.2 375.2 L94.3 383.7 L84.6 370.3 L98.5 355.0 L91.5 342.9 L71.3 347.3 L64.6 332.2 L81.4 320.1 L77.1 306.8 L56.4 306.9 L52.9 290.7 L71.9 282.4 L70.4 268.5 L50.2 264.3 L50.2 247.7 L70.4 243.5 L71.9 229.6 L52.9 221.3 L56.4 205.1 L77.1 205.2 L81.4 191.9 L64.6 179.8 L71.3 164.7 L91.5 169.1 L98.5 157.0 L84.6 141.7 L94.3 128.3 L113.2 136.8 L122.6 126.4 L112.1 108.6 L124.4 97.5 L141.1 109.8 L152.4 101.5 L145.9 81.9 L160.3 73.6 L174.0 89.1 L186.8 83.3 L184.5 62.8 L200.3 57.7 L210.5 75.7 L224.2 72.7 L226.2 52.2 L242.7 50.4 L249.0 70.1 L263.0 70.1 L269.3 50.4 L285.8 52.2 L287.8 72.7 L301.5 75.7 L311.7 57.7 L327.5 62.8 L325.2 83.3 L338.0 89.1 L351.7 73.6 L366.1 81.9 L359.6 101.5 L370.9 109.8 L387.6 97.5 L399.9 108.6 L389.4 126.4 L398.8 136.8 L417.7 128.3 L427.4 141.7 L413.5 157.0 L420.5 169.1 L440.7 164.7 L447.4 179.8 L430.6 191.9 L434.9 205.2 L455.6 205.1 L459.1 221.3 L440.1 229.6Z M416 256A160 160 0 1 0 96 256A160 160 0 1 0 416 256Z\" fill=\"url(#g)\" fill-rule=\"evenodd\" stroke=\"url(#g)\" stroke-width=\"6\" stroke-linejoin=\"round\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("inner".into(), svg("<defs><linearGradient id=\"d\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#6A7290\"/><stop offset=\"1\" stop-color=\"#262B3C\"/></linearGradient></defs><circle cx=\"256\" cy=\"256\" r=\"160\" fill=\"url(#d)\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("spokes".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#58627C\"/></linearGradient></defs><g transform=\"rotate(0 256 256)\"><rect x=\"244\" y=\"110\" width=\"24\" height=\"120\" rx=\"10\" fill=\"url(#m)\"/></g><g transform=\"rotate(120 256 256)\"><rect x=\"244\" y=\"110\" width=\"24\" height=\"120\" rx=\"10\" fill=\"url(#m)\"/></g><g transform=\"rotate(240 256 256)\"><rect x=\"244\" y=\"110\" width=\"24\" height=\"120\" rx=\"10\" fill=\"url(#m)\"/></g><circle cx=\"256\" cy=\"256\" r=\"134\" fill=\"none\" stroke=\"url(#m)\" stroke-width=\"20\"/><circle cx=\"256\" cy=\"256\" r=\"46\" fill=\"url(#m)\"/><circle cx=\"256\" cy=\"256\" r=\"18\" fill=\"#262B3C\"/>"), pr(flat, 1.0, 1.0)));
        }
        // T: white glass wrench on orange
        'T' => {
            doc.background = Variants::new(plate([1.0, 0.7, 0.3], [0.93, 0.36, 0.1]));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256) translate(256 256) scale(1.0) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>"), pr(g(0.9, 0.4), 0.96, 1.0)));
            dark = vec![("wrench", "#FFB52E", 1.0)];
        }
        // U: 3D metal gear with a dark 3D wrench across, blue
        'U' => {
            doc.background = Variants::new(plate([0.36, 0.62, 1.0], [0.1, 0.26, 0.76]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".45\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#58627C\"/></linearGradient></defs><path d=\"M410.4 222.5 L450.5 231.4 L450.5 280.6 L410.4 289.5 L388.9 341.5 L410.9 376.1 L376.1 410.9 L341.5 388.9 L289.5 410.4 L280.6 450.5 L231.4 450.5 L222.5 410.4 L170.5 388.9 L135.9 410.9 L101.1 376.1 L123.1 341.5 L101.6 289.5 L61.5 280.6 L61.5 231.4 L101.6 222.5 L123.1 170.5 L101.1 135.9 L135.9 101.1 L170.5 123.1 L222.5 101.6 L231.4 61.5 L280.6 61.5 L289.5 101.6 L341.5 123.1 L376.1 101.1 L410.9 135.9 L388.9 170.5Z M326 256A70 70 0 1 0 186 256A70 70 0 1 0 326 256Z\" fill=\"url(#m)\" fill-rule=\"evenodd\" stroke=\"url(#m)\" stroke-width=\"12\" stroke-linejoin=\"round\"/>"), pr(flat, 1.0, 1.0)));
            layers.push(("wrench".into(), svg("<defs><linearGradient id=\"d\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#6A7290\"/><stop offset=\"1\" stop-color=\"#262B3C\"/></linearGradient></defs><g transform=\"rotate(45 256 256) translate(256 256) scale(0.95) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"url(#d)\" stroke=\"url(#d)\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M236 186L242 186L244 340L238 340Z\" fill=\"#FFFFFF\" opacity=\".7\"/></g>"), pr(flat, 1.0, 1.0)));
        }
        // V: thin gear ring with a wrench inside, green
        'V' => {
            doc.background = Variants::new(plate([0.46, 0.88, 0.52], [0.06, 0.52, 0.36]));
            layers.push(("gear".into(), svg("<path d=\"M429.4 226.1 L461.0 235.3 L461.0 276.7 L429.4 285.9 L413.9 333.7 L434.0 359.7 L409.7 393.2 L378.7 382.2 L338.1 411.7 L339.0 444.5 L299.7 457.3 L281.1 430.2 L230.9 430.2 L212.3 457.3 L173.0 444.5 L173.9 411.7 L133.3 382.2 L102.3 393.2 L78.0 359.7 L98.1 333.7 L82.6 285.9 L51.0 276.7 L51.0 235.3 L82.6 226.1 L98.1 178.3 L78.0 152.3 L102.3 118.8 L133.3 129.8 L173.9 100.3 L173.0 67.5 L212.3 54.7 L230.9 81.8 L281.1 81.8 L299.7 54.7 L339.0 67.5 L338.1 100.3 L378.7 129.8 L409.7 118.8 L434.0 152.3 L413.9 178.3Z M406 256A150 150 0 1 0 106 256A150 150 0 1 0 406 256Z\" fill=\"#FFFFFF\" fill-rule=\"evenodd\" stroke=\"#FFFFFF\" stroke-width=\"8\" stroke-linejoin=\"round\"/>"), pr(g(0.8, 0.4), 0.7, 1.0)));
            layers.push(("wrench".into(), svg("<g transform=\"rotate(45 256 256) translate(256 256) scale(0.72) translate(-256 -256)\"><path d=\"M220 178L292 178L285 396L227 396Z M199.7 55.2L216.0 120.7A37 37 0 0 0 287.8 102.8L271.5 37.3A92 92 0 1 1 199.7 55.2Z M326 396A70 70 0 1 1 186 396A70 70 0 1 1 326 396Z M272.0 368.3 L240.0 368.3 L224.0 396.0 L240.0 423.7 L272.0 423.7 L288.0 396.0Z\" fill=\"#FFFFFF\" stroke=\"#FFFFFF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>"), pr(g(0.9, 0.3), 0.98, 1.0)));
            dark = vec![("gear", "#1E9B6E", 1.0), ("wrench", "#7BFFB0", 1.0)];
        }
        // 1: the current icon's geometry; current composition: teal plate, glass gear, white wrench
        '1' => {
            doc.background = Variants::new(plate([0.2, 0.86, 0.66], [0.05, 0.56, 0.46]));
            layers.push(("gear".into(), svg("<g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.8, 0.4), 0.55, 1.0)));
            layers.push(("handle".into(), svg("<g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.2), 0.97, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#0B6E58\" opacity=\"0.6\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("gear", "#1FA884", 1.0), ("handle", "#BFF5E2", 1.0), ("head", "#E6FFF6", 1.0)];
        }
        // 2: the current icon's geometry; blue-grey plate, glass gear, orange wrench
        '2' => {
            doc.background = Variants::new(plate([0.62, 0.68, 0.8], [0.24, 0.28, 0.42]));
            layers.push(("gear".into(), svg("<g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.8, 0.4), 0.6, 1.0)));
            layers.push(("handle".into(), svg("<g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"#FF9F1C\"/></g>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#7A3A00\" opacity=\"0.5\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"#FFB52E\"/></g>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            dark = vec![("gear", "#6A7898", 1.0)];
        }
        // 3: the current icon's geometry; indigo plate, glass gear, yellow wrench
        '3' => {
            doc.background = Variants::new(plate([0.52, 0.46, 1.0], [0.22, 0.14, 0.66]));
            layers.push(("gear".into(), svg("<g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.8, 0.4), 0.55, 1.0)));
            layers.push(("handle".into(), svg("<g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"#FFD23F\"/></g>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#7A5A00\" opacity=\"0.5\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"#FFE066\"/></g>"), pr(g(0.8, 0.1), 1.0, 1.0)));
            dark = vec![("gear", "#8B7CFF", 1.0)];
        }
        // 4: the current icon's geometry; white plate, 3D metal gear, 3D blue wrench
        '4' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"url(#m)\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("handle".into(), svg("<defs><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#9CC8FF\"/><stop offset=\".5\" stop-color=\"#4A90FF\"/><stop offset=\"1\" stop-color=\"#1E5FD0\"/></linearGradient></defs><g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"url(#b)\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#0A2A70\" opacity=\"0.5\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<defs><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#9CC8FF\"/><stop offset=\".5\" stop-color=\"#4A90FF\"/><stop offset=\"1\" stop-color=\"#1E5FD0\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"url(#b)\"/></g>"), pr(g(0.6, 0.0), 1.0, 1.0)));
        }
        // 5: the current icon's geometry; near black plate, dark 3D gear, orange 3D wrench
        '5' => {
            doc.background = Variants::new(plate([0.2, 0.21, 0.28], [0.03, 0.03, 0.06]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"d\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#6A7290\"/><stop offset=\"1\" stop-color=\"#262B3C\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"url(#d)\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("handle".into(), svg("<defs><linearGradient id=\"o\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD27A\"/><stop offset=\".5\" stop-color=\"#FF9F1C\"/><stop offset=\"1\" stop-color=\"#C45A00\"/></linearGradient></defs><g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"url(#o)\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#5A2400\" opacity=\"0.6\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<defs><linearGradient id=\"o\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFD27A\"/><stop offset=\".5\" stop-color=\"#FF9F1C\"/><stop offset=\"1\" stop-color=\"#C45A00\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"url(#o)\"/></g>"), pr(g(0.6, 0.0), 1.0, 1.0)));
        }
        // 6: the current icon's geometry; orange plate, glass gear, white wrench
        '6' => {
            doc.background = Variants::new(plate([1.0, 0.7, 0.3], [0.93, 0.36, 0.1]));
            layers.push(("gear".into(), svg("<g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.8, 0.4), 0.55, 1.0)));
            layers.push(("handle".into(), svg("<g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.2), 0.97, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#B04A00\" opacity=\"0.6\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.2), 1.0, 1.0)));
            dark = vec![("gear", "#C86A10", 1.0), ("handle", "#FFE2B8", 1.0), ("head", "#FFF0DC", 1.0)];
        }
        // 7: the current icon's geometry; teal plate, 3D metal gear and wrench
        '7' => {
            doc.background = Variants::new(plate([0.2, 0.86, 0.66], [0.05, 0.56, 0.46]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"k\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#B8F5D8\"/><stop offset=\".5\" stop-color=\"#4FD08A\"/><stop offset=\"1\" stop-color=\"#1E8E5A\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"url(#k)\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("handle".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"url(#m)\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#2A3248\" opacity=\"0.5\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"url(#m)\"/></g>"), pr(g(0.6, 0.0), 1.0, 1.0)));
        }
        // 8: the current icon's geometry; graphite plate, silver gear, white glass wrench
        '8' => {
            doc.background = Variants::new(plate([0.46, 0.5, 0.6], [0.12, 0.13, 0.2]));
            layers.push(("gear".into(), svg("<defs><linearGradient id=\"m\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\".5\" stop-color=\"#B8C2D6\"/><stop offset=\"1\" stop-color=\"#5A6480\"/></linearGradient></defs><g transform=\"scale(8)\"><path d=\"m30.6 4c-3.1024 0-5.6 2.4976-5.6 5.6v2.625a21 21 0 0 0-6.622656 3.825391l-2.275-1.3125c-2.686757-1.5512-6.099581-0.635977-7.6507812 2.050781l-1.4 2.422656c-1.5512 2.686758-0.6359759 6.099581 2.0507812 7.650781l2.264063 1.307032a21 21 0 0 0-0.366407 3.830859 21 21 0 0 0 0.366407 3.830859l-2.264063 1.307032c-2.6867571 1.5512-3.6019812 4.964023-2.0507812 7.650781l1.4 2.422656c1.5512002 2.686758 4.9640242 3.601981 7.6507812 2.050781l2.258593-1.304296a21 21 0 0 0 13.639063 5.042187 21 21 0 0 0 13.622657-5.050391l2.275 1.3125c2.686757 1.5512 6.09958 0.635977 7.65078-2.050781l1.4-2.422656c1.5512-2.686758 0.635977-6.099581-2.05078-7.650781l-2.264063-1.307032a21 21 0 0 0 0.366406-3.830859 21 21 0 0 0-0.366406-3.830859l2.264063-1.307032c2.686757-1.5512 3.60198-4.964023 2.05078-7.650781l-1.4-2.422656c-1.5512-2.686758-4.964023-3.601981-7.65078-2.050781l-2.258594 1.304296a21 21 0 0 0-6.639063-3.814453v-2.627734c0-3.1024-2.4976-5.6-5.6-5.6z\" fill=\"url(#m)\"/></g>"), pr(flat, 0.9, 1.0)));
            layers.push(("handle".into(), svg("<g transform=\"scale(8)\"><rect x=\"25\" y=\"37.6\" width=\"14\" height=\"22.4\" rx=\"5.6\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.3), 0.95, 1.0)));
            layers.push(("slot".into(), svg("<g transform=\"scale(8)\"><rect x=\"29\" y=\"40.2\" width=\"6\" height=\"16.8\" rx=\"3\" fill=\"#1A2030\" opacity=\"0.5\"/></g>"), pr(flat, 1.0, 1.0)));
            layers.push(("head".into(), svg("<g transform=\"scale(8)\"><path d=\"m38 19.367188v9.632812l-6 4-6-4v-9.619141c-4.864353 2.309266-7.993068 7.20808-8 12.619141 0 7.731985 6.268014 14 14 14s14-6.268015 14-14c-0.002725-5.415462-3.131436-10.322092-8-12.632812z\" fill=\"#FFFFFF\"/></g>"), pr(g(0.9, 0.3), 0.97, 1.0)));
            dark = vec![("handle", "#D6DEEE", 1.0), ("head", "#FFFFFF", 1.0)];
        }
        // F: coloured knobs on a white plate
        'F' => {
            doc.background = Variants::new(plate([0.99, 0.99, 0.99], [0.894, 0.902, 0.894]));
            let cols = ["#FF5A5F", "#FFB52E", "#3DD16A", "#2F8CFF"];
            let ys = [150, 300, 220, 350];
            for k in 0..4 {
                let x = 112 + k * 96;
                layers.push((format!("rail {k}"), svg(&format!("<rect x=\"{}\" y=\"84\" width=\"28\" height=\"344\" rx=\"14\" fill=\"#C9CED6\"/>", x - 14)), pr(flat, 1.0, 1.0)));
                layers.push((format!("knob {k}"), svg(&format!("<circle cx=\"{x}\" cy=\"{}\" r=\"44\" fill=\"{}\"/>", ys[k], cols[k])), pr(g(0.8, 0.0), 1.0, 1.0)));
            }
        }
        _ => unreachable!(),
    }
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name, kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    darken(&mut doc, &dark);
    doc
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(2).is_some_and(|a| a == "save") {
        let mut doc = build(args[3].chars().next().unwrap());
        if let Ok(n) = std::env::var("RENAME") { doc.name = n; }
        match icondoc::save_generated(&doc).unwrap() { true => println!("saved"), false => eprintln!("edited since, not overwritten (see icons-proposed/)") }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let looks = [Appearance::Default, Appearance::Dark, Appearance::ClearLight, Appearance::TintedLight];
    let n = 200u32;
    let vs: Vec<char> = std::env::var("VARS").unwrap_or("ABCDEF".into()).chars().collect();
    let mut out = image::RgbaImage::from_pixel(n * 4 + 100, (n + 20) * vs.len() as u32 + 20, image::Rgba([70, 80, 100, 255]));
    for (row, v) in vs.iter().enumerate() {
        let doc = build(*v);
        for (k, look) in looks.iter().enumerate() {
            let img = r.render(&doc, *look, n);
            image::imageops::overlay(&mut out, &img, 20 + k as i64 * (n as i64 + 20), 20 + row as i64 * (n as i64 + 20));
        }
    }
    out.save(&args[1]).unwrap();
}
