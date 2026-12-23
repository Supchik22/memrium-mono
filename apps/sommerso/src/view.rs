//! How big the picture is on the stage and which part of it is seen: zoom, the hand that moves it, and the part that is
//! drawn of a picture bigger than the stage.

use super::*;

/// The biggest a pixel of the picture gets, in pixels of the screen.
const PIXEL_MOST: f32 = 8.0;
/// Pixels a side of a picture that has to be drawn whole (glass, 3D): bigger on the stage, it is stretched.
const WHOLE_MOST: u32 = 2048;
/// A wheel's notch is 40 of these.
const WHEEL: f32 = 0.0045;

/// Where the picture on the stage is, beside its zoom.
#[derive(Default)]
pub(super) struct View {
    /// how far it is moved from the middle of its room, in the window's pixels
    pub pan: [f32; 2],
    /// the hand holds it: where the pointer was last
    pub hand: Option<[f32; 2]>,
    /// the hand is that of the space bar and the left button (else the middle one's)
    pub by_space: bool,
    pub space: bool,
    /// a field of the window has the keyboard: the space bar is its
    pub typing: bool,
    /// the wheel turned sideways since the last frame
    pub aside: f32,
    /// the part of the picture wanted from the engine; None: all of it
    pub part: Option<Part>,
}

/// Along one side: how far a picture `long` that would lie `off` from the middle of `room` may be moved by `pan`. A smaller
/// one stays in the middle, a bigger one leaves no gap.
fn held(pan: f32, long: f32, room: f32) -> f32 {
    let most = ((long - room) / 2.0).max(0.0);
    pan.clamp(-most, most)
}

/// The part of the square, `side` pixels wide, to draw for the pixels `seen` of it (left, top, right, bottom): some more all
/// round, so that moving it a little needs nothing new. The one there is stays while it holds what is seen.
fn part_for(now: Option<Part>, side: u32, frame: [i32; 4], seen: [i32; 4]) -> Part {
    let inside = |p: &Part| p.side == side && (0..2).all(|k| p.at[k] <= seen[k] && p.at[k] + p.size[k] as i32 >= seen[k + 2]);
    if let Some(p) = now.filter(inside) {
        return p;
    }
    let more = |k: usize| (seen[k + 2] - seen[k]) / 4;
    let from = [0, 1].map(|k| (seen[k] - more(k)).max(frame[k]));
    let to = [0, 1].map(|k| (seen[k + 2] + more(k)).min(frame[k + 2]));
    Part { side, at: from, size: [0, 1].map(|k| (to[k] - from[k]).max(1) as u32) }
}

impl Composer {
    /// The side of the whole square when the picture just fits its room.
    fn fitted(&self) -> f32 {
        let f = self.canvas().frame;
        (self.room[0] / f[2]).min(self.room[1] / f[3])
    }

    /// The zoom at which a pixel of the picture is one of the screen's.
    pub(super) fn actual(&self) -> f32 {
        let side = match self.crop {
            Some(c) => c.side,
            None => self.canvas().side(),
        };
        side / self.px_scale / self.fitted()
    }

    /// The smallest and the biggest zoom there is now.
    pub(super) fn zoom_range(&self) -> [f32; 2] {
        if !self.is_picture() {
            return [0.5, 2.0];
        }
        let actual = self.actual();
        [actual.min(0.5), (actual * PIXEL_MOST).max(2.0)]
    }

    /// The side of the square on the stage, in the window's pixels (whole pixels of the screen).
    pub(super) fn square(&self) -> f32 {
        if !self.is_picture() {
            return self.n() as f32;
        }
        (self.fitted() * self.zoom * self.px_scale).round().max(80.0) / self.px_scale
    }

    /// The zoom as it is told: of a picture, how many pixels of the screen one of its own takes.
    pub(super) fn percent(&self) -> f32 {
        if self.is_picture() { 100.0 * self.zoom / self.actual() } else { 100.0 * self.zoom }
    }

    /// The pixels of a picture that is drawn whole, as big as it is shown up to a limit.
    pub(super) fn whole_px(&self) -> u32 {
        ((self.square() * self.px_scale).round() as u32).min(WHOLE_MOST)
    }

    /// Zoom to `z`, and what is under `at` (a point of the window) stays there.
    pub(super) fn zoom_at(&mut self, z: f32, at: [f32; 2]) {
        let [least, most] = self.zoom_range();
        let z = z.clamp(least, most);
        if (z / self.zoom - 1.0).abs() < 1e-4 {
            return;
        }
        let old = self.square();
        self.zoom = z;
        let k = self.square() / old;
        let middle = self.middle();
        for i in 0..2 {
            // (the middle of the frame is `pan` from the middle of the room)
            self.at.pan[i] = at[i] - middle[i] - (at[i] - middle[i] - self.at.pan[i]) * k;
        }
        self.outline = None;
        // (one drawn in parts is asked for by the part)
        if self.at.part.is_none() {
            self.version += 1;
            self.thumbs.clear();
        }
    }

