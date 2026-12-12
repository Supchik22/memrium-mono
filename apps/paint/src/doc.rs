//! The picture and everything that changes it: brushes, flood fill, shapes, undo. No windowing in here, so it can
//! be tested on its own.

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pencil,
    Brush,
    Eraser,
    Fill,
    Picker,
    Zoom,
    Line,
    Rect,
    Round,
    Ellipse,
    Triangle,
    Select,
    Text,
}

impl Tool {
    pub fn is_shape(self) -> bool {
        matches!(self, Tool::Line | Tool::Rect | Tool::Round | Tool::Ellipse | Tool::Triangle)
    }
}

type Snapshot = (usize, usize, Vec<u8>);

/// An opaque RGBA picture with an undo history.
pub struct Doc {
    pub w: usize,
    pub h: usize,
    /// straight RGBA, row by row
    pub px: Vec<u8>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

const HISTORY: usize = 40;

fn sd_round_rect(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hw + r;
    let qy = (py - cy).abs() - hh + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Signed distance to a convex polygon given counter-clockwise or clockwise corners (negative inside).
fn sd_polygon(p: (f32, f32), pts: &[(f32, f32)]) -> f32 {
    let mut d = f32::MAX;
    let mut inside = true;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * ex + (p.1 - a.1) * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
        d = d.min((p.0 - (a.0 + ex * t)).hypot(p.1 - (a.1 + ey * t)));
        if ex * (p.1 - a.1) - ey * (p.0 - a.0) < 0.0 {
            inside = false;
        }
    }
    // the sign test above assumes one winding; accept either
    let mut inside_rev = true;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) > 0.0 {
            inside_rev = false;
        }
    }
    if inside || inside_rev {
        -d
    } else {
        d
    }
}

impl Doc {
    pub fn new(w: usize, h: usize) -> Doc {
        Doc { w, h, px: vec![255; w * h * 4], undo: Vec::new(), redo: Vec::new() }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return None;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        Some([self.px[i], self.px[i + 1], self.px[i + 2]])
    }

