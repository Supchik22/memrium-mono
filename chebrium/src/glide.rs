//! The highlight that slides to the chosen row of a list or sidebar (and fades away when nothing is chosen).
//!
//! One look for every program: the edge the plate is heading for runs ahead and the other one lags, so the plate stretches
//! while it travels, narrows a little, and squeezes back into its shape when it arrives. Keep one `Highlight` per list.
//!
//! ```ignore
//! let moving = self.hl.follow(Some(row_rect), ui.dt(), f32::MAX);   // None: nothing chosen
//! host.redraw |= moving;
//! self.hl.paint(ui, 10.0, ui.ink, 0.09);
//! ```

use crate::ui::Ui;

/// How fast the leading edge runs, the trailing one, and the sides (per second).
const FAST: f32 = 26.0;
const SLOW: f32 = 10.0;
const SIDES: f32 = 20.0;
const FADE: f32 = 16.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Highlight {
    /// left, top, right, bottom as drawn now
    edges: [f32; 4],
    /// the height it will settle at (to tell how stretched it is)
    rest_h: f32,
    alpha: f32,
    want_alpha: f32,
    placed: bool,
}

impl Highlight {
    pub fn new() -> Self {
        Self::default()
    }

    /// Move towards `target` (x, y, w, h), or fade out for `None`. A first target is taken at once (the plate fades in where
    /// it belongs); so is one more than `far` rows away vertically. Returns whether anything is still moving.
    pub fn follow(&mut self, target: Option<[f32; 4]>, dt: f32, far: f32) -> bool {
        let Some(t) = target else {
            self.want_alpha = 0.0;
            return self.step(dt, None);
        };
        let goal = [t[0], t[1], t[0] + t[2], t[1] + t[3]];
        self.want_alpha = 1.0;
        if !self.placed || (goal[1] - self.edges[1]).abs() > far {
            if !self.placed {
                self.alpha = 0.0;
            }
            self.edges = goal;
            self.placed = true;
        }
        self.rest_h = t[3];
        self.step(dt, Some(goal))
    }

    fn step(&mut self, dt: f32, goal: Option<[f32; 4]>) -> bool {
        let mut moving = false;
        let k = |speed: f32| 1.0 - (-speed * dt).exp();
        if let Some(g) = goal {
            let heading = (g[1] + g[3]) - (self.edges[1] + self.edges[3]);
            // (down: the bottom edge leads; up: the top one does)
            let (top, bottom) = if heading > 0.0 { (SLOW, FAST) } else { (FAST, SLOW) };
            for (i, speed) in [SIDES, top, SIDES, bottom].into_iter().enumerate() {
                self.edges[i] += (g[i] - self.edges[i]) * k(speed);
                if (g[i] - self.edges[i]).abs() < 0.25 {
                    self.edges[i] = g[i];
                } else {
                    moving = true;
                }
            }
        }
        self.alpha += (self.want_alpha - self.alpha) * k(FADE);
        if (self.want_alpha - self.alpha).abs() < 0.01 {
            self.alpha = self.want_alpha;
        } else {
            moving = true;
        }
        moving
    }

    /// The plate as it is now: (x, y, w, h) and its strength 0..1, squeezed in the middle of a stretch. `None` when hidden.
    pub fn rect(&self) -> Option<([f32; 4], f32)> {
        if !self.placed || self.alpha <= 0.005 {
            return None;
        }
        let [l, t, r, b] = self.edges;
        let stretch = ((b - t) - self.rest_h).max(0.0);
        let narrow = (stretch * 0.10).min(7.0) / 2.0;
        Some(([l + narrow, t, (r - l - 2.0 * narrow).max(0.0), (b - t).max(0.0)], self.alpha))
    }

    /// Draw it as a rounded plate of `colour` at `alpha` times its own strength.
    pub fn paint(&self, ui: &mut Ui<'_>, radius: f32, colour: [f32; 3], alpha: f32) {
        if let Some((r, a)) = self.rect() {
            ui.fill(r, radius.min(r[2] / 2.0).min(r[3] / 2.0), colour, alpha * a);
        }
    }

    /// Like `paint`, with the rectangle moved into screen coordinates by `map_y` (a scrolled list keeps its plate in the
    /// list's own coordinates).
    pub fn paint_with(&self, ui: &mut Ui<'_>, radius: f32, colour: [f32; 3], alpha: f32, map_y: impl Fn(f32) -> f32) {
        if let Some((r, a)) = self.rect() {
            let r = [r[0], map_y(r[1]), r[2], r[3]];
            ui.fill(r, radius.min(r[2] / 2.0).min(r[3] / 2.0), colour, alpha * a);
        }
    }
}
