//! Recreates a reference icon (a purple podcast microphone on rings, from a screenshot the user gave as the target of
//! how glass should look) as a document, so our rendering can be compared with it (`ref_compare`).
//! `ref_podcasts <out.memicon>` writes the document (outside the public icon repository: it is somebody else's design).
use memrium_de::icondoc::{self, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{body}</svg>")
}

fn main() {
    let out = std::env::args().nth(1).expect("output path");
    let mut doc = IconDoc::new("podcasts-reference");
    doc.margin = 0.0;
    doc.background = Variants::new(Background {
        shape: Shape::Squircle,
        fill: FillKind::Gradient,
        top: [0.569, 0.239, 0.753],
        bottom: [0.478, 0.208, 0.631],
        glass: Glass { enabled: true, specular: 0.6, shadow_amount: 0.35, ..Glass::default() },
    });
    let glass = |specular: f32, translucency: f32, shadow: f32| Glass { enabled: true, specular, bevel: 0.0, bevel_width: 0.45, blur: 0.2, refraction: 0.3, translucency, shadow_amount: shadow, ..Glass::default() };
    let still = |g: Glass, op: f32| Props { glass: g, opacity: op, ..Props::default() };
    // rings: a fill, and a rim that is light on the top and dark below (as on the reference), not a flat disc
    let ring = |id: &str, cy: f32, r: f32, top: &str, bottom: &str, lit: &str, dark: &str| svg(&format!(
        "<defs><linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{top}\"/><stop offset=\"1\" stop-color=\"{bottom}\"/></linearGradient>\
         <linearGradient id=\"{id}r\" x1=\"0.4\" y1=\"0\" x2=\"0.6\" y2=\"1\"><stop offset=\"0\" stop-color=\"{lit}\"/><stop offset=\"0.3\" stop-color=\"{lit}\" stop-opacity=\".3\"/><stop offset=\"0.55\" stop-color=\"{lit}\" stop-opacity=\"0\"/><stop offset=\"0.85\" stop-color=\"{lit}\" stop-opacity=\"0\"/><stop offset=\"1\" stop-color=\"{lit}\" stop-opacity=\".4\"/></linearGradient></defs>\
         <circle cx=\"256\" cy=\"{cy}\" r=\"{r}\" fill=\"url(#{id})\"/>\
         <circle cx=\"256\" cy=\"{cy}\" r=\"{}\" fill=\"none\" stroke=\"{dark}\" stroke-opacity=\".85\" stroke-width=\"2.8\"/>\
         <circle cx=\"256\" cy=\"{cy}\" r=\"{}\" fill=\"none\" stroke=\"url(#{id}r)\" stroke-width=\"2.2\"/>", r - 1.2, r - 3.4));
    let outer = ring("o", 237.1, 189.1, "#BA66E8", "#9650C4", "#EBB0FF", "#5F2290");
    let inner = ring("i", 234.8, 118.9, "#E48DFF", "#BC68E6", "#FAD0FF", "#7A2FA8");
    let dot = svg("<defs><linearGradient id=\"d\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FBEFFF\"/><stop offset=\"1\" stop-color=\"#EBD2F8\"/></linearGradient></defs><circle cx=\"256\" cy=\"229.5\" r=\"45.6\" fill=\"url(#d)\"/><circle cx=\"256\" cy=\"229.5\" r=\"44.6\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\".7\" stroke-width=\"2\"/>");
    // the capsule narrows to the bottom: top arc, straight tapering sides, round bottom
    let body = "M207.4 334.4A48.15 48.15 0 0 1 303.7 334.4L296 415A40.5 44 0 0 1 215 415Z";
    let pill = svg(&format!("<defs><linearGradient id=\"p\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#F4E4FD\"/><stop offset=\"0.5\" stop-color=\"#E2C6F2\"/><stop offset=\"1\" stop-color=\"#C9A0DD\"/></linearGradient>\
        <linearGradient id=\"pr\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#FFFFFF\" stop-opacity=\".95\"/><stop offset=\"0.3\" stop-color=\"#FFFFFF\" stop-opacity=\".35\"/><stop offset=\"0.6\" stop-color=\"#FFFFFF\" stop-opacity=\"0\"/></linearGradient></defs>\
        <path d=\"{body}\" transform=\"translate(0 .6)\" fill=\"none\" stroke=\"#5E2189\" stroke-opacity=\".7\" stroke-width=\"4\"/><path d=\"{body}\" fill=\"url(#p)\"/><path d=\"{body}\" fill=\"none\" stroke=\"url(#pr)\" stroke-width=\"2.6\"/>"));
    // the break across the capsule: lighter above a curved line, with a light edge on it
    let band = svg("<defs><clipPath id=\"c\"><path d=\"M207.4 334.4A48.15 48.15 0 0 1 303.7 334.4L296 415A40.5 44 0 0 1 215 415Z\"/></clipPath></defs><g clip-path=\"url(#c)\"><path d=\"M200 300H312V340Q300 339 292 343Q256 356 220 343Q212 339 200 340Z\" fill=\"#FFFFFF\" fill-opacity=\".3\"/><path d=\"M214 341Q222 343 230 347Q256 357 282 347Q290 343 298 341\" fill=\"none\" stroke=\"#F7DCFF\" stroke-opacity=\".6\" stroke-width=\"2.2\"/></g>");
    let cap = svg("<path d=\"M225 412Q256 406 287 412L290 427A34.5 28 0 0 1 221 427Z\" fill=\"#9A6BB5\" fill-opacity=\".55\" stroke=\"#F1DDFA\" stroke-opacity=\".8\" stroke-width=\"2.4\"/>");
    let layers = [
        ("outer ring", outer, still(Glass::default(), 1.0)),
        ("inner ring", inner, still(Glass::default(), 1.0)),
        ("dot", dot, still(Glass::default(), 1.0)),
        ("capsule", pill, still(Glass::default(), 1.0)),
        ("capsule break", band, still(Glass::default(), 1.0)),
        ("capsule tray", cap, still(Glass::default(), 1.0)),
    ];
    for (name, body, props) in layers {
        let id = doc.next_id;
        doc.next_id += 1;
        doc.nodes.push(Node { id, name: name.into(), kind: Kind::Layer(Layer { svg: (body).into(), props: Variants::new(props) }) });
    }
    icondoc::save(std::path::Path::new(&out), &doc).unwrap();
    println!("saved {out}");
}