    fn put(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a <= 0.0 {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        let a = a.min(1.0);
        for k in 0..3 {
            self.px[i + k] = (c[k] as f32 * a + self.px[i + k] as f32 * (1.0 - a) + 0.5) as u8;
        }
        self.px[i + 3] = 255;
    }

    // ---- history

    /// Remember the picture as it is, before a change.
    pub fn snapshot(&mut self) {
        self.undo.push((self.w, self.h, self.px.clone()));
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some((w, h, px)) = self.undo.pop() else { return false };
        self.redo.push((self.w, self.h, std::mem::replace(&mut self.px, px)));
        self.w = w;
        self.h = h;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some((w, h, px)) = self.redo.pop() else { return false };
        self.undo.push((self.w, self.h, std::mem::replace(&mut self.px, px)));
        self.w = w;
        self.h = h;
        true
    }

    // ---- brushes

    /// A round dab of radius `r` centred on (cx, cy); `soft` anti-aliases the edge.
    pub fn stamp(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, soft: bool) {
        let r = r.max(0.7);
        for y in (cy - r - 1.0).floor() as i32..=(cy + r + 1.0).ceil() as i32 {
            for x in (cx - r - 1.0).floor() as i32..=(cx + r + 1.0).ceil() as i32 {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                let cov = if soft { (r - d + 0.5).clamp(0.0, 1.0) } else if d <= r { 1.0 } else { 0.0 };
                self.put(x, y, c, cov);
            }
        }
    }

    pub fn stroke(&mut self, a: (f32, f32), b: (f32, f32), size: f32, c: Rgb, soft: bool) {
        let r = size / 2.0;
        let dist = (b.0 - a.0).hypot(b.1 - a.1);
        let n = (dist / (r * 0.5).max(0.5)).ceil().max(1.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.stamp(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, c, soft);
        }
    }

    /// A 1 px hard line (Bresenham).
    pub fn pencil(&mut self, a: (i32, i32), b: (i32, i32), c: Rgb) {
        let (mut x, mut y) = a;
        let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
        let (sx, sy) = (if a.0 < b.0 { 1 } else { -1 }, if a.1 < b.1 { 1 } else { -1 });
        let mut err = dx + dy;
        loop {
            self.put(x, y, c, 1.0);
            if (x, y) == b {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Fill the connected area of the colour under (x, y).
    pub fn flood(&mut self, x: i32, y: i32, c: Rgb) {
        let Some(target) = self.get(x, y) else { return };
        if target == c {
            return;
        }
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if self.get(x, y) != Some(target) {
                continue;
            }
            // run left and right along the row, then look at the rows above and below
            let (mut l, mut r) = (x, x);
            while self.get(l - 1, y) == Some(target) {
                l -= 1;
            }
            while self.get(r + 1, y) == Some(target) {
                r += 1;
            }
            for xx in l..=r {
                self.put(xx, y, c, 1.0);
            }
            for yy in [y - 1, y + 1] {
                let mut inside = false;
                for xx in l..=r {
                    let hit = self.get(xx, yy) == Some(target);
                    if hit && !inside {
                        stack.push((xx, yy));
                    }
                    inside = hit;
                }
            }
        }
    }

    // ---- shapes

    /// Draw a shape dragged from `a` to `b`: an outline of width `t` in one colour and/or a fill in another.
    pub fn shape(&mut self, kind: Tool, a: (f32, f32), b: (f32, f32), t: f32, outline: Option<Rgb>, fill: Option<Rgb>) {
        if kind == Tool::Line {
            if let Some(c) = outline.or(fill) {
                self.stroke(a, b, t, c, true);
            }
            return;
        }
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        let (cx, cy, hw, hh) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
        let corner = (hw.min(hh) * 0.5).min(18.0);
        let tri = [((x0 + x1) / 2.0, y0), (x1, y1), (x0, y1)];
        let sdf = |px: f32, py: f32| -> f32 {
            match kind {
                Tool::Rect => sd_round_rect(px, py, cx, cy, hw, hh, 0.0),
                Tool::Round => sd_round_rect(px, py, cx, cy, hw, hh, corner),
                Tool::Ellipse => {
                    let (rx, ry) = (hw.max(0.5), hh.max(0.5));
                    (((px - cx) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt().mul_add(1.0, -1.0) * rx.min(ry)
                }
                _ => sd_polygon((px, py), &tri),
            }
        };
        let pad = t / 2.0 + 2.0;
        for y in (y0 - pad).floor() as i32..=(y1 + pad).ceil() as i32 {
            for x in (x0 - pad).floor() as i32..=(x1 + pad).ceil() as i32 {
                let d = sdf(x as f32 + 0.5, y as f32 + 0.5);
                if let Some(f) = fill {
                    self.put(x, y, f, (0.5 - d).clamp(0.0, 1.0));
                }
                if let Some(o) = outline {
                    self.put(x, y, o, (0.5 - (d.abs() - t / 2.0)).clamp(0.0, 1.0));
                }
            }
        }
    }

    // ---- regions and the clipboard

    pub fn plot(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        self.put(x, y, c, a);
    }

    /// A copy of the rectangle (clipped to the picture): (width, height, RGBA).
    pub fn region(&self, x: i32, y: i32, w: i32, h: i32) -> Option<(usize, usize, Vec<u8>)> {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w as i32), (y + h).min(self.h as i32));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (rw, rh) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let mut out = Vec::with_capacity(rw * rh * 4);
        for yy in y0..y1 {
            let i = (yy as usize * self.w + x0 as usize) * 4;
            out.extend_from_slice(&self.px[i..i + rw * 4]);
        }
        Some((rw, rh, out))
    }

    /// Put a picture down with its top-left at (x, y), clipped.
    pub fn paste(&mut self, x: i32, y: i32, w: usize, h: usize, px: &[u8]) {
        for row in 0..h {
            for col in 0..w {
                let (dx, dy) = (x + col as i32, y + row as i32);
                if dx < 0 || dy < 0 || dx as usize >= self.w || dy as usize >= self.h {
                    continue;
                }
                let (s, d) = ((row * w + col) * 4, (dy as usize * self.w + dx as usize) * 4);
                self.px[d..d + 3].copy_from_slice(&px[s..s + 3]);
                self.px[d + 3] = 255;
            }
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                self.put(xx, yy, c, 1.0);
            }
        }
    }

    /// Keep only the rectangle.
    pub fn crop(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let Some((rw, rh, px)) = self.region(x, y, w, h) else { return false };
        self.w = rw;
        self.h = rh;
        self.px = px;
        true
    }

    pub fn rotate_cw(&mut self) {
        let (w, h) = (self.w, self.h);
        let mut px = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                // (x, y) goes to (h - 1 - y, x) in the new h x w picture
                let (nx, ny) = (h - 1 - y, x);
                let (s, d) = ((y * w + x) * 4, (ny * h + nx) * 4);
                px[d..d + 4].copy_from_slice(&self.px[s..s + 4]);
            }
        }
        self.w = h;
        self.h = w;
        self.px = px;
    }

    // ---- size and files

    /// Change the canvas size; new area is white, shrinking crops.
    pub fn resize(&mut self, w: usize, h: usize) {
        let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
        let mut px = vec![255u8; w * h * 4];
        for y in 0..h.min(self.h) {
            let n = w.min(self.w) * 4;
            px[y * w * 4..y * w * 4 + n].copy_from_slice(&self.px[y * self.w * 4..y * self.w * 4 + n]);
        }
        self.w = w;
        self.h = h;
        self.px = px;
    }

