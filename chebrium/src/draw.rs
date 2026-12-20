//! What a widget needs from a painter. Rectangles are `[x, y, w, h]` in logical pixels, colours straight RGB
//! (0..1) and `alpha` 0..1.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub trait Draw {
    /// Device pixels per logical pixel of what this paints into (shapes that must sit on the pixel grid snap to it).
    fn device_scale(&self) -> f32 {
        1.0
    }
    /// A rounded rectangle in one colour.
    fn fill(&mut self, r: [f32; 4], radius: f32, c: [f32; 3], alpha: f32);
    /// A rounded rectangle with a vertical gradient.
    fn grad(&mut self, r: [f32; 4], radius: f32, top: [f32; 3], bottom: [f32; 3], alpha: f32);
    /// An outline of `width` drawn inside the rounded rectangle `r`, with nothing in the middle (what is under shows
    /// through). Made of fills: strips along the straight edges, one row at a time round the corners.
    fn ring(&mut self, r: [f32; 4], radius: f32, width: f32, c: [f32; 3], alpha: f32) {
        let [x, y, w, h] = r;
        // (with smoothed corners the curve reaches further along the sides than `radius`, and is a superellipse)
        let (rad, n) = crate::canvas::corner_shape(radius.min(w / 2.0).min(h / 2.0).max(0.0), w / 2.0, h / 2.0);
        let t = width.min(w / 2.0).min(h / 2.0).max(0.0);
        if t <= 0.0 || alpha <= 0.0 {
            return;
        }
        // the straight parts
        if w - 2.0 * rad > 0.0 {
            self.fill([x + rad, y, w - 2.0 * rad, t], 0.0, c, alpha);
            self.fill([x + rad, y + h - t, w - 2.0 * rad, t], 0.0, c, alpha);
        }
        if h - 2.0 * rad > 0.0 {
            self.fill([x, y + rad, t, h - 2.0 * rad], 0.0, c, alpha);
            self.fill([x + w - t, y + rad, t, h - 2.0 * rad], 0.0, c, alpha);
        }
        if rad <= 0.0 {
            // (square corners: the strips above leave the corner squares)
            for (cx, cy) in [(x, y), (x + w - t, y), (x, y + h - t), (x + w - t, y + h - t)] {
                self.fill([cx, cy, t, t], 0.0, c, alpha);
            }
            return;
        }
        // the corners: for each row of the quarter circle, the part between the inner and the outer arc
        let inner = (rad - t).max(0.0);
        let rows = (rad * 2.0).ceil().max(1.0) as usize;
        let step = rad / rows as f32;
        for i in 0..rows {
            // distance of this row's middle from the corner's centre line
            let dy = rad - (i as f32 + 0.5) * step;
            let reach = |q: f32, dy: f32| (q.powf(n) - dy.abs().powf(n)).max(0.0).powf(1.0 / n);
            let outer_dx = reach(rad, dy);
            let inner_dx = if dy < inner { reach(inner, dy) } else { 0.0 };
            let (from, to) = (rad - outer_dx, rad - inner_dx);
            let top = y + i as f32 * step;
            let bottom = y + h - (i as f32 + 1.0) * step;
            if to > from {
                for ry in [top, bottom] {
                    self.fill([x + from, ry, to - from, step], 0.0, c, alpha);
                    self.fill([x + w - to, ry, to - from, step], 0.0, c, alpha);
                }
            }
        }
    }
    /// A Lucide icon centred on (`cx`, `cy`), `size` px square.
    fn glyph(&mut self, cx: f32, cy: f32, size: f32, icon: &str, c: [f32; 3], alpha: f32);
    /// A line of text; `y` is the baseline and `x` the left, centre or right edge per `align`.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: f32, y: f32, text: &str, size: f32, bold: bool, c: [f32; 3], alpha: f32, align: Align);
    /// Width of a line of text. Painters that cannot measure give a rough guess.
    fn measure(&mut self, text: &str, size: f32, _bold: bool) -> f32 {
        text.chars().count() as f32 * size * 0.55
    }
    /// A line of code, in the monospace face where the painter has one (the desktop's `monospace`); else as `text`.
    #[allow(clippy::too_many_arguments)]
    fn text_mono(&mut self, x: f32, y: f32, text: &str, size: f32, c: [f32; 3], alpha: f32, align: Align) {
        self.text(x, y, text, size, false, c, alpha, align);
    }
    /// Width of a line of code.
    fn measure_mono(&mut self, text: &str, size: f32) -> f32 {
        self.measure(text, size, false)
    }
    /// Limit everything drawn from now on to `r` (inside the clip already in force) until the matching `pop_clip`: a list
    /// that scrolls under a translucent bar, a panel whose contents must not spill out.
    fn push_clip(&mut self, _r: [f32; 4]) {}
    fn pop_clip(&mut self) {}
    /// A sheet is about to be laid over `r`. Painters that draw in the order they are asked need nothing; one that keeps
    /// its text above all its shapes drops the text already under `r`.
    fn cover(&mut self, _r: [f32; 4]) {}
    /// Where the next thing drawn will go (for `cull`): painters that keep a list of what was drawn say how long it is.
    fn mark(&self) -> (usize, usize) {
        (0, 0)
    }
    /// A painter without real clipping drops what was drawn since `from` and is not wholly between `y0` and `y1`
    /// (a scrolled page), and says where the lowest edge of everything drawn since `from` was.
    fn cull(&mut self, _from: (usize, usize), _y0: f32, _y1: f32) -> f32 {
        0.0
    }
    /// A decoded picture or a video frame: the part `src` (x, y, w, h in picture pixels) of it, scaled into `r`.
    fn picture(&mut self, _r: [f32; 4], _pic: &std::sync::Arc<crate::picture::Pic>, _src: [f32; 4], _alpha: f32) {}
    /// A picture the backend holds under `handle` (a thumbnail in the shell's atlas). Painters without pictures
    /// leave it out.
    fn image(&mut self, _r: [f32; 4], _radius: f32, _handle: u32) {}
    /// A panel of glass for what floats over content (a control pill, a tooltip). A painter that can read what is
    /// behind it blurs and bends that; the default is a flat translucent plate: the tint, a faint rim and a bright edge
    /// along the top.
    /// A menu's sheet of frosted glass. False when this painter or the theme has none: the menu then paints its own.
    fn menu_glass(&mut self, _r: [f32; 4], _radius: f32, _strength: f32, _dark: bool) -> bool {
        false
    }

    /// `menu_glass` with no shadow round it: a sheet that lies on the content instead of floating over it.
    fn bare_glass(&mut self, r: [f32; 4], radius: f32, strength: f32, dark: bool) -> bool {
        self.menu_glass(r, radius, strength, dark)
    }

    fn glass(&mut self, r: [f32; 4], radius: f32, strength: f32, dark: bool) {
        let base = if dark { [0.11, 0.11, 0.11] } else { [0.97, 0.98, 1.0] };
        self.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], radius + 1.0, [1.0; 3], 0.10 * strength);
        self.fill(r, radius, base, 0.74 * strength);
        self.fill([r[0] + radius * 0.7, r[1] + 0.5, (r[2] - radius * 1.4).max(0.0), 1.0], 0.5, [1.0; 3], if dark { 0.20 } else { 0.9 } * strength);
    }
}
