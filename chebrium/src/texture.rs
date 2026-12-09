//! What the controls are made of: the textures other than the two original ones (`Keys` and `Flat`, drawn in `ui.rs`).
//!
//! Every function here draws one part of a control (a groove, a knob, a button, a card) for the kind in
//! `ui.controls.kind`; the shapes (positions, sizes, how round) are decided by the caller, so switching the texture never moves
//! anything. Only `fill` and `grad` are used, so a texture looks the same on the shell's painter and the software one.
//!
//! | kind | the idea |
//! |---|---|
//! | `Glass` | clear glass: a pale gradient, a bright rim, a highlight along the top, a cool shadow |
//! | `Frost` | frosted plates: one even tone, a hairline rim, a wide soft shadow, nothing glossy |
//! | `Soft` | clay: the surface's own colour pressed up with a light edge and a dark one; grooves pressed in |
//! | `Mono` | ink and paper, with the accent for what is on or chosen: rings for knobs, pale beds, outlined fields |
//! | `Pearl` | between Keys and Mono: white domed pearls on flat pale grooves, the accent for what is on or chosen |
//! | `Jelly` | the plates of the Memrium icons: light top, deep bottom, light through the lower edge, a shadow in its own colour |

use crate::style::{ControlKind, Flavour};
use crate::ui::Ui;

const WHITE: [f32; 3] = [1.0; 3];
const BLACK: [f32; 3] = [0.0; 3];

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The colour of the page the controls sit on.
fn paper(dark: bool) -> [f32; 3] {
    if dark {
        [0.10, 0.11, 0.14]
    } else {
        WHITE
    }
}

/// The plate colour of clay controls.
fn clay(dark: bool) -> [f32; 3] {
    if dark {
        [0.31, 0.33, 0.39]
    } else {
        [0.945, 0.953, 0.975]
    }
}

fn inset(r: [f32; 4], d: f32) -> [f32; 4] {
    [r[0] + d, r[1] + d, (r[2] - 2.0 * d).max(0.0), (r[3] - 2.0 * d).max(0.0)]
}

/// A soft shadow: a few shapes, each a little bigger and fainter than the last, so the edge fades without a blur.
fn shadow(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, dx: f32, dy: f32, blur: f32, colour: [f32; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    // (enough of them that the steps do not show, also when the picture is blown up)
    let layers = (blur * 1.2).ceil().clamp(4.0, 10.0) as usize;
    for i in 0..layers {
        let g = blur * (i + 1) as f32 / layers as f32;
        ui.fill([r[0] + dx - g, r[1] + dy - g, r[2] + 2.0 * g, r[3] + 2.0 * g], radius + g, colour, alpha / layers as f32);
    }
}

/// The shadow colour that suits the ground: cool and pale on light, black on dark.
fn shade(dark: bool) -> [f32; 3] {
    if dark {
        BLACK
    } else {
        [0.16, 0.22, 0.34]
    }
}

/// True for the kinds drawn here.
pub(crate) fn is_textured(kind: ControlKind) -> bool {
    matches!(kind, ControlKind::Glass | ControlKind::Frost | ControlKind::Soft | ControlKind::Mono | ControlKind::Pearl | ControlKind::Jelly)
}

/// The colour of a label that lies on a primary button or an accent-coloured pill.
pub(crate) fn on_solid(_ui: &Ui<'_>) -> [f32; 3] {
    WHITE
}

// ------------------------------------------------------------------------------------------------ Mono and its flavours

/// The flavour in force (only `Mono` has any).
fn flavour(ui: &Ui<'_>) -> Flavour {
    if ui.controls.kind == ControlKind::Mono {
        ui.controls.flavour
    } else {
        Flavour::Plain
    }
}

/// A colour turned `deg` degrees round the hue circle, its lightness kept (the turn is made in YIQ).
fn hue_shift(c: [f32; 3], deg: f32) -> [f32; 3] {
    let (y, i, q) = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2], 0.596 * c[0] - 0.274 * c[1] - 0.322 * c[2], 0.211 * c[0] - 0.523 * c[1] + 0.312 * c[2]);
    let (s, co) = deg.to_radians().sin_cos();
    let (i2, q2) = (i * co - q * s, i * s + q * co);
    [(y + 0.956 * i2 + 0.621 * q2).clamp(0.0, 1.0), (y - 0.272 * i2 - 0.647 * q2).clamp(0.0, 1.0), (y - 1.106 * i2 + 1.703 * q2).clamp(0.0, 1.0)]
}

/// A soft light of `colour` round a shape (Halo).
fn glow(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, colour: [f32; 3], strength: f32) {
    let blur = (r[3] * 0.65).clamp(3.5, 10.0);
    shadow(ui, r, radius, 0.0, 1.0, blur, colour, 0.46 * strength.clamp(0.0, 1.4));
}

