//! The frame of the picture: cut to a part of it, or made bigger. Nothing is lost by it (`Canvas`).

use super::*;
use chebrium::layout::{self, Node};

/// The least of the square's side a frame may have.
const LEAST: f32 = 0.02;

/// The shapes offered, width by height.
const RATIOS: [(&str, Option<f32>); 5] = [("Free", None), ("1:1", Some(1.0)), ("4:3", Some(4.0 / 3.0)), ("3:2", Some(1.5)), ("16:9", Some(16.0 / 9.0))];

/// New pictures of the File menu.
pub(super) const NEW_SIZES: [(&str, [u32; 2]); 5] =
    [("Square, 1080 × 1080", [1080, 1080]), ("Screen, 1920 × 1080", [1920, 1080]), ("Phone, 1080 × 1920", [1080, 1920]), ("Photo, 1800 × 1200", [1800, 1200]), ("Banner, 1500 × 500", [1500, 500])];

/// The frame while it is being chosen.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Crop {
    pub frame: [f32; 4],
    pub ratio: Option<f32>,
    /// the pixels of the whole square's side
    pub side: f32,
    /// what is dragged (an edge or a corner: -1, 0 or 1 each way; both 0: all of it), from where, and the frame then
    pub drag: Option<([i8; 2], [f32; 2], [f32; 4])>,
    /// a number is being typed: Enter is its, not the frame's
    pub typing: bool,
}

/// What was pressed on the page.
#[derive(Clone, Copy, PartialEq)]
enum Press {
    Keep,
    Cancel,
}

struct Page {
    crop: Crop,
    pressed: Option<Press>,
}

/// `frame` after its side or corner `hold` was pulled by `by`, inside the square and in the shape `ratio`.
pub(super) fn pulled(frame: [f32; 4], hold: [i8; 2], by: [f32; 2], ratio: Option<f32>) -> [f32; 4] {
    let [x, y, w, h] = frame;
    if hold == [0, 0] {
        return [(x + by[0]).clamp(0.0, (1.0 - w).max(0.0)), (y + by[1]).clamp(0.0, (1.0 - h).max(0.0)), w, h];
    }
    // along one side: where it begins and how long it is
    let pull = |at: f32, len: f32, hold: i8, by: f32| match hold {
        0 => (at, len),
        1 => (at, (len + by).clamp(LEAST, 1.0 - at)),
        _ => {
            let end = at + len;
            let at = (at + by).clamp(0.0, end - LEAST);
            (at, end - at)
        }
    };
    let ((nx, nw), (ny, nh)) = (pull(x, w, hold[0], by[0]), pull(y, h, hold[1], by[1]));
    let Some(k) = ratio else { return [nx, ny, nw, nh] };
    // in a shape: what is pulled says how big, and what is across from it stays where it is
    let want = if hold[0] == 0 { nh * k } else if hold[1] == 0 { nw } else { nw.max(nh * k) };
    let room = |at: f32, len: f32, hold: i8| match hold {
        0 => 2.0 * (at + len / 2.0).min(1.0 - at - len / 2.0),
        1 => 1.0 - at,
        _ => at + len,
    };
    let nw = want.max(LEAST * k.max(1.0)).min(room(x, w, hold[0])).min(room(y, h, hold[1]) * k);
    let nh = nw / k;
    let place = |at: f32, len: f32, new: f32, hold: i8| match hold {
        0 => at + (len - new) / 2.0,
        1 => at,
        _ => at + len - new,
    };
    [place(x, w, nw, hold[0]).max(0.0), place(y, h, nh, hold[1]).max(0.0), nw, nh]
}

/// The biggest frame of the shape `k` inside `frame`, in its middle.
pub(super) fn shaped(frame: [f32; 4], k: f32) -> [f32; 4] {
    let [x, y, w, h] = frame;
    let nw = w.min(h * k);
    let nh = nw / k;
    [x + (w - nw) / 2.0, y + (h - nh) / 2.0, nw, nh]
}

fn button<'a>(label: String, on: bool, act: impl Fn(&mut Page) + 'a) -> Node<'a, Page> {
    layout::custom(40.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], p: &mut Page| {
        if ui.button(r, &label, on) {
            act(p);
        }
    })
    .fill()
}

/// A side of the picture in pixels: another number makes the whole picture that much bigger or smaller.
fn pixels<'a>(title: &'a str, side: usize) -> Node<'a, Page> {
    let field = layout::custom(100.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], p: &mut Page| {
        let part = p.crop.frame[2 + side];
        let mut v = (part * p.crop.side).round();
        // (neither side may be nothing, nor more than a picture can have)
        let long = p.crop.frame[2].max(p.crop.frame[3]);
        if ui.number_field(r, title, &mut v, 1.0, (Canvas::MOST as f32 * part / long).floor(), " px") {
            p.crop.side = v / part;
        }
    });
    layout::row(vec![layout::label(title).width(130.0), field.fill()])
}