    /// A step nearer (or further), about the middle.
    pub(super) fn zoom_step(&mut self, nearer: bool) {
        if self.is_picture() {
            let k = if nearer { 1.25 } else { 0.8 };
            self.zoom_at(self.zoom * k, self.middle());
        } else {
            self.set_zoom(self.zoom + if nearer { 0.1 } else { -0.1 });
        }
    }

    /// The picture fitted into its room, in the middle; an icon at its usual size.
    pub(super) fn fit_view(&mut self) {
        if self.is_picture() {
            self.zoom_at(1.0, self.middle());
            self.at.pan = [0.0; 2];
        } else {
            self.set_zoom(1.0);
        }
    }

    /// Between fitted and pixel for pixel.
    pub(super) fn toggle_actual(&mut self) {
        if self.is_picture() && (self.zoom - 1.0).abs() < 1e-3 {
            self.zoom_at(self.actual(), self.middle());
        } else {
            self.fit_view();
        }
    }

    /// The middle of the room the picture has on the stage: between the toolbox, the row above and the looks.
    pub(super) fn middle(&self) -> [f32; 2] {
        [self.stage[0] + STAGE_SIDE + self.room[0] / 2.0, self.stage[1] + STAGE_TOP + self.room[1] / 2.0]
    }

    /// Whether more of the picture is there than its room shows, so that it can be moved and lies under the controls.
    pub(super) fn overflows(&self) -> bool {
        let f = self.canvas().frame;
        let side = self.square();
        self.is_picture() && self.view == 0 && (f[2] * side > self.room[0] + 1.0 || f[3] * side > self.room[1] + 1.0)
    }

    /// The wheel and the hand over the stage. True while the hand has the pointer: nothing else on the stage does.
    pub(super) fn move_view(&mut self, ui: &mut Ui<'_>) -> bool {
        self.at.typing = ui.editing();
        let aside = std::mem::take(&mut self.at.aside);
        let over = inside(ui.mouse, self.stage);
        if self.view != 0 || self.doc.is_none() {
            self.at.hand = None;
            return false;
        }
        if ui.scroll != 0.0 && over && ui.mods.ctrl {
            if self.is_picture() {
                self.zoom_at(self.zoom * (-ui.scroll * WHEEL).exp(), ui.mouse);
            } else {
                self.set_zoom(self.zoom + if ui.scroll > 0.0 { -0.1 } else { 0.1 });
            }
        } else if over && (ui.scroll != 0.0 || aside != 0.0) && self.overflows() {
            let by = if ui.mods.shift { [ui.scroll + aside, 0.0] } else { [aside, ui.scroll] };
            (0..2).for_each(|k| self.at.pan[k] -= by[k]);
        }
        let ready = self.at.space && over && self.overflows();
        if ready && ui.click {
            (self.at.hand, self.at.by_space) = (Some(ui.mouse), true);
        }
        if self.at.by_space && !ui.held {
            (self.at.hand, self.at.by_space) = (None, false);
        }
        if let Some(from) = self.at.hand {
            (0..2).for_each(|k| self.at.pan[k] += ui.mouse[k] - from[k]);
            self.at.hand = Some(ui.mouse);
        }
        if self.at.hand.is_some() || ready {
            ui.want_cursor(Cursor::Move);
        }
        self.at.hand.is_some() || ready
    }

    /// The middle button takes the picture and lets it go; the wheel sideways is kept for the next frame.
    pub(super) fn hand_pointer(&mut self, event: &PointerEvt) -> bool {
        const MIDDLE: u32 = 274;
        match event.kind {
            PointerKind::Press { button: MIDDLE, .. } if inside(event.pos, self.stage) && self.overflows() => {
                (self.at.hand, self.at.by_space) = (Some(event.pos), false);
                true
            }
            PointerKind::Release { button: MIDDLE } if self.at.hand.is_some() && !self.at.by_space => {
                self.at.hand = None;
                true
            }
            PointerKind::Axis { dx, discrete_x, .. } => {
                self.at.aside += if discrete_x != 0 { discrete_x as f32 * 40.0 } else { dx };
                false
            }
            _ => false,
        }
    }

