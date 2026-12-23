//! Files in and out: where a document lives (the icon library, a file of its own, or nowhere yet), pictures brought in as
//! layers, and the pictures written out.

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::metadata::Orientation as Turn;
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, RgbaImage};
use memrium_core::icondoc::{self, Appearance, Canvas, IconContext, IconDoc, Kind, Layer, Node, Props, Variants};
use memrium_core::iconrender::{self, load_tune, Renderer};
use std::path::{Path, PathBuf};

/// A picture is kept in a document with at most this many pixels a side: as many as a canvas can have.
const PICTURE_SIDE: u32 = Canvas::MOST;
/// Nothing bigger is read.
const MOST: u64 = 256 << 20;

/// Where a document is saved as it is worked on.
#[derive(Clone, Debug, PartialEq)]
pub enum Home {
    /// the icon library: it is written into the icon theme too
    Library,
    /// a file the user chose
    File(PathBuf),
    /// no place yet: kept as a draft, so that nothing is lost, until it is given one
    Draft,
}

/// What the open dialogs offer.
pub const PICTURES: &[&str] = &["*.svg", "*.png", "*.jpg", "*.jpeg", "*.webp", "*.gif", "*.bmp", "*.tif", "*.tiff", "*.ico"];

pub fn is_document(p: &Path) -> bool {
    icondoc::is_document(p)
}

fn has_extension(p: &Path, any: &[&str]) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| any.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

pub fn drafts_dir() -> PathBuf {
    icondoc::docs_dir().with_file_name("icons-drafts")
}

pub fn draft_path(name: &str) -> PathBuf {
    drafts_dir().join(icondoc::doc_path(name).file_name().unwrap_or_default()).with_extension("sommerso")
}

/// The drafts, the newest first.
pub fn drafts() -> Vec<PathBuf> {
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(drafts_dir())
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| is_document(p)).filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).collect())
        .unwrap_or_default();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all.into_iter().map(|a| a.1).collect()
}

/// A name neither the library nor a draft has: `wanted`, or `wanted-2`...
pub fn free_name(wanted: &str) -> String {
    let taken = |n: &str| icondoc::doc_path(n).exists() || draft_path(n).exists();
    let base = if wanted.trim().is_empty() { "Untitled" } else { wanted.trim() };
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base}-{i}")).find(|n| !taken(n)).unwrap_or_default()
}

pub fn stem(p: &Path) -> String {
    p.file_stem().map_or_else(|| "Untitled".into(), |s| s.to_string_lossy().into_owned())
}

// ------------------------------------------------------------------------------------------------------- bringing in

/// The nodes of a picture file: the shapes of an SVG, or one layer holding the picture.
pub fn picture_nodes(path: &Path) -> Result<Vec<Node>, String> {
    picture(path).map(|p| p.0)
}

/// Those nodes, and the canvas as big as the picture (a drawing has no pixels, and is in the square).
fn picture(path: &Path) -> Result<(Vec<Node>, Canvas), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MOST {
        return Err("the file is too big".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if has_extension(path, &["svg"]) {
        let text = String::from_utf8(bytes).map_err(|_| "this is not an SVG picture")?;
        return iconrender::import_svg(&stem(path), &text).map(|d| (d.nodes, Canvas::WHOLE)).map_err(String::from);
    }
    let (svg, canvas) = picture_svg(&bytes)?;
    Ok((vec![Node { id: 1, name: stem(path), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props::default()) }) }], canvas))
}

