//! The one painter of surfaces: a button, a field, a card or a knob is whatever the theme says of it (see
//! [`crate::stylesheet::Boxed`]): a shadow, a line round it and a fill, each a colour or a fade. No theme is drawn by code
//! of its own.

use crate::stylesheet::{Boxed, Paint};
use crate::ui::Ui;

impl Ui<'_> {
    /// The box of `selector` with the parts its state (`hover`, `focus`) says instead.
    fn box_of(&self, selector: &str, state: &str) -> Option<Boxed> {
        let boxes = &self.style_rules().boxes;
        let mut out = boxes.get(selector).cloned();
        if !state.is_empty() {
            if let Some(over) = boxes.get(&format!("{selector}:{state}")) {
                let b = out.get_or_insert_with(Boxed::default);
                b.background = over.background.clone().or(b.background.take());
                b.border = over.border.clone().or(b.border.take());
                b.shadow = over.shadow.clone().or(b.shadow.take());
            }
        }
        out
    }

    /// A fade over `r`; Depth says how far its ends stand apart.
    fn paint_box(&mut self, r: [f32; 4], radius: f32, p: &Paint, fade: f32, lift: f32) {
        let (top, a) = self.style_colour(&p.top);
        let (bottom, b) = self.style_colour(&p.bottom);
        let depth = self.controls.depth.clamp(0.0, 1.5);
        let at = |c: [f32; 3], other: [f32; 3]| [0, 1, 2].map(|i| ((c[i] + other[i]) / 2.0 + (c[i] - other[i]) / 2.0 * depth + lift).clamp(0.0, 1.0));
        let alpha = (a + b) / 2.0 * fade;
        if p.top == p.bottom {
            self.fill(r, radius, at(top, bottom), alpha);
        } else {
            self.grad(r, radius, at(top, bottom), at(bottom, top), alpha);
        }
    }

    /// A solid sheet that floats over the content (a format bar, a recording pill), in the theme's menu colours; `radius`
    /// is its corner at full roundness.
    pub fn sheet(&mut self, r: [f32; 4], radius: f32) {
        let radius = self.corner(radius).min(r[3] / 2.0);
        let s = self.style_rules();
        let (bg, _) = self.style_colour(&s.menu_bg);
        let (edge, a) = self.style_colour(&s.menu_border);
        self.fill([r[0] - 1.0, r[1] + 1.0, r[2] + 2.0, r[3] + 2.0], radius + 1.0, [0.0; 3], if self.dark { 0.3 } else { 0.1 });
        self.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], radius + 1.0, edge, a);
        self.fill(r, radius, bg, 1.0);
    }

    /// Draw the surface the theme calls `selector` (in `state`: "", "hover" or "focus") in `r`, its corners already as
    /// round as they are to be. False where the theme says nothing of it.
    pub fn boxed(&mut self, selector: &str, state: &str, r: [f32; 4], radius: f32, fade: f32) -> bool {
        let Some(b) = self.box_of(selector, state) else { return false };
        // (a theme with no hover of its own still answers the pointer)
        let own_hover = self.style_rules().boxes.contains_key(&format!("{selector}:{state}"));
        let lift = if state == "hover" && !own_hover { 0.025 } else { 0.0 };
        let radius = radius.min(r[2] / 2.0).min(r[3] / 2.0).max(0.0);
        let depth = self.controls.depth.clamp(0.0, 1.5);
        if let Some(s) = &b.shadow {
            let (c, a) = self.style_colour(&s.colour);
            let (dy, alpha) = (s.y * depth.min(1.0), a * depth.min(1.2) * fade);
            if s.blur > 0.0 {
                crate::ui::texture::shadow(self, r, radius, 0.0, dy, s.blur, c, alpha);
            } else if alpha > 0.0 {
                self.fill([r[0], r[1] + dy, r[2], r[3]], radius, c, alpha);
            }
        }
        let mut face = r;
        let mut inner = radius;
        if let Some((width, line)) = &b.border {
            let w = self.dev_px(*width);
            // (a fill that lets the ground through would show the line's colour in the middle: the line is then only a ring)
            let open = b.background.as_ref().is_none_or(|p| self.style_colour(&p.top).1 < 0.999 || self.style_colour(&p.bottom).1 < 0.999);
            if open {
                let (c, a) = self.style_colour(&line.top);
                self.ring(r, radius, w, c, a * fade);
            } else {
                self.paint_box(r, radius, line, fade, 0.0);
            }
            face = [r[0] + w, r[1] + w, (r[2] - 2.0 * w).max(0.0), (r[3] - 2.0 * w).max(0.0)];
            inner = (radius - w).max(0.0);
        }
        if let Some(p) = &b.background {
            self.paint_box(face, inner, p, fade, lift);
        }
        true
    }
}