    /// Where the square of the picture is on the stage now, and which part of it is to be drawn.
    pub(super) fn place_picture(&mut self) {
        let (stage, canvas) = (self.stage, self.canvas());
        let low = if self.crop.is_some() { 64.0 } else { 72.0 + STRIP_H + 10.0 };
        let room = [(stage[2] - 2.0 * STAGE_SIDE).max(80.0), (stage[3] - STAGE_TOP - low).max(80.0)];
        let flat = self.doc.as_ref().is_some_and(|d| self.drawer.has_parts(d, self.look));
        if room != self.room {
            self.room = room;
            self.outline = None;
            if !flat {
                self.version += 1;
            }
        }
        let [least, most] = self.zoom_range();
        self.zoom = self.zoom.clamp(least, most);
        let (side, px, middle) = (self.square(), self.px_scale, self.middle());
        let f = canvas.frame;
        (0..2).for_each(|k| self.at.pan[k] = held(self.at.pan[k], f[k + 2] * side, room[k]));
        // (the frame begins on a pixel of the screen, or it would be blurred by a part of one)
        let place = |k: usize| {
            let from = middle[k] + self.at.pan[k] - f[k + 2] * side / 2.0;
            ((from * px).round() - (f[k] * side * px).round()) / px
        };
        self.big_rect = [place(0), place(1), side, side];
        self.at.part = flat.then(|| {
            let whole = (side * px).round();
            let frame = [f[0], f[1], f[0] + f[2], f[1] + f[3]].map(|v| (v * whole).round() as i32);
            let on = |k: usize, v: f32| ((v - self.big_rect[k]) * px).round() as i32;
            let mut seen = [on(0, stage[0]), on(1, stage[1]), on(0, stage[0] + stage[2]), on(1, stage[1] + stage[3])];
            for k in 0..4 {
                seen[k] = seen[k].clamp(frame[k % 2], frame[k % 2 + 2]);
            }
            part_for(self.at.part, whole as u32, frame, seen)
        });
    }

    /// The picture drawn, on the stage under everything else. Where the part that was drawn does not reach yet, a small
    /// picture of all of it stands in.
    pub(super) fn paint_picture(&mut self, ui: &mut Ui<'_>) {
        let Some(s) = &self.shown else { return };
        let (rect, stage) = (self.big_rect, self.stage);
        let seen = overlap(self.canvas().within(rect), stage);
        let on = |c: [f32; 4]| [rect[0] + c[0] * rect[2], rect[1] + c[1] * rect[3], c[2] * rect[2], c[3] * rect[3]];
        let mut paint = |pic: &Arc<Pic>, covers: [f32; 4], to: [f32; 4]| {
            let whole = on(covers);
            let to = overlap(whole, to);
            if to[2] > 0.0 && to[3] > 0.0 {
                let k = [pic.w as f32 / whole[2], pic.h as f32 / whole[3]];
                ui.picture(to, pic, [(to[0] - whole[0]) * k[0], (to[1] - whole[1]) * k[1], to[2] * k[0], to[3] * k[1]], 1.0);
            }
        };
        let have = overlap(on(s.covers), seen);
        let by_icon = self.by_icon && self.look == Appearance::TintedLight;
        let small = self.grid.as_ref().and_then(|g| g.1.iter().find(|p| p.0 == (self.look, by_icon)));
        if let Some((_, small)) = small.filter(|_| s.part.is_some()) {
            let (right, bottom) = (have[0] + have[2], have[1] + have[3]);
            for gap in [[seen[0], seen[1], seen[2], have[1] - seen[1]], [seen[0], bottom, seen[2], seen[1] + seen[3] - bottom], [seen[0], have[1], have[0] - seen[0], have[3]], [right, have[1], seen[0] + seen[2] - right, have[3]]] {
                if gap[2] > 0.5 && gap[3] > 0.5 {
                    paint(small, [0.0, 0.0, 1.0, 1.0], gap);
                }
            }
        }
        paint(&s.big, s.covers, seen);
    }
}

/// What two rectangles share (nothing: no width or no height).
fn overlap(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let from = [0, 1].map(|k| a[k].max(b[k]));
    let to = [0, 1].map(|k| (a[k] + a[k + 2]).min(b[k] + b[k + 2]));
    [from[0], from[1], (to[0] - from[0]).max(0.0), (to[1] - from[1]).max(0.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_drawn_stays_until_something_outside_it_is_seen() {
        let frame = [0, 100, 4000, 3100];
        let p = part_for(None, 4000, frame, [1000, 1000, 2000, 1800]);
        assert_eq!((p.at, p.size), ([750, 800], [1500, 1200]));
        assert_eq!(part_for(Some(p), 4000, frame, [800, 900, 1800, 1700]), p);
        let q = part_for(Some(p), 4000, frame, [3000, 100, 4000, 900]);
        assert_eq!((q.at, q.size), ([2750, 100], [1250, 1000]), "no more than the picture has");
        assert_ne!(part_for(Some(p), 5000, frame, [1000, 1000, 2000, 1800]), p, "another zoom is another part");
        assert_eq!((held(90.0, 300.0, 400.0), held(90.0, 500.0, 400.0), held(-20.0, 500.0, 400.0)), (0.0, 50.0, -20.0));
    }
}