/// A layer that is a picture: the whole picture inside the canvas, the right way up. A file that can be kept as it is is
/// not packed again, so nothing of it is lost. With the canvas that is just that picture.
fn picture_svg(bytes: &[u8]) -> Result<(String, Canvas), String> {
    let err = |e: image::ImageError| format!("the picture cannot be read: {e}");
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let format = reader.format();
    let mut dec = reader.into_decoder().map_err(err)?;
    let turn = dec.orientation().unwrap_or(Turn::NoTransforms);
    let (w, h) = dec.dimensions();
    let kept = match format {
        Some(ImageFormat::Png) => Some("image/png"),
        Some(ImageFormat::Jpeg) => Some("image/jpeg"),
        Some(ImageFormat::WebP) => Some("image/webp"),
        _ => None,
    };
    // (a file kept as it is may lie on its side: the drawing turns it)
    let (mime, data, w, h, turn) = match kept.filter(|_| w.max(h) <= PICTURE_SIDE) {
        Some(m) => {
            // (read through once: a damaged file is refused here, not drawn as nothing later)
            DynamicImage::from_decoder(dec).map_err(err)?;
            (m, bytes.to_vec(), w, h, turn)
        }
        None => {
            let mut img = DynamicImage::from_decoder(dec).map_err(err)?;
            img.apply_orientation(turn);
            if img.width().max(img.height()) > PICTURE_SIDE {
                img = img.resize(PICTURE_SIDE, PICTURE_SIDE, image::imageops::FilterType::Lanczos3);
            }
            let img = img.to_rgba8();
            let mut out = Vec::new();
            image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(&img, img.width(), img.height(), ExtendedColorType::Rgba8).map_err(err)?;
            ("image/webp", out, img.width(), img.height(), Turn::NoTransforms)
        }
    };
    let on_side = matches!(turn, Turn::Rotate90 | Turn::Rotate270 | Turn::Rotate90FlipH | Turn::Rotate270FlipH);
    let canvas = if on_side { Canvas::of(h, w) } else { Canvas::of(w, h) };
    let [x, y, dw, dh] = canvas.frame.map(|v| v * 512.0);
    // (how the file's own left to right and top to bottom go in the picture, and where its corner comes to be)
    let (iw, ih) = if on_side { (dh, dw) } else { (dw, dh) };
    let turned = match turn {
        Turn::NoTransforms => None,
        Turn::FlipHorizontal => Some(([-1, 0, 0, 1], [x + dw, y])),
        Turn::Rotate180 => Some(([-1, 0, 0, -1], [x + dw, y + dh])),
        Turn::FlipVertical => Some(([1, 0, 0, -1], [x, y + dh])),
        Turn::Rotate90 => Some(([0, 1, -1, 0], [x + dw, y])),
        Turn::Rotate270 => Some(([0, -1, 1, 0], [x, y + dh])),
        Turn::Rotate90FlipH => Some(([0, 1, 1, 0], [x, y])),
        Turn::Rotate270FlipH => Some(([0, -1, -1, 0], [x + dw, y + dh])),
    };
    let place = match turned {
        None => format!("x=\"{x}\" y=\"{y}\""),
        Some(([a, b, c, d], [e, f])) => format!("transform=\"matrix({a} {b} {c} {d} {e} {f})\""),
    };
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 512 512\"><image {place} width=\"{iw}\" height=\"{ih}\" xlink:href=\"data:{mime};base64,{}\"/></svg>",
        memrium_core::sommerso::to_base64(&data)
    );
    Ok((svg, canvas))
}

/// The nodes with ids of their own in `doc`, put on top of what is there; the ids of the new outermost ones.
pub fn place(doc: &mut IconDoc, mut nodes: Vec<Node>) -> Vec<u32> {
    fn number(n: &mut Node, doc: &mut IconDoc) {
        n.id = doc.fresh_id();
        if let Kind::Group(g) = &mut n.kind {
            g.children.iter_mut().for_each(|c| number(c, doc));
        }
    }
    nodes.iter_mut().for_each(|n| number(n, doc));
    let ids = nodes.iter().map(|n| n.id).collect();
    doc.nodes.extend(nodes);
    ids
}

/// A new document made of a picture. It has no plate and no border: it looks like the picture until something is changed.
pub fn picture_document(path: &Path) -> Result<IconDoc, String> {
    let (nodes, canvas) = picture(path)?;
    let mut d = IconDoc::new(&free_name(&stem(path)));
    d.canvas = canvas;
    d.margin = 0.0;
    d.context = IconContext::Picture;
    place(&mut d, nodes);
    Ok(d)
}

// ------------------------------------------------------------------------------------------------------- writing out

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    WebP,
    Jpeg,
    Ico,
    Icns,
}

impl Format {
    pub const ALL: [Format; 5] = [Format::Png, Format::WebP, Format::Jpeg, Format::Ico, Format::Icns];

