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

use crate::style::{Controls, ControlKind, SwitchLook};
use crate::ui::texture::{from_oklch, oklch};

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
/// full pills.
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

/// The smallest a thing that is pressed may be (px).
pub const TARGET: f32 = 40.0;

/// The colours of one look (light or dark), all leaning towards the hue of the accent.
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
        let [_, c, hue] = oklch(accent);
        // a vivid accent tints the surfaces a little; a grey one leaves them neutral
        let tone = |l: f32, chroma: f32| from_oklch([l, (c * 0.35).min(chroma), hue]);
        let on_primary = if 0.3 * accent[0] + 0.59 * accent[1] + 0.11 * accent[2] > 0.62 { [0.08, 0.09, 0.12] } else { [1.0; 3] };
        if dark {
            Tonal {
                surface: tone(0.17, 0.012),
                container: tone(0.21, 0.016),
                container_high: tone(0.26, 0.020),
                on_surface: tone(0.93, 0.012),
                on_surface_variant: tone(0.76, 0.020),
                outline: tone(0.50, 0.024),
                outline_variant: tone(0.32, 0.016),
                primary: accent,
                on_primary,
                primary_container: tone(0.33, 0.07),
                on_primary_container: tone(0.90, 0.04),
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
                primary_container: tone(0.90, 0.06),
                on_primary_container: tone(0.28, 0.06),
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

/// How controls are built in this language: flat tonal fills (no gradients, no gloss), pill buttons that are filled, a
/// slider with a tall handle in a gap, round-cornered check boxes and filled fields, the chosen segment in the accent.
pub fn controls() -> Controls {
    Controls { kind: ControlKind::Flat, depth: 0.0, round: 1.0, accent_pick: true, thickness: 1.0, switch: SwitchLook::Classic, parts: [1, 1, 1, 1, 3], ..Controls::default() }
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