/// The accent over `r` drifting in hue from the left end to the right (Aurora): the ends are whole shapes, the middle slices of colour.
fn sweep(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, accent: [f32; 3], alpha: f32) {
    let to = hue_shift(accent, 34.0);
    ui.fill(r, radius, accent, alpha);
    // (while it fades in, overlapping slices would show: a plain fill then)
    if alpha < 0.999 || r[2] < 4.0 * radius {
        return;
    }
    ui.fill([r[0] + r[2] - 2.0 * radius, r[1], 2.0 * radius, r[3]], radius, to, alpha);
    let (x0, x1) = (r[0] + radius, r[0] + r[2] - radius);
    let n = ((x1 - x0) / 3.0).ceil().clamp(1.0, 24.0) as usize;
    let w = (x1 - x0) / n as f32;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        ui.fill([x0 + i as f32 * w, r[1], w + 0.5, r[3]], 0.0, mix(accent, to, t), alpha);
    }
}

/// A hairline lit from above, the colour the outline of a shape gets before its inside is laid over it.
fn edge_ring(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    let (top, bottom) = if ui.dark { ([0.70, 0.72, 0.80], [0.22, 0.23, 0.29]) } else { ([0.80, 0.82, 0.88], [0.52, 0.54, 0.62]) };
    ui.grad(r, radius, top, bottom, 1.0);
}

/// What is on: the accent, in the flavour's way.
fn mono_accent(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, accent: [f32; 3], alpha: f32) {
    match flavour(ui) {
        Flavour::Halo => {
            glow(ui, r, radius, accent, alpha);
            ui.fill(r, radius, accent, alpha);
        }
        Flavour::Aurora => sweep(ui, r, radius, accent, alpha),
        Flavour::Edge => {
            ui.fill(r, radius, accent, alpha);
            if r[3] >= 12.0 {
                ui.fill([r[0] + radius * 0.6, r[1] + 0.5, (r[2] - radius * 1.2).max(0.0), ui.dev_px(1.0)], 0.5, WHITE, 0.42 * alpha);
            }
        }
        _ => ui.fill(r, radius, accent, alpha),
    }
}

fn mono_groove(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, filled: f32, accent: [f32; 3]) {
    let (dark, ink) = (ui.dark, ui.ink);
    let big = r[3] >= 14.0;
    match flavour(ui) {
        Flavour::Line if big => {
            ui.fill(r, radius, ink, 0.40);
            ui.fill(inset(r, 1.5), (radius - 1.5).max(0.0), paper(dark), 0.92);
        }
        Flavour::Edge if big => {
            edge_ring(ui, r, radius);
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), paper(dark), 0.86);
        }
        Flavour::Tint => ui.fill(r, radius, mix(ink, accent, 0.6), 0.18),
        _ => ui.fill(r, radius, ink, 0.12),
    }
    if filled > 0.0 {
        mono_accent(ui, r, radius, accent, filled);
    }
}

fn mono_knob(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, wash: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let ring = ui.dev_px(2.0);
    match flavour(ui) {
        Flavour::Edge => ui.grad(r, radius, ink, mix(ink, paper(dark), 0.55), 1.0),
        Flavour::Tint => ui.fill(r, radius, mix(ink, ui.accent_now(), 0.6), 1.0),
        _ => ui.fill(r, radius, ink, 1.0),
    }
    ui.fill(inset(r, ring), (radius - ring).max(0.0), paper(dark), 1.0);
    if wash > 0.0 {
        ui.fill(inset(r, ring), (radius - ring).max(0.0), ink, 0.08 * wash);
    }
}

fn mono_pill(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, accent: [f32; 3]) {
    if flavour(ui) == Flavour::Aurora {
        ui.grad(r, radius, mix(hue_shift(accent, 34.0), WHITE, 0.08), accent, 1.0);
    } else {
        mono_accent(ui, r, radius, accent, 1.0);
    }
}

fn mono_button(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, primary: bool, hov: f32, accent: [f32; 3]) {
    let (dark, ink) = (ui.dark, ui.ink);
    if primary {
        let face = mix(accent, WHITE, 0.10 * hov);
        match flavour(ui) {
            Flavour::Halo => {
                glow(ui, r, radius, accent, 0.9 + 0.5 * hov);
                ui.fill(r, radius, face, 1.0);
            }
            Flavour::Aurora => ui.grad(r, radius, mix(hue_shift(accent, 34.0), WHITE, 0.08 + 0.08 * hov), accent, 1.0),
            _ => {
                mono_accent(ui, r, radius, face, 1.0);
            }
        }
        return;
    }
    match flavour(ui) {
        Flavour::Line => {
            ui.fill(r, radius, ink, 0.36 + 0.30 * hov);
            ui.fill(inset(r, 1.5), (radius - 1.5).max(0.0), paper(dark), 0.86);
        }
        Flavour::Edge => {
            edge_ring(ui, r, radius);
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), paper(dark), 0.72 + 0.14 * hov);
        }
        Flavour::Tint => ui.fill(r, radius, mix(ink, accent, 0.7), 0.11 + 0.08 * hov),
        _ => ui.fill(r, radius, ink, 0.07 + 0.06 * hov),
    }
}

fn mono_field(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, k: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let accent = ui.accent_now();
    match flavour(ui) {
        Flavour::Edge => edge_ring(ui, r, radius),
        Flavour::Tint => ui.fill(r, radius, mix(ink, accent, 0.6), 0.55 + 0.25 * k),
        Flavour::Halo => {
            glow(ui, r, radius, accent, 0.5 * k);
            ui.fill(r, radius, ink, 0.55 + 0.25 * k);
        }
        _ => ui.fill(r, radius, ink, 0.55 + 0.25 * k),
    }
    ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), paper(dark), 1.0);
}