    pub fn label(self) -> &'static str {
        ["PNG", "WebP", "JPEG", "ICO", "ICNS"][self as usize]
    }

    pub fn extension(self) -> &'static str {
        ["png", "webp", "jpg", "ico", "icns"][self as usize]
    }

    /// What it is for, in a line.
    pub fn about(self) -> &'static str {
        match self {
            Format::Png => "Lossless, with transparency",
            Format::WebP => "Lossless, with transparency, smaller than PNG",
            Format::Jpeg => "No transparency: drawn on white",
            Format::Ico => "Windows and favicons: 16 to 256 pixels in one file",
            Format::Icns => "macOS: 16 to 1024 pixels in one file",
        }
    }

    /// Does the file hold all its sizes, so that there is none to choose?
    pub fn has_sizes(self) -> bool {
        matches!(self, Format::Ico | Format::Icns)
    }

    pub fn of(path: &Path) -> Option<Format> {
        Format::ALL.into_iter().find(|f| has_extension(path, &[f.extension()])).or_else(|| has_extension(path, &["jpeg"]).then_some(Format::Jpeg))
    }
}

pub const SIZES: [u32; 6] = [64, 128, 256, 512, 1024, 2048];

/// The size a document is written in when nobody says: a picture's own, for an icon 1024.
pub fn own_size(doc: &IconDoc) -> u32 {
    if doc.context == IconContext::Picture && doc.canvas != Canvas::WHOLE { doc.canvas.size[0].max(doc.canvas.size[1]) } else { 1024 }
}

/// What the Export window asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Export {
    pub format: Format,
    pub size: u32,
    /// every look, a file each, in a folder
    pub all_looks: bool,
}

impl Default for Export {
    fn default() -> Export {
        Export { format: Format::Png, size: 1024, all_looks: false }
    }
}

/// The path with the extension of the format, whatever was typed.
pub fn with_extension(path: &Path, f: Format) -> PathBuf {
    if Format::of(path) == Some(f) {
        return path.to_path_buf();
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(f.extension());
    path.with_file_name(name)
}

/// The picture in the middle of a square of `n` pixels, for the formats that hold icons.
fn square(r: &mut Renderer, doc: &IconDoc, look: Appearance, n: u32) -> RgbaImage {
    let img = r.render_canvas(doc, look, n);
    if img.dimensions() == (n, n) {
        return img;
    }
    let mut out = RgbaImage::new(n, n);
    let at = |v: u32| ((n - v) / 2) as i64;
    image::imageops::replace(&mut out, &img, at(img.width()), at(img.height()));
    out
}

/// The document in one look, as the bytes of a file.
pub fn encode(r: &mut Renderer, doc: &IconDoc, look: Appearance, e: &Export) -> Result<Vec<u8>, String> {
    let err = |e: image::ImageError| e.to_string();
    let mut out = Vec::new();
    match e.format {
        Format::Png => out = png(&r.render_canvas(doc, look, e.size))?,
        Format::WebP => {
            let img = r.render_canvas(doc, look, e.size);
            image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(&img, img.width(), img.height(), ExtendedColorType::Rgba8).map_err(err)?;
        }
        Format::Jpeg => {
            let img = r.render_canvas(doc, look, e.size);
            let rgb = image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
                let p = img.get_pixel(x, y);
                image::Rgb([0, 1, 2].map(|i| ((p[i] as u32 * p[3] as u32 + 255 * (255 - p[3] as u32) + 127) / 255) as u8))
            });
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).encode_image(&rgb).map_err(err)?;
        }
        Format::Ico => {
            let mut frames = Vec::new();
            for n in [16, 24, 32, 48, 64, 128, 256] {
                frames.push(IcoFrame::as_png(&square(r, doc, look, n), n, n, ExtendedColorType::Rgba8).map_err(err)?);
            }
            IcoEncoder::new(&mut out).encode_images(&frames).map_err(err)?;
        }
        Format::Icns => {
            let mut body = Vec::new();
            // (the type of each entry says its size; those with an @2x name are the same picture for a dense screen)
            for (kinds, n) in [(&[b"icp4"][..], 16), (&[b"icp5", b"ic11"], 32), (&[b"ic12"], 64), (&[b"ic07"], 128), (&[b"ic08", b"ic13"], 256), (&[b"ic09", b"ic14"], 512), (&[b"ic10"], 1024)] {
                let png = png(&square(r, doc, look, n))?;
                for kind in kinds {
                    body.extend_from_slice(*kind);
                    body.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
                    body.extend_from_slice(&png);
                }
            }
            out.extend_from_slice(b"icns");
            out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
            out.extend_from_slice(&body);
        }
    }
    Ok(out)
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Written beside the file first and moved over it, so that a failure leaves the old one whole.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_file_name(format!(".{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not write {}: {e}", path.display())
    })
}

