//! Memrium Design: a design language between Apple's and Google's Material.
//!
//! From Apple: soft continuous corners, calm translucent surfaces, large quiet type, generous space, restrained motion that
//! settles without bounce. From Material: a *tonal* palette made from one accent (surfaces, containers and on-colours that
//! all lean towards its hue), depth told by tone rather than by shadows, a 4 px spacing grid, targets of 40+ px, and clear
//! states: a filled, a tonal and an outlined kind of everything.
//!
//! Everything here is a token or a function that makes tokens; no widget needs to know about it. A program that wants
//! the language takes [`Tonal::new`] for its colours and [`controls`] for how controls are built (the Settings preset and
//! the widgets demo apply the same values), and uses the scales below instead of numbers of its own.

use crate::style::{Controls, SwitchLook};
use crate::ui::texture::{from_oklch, oklch};
use crate::draw::Align;
use crate::ui::Ui;

/// The spacing scale, on a 4 px grid.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// The corner radii: small (chips, fields), medium (cards, menus), large (sheets, windows). Buttons and switches are
/// rounded rectangles (about 14 px on a button of 34, see [`controls`]); only switches are full pills.
pub mod radius {
    pub const S: f32 = 8.0;
    pub const M: f32 = 14.0;
    pub const L: f32 = 22.0;
}

/// The type scale: (size in px, bold). Body is the size of running text; Label is what sits on buttons and chips.
pub mod text {
    pub const CAPTION: (f32, bool) = (11.0, false);
    pub const LABEL: (f32, bool) = (12.5, true);
    pub const BODY: (f32, bool) = (13.5, false);
    pub const TITLE: (f32, bool) = (17.0, true);
    pub const HEADLINE: (f32, bool) = (24.0, true);
    pub const DISPLAY: (f32, bool) = (34.0, true);
}

/// How long things take, in milliseconds: they settle, they do not bounce.
pub mod motion {
    /// a press, a hover, a tick
    pub const FAST: u32 = 120;
    /// a switch, a slide, a menu
    pub const BASE: u32 = 220;
    /// a page, a sheet, a window
    pub const SLOW: u32 = 360;
}

/// The proportions of controls, taken from libadwaita (its stylesheet: a button or a field is 34 px tall, a slider's handle
/// and a switch's knob 20 px, a slider's trough 10 px): one knob and one rail for every slider and switch.
pub const CONTROL: f32 = 34.0;
pub const KNOB: f32 = 20.0;
pub const RAIL: f32 = 10.0;
/// The handle of this language's own slider (the `disc` look): smaller than libadwaita's knob.
pub const DOT: f32 = 16.0;

/// The smallest a thing that is pressed may be (px).
pub const TARGET: f32 = 40.0;

/// The colours of one look (light or dark). The grounds, text and lines lean towards the hue of the accent as much as
/// the theme's `ink-tint` says (none in Memrium Design: they are grey); the primary colours always do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tonal {
    /// the page
    pub surface: [f32; 3],
    /// cards and sidebars on the page
    pub container: [f32; 3],
    /// what lies on a card (a field, a chip, a raised row)
    pub container_high: [f32; 3],
    pub on_surface: [f32; 3],
    /// quieter text and icons
    pub on_surface_variant: [f32; 3],
    /// outlines of fields and outlined buttons
    pub outline: [f32; 3],
    /// the faint line between things
    pub outline_variant: [f32; 3],
    pub primary: [f32; 3],
    pub on_primary: [f32; 3],
    /// the tonal button, the chosen row: the accent turned down to a tint
    pub primary_container: [f32; 3],
    pub on_primary_container: [f32; 3],
}

impl Tonal {
    /// The palette of `accent`, for the light or the dark look.
    pub fn new(accent: [f32; 3], dark: bool) -> Tonal {
        Tonal::tinted(accent, dark, f32::from_bits(INK_TINT.load(std::sync::atomic::Ordering::Relaxed)))
    }