fn page<'a>(c: &Crop) -> Node<'a, Page> {
    // (a shape lying on its side is the same choice)
    let same = |k: Option<f32>| match (k, c.ratio) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-3 || (a - 1.0 / b).abs() < 1e-3,
        (a, b) => a == b,
    };
    let shapes = RATIOS.map(|(name, k)| {
        button(name.into(), same(k), move |p| {
            p.crop.ratio = k;
            if let Some(k) = k {
                p.crop.frame = shaped(p.crop.frame, k);
            }
        })
    });
    let mut lines = vec![
        layout::note("Drag the edges and corners, or the frame itself. What is outside is kept: the frame can be made bigger again."),
        layout::section("Shape"),
        layout::row(shapes.into()).gap(6.0),
    ];
    if c.ratio.is_some_and(|k| k != 1.0) {
        let turn = |p: &mut Page| {
            if let Some(k) = p.crop.ratio.map(|k| 1.0 / k) {
                (p.crop.ratio, p.crop.frame) = (Some(k), shaped(p.crop.frame, k));
            }
        };
        lines.push(layout::row(vec![button("Turn on its side".into(), false, turn)]));
    }
    lines.extend([
        layout::section("Size"),
        pixels("Width", 0),
        pixels("Height", 1),
        layout::row(vec![button("Whole square".into(), false, |p| (p.crop.ratio, p.crop.frame) = (None, Canvas::WHOLE.frame))]),
        layout::row(vec![button("Cancel".into(), false, |p| p.pressed = Some(Press::Cancel)), button("Crop".into(), true, |p| p.pressed = Some(Press::Keep))]),
    ]);
    layout::column(lines).gap(12.0)
}

/// The size of the picture on the page of the whole document, and a way to change it.
pub(super) fn canvas_part<'a>(c: &Canvas) -> Node<'a, rows::Edit> {
    let size = layout::label(format!("{} × {} px", c.size[0], c.size[1]));
    let change = rows::act_button("crop", "Crop…", false, |e| e.acts.push(rows::Act::Crop));
    layout::row(vec![size.fill(), change.width(110.0)])
}

impl Composer {
    /// The part of the square the stage shows as the picture: all of it while the frame is being chosen.
    pub(super) fn canvas(&self) -> Canvas {
        match &self.doc {
            Some(d) if self.crop.is_none() => d.canvas,
            _ => Canvas::WHOLE,
        }
    }

