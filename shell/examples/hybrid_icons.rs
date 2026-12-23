//! Icons made of flat layers and 3D objects together: `hybrid_icons <out dir> [px]`. Writes each as a `.memicon`
//! document and a sheet of them (the default and the dark look) as `sheet.png`.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, ShadowKind, Variants};
use memrium_de::iconrender::{load_tune, Renderer};
use memrium_de::solid::{outlines, Form, Material, Solid};
use std::f32::consts::TAU;

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

/// Only a soft shadow under the layer, as the drawn objects of the icons have.
fn shadowed(amount: f32) -> Glass {
    Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow: ShadowKind::Neutral, shadow_amount: amount, ..Glass::default() }
}

/// No glass at all (on, but with nothing in it: a layer with the glass off is dressed in the theme's glass in the
/// default look).
fn plain() -> Glass {
    Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow: ShadowKind::None, shadow_amount: 0.0, ..Glass::default() }
}

fn add(doc: &mut IconDoc, name: &str, svg: String, glass: Glass, scale: f32, offset: [f32; 2]) {
    let id = doc.fresh_id();
    doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props { scale, offset, glass, ..Props::default() }) }) });
}

/// A 3D object as a layer: `radius` is how far it reaches from the middle of the icon, in the 512 units of the drawings.
fn add_solid(doc: &mut IconDoc, name: &str, s: &Solid, reach: f32, radius: f32, glass: Glass) {
    // (the renderer draws a unit of the object's world as 0.43 of the layer's size)
    add(doc, name, s.to_svg(), glass, radius / 512.0 / (reach * 0.43), [0.0, 0.0]);
}

/// A circle as a path, drawn one way round or the other (a hole goes the other way).
fn circle_path(cx: f32, cy: f32, r: f32, back: bool) -> String {
    let w = if back { 1 } else { 0 };
    format!("M{} {cy} A{r} {r} 0 1 {w} {} {cy} A{r} {r} 0 1 {w} {} {cy} Z", cx - r, cx + r, cx - r)
}

/// A clock: a 3D bezel round a flat dial, flat hands with soft shadows, and a 3D hub.
fn clock() -> IconDoc {
    let mut d = IconDoc::new("accessories-clock-hybrid");
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(0xffb43d), bottom: hex(0xf27800), glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() }, ..Background::default() });
    let (outer, inner) = (214.0, 184.0);
    // the dial, a little larger than the opening so that the bezel sits over its edge
    add(&mut d, "dial", svg(&format!(
        "<defs><radialGradient id=\"d\" cx=\".5\" cy=\".38\" r=\".62\"><stop offset=\"0\" stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#EEE7DC\"/></radialGradient></defs><circle cx=\"256\" cy=\"256\" r=\"{}\" fill=\"url(#d)\"/>",
        inner + 8.0
    )), plain(), 1.0, [0.0, 0.0]);
    // the marks of the hours: the quarters longer and bolder
    let mut ticks = String::new();
    for i in 0..12 {
        let a = TAU * i as f32 / 12.0;
        let quarter = i % 3 == 0;
        let (r0, r1) = (if quarter { 140.0 } else { 152.0 }, 168.0);
        let (s, c) = a.sin_cos();
        ticks += &format!(
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
            256.0 + s * r0, 256.0 - c * r0, 256.0 + s * r1, 256.0 - c * r1,
            if quarter { "#4A4541" } else { "#A39C94" }, if quarter { 11 } else { 7 }
        );
    }
    add(&mut d, "hour marks", svg(&ticks), plain(), 1.0, [0.0, 0.0]);
    // ten past ten, as clocks are shown
    let hand = |deg: f32, len: f32, back: f32, w: f32, colour: &str| {
        let (s, c) = deg.to_radians().sin_cos();
        format!(
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{colour}\" stroke-width=\"{w}\" stroke-linecap=\"round\"/>",
            256.0 - s * back, 256.0 + c * back, 256.0 + s * len, 256.0 - c * len
        )
    };
    add(&mut d, "hour hand", svg(&hand(305.0, 100.0, 0.0, 22.0, "#3A3A3C")), shadowed(0.45), 1.0, [0.0, 0.0]);
    add(&mut d, "minute hand", svg(&hand(60.0, 148.0, 0.0, 16.0, "#3A3A3C")), shadowed(0.45), 1.0, [0.0, 0.0]);
    add(&mut d, "second hand", svg(&hand(165.0, 158.0, 34.0, 6.0, "#FF3B30")), shadowed(0.35), 1.0, [0.0, 0.0]);
    // the bezel: a round ring with thickness, over the edge of the dial
    let ring = outlines(&svg(&format!("<path fill-rule=\"evenodd\" d=\"{} {}\"/>", circle_path(256.0, 256.0, outer, false), circle_path(256.0, 256.0, inner, true)))).unwrap().0;
    let bezel = Solid { form: Form::Extrude, rings: ring, material: Material::Plastic, colour: hex(0xfaf6f0), depth: 0.22, bevel: 1.0, turn: 0.0, tilt: 0.0, light: 60.0, fringe: 0.0, ..Solid::default() };
    add_solid(&mut d, "bezel", &bezel, 0.9, outer, shadowed(0.5));
    // the hub: a little ball the hands turn on
    let hub = Solid { form: Form::Sphere, material: Material::Plastic, colour: hex(0xff5a3c), turn: 0.0, tilt: 0.0, light: 60.0, fringe: 0.0, ..Solid::default() };
    add_solid(&mut d, "hub", &hub, 0.88, 16.0, shadowed(0.4));
    d
}