    /// [`Tonal::new`] with the share of the accent in the grounds given: 1 as designed, 0 grey.
    pub fn tinted(accent: [f32; 3], dark: bool, tint: f32) -> Tonal {
        let [_, c, hue] = oklch(accent);
        let leaning = |l: f32, chroma: f32| from_oklch([l, (c * 0.35).min(chroma), hue]);
        // a vivid accent tints the surfaces a little where the theme lets it; a grey one leaves them neutral
        let tone = |l: f32, chroma: f32| leaning(l, chroma * tint);
        let on_primary = if 0.3 * accent[0] + 0.59 * accent[1] + 0.11 * accent[2] > 0.62 { [0.08, 0.09, 0.12] } else { [1.0; 3] };
        if dark {
            Tonal {
                surface: tone(0.24, 0.012),
                container: tone(0.285, 0.016),
                container_high: tone(0.335, 0.020),
                on_surface: tone(0.93, 0.012),
                on_surface_variant: tone(0.76, 0.020),
                outline: tone(0.56, 0.024),
                outline_variant: tone(0.38, 0.016),
                primary: accent,
                on_primary,
                primary_container: leaning(0.33, 0.07),
                on_primary_container: leaning(0.90, 0.04),
            }
        } else {
            Tonal {
                surface: tone(0.985, 0.006),
                container: tone(0.957, 0.012),
                container_high: tone(0.93, 0.018),
                on_surface: tone(0.21, 0.020),
                on_surface_variant: tone(0.45, 0.020),
                outline: tone(0.72, 0.022),
                outline_variant: tone(0.88, 0.014),
                primary: accent,
                on_primary,
                primary_container: leaning(0.90, 0.06),
                on_primary_container: leaning(0.28, 0.06),
            }
        }
    }

    /// The colours of libadwaita (its stylesheet: window, sidebar, card, popover; the blue `#3584e4` accent), in the light or
    /// the dark look.
    pub fn adwaita(dark: bool) -> Tonal {
        let c = |r: u8, g: u8, b: u8| [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
        let primary = c(0x35, 0x84, 0xe4);
        if dark {
            Tonal {
                surface: c(0x22, 0x22, 0x26),
                container: c(0x2e, 0x2e, 0x32),
                container_high: c(0x36, 0x36, 0x3a),
                on_surface: [1.0; 3],
                on_surface_variant: c(0xc0, 0xbf, 0xc4),
                outline: c(0x5e, 0x5c, 0x64),
                outline_variant: c(0x3d, 0x3d, 0x42),
                primary,
                on_primary: [1.0; 3],
                primary_container: c(0x2a, 0x45, 0x70),
                on_primary_container: c(0xd8, 0xe6, 0xfb),
            }
        } else {
            Tonal {
                surface: c(0xfa, 0xfa, 0xfb),
                container: c(0xeb, 0xeb, 0xed),
                container_high: [1.0; 3],
                on_surface: c(0x33, 0x33, 0x36),
                on_surface_variant: c(0x77, 0x76, 0x7b),
                outline: c(0xc0, 0xbf, 0xbc),
                outline_variant: c(0xde, 0xdd, 0xda),
                primary,
                on_primary: [1.0; 3],
                primary_container: c(0xd8, 0xe6, 0xfb),
                on_primary_container: c(0x1c, 0x3f, 0x73),
            }
        }
    }

    /// The colour of a surface raised by `level` (0 the page .. 5 the highest): depth told by tone, as in Material, with no
    /// shadow needed.
    pub fn elevated(&self, level: u8) -> [f32; 3] {
        let t = (level.min(5) as f32) / 5.0;
        let (a, b) = (self.surface, self.container_high);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
    }
}

/// How controls are built in this language: flat tonal fills (no gradients, no gloss), rounded buttons that are filled, a
/// slider with an accent rail, a pale bed and a round handle in a small gap, the liquid Drop switch, round-cornered check
/// boxes and filled fields, the chosen segment in the accent.
pub fn controls() -> Controls {
    // the parts the style file does not speak of yet are set here
    styled(crate::stylesheet::Sheet::memrium())
}

/// The controls of this language with the looks of a style file.
pub fn styled(sheet: &'static crate::stylesheet::Sheet) -> Controls {
    sheet.apply(Controls::default())
}

/// A container of the page: its tone with a hairline of `outline_variant` round it, inside `r`.
pub fn container(ui: &mut Ui<'_>, t: &Tonal, r: [f32; 4], corner: f32) {
    let _ = (t, corner);
    let rules = ui.style_rules();
    let (edge, fill, corner) = (rules.border.resolve(ui.accent, ui.ink).0, rules.container.resolve(ui.accent, ui.ink).0, rules.radius);
    ui.fill(r, corner, edge, 1.0);
    let line = ui.dev_px(1.0);
    ui.fill([r[0] + line, r[1] + line, r[2] - 2.0 * line, r[3] - 2.0 * line], (corner - line).max(0.0), fill, 1.0);
}

/// The variants of the slider and the switch. They live side by side: a program gives each control the one that suits
/// it (a wave for volume, a comb for brightness) with [`Ui::variant`](crate::ui::Ui::variant), in one window, whatever
/// look the desktop has chosen for the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// the plain one of this language ([`controls`])
    Plain,
    /// a liquid knob that lifts a bubble with the value
    Drop,
    /// a wave as high as the value: sound
    Wave,
    /// bars that rise where the value is: fine settings
    Comb,
    /// an abacus: small counts
    Beads,
    /// a bow of dots, a ring for a switch
    Arc,
    /// dots that soak: quiet, for long lists
    Ink,
}