/// A document, or a picture as a document.
pub fn read(path: &Path) -> Result<IconDoc, String> {
    if is_document(path) {
        Ok(icondoc::load(path)?)
    } else if memrium_core::appleicon::is_icon_dir(path) {
        Ok(memrium_core::appleicon::import(path, &memrium_core::iconrender::palette())?)
    } else {
        picture_document(path)
    }
}

/// `--export <in> <out> [pixels]`: without a window, for scripts. The format is that of the name of `out`.
pub fn export_command(args: &[String]) -> Result<(), String> {
    let [from, to, rest @ ..] = args else { return Err("usage: --export <document or picture> <file.png|webp|jpg|ico|icns> [pixels]".into()) };
    let (from, to) = (Path::new(from), Path::new(to));
    let format = Format::of(to).ok_or("the name must end in .png, .webp, .jpg, .ico or .icns")?;
    let doc = read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let size = match rest.first() {
        None => own_size(&doc),
        Some(s) => s.parse().ok().filter(|n| (16..=Canvas::MOST).contains(n)).ok_or("the size is 16 to 8192 pixels")?,
    };
    let mut r = Renderer::new();
    r.tune = load_tune();
    write(to, &encode(&mut r, &doc, Appearance::Default, &Export { format, size, all_looks: false })?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_becomes_a_layer_that_looks_the_same_and_every_format_holds_it() {
        // wide: red on the left, blue on the right
        let photo = RgbaImage::from_fn(400, 200, |x, _| image::Rgba(if x < 200 { [230, 20, 20, 255] } else { [20, 20, 230, 255] }));
        let mut doc = IconDoc::new("photo");
        doc.margin = 0.0;
        doc.context = IconContext::Picture;
        let (svg, _) = picture_svg(&png(&photo).unwrap()).unwrap();
        place(&mut doc, vec![Node { id: 1, name: "photo".into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props::default()) }) }]);
        let mut r = Renderer::new();
        r.tune = iconrender::GlassTune::default();
        let img = r.render_cpu(&doc, Appearance::Default, 256);
        assert_eq!(img.get_pixel(128, 10)[3], 0, "above the photo there is nothing");
        let (a, b) = (img.get_pixel(60, 128), img.get_pixel(200, 128));
        assert!(a[0] > 200 && a[2] < 50 && b[2] > 200 && b[0] < 50, "{a:?} {b:?}");

        for format in Format::ALL {
            let bytes = encode(&mut r, &doc, Appearance::Default, &Export { format, size: 64, all_looks: false }).unwrap();
            if format == Format::Icns {
                assert_eq!(&bytes[..4], b"icns");
                assert_eq!(u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len());
                let (mut at, mut kinds) = (8, 0);
                while at < bytes.len() {
                    let len = u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                    image::load_from_memory_with_format(&bytes[at + 8..at + len], ImageFormat::Png).unwrap();
                    (at, kinds) = (at + len, kinds + 1);
                }
                assert_eq!(kinds, 10);
                continue;
            }
            let back = image::load_from_memory(&bytes).unwrap().to_rgba8();
            assert_eq!(back.width(), if format == Format::Ico { 256 } else { 64 }, "{format:?}");
            let p = back.get_pixel(back.width() / 4, back.height() / 2);
            assert!(p[0] > 190 && p[2] < 70, "{format:?} {p:?}");
            assert_eq!(back.get_pixel(back.width() / 2, 1)[3] == 0, format != Format::Jpeg, "{format:?}");
        }
    }

    #[test]
    fn a_photo_goes_out_as_it_came_in_and_a_crop_is_a_part_of_it() {
        // (odd sides, and no two pixels alike: half a pixel off would show)
        let photo = RgbaImage::from_fn(301, 180, |x, y| image::Rgba([(x * 200 / 301) as u8, (y * 255 / 180) as u8, ((x / 7 + y / 5) % 2 * 200) as u8, 255]));
        let path = std::env::temp_dir().join(format!("sommerso-photo-{}.png", std::process::id()));
        photo.save(&path).unwrap();
        let mut doc = picture_document(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((doc.canvas.size, own_size(&doc)), ([301, 180], 301));
        let mut r = Renderer::new();
        let far = |a: &RgbaImage, b: &RgbaImage| a.pixels().zip(b.pixels()).flat_map(|(p, q)| (0..4).map(move |i| p[i].abs_diff(q[i]))).max().unwrap();
        let out = r.render_canvas(&doc, Appearance::Default, 301);
        assert_eq!(out.dimensions(), (301, 180));
        assert!(far(&out, &photo) <= 1, "off by {}", far(&out, &photo));

        let side = doc.canvas.side();
        assert_eq!(side, 301.0);
        let top = doc.canvas.frame[1] * side;
        doc.canvas = Canvas::framed([50.0 / side, (top + 20.0) / side, 121.0 / side, 80.0 / side], side);
        assert_eq!((doc.canvas.size, doc.canvas.side().round()), ([121, 80], 301.0));
        let out = r.render_canvas(&doc, Appearance::Default, 121);
        let part = image::imageops::crop_imm(&photo, 50, 20, 121, 80).to_image();
        assert_eq!(out.dimensions(), (121, 80));
        assert!(far(&out, &part) <= 1, "off by {}", far(&out, &part));
        // an icon file is square whatever the picture is
        let ico = encode(&mut r, &doc, Appearance::Default, &Export { format: Format::Ico, size: 0, all_looks: false }).unwrap();
        assert_eq!(image::load_from_memory(&ico).unwrap().to_rgba8().dimensions(), (256, 256));
    }

    #[test]
    fn a_big_photo_lying_on_its_side_is_kept_as_it_is_and_shown_upright() {
        // (four colours in the corners, wider than the old limit; the tag says how to turn it)
        let photo = image::RgbImage::from_fn(2600, 1300, |x, y| image::Rgb(match (x < 1300, y < 650) { (true, true) => [220, 30, 30], (false, true) => [30, 220, 30], (true, false) => [30, 30, 220], _ => [220, 220, 30] }));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&photo).unwrap();
        for tag in 1..=8u8 {
            let mut exif = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
            exif.extend([tag, 0, 0, 0, 0, 0, 0]);
            let bytes = [&jpeg[..2], &exif, &jpeg[2..]].concat();
            let mut want = DynamicImage::ImageRgb8(photo.clone());
            want.apply_orientation(Turn::from_exif(tag).unwrap());
            let want = want.to_rgba8();
            let (svg, canvas) = picture_svg(&bytes).unwrap();
            assert!(svg.contains(&memrium_core::sommerso::to_base64(&bytes)), "the file itself is kept");
            assert_eq!((canvas.size[0], canvas.size[1]), want.dimensions(), "{tag}");
            let mut doc = IconDoc::new("photo");
            (doc.margin, doc.context, doc.canvas) = (0.0, IconContext::Picture, canvas);
            place(&mut doc, vec![Node { id: 1, name: "photo".into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(Props::default()) }) }]);
            let out = Renderer::new().render_canvas(&doc, Appearance::Default, 2600);
            assert_eq!(out.dimensions(), want.dimensions());
            for (x, y) in [(300, 300), (out.width() - 300, 300), (300, out.height() - 300), (out.width() - 300, out.height() - 300)] {
                let (p, q) = (out.get_pixel(x, y), want.get_pixel(x, y));
                assert!((0..4).all(|k| p[k].abs_diff(q[k]) < 8), "{tag} at {x} {y}: {p:?} {q:?}");
            }
        }
    }

    #[test]
    fn the_extension_follows_the_format() {
        assert_eq!(with_extension(Path::new("/a/x.png"), Format::Png), Path::new("/a/x.png"));
        assert_eq!(with_extension(Path::new("/a/x.JPEG"), Format::Jpeg), Path::new("/a/x.JPEG"));
        assert_eq!(with_extension(Path::new("/a/v1.2"), Format::Icns), Path::new("/a/v1.2.icns"));
    }
}