fn mono_card(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let accent = ui.accent_now();
    let hair = ui.dev_px(1.0);
    match flavour(ui) {
        Flavour::Edge => {
            edge_ring(ui, r, radius);
            ui.fill(inset(r, hair), (radius - 1.0).max(0.0), paper(dark), if dark { 0.88 } else { 0.90 });
        }
        Flavour::Tint => {
            ui.fill(r, radius, accent, 0.30);
            ui.fill(inset(r, hair), (radius - 1.0).max(0.0), paper(dark), if dark { 0.88 } else { 0.90 });
            ui.fill(inset(r, hair), (radius - 1.0).max(0.0), accent, 0.045);
        }
        Flavour::Line => {
            ui.fill(r, radius, ink, 0.24);
            ui.fill(inset(r, hair), (radius - 1.0).max(0.0), paper(dark), 0.48);
        }
        _ => {
            ui.fill(r, radius, ink, 0.045);
            // a one-pixel rule round it, drawn as the box with the same box inside it in the ground's colour
            ui.fill(r, radius, ink, 0.10);
            ui.fill(inset(r, hair), (radius - 1.0).max(0.0), paper(dark), if dark { 0.88 } else { 0.90 });
        }
    }
}

// ------------------------------------------------------------------------------------------------ glass

/// A glass body: rim, gradient, highlight. `alpha` 1 for a bead that hides what is under it, less for a plate that lets the
/// window show through.
fn glass_body(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, top: [f32; 3], bottom: [f32; 3], rim: [f32; 3], rim_a: f32, alpha: f32, shine: f32) {
    ui.fill(r, radius, rim, rim_a * alpha);
    let edge = ui.dev_px(1.0);
    let body = inset(r, edge);
    let br = (radius - edge).max(0.0);
    ui.grad(body, br, top, bottom, alpha);
    if shine > 0.0 && body[3] >= 12.0 {
        // a thin bright edge just under the rim, and a faint gloss over the upper part
        ui.fill([body[0] + radius * 0.6, body[1] + 0.5, (body[2] - radius * 1.2).max(0.0), ui.dev_px(1.0)], 0.5, WHITE, (shine * 0.9).min(1.0));
        let h = body[3] * 0.44;
        ui.fill([body[0] + 1.0, body[1] + 1.0, (body[2] - 2.0).max(0.0), h], (br - 1.0).min(h / 2.0).max(0.0), WHITE, shine * 0.22);
    }
}

fn glass_neutral(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, wash: f32, alpha: f32, cast: f32) {
    let dark = ui.dark;
    shadow(ui, r, radius, 0.0, 1.2 + 0.06 * r[3].min(30.0), 1.5 + 0.12 * r[3].min(30.0), shade(dark), (if dark { 0.45 } else { 0.17 }) * cast);
    let (top, bottom, rim, rim_a, shine) = if dark { ([0.52, 0.57, 0.68], [0.28, 0.31, 0.40], [0.80, 0.86, 1.0], 0.38, 0.22) } else { ([1.0, 1.0, 1.0], [0.84, 0.89, 0.96], WHITE, 1.0, 0.80) };
    glass_body(ui, r, radius, top, bottom, rim, rim_a, alpha, shine);
    if wash > 0.0 {
        ui.fill(inset(r, 1.0), radius, WHITE, 0.16 * wash);
    }
}

fn glass_tinted(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, colour: [f32; 3], wash: f32, alpha: f32, cast: f32) {
    let dark = ui.dark;
    shadow(ui, r, radius, 0.0, 1.2 + 0.06 * r[3].min(30.0), 1.5 + 0.12 * r[3].min(30.0), mix(colour, BLACK, 0.45), (if dark { 0.42 } else { 0.26 }) * cast * alpha);
    glass_body(ui, r, radius, mix(colour, WHITE, 0.26 + 0.1 * wash), mix(colour, BLACK, if dark { 0.22 } else { 0.10 }), mix(colour, WHITE, 0.62), 0.62, alpha, 0.34);
}

// ------------------------------------------------------------------------------------------------ the parts

