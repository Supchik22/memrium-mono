//! The colours and the few shapes of a Chromium-like window: a coloured frame with the tabs, and the toolbar that the
//! front tab runs into.

use chebrium::design::Tonal;
use chebrium::picture::Pic;
use chebrium::ui::Ui;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub struct Colors {
    /// behind the tabs
    pub frame: [f32; 3],
    pub frame_alpha: f32,
    /// the toolbar, the bookmarks, the front tab and the browser's own pages
    pub bar: [f32; 3],
    /// liquid glass: how much of what lies behind the window shows through the header (`None`: off)
    pub glass: Option<f32>,
}

impl Colors {
    /// A part of the header's own ground, painted `color` (`alpha` when there is no glass).
    pub fn ground(&self, ui: &mut Ui<'_>, r: [f32; 4], color: [f32; 3], alpha: f32) {
        ui.fill(r, 0.0, color, self.glass.map_or(alpha, |clear| (1.0 - clear).clamp(0.08, 0.9)));
    }

    /// With glass, a capsule of it under controls; nothing without.
    pub fn capsule(&self, ui: &mut Ui<'_>, r: [f32; 4], strength: f32) {
        if self.glass.is_some() {
            ui.glass(r, r[3] / 2.0, strength);
        }
    }
}

fn rgb(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| ((c >> s) & 255) as f32 / 255.0)
}

/// The header as the theme has it: its own window colour, else the accent's surface; the frame a shade deeper.
pub fn colors(ui: &Ui<'_>) -> Colors {
    let bar = match &ui.style_rules().window_bg {
        Some(c) => ui.style_colour(c).0,
        None => Tonal::new(ui.accent, ui.dark).surface,
    };
    let frame = if ui.dark { mix(bar, [0.0; 3], 0.25) } else { mix(bar, ui.ink, 0.12) };
    Colors { frame, frame_alpha: 0.92, bar, glass: None }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn light(c: [f32; 3]) -> bool {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2] > 0.6
}

fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// `base` moved toward white (on a dark ground) or black (on a light one) until it differs in lightness from every colour
/// in `from` by at least `least`: a tab in its page's colour that would melt into the bar or the tab in front stands out.
pub fn apart(base: [f32; 3], from: &[[f32; 3]], least: f32) -> [f32; 3] {
    let up = from.iter().map(|c| luma(*c)).sum::<f32>() / from.len().max(1) as f32 <= luma(base) + 0.02 || !light(from[0]);
    let target = if up { [1.0; 3] } else { [0.0; 3] };
    for step in 0..=14 {
        let c = mix(base, target, step as f32 * 0.035);
        if from.iter().all(|f| (luma(c) - luma(*f)).abs() >= least) {
            return c;
        }
    }
    mix(base, target, 0.5)
}

/// Writing follows the ground it is on, not the theme's light or dark: where the window's colour (a style file may fix it)
/// is dark in a light theme, or the other way, the ink and the kind of controls are those of the ground.
pub fn follow_ground(ui: &mut Ui<'_>, ground: [f32; 3]) {
    let dark = !light(ground);
    if dark != ui.dark {
        ui.dark = dark;
        ui.ink = if dark { [0.96, 0.96, 0.97] } else { [0.09, 0.09, 0.11] };
    }
}

/// The colours of a header painted `base`, and the colour of what is written on it.
pub fn tinted(base: [f32; 3]) -> (Colors, [f32; 3]) {
    let bright = light(base);
    let ink = if bright { [0.09, 0.09, 0.11] } else { [0.96, 0.96, 0.97] };
    let frame = mix(base, [0.0; 3], if bright { 0.1 } else { 0.28 });
    // (a page colour near black leaves no room to go darker for the strip: the front tab and the bar are lifted instead)
    let gap = luma(base) - luma(frame);
    let bar = if gap < 0.1 {
        let l = luma(base);
        mix(base, [1.0; 3], ((0.1 - gap) / (1.0 - l)).clamp(0.0, 0.3))
    } else {
        base
    };
    (Colors { frame, frame_alpha: 0.96, bar, glass: None }, ink)
}

