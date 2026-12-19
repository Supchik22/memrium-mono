//! Taking things out of what is on screen, a video's picture too: Alt+click cuts out the object under the pointer,
//! and "Read Text or QR Code" asks for a rectangle and copies what it says. The engine hands the page's picture over
//! (`snap`), the models run in `memrium_vision`.

use crate::Web;
use chebrium::app::{Host, Waker};
use chebrium::ui::Ui;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// cut out what is at the point
    Object,
    /// read the rectangle
    Text,
    /// take the rectangle as a picture, for an extension
    Area,
}

/// The pointer's part: what is wanted, and where it was pressed and is now (window logical px).
pub struct Aim {
    pub kind: Kind,
    pub from: Option<[f32; 2]>,
    pub to: [f32; 2],
}

/// What came of it.
pub enum Got {
    Text(String),
    Picture { png: Vec<u8>, saved: Option<PathBuf> },
    /// the rectangle as a file, for an extension
    Area(PathBuf),
    Nothing(String),
}

#[derive(Default)]
pub struct Capture {
    pub aim: Option<Aim>,
    /// waiting for the engine's picture: what for, and the rectangle in the picture's pixels
    pub(crate) asked: Option<(Kind, [f32; 4])>,
    got: Option<Receiver<Got>>,
    pub waker: Option<Waker>,
}

/// The part `r` of a BGRA picture as straight RGBA; `None` when nothing of it is inside.
fn crop(bgra: &[u8], w: usize, h: usize, r: [f32; 4]) -> Option<(Vec<u8>, usize, usize)> {
    let (x0, y0) = (r[0].max(0.0) as usize, r[1].max(0.0) as usize);
    let (x1, y1) = (((r[0] + r[2]).max(0.0) as usize).min(w), ((r[1] + r[3]).max(0.0) as usize).min(h));
    if x1 <= x0 || y1 <= y0 || bgra.len() < w * h * 4 {
        return None;
    }
    let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 {
        for p in bgra[(y * w + x0) * 4..(y * w + x1) * 4].chunks_exact(4) {
            out.extend([p[2], p[1], p[0], 255]);
        }
    }
    Some((out, x1 - x0, y1 - y0))
}

/// What the QR codes of a picture say.
fn codes(rgba: &[u8], w: usize, h: usize) -> Vec<String> {
    let grey = |x: usize, y: usize| {
        let p = &rgba[(y * w + x) * 4..];
        ((u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) / 10) as u8
    };
    rqrr::PreparedImage::prepare_from_greyscale(w, h, grey).detect_grids().iter().filter_map(|g| g.decode().ok().map(|d| d.1)).collect()
}

fn helper() -> Result<memrium_vision::client::Helper, String> {
    memrium_vision::client::Helper::start(&memrium_core::fsops::own_program("memrium_vision"))
}

fn read(rgba: &[u8], w: usize, h: usize) -> Got {
    // a code says exactly what it holds; else the letters are read
    let found = codes(rgba, w, h);
    if !found.is_empty() {
        return Got::Text(found.join("\n"));
    }
    match helper().and_then(|mut v| v.read(rgba, w, h)) {
        Ok(lines) if lines.is_empty() => Got::Nothing(chebrium::i18n::tr("No text found there").into_owned()),
        Ok(lines) => Got::Text(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")),
        Err(e) => Got::Nothing(e),
    }
}

fn keep(png: &[u8]) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("HOME")?).join("Pictures/Cut outs");
    std::fs::create_dir_all(&dir).ok()?;
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    let file = dir.join(format!("cutout-{at}.png"));
    std::fs::write(&file, png).ok()?;
    Some(file)
}

/// The area as a picture in the runtime folder, for an extension that asked.
fn keep_area(rgba: Vec<u8>, w: usize, h: usize) -> Got {
    let dir = crate::extensions::folder();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("area-{at}.png"));
    let made = std::fs::create_dir_all(&dir).ok().and_then(|()| {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        image::RgbaImage::from_raw(w as u32, h as u32, rgba)?.save(&file).ok()
    });
    match made {
        Some(()) => Got::Area(file),
        None => Got::Nothing(chebrium::i18n::tr("The area's picture could not be saved").into_owned()),
    }
}