/// A groove (a switch's track, a slider's rail, the bed of a segmented control) with the accent over it as far as `filled`.
pub(crate) fn groove(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, filled: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let accent = ui.accent_now();
    match ui.controls.kind {
        ControlKind::Glass => {
            // pressed into the glass: a faint bed with a shade under its upper lip and a light along its lower one
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.15 } else { 0.11 });
            let lip = ui.dev_px(1.0);
            ui.fill([r[0] + radius * 0.5, r[1], (r[2] - radius).max(0.0), lip * 1.5], lip, ink, if dark { 0.0 } else { 0.10 });
            ui.fill([r[0] + radius * 0.5, r[1] + r[3] - lip, (r[2] - radius).max(0.0), lip], lip * 0.5, WHITE, if dark { 0.14 } else { 0.70 });
            if filled > 0.0 {
                glass_tinted(ui, r, radius, accent, 0.0, filled, 0.0);
            }
        }
        ControlKind::Frost => {
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.14 } else { 0.085 });
            if filled > 0.0 {
                ui.fill(r, radius, accent, filled);
            }
        }
        ControlKind::Soft => {
            // pressed in: dark at the upper edge, a pale lip at the lower
            ui.fill([r[0], r[1] + 1.0, r[2], r[3]], radius, WHITE, if dark { 0.08 } else { 0.85 });
            ui.grad(r, radius, if dark { [0.12, 0.13, 0.17] } else { [0.80, 0.82, 0.88] }, if dark { [0.22, 0.24, 0.29] } else { [0.90, 0.91, 0.95] }, 1.0);
            if filled > 0.0 {
                ui.grad(r, radius, mix(accent, BLACK, 0.20), accent, filled);
            }
        }
        ControlKind::Pearl => {
            // a flat pale bed (not sunk), the accent over it with a little light along the top
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.17 } else { 0.11 });
            if filled > 0.0 {
                ui.grad(r, radius, mix(accent, WHITE, 0.14), accent, filled);
            }
        }
        ControlKind::Jelly => {
            // a pale bed, a little darker at the top (sunk a hair), and jelly in it where it is filled
            jelly_well(ui, r, radius, if dark { [0.20, 0.21, 0.26] } else { [0.90, 0.91, 0.94] }, 0.0);
            if filled > 0.0 {
                jelly_flat(ui, r, radius, accent, filled);
            }
        }
        _ => mono_groove(ui, r, radius, filled, accent),
    }
}

/// The part of a slider's rail that is filled, up to its knob.
pub(crate) fn groove_fill(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    let accent = ui.accent_now();
    match ui.controls.kind {
        ControlKind::Glass => glass_tinted(ui, r, radius, accent, 0.0, 1.0, 0.0),
        ControlKind::Frost => ui.fill(r, radius, accent, 1.0),
        ControlKind::Soft => ui.grad(r, radius, mix(accent, BLACK, 0.20), accent, 1.0),
        ControlKind::Pearl => ui.grad(r, radius, mix(accent, WHITE, 0.14), accent, 1.0),
        ControlKind::Jelly => jelly_flat(ui, r, radius, accent, 1.0),
        _ => mono_accent(ui, r, radius, accent, 1.0),
    }
}

/// A knob (a switch's, a slider's) or the chosen pill of a segmented control, in `r`.
pub(crate) fn knob(ui: &mut Ui<'_>, r: [f32; 4], wash: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let radius = r[2].min(r[3]) / 2.0 * (0.28 + 0.72 * ui.controls.round.clamp(0.0, 1.0));
    match ui.controls.kind {
        ControlKind::Glass => glass_neutral(ui, r, radius, wash, 1.0, 1.0),
        ControlKind::Frost => {
            shadow(ui, r, radius, 0.0, 1.0, 4.0, shade(dark), if dark { 0.55 } else { 0.30 });
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.30 } else { 0.07 });
            ui.fill(inset(r, ui.dev_px(1.0)), radius, if dark { [0.92, 0.93, 0.97] } else { WHITE }, 1.0);
            if wash > 0.0 {
                ui.fill(r, radius, if dark { WHITE } else { ink }, 0.06 * wash);
            }
        }
        ControlKind::Soft => raised(ui, r, radius, clay(dark), wash, 1.0),
        ControlKind::Pearl => pearl(ui, r, radius, wash),
        ControlKind::Jelly => jelly(ui, r, radius, jelly_white(ui.dark), wash),
        // Mono: an ink ring round a paper centre
        _ => mono_knob(ui, r, radius, wash),
    }
}

/// The chosen pill of a segmented control: a knob that is wide, or solid ink for `Mono`.
pub(crate) fn pill(ui: &mut Ui<'_>, r: [f32; 4], accent_pick: bool) {
    let accent = ui.accent_now();
    let radius = r[3] / 2.0 * (0.28 + 0.72 * ui.controls.round.clamp(0.0, 1.0));
    match (ui.controls.kind, accent_pick) {
        (ControlKind::Mono, _) => mono_pill(ui, r, radius, accent),
        // the chosen segment is the accent, with a pearl's light on it
        (ControlKind::Pearl, _) => {
            shadow(ui, r, radius, 0.0, 1.2, 4.0, mix(accent, BLACK, 0.5), 0.34);
            ui.grad(r, radius, mix(accent, WHITE, 0.16), mix(accent, BLACK, 0.06), 1.0);
            if r[3] >= 12.0 {
                ui.fill([r[0] + radius * 0.6, r[1] + 0.5, (r[2] - radius * 1.2).max(0.0), ui.dev_px(1.0)], 0.5, WHITE, 0.45);
            }
        }
        // the chosen segment is accent jelly (its label is white)
        (ControlKind::Jelly, _) => jelly(ui, r, radius, accent, 0.0),
        (ControlKind::Glass, true) => glass_tinted(ui, r, radius, accent, 0.0, 1.0, 0.6),
        (ControlKind::Frost, true) => {
            shadow(ui, r, radius, 0.0, 1.0, 4.0, mix(accent, BLACK, 0.5), 0.35);
            ui.fill(r, radius, accent, 1.0);
        }
        (ControlKind::Frost, false) if ui.dark => {
            // (the label on it is light: the plate is a mid grey, not the white of a knob)
            shadow(ui, r, radius, 0.0, 1.0, 4.0, BLACK, 0.45);
            ui.fill(r, radius, [0.55, 0.58, 0.68], 0.55);
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), [0.42, 0.44, 0.53], 1.0);
        }
        (ControlKind::Soft, true) => raised(ui, r, radius, accent, 0.0, 1.0),
        _ => knob(ui, r, 0.0),
    }
}