    pub fn load(path: &std::path::Path) -> Result<Doc, String> {
        let img = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let mut px = img.into_raw();
        // flatten transparency onto white: this canvas is opaque
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as f32 / 255.0;
            for k in 0..3 {
                p[k] = (p[k] as f32 * a + 255.0 * (1.0 - a) + 0.5) as u8;
            }
            p[3] = 255;
        }
        Ok(Doc { w, h, px, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let img = image::RgbaImage::from_raw(self.w as u32, self.h as u32, self.px.clone()).ok_or("bad size")?;
        img.save(path).map_err(|e| e.to_string())
    }
}

/// PNG bytes of an RGBA picture.
pub fn encode_png(w: usize, h: usize, px: &[u8]) -> Option<Vec<u8>> {
    let img = image::RgbaImage::from_raw(w as u32, h as u32, px.to_vec())?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// (width, height, opaque RGBA) from image bytes of any supported format.
pub fn decode_image(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut px = img.into_raw();
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as f32 / 255.0;
        for k in 0..3 {
            p[k] = (p[k] as f32 * a + 255.0 * (1.0 - a) + 0.5) as u8;
        }
        p[3] = 255;
    }
    Some((w, h, px))
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgb {
    let (h, s, v) = (h.rem_euclid(360.0) / 60.0, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let (i, f) = (h.floor() as i32, h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0 + 0.5) as u8, (g * 255.0 + 0.5) as u8, (b * 255.0 + 0.5) as u8]
}

pub fn rgb_to_hsv(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = [255, 0, 0];

    #[test]
    fn flood_fills_only_the_connected_area() {
        let mut d = Doc::new(10, 10);
        // a vertical wall splits the picture
        for y in 0..10 {
            d.put(5, y, [0, 0, 0], 1.0);
        }
        d.flood(1, 1, RED);
        assert_eq!(d.get(0, 9), Some(RED));
        assert_eq!(d.get(4, 5), Some(RED));
        assert_eq!(d.get(5, 5), Some([0, 0, 0]));
        assert_eq!(d.get(6, 5), Some([255, 255, 255]));
    }

    #[test]
    fn undo_and_redo_restore_the_picture() {
        let mut d = Doc::new(4, 4);
        d.snapshot();
        d.flood(0, 0, RED);
        assert_eq!(d.get(2, 2), Some(RED));
        assert!(d.undo());
        assert_eq!(d.get(2, 2), Some([255, 255, 255]));
        assert!(d.redo());
        assert_eq!(d.get(2, 2), Some(RED));
        assert!(!d.redo());
    }

    #[test]
    fn rectangle_fill_and_outline() {
        let mut d = Doc::new(40, 40);
        d.shape(Tool::Rect, (5.0, 5.0), (30.0, 30.0), 3.0, Some([0, 0, 0]), Some(RED));
        assert_eq!(d.get(17, 17), Some(RED));
        assert_eq!(d.get(5, 17), Some([0, 0, 0]));
        assert_eq!(d.get(35, 35), Some([255, 255, 255]));
    }

    #[test]
    fn triangle_is_filled_inside_only() {
        let mut d = Doc::new(40, 40);
        d.shape(Tool::Triangle, (5.0, 5.0), (35.0, 35.0), 1.0, None, Some(RED));
        assert_eq!(d.get(20, 30), Some(RED));
        assert_eq!(d.get(6, 8), Some([255, 255, 255]));
    }

    #[test]
    fn resize_keeps_pixels_and_whitens_new_area() {
        let mut d = Doc::new(4, 4);
        d.flood(0, 0, RED);
        d.resize(6, 2);
        assert_eq!((d.w, d.h), (6, 2));
        assert_eq!(d.get(3, 1), Some(RED));
        assert_eq!(d.get(5, 1), Some([255, 255, 255]));
    }

    #[test]
    fn crop_rotate_and_copy_paste() {
        let mut d = Doc::new(4, 2);
        d.fill_rect(0, 0, 1, 1, RED);
        // rotating 90 degrees clockwise sends the top-left corner to the top-right
        d.rotate_cw();
        assert_eq!((d.w, d.h), (2, 4));
        assert_eq!(d.get(1, 0), Some(RED));
        let (w, h, px) = d.region(0, 0, 2, 2).unwrap();
        let mut e = Doc::new(5, 5);
        e.paste(2, 2, w, h, &px);
        assert_eq!(e.get(3, 2), Some(RED));
        assert_eq!(e.get(0, 0), Some([255, 255, 255]));
        assert!(e.crop(2, 2, 2, 2));
        assert_eq!((e.w, e.h), (2, 2));
    }

    #[test]
    fn png_round_trip() {
        let mut d = Doc::new(3, 3);
        d.fill_rect(1, 1, 1, 1, RED);
        let bytes = encode_png(d.w, d.h, &d.px).unwrap();
        let (w, h, px) = decode_image(&bytes).unwrap();
        assert_eq!((w, h), (3, 3));
        assert_eq!(&px[(4 * 3 + 4)..(4 * 3 + 7)], &[255, 0, 0]);
    }

    #[test]
    fn hsv_round_trip() {
        for c in [[10u8, 200, 30], [255, 0, 0], [0, 0, 0], [90, 90, 200]] {
            let (h, s, v) = rgb_to_hsv(c);
            let b = hsv_to_rgb(h, s, v);
            for k in 0..3 {
                assert!((b[k] as i32 - c[k] as i32).abs() <= 1, "{c:?} -> {b:?}");
            }
        }
    }
}