/// A record: a 3D disc of black vinyl with flat grooves, shine and label over it, and a 3D spindle.
fn record() -> IconDoc {
    let mut d = IconDoc::new("memrium-endorphin-hybrid");
    d.margin = 0.0;
    d.background = Variants::new(Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: hex(0xf2506e), bottom: hex(0xc21e4a), glass: Glass { enabled: true, specular: 0.5, shadow_amount: 0.35, ..Glass::default() }, ..Background::default() });
    let outer = 206.0;
    let disc = outlines(&svg(&format!(r#"<path fill-rule="evenodd" d="{} {}"/>"#, circle_path(256.0, 256.0, outer, false), circle_path(256.0, 256.0, 9.0, true)))).unwrap().0;
    let vinyl = Solid { form: Form::Extrude, rings: disc, material: Material::Plastic, colour: hex(0x2c2c30), depth: 0.1, bevel: 0.6, turn: 0.0, tilt: 0.0, light: 60.0, fringe: 0.0, ..Solid::default() };
    add_solid(&mut d, "vinyl", &vinyl, 0.9, outer, shadowed(0.55));
    // the grooves: fine rings, a little lighter than the vinyl
    let mut grooves = String::new();
    let mut r = 84.0f32;
    while r < 192.0 {
        let o = if (r as i32 / 4) % 5 == 0 { 0.10 } else { 0.05 };
        grooves += &format!(r##"<circle cx="256" cy="256" r="{r:.1}" fill="none" stroke="#FFFFFF" stroke-opacity="{o:.2}" stroke-width="1.6"/>"##);
        r += 4.5;
    }
    add(&mut d, "grooves", svg(&grooves), plain(), 1.0, [0.0, 0.0]);
    // the light caught by the grooves: two wedges across from each other
    let wedge = |a0: f32, a1: f32| {
        let p = |a: f32, r: f32| {
            let a = a.to_radians();
            (256.0 + r * a.cos(), 256.0 + r * a.sin())
        };
        let (x0, y0) = p(a0, 196.0);
        let (x1, y1) = p(a1, 196.0);
        format!("M256 256 L{x0:.1} {y0:.1} A196 196 0 0 1 {x1:.1} {y1:.1} Z")
    };
    let shine = format!(
        r##"<defs><radialGradient id="s" cx=".5" cy=".5" r=".5"><stop offset=".4" stop-color="#FFFFFF" stop-opacity="0"/><stop offset="1" stop-color="#FFFFFF" stop-opacity=".22"/></radialGradient></defs><path d="{} {}" fill="url(#s)"/>"##,
        wedge(-80.0, -40.0),
        wedge(100.0, 140.0)
    );
    add(&mut d, "shine", svg(&shine), plain(), 1.0, [0.0, 0.0]);
    // the label
    let label = r##"<defs><linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFC46B"/><stop offset="1" stop-color="#F78A2F"/></linearGradient></defs><circle cx="256" cy="256" r="70" fill="url(#l)"/><circle cx="256" cy="256" r="52" fill="none" stroke="#FFFFFF" stroke-opacity=".35" stroke-width="3"/>"##;
    add(&mut d, "label", svg(label), shadowed(0.2), 1.0, [0.0, 0.0]);
    // the spindle: a little steel ball
    let spindle = Solid { form: Form::Sphere, material: Material::Metal, colour: hex(0xe8ecf2), rough: 0.1, turn: 0.0, tilt: 0.0, light: 60.0, fringe: 0.0, ..Solid::default() };
    add_solid(&mut d, "spindle", &spindle, 0.88, 13.0, shadowed(0.4));
    d
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("hybrid_icons <out dir> [px]"));
    let n: u32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(512);
    std::fs::create_dir_all(&out).unwrap();
    let docs = vec![clock(), record()];
    let mut r = Renderer::new();
    r.tune = load_tune();
    r.cpu = true;
    let gap = n / 16;
    let mut sheet = image::RgbaImage::from_pixel((n + gap) * 2 * docs.len() as u32 + gap, n + 2 * gap, image::Rgba([96, 112, 140, 255]));
    for (i, d) in docs.iter().enumerate() {
        icondoc::save(&out.join(format!("{}.memicon", d.name)), d).unwrap();
        let x = gap + i as u32 * 2 * (n + gap);
        image::imageops::overlay(&mut sheet, &r.render(d, Appearance::Default, n), x as i64, gap as i64);
        image::imageops::overlay(&mut sheet, &r.render(d, Appearance::Dark, n), (x + n + gap) as i64, gap as i64);
    }
    sheet.save(out.join("sheet.png")).unwrap();
}