fn cut_out(rgba: &[u8], w: usize, h: usize, at: [f32; 2]) -> Got {
    let found = helper().and_then(|mut v| {
        v.picture(rgba, w, h)?;
        v.lift(at, 0.9)
    });
    match found {
        Ok(Some(c)) => {
            let mut png = std::io::Cursor::new(Vec::new());
            match c.image.write_to(&mut png, image::ImageFormat::Png) {
                Ok(()) => {
                    let png = png.into_inner();
                    let saved = keep(&png);
                    Got::Picture { png, saved }
                }
                Err(e) => Got::Nothing(e.to_string()),
            }
        }
        Ok(None) => Got::Nothing(chebrium::i18n::tr("No object found there").into_owned()),
        Err(e) => Got::Nothing(e),
    }
}

impl Web {
    fn said_of_capture(&mut self, text: String) {
        self.notice = Some((text, std::time::Instant::now()));
    }

    pub(crate) fn aim(&mut self, kind: Kind) {
        self.capture.aim = Some(Aim { kind, from: None, to: [0.0; 2] });
        match kind {
            Kind::Text => self.said_of_capture(chebrium::i18n::tr("Drag over the text or the code").into_owned()),
            Kind::Area => self.said_of_capture(chebrium::i18n::tr("Drag over the area").into_owned()),
            Kind::Object => {}
        }
    }

    /// A press, a move or a release while something is aimed at; `p` in the window's logical pixels.
    pub(crate) fn aim_pointer(&mut self, p: [f32; 2], pressed: bool, released: bool, scale: f32) {
        let page = self.page;
        let Some(aim) = &mut self.capture.aim else { return };
        aim.to = p;
        if pressed {
            aim.from = Some(p);
        }
        let (true, Some(from)) = (released, aim.from) else { return };
        let kind = aim.kind;
        self.capture.aim = None;
        let px = |v: f32, origin: f32| (v - origin) * scale;
        let r = match kind {
            // the point, and how much picture there is around it is the whole of it
            Kind::Object => [px(from[0], page[0]), px(from[1], page[1]), 0.0, 0.0],
            Kind::Text | Kind::Area => [px(from[0].min(p[0]), page[0]), px(from[1].min(p[1]), page[1]), (p[0] - from[0]).abs() * scale, (p[1] - from[1]).abs() * scale],
        };
        if kind != Kind::Object && (r[2] < 8.0 || r[3] < 8.0) {
            return;
        }
        self.capture.asked = Some((kind, r));
        if kind == Kind::Area {
            self.extensions.last_area = Some(r);
        }
        self.tell(format_args!("snap"));
    }

    /// The same rectangle of the page, taken again (the page may be another by now).
    pub(crate) fn retake(&mut self, r: [f32; 4]) {
        self.capture.asked = Some((Kind::Area, r));
        self.tell(format_args!("snap"));
    }