    /// Whether what is open is a picture with a size of its own, and no icon.
    pub(super) fn is_picture(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| d.canvas != Canvas::WHOLE)
    }

    pub(super) fn start_crop(&mut self) {
        let Some(d) = &self.doc else { return };
        // (what is drawn for the icon theme is a square, and `.memicon` cannot say otherwise)
        match self.home() {
            Home::Library => {
                self.note = "An icon of the library is always a square. Save As makes a picture of it, which can be cropped.".into();
                return;
            }
            Home::File(p) if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("memicon")) => {
                self.note = "A .memicon file is always a square. Save it as .sommerso to crop it.".into();
                return;
            }
            _ => {}
        }
        self.crop = Some(Crop { frame: d.canvas.frame, ratio: None, side: d.canvas.side(), drag: None, typing: false });
        self.vec.set_tool(vector::Tool::Layer);
        (self.view, self.picker, self.cdrag, self.sel) = (0, None, None, None);
        self.also.clear();
        self.insp_scroll = 0.0;
        (self.zoom, self.at.pan) = (1.0, [0.0; 2]);
        // (the stage shows all of the square now)
        self.redraw_stage();
    }

    /// The choosing is over; `keep`: with the frame there is now.
    pub(super) fn end_crop(&mut self, keep: bool) {
        let Some(c) = self.crop.take() else { return };
        (self.zoom, self.at.pan) = (1.0, [0.0; 2]);
        self.redraw_stage();
        let Some(d) = self.doc.as_mut().filter(|_| keep) else { return };
        let canvas = Canvas::framed(c.frame, c.side);
        if canvas == d.canvas {
            return;
        }
        self.undo.push(d.clone());
        self.redo.clear();
        self.pending = None;
        d.canvas = canvas;
        self.touch();
    }

    fn redraw_stage(&mut self) {
        self.version += 1;
        self.outline = None;
        self.backdrop_key = None;
        self.grid_key = None;
    }

    /// An empty picture of that many pixels, a draft until it is saved.
    pub(super) fn new_picture(&mut self, size: [u32; 2]) {
        self.flush();
        let mut d = IconDoc::new(&files::free_name("Untitled"));
        d.margin = 0.0;
        d.context = IconContext::Picture;
        d.canvas = Canvas::of(size[0], size[1]);
        self.homes.insert(d.name.clone(), Home::Draft);
        self.doc = Some(d);
        self.fresh();
        self.stencil = None;
        self.vec_layer = None;
        self.left_tab = 0;
        self.look = Appearance::Default;
        self.note.clear();
        self.start_drawing(vector::Tool::Rect);
    }

    /// The page beside the stage while the frame is chosen.
    pub(super) fn draw_crop_page(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let Some(crop) = self.crop else { return };
        ui.text(area[0] + 20.0, area[1] + 28.0, "Crop", 15.0, true, ui.ink, 0.95, Align::Left);
        let mut p = Page { crop, pressed: None };
        let mut n = page(&crop);
        n.show(ui, area[0] + 20.0, area[1] + 52.0, area[2] - 40.0, &mut p);
        drop(n);
        p.crop.typing = ui.editing();
        self.crop = Some(p.crop);
        if let Some(press) = p.pressed {
            self.end_crop(press == Press::Keep);
        }
    }

    /// The frame over the picture: what is outside is dimmed, the edges and corners are dragged. `rect` is the square.
    pub(super) fn draw_crop(&mut self, ui: &mut Ui<'_>, rect: [f32; 4]) {
        let Some(mut c) = self.crop else { return };
        let m = ui.mouse;
        if let Some((hold, from, was)) = c.drag {
            if ui.held {
                let by = [(m[0] - from[0]) / rect[2], (m[1] - from[1]) / rect[3]];
                c.frame = pulled(was, hold, by, c.ratio);
            } else {
                c.drag = None;
            }
        }
        let on = |f: [f32; 4]| [rect[0] + f[0] * rect[2], rect[1] + f[1] * rect[3], f[2] * rect[2], f[3] * rect[3]];
        let f = on(c.frame);
        let (right, bottom) = (rect[0] + rect[2], rect[1] + rect[3]);
        for shade in [[rect[0], rect[1], rect[2], f[1] - rect[1]], [rect[0], f[1] + f[3], rect[2], bottom - f[1] - f[3]], [rect[0], f[1], f[0] - rect[0], f[3]], [f[0] + f[2], f[1], right - f[0] - f[2], f[3]]] {
            if shade[2] > 0.0 && shade[3] > 0.0 {
                ui.fill(shade, 0.0, [0.0; 3], 0.6);
            }
        }
        // the thirds, then the edges, dark beside light so that they are seen on any picture
        for i in 1..3 {
            let t = i as f32 / 3.0;
            ui.fill([f[0] + f[2] * t, f[1], 1.0, f[3]], 0.0, [1.0; 3], 0.3);
            ui.fill([f[0], f[1] + f[3] * t, f[2], 1.0], 0.0, [1.0; 3], 0.3);
        }
        for (out, colour, a) in [(2.0, [0.0; 3], 0.45), (1.0, [1.0; 3], 0.95)] {
            let r = [f[0] - out, f[1] - out, f[2] + 2.0 * out, f[3] + 2.0 * out];
            for e in [[r[0], r[1], r[2], 1.0], [r[0], r[1] + r[3] - 1.0, r[2], 1.0], [r[0], r[1], 1.0, r[3]], [r[0] + r[2] - 1.0, r[1], 1.0, r[3]]] {
                ui.fill(e, 0.0, colour, a);
            }
        }
        // the handles: corners first, as they lie over the edges
        let mut over = inside(m, f).then_some([0i8, 0]);
        for hold in [[0, -1], [0, 1], [-1, 0], [1, 0], [-1, -1], [1, -1], [-1, 1], [1, 1]] as [[i8; 2]; 8] {
            let at = |k: usize| f[k] + f[k + 2] * (hold[k] as f32 + 1.0) / 2.0;
            let (x, y) = (at(0), at(1));
            let corner = hold[0] != 0 && hold[1] != 0;
            let (w, h) = if corner { (12.0, 12.0) } else if hold[0] == 0 { (22.0, 6.0) } else { (6.0, 22.0) };
            ui.fill([x - w / 2.0 - 1.0, y - h / 2.0 - 1.0, w + 2.0, h + 2.0], 4.0, [0.0; 3], 0.45);
            ui.fill([x - w / 2.0, y - h / 2.0, w, h], 3.0, [1.0; 3], 1.0);
            // (an edge is caught along all of it)
            let near = |k: usize, v: f32| if hold[k] == 0 { m[k] > f[k] && m[k] < f[k] + f[k + 2] } else { (m[k] - v).abs() < 9.0 };
            if near(0, x) && near(1, y) {
                over = Some(hold);
            }
        }
        if let Some(hold) = c.drag.map(|d| d.0).or(over) {
            ui.want_cursor(match hold {
                [0, 0] => Cursor::Move,
                [0, _] => Cursor::ResizeV,
                [_, 0] => Cursor::ResizeH,
                [a, b] if a == b => Cursor::ResizeNwse,
                _ => Cursor::ResizeNesw,
            });
            if ui.click && c.drag.is_none() {
                c.drag = Some((hold, m, c.frame));
            }
        }
        self.crop = Some(c);
    }
}
