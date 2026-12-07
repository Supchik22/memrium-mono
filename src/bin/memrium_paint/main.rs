//! Memrium Paint: a small bitmap editor in the style of Windows' Paint (ribbon with Home / View tabs, a colour
//! palette, shapes, zoom). A Chebrium program like `memrium_term`: it paints its whole window itself and hands it to the
//! runtime as one picture; the compositor draws the window frame.

mod doc;
#[path = "../memrium_term/fonts.rs"]
mod fonts;

use chebrium::canvas::{Canvas, Rgb};
use doc::{hsv_to_rgb, rgb_to_hsv, Doc, Tool};
use fonts::Fonts;
use chebrium::lucide;
use chebrium::appmenu::{Item, Menu};
use chebrium::app::{self, Config, Decorations, Host, KeyEvent, Keysym, Modifiers, PointerEvt, PointerKind};
use chebrium::picture::Pic;
use std::path::PathBuf;
use std::sync::Arc;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

const TAB_H: f32 = 26.0;
const RIB_H: f32 = 100.0;
const STATUS_H: f32 = 24.0;
const MARGIN: f32 = 14.0;

const INK: Rgb = [0x1e, 0x2b, 0x3c];
const MUTED: Rgb = [0x56, 0x66, 0x7e];
/// Colours of the ribbon: the Aero look (glossy blue-white) or the Windows 10 one (flat grey and white).
#[derive(Clone, Copy)]
struct Pal {
    line: Rgb,
    sel_fill: Rgb,
    sel_line: Rgb,
    hover_fill: Rgb,
    hover_line: Rgb,
    tab_top: Rgb,
    tab_bot: Rgb,
    rib_top: Rgb,
    rib_bot: Rgb,
    area_top: Rgb,
    area_bot: Rgb,
    status_top: Rgb,
    status_bot: Rgb,
    file_btn: Rgb,
    file_btn_hot: Rgb,
    tab_sel: Rgb,
}

impl Pal {
    fn win7() -> Pal {
        Pal {
            line: [0xa5, 0xb6, 0xcc],
            sel_fill: [0xff, 0xe9, 0xa8],
            sel_line: [0xe0, 0xb0, 0x40],
            hover_fill: [0xd9, 0xea, 0xfb],
            hover_line: [0x8f, 0xb4, 0xe0],
            tab_top: [0xe9, 0xf0, 0xf9],
            tab_bot: [0xdb, 0xe5, 0xf3],
            rib_top: [0xf8, 0xfb, 0xff],
            rib_bot: [0xdc, 0xe7, 0xf5],
            area_top: [0xc9, 0xd6, 0xe8],
            area_bot: [0xe3, 0xea, 0xf4],
            status_top: [0xe9, 0xf0, 0xf9],
            status_bot: [0xd8, 0xe3, 0xf2],
            file_btn: [0x2a, 0x5c, 0xaa],
            file_btn_hot: [0x3a, 0x74, 0xc8],
            tab_sel: [0xf8, 0xfb, 0xff],
        }
    }

    fn win10() -> Pal {
        Pal {
            line: [0xda, 0xdb, 0xdc],
            sel_fill: [0xcc, 0xe4, 0xf7],
            sel_line: [0x99, 0xc9, 0xef],
            hover_fill: [0xe5, 0xf1, 0xfb],
            hover_line: [0xcc, 0xe4, 0xf7],
            tab_top: [0xff, 0xff, 0xff],
            tab_bot: [0xff, 0xff, 0xff],
            rib_top: [0xf5, 0xf6, 0xf7],
            rib_bot: [0xf5, 0xf6, 0xf7],
            area_top: [0xe6, 0xe6, 0xe6],
            area_bot: [0xe6, 0xe6, 0xe6],
            status_top: [0xf0, 0xf0, 0xf0],
            status_bot: [0xf0, 0xf0, 0xf0],
            file_btn: [0x19, 0x79, 0xca],
            file_btn_hot: [0x2b, 0x8c, 0xdc],
            tab_sel: [0xf5, 0xf6, 0xf7],
        }
    }
}

/// the Aero Paint palette: two rows of ten
const PALETTE: [Rgb; 20] = [
    [0, 0, 0], [127, 127, 127], [136, 0, 21], [237, 28, 36], [255, 127, 39], [255, 242, 0], [34, 177, 76], [0, 162, 232], [63, 72, 204], [163, 73, 164],
    [255, 255, 255], [195, 195, 195], [185, 122, 87], [255, 174, 201], [255, 201, 14], [239, 228, 176], [181, 230, 29], [153, 217, 234], [112, 146, 190], [200, 191, 231],
];
const SIZES: [f32; 6] = [1.0, 2.0, 4.0, 6.0, 10.0, 16.0];

type R = [f32; 4];

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn inside(p: (f32, f32), r: R) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Tab(u8),
    Menu,
    MenuNew,
    MenuSave,
    MenuExit,
    SetTool(Tool),
    SetSize(f32),
    Outline,
    Fill,
    Undo,
    Redo,
    New,
    Save,
    Pick(usize),
    Select(u8),
    EditColours,
    PickerSv,
    PickerHue,
    PickerClose,
    ZoomIn,
    ZoomOut,
    Zoom100,
    ZoomSlider,
    Resize,
    MenuOpen,
    MenuSaveAs,
    PromptOk,
    PromptCancel,
    Crop,
    Copy,
    Paste,
    Rotate,
    Style(bool),
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Stroke { right: bool, last: (f32, f32) },
    Shape { right: bool, start: (f32, f32) },
    Resize,
    Sv,
    Hue,
    Zoom,
    Select { start: (f32, f32) },
}

/// The text being typed with the Text tool (at image position `pos`).
struct TextEdit {
    pos: (i32, i32),
    buf: String,
}

#[derive(Clone, Copy, PartialEq)]
enum PromptKind {
    Open,
    SaveAs,
}

/// A small modal box asking for a file path.
struct Prompt {
    kind: PromptKind,
    text: String,
}

struct Picker {
    open: bool,
    h: f32,
    s: f32,
    v: f32,
}

struct Paint {
    doc: Doc,
    path: Option<PathBuf>,
    modified: bool,
    tool: Tool,
    size: f32,
    outline: bool,
    fill: bool,
    c1: Rgb,
    c2: Rgb,
    edit_sel: u8,
    tab: u8,
    menu: bool,
    zoom: f32,
    pan: (f32, f32),
    picker: Picker,
    drag: Option<Drag>,
    base: Option<Vec<u8>>,
    /// the selected rectangle (x, y, w, h) in picture pixels
    sel: Option<[i32; 4]>,
    text: Option<TextEdit>,
    prompt: Option<Prompt>,
    /// the Windows 10 look of the ribbon (remembered in ~/.config/memrium/paint-style)
    style10: bool,
    /// a text that was typed and then left by a click: the app (which owns the fonts) draws it into the picture
    pending_text: Option<TextEdit>,
    cursor: Option<(i32, i32)>,
    status: String,
    mouse: (f32, f32),
    hits: Vec<(R, Act)>,
}

impl Paint {
    fn new(doc: Doc, path: Option<PathBuf>) -> Paint {
        Paint {
            doc,
            path,
            modified: false,
            tool: Tool::Pencil,
            size: 2.0,
            outline: true,
            fill: false,
            c1: [0, 0, 0],
            c2: [255, 255, 255],
            edit_sel: 1,
            tab: 0,
            menu: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
            picker: Picker { open: false, h: 0.0, s: 0.0, v: 0.0 },
            drag: None,
            base: None,
            sel: None,
            text: None,
            prompt: None,
            style10: std::fs::read_to_string(memrium_de::theme::config_dir().join("paint-style")).map(|t| t.trim() == "10").unwrap_or(false) || std::env::var("MEMRIUM_PAINT_STYLE").as_deref() == Ok("10"),
            pending_text: None,
            cursor: None,
            status: String::new(),
            mouse: (-1.0, -1.0),
            hits: Vec::new(),
        }
    }

    fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into());
        format!("{}{} - Paint", if self.modified { "*" } else { "" }, name)
    }

    fn area(&self, w: f32, h: f32) -> R {
        [0.0, TAB_H + RIB_H, w, (h - TAB_H - RIB_H - STATUS_H).max(10.0)]
    }

    fn origin(&self, area: R) -> (f32, f32) {
        (area[0] + MARGIN - self.pan.0, area[1] + MARGIN - self.pan.1)
    }

    fn to_image(&self, p: (f32, f32), area: R) -> (f32, f32) {
        let o = self.origin(area);
        ((p.0 - o.0) / self.zoom, (p.1 - o.1) / self.zoom)
    }

    fn clamp_pan(&mut self, area: R) {
        let max_x = (self.doc.w as f32 * self.zoom + 2.0 * MARGIN + 12.0 - area[2]).max(0.0);
        let max_y = (self.doc.h as f32 * self.zoom + 2.0 * MARGIN + 12.0 - area[3]).max(0.0);
        self.pan = (self.pan.0.clamp(0.0, max_x), self.pan.1.clamp(0.0, max_y));
    }

    fn set_zoom(&mut self, z: f32, area: R) {
        // keep the middle of the view where it is
        let mid = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
        let img = self.to_image(mid, area);
        self.zoom = z.clamp(0.125, 8.0);
        let o = (mid.0 - img.0 * self.zoom, mid.1 - img.1 * self.zoom);
        self.pan = (area[0] + MARGIN - o.0, area[1] + MARGIN - o.1);
        self.clamp_pan(area);
    }

    fn colours(&self, right: bool) -> (Rgb, Rgb) {
        if right { (self.c2, self.c1) } else { (self.c1, self.c2) }
    }

    fn new_picture(&mut self) {
        self.doc = Doc::new(self.doc.w.max(64), self.doc.h.max(64));
        self.path = None;
        self.modified = false;
        self.pan = (0.0, 0.0);
        self.status = "New picture".into();
    }

    fn save(&mut self) {
        let path = match &self.path {
            Some(p) => p.clone(),
            None => {
                let dir = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join("Pictures");
                let _ = std::fs::create_dir_all(&dir);
                let mut p = dir.join("Untitled.png");
                let mut n = 2;
                while p.exists() {
                    p = dir.join(format!("Untitled {n}.png"));
                    n += 1;
                }
                p
            }
        };
        match self.doc.save(&path) {
            Ok(()) => {
                self.status = format!("Saved {}", path.display());
                self.path = Some(path);
                self.modified = false;
            }
            Err(e) => self.status = format!("Could not save: {e}"),
        }
    }

    fn prompt_accept(&mut self) {
        let Some(p) = self.prompt.take() else { return };
        let text = p.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let path = match text.strip_prefix("~/") {
            Some(rest) => home_dir().join(rest),
            None => PathBuf::from(&text),
        };
        match p.kind {
            PromptKind::Open => match Doc::load(&path) {
                Ok(d) => {
                    self.doc = d;
                    self.path = Some(path);
                    self.modified = false;
                    self.sel = None;
                    self.pan = (0.0, 0.0);
                    self.status = "Opened".into();
                }
                Err(e) => self.status = format!("Could not open: {e}"),
            },
            PromptKind::SaveAs => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                self.path = Some(path);
                self.save();
            }
        }
    }

    fn crop_selection(&mut self) {
        if let Some([x, y, w, h]) = self.sel {
            self.doc.snapshot();
            if self.doc.crop(x, y, w, h) {
                self.modified = true;
                self.pan = (0.0, 0.0);
            }
            self.sel = None;
        }
    }

    /// Copy the selection (or the whole picture) to the Wayland clipboard as a PNG.
    fn copy(&mut self) {
        let region = match self.sel {
            Some([x, y, w, h]) => self.doc.region(x, y, w, h),
            None => self.doc.region(0, 0, self.doc.w as i32, self.doc.h as i32),
        };
        let Some((w, h, px)) = region else { return };
        let Some(png) = doc::encode_png(w, h, &px) else { return };
        use std::io::Write;
        match std::process::Command::new("wl-copy").args(["--type", "image/png"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            Ok(mut c) => {
                if let Some(mut stdin) = c.stdin.take() {
                    let _ = stdin.write_all(&png);
                }
                self.status = "Copied".into();
            }
            Err(_) => self.status = "Copying needs wl-copy (wl-clipboard)".into(),
        }
    }

    /// Paste a picture from the clipboard at the top-left of the selection (or of the picture).
    fn paste(&mut self) {
        let out = std::process::Command::new("wl-paste").args(["--type", "image/png"]).stderr(std::process::Stdio::null()).output();
        let Ok(out) = out else {
            self.status = "Pasting needs wl-paste (wl-clipboard)".into();
            return;
        };
        let Some((w, h, px)) = doc::decode_image(&out.stdout).filter(|_| out.status.success()) else {
            self.status = "No picture on the clipboard".into();
            return;
        };
        self.doc.snapshot();
        let (x, y) = self.sel.map(|s| (s[0], s[1])).unwrap_or((0, 0));
        // a bigger picture makes the canvas bigger, as Paint does
        let (nw, nh) = (self.doc.w.max(x as usize + w), self.doc.h.max(y as usize + h));
        if (nw, nh) != (self.doc.w, self.doc.h) {
            self.doc.resize(nw, nh);
        }
        self.doc.paste(x, y, w, h, &px);
        self.sel = Some([x, y, w as i32, h as i32]);
        self.modified = true;
    }

    fn undo(&mut self) {
        if self.drag.is_none() && self.doc.undo() {
            self.modified = true;
        }
    }

    fn redo(&mut self) {
        if self.drag.is_none() && self.doc.redo() {
            self.modified = true;
        }
    }

    /// Run a ribbon / menu action. Returns true when the program should end.
    fn act(&mut self, a: Act, right: bool, area: R) -> bool {
        if a != Act::Menu {
            self.menu = false;
        }
        match a {
            Act::Tab(t) => self.tab = t,
            Act::Menu => self.menu = !self.menu,
            Act::MenuNew | Act::New => self.new_picture(),
            Act::MenuSave | Act::Save => self.save(),
            Act::MenuExit => return true,
            Act::MenuOpen => {
                let text = self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| home_dir().join("Pictures").display().to_string() + "/");
                self.prompt = Some(Prompt { kind: PromptKind::Open, text });
            }
            Act::MenuSaveAs => {
                let text = self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| home_dir().join("Pictures/Untitled.png").display().to_string());
                self.prompt = Some(Prompt { kind: PromptKind::SaveAs, text });
            }
            Act::PromptCancel => self.prompt = None,
            Act::PromptOk => self.prompt_accept(),
            Act::Crop => self.crop_selection(),
            Act::Copy => self.copy(),
            Act::Paste => self.paste(),
            Act::Style(ten) => {
                self.style10 = ten;
                let dir = memrium_de::theme::config_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("paint-style"), if ten { "10" } else { "7" });
            }
            Act::Rotate => {
                self.doc.snapshot();
                self.doc.rotate_cw();
                self.sel = None;
                self.modified = true;
            }
            Act::SetTool(t) => self.tool = t,
            Act::SetSize(s) => self.size = s,
            Act::Outline => {
                self.outline = !self.outline;
                if !self.outline && !self.fill {
                    self.fill = true;
                }
            }
            Act::Fill => {
                self.fill = !self.fill;
                if !self.outline && !self.fill {
                    self.outline = true;
                }
            }
            Act::Undo => self.undo(),
            Act::Redo => self.redo(),
            Act::Pick(i) => {
                if right {
                    self.c2 = PALETTE[i];
                } else {
                    self.c1 = PALETTE[i];
                }
            }
            Act::Select(n) => self.edit_sel = n,
            Act::EditColours => {
                let c = if self.edit_sel == 1 { self.c1 } else { self.c2 };
                let (h, s, v) = rgb_to_hsv(c);
                self.picker = Picker { open: !self.picker.open, h, s, v };
            }
            Act::PickerClose => self.picker.open = false,
            Act::ZoomIn => self.set_zoom(self.zoom * 1.5, area),
            Act::ZoomOut => self.set_zoom(self.zoom / 1.5, area),
            Act::Zoom100 => self.set_zoom(1.0, area),
            Act::PickerSv | Act::PickerHue | Act::ZoomSlider | Act::Resize => {}
        }
        false
    }

    fn picker_rect(&self, area: R) -> R {
        [area[0] + area[2] - 262.0, area[1] + 10.0, 250.0, 214.0]
    }

    fn set_picked(&mut self) {
        let c = hsv_to_rgb(self.picker.h, self.picker.s, self.picker.v);
        if self.edit_sel == 1 {
            self.c1 = c;
        } else {
            self.c2 = c;
        }
    }

    fn picker_drag(&mut self, kind: Drag, p: (f32, f32), area: R) {
        let pr = self.picker_rect(area);
        match kind {
            Drag::Sv => {
                self.picker.s = ((p.0 - (pr[0] + 12.0)) / 170.0).clamp(0.0, 1.0);
                self.picker.v = 1.0 - ((p.1 - (pr[1] + 12.0)) / 150.0).clamp(0.0, 1.0);
            }
            _ => self.picker.h = ((p.1 - (pr[1] + 12.0)) / 150.0).clamp(0.0, 1.0) * 359.0,
        }
        self.set_picked();
    }

    fn slider_rect(&self, w: f32, h: f32) -> R {
        [w - 168.0, h - STATUS_H + 7.0, 110.0, 10.0]
    }

    fn zoom_from_slider(&self, x: f32, w: f32, h: f32) -> f32 {
        let r = self.slider_rect(w, h);
        let t = ((x - r[0]) / r[2]).clamp(0.0, 1.0);
        2f32.powf(-3.0 + t * 6.0)
    }

    // ---- pointer on the picture

    fn tool_press(&mut self, p: (f32, f32), right: bool, area: R) {
        let ip = self.to_image(p, area);
        let (prim, sec) = self.colours(right);
        match self.tool {
            Tool::Pencil | Tool::Brush | Tool::Eraser => {
                self.doc.snapshot();
                self.modified = true;
                self.paint_dab(ip, ip, right);
                self.drag = Some(Drag::Stroke { right, last: ip });
            }
            Tool::Fill => {
                self.doc.snapshot();
                self.modified = true;
                self.doc.flood(ip.0.floor() as i32, ip.1.floor() as i32, prim);
            }
            Tool::Picker => {
                if let Some(c) = self.doc.get(ip.0.floor() as i32, ip.1.floor() as i32) {
                    if right { self.c2 = c } else { self.c1 = c }
                }
            }
            Tool::Select => {
                self.sel = None;
                self.drag = Some(Drag::Select { start: ip });
            }
            Tool::Text => {
                // clicking elsewhere puts down what was typed so far, then starts a new text
                self.pending_text = self.text.take();
                self.text = Some(TextEdit { pos: (ip.0.floor() as i32, ip.1.floor() as i32), buf: String::new() });
            }
            Tool::Zoom => {
                let z = if right { self.zoom / 1.5 } else { self.zoom * 1.5 };
                self.set_zoom(z, area);
            }
            _ => {
                self.doc.snapshot();
                self.modified = true;
                self.base = Some(self.doc.px.clone());
                self.drag = Some(Drag::Shape { right, start: ip });
                let _ = sec;
            }
        }
    }

    fn paint_dab(&mut self, a: (f32, f32), b: (f32, f32), right: bool) {
        let (prim, sec) = self.colours(right);
        match self.tool {
            Tool::Pencil => self.doc.pencil((a.0.floor() as i32, a.1.floor() as i32), (b.0.floor() as i32, b.1.floor() as i32), prim),
            Tool::Brush => self.doc.stroke(a, b, self.size.max(2.0), prim, true),
            // the eraser paints the background colour
            _ => self.doc.stroke(a, b, self.size.max(2.0) * 2.5, if right { prim } else { sec }, false),
        }
    }

    fn tool_move(&mut self, p: (f32, f32), area: R) {
        let ip = self.to_image(p, area);
        self.cursor = Some((ip.0.floor() as i32, ip.1.floor() as i32));
        match self.drag {
            Some(Drag::Stroke { right, last }) => {
                self.paint_dab(last, ip, right);
                self.drag = Some(Drag::Stroke { right, last: ip });
            }
            Some(Drag::Shape { right, start }) => {
                if let Some(base) = &self.base {
                    self.doc.px.clone_from(base);
                }
                let (prim, sec) = self.colours(right);
                let (outline, fill) = match (self.outline, self.fill) {
                    (true, true) => (Some(prim), Some(sec)),
                    (true, false) => (Some(prim), None),
                    _ => (None, Some(prim)),
                };
                self.doc.shape(self.tool, start, ip, self.size, outline, fill);
            }
            Some(Drag::Select { start }) => {
                let (x0, x1) = (start.0.min(ip.0).floor().max(0.0) as i32, (start.0.max(ip.0).ceil() as i32).min(self.doc.w as i32));
                let (y0, y1) = (start.1.min(ip.1).floor().max(0.0) as i32, (start.1.max(ip.1).ceil() as i32).min(self.doc.h as i32));
                self.sel = if x1 > x0 && y1 > y0 { Some([x0, y0, x1 - x0, y1 - y0]) } else { None };
            }
            Some(Drag::Resize) => {
                self.doc.resize(ip.0.max(1.0) as usize, ip.1.max(1.0) as usize);
                self.modified = true;
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------------ painting

struct Icons {
    cache: std::collections::HashMap<(u32, u32, Rgb), Vec<u8>>,
}

struct Ui<'a, 'b> {
    cv: &'a mut Canvas<'b>,
    fonts: &'a mut Fonts,
    icons: &'a mut Icons,
    s: f32,
    mouse: (f32, f32),
    hits: Vec<(R, Act)>,
    pal: Pal,
}

impl Ui<'_, '_> {
    fn rect(&mut self, r: R, rad: f32, c: Rgb, a: f32) {
        let s = self.s;
        self.cv.fill_round_rect(r[0] * s, r[1] * s, r[2] * s, r[3] * s, rad * s, c, a);
    }

    fn border(&mut self, r: R, rad: f32, c: Rgb, a: f32) {
        let s = self.s;
        self.cv.stroke_round_rect(r[0] * s, r[1] * s, r[2] * s, r[3] * s, rad * s, s.max(1.0), c, a);
    }

    fn gradient(&mut self, r: R, top: Rgb, bottom: Rgb) {
        let s = self.s;
        let (y0, y1) = ((r[1] * s) as i32, ((r[1] + r[3]) * s) as i32);
        for y in y0..y1 {
            let t = (y - y0) as f32 / (y1 - y0).max(1) as f32;
            let c = [0, 1, 2].map(|k| (top[k] as f32 + (bottom[k] as f32 - top[k] as f32) * t) as u8);
            self.cv.fill_rect((r[0] * s) as i32, y, ((r[0] + r[2]) * s) as i32, y + 1, c, 1.0);
        }
    }

    fn text_width(&mut self, t: &str, px: f32) -> f32 {
        self.fonts.ui_width(t, px, false)
    }

    /// Text with its left end at x and baseline at y (logical px). Returns the width.
    fn text(&mut self, t: &str, x: f32, y: f32, px: f32, c: Rgb, a: f32, bold: bool) -> f32 {
        let s = self.s;
        let face = self.fonts.ui_face(bold);
        let mut pen = x * s;
        for ch in t.chars() {
            let adv = face.font.advance(ch, px * s);
            let g = face.glyph(ch, px * s);
            self.cv.glyph(&g, pen.round() as i32, (y * s).round() as i32, c, a);
            pen += adv;
        }
        (pen - x * s) / s
    }

    fn text_c(&mut self, t: &str, cx: f32, y: f32, px: f32, c: Rgb, a: f32) {
        let w = self.text_width(t, px);
        self.text(t, cx - w / 2.0, y, px, c, a, false);
    }

    fn icon(&mut self, name: &str, cx: f32, cy: f32, size: f32, c: Rgb, a: f32) {
        let px = (size * self.s).round().max(4.0) as u32;
        let bmp = self.icons.cache.entry((lucide::id(name), px, c)).or_insert_with(|| lucide::rasterize(name, px, c));
        let s = self.s;
        self.cv.blit_premul((cx * s - px as f32 / 2.0).round() as i32, (cy * s - px as f32 / 2.0).round() as i32, px as usize, px as usize, bmp, a);
    }

    /// A ribbon button: registers the hit and draws hover / selected backgrounds. True when hovered.
    fn button(&mut self, r: R, act: Act, selected: bool) -> bool {
        let hot = inside(self.mouse, r);
        if selected {
            self.rect(r, 3.0, self.pal.sel_fill, 1.0);
            self.border(r, 3.0, self.pal.sel_line, 1.0);
        } else if hot {
            self.rect(r, 3.0, self.pal.hover_fill, 1.0);
            self.border(r, 3.0, self.pal.hover_line, 1.0);
        }
        self.hits.push((r, act));
        hot
    }

    fn group_label(&mut self, name: &str, x: f32, w: f32, y: f32) {
        self.text_c(name, x + w / 2.0, y, 11.0, MUTED, 1.0);
        // the separator after the group
        self.rect([x + w + 3.0, TAB_H + 6.0, 1.0, RIB_H - 12.0], 0.0, self.pal.line, 0.55);
    }
}

fn paint(ui: &mut Ui, p: &Paint, w: f32, h: f32) {
    let s = ui.s;
    ui.cv.clear([0xdd, 0xe6, 0xf2], 1.0);
    let area = p.area(w, h);

    // ---- picture area: a soft backdrop, the picture, its resize handle
    ui.gradient([0.0, area[1], w, area[3]], ui.pal.area_top, ui.pal.area_bot);
    let o = p.origin(area);
    let (iw, ih) = (p.doc.w as f32 * p.zoom, p.doc.h as f32 * p.zoom);
    ui.rect([o.0 + 2.0, o.1 + 2.0, iw, ih], 0.0, [0x40, 0x50, 0x70], 0.25);
    {
        let (ax0, ay0) = ((area[0] * s) as i32, (area[1] * s) as i32);
        let (ax1, ay1) = (((area[0] + area[2]) * s) as i32, ((area[1] + area[3]) * s) as i32);
        let (x0, x1) = (((o.0 * s) as i32).max(ax0), (((o.0 + iw) * s) as i32).min(ax1));
        let (y0, y1) = (((o.1 * s) as i32).max(ay0), (((o.1 + ih) * s) as i32).min(ay1));
        let (cw, ch) = (ui.cv.w as i32, ui.cv.h as i32);
        for y in y0.max(0)..y1.min(ch) {
            let iy = ((y as f32 + 0.5 - o.1 * s) / (p.zoom * s)) as i32;
            let iy = iy.clamp(0, p.doc.h as i32 - 1) as usize;
            for x in x0.max(0)..x1.min(cw) {
                let ix = ((x as f32 + 0.5 - o.0 * s) / (p.zoom * s)) as i32;
                let ix = ix.clamp(0, p.doc.w as i32 - 1) as usize;
                let src = (iy * p.doc.w + ix) * 4;
                let dst = (y as usize * ui.cv.w + x as usize) * 4;
                ui.cv.data[dst] = p.doc.px[src + 2];
                ui.cv.data[dst + 1] = p.doc.px[src + 1];
                ui.cv.data[dst + 2] = p.doc.px[src];
                ui.cv.data[dst + 3] = 255;
            }
        }
    }
    if let Some([sx, sy, sw, sh]) = p.sel {
        let r = [o.0 + sx as f32 * p.zoom, o.1 + sy as f32 * p.zoom, sw as f32 * p.zoom, sh as f32 * p.zoom];
        ui.border([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 0.0, [0xff, 0xff, 0xff], 1.0);
        ui.border(r, 0.0, [0x20, 0x50, 0xc0], 1.0);
    }
    if let Some(t) = &p.text {
        let px = (p.size * 2.0 + 12.0) * p.zoom;
        let (tx, ty) = (o.0 + t.pos.0 as f32 * p.zoom, o.1 + t.pos.1 as f32 * p.zoom);
        let w = ui.text_width(&t.buf, px).max(2.0) + 8.0;
        ui.border([tx - 2.0, ty - 2.0, w + 2.0, px * 1.3 + 4.0], 0.0, [0x55, 0x66, 0x88], 0.8);
        ui.text(&format!("{}|", t.buf), tx, ty + px, px, p.c1, 1.0, false);
    }
    // resize handle (bottom-right corner), when visible
    let hr = [o.0 + iw - 3.0, o.1 + ih - 3.0, 7.0, 7.0];
    if inside((hr[0] + 3.5, hr[1] + 3.5), area) {
        ui.rect(hr, 1.0, [1.0f32, 1.0, 1.0].map(|v| (v * 255.0) as u8), 1.0);
        ui.border(hr, 1.0, [0x55, 0x66, 0x88], 1.0);
        ui.hits.push(([hr[0] - 3.0, hr[1] - 3.0, 13.0, 13.0], Act::Resize));
    }

    // ---- colour editor
    if p.picker.open {
        let pr = p.picker_rect(area);
        ui.rect([pr[0] + 2.0, pr[1] + 3.0, pr[2], pr[3]], 6.0, [0, 0, 0], 0.18);
        ui.rect(pr, 6.0, [0xf6, 0xf9, 0xfd], 1.0);
        ui.border(pr, 6.0, ui.pal.line, 1.0);
        let (sx, sy) = (pr[0] + 12.0, pr[1] + 12.0);
        for yy in 0..(150.0 * s) as i32 {
            for xx in 0..(170.0 * s) as i32 {
                let c = hsv_to_rgb(p.picker.h, xx as f32 / (170.0 * s), 1.0 - yy as f32 / (150.0 * s));
                ui.cv.blend((sx * s) as i32 + xx, (sy * s) as i32 + yy, c, 1.0);
            }
        }
        for yy in 0..(150.0 * s) as i32 {
            let c = hsv_to_rgb(yy as f32 / (150.0 * s) * 359.0, 1.0, 1.0);
            for xx in 0..(22.0 * s) as i32 {
                ui.cv.blend(((pr[0] + 192.0) * s) as i32 + xx, (sy * s) as i32 + yy, c, 1.0);
            }
        }
        ui.hits.push(([sx, sy, 170.0, 150.0], Act::PickerSv));
        ui.hits.push(([pr[0] + 192.0, sy, 22.0, 150.0], Act::PickerHue));
        // markers
        let (mx, my) = (sx + p.picker.s * 170.0, sy + (1.0 - p.picker.v) * 150.0);
        ui.cv.stroke_round_rect((mx - 5.0) * s, (my - 5.0) * s, 10.0 * s, 10.0 * s, 5.0 * s, 2.0 * s, [255, 255, 255], 1.0);
        ui.cv.stroke_round_rect((mx - 6.0) * s, (my - 6.0) * s, 12.0 * s, 12.0 * s, 6.0 * s, s, [0, 0, 0], 0.6);
        let hy = sy + p.picker.h / 359.0 * 150.0;
        ui.rect([pr[0] + 189.0, hy - 2.0, 28.0, 4.0], 2.0, [255, 255, 255], 1.0);
        ui.border([pr[0] + 189.0, hy - 2.0, 28.0, 4.0], 2.0, [0, 0, 0], 0.5);
        let cur = hsv_to_rgb(p.picker.h, p.picker.s, p.picker.v);
        ui.rect([sx, pr[1] + 174.0, 28.0, 28.0], 3.0, cur, 1.0);
        ui.border([sx, pr[1] + 174.0, 28.0, 28.0], 3.0, ui.pal.line, 1.0);
        ui.text(&format!("#{:02X}{:02X}{:02X}", cur[0], cur[1], cur[2]), sx + 38.0, pr[1] + 193.0, 13.0, INK, 1.0, false);
        ui.button([pr[0] + pr[2] - 70.0, pr[1] + 174.0, 58.0, 28.0], Act::PickerClose, false);
        ui.text_c("OK", pr[0] + pr[2] - 41.0, pr[1] + 193.0, 13.0, INK, 1.0);
    }

    // ---- ribbon
    ui.gradient([0.0, 0.0, w, TAB_H], ui.pal.tab_top, ui.pal.tab_bot);
    ui.gradient([0.0, TAB_H, w, RIB_H], ui.pal.rib_top, ui.pal.rib_bot);
    ui.rect([0.0, TAB_H + RIB_H - 1.0, w, 1.0], 0.0, ui.pal.line, 1.0);
    // file button
    let fb = [6.0, 3.0, 56.0, 21.0];
    let hot = inside(ui.mouse, fb);
    ui.rect(fb, 3.0, if hot || p.menu { ui.pal.file_btn_hot } else { ui.pal.file_btn }, 1.0);
    ui.hits.push((fb, Act::Menu));
    ui.icon("layers", 22.0, 13.5, 13.0, [255, 255, 255], 1.0);
    ui.icon("chevron-down", 48.0, 13.5, 11.0, [255, 255, 255], 1.0);
    for (i, name) in ["Home", "View"].iter().enumerate() {
        let r = [72.0 + i as f32 * 56.0, 3.0, 52.0, 23.0];
        let sel = p.tab as usize == i;
        if sel {
            ui.rect(r, 3.0, ui.pal.tab_sel, 1.0);
            ui.border(r, 3.0, ui.pal.line, 1.0);
            ui.rect([r[0] + 1.0, r[1] + r[3] - 2.0, r[2] - 2.0, 3.0], 0.0, ui.pal.tab_sel, 1.0);
        } else if inside(ui.mouse, r) {
            ui.rect(r, 3.0, ui.pal.hover_fill, 0.8);
        }
        ui.hits.push((r, Act::Tab(i as u8)));
        ui.text_c(name, r[0] + r[2] / 2.0, r[1] + 16.0, 12.5, INK, 1.0);
    }
    let top = TAB_H + 8.0;
    let label_y = TAB_H + RIB_H - 6.0;
    if p.tab == 0 {
        let mut x = 10.0;
        // file + history
        for (i, (icon, act, on)) in [("file-plus", Act::New, true), ("save", Act::Save, true), ("undo-2", Act::Undo, p.doc.can_undo()), ("redo-2", Act::Redo, p.doc.can_redo())].into_iter().enumerate() {
            let r = [x + (i % 2) as f32 * 34.0, top + (i / 2) as f32 * 34.0, 32.0, 32.0];
            if on {
                ui.button(r, act, false);
            }
            ui.icon(icon, r[0] + 16.0, r[1] + 16.0, 18.0, INK, if on { 1.0 } else { 0.3 });
        }
        ui.group_label("File", x, 68.0, label_y);
        x += 76.0;
        // tools
        let tools = [(Tool::Pencil, "pencil"), (Tool::Fill, "paint-bucket"), (Tool::Eraser, "eraser"), (Tool::Picker, "pipette"), (Tool::Zoom, "search"), (Tool::Brush, "brush")];
        for (i, (t, icon)) in tools.into_iter().enumerate() {
            let r = [x + (i % 3) as f32 * 34.0, top + (i / 3) as f32 * 34.0, 32.0, 32.0];
            ui.button(r, Act::SetTool(t), p.tool == t);
            ui.icon(icon, r[0] + 16.0, r[1] + 16.0, 18.0, INK, 1.0);
        }
        ui.group_label("Tools", x, 102.0, label_y);
        x += 110.0;
        // image: selection, text, crop, the clipboard, rotate
        let image: [(&str, Act, bool, bool); 6] = [
            ("square-dashed", Act::SetTool(Tool::Select), p.tool == Tool::Select, true),
            ("type", Act::SetTool(Tool::Text), p.tool == Tool::Text, true),
            ("crop", Act::Crop, false, p.sel.is_some()),
            ("copy", Act::Copy, false, true),
            ("clipboard-paste", Act::Paste, false, true),
            ("rotate-cw", Act::Rotate, false, true),
        ];
        for (i, (icon, act, on, enabled)) in image.into_iter().enumerate() {
            let r = [x + (i % 3) as f32 * 34.0, top + (i / 3) as f32 * 34.0, 32.0, 32.0];
            if enabled {
                ui.button(r, act, on);
            }
            ui.icon(icon, r[0] + 16.0, r[1] + 16.0, 18.0, INK, if enabled { 1.0 } else { 0.3 });
        }
        ui.group_label("Image", x, 102.0, label_y);
        x += 110.0;
        // size
        for (i, &sz) in SIZES.iter().enumerate() {
            let r = [x + (i % 2) as f32 * 48.0, top + (i / 2) as f32 * 23.0, 46.0, 21.0];
            ui.button(r, Act::SetSize(sz), (p.size - sz).abs() < 0.01);
            ui.rect([r[0] + 8.0, r[1] + r[3] / 2.0 - sz / 2.0 * 0.6, r[2] - 16.0, (sz * 0.6).max(1.0)], 0.0, INK, 1.0);
        }
        ui.group_label("Size", x, 96.0, label_y);
        x += 104.0;
        // shapes
        let shapes = [(Tool::Line, "line-diag"), (Tool::Rect, "square"), (Tool::Round, "rounded-square"), (Tool::Ellipse, "circle"), (Tool::Triangle, "triangle")];
        for (i, (t, icon)) in shapes.into_iter().enumerate() {
            let r = [x + i as f32 * 34.0, top, 32.0, 32.0];
            ui.button(r, Act::SetTool(t), p.tool == t);
            ui.icon(icon, r[0] + 16.0, r[1] + 16.0, 17.0, INK, 1.0);
        }
        for (i, (label, act, on)) in [("Outline", Act::Outline, p.outline), ("Fill", Act::Fill, p.fill)].into_iter().enumerate() {
            let r = [x + i as f32 * 86.0, top + 38.0, 82.0, 24.0];
            ui.button(r, act, on);
            ui.text_c(label, r[0] + r[2] / 2.0, r[1] + 16.0, 12.0, INK, 1.0);
        }
        ui.group_label("Shapes", x, 170.0, label_y);
        x += 178.0;
        // colours
        for (i, (label, c, n)) in [("Colour 1", p.c1, 1u8), ("Colour 2", p.c2, 2u8)].into_iter().enumerate() {
            let r = [x + i as f32 * 52.0, top, 48.0, 62.0];
            ui.button(r, Act::Select(n), p.edit_sel == n);
            ui.rect([r[0] + 8.0, r[1] + 6.0, 32.0, 32.0], 3.0, c, 1.0);
            ui.border([r[0] + 8.0, r[1] + 6.0, 32.0, 32.0], 3.0, [0x55, 0x66, 0x88], 1.0);
            ui.text_c(label, r[0] + 24.0, r[1] + 53.0, 11.0, INK, 1.0);
        }
        let px = x + 108.0;
        for (i, &c) in PALETTE.iter().enumerate() {
            let r = [px + (i % 10) as f32 * 22.0, top + (i / 10) as f32 * 22.0, 20.0, 20.0];
            ui.rect(r, 2.0, c, 1.0);
            ui.border(r, 2.0, [0x55, 0x66, 0x88], 0.7);
            if inside(ui.mouse, r) {
                ui.border([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 2.0, [0xe0, 0xb0, 0x40], 1.0);
            }
            ui.hits.push((r, Act::Pick(i)));
        }
        let r = [px, top + 46.0, 218.0, 24.0];
        ui.button(r, Act::EditColours, p.picker.open);
        ui.text_c("Edit colours", r[0] + r[2] / 2.0, r[1] + 16.0, 12.0, INK, 1.0);
        ui.group_label("Colours", x, 330.0, label_y);
    } else {
        let mut x = 10.0;
        for (label, icon, act) in [("Zoom in", "zoom-in", Act::ZoomIn), ("Zoom out", "zoom-out", Act::ZoomOut), ("100%", "search", Act::Zoom100)] {
            let r = [x, top, 62.0, 66.0];
            ui.button(r, act, false);
            ui.icon(icon, r[0] + 31.0, r[1] + 24.0, 26.0, INK, 1.0);
            ui.text_c(label, r[0] + 31.0, r[1] + 56.0, 12.0, INK, 1.0);
            x += 66.0;
        }
        ui.group_label("Zoom", 10.0, 198.0, label_y);
        let sx = 224.0;
        for (i, (label, ten)) in [("Aero", false), ("Fluent", true)].into_iter().enumerate() {
            let r = [sx + i as f32 * 100.0, top + 6.0, 94.0, 28.0];
            ui.button(r, Act::Style(ten), p.style10 == ten);
            ui.text_c(label, r[0] + r[2] / 2.0, r[1] + 19.0, 12.5, INK, 1.0);
        }
        ui.group_label("Look", sx, 194.0, label_y);
    }

    // ---- status bar
    let sy = h - STATUS_H;
    ui.gradient([0.0, sy, w, STATUS_H], ui.pal.status_top, ui.pal.status_bot);
    ui.rect([0.0, sy, w, 1.0], 0.0, ui.pal.line, 1.0);
    let mut x = 12.0;
    if let Some((cx, cy)) = p.cursor {
        ui.icon("move", x + 6.0, sy + 12.0, 13.0, MUTED, 1.0);
        ui.text(&format!("{cx}, {cy}px"), x + 18.0, sy + 16.0, 12.0, INK, 1.0, false);
    }
    x += 130.0;
    ui.icon("square", x + 6.0, sy + 12.0, 13.0, MUTED, 1.0);
    ui.text(&format!("{} × {}px", p.doc.w, p.doc.h), x + 18.0, sy + 16.0, 12.0, INK, 1.0, false);
    if !p.status.is_empty() {
        ui.text(&p.status, x + 150.0, sy + 16.0, 12.0, MUTED, 1.0, false);
    }
    let zt = format!("{}%", (p.zoom * 100.0).round() as i32);
    let zw = ui.text_width(&zt, 12.0);
    ui.text(&zt, w - 228.0 - zw + 28.0, sy + 16.0, 12.0, INK, 1.0, false);
    let r = [w - 190.0, sy + 3.0, 18.0, 18.0];
    ui.button(r, Act::ZoomOut, false);
    ui.icon("minus", r[0] + 9.0, r[1] + 9.0, 12.0, INK, 1.0);
    let sl = p.slider_rect(w, h);
    ui.rect([sl[0], sl[1] + 4.0, sl[2], 2.0], 1.0, [0x7a, 0x8c, 0xa6], 1.0);
    let t = ((p.zoom.log2() + 3.0) / 6.0).clamp(0.0, 1.0);
    ui.rect([sl[0] + t * sl[2] - 4.0, sl[1] - 2.0, 8.0, 14.0], 3.0, [0xf4, 0xf7, 0xfc], 1.0);
    ui.border([sl[0] + t * sl[2] - 4.0, sl[1] - 2.0, 8.0, 14.0], 3.0, [0x55, 0x66, 0x88], 1.0);
    ui.hits.push(([sl[0] - 4.0, sl[1] - 4.0, sl[2] + 8.0, 18.0], Act::ZoomSlider));
    let r = [w - 52.0, sy + 3.0, 18.0, 18.0];
    ui.button(r, Act::ZoomIn, false);
    ui.icon("plus", r[0] + 9.0, r[1] + 9.0, 12.0, INK, 1.0);

    // ---- the file menu goes over everything
    if p.menu {
        let items = [("New", "file-plus", Act::MenuNew), ("Open…", "folder-open", Act::MenuOpen), ("Save", "save", Act::MenuSave), ("Save as…", "save", Act::MenuSaveAs), ("Exit", "x", Act::MenuExit)];
        let mr = [6.0, TAB_H, 150.0, 8.0 + items.len() as f32 * 30.0];
        ui.rect([mr[0] + 2.0, mr[1] + 3.0, mr[2], mr[3]], 5.0, [0, 0, 0], 0.2);
        ui.rect(mr, 5.0, [0xf8, 0xfb, 0xff], 1.0);
        ui.border(mr, 5.0, ui.pal.line, 1.0);
        for (i, (label, icon, act)) in items.into_iter().enumerate() {
            let r = [mr[0] + 4.0, mr[1] + 4.0 + i as f32 * 30.0, mr[2] - 8.0, 28.0];
            ui.button(r, act, false);
            ui.icon(icon, r[0] + 18.0, r[1] + 14.0, 16.0, INK, 1.0);
            ui.text(label, r[0] + 38.0, r[1] + 19.0, 13.0, INK, 1.0, false);
        }
    }
}

/// The "which file?" box, drawn over everything.
fn paint_prompt(ui: &mut Ui, p: &Paint, w: f32, h: f32) {
    let Some(pr) = &p.prompt else { return };
    ui.rect([0.0, 0.0, w, h], 0.0, [0, 0, 0], 0.25);
    let bw = (w - 80.0).clamp(300.0, 560.0);
    let r = [(w - bw) / 2.0, h / 2.0 - 70.0, bw, 140.0];
    ui.rect([r[0] + 2.0, r[1] + 4.0, r[2], r[3]], 8.0, [0, 0, 0], 0.25);
    ui.rect(r, 8.0, [0xf8, 0xfb, 0xff], 1.0);
    ui.border(r, 8.0, ui.pal.line, 1.0);
    ui.text(if pr.kind == PromptKind::Open { "Open picture" } else { "Save picture as" }, r[0] + 18.0, r[1] + 30.0, 14.0, INK, 1.0, true);
    let field = [r[0] + 18.0, r[1] + 46.0, r[2] - 36.0, 30.0];
    ui.rect(field, 4.0, [1, 1, 1].map(|v| v * 255), 1.0);
    ui.border(field, 4.0, [0x3a, 0x74, 0xc8], 1.0);
    let shown = format!("{}|", pr.text);
    // keep the end of a long path in view
    let mut start = 0;
    while ui.text_width(&shown[start..], 13.0) > field[2] - 16.0 && start < shown.len() {
        start += shown[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    ui.text(&shown[start..], field[0] + 8.0, field[1] + 20.0, 13.0, INK, 1.0, false);
    let ok = [r[0] + r[2] - 190.0, r[1] + r[3] - 46.0, 84.0, 30.0];
    let cancel = [r[0] + r[2] - 98.0, r[1] + r[3] - 46.0, 80.0, 30.0];
    ui.button(ok, Act::PromptOk, true);
    ui.text_c("OK", ok[0] + ok[2] / 2.0, ok[1] + 20.0, 13.0, INK, 1.0);
    ui.button(cancel, Act::PromptCancel, false);
    ui.text_c("Cancel", cancel[0] + cancel[2] / 2.0, cancel[1] + 20.0, 13.0, INK, 1.0);
}

// ------------------------------------------------------------------ the Wayland side

struct PaintApp {
    width: u32,
    height: u32,
    scale: i32,
    configured: bool,
    exit: bool,
    dirty: bool,
    mods: Modifiers,
    fonts: Fonts,
    icons: Icons,
    paint: Paint,
    title: String,
    /// the window as it was last painted
    pic: Option<Arc<Pic>>,
}

impl PaintApp {
    fn area(&self) -> R {
        self.paint.area(self.width as f32, self.height as f32)
    }

    fn schedule(&mut self) {
        self.dirty = true;
    }

    /// Paint the whole window into a picture (physical pixels).
    fn render(&mut self) -> Arc<Pic> {
        self.dirty = false;
        let s = self.scale;
        let (w, h) = ((self.width as i32 * s) as usize, (self.height as i32 * s) as usize);
        let mut buf = vec![0u8; w * h * 4];
        {
            let mut cv = Canvas::new(&mut buf, w, h);
            let mut ui = Ui { cv: &mut cv, fonts: &mut self.fonts, icons: &mut self.icons, s: s as f32, mouse: self.paint.mouse, hits: Vec::new(), pal: if self.paint.style10 { Pal::win10() } else { Pal::win7() } };
            // a prompt takes every click, so nothing under it may look hot
            if self.paint.prompt.is_some() {
                ui.mouse = (-1.0, -1.0);
            }
            paint(&mut ui, &self.paint, self.width as f32, self.height as f32);
            ui.mouse = self.paint.mouse;
            paint_prompt(&mut ui, &self.paint, self.width as f32, self.height as f32);
            let hits = std::mem::take(&mut ui.hits);
            self.paint.hits = hits;
        }
        Arc::new(Pic::from_bgra_window(w as u32, h as u32, buf))
    }

    /// The topmost hit region under `p` (the last one registered is drawn last).
    fn hit(&self, p: (f32, f32)) -> Option<Act> {
        // a prompt takes every click
        if self.paint.prompt.is_some() {
            return self.paint.hits.iter().rev().find(|(r, a)| inside(p, *r) && matches!(a, Act::PromptOk | Act::PromptCancel)).map(|(_, a)| *a);
        }
        // while the file menu is open it takes every click
        if self.paint.menu {
            return self.paint.hits.iter().rev().find(|(r, a)| inside(p, *r) && matches!(a, Act::MenuNew | Act::MenuOpen | Act::MenuSave | Act::MenuSaveAs | Act::MenuExit)).map(|(_, a)| *a).or(Some(Act::Menu));
        }
        self.paint.hits.iter().rev().find(|(r, _)| inside(p, *r)).map(|(_, a)| *a)
    }

    fn press(&mut self, button: u32) {
        let right = button == BTN_RIGHT;
        if button != BTN_LEFT && !right {
            return;
        }
        let p = self.paint.mouse;
        let area = self.area();
        let (w, h) = (self.width as f32, self.height as f32);
        if let Some(a) = self.hit(p) {
            match a {
                Act::PickerSv => {
                    self.paint.drag = Some(Drag::Sv);
                    self.paint.picker_drag(Drag::Sv, p, area);
                }
                Act::PickerHue => {
                    self.paint.drag = Some(Drag::Hue);
                    self.paint.picker_drag(Drag::Hue, p, area);
                }
                Act::ZoomSlider => {
                    self.paint.drag = Some(Drag::Zoom);
                    let z = self.paint.zoom_from_slider(p.0, w, h);
                    self.paint.set_zoom(z, area);
                }
                Act::Resize => {
                    self.paint.doc.snapshot();
                    self.paint.drag = Some(Drag::Resize);
                }
                other => {
                    if self.paint.act(other, right, area) {
                        self.exit = true;
                    }
                }
            }
        } else if inside(p, area) && self.paint.prompt.is_none() {
            self.paint.menu = false;
            self.paint.tool_press(p, right, area);
            if let Some(t) = self.paint.pending_text.take() {
                self.commit_text(t);
            }
        }
        self.schedule();
    }

    fn release(&mut self) {
        self.paint.drag = None;
        self.paint.base = None;
        self.schedule();
    }

    fn motion(&mut self, p: (f32, f32)) {
        // what is under the pointer before and after: a button that lights up is a reason to repaint, a move over bare
        // ribbon is not
        let (old_pos, old_hit) = (self.paint.mouse, self.hit(self.paint.mouse));
        self.paint.mouse = p;
        let area = self.area();
        let (w, h) = (self.width as f32, self.height as f32);
        let mut visible = self.hit(p) != old_hit;
        match self.paint.drag {
            Some(d @ (Drag::Sv | Drag::Hue)) => {
                self.paint.picker_drag(d, p, area);
                visible = true;
            }
            Some(Drag::Zoom) => {
                let z = self.paint.zoom_from_slider(p.0, w, h);
                self.paint.set_zoom(z, area);
                visible = true;
            }
            _ => {
                if inside(p, area) || self.paint.drag.is_some() {
                    self.paint.tool_move(p, area);
                    visible = true;
                } else {
                    // leaving the canvas hides the brush outline
                    visible |= self.paint.cursor.take().is_some() || inside(old_pos, area);
                }
            }
        }
        if visible {
            self.schedule();
        }
    }

    fn scroll(&mut self, dy: f32, dx: f32) {
        let area = self.area();
        if self.mods.ctrl {
            let z = if dy < 0.0 { self.paint.zoom * 1.2 } else { self.paint.zoom / 1.2 };
            self.paint.set_zoom(z, area);
        } else if self.mods.shift {
            self.paint.pan.0 += dy;
        } else {
            self.paint.pan.1 += dy;
            self.paint.pan.0 += dx;
        }
        self.paint.clamp_pan(area);
        self.schedule();
    }

    /// Draw typed text into the picture (it becomes pixels, like in Paint).
    fn commit_text(&mut self, t: TextEdit) {
        if t.buf.is_empty() {
            return;
        }
        let px = self.paint.size * 2.0 + 12.0;
        let c = self.paint.c1;
        self.paint.doc.snapshot();
        self.paint.modified = true;
        let face = self.fonts.ui_face(false);
        let mut pen = t.pos.0 as f32;
        let baseline = t.pos.1 as f32 + px;
        for ch in t.buf.chars() {
            let adv = face.font.advance(ch, px);
            let g = face.glyph(ch, px);
            let top = baseline.round() as i32 - g.ymin - g.height as i32;
            for row in 0..g.height {
                for col in 0..g.width {
                    let cov = g.bitmap[row * g.width + col];
                    if cov != 0 {
                        self.paint.doc.plot(pen.round() as i32 + g.xmin + col as i32, top + row as i32, c, cov as f32 / 255.0);
                    }
                }
            }
            pen += adv;
        }
    }

    /// Typing into the file prompt or the text box. True when the key was used.
    fn typing(&mut self, event: &KeyEvent) -> bool {
        let used_text = |buf: &mut String, event: &KeyEvent| match event.keysym {
            Keysym::BackSpace => {
                buf.pop();
            }
            _ => {
                if let Some(s) = &event.utf8 {
                    buf.extend(s.chars().filter(|c| !c.is_control()));
                }
            }
        };
        if self.paint.prompt.is_some() {
            match event.keysym {
                Keysym::Return | Keysym::KP_Enter => self.paint.prompt_accept(),
                Keysym::Escape => self.paint.prompt = None,
                _ => {
                    if let Some(p) = &mut self.paint.prompt {
                        used_text(&mut p.text, event);
                    }
                }
            }
            return true;
        }
        if self.paint.text.is_some() && !self.mods.ctrl {
            match event.keysym {
                Keysym::Return | Keysym::KP_Enter => {
                    if let Some(t) = self.paint.text.take() {
                        self.commit_text(t);
                    }
                }
                Keysym::Escape => self.paint.text = None,
                _ => {
                    if let Some(t) = &mut self.paint.text {
                        used_text(&mut t.buf, event);
                    }
                }
            }
            return true;
        }
        false
    }

    fn on_key(&mut self, event: KeyEvent) {
        if self.typing(&event) {
            self.schedule();
            return;
        }
        let area = self.area();
        let ctrl = self.mods.ctrl;
        match event.keysym {
            Keysym::z | Keysym::Z if ctrl => self.paint.undo(),
            Keysym::y | Keysym::Y if ctrl => self.paint.redo(),
            Keysym::s | Keysym::S if ctrl && !self.mods.shift => self.paint.save(),
            Keysym::n | Keysym::N if ctrl => self.paint.new_picture(),
            Keysym::o | Keysym::O if ctrl => {
                self.paint.act(Act::MenuOpen, false, area);
            }
            Keysym::s | Keysym::S if ctrl && self.mods.shift => {
                self.paint.act(Act::MenuSaveAs, false, area);
            }
            Keysym::c | Keysym::C if ctrl => self.paint.copy(),
            Keysym::v | Keysym::V if ctrl => self.paint.paste(),
            Keysym::x | Keysym::X if ctrl => {
                self.paint.copy();
                if let Some([x, y, w, h]) = self.paint.sel {
                    self.paint.doc.snapshot();
                    let c = self.paint.c2;
                    self.paint.doc.fill_rect(x, y, w, h, c);
                    self.paint.modified = true;
                }
            }
            Keysym::Delete => {
                if let Some([x, y, w, h]) = self.paint.sel {
                    self.paint.doc.snapshot();
                    let c = self.paint.c2;
                    self.paint.doc.fill_rect(x, y, w, h, c);
                    self.paint.modified = true;
                }
            }
            Keysym::plus | Keysym::equal | Keysym::KP_Add => self.paint.set_zoom(self.paint.zoom * 1.5, area),
            Keysym::minus | Keysym::KP_Subtract => self.paint.set_zoom(self.paint.zoom / 1.5, area),
            Keysym::Escape => {
                self.paint.menu = false;
                self.paint.picker.open = false;
            }
            _ => return,
        }
        self.schedule();
    }
}

impl app::App for PaintApp {
    fn menus(&self) -> Vec<Menu> {
        vec![
            Menu::new("File", vec![Item::new(1, "New").key("Ctrl+N"), Item::new(2, "Save").key("Ctrl+S"), Item::sep(), Item::new(3, "Close").key("Ctrl+Q")]),
            Menu::new("Edit", vec![Item::new(10, "Undo").key("Ctrl+Z").enabled(self.paint.doc.can_undo()), Item::new(11, "Redo").key("Ctrl+Y").enabled(self.paint.doc.can_redo()), Item::sep(), Item::new(12, "Copy").key("Ctrl+C"), Item::new(13, "Paste").key("Ctrl+V")]),
        ]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        match id {
            1 => self.paint.new_picture(),
            2 => self.paint.save(),
            3 => host.quit = true,
            10 => self.paint.undo(),
            11 => self.paint.redo(),
            12 => self.paint.copy(),
            13 => self.paint.paste(),
            _ => return,
        }
        host.redraw = true;
    }

    // the window is painted as a whole, ribbon and all: nothing to put under it
    fn background(&self, _look: &chebrium::theme::Appearance) -> ([f32; 3], f32) {
        ([0.0, 0.0, 0.0], 1.0)
    }

    fn raw_key(&mut self, event: &KeyEvent, mods: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        self.mods = *mods;
        self.on_key(event.clone());
        if self.exit {
            host.quit = true;
        }
        true
    }

    fn raw_pointer(&mut self, event: &PointerEvt, mods: &Modifiers, host: &mut Host) -> bool {
        self.mods = *mods;
        let p = (event.pos[0], event.pos[1]);
        match event.kind {
            PointerKind::Enter | PointerKind::Motion => self.motion(p),
            PointerKind::Leave => {
                self.paint.mouse = (-1.0, -1.0);
                self.paint.cursor = None;
                self.schedule();
            }
            PointerKind::Press { button, .. } => {
                self.paint.mouse = p;
                self.press(button);
            }
            PointerKind::Release { .. } => {
                self.paint.mouse = p;
                self.release();
            }
            PointerKind::Axis { dx, dy, discrete_x, discrete_y } => {
                let d = |absolute: f32, discrete: i32| if discrete != 0 { discrete as f32 * 40.0 } else { absolute };
                self.scroll(d(dy, discrete_y), d(dx, discrete_x));
            }
        }
        if self.exit {
            host.quit = true;
        }
        true
    }

    fn draw(&mut self, ui: &mut chebrium::ui::Ui<'_>, size: [f32; 2], host: &mut Host) {
        let (w, h, s) = (size[0] as u32, size[1] as u32, host.scale.max(1.0) as i32);
        if !self.configured || (w, h, s) != (self.width, self.height, self.scale) {
            self.configured = true;
            self.width = w;
            self.height = h;
            self.scale = s;
            let area = self.area();
            self.paint.clamp_pan(area);
            self.dirty = true;
        }
        if self.dirty || self.pic.is_none() {
            self.pic = Some(self.render());
        }
        let title = self.paint.title();
        if title != self.title {
            host.title = Some(title.clone());
            self.title = title;
        }
        if let Some(pic) = &self.pic {
            ui.picture([0.0, 0.0, size[0], size[1]], pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
        }
        if self.exit {
            host.quit = true;
        }
    }
}

fn main() {
    // `memrium_paint [picture.png]`; MEMRIUM_PAINT_DEMO draws something so screenshots have content
    let path = std::env::args().nth(1).map(PathBuf::from);
    let doc = match &path {
        Some(p) => Doc::load(p).unwrap_or_else(|e| {
            eprintln!("memrium_paint: {}: {e}", p.display());
            Doc::new(720, 440)
        }),
        None => Doc::new(720, 440),
    };
    let mut paint = Paint::new(doc, path.filter(|p| p.exists()));
    if std::env::var("MEMRIUM_PAINT_DEMO").is_ok() {
        paint.doc.shape(Tool::Round, (40.0, 40.0), (300.0, 200.0), 4.0, Some([0x3f, 0x48, 0xcc]), Some([0x99, 0xd9, 0xea]));
        paint.doc.shape(Tool::Ellipse, (260.0, 120.0), (520.0, 300.0), 6.0, Some([0xed, 0x1c, 0x24]), Some([0xff, 0xf2, 0x00]));
        paint.doc.shape(Tool::Triangle, (420.0, 40.0), (640.0, 180.0), 3.0, Some([0, 0, 0]), Some([0x22, 0xb1, 0x4c]));
        paint.doc.stroke((60.0, 380.0), (200.0, 300.0), 10.0, [0x88, 0, 0x15], true);
        paint.doc.stroke((200.0, 300.0), (340.0, 390.0), 10.0, [0x88, 0, 0x15], true);
        paint.c1 = [0xed, 0x1c, 0x24];
        paint.tool = Tool::Brush;
        paint.size = 6.0;
    }

    let title = paint.title();
    let app = PaintApp {
        width: 960,
        height: 640,
        scale: 1,
        configured: false,
        exit: false,
        dirty: true,
        mods: Modifiers::default(),
        fonts: Fonts::load(),
        icons: Icons { cache: Default::default() },
        paint,
        title: title.clone(),
        pic: None,
    };
    // the compositor draws the frame, so the program only paints the ribbon and the picture
    app::run(Config::new(&title, "memrium-paint").size(960, 640).min_size(620, 360).decorations(Decorations::Server), app);
}
