//! The middle: the icon over what is behind it, its handles, the looks side by side, the spray and the eyedropper.

use super::*;

pub(super) fn grid_label((look, by_icon): GridLook) -> &'static str {
    if by_icon {
        "Tinted by icon"
    } else {
        look.label()
    }
}

/// The outline of a drawn shape (its alpha), in `colour`, with a faint wash inside: the picture that marks the selection.
pub(super) fn outline_of(mask: &image::RgbaImage, colour: [f32; 3]) -> image::RgbaImage {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    let a: Vec<f32> = mask.pixels().map(|p| p[3] as f32 / 255.0).collect();
    // grey-scale dilation and erosion by 2 pixels, one direction at a time; their difference is the edge
    let pass = |src: &[f32], horizontal: bool, grow: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut v = if grow { 0.0f32 } else { 1.0 };
                for d in -2i32..=2 {
                    let (xx, yy) = if horizontal { ((x as i32 + d).clamp(0, w as i32 - 1) as usize, y) } else { (x, (y as i32 + d).clamp(0, h as i32 - 1) as usize) };
                    let s = src[yy * w + xx];
                    v = if grow { v.max(s) } else { v.min(s) };
                }
                out[y * w + x] = v;
            }
        }
        out
    };
    let dil = pass(&pass(&a, true, true), false, true);
    let ero = pass(&pass(&a, true, false), false, false);
    let mut out = image::RgbaImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let alpha = ((dil[i] - ero[i]) * 1.4).max(a[i] * 0.12).clamp(0.0, 1.0);
            if alpha > 0.0 {
                out.put_pixel(x as u32, y as u32, image::Rgba([(colour[0] * 255.0) as u8, (colour[1] * 255.0) as u8, (colour[2] * 255.0) as u8, (alpha * 255.0) as u8]));
            }
        }
    }
    out
}

impl Composer {
    pub(super) fn set_zoom(&mut self, z: f32) {
        let z = (z * 20.0).round() / 20.0;
        let z = z.clamp(0.5, 2.0);
        if (z - self.zoom).abs() > 1e-4 {
            self.zoom = z;
            // the picture is drawn again at the new size
            self.version += 1;
            self.outline = None;
            self.thumbs.clear();
        }
    }

    /// The stage, with controls that can be read on it: it is dark or light by what is behind the icon, not by the theme.
    pub(super) fn draw_stage(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let theme = (ui.dark, ui.ink);
        let dark = self.backdrop != 1;
        if dark != ui.dark {
            (ui.dark, ui.ink) = (dark, design::ink(ui.accent, dark));
        }
        self.draw_on_stage(ui, area);
        (ui.dark, ui.ink) = theme;
    }