/// The ground and ink of a menu for a header painted `base`: its hue, but quiet enough to read on. A bright or loud colour
/// gives a pale sheet with dark writing, a dark one a deeper sheet with light writing; the colour itself would be a wall.
/// Returns (ground, ink, ground is dark).
pub fn menu_ground(base: [f32; 3]) -> ([f32; 3], [f32; 3], bool) {
    let l = luma(base);
    if l >= 0.45 {
        (mix(base, [1.0; 3], 0.88), [0.1, 0.1, 0.12], false)
    } else {
        (mix(base, [0.0; 3], ((l - 0.1) * 2.2).clamp(0.0, 0.6)), [0.96, 0.96, 0.97], true)
    }
}

/// The accent a page gives: the hue of `rgb`, made full enough to be an accent (a page colour may be near white or black).
/// `None` for a colour with no hue to take (grey).
pub fn accent_of(rgb: [f32; 3]) -> Option<[f32; 3]> {
    let (hi, lo) = (rgb[0].max(rgb[1]).max(rgb[2]), rgb[0].min(rgb[1]).min(rgb[2]));
    let d = hi - lo;
    let l = (hi + lo) / 2.0;
    let s = if d < 1e-4 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4) };
    if s < 0.3 || d < 0.12 {
        return None;
    }
    let hue = if hi == rgb[0] { ((rgb[1] - rgb[2]) / d).rem_euclid(6.0) } else if hi == rgb[1] { (rgb[2] - rgb[0]) / d + 2.0 } else { (rgb[0] - rgb[1]) / d + 4.0 };
    let (s, l) = (s.max(0.6).min(0.9), 0.52);
    let c = (1.0 - (2.0 * l - 1.0f32).abs()) * s;
    let x = c * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    Some([r + m, g + m, b + m])
}

/// `#rrggbb` (the `#` may be left out).
pub fn parse_color(text: &str) -> Option<[f32; 3]> {
    let t = text.trim().trim_start_matches('#');
    (t.len() == 6 && t.is_ascii()).then(|| u32::from_str_radix(t, 16).ok()).flatten().map(rgb)
}

/// The two curves that join the front tab to the toolbar: squares with a quarter circle cut out.
#[derive(Default)]
pub struct Flares {
    made: Option<([f32; 3], u32, [Arc<Pic>; 2])>,
}

fn flare(n: u32, color: [f32; 3], right: bool) -> Arc<Pic> {
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            // the circle's centre is the top corner away from the tab
            let cx = if right { n as f32 } else { 0.0 };
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5);
            let a = ((dx * dx + dy * dy).sqrt() - n as f32 + 0.5).clamp(0.0, 1.0);
            out.extend(color.map(|c| (c * 255.0).round() as u8));
            out.push((a * 255.0).round() as u8);
        }
    }
    Arc::new(Pic::from_rgba(n, n, &out))
}

impl Flares {
    /// Beside the tab `tab` (x, width), standing on `bottom`.
    pub fn draw(&mut self, ui: &mut Ui<'_>, tab: [f32; 2], bottom: f32, radius: f32, scale: f32, color: [f32; 3]) {
        let n = (radius * scale).round().max(1.0) as u32;
        if !matches!(&self.made, Some((c, m, _)) if *c == color && *m == n) {
            self.made = Some((color, n, [flare(n, color, false), flare(n, color, true)]));
        }
        let Some((.., pics)) = &self.made else { return };
        let src = [0.0, 0.0, n as f32, n as f32];
        ui.picture([tab[0] - radius, bottom - radius, radius, radius], &pics[0], src, 1.0);
        ui.picture([tab[0] + tab[1], bottom - radius, radius, radius], &pics[1], src, 1.0);
    }
}

/// A turning ring of dots, `turn` in revolutions.
pub fn spinner(ui: &mut Ui<'_>, at: [f32; 2], turn: f32, color: [f32; 3]) {
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        let age = (turn - i as f32 / 8.0).rem_euclid(1.0);
        ui.fill([at[0] + a.cos() * 5.5 - 1.4, at[1] + a.sin() * 5.5 - 1.4, 2.8, 2.8], 1.4, color, 1.0 - age * 0.85);
    }
}