/// A white pearl: a soft shadow, a faint rim, a body that is a shade darker at the bottom than at the top.
fn pearl(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, wash: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let k = (r[3] / 22.0).clamp(0.6, 1.5);
    shadow(ui, r, radius, 0.0, 1.4 * k, 3.6 * k, shade(dark), if dark { 0.55 } else { 0.28 });
    ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.30 } else { 0.10 });
    let body = inset(r, ui.dev_px(1.0));
    let (top, bottom) = if dark { ([1.0, 1.0, 1.0], [0.86, 0.88, 0.93]) } else { ([1.0, 1.0, 1.0], [0.92, 0.935, 0.96]) };
    ui.grad(body, (radius - 1.0).max(0.0), top, bottom, 1.0);
    if wash > 0.0 {
        ui.fill(body, (radius - 1.0).max(0.0), ink, 0.05 * wash);
    }
}

/// The colour of neutral jelly (a knob, a button that is not primary).
pub(crate) fn jelly_white(dark: bool) -> [f32; 3] {
    if dark {
        [0.70, 0.72, 0.78]
    } else {
        [0.93, 0.94, 0.96]
    }
}

/// `c` thinned towards the surface jelly lies on (white, or the dark page): jelly a label in ink stays readable on, as a
/// selected row or a button that is on. `k` 0 is `c`, 1 the surface.
pub(crate) fn jelly_pale(dark: bool, c: [f32; 3], k: f32) -> [f32; 3] {
    mix(c, if dark { [0.17, 0.18, 0.22] } else { WHITE }, k)
}

/// Jelly when it shows whole (`alpha` near 1); while it fades in or out, a plain fill of the same colour (jelly is drawn
/// opaque: its rim and body would show through each other).
pub(crate) fn jelly_or_fill(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, c: [f32; 3], wash: f32, alpha: f32) {
    if alpha >= 0.98 {
        jelly(ui, r, radius, c, wash);
    } else if alpha > 0.0 {
        ui.fill(r, radius, c, alpha);
    }
}

/// Jelly in colour `c`, measured from the plates of the Memrium icons (`examples/jelly_disc.rs` in the desktop renders one
/// with the icon renderer, `examples/jelly_compare.rs` here measures how close this is). No shadow. `c` is the colour in
/// the middle; the plates' rule, from all of their gradients, in OKLCH from top to bottom: lightness falls by 0.224,
/// chroma grows by 1.15, hue turns 4.3° (Endorphin's own plate). Round it a rim (1.4 pixels and 1 % of its height) that fades into the body, coloured
/// against the body under it: lighter and paler at the top, deeper at the sides, light coming through at the bottom.
/// `wash` (0..1, the pointer on it) lights it a little.
pub fn jelly(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, c: [f32; 3], wash: f32) {
    let px = ui.dev_px(1.0);
    for l in jelly_layers(r, radius, c, wash, px, ui.dark, ui.ink, 64) {
        if let Some([y0, y1]) = l.band {
            ui.push_clip([r[0] - px, y0, r[2] + 2.0 * px, y1 - y0]);
        }
        if l.top == l.bottom {
            ui.fill(l.rect, l.radius, l.top, l.alpha);
        } else {
            ui.grad(l.rect, l.radius, l.top, l.bottom, l.alpha);
        }
        if l.band.is_some() {
            ui.pop_clip();
        }
    }
}

/// A flat well with jelly's chromatic rim: the search field, the path bar, the bed of a segmented control.
pub(crate) fn jelly_well(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, body: [f32; 3], lit: f32) {
    let px = ui.dev_px(1.0);
    let tint = jelly_white(ui.dark);
    // the pale hairline of pale jelly is not wanted round a well: it has its rim
    let mut layers = jelly_rim_layers(r, radius, body, tint, lit, px, ui.dark, ui.ink, 64);
    if layers.first().is_some_and(|l| l.band.is_none() && l.rect[2] > r[2]) {
        layers.remove(0);
    }
    for l in layers {
        if let Some([y0, y1]) = l.band {
            ui.push_clip([r[0] - px, y0, r[2] + 2.0 * px, y1 - y0]);
        }
        if l.top == l.bottom {
            ui.fill(l.rect, l.radius, l.top, l.alpha);
        } else {
            ui.grad(l.rect, l.radius, l.top, l.bottom, l.alpha);
        }
        if l.band.is_some() {
            ui.pop_clip();
        }
    }
}

/// One layer of jelly for a renderer of its own (the desktop's window buttons): a rounded rectangle with a gradient from
/// top to bottom, drawn in order; `band` cuts it to the rows from `band[0]` to `band[1]`.
#[derive(Clone, Copy, Debug)]
pub struct JellyLayer {
    pub rect: [f32; 4],
    pub radius: f32,
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    pub alpha: f32,
    pub band: Option<[f32; 2]>,
}