    fn draw_on_stage(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let stage = [area[0], area[1], area[2] - 8.0, area[3] - 8.0];
        self.stage = stage;
        let round = ui.corner(18.0);
        match self.backdrop {
            0 => ui.grad(stage, round, [0.0, 0.0, 0.0], [0.045, 0.045, 0.06], 1.0),
            1 => ui.grad(stage, round, [0.97, 0.97, 0.985], [0.84, 0.86, 0.91], 1.0),
            2 => ui.grad(stage, round, [0.95, 0.45, 0.35], [0.30, 0.25, 0.65], 1.0),
            _ if self.photo() => self.paint_wall(ui, round),
            _ => ui.grad(stage, round, [0.0, 0.0, 0.0], [0.045, 0.045, 0.06], 1.0),
        }
        let light = self.backdrop == 1;
        let sc = if light { [0.1, 0.1, 0.12] } else { [1.0, 1.0, 1.0] };

        // the looks (the system's styles, each light or dark), history and the backdrop
        let (mut style, dark) = self.look.parts();
        let mut mode = if dark { 1 } else { 0 };
        // (what lies on the photo has a bed: the looks, the light, the ground, the wallpaper's name and the row at the bottom)
        let (left, right, low) = (stage[0] + 14.0, stage[0] + stage[2] - 14.0, stage[1] + stage[3] - 42.0);
        for r in [[left, stage[1] + 14.0, 204.0, 28.0], [stage[0] + 226.0, stage[1] + 14.0, 116.0, 28.0], [stage[0] + 354.0, stage[1] + 14.0, 76.0, 28.0], [right - 78.0, stage[1] + 14.0, 78.0, 28.0], [right - 226.0, stage[1] + 48.0, 226.0, 24.0], [left, low, 130.0, 28.0], [stage[0] + stage[2] / 2.0 - 100.0, low, 200.0, 28.0], [right - 136.0, low, 136.0, 28.0]] {
            let round = ui.corner(r[3] / 2.0);
            self.stage_bed(ui, r, round);
        }
        let mut changed = ui.segmented([stage[0] + 14.0, stage[1] + 14.0, 204.0, 28.0], &["Default", "Clear", "Tinted"], &mut style);
        changed |= ui.segmented([stage[0] + 226.0, stage[1] + 14.0, 116.0, 28.0], &["Light", "Dark"], &mut mode);
        if changed {
            self.look = Appearance::from_parts(style, mode == 1);
            self.by_icon = false;
            self.outline = None;
        }
        let x = stage[0] + 350.0;
        // where the light comes from
        {
            let r = [x + 4.0, stage[1] + 14.0, 28.0, 28.0];
            let c = [r[0] + 14.0, r[1] + 14.0];
            ui.fill(r, 14.0, sc, 0.12);
            let a = self.tune.light.to_radians();
            ui.fill([c[0] + a.cos() * 8.5 - 3.5, c[1] + a.sin() * 8.5 - 3.5, 7.0, 7.0], 3.5, ui.accent, 1.0);
            if ui.hit(r) {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    self.dial_drag = true;
                }
            }
            if self.dial_drag {
                if ui.held {
                    let deg = (ui.mouse[1] - c[1]).atan2(ui.mouse[0] - c[0]).to_degrees().rem_euclid(360.0).round();
                    let t = GlassTune { light: deg, ..self.tune };
                    self.apply_tune(t);
                } else {
                    self.dial_drag = false;
                }
            }
            ui.text(r[0] + 38.0, r[1] + 19.0, &format!("{}°", self.tune.light.round()), 12.0, false, sc, 0.7, Align::Left);
        }
        // the ground of the stage
        let names = ["Dark", "Light", "Colour", "Photo"];
        {
            let r = [stage[0] + stage[2] - 92.0, stage[1] + 14.0, 78.0, 28.0];
            ui.fill(r, 14.0, sc, 0.12);
            ui.glyph(r[0] + 16.0, r[1] + 14.0, 15.0, "image", sc, 0.85);
            ui.text(r[0] + 30.0, r[1] + 19.0, names[self.backdrop], 12.0, false, sc, 0.85, Align::Left);
            if ui.hit(r) {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    self.backdrop = (self.backdrop + 1) % 4;
                    self.backdrop_key = None;
                }
            }
        }
        if self.backdrop == 3 && !self.walls.is_empty() {
            let name = fit(ui, &self.walls[self.wall].0, 12.0, false, 170.0);
            let step = {
                let mut step = 0i32;
                let y = stage[1] + 48.0;
                let right = stage[0] + stage[2] - 14.0;
                for (dx, glyph, d) in [(0.0, "›", 1), (-30.0, "‹", -1)] {
                    let r = [right - 26.0 + dx - if d == -1 { 170.0 } else { 0.0 }, y, 26.0, 24.0];
                    if ui.button(r, glyph, false) {
                        step = d;
                    }
                }
                ui.text(right - 26.0 - 85.0 - 2.0, y + 16.0, &name, 12.0, false, [1.0; 3], 0.9, Align::Center);
                step
            };
            if step != 0 {
                self.wall = (self.wall as i32 + step).rem_euclid(self.walls.len() as i32) as usize;
            }
        }

        // what is shown: the icon being edited, or all its looks side by side
        let mut view = self.view;
        if ui.segmented([stage[0] + stage[2] / 2.0 - 100.0, stage[1] + stage[3] - 42.0, 200.0, 28.0], &["Edit", "All looks"], &mut view) {
            self.view = view;
            self.cdrag = None;
        }
        let mut flat = usize::from(self.flat);
        if ui.segmented([stage[0] + 14.0, stage[1] + stage[3] - 42.0, 130.0, 28.0], &["Glass", "Flat"], &mut flat) {
            self.flat = flat == 1;
            // a new picture is wanted although the document is the same
            self.version += 1;
            self.thumbs.clear();
        }
        // the size of the icon
        {
            let y = stage[1] + stage[3] - 42.0;
            let r = [stage[0] + stage[2] - 150.0, y, 136.0, 28.0];
            ui.fill(r, 14.0, sc, 0.1);
            let mut z = self.zoom;
            for (label, dx, step) in [("−", 0.0, -0.1), ("+", 108.0, 0.1)] {
                let b = [r[0] + dx, r[1], 28.0, 28.0];
                if ui.hit(b) {
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        z += step;
                    }
                }
                ui.text(b[0] + 14.0, b[1] + 19.0, label, 16.0, true, sc, 0.9, Align::Center);
            }
            let mid = [r[0] + 28.0, r[1], 80.0, 28.0];
            if ui.hit(mid) && ui.click {
                z = 1.0;
            }
            ui.text(mid[0] + 40.0, mid[1] + 18.5, &format!("{}%", (self.zoom * 100.0).round()), 12.5, false, sc, 0.85, Align::Center);
            if ui.scroll != 0.0 && ui.mods.ctrl && inside(ui.mouse, stage) {
                z += if ui.scroll > 0.0 { -0.1 } else { 0.1 };
            }
            self.set_zoom(z);
        }
        if self.view == 1 {
            self.draw_grid(ui, stage, sc);
            return;
        }

        // the icon, under the controls; a picture in the middle of all the room between the toolbox, the hint and the looks
        let canvas = self.canvas();
        if self.is_picture() {
            let (side, top, low) = (76.0, 96.0, if self.crop.is_some() { 64.0 } else { 72.0 + STRIP_H + 10.0 });
            let room = [(stage[2] - 2.0 * side).max(80.0), (stage[3] - top - low).max(80.0)];
            if room != self.room {
                self.room = room;
                self.version += 1;
            }
            let big = self.n() as f32;
            let middle = [stage[0] + side + room[0] / 2.0, stage[1] + top + room[1] / 2.0];
            let half = |k: usize| (canvas.frame[k] + canvas.frame[k + 2] / 2.0) * big;
            self.big_rect = [(middle[0] - half(0)).round(), (middle[1] - half(1)).round(), big, big];
        } else {
            let big = self.n() as f32;
            let top = if self.backdrop == 3 { 78.0 } else { 58.0 };
            self.big_rect = [stage[0] + stage[2] / 2.0 - big / 2.0, stage[1] + top, big, big];
        }
        let rect = self.big_rect;
        let seen = canvas.within(rect);
        self.update_backdrop(rect);
        if let Some(s) = &self.shown {
            let side = s.img.width() as f32;
            ui.push_clip(stage);
            ui.picture(seen, &s.big, canvas.within([0.0, 0.0, side, side]), 1.0);
            ui.pop_clip();
        }
        if self.crop.is_some() {
            self.draw_crop(ui, rect);
            return;
        }
        if !canvas.is_whole() {
            // where the picture ends, though it may be empty there
            for e in [[seen[0] - 1.0, seen[1] - 1.0, seen[2] + 2.0, 1.0], [seen[0] - 1.0, seen[1] + seen[3], seen[2] + 2.0, 1.0], [seen[0] - 1.0, seen[1], 1.0, seen[3]], [seen[0] + seen[2], seen[1], 1.0, seen[3]]] {
                ui.fill(e, 0.0, sc, 0.25);
            }
        }
        self.vec.status.clear();
        self.stage_bed(ui, [stage[0] + 14.0, stage[1] + 56.0, 48.0, vector::Tool::ALL.len() as f32 * 40.0 + 26.0], 16.0);
        self.vec.toolbox(ui, stage[0] + 14.0, stage[1] + 56.0);
        self.spray_button(ui, [stage[0] + 70.0, stage[1] + 80.0, 48.0, 44.0]);
        if self.spraying().is_some() {
            self.spray_stage(ui, rect);
        } else if self.drawing() {
            self.vec_stage(ui, stage, rect);
        } else {
            self.draw_outline(ui, rect);
        }
        if !self.vec.status.is_empty() || self.drawing() {
            let status = if self.vec.status.is_empty() { self.vec.hint() } else { self.vec.status.clone() };
            let status = fit(ui, &status, 12.0, false, stage[2] - 250.0);
            // (above the ruler when there is one)
            let up = if self.vec.rulers && self.drawing() { 57.0 } else { 66.0 };
            let tw = ui.measure_raw(&status, 12.0, false);
            self.stage_bed(ui, [stage[0] + 66.0, stage[1] + up - 14.0, tw + 14.0, 19.0], 7.0);
            ui.text_raw(stage[0] + 72.0, stage[1] + up, &status, 12.0, false, sc, 0.65, Align::Left);
        }
        if let Some(sh) = self.shown.as_ref().filter(|_| !self.is_picture()) {
            // and smaller, as it is used
            // (the row of controls along the bottom of the stage keeps its place)
            let bottom = seen[1] + seen[3];
            let room = stage[1] + stage[3] - bottom - 30.0 - 50.0 - STRIP_H;
            let sizes: Vec<&(u32, Arc<Pic>)> = sh.small.iter().filter(|(n, _)| *n as f32 <= room.max(40.0)).collect();
            if !sizes.is_empty() {
                let total: f32 = sizes.iter().map(|(n, _)| *n as f32 + 24.0).sum::<f32>() - 24.0;
                let mut sx = stage[0] + stage[2] / 2.0 - total / 2.0;
                let row_h = sizes[0].0 as f32;
                for (n, pic) in sizes {
                    let f = *n as f32;
                    ui.picture([sx, bottom + 20.0 + (row_h - f) / 2.0, f, f], pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
                    sx += f + 24.0;
                }
            }
        } else if self.doc.is_none() {
            ui.text(stage[0] + stage[2] / 2.0, rect[1] + rect[3] / 2.0, "Pick an icon in the Icons tab", 13.0, false, sc, 0.6, Align::Center);
        }
        if self.doc.is_some() {
            self.draw_strip(ui, stage, sc);
        }
        self.eyedropper(ui);
    }

    /// The part of the wallpaper (in its pixels) that fills `stage`.
    pub(super) fn wall_src(pic: &Pic, aspect: f32, stage: [f32; 4]) -> [f32; 4] {
        let want = stage[2] / stage[3];
        let (iw, ih) = (pic.w as f32, pic.h as f32);
        if aspect > want {
            let w = ih * want;
            [(iw - w) / 2.0, 0.0, w, ih]
        } else {
            let h = iw / want;
            [0.0, (ih - h) / 2.0, iw, h]
        }
    }

    /// What the photo shows at `rect` of the window, as a picture of `n` pixels: the glass is drawn over it.
    pub(super) fn crop_behind(&self, rect: [f32; 4], n: u32) -> Option<Arc<image::RgbaImage>> {
        let (Some((_, pic, aspect)), Some(img)) = (&self.wall_pic, &self.wall_img) else { return None };
        let win = self.stage;
        let src = Self::wall_src(pic, *aspect, win);
        let k = src[2] / win[2];
        let at = [(src[0] + (rect[0] - win[0]) * k).round(), (src[1] + (rect[1] - win[1]) * k).round()];
        let size = [(rect[2] * k).round().max(1.0), (rect[3] * k).round().max(1.0)];
        // (the square around a cropped picture can reach out of the window: there the edge of the photo goes on)
        if at[0] < 0.0 || at[1] < 0.0 || at[0] + size[0] > img.width() as f32 || at[1] + size[1] > img.height() as f32 {
            let (mw, mh) = (img.width().checked_sub(1)? as f32, img.height().checked_sub(1)? as f32);
            let step = [size[0] / n as f32, size[1] / n as f32];
            return Some(Arc::new(image::RgbaImage::from_fn(n, n, |x, y| {
                let p = [at[0] + (x as f32 + 0.5) * step[0], at[1] + (y as f32 + 0.5) * step[1]];
                let mut p = *img.get_pixel(p[0].clamp(0.0, mw) as u32, p[1].clamp(0.0, mh) as u32);
                p[3] = 255;
                p
            })));
        }
        let crop = [at[0], at[1], size[0], size[1]].map(|v| v as u32);
        let (w, h) = (crop[2].min(img.width().saturating_sub(crop[0])), crop[3].min(img.height().saturating_sub(crop[1])));
        if w == 0 || h == 0 {
            return None;
        }
        let part = image::imageops::crop_imm(&**img, crop[0], crop[1], w, h).to_image();
        let mut part = image::imageops::resize(&part, n, n, image::imageops::FilterType::Triangle);
        for p in part.pixels_mut() {
            p[3] = 255;
        }
        Some(Arc::new(part))
    }

    pub(super) fn rect_key(r: [f32; 4]) -> [i32; 4] {
        [r[0] as i32, r[1] as i32, r[2] as i32, r[3] as i32]
    }

    /// What is under the icon on the stage. Without the photo (or when the icon is not on the stage) there is none and the
    /// glass has nothing to show.
    pub(super) fn update_backdrop(&mut self, rect: [f32; 4]) {
        let key = (self.backdrop_img_wall(), Self::rect_key(self.stage), Self::rect_key(rect));
        if !self.photo() || self.view != 0 {
            if self.behind.take().is_some() {
                self.version += 1;
            }
            self.backdrop_key = None;
            return;
        }
        if self.backdrop_key == Some(key) {
            return;
        }
        self.backdrop_key = Some(key);
        if let Some(part) = self.crop_behind(rect, self.n_px()) {
            self.behind = Some(part);
            self.version += 1;
        }
    }

    /// What is under each of the six looks of the overview.
    pub(super) fn update_grid_behind(&mut self, cells: &[[f32; 4]]) {
        let key = (self.backdrop_img_wall(), Self::rect_key(self.stage), Self::rect_key(cells[0]));
        if !self.photo() {
            if self.grid_behind.take().is_some() {
                self.version += 1;
            }
            self.grid_key = None;
            return;
        }
        if self.grid_key == Some(key) {
            return;
        }
        self.grid_key = Some(key);
        self.grid_behind = Some(cells.iter().filter_map(|c| self.crop_behind(*c, GRID_N)).collect());
        self.version += 1;
    }

    pub(super) fn backdrop_img_wall(&self) -> usize {
        self.wall_pic.as_ref().map_or(usize::MAX, |w| w.0)
    }

    /// The wallpaper picked, loaded when first wanted and when another is picked.
    pub(super) fn ensure_wall(&mut self) {
        if self.walls.is_empty() {
            self.walls = wallpapers::scan();
            // the one the icons look best on comes first, and is the one shown
            if let Some(p) = wallpapers::named(PREFERRED_WALLPAPER) {
                self.walls.retain(|w| w.1 != p.1);
                self.walls.insert(0, p);
                self.wall = 0;
            }
        }
        if self.walls.is_empty() {
            return;
        }
        self.wall = self.wall.min(self.walls.len() - 1);
        if self.wall_pic.as_ref().map(|w| w.0) != Some(self.wall) {
            let img = wallpapers::load(&self.walls[self.wall].1, 1600);
            self.wall_pic = img.as_ref().map(|i| (self.wall, Arc::new(Pic::from_rgba(i.width(), i.height(), i.as_raw())), i.width() as f32 / i.height() as f32));
            self.wall_img = img.map(Arc::new);
            self.backdrop_key = None;
            self.grid_key = None;
        }
    }

    /// A solid dark bed for controls that lie on the photo (on a plain stage they are read without one).
    pub(super) fn stage_bed(&self, ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
        if self.photo() {
            ui.fill(r, radius, [0.10, 0.10, 0.11], 0.86);
        }
    }

    /// The photo is the ground of the stage.
    pub(super) fn photo(&self) -> bool {
        self.backdrop == 3 && self.wall_pic.is_some()
    }

    /// The wallpaper over the stage, its corners as round as the stage's (cut anew when the stage changes).
    fn paint_wall(&mut self, ui: &mut Ui<'_>, round: f32) {
        let stage = self.stage;
        let (Some((at, pic, aspect)), Some(img)) = (&self.wall_pic, &self.wall_img) else { return };
        let key = (*at, Self::rect_key([stage[2], stage[3], round, 0.0]));
        if self.wall_stage.as_ref().map(|w| w.0) != Some(key) {
            let src = Self::wall_src(pic, *aspect, stage);
            let mut cut = image::imageops::crop_imm(&**img, src[0] as u32, src[1] as u32, (src[2] as u32).max(1), (src[3] as u32).max(1)).to_image();
            let (w, h) = cut.dimensions();
            let r = (round * w as f32 / stage[2]).min(w.min(h) as f32 / 2.0);
            let n = r.ceil() as u32;
            for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))) {
                let cover = (r + 0.5 - (r - x as f32 - 0.5).hypot(r - y as f32 - 0.5)).clamp(0.0, 1.0);
                for p in [[x, y], [w - 1 - x, y], [x, h - 1 - y], [w - 1 - x, h - 1 - y]] {
                    cut.get_pixel_mut(p[0], p[1])[3] = (cover * 255.0).round() as u8;
                }
            }
            self.wall_stage = Some((key, Arc::new(Pic::from_rgba(w, h, cut.as_raw()))));
        }
        if let Some((_, cut)) = &self.wall_stage {
            ui.picture(stage, cut, [0.0, 0.0, cut.w as f32, cut.h as f32], 1.0);
        }
    }

    /// The six looks of the icon side by side, drawn again as it changes. A click on one makes it the look being edited.
    /// The row along the bottom of the stage with the icon in every look (light above in the overview, here light then dark);
    /// a click takes a look to the stage.
    pub(super) fn draw_strip(&mut self, ui: &mut Ui<'_>, stage: [f32; 4], sc: [f32; 3]) {
        let (accent, l) = (ui.accent, STRIP_N);
        // roomy gaps between the tiles, as wide as the stage lets them be
        let gap = ((stage[2] - 40.0 - 7.0 * l) / 6.0).clamp(22.0, 44.0);
        let total = 7.0 * l + 6.0 * gap;
        let x0 = stage[0] + stage[2] / 2.0 - total / 2.0;
        let y = stage[1] + stage[3] - 50.0 - 22.0 - l;
        if x0 < stage[0] + 8.0 || y < self.canvas().within(self.big_rect).iter().skip(1).step_by(2).sum::<f32>() + 8.0 {
            return;
        }
        let cells: Vec<[f32; 4]> = (0..7).map(|k| [x0 + k as f32 * (l + gap), y, l, l]).collect();
        let canvas = self.canvas();
        self.update_grid_behind(&cells.iter().map(|c| canvas.around(*c)).collect::<Vec<_>>());
        self.grid_rects.clear();
        let pics = self.grid.as_ref().map(|g| g.1.clone()).unwrap_or_default();
        // (under the names only: a tile already carries the photo that is behind it)
        self.stage_bed(ui, [x0 - 10.0, y + l + 5.0, total + 20.0, 19.0], 7.0);
        let mut chosen = None;
        for (k, look) in GRID_ORDER.iter().enumerate() {
            let r = cells[k];
            self.grid_rects.push((*look, r));
            let hit = [r[0] - 6.0, r[1] - 6.0, r[2] + 12.0, r[3] + 28.0];
            let hov = ui.hit(hit);
            if *look == (self.look, self.by_icon && self.look == Appearance::TintedLight) {
                ui.fill(hit, 12.0, accent, 0.22);
            } else if hov {
                ui.fill(hit, 12.0, sc, 0.07);
            }
            if let Some((_, pic)) = pics.iter().find(|(lk, _)| lk == look) {
                ui.picture(canvas.within(canvas.around(r)), pic, canvas.within([0.0, 0.0, GRID_N as f32, GRID_N as f32]), 1.0);
            }
            ui.text(r[0] + r[2] / 2.0, r[1] + r[3] + 14.0, grid_label(*look), 10.5, *look == (self.look, self.by_icon && self.look == Appearance::TintedLight), sc, 0.8, Align::Center);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    chosen = Some(*look);
                }
            }
        }
        if let Some(lk) = chosen {
            self.look = lk.0;
            self.by_icon = lk.1;
            self.outline = None;
        }
    }

    pub(super) fn draw_grid(&mut self, ui: &mut Ui<'_>, stage: [f32; 4], sc: [f32; 3]) {
        self.grid_rects.clear();
        let accent = ui.accent;
        let avail_h = stage[3] - 56.0 - 52.0;
        let cell = (GRID_N as f32).min(avail_h / 2.0 - 36.0).min((stage[2] - 40.0) / 4.0 - 8.0).max(80.0);
        let gap_x = ((stage[2] - 4.0 * cell) / 5.0).max(8.0);
        let top = stage[1] + 56.0 + (avail_h - 2.0 * (cell + 36.0)).max(0.0) / 2.0;
        let cells: Vec<[f32; 4]> = (0..7).map(|k| [stage[0] + gap_x + (k % 4) as f32 * (cell + gap_x), top + (k / 4) as f32 * (cell + 36.0), cell, cell]).collect();
        let canvas = self.canvas();
        self.update_grid_behind(&cells.iter().map(|c| canvas.around(*c)).collect::<Vec<_>>());
        let Some((_, pics)) = self.grid.clone() else {
            ui.text(stage[0] + stage[2] / 2.0, stage[1] + stage[3] / 2.0, "Drawing the looks…", 13.0, false, sc, 0.6, Align::Center);
            return;
        };
        let mut chosen = None;
        for (k, look) in GRID_ORDER.iter().enumerate() {
            let (col, row) = (k % 4, k / 4);
            let r = [stage[0] + gap_x + col as f32 * (cell + gap_x), top + row as f32 * (cell + 36.0), cell, cell];
            self.grid_rects.push((*look, r));
            let hov = ui.hit([r[0] - 8.0, r[1] - 8.0, r[2] + 16.0, r[3] + 40.0]);
            if *look == (self.look, self.by_icon && self.look == Appearance::TintedLight) {
                ui.fill([r[0] - 8.0, r[1] - 8.0, r[2] + 16.0, r[3] + 40.0], 14.0, accent, 0.22);
            } else if hov {
                ui.fill([r[0] - 8.0, r[1] - 8.0, r[2] + 16.0, r[3] + 40.0], 14.0, sc, 0.07);
            }
            if let Some((_, pic)) = pics.iter().find(|(l, _)| l == look) {
                ui.picture(canvas.within(canvas.around(r)), pic, canvas.within([0.0, 0.0, GRID_N as f32, GRID_N as f32]), 1.0);
            }
            ui.text(r[0] + r[2] / 2.0, r[1] + r[3] + 22.0, grid_label(*look), 13.0, true, sc, 0.9, Align::Center);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    chosen = Some(*look);
                }
            }
        }
        if let Some(l) = chosen {
            self.look = l.0;
            self.by_icon = l.1;
            self.view = 0;
            self.outline = None;
        }
    }

    /// The 3D object the spray is used on: the picked layer, while the spray is in hand and no drawing tool is.
    pub(super) fn spraying(&self) -> Option<(u32, Solid)> {
        let Some(Sel::Node(id)) = self.sel.filter(|_| self.spray.on && !self.drawing()) else { return None };
        Some((id, self.solid_of(id)?))
    }

    /// The spray's button beside the toolbox, there while a 3D object is picked.
    pub(super) fn spray_button(&mut self, ui: &mut Ui<'_>, panel: [f32; 4]) {
        let solid = matches!(self.sel, Some(Sel::Node(id)) if self.solid_of(id).is_some());
        if !solid || self.drawing() {
            return;
        }
        let ink = ui.ink;
        self.stage_bed(ui, panel, 16.0);
        ui.fill(panel, 16.0, ink, 0.09);
        let r = [panel[0] + 4.0, panel[1] + 4.0, 40.0, 36.0];
        if vector::tool_button(ui, r, "droplets", self.spray.on) {
            self.spray.on = !self.spray.on;
        }
        if ui.hit(r) || self.spray.on {
            self.vec.status = "Hold to spray water. Alt wipes it off, Esc ends.".into();
        }
    }

    /// The spray over the icon: while the button is down, drops land on the object under the pointer (with Alt they are
    /// wiped off). One press is one step of Undo.
    pub(super) fn spray_stage(&mut self, ui: &mut Ui<'_>, rect: [f32; 4]) {
        let Some((id, mut s)) = self.spraying() else { return };
        let Some(doc) = &self.doc else { return };
        let reach = self.spray.wide * rect[2] / 2.0;
        let m = ui.mouse;
        let over = inside(m, rect);
        if over {
            ui.want_cursor(Cursor::Crosshair);
            for (grow, c) in [(1.0, [0.0; 3]), (0.0, [1.0; 3])] {
                ui.ring([m[0] - reach - grow, m[1] - reach - grow, (reach + grow) * 2.0, (reach + grow) * 2.0], reach + grow, 1.0, c, 0.7);
            }
        }
        if !ui.held || !(over || self.spray.last.is_some()) || self.picker.is_some() {
            (self.spray.last, self.spray.due) = (None, 0.0);
            return;
        }
        let from = match self.spray.last {
            Some(p) => p,
            // (only a press that began on the icon)
            None if ui.click => m,
            None => return,
        };
        let Some((scale, off, true)) = Renderer::placement(doc, self.look, id) else { return };
        // (the picture's pixels here are the screen's: only the ratio matters)
        let view = solid::View { centre: [rect[2] * (0.5 + off[0]), rect[3] * (0.5 + off[1])], unit: rect[2] * scale * 0.43, samples: 1, plate: [0.0, rect[2]], card: false, shadow: false };
        let was = s.drops.len();
        let mut changed = false;
        if ui.mods.alt {
            for k in 0..=4 {
                let t = k as f32 / 4.0;
                let p = [from[0] + (m[0] - from[0]) * t - rect[0], from[1] + (m[1] - from[1]) * t - rect[1]];
                if let Some([at, _]) = solid::touch(self.drawer.engine(), &s, &view, &[p])[0] {
                    s.wipe(at, reach / view.unit);
                }
            }
            changed = s.drops.len() != was;
        } else {
            self.spray.due += (20.0 + 380.0 * self.spray.flow * self.spray.flow) * ui.dt().min(0.05) + if self.spray.last.is_none() { 4.0 } else { 0.0 };
            let many = self.spray.due as usize;
            self.spray.due -= many as f32;
            let spots: Vec<[f32; 2]> = (0..many)
                .map(|_| {
                    // (all along the way since the last frame; thicker in the middle)
                    let (t, a, r) = (self.spray.next(), self.spray.next() * std::f32::consts::TAU, self.spray.next().powf(0.75) * reach);
                    [from[0] + (m[0] - from[0]) * t - rect[0] + r * a.cos(), from[1] + (m[1] - from[1]) * t - rect[1] + r * a.sin()]
                })
                .collect();
            for [at, up] in solid::touch(self.drawer.engine(), &s, &view, &spots).into_iter().flatten() {
                // (many small ones, a large one now and then)
                let r = 0.006 + 0.012 * self.spray.size + 0.09 * self.spray.size * self.spray.next().powi(5);
                changed |= s.wet(at, up, r);
            }
        }
        self.spray.last = Some(m);
        if changed {
            self.set_solid(id, s);
        }
    }

    /// The selected layer or group is outlined on the icon, with handles at the corners of its box. A press picks the layer
    /// under the pointer, and dragging moves it; dragging a corner handle scales it. The arrow keys nudge it.
    pub(super) fn draw_outline(&mut self, ui: &mut Ui<'_>, rect: [f32; 4]) {
        let eyedrop = self.picker.as_ref().is_some_and(|p| p.eyedrop);
        let Some(doc) = self.doc.clone() else { return };
        let accent = ui.accent;
        // (what is out of the frame is not seen, and not picked)
        let seen = doc.canvas.within(rect);

        // moving or scaling what is being dragged
        let fit = iconrender::fit_of(doc.context);
        if let Some(CanvasDrag { id, from, turn: Some(t0), .. }) = self.cdrag.as_ref().map(|c| CanvasDrag { others: Vec::new(), ..*c }) {
            if ui.held {
                if let Some(mut s) = self.solid_of(id) {
                    let (dx, dy) = (ui.mouse[0] - from[0], ui.mouse[1] - from[1]);
                    let (turn, tilt) = ((t0[0] + dx * 0.6 + 180.0).rem_euclid(360.0) - 180.0, (t0[1] + dy * 0.6).clamp(-90.0, 90.0));
                    match self.inner_of(id).filter(|&i| i < s.inside.len()) {
                        Some(i) => (s.inside[i].spin[0], s.inside[i].spin[1]) = (turn, tilt),
                        None => (s.turn, s.tilt) = (turn, tilt),
                    }
                    self.set_solid(id, s);
                }
                ui.want_cursor(Cursor::Move);
                return;
            }
            self.cdrag = None;
        }
        if let Some(cd) = &self.cdrag {
            if ui.held {
                let (id, scale, from, start) = (cd.id, cd.scale, cd.from, cd.props);
                let others = cd.others.clone();
                let mut p = start;
                if scale {
                    let c = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
                    let d0 = (from[0] - c[0]).hypot(from[1] - c[1]).max(8.0);
                    let d1 = (ui.mouse[0] - c[0]).hypot(ui.mouse[1] - c[1]);
                    p.scale = (start.scale * d1 / d0).clamp(0.1, 4.0);
                } else {
                    p.offset = [start.offset[0] + (ui.mouse[0] - from[0]) / (rect[2] * fit), start.offset[1] + (ui.mouse[1] - from[1]) / (rect[3] * fit)];
                }
                self.set_props(id, p);
                for (oid, op) in others {
                    let mut q = op;
                    if scale {
                        q.scale = (op.scale * p.scale / start.scale.max(0.01)).clamp(0.1, 4.0);
                    } else {
                        q.offset = [op.offset[0] + p.offset[0] - start.offset[0], op.offset[1] + p.offset[1] - start.offset[1]];
                    }
                    self.set_props(oid, q);
                }
                ui.want_cursor(if scale { Cursor::ResizeNwse } else { Cursor::Pointer });
            } else {
                self.cdrag = None;
            }
        }

        if let Some(Sel::Node(id)) = self.sel {
            let stale = self.outline.as_ref().is_none_or(|(i, v, l, _)| *i != id || *v != self.version || *l != self.look);
            if stale {
                let n = self.n();
                let mask = self.drawer.silhouette(&doc, self.look, id, n);
                self.sel_box = mask.as_ref().and_then(|m| {
                    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
                    for (x, y, p) in m.enumerate_pixels() {
                        if p[3] > 40 {
                            x0 = x0.min(x);
                            y0 = y0.min(y);
                            x1 = x1.max(x);
                            y1 = y1.max(y);
                        }
                    }
                    (x0 <= x1).then(|| [x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32])
                });
                self.outline = mask.map(|m| (id, self.version, self.look, Arc::new(Pic::from_rgba(self.n(), self.n(), outline_of(&m, accent).as_raw()))));
            }
            if let Some((_, _, _, pic)) = &self.outline {
                ui.picture(rect, pic, [0.0, 0.0, rect[2], rect[3]], 1.0);
            }
        } else {
            self.sel_box = None;
        }
        // the box and its corner handles
        let mut handles: Vec<[f32; 2]> = Vec::new();
        if let (Some(Sel::Node(_)), Some(b)) = (self.sel, self.sel_box) {
            let r = [rect[0] + b[0], rect[1] + b[1], b[2], b[3]];
            for e in [[r[0], r[1], r[2], 1.0], [r[0], r[1] + r[3], r[2], 1.0], [r[0], r[1], 1.0, r[3]], [r[0] + r[2], r[1], 1.0, r[3] + 1.0]] {
                ui.fill(e, 0.0, accent, 0.55);
            }
            handles = vec![[r[0], r[1]], [r[0] + r[2], r[1]], [r[0], r[1] + r[3]], [r[0] + r[2], r[1] + r[3]]];
            for h in &handles {
                ui.fill([h[0] - 6.0, h[1] - 6.0, 12.0, 12.0], 4.0, accent, 1.0);
                ui.fill([h[0] - 4.5, h[1] - 4.5, 9.0, 9.0], 3.0, [1.0; 3], 1.0);
            }
        }

        if eyedrop || self.cdrag.is_some() {
            return;
        }
        let over_handle = handles.iter().any(|h| (ui.mouse[0] - h[0]).abs() < 9.0 && (ui.mouse[1] - h[1]).abs() < 9.0);
        if over_handle {
            ui.want_cursor(Cursor::ResizeNwse);
        } else if inside(ui.mouse, seen) {
            ui.want_cursor(Cursor::Pointer);
        }
        if ui.click && (inside(ui.mouse, seen) || over_handle) {
            if over_handle {
                if let Some(Sel::Node(id)) = self.sel {
                    if let Some(p) = self.props_of(id) {
                        let others = self.also.iter().filter_map(|&o| Some((o, self.props_of(o)?))).collect();
                        self.cdrag = Some(CanvasDrag { id, scale: true, from: ui.mouse, props: p, others, turn: None });
                    }
                }
                return;
            }
            let (x, y) = (ui.mouse[0] - rect[0], ui.mouse[1] - rect[1]);
            let n = self.n();
            match self.drawer.hit(&doc, self.look, n, x, y) {
                Some(id) => {
                    // a layer that is already picked keeps the company; Shift or Ctrl adds or takes out
                    let in_company = self.picked().contains(&id);
                    if ui.mods.shift || ui.mods.ctrl {
                        self.pick(id, KeyMods { shift: false, ctrl: true, alt: false }, &[]);
                    } else if !in_company {
                        self.pick(id, KeyMods::default(), &[]);
                    } else if self.sel != Some(Sel::Node(id)) {
                        // the pressed layer becomes the main one
                        self.also.retain(|&x| x != id);
                        if let Some(Sel::Node(m)) = self.sel {
                            self.also.push(m);
                        }
                        self.sel = Some(Sel::Node(id));
                    }
                    if self.picked().contains(&id) {
                        if let Some(p) = self.props_of(id) {
                            let others = self.also.iter().filter_map(|&o| Some((o, self.props_of(o)?))).collect();
                            // a 3D object turns under the pointer; Alt moves it
                            // (a picked held object turns in its glass)
                            let held = self.inner_of(id);
                            let turn = self.solid_of(id).filter(|_| !ui.mods.alt && self.also.is_empty()).map(|s| match held.and_then(|i| s.inside.get(i)) {
                                Some(h) => [h.spin[0], h.spin[1]],
                                None => [s.turn, s.tilt],
                            });
                            self.cdrag = Some(CanvasDrag { id, scale: false, from: ui.mouse, props: p, others, turn });
                        }
                    }
                }
                None => {
                    self.sel = Some(Sel::Background);
                    self.also.clear();
                }
            }
        }
    }

    /// While the eyedropper is on, the colour under the pointer is shown beside it and a click takes it.
    pub(super) fn eyedropper(&mut self, ui: &mut Ui<'_>) {
        let Some(pk) = &self.picker else { return };
        if !pk.eyedrop {
            return;
        }
        ui.want_cursor(Cursor::Crosshair);
        let m = ui.mouse;
        let rect = self.big_rect;
        let found = self.shown.as_ref().and_then(|s| {
            if !inside(m, self.canvas().within(rect)) {
                return None;
            }
            let x = (((m[0] - rect[0]) / rect[2]) * s.img.width() as f32) as u32;
            let y = (((m[1] - rect[1]) / rect[3]) * s.img.height() as f32) as u32;
            let p = s.img.get_pixel(x.min(s.img.width() - 1), y.min(s.img.height() - 1)).0;
            (p[3] > 24).then(|| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0])
        });
        if let Some(c) = found {
            let r = [m[0] + 14.0, m[1] - 40.0, 54.0, 28.0];
            ui.fill([r[0] - 2.0, r[1] - 2.0, r[2] + 4.0, r[3] + 4.0], 9.0, [1.0; 3], 0.95);
            ui.fill(r, 7.0, c, 1.0);
            ui.text_raw(r[0] + r[2] + 8.0, r[1] + 19.0, &to_hex(c), 12.0, true, [1.0; 3], 0.95, Align::Left);
            if ui.click {
                if let Some(pk) = &mut self.picker {
                    pk.hsv = rgb_to_hsv(c);
                    pk.hex = to_hex(c);
                    pk.eyedrop = false;
                    pk.fresh = true;
                }
                self.apply_picker();
            }
        } else if ui.click {
            // a click elsewhere gives the eyedropper up, and nothing else
            if let Some(pk) = &mut self.picker {
                pk.eyedrop = false;
                pk.fresh = true;
            }
        }
    }
}