    /// The engine's picture of the page is in its file.
    pub(crate) fn snapped(&mut self, bgra: Option<Vec<u8>>, w: u32, h: u32) {
        let Some((kind, r)) = self.capture.asked.take() else { return };
        let (w, h) = (w as usize, h as usize);
        let Some(bgra) = bgra.filter(|b| w > 0 && b.len() == w * h * 4) else {
            let why = chebrium::i18n::tr("The page's picture could not be taken").into_owned();
            self.extension_area_failed(&why);
            return self.said_of_capture(why);
        };
        self.said_of_capture(chebrium::i18n::tr("Looking…").into_owned());
        let (say, got) = channel();
        self.capture.got = Some(got);
        let waker = self.capture.waker.clone();
        std::thread::spawn(move || {
            let found = match kind {
                Kind::Text => match crop(&bgra, w, h, r) {
                    Some((rgba, cw, ch)) => read(&rgba, cw, ch),
                    None => Got::Nothing(String::new()),
                },
                Kind::Area => match crop(&bgra, w, h, r) {
                    Some((rgba, cw, ch)) => keep_area(rgba, cw, ch),
                    None => Got::Nothing(String::new()),
                },
                Kind::Object => match crop(&bgra, w, h, [0.0, 0.0, w as f32, h as f32]) {
                    Some((rgba, ..)) => cut_out(&rgba, w, h, [r[0], r[1]]),
                    None => Got::Nothing(String::new()),
                },
            };
            let _ = say.send(found);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    /// What the thread found, to the clipboard.
    pub(crate) fn take_capture(&mut self, host: &mut Host) {
        let Some(found) = self.capture.got.as_ref().and_then(|r| r.try_recv().ok()) else { return };
        self.capture.got = None;
        match found {
            Got::Text(t) => {
                self.said_of_capture(chebrium::i18n::trf("Copied: {}", &[t.chars().take(60).collect::<String>().replace('\n', " ")]));
                host.copy = Some(t);
            }
            Got::Picture { png, saved } => {
                host.copy_image = Some(png);
                let place = saved.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
                self.said_of_capture(chebrium::i18n::trf("The cut-out is copied {}", &[place]));
            }
            Got::Area(file) => self.extension_area(file),
            Got::Nothing(why) => {
                self.extension_area_failed(&why);
                self.said_of_capture(why);
            }
        }
        host.redraw = true;
    }

    /// The rectangle being drawn.
    pub(crate) fn draw_aim(&self, ui: &mut Ui<'_>) {
        let Some(Aim { kind: Kind::Text | Kind::Area, from: Some(a), to: b }) = self.capture.aim else { return };
        let r = [a[0].min(b[0]), a[1].min(b[1]), (b[0] - a[0]).abs(), (b[1] - a[1]).abs()];
        ui.fill(r, 3.0, ui.accent, 0.22);
        for edge in [[r[0], r[1], r[2], 1.5], [r[0], r[1] + r[3] - 1.5, r[2], 1.5], [r[0], r[1], 1.5, r[3]], [r[0] + r[2] - 1.5, r[1], 1.5, r[3]]] {
            ui.fill(edge, 0.0, ui.accent, 0.9);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The models on a real picture of a page: `SNAP=file W=800 H=600 cargo test -- --ignored snap`.
    #[test]
    #[ignore]
    fn snap() {
        let env = |k: &str| std::env::var(k).unwrap();
        let (w, h): (usize, usize) = (env("W").parse().unwrap(), env("H").parse().unwrap());
        let (rgba, w, h) = crop(&std::fs::read(env("SNAP")).unwrap(), w, h, [0.0, 0.0, w as f32, h as f32]).unwrap();
        match read(&rgba, w, h) {
            Got::Text(t) => println!("read: {t:?}"),
            Got::Nothing(why) => println!("read nothing: {why}"),
            _ => {}
        }
        let cut = helper().and_then(|mut v| {
            v.picture(&rgba, w, h)?;
            v.lift([400.0, 380.0], 0.9)
        });
        match cut {
            Ok(Some(c)) => println!("cut {}x{} at {:?}", c.image.width(), c.image.height(), c.origin),
            Ok(None) => println!("cut nothing"),
            Err(e) => println!("cut failed: {e}"),
        }
    }

    #[test]
    fn a_crop_stays_inside_and_turns_the_colours() {
        let bgra: Vec<u8> = (0..4 * 3).flat_map(|i| [i, 100, 200, 7]).collect();
        let (rgba, w, h) = crop(&bgra, 4, 3, [2.0, 1.0, 10.0, 10.0]).unwrap();
        assert_eq!((w, h, &rgba[..4]), (2, 2, &[200, 100, 6, 255][..]));
        assert!(crop(&bgra, 4, 3, [4.0, 0.0, 2.0, 2.0]).is_none());
        assert!(crop(&bgra[..8], 4, 3, [0.0, 0.0, 2.0, 2.0]).is_none());
    }
}