/// What [`jelly`] draws, as layers: `px` is one device pixel in the units of `r`, `dark` and `ink` the page it lies on,
/// `max_bands` how finely the rim follows its colour round (64 for a program; a few where layers are dear).
pub fn jelly_layers(r: [f32; 4], radius: f32, c: [f32; 3], wash: f32, px: f32, dark: bool, ink: [f32; 3], max_bands: usize) -> Vec<JellyLayer> {
    // (the body is one flat colour: only the rim turns through colours)
    layers(r, radius, c, c, true, wash, px, dark, ink, max_bands)
}

/// Jelly's chromatic rim round a body of one flat colour `c` (no gradient): the rim is worked out from `tint` (a
/// body that has some colour, so the rim turns through hues even when `c` is grey).
pub fn jelly_rim_layers(r: [f32; 4], radius: f32, c: [f32; 3], tint: [f32; 3], wash: f32, px: f32, dark: bool, ink: [f32; 3], max_bands: usize) -> Vec<JellyLayer> {
    layers(r, radius, c, tint, true, wash, px, dark, ink, max_bands)
}

fn layers(r: [f32; 4], radius: f32, c: [f32; 3], tint: [f32; 3], flat: bool, wash: f32, px: f32, dark: bool, ink: [f32; 3], max_bands: usize) -> Vec<JellyLayer> {
    let mut out = Vec::new();
    let h = r[3].max(1.0);
    let (top, bottom) = jelly_body(tint, 0.03 * wash);
    // pale jelly has a hairline round it, as the icons' white plate stands off a white page by its own edge
    if 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] > 0.8 {
        let line = if dark { BLACK } else { ink };
        out.push(JellyLayer { rect: [r[0] - px, r[1] - px, r[2] + 2.0 * px, r[3] + 2.0 * px], radius: radius + px, top: line, bottom: line, alpha: if dark { 0.35 } else { 0.16 }, band: None });
    }
    // the rim: bands of the shape, each the rim colour at its height, the body over them leaves only the edge
    // (on the plates it is nearly two pixels on a small icon, nearly four on a big one)
    let e = 1.4 * px + 0.0102 * h;
    // (a band every two and a half pixels: the rim turns fast near the top and the bottom)
    let bands = ((h / px / 2.5) as usize).clamp(4, max_bands.max(2));
    let snap = |y: f32| (y / px).round() * px;
    for i in 0..bands {
        // (the first and the last band reach past the shape: its edge pixels are only partly inside it)
        let y0 = if i == 0 { r[1] - px } else { snap(r[1] + h * i as f32 / bands as f32) };
        let y1 = if i + 1 == bands { r[1] + h + px } else { snap(r[1] + h * (i + 1) as f32 / bands as f32) };
        if y1 <= y0 {
            continue;
        }
        let t = (((y0 + y1) / 2.0 - r[1]) / h).clamp(0.0, 1.0);
        let rim = jelly_rim(mix(top, bottom, t), t);
        out.push(JellyLayer { rect: r, radius, top: rim, bottom: rim, alpha: 1.0, band: Some([y0, y1]) });
    }
    // the body over it in three steps, so the rim fades into it as on the plate (all of it in the outer half of `e`, 60 %
    // in the next quarter, 20 % in the last); the body's gradient runs over the whole height, as the plate's does
    for (step, alpha) in [(0.47, 0.4), (0.735, 0.667), (1.0, 1.0)] {
        let i = e * step;
        let (bt, bb) = if flat { (c, c) } else { (mix(top, bottom, i / h), mix(top, bottom, 1.0 - i / h)) };
        out.push(JellyLayer { rect: inset(r, i), radius: (radius - i).max(0.0), top: bt, bottom: bb, alpha, band: None });
    }
    out
}

/// The top and bottom of jelly whose middle is `c` (in sRGB, as a gradient is drawn), `lift` lighter.
fn jelly_body(c: [f32; 3], lift: f32) -> ([f32; 3], [f32; 3]) {
    let ends = |m: [f32; 3]| {
        let [l, ch, hue] = oklch(m);
        // pale jelly (a knob, a neutral button) is the icons' white plate: a shorter fall, no colour of its own to deepen
        let span = 0.224 * (1.0 - 0.55 * ((l - 0.75) / 0.2).clamp(0.0, 1.0));
        let k = 1.15f32.sqrt();
        let turn = 4.3f32.to_radians() / 2.0;
        (from_oklch([l + span / 2.0 + lift, ch / k, hue + turn]), from_oklch([l - span / 2.0 + lift, ch * k, hue - turn]))
    };
    // the rule holds round the middle in OKLab; find the middle there whose drawn gradient has `c` half way down
    let want = c.map(|v| (v + lift * 0.8).clamp(0.0, 1.0));
    let mut m = want;
    for _ in 0..4 {
        let (t, b) = ends(m);
        for i in 0..3 {
            m[i] = (m[i] + want[i] - (t[i] + b[i]) / 2.0).clamp(0.0, 1.0);
        }
    }
    ends(m)
}

