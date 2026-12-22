//! Files in and out: where a document lives (the icon library, a file of its own, or nowhere yet), pictures brought in as
//! layers, and the pictures written out.

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, RgbaImage};
use memrium_core::icondoc::{self, Appearance, IconContext, IconDoc, Kind, Layer, Node, Props, Variants};
use memrium_core::iconrender::{self, GlassTune, Renderer};
use std::path::{Path, PathBuf};

/// A picture is kept in a document with at most this many pixels a side.
const PICTURE_SIDE: u32 = 2048;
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
    has_extension(p, &["memicon"])
}

fn has_extension(p: &Path, any: &[&str]) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| any.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

pub fn drafts_dir() -> PathBuf {
    icondoc::docs_dir().with_file_name("icons-drafts")
}

pub fn draft_path(name: &str) -> PathBuf {
    drafts_dir().join(icondoc::doc_path(name).file_name().unwrap_or_default())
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
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MOST {
        return Err("the file is too big".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if has_extension(path, &["svg"]) {
        let text = String::from_utf8(bytes).map_err(|_| "this is not an SVG picture")?;
        return iconrender::import_svg(&stem(path), &text).map(|d| d.nodes);
    }
    let svg = picture_svg(&bytes)?;
    Ok(vec![Node { id: 1, name: stem(path), kind: Kind::Layer(Layer { svg, props: Variants::new(Props::default()) }) }])
}

/// A layer that is a picture: the whole picture inside the canvas, the right way up. A file that can be kept as it is is
/// not packed again, so nothing of it is lost.
fn picture_svg(bytes: &[u8]) -> Result<String, String> {
    let err = |e: image::ImageError| format!("the picture cannot be read: {e}");
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let format = reader.format();
    let mut dec = reader.into_decoder().map_err(err)?;
    let turn = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let (w, h) = dec.dimensions();
    let mime = match format {
        Some(ImageFormat::Png) => Some("image/png"),
        Some(ImageFormat::Jpeg) => Some("image/jpeg"),
        Some(ImageFormat::WebP) => Some("image/webp"),
        _ => None,
    };
    let (mime, data, w, h) = match mime {
        Some(m) if turn == image::metadata::Orientation::NoTransforms && w.max(h) <= PICTURE_SIDE => {
            // (read through once: a damaged file is refused here, not drawn as nothing later)
            DynamicImage::from_decoder(dec).map_err(err)?;
            (m, bytes.to_vec(), w, h)
        }
        _ => {
            let mut img = DynamicImage::from_decoder(dec).map_err(err)?;
            img.apply_orientation(turn);
            if img.width().max(img.height()) > PICTURE_SIDE {
                img = img.resize(PICTURE_SIDE, PICTURE_SIDE, image::imageops::FilterType::Lanczos3);
            }
            let mut out = Vec::new();
            img.to_rgba8().write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png).map_err(err)?;
            ("image/png", out, img.width(), img.height())
        }
    };
    let k = 512.0 / w.max(h) as f32;
    let (dw, dh) = (w as f32 * k, h as f32 * k);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 512 512\"><image x=\"{}\" y=\"{}\" width=\"{dw}\" height=\"{dh}\" xlink:href=\"data:{mime};base64,{}\"/></svg>",
        (512.0 - dw) / 2.0,
        (512.0 - dh) / 2.0,
        base64(&data)
    ))
}

fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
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
    let nodes = picture_nodes(path)?;
    let mut d = IconDoc::new(&free_name(&stem(path)));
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

/// The document in one look, as the bytes of a file.
pub fn encode(r: &mut Renderer, doc: &IconDoc, look: Appearance, e: &Export) -> Result<Vec<u8>, String> {
    let err = |e: image::ImageError| e.to_string();
    let mut out = Vec::new();
    match e.format {
        Format::Png => out = png(&r.render(doc, look, e.size))?,
        Format::WebP => {
            let img = r.render(doc, look, e.size);
            image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(&img, img.width(), img.height(), ExtendedColorType::Rgba8).map_err(err)?;
        }
        Format::Jpeg => {
            let img = r.render(doc, look, e.size);
            let rgb = image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
                let p = img.get_pixel(x, y);
                image::Rgb([0, 1, 2].map(|i| ((p[i] as u32 * p[3] as u32 + 255 * (255 - p[3] as u32) + 127) / 255) as u8))
            });
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).encode_image(&rgb).map_err(err)?;
        }
        Format::Ico => {
            let mut frames = Vec::new();
            for n in [16, 24, 32, 48, 64, 128, 256] {
                frames.push(IcoFrame::as_png(&r.render(doc, look, n), n, n, ExtendedColorType::Rgba8).map_err(err)?);
            }
            IcoEncoder::new(&mut out).encode_images(&frames).map_err(err)?;
        }
        Format::Icns => {
            let mut body = Vec::new();
            // (the type of each entry says its size; those with an @2x name are the same picture for a dense screen)
            for (kinds, n) in [(&[b"icp4"][..], 16), (&[b"icp5", b"ic11"], 32), (&[b"ic12"], 64), (&[b"ic07"], 128), (&[b"ic08", b"ic13"], 256), (&[b"ic09", b"ic14"], 512), (&[b"ic10"], 1024)] {
                let png = png(&r.render(doc, look, n))?;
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
        icondoc::load(path)
    } else if memrium_core::appleicon::is_icon_dir(path) {
        memrium_core::appleicon::import(path)
    } else {
        picture_document(path)
    }
}

/// `--export <in> <out> [pixels]`: without a window, for scripts. The format is that of the name of `out`.
pub fn export_command(args: &[String]) -> Result<(), String> {
    let [from, to, rest @ ..] = args else { return Err("usage: --export <document or picture> <file.png|webp|jpg|ico|icns> [pixels]".into()) };
    let (from, to) = (Path::new(from), Path::new(to));
    let format = Format::of(to).ok_or("the name must end in .png, .webp, .jpg, .ico or .icns")?;
    let size = match rest.first() {
        None => 1024,
        Some(s) => s.parse().ok().filter(|n| (16..=2048).contains(n)).ok_or("the size is 16 to 2048 pixels")?,
    };
    let doc = read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    write(to, &encode(&mut r, &doc, Appearance::Default, &Export { format, size, all_looks: false })?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_padded() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }

    #[test]
    fn a_photo_becomes_a_layer_that_looks_the_same_and_every_format_holds_it() {
        // wide: red on the left, blue on the right
        let photo = RgbaImage::from_fn(400, 200, |x, _| image::Rgba(if x < 200 { [230, 20, 20, 255] } else { [20, 20, 230, 255] }));
        let mut doc = IconDoc::new("photo");
        doc.margin = 0.0;
        doc.context = IconContext::Picture;
        let svg = picture_svg(&png(&photo).unwrap()).unwrap();
        place(&mut doc, vec![Node { id: 1, name: "photo".into(), kind: Kind::Layer(Layer { svg, props: Variants::new(Props::default()) }) }]);
        let mut r = Renderer::new();
        r.tune = GlassTune::default();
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
    fn the_extension_follows_the_format() {
        assert_eq!(with_extension(Path::new("/a/x.png"), Format::Png), Path::new("/a/x.png"));
        assert_eq!(with_extension(Path::new("/a/x.JPEG"), Format::Jpeg), Path::new("/a/x.JPEG"));
        assert_eq!(with_extension(Path::new("/a/v1.2"), Format::Icns), Path::new("/a/v1.2.icns"));
    }
}