impl Variant {
    pub const ALL: [Variant; 7] = [Variant::Plain, Variant::Drop, Variant::Wave, Variant::Comb, Variant::Beads, Variant::Arc, Variant::Ink];

    pub fn name(self) -> &'static str {
        match self {
            Variant::Plain => "Plain",
            Variant::Drop => "Drop",
            Variant::Wave => "Wave",
            Variant::Comb => "Comb",
            Variant::Beads => "Beads",
            Variant::Arc => "Arc",
            Variant::Ink => "Ink",
        }
    }

    /// `base` with the slider and the switch of this variant; everything else stays.
    pub fn apply(self, mut base: Controls) -> Controls {
        let (slider, switch) = match self {
            Variant::Plain => ("disc", SwitchLook::Drop),
            Variant::Drop => ("drop", SwitchLook::Drop),
            Variant::Wave => ("wave", SwitchLook::Wave),
            Variant::Comb => ("comb", SwitchLook::Comb),
            Variant::Beads => ("beads", SwitchLook::Beads),
            Variant::Arc => ("arc", SwitchLook::Orbit),
            Variant::Ink => ("ink", SwitchLook::Ink),
        };
        base.slider = crate::style::slider_shape(slider);
        base.switch = switch;
        base
    }
}

/// The controls of libadwaita: rounded squares of 9 px (not pills), buttons and fields that are a tenth of ink, a trough of
/// 10 px with a white 20 px knob, a classic switch, boxes of 15 % ink, the chosen segment a lighter key.
pub fn adwaita_controls() -> Controls {
    styled(crate::stylesheet::theme("adwaita"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: [f32; 3]) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    #[test]
    fn the_palette_is_layered_and_readable_in_both_looks() {
        for accent in [[0.23, 0.55, 1.0], [0.93, 0.27, 0.55], [0.3, 0.3, 0.3]] {
            let l = Tonal::new(accent, false);
            // in the light look each layer is a little darker than the page, text far darker still
            assert!(lum(l.surface) > lum(l.container) && lum(l.container) > lum(l.container_high));
            assert!(lum(l.surface) - lum(l.on_surface) > 0.7, "text reads on the page");
            let d = Tonal::new(accent, true);
            // in the dark each layer is a little lighter
            assert!(lum(d.surface) < lum(d.container) && lum(d.container) < lum(d.container_high));
            assert!(lum(d.on_surface) - lum(d.surface) > 0.6);
            // the container's text reads on the container
            assert!((lum(l.primary_container) - lum(l.on_primary_container)).abs() > 0.45);
            assert!((lum(d.primary_container) - lum(d.on_primary_container)).abs() > 0.45);
        }
    }

    #[test]
    fn elevation_runs_from_the_page_to_the_highest_container() {
        let t = Tonal::new([0.23, 0.55, 1.0], true);
        assert_eq!(t.elevated(0), t.surface);
        assert_eq!(t.elevated(5), t.container_high);
        assert!(lum(t.elevated(2)) > lum(t.elevated(1)));
    }
}

/// Compact tabs, for the pages of one place: a small pill of signs, centred, where only the open one has its name, in
/// the accent, and the others tell theirs under the pointer. The widths glide from one tab to the next.
///
/// A small pill with a word in it, left edge at `x`, top at `y`; `tint` colours it (quiet grey when `None`). Returns the
/// room it took, with a gap for the next one.
pub fn chip(ui: &mut Ui<'_>, x: f32, y: f32, label: &str, tint: Option<[f32; 3]>) -> f32 {
    let w = ui.measure_raw(label, 11.5, true) + 16.0;
    let (ink, col) = (ui.ink, tint.unwrap_or(ui.ink));
    ui.fill([x, y, w, 20.0], ui.corner(10.0), col, if tint.is_some() { 0.18 } else { 0.08 });
    ui.text_raw(x + 8.0, y + 14.5, label, 11.5, true, if tint.is_some() { col } else { ink }, if tint.is_some() { 1.0 } else { 0.62 }, Align::Left);
    w + 6.0
}

/// A tinted tag such as "Installed" at the end of a row: its right edge at `right`, centred on `cy`. Returns its left edge.
pub fn badge(ui: &mut Ui<'_>, right: f32, cy: f32, label: &str, colour: [f32; 3]) -> f32 {
    let tw = ui.measure(label, 10.5, true);
    let r = [right - tw - 16.0, cy - 9.0, tw + 16.0, 18.0];
    ui.fill(r, ui.corner(9.0), colour, if ui.dark { 0.24 } else { 0.14 });
    ui.text(r[0] + 8.0, cy + 3.8, label, 10.5, true, colour, 1.0, Align::Left);
    r[0]
}

/// The sheet of paper a window's content lies on, beside a floating sidebar, and how solid it is: the theme's own window
/// colour, else a soft grey of the accent by day and a shade over the window's glass by night.
pub fn paper(ui: &Ui<'_>) -> ([f32; 3], f32) {
    match &ui.style_rules().window_bg {
        Some(c) => (ui.style_colour(c).0, if ui.dark { 0.6 } else { 0.86 }),
        None if ui.dark => ([0.0; 3], 0.32),
        None => (Tonal::new(ui.accent, false).container, 0.86),
    }
}

/// "Are you sure?" over `area`: a dimmed bed and a card with the question, Cancel, and the destroying button named by
/// `action` ("Delete"). `Some(true)` to go ahead, `Some(false)` to give up (Cancel, or a click beside the card); Esc is
/// the program's to handle. Draw it last, with everything before it drawn between `hold_input` and `release_input`.
pub fn confirm(ui: &mut Ui<'_>, area: [f32; 4], title: &str, message: &str, action: &str) -> Option<bool> {
    let w = 340.0_f32.min(area[2] - 32.0);
    let inner = w - 40.0;
    let mut lines: Vec<String> = Vec::new();
    for word in message.split_whitespace() {
        match lines.last_mut() {
            Some(l) if ui.measure(&format!("{l} {word}"), 13.0, false) <= inner => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    let h = 112.0 + 19.0 * lines.len() as f32;
    let card = [area[0] + (area[2] - w) / 2.0, area[1] + (area[3] - h) / 2.0, w, h];
    ui.fill(area, 0.0, [0.0; 3], if ui.dark { 0.45 } else { 0.28 });
    ui.d.cover(card);
    let plate = Tonal::new(ui.accent, ui.dark).surface;
    let round = ui.corner(18.0);
    ui.fill([card[0] - 1.0, card[1] - 1.0, card[2] + 2.0, card[3] + 2.0], round + 1.0, ui.ink, 0.12);
    ui.fill(card, round, plate, 1.0);
    let (ink, x) = (ui.ink, card[0] + 20.0);
    ui.text(x, card[1] + 34.0, title, 16.0, true, ink, 0.97, Align::Left);
    for (i, line) in lines.iter().enumerate() {
        ui.text(x, card[1] + 60.0 + 19.0 * i as f32, line, 13.0, false, ink, 0.66, Align::Left);
    }
    let (bw, by) = ((w - 50.0) / 2.0, card[1] + card[3] - 50.0);
    let mut answer = None;
    if ui.button([x, by, bw, 32.0], "Cancel", false) || (ui.click && !ui.hit(card)) {
        answer = Some(false);
    }
    if ui.danger_button([x + bw + 10.0, by, bw, 32.0], action) {
        answer = Some(true);
    }
    answer
}

/// How much of the accent the text colour of what is drawn without a style at hand has: the theme's `ink-tint`.
static INK_TINT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// Said by the theme when it is put on (see `Sheet::apply`).
pub fn set_ink_tint(tint: f32) {
    INK_TINT.store(tint.clamp(0.0, 1.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The colour of text and lines, and through its see-through fills of every "grey": a very deep shade of the accent in
/// the light look, a very pale one in the dark. A grey accent gives neutral greys, and so does a theme without tint.
pub fn ink(accent: [f32; 3], dark: bool) -> [f32; 3] {
    ink_tinted(accent, dark, f32::from_bits(INK_TINT.load(std::sync::atomic::Ordering::Relaxed)))
}

/// [`ink`] with the share of the accent given: 1 as designed, 0 neutral.
pub fn ink_tinted(accent: [f32; 3], dark: bool, tint: f32) -> [f32; 3] {
    let [_, c, hue] = oklch(accent);
    let (l, chroma) = if dark { (0.95, (c * 0.3).min(0.04)) } else { (0.30, (c * 0.6).min(0.11)) };
    from_oklch([l, chroma * tint.clamp(0.0, 1.0), hue])
}

/// Which side of the thing it names a tooltip stands on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Right,
    Below,
    Above,
}

/// The one tooltip of every program: a plate with a small point towards what it names. `at` is the edge of that thing the
/// plate touches (the middle of its right side for `Right`, of its bottom for `Below`, of its top for `Above`).
pub fn tooltip(ui: &mut Ui<'_>, at: [f32; 2], side: Side, text: &str) {
    const POINT: f32 = 6.0;
    const GAP: f32 = 2.0;
    let (h, pad) = (26.0, 10.0);
    let w = ui.measure(text, self::text::LABEL.0, false) + 2.0 * pad;
    let (plate, alpha) = (ui.ink, 0.92);
    let ink_on = if ui.dark { [0.08; 3] } else { [1.0; 3] };
    let r = match side {
        Side::Right => [at[0] + GAP + POINT, at[1] - h / 2.0, w, h],
        Side::Below => [at[0] - w / 2.0, at[1] + GAP + POINT, w, h],
        Side::Above => [at[0] - w / 2.0, at[1] - GAP - POINT - h, w, h],
    };
    // the plate and its point sit on whole device pixels, so their rows join without seams on a scaled screen
    let k = ui.px();
    let snap = |v: f32| (v * k).round() / k;
    let r = [snap(r[0]), snap(r[1]), snap(r[2]), snap(r[3])];
    ui.fill(r, ui.corner(radius::S), plate, alpha);
    // a triangle of one-device-pixel strips against the plate's edge; the last pixel of each is faded by what is left of it
    let half = (5.5 * k).round();
    let depth = POINT * k;
    let across = match side {
        Side::Right => (at[1] * k).round(),
        _ => (at[0] * k).round(),
    };
    for i in 0..(2.0 * half) as usize {
        let i = i as f32;
        let len = depth * (1.0 - (i + 0.5 - half).abs() / half);
        let (whole, part) = (len.floor(), len.fract());
        let row = across - half + i;
        // `from` and `n`: device pixels counted outwards from the plate
        for (from, n, a) in [(0.0, whole, alpha), (whole, 1.0, alpha * part)] {
            if n <= 0.0 || a <= 0.0 {
                continue;
            }
            let [x, y, w, h] = match side {
                Side::Right => [r[0] * k - from - n, row, n, 1.0],
                Side::Below => [row, r[1] * k - from - n, 1.0, n],
                Side::Above => [row, (r[1] + r[3]) * k + from, 1.0, n],
            };
            ui.fill([x / k, y / k, w / k, h / k], 0.0, plate, a);
        }
    }
    ui.text(r[0] + r[2] / 2.0, r[1] + h / 2.0 + 4.5, text, self::text::LABEL.0, false, ink_on, 1.0, Align::Center);
}

/// The caller keeps the `TabPill` for as long as the tabs are on screen.
#[derive(Default)]
pub struct TabPill {
    /// where the pill was drawn last (a window that puts it in its title row must not drag itself by it)
    pub rect: [f32; 4],
    /// the tabs drawn last, by name, with each one's width on its way
    widths: Vec<(String, f32)>,
    /// some tab was still opening or closing in the last frame
    moving: bool,
}

impl TabPill {
    /// How tall the pill is.
    pub const HEIGHT: f32 = TARGET;
    /// A closed tab.
    const TAB: f32 = 46.0;

    /// Is a tab still opening or closing? (A program that draws only when asked wants another frame while it is.)
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Draw `tabs` (sign, name) in the middle of `r`, `open` being the chosen one; returns the one that was clicked.
    pub fn draw(&mut self, ui: &mut Ui<'_>, r: [f32; 4], tabs: &[(&str, &str)], open: usize) -> Option<usize> {
        let (ink, h) = (ui.ink, Self::HEIGHT);
        let full: Vec<f32> = tabs.iter().map(|&(_, name)| Self::TAB + space::M + ui.measure(name, text::BODY.0, true)).collect();
        let want = |i: usize| if i == open { full[i] } else { Self::TAB };
        // (another set of tabs starts as it should be, without sliding there)
        if self.widths.len() != tabs.len() || self.widths.iter().zip(tabs).any(|(w, t)| w.0 != t.1) {
            self.widths = tabs.iter().enumerate().map(|(i, t)| (t.1.to_string(), want(i))).collect();
        }
        let glide = 1.0 - (-16.0 * ui.dt).exp();
        self.moving = false;
        for (i, w) in self.widths.iter_mut().enumerate() {
            w.1 += (want(i) - w.1) * glide;
            if (want(i) - w.1).abs() < 0.3 {
                w.1 = want(i);
            } else {
                self.moving = true;
            }
        }
        let total: f32 = self.widths.iter().map(|w| w.1).sum::<f32>() + 2.0 * space::XS;
        let mut x = (r[0] + (r[2] - total) / 2.0).round();
        self.rect = [x, r[1], total, h];
        // an opaque bed, so a page can scroll under it
        ui.bed([x, r[1], total, h], h / 2.0);
        x += space::XS;
        let (mut clicked, mut hint) = (None, None);
        for (i, (&(icon, name), w)) in tabs.iter().zip(&self.widths).enumerate() {
            let c = [x, r[1] + space::XS, w.1, h - 2.0 * space::XS];
            let hov = ui.hit(c);
            let mid = c[1] + c[3] / 2.0;
            if i == open {
                ui.plate(c, c[3] / 2.0, true, hov);
                ui.glyph(x + 22.0, mid, 17.0, icon, ui.on_plate(), 1.0);
                // the name comes out letter by letter as the tab opens: each one rises from below, a little after the one before
                let p = ((w.1 - Self::TAB) / (full[i] - Self::TAB).max(1.0)).clamp(0.0, 1.0);
                if p > 0.02 {
                    let chars: Vec<char> = name.chars().collect();
                    let n = chars.len().max(1) as f32;
                    let mut prefix = String::new();
                    for (k, ch) in chars.iter().enumerate() {
                        let start = k as f32 / n * 0.55;
                        let q = ((p - start) / 0.45).clamp(0.0, 1.0);
                        let q = q * q * (3.0 - 2.0 * q);
                        if q > 0.0 && !ch.is_whitespace() {
                            let off = ui.measure(&prefix, text::BODY.0, true);
                            ui.text(x + 40.0 + off, mid + 4.5 + (1.0 - q) * 11.0, &ch.to_string(), text::BODY.0, true, ui.on_plate(), q, Align::Left);
                        }
                        prefix.push(*ch);
                    }
                }
            } else {
                if hov {
                    ui.fill(c, ui.corner(c[3] / 2.0), ink, 0.08);
                    ui.want_cursor(crate::ui::Cursor::Pointer);
                    hint = Some((x + w.1 / 2.0, name));
                    if ui.click {
                        clicked = Some(i);
                    }
                }
                ui.glyph(x + w.1 / 2.0, mid, 17.0, icon, ink, if hov { 0.95 } else { 0.7 });
            }
            x += w.1;
        }
        // the name of a closed tab under the pointer
        if let Some((cx, name)) = hint {
            tooltip(ui, [cx, r[1] + h], Side::Below, name);
        }
        clicked
    }
}