/// The rim over jelly whose body is `body` at height `t` (0 top .. 1 bottom), as measured on the icon plate.
fn jelly_rim(body: [f32; 3], t: f32) -> [f32; 3] {
    // (t, lightness added, chroma times, hue turned in degrees)
    // (every 15° round Endorphin's round plate)
    const STOPS: [(f32, f32, f32, f32); 13] = [
        (0.0, 0.043, 0.85, -3.4),
        (0.022, 0.045, 0.85, -3.9),
        (0.072, 0.033, 0.94, -2.3),
        (0.150, 0.025, 1.04, -0.8),
        (0.253, 0.006, 1.11, 1.0),
        (0.372, -0.013, 1.15, 3.1),
        (0.500, -0.022, 1.14, 4.4),
        (0.628, -0.012, 1.12, 4.3),
        (0.747, 0.023, 1.10, 0.8),
        (0.850, 0.068, 1.10, -3.5),
        (0.928, 0.094, 1.09, -6.6),
        (0.978, 0.134, 1.07, -10.7),
        (1.0, 0.149, 1.05, -12.3),
    ];
    let mut s = STOPS[0];
    for w in STOPS.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t >= a.0 {
            let k = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            s = (t, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k, a.3 + (b.3 - a.3) * k);
        }
    }
    let [l, ch, hue] = oklch(body);
    from_oklch([l + s.1, ch * s.2, hue + s.3.to_radians()])
}

/// sRGB to OKLCH (lightness, chroma, hue in radians).
fn oklch(c: [f32; 3]) -> [f32; 3] {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let [r, g, b] = c.map(lin);
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let lab = [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s];
    [lab[0], lab[1].hypot(lab[2]), lab[2].atan2(lab[1])]
}

/// OKLCH to sRGB, each channel clamped.
fn from_oklch([l, ch, hue]: [f32; 3]) -> [f32; 3] {
    let (a, b) = (ch * hue.cos(), ch * hue.sin());
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let lin = [4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_, -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_, -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_];
    lin.map(|v| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    })
}
/// Jelly lying in a groove (the filled part of a slider): no shadow, the body only.
pub(crate) fn jelly_flat(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, c: [f32; 3], alpha: f32) {
    ui.fill(r, radius, c, alpha);
}

/// Clay raised from the surface: a light edge up and to the left, a dark one down and to the right.
fn raised(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, plate: [f32; 3], wash: f32, scale: f32) {
    let dark = ui.dark;
    let k = (r[3] / 22.0).clamp(0.6, 1.4) * scale;
    shadow(ui, r, radius, 1.6 * k, 2.2 * k, 3.5 * k, shade(dark), if dark { 0.60 } else { 0.30 });
    ui.fill([r[0] - 1.4 * k, r[1] - 1.4 * k, r[2], r[3]], radius, WHITE, if dark { 0.13 } else { 0.95 });
    let lift = 0.02 * wash;
    ui.grad(r, radius, mix(plate, WHITE, 0.07 + lift), mix(plate, BLACK, 0.06 - lift), 1.0);
}

/// A push button's body (`hov` 0..1 eased): neutral, or the accent when `primary`.
pub(crate) fn button(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, primary: bool, hov: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    let accent = ui.accent;
    match ui.controls.kind {
        ControlKind::Glass => {
            if primary {
                glass_tinted(ui, r, radius, accent, hov, 1.0, 1.0);
            } else {
                glass_neutral(ui, r, radius, hov, if dark { 0.75 } else { 0.62 }, 0.55);
            }
        }
        ControlKind::Frost => {
            if primary {
                shadow(ui, r, radius, 0.0, 2.0, 7.0, mix(accent, BLACK, 0.55), 0.30 + 0.10 * hov);
                ui.fill(r, radius, mix(accent, WHITE, 0.10 * hov), 1.0);
            } else {
                shadow(ui, r, radius, 0.0, 2.0, 8.0, shade(dark), (if dark { 0.30 } else { 0.10 }) * (1.0 + 0.5 * hov));
                // a hairline (the plate a little smaller on top of a pale edge), then the plate
                ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.16 } else { 0.10 });
                ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.30, 0.31, 0.36] } else { WHITE }, if dark { 0.80 } else { 0.78 + 0.12 * hov });
            }
        }
        ControlKind::Soft => {
            if primary {
                raised(ui, r, radius, accent, hov, 0.9);
            } else {
                raised(ui, r, radius, clay(dark), hov, 0.9);
            }
        }
        ControlKind::Pearl => {
            if primary {
                // the accent with a little light on top, and its own soft shadow
                shadow(ui, r, radius, 0.0, 2.0, 7.0, mix(accent, BLACK, 0.55), 0.30 + 0.10 * hov);
                ui.grad(r, radius, mix(accent, WHITE, 0.14 + 0.06 * hov), mix(accent, BLACK, 0.05), 1.0);
                if r[3] >= 16.0 {
                    ui.fill([r[0] + radius * 0.7, r[1] + 0.5, (r[2] - radius * 1.4).max(0.0), ui.dev_px(1.0)], 0.5, WHITE, 0.40);
                }
            } else {
                pearl(ui, r, radius, hov);
            }
        }
        // (a neutral button in the dark is dark jelly: its label is light)
        ControlKind::Jelly => jelly(ui, r, radius, if primary { accent } else if dark { [0.29, 0.30, 0.36] } else { jelly_white(false) }, hov),
        // Mono: solid accent, or a pale plate
        _ => mono_button(ui, r, radius, primary, hov, accent),
    }
}

/// A text field's box (`lit` when the pointer is on it or it is being typed in).
pub(crate) fn field(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, lit: bool) {
    let (dark, ink) = (ui.dark, ui.ink);
    let k = if lit { 1.0 } else { 0.0 };
    match ui.controls.kind {
        ControlKind::Glass => {
            ui.fill(r, radius, if dark { WHITE } else { ink }, (if dark { 0.10 } else { 0.065 }) + 0.03 * k);
            let lip = ui.dev_px(1.0);
            ui.fill([r[0] + radius * 0.6, r[1], (r[2] - radius * 1.2).max(0.0), lip * 1.5], lip, ink, if dark { 0.0 } else { 0.09 });
            ui.fill([r[0] + radius * 0.6, r[1] + r[3] - lip, (r[2] - radius * 1.2).max(0.0), lip], lip * 0.5, WHITE, if dark { 0.14 } else { 0.75 });
        }
        ControlKind::Frost => {
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.16 } else { 0.10 });
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.24, 0.25, 0.30] } else { WHITE }, if dark { 0.85 } else { 0.72 + 0.16 * k });
        }
        ControlKind::Soft => {
            ui.fill([r[0], r[1] + 1.0, r[2], r[3]], radius, WHITE, if dark { 0.08 } else { 0.85 });
            ui.grad(r, radius, if dark { [0.13, 0.14, 0.18] } else { [0.82, 0.84, 0.90] }, if dark { [0.22, 0.24, 0.29] } else { [0.91, 0.92, 0.96] }, 1.0);
        }
        ControlKind::Pearl => {
            // a pale well with a white pearl-coloured floor; lighter when the pointer is on it
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.14 } else { 0.09 });
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.20, 0.21, 0.26] } else { WHITE }, if dark { 0.86 } else { 0.80 + 0.12 * k });
        }
        ControlKind::Jelly => {
            // a flat pale well with jelly's chromatic rim; a little lighter while the pointer is on it
            let _ = ink;
            jelly_well(ui, r, radius, if dark { [0.17 + 0.03 * k, 0.18 + 0.03 * k, 0.22 + 0.03 * k] } else { [0.95 + 0.04 * k, 0.955 + 0.04 * k, 0.97 + 0.03 * k] }, k);
        }
        _ => mono_field(ui, r, radius, k),
    }
}

/// A card (a group of settings): the box the rows sit in.
pub(crate) fn card(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    let (dark, ink) = (ui.dark, ui.ink);
    match ui.controls.kind {
        ControlKind::Glass => {
            shadow(ui, r, radius, 0.0, 2.0, 10.0, shade(dark), if dark { 0.30 } else { 0.09 });
            ui.fill(r, radius, if dark { [0.80, 0.86, 1.0] } else { WHITE }, if dark { 0.22 } else { 0.85 });
            ui.grad(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.34, 0.37, 0.46] } else { [1.0, 1.0, 1.0] }, if dark { [0.17, 0.19, 0.25] } else { [0.90, 0.93, 0.98] }, if dark { 0.55 } else { 0.62 });
        }
        ControlKind::Frost => {
            shadow(ui, r, radius, 0.0, 3.0, 12.0, shade(dark), if dark { 0.28 } else { 0.09 });
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.14 } else { 0.08 });
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.18, 0.19, 0.23] } else { WHITE }, if dark { 0.80 } else { 0.70 });
        }
        ControlKind::Soft => {
            let k = 1.2;
            shadow(ui, r, radius, 3.0 * k, 4.0 * k, 9.0 * k, shade(dark), if dark { 0.55 } else { 0.22 });
            ui.fill([r[0] - 2.0 * k, r[1] - 2.0 * k, r[2], r[3]], radius, WHITE, if dark { 0.10 } else { 0.85 });
            ui.fill(r, radius, clay(dark), 1.0);
        }
        ControlKind::Pearl => {
            // white, rounder than the others, with a faint edge and a wide soft shadow
            let radius = radius * 1.4;
            shadow(ui, r, radius, 0.0, 3.0, 12.0, shade(dark), if dark { 0.28 } else { 0.08 });
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.13 } else { 0.07 });
            ui.fill(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.17, 0.18, 0.22] } else { WHITE }, if dark { 0.80 } else { 0.78 });
        }
        ControlKind::Mono => mono_card(ui, r, radius),
        ControlKind::Jelly => {
            shadow(ui, r, radius, 0.0, 3.0, 12.0, shade(dark), if dark { 0.30 } else { 0.08 });
            ui.fill(r, radius, if dark { WHITE } else { ink }, if dark { 0.12 } else { 0.06 });
            ui.grad(inset(r, ui.dev_px(1.0)), (radius - 1.0).max(0.0), if dark { [0.19, 0.20, 0.25] } else { WHITE }, if dark { [0.16, 0.17, 0.21] } else { [0.975, 0.98, 0.99] }, 1.0);
        }
        _ => ui.fill(r, radius, ink, 0.05),
    }
}
