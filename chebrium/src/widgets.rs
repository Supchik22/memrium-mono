//! Widgets the programs used to draw each by hand, gathered in one place so they look and behave the same everywhere:
//!
//! * [`scroll_area`] / [`Scrolled`] and [`scrollbar`]: a list or page that scrolls with the wheel or the touchpad, glides,
//!   and shows a thin bar with a thumb that can be dragged (hidden when everything fits).
//! * [`list_row`]: the background of a row in a list: the accent under a selected row, a soft wash under the pointer.
//! * [`round_button`] with [`Round`]: a round icon button with a hover wash (toolbars, the controls over a picture).
//! * [`fit`] / [`fit_start`]: text cut short with an ellipsis so it fits a width.
//! * [`facts_panel`]: a glass card of name / value lines (a photo's or a film's details).
//!
//! Like the rest of [`crate::ui`] these are immediate mode: state stays in the program (a scroll offset is an `f32`
//! it keeps), the widgets only remember small things for their motion, keyed by where they are.

use crate::draw::Align;
use crate::ui::{inside, texture, Cursor, Ui};
use std::ops::Range;

// ------------------------------------------------------------------------------------------------------------ text

/// `text`, cut short with an ellipsis at the end so it is no wider than `max` (shown as it is, not translated).
pub fn fit(ui: &mut Ui<'_>, text: &str, size: f32, bold: bool, max: f32) -> String {
    if ui.measure_raw(text, size, bold) <= max {
        return text.to_string();
    }
    let mut s = text.to_string();
    while !s.is_empty() && ui.measure_raw(&format!("{s}…"), size, bold) > max {
        s.pop();
    }
    format!("{s}…")
}

/// Like [`fit`], with the ellipsis at the start: for paths, where the end is what tells them apart.
pub fn fit_start(ui: &mut Ui<'_>, text: &str, size: f32, bold: bool, max: f32) -> String {
    if ui.measure_raw(text, size, bold) <= max {
        return text.to_string();
    }
    let mut s = text.to_string();
    while !s.is_empty() && ui.measure_raw(&format!("…{s}"), size, bold) > max {
        s.remove(0);
    }
    format!("…{s}")
}

// ------------------------------------------------------------------------------------------------- round buttons

/// How a [`round_button`] looks. Start from [`Round::ink`] (on the program's own surface) or [`Round::light`] (white,
/// over a picture or a film) and change what differs.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    /// the circle's width
    pub d: f32,
    /// the glyph's size
    pub glyph: f32,
    /// the glyph's and the hover wash's colour; `None` = the theme's ink
    pub colour: Option<[f32; 3]>,
    /// how strong the wash under the pointer is
    pub wash: f32,
    /// the whole button fades with this (controls that hide when the pointer rests); below 0.3 it takes no presses
    pub alpha: f32,
    /// a disabled button is dimmed and takes no presses
    pub enabled: bool,
    /// a button that stands for something switched on sits on the accent
    pub on: bool,
}

impl Round {
    /// A button on the program's surface, in the theme's ink.
    pub fn ink(d: f32) -> Round {
        Round { d, glyph: (d * 0.56).round(), colour: None, wash: 0.10, alpha: 1.0, enabled: true, on: false }
    }

    /// A white button for over a picture or a film.
    pub fn light(d: f32) -> Round {
        Round { colour: Some([1.0; 3]), wash: 0.15, ..Round::ink(d) }
    }

    pub fn glyph(self, size: f32) -> Round {
        Round { glyph: size, ..self }
    }

    pub fn alpha(self, alpha: f32) -> Round {
        Round { alpha, ..self }
    }

    pub fn enabled(self, enabled: bool) -> Round {
        Round { enabled, ..self }
    }

    pub fn on(self, on: bool) -> Round {
        Round { on, ..self }
    }
}

/// A round icon button centred on (`cx`, `cy`): a wash eases in under the pointer, `on` puts it on the accent. Returns
/// true when it was pressed.
pub fn round_button(ui: &mut Ui<'_>, cx: f32, cy: f32, icon: &str, look: Round) -> bool {
    let d = look.d;
    let r = [cx - d / 2.0, cy - d / 2.0, d, d];
    let live = look.enabled && look.alpha > 0.3;
    let hov = live && ui.hit(r);
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    let key = ui.id() * 64;
    let wash = ui.ease(key, if hov { 1.0 } else { 0.0 }, 22.0);
    let colour = look.colour.unwrap_or(ui.ink);
    if look.on {
        on_plate(ui, r, d / 2.0, 0.32, look.alpha);
    }
    if wash > 0.004 {
        ui.fill(r, d / 2.0, colour, look.wash * wash * look.alpha);
    }
    let glyph_a = if look.enabled { (0.85 + 0.15 * wash) * look.alpha } else { 0.28 * look.alpha };
    ui.glyph(cx, cy, look.glyph, icon, colour, glyph_a);
    ui.click && hov
}

// ------------------------------------------------------------------------------------------- on and chosen plates

/// The plate under something that is switched on (a toolbar button, a mode, a chosen tile) that keeps its ink label: a
/// wash of the accent `strength` strong, or pale accent jelly in the `Jelly` texture. Fades with `alpha`.
pub fn on_plate(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, strength: f32, alpha: f32) {
    if ui.is_jelly() {
        let c = texture::jelly_pale(ui.dark, ui.accent, if ui.dark { 0.5 } else { 0.62 });
        texture::jelly_or_fill(ui, r, radius, c, 0.0, alpha);
    } else {
        ui.fill(r, radius, ui.accent, strength * alpha);
    }
}

/// The solid bar under the chosen row whose label turns white on it (a menu's highlight, a list's gliding selection), in
/// `colour` (the accent, or red for a destructive entry): jelly in the `Jelly` texture. Fades with `alpha`.
pub fn selection_bar(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, colour: [f32; 3], alpha: f32) {
    if ui.is_jelly() {
        texture::jelly_or_fill(ui, r, radius, colour, 0.0, alpha);
    } else {
        ui.fill(r, radius, colour, 0.92 * alpha);
    }
}

// ------------------------------------------------------------------------------------------------------ seek bars

/// What a [`seek_bar`] saw this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seek {
    /// the pointer is on the bar (or near it)
    pub hover: bool,
    /// the bar is pressed and being dragged; `value` follows the pointer. The frame it turns false is the release.
    pub dragging: bool,
    /// where the pointer is along the bar, 0..1 (for a tip with the time under it)
    pub at: f32,
}

/// A thin bar for over a picture or a film: a seek line, a volume. A light rail, `fill` (the accent when `None`) up to
/// `value` (0..1), and a round knob that grows in, with the rail, while the pointer is on it. A press anywhere on it
/// starts a drag and `value` follows the pointer. Everything fades with `alpha`, and below 0.3 it takes no presses
/// (controls that hide while a film plays). `ui.slider_bare` is the same thing with the desktop's groove and knob, for
/// a program's own surface.
pub fn seek_bar(ui: &mut Ui<'_>, r: [f32; 4], value: &mut f32, alpha: f32, fill: Option<[f32; 3]>) -> Seek {
    let key = key_of(r) ^ 0x0200_0000_0000_0000;
    let cy = r[1] + r[3] / 2.0;
    let hot = [r[0] - 8.0, cy - 14.0, r[2] + 16.0, 28.0];
    let hover = alpha > 0.3 && ui.hit(hot);
    let dragging = if alpha > 0.3 { ui.grab(key, hot) } else { ui.grabbed(key) };
    let at = ((ui.mouse[0] - r[0]) / r[2].max(1.0)).clamp(0.0, 1.0);
    if hover || dragging {
        ui.want_cursor(Cursor::Pointer);
    }
    if dragging && (at - *value).abs() > 1e-4 {
        *value = at;
        ui.changed = true;
    }
    let grown = ui.ease(key + 1, if hover || dragging { 1.0 } else { 0.0 }, 18.0);
    let h = r[3] + 4.0 * grown;
    let y = cy - h / 2.0;
    ui.fill([r[0], y, r[2], h], h / 2.0, [1.0; 3], 0.24 * alpha);
    let fw = (r[2] * value.clamp(0.0, 1.0)).max(0.0);
    // jelly while the bar shows whole; over a film, fading with the other controls, it is flat
    let jelly = ui.is_jelly() && alpha >= 0.98;
    if fw > 0.5 {
        if jelly {
            texture::jelly_flat(ui, [r[0], y, fw, h], h / 2.0, fill.unwrap_or(ui.accent), 1.0);
        } else {
            ui.fill([r[0], y, fw, h], h / 2.0, fill.unwrap_or(ui.accent), 0.98 * alpha);
        }
    }
    if grown > 0.05 {
        let d = r[3] * 2.0 + 2.0;
        let kx = r[0] + fw;
        if jelly {
            // the jelly knob swells in instead of fading in
            let s = d * (0.45 + 0.55 * grown);
            texture::jelly(ui, [kx - s / 2.0, cy - s / 2.0, s, s], s / 2.0, texture::jelly_white(ui.dark), 0.0);
        } else {
            ui.fill([kx - d / 2.0, cy - d / 2.0, d, d], d / 2.0, [1.0; 3], grown * alpha);
        }
    }
    Seek { hover, dragging, at }
}

/// A hairline across `r` (its height is the line): a divider between a header and a list, or two groups. The same faint
/// ink in every program, a little stronger in the dark.
pub fn hline(ui: &mut Ui<'_>, r: [f32; 4]) {
    let (ink, a) = (ui.ink, if ui.dark { 0.12 } else { 0.085 });
    ui.fill(r, 0.0, ink, a);
}

/// A pale well behind a group of controls (a toolbar pill, a search box): in the `Jelly` texture a flat well with jelly's
/// chromatic rim, in the others a faint wash of ink.
pub fn well(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    if ui.controls.kind == crate::style::ControlKind::Jelly {
        let body = if ui.dark { [0.17, 0.18, 0.22] } else { [0.95, 0.955, 0.97] };
        crate::ui::texture::jelly_well(ui, r, radius, body, 0.0);
    } else {
        let ink = ui.ink;
        ui.fill(r, radius, ink, 0.065);
    }
}

/// A round button of coloured jelly, the material of the `Jelly` texture (the plates of the Memrium icons), `d` across and
/// centred on (`cx`, `cy`), in `colour` (the accent when `None`), with a white `icon` on it (none when ""): it swells a little under the
/// pointer and gives when pressed, whatever texture the other controls have. The main button of a program (play, record,
/// call). Fades with `alpha`; below 0.3 it takes no presses. True when it was pressed.
pub fn jelly_button(ui: &mut Ui<'_>, cx: f32, cy: f32, d: f32, icon: &str, colour: Option<[f32; 3]>, alpha: f32) -> bool {
    let r = [cx - d / 2.0, cy - d / 2.0, d, d];
    let hov = alpha > 0.3 && ui.hit(r);
    let pressed = hov && ui.held;
    let key = key_of(r) ^ 0x0400_0000_0000_0000;
    let k = ui.ease(key, if pressed { 0.90 } else if hov { 1.06 } else { 1.0 }, 16.0);
    let wash = ui.ease(key + 1, if hov { 1.0 } else { 0.0 }, 14.0);
    let s = d * k;
    let body = [cx - s / 2.0, cy - s / 2.0, s, s];
    let c = colour.unwrap_or(ui.accent);
    if alpha >= 0.99 {
        crate::ui::texture::jelly(ui, body, s / 2.0, c, wash);
    } else {
        // (the jelly is drawn opaque: fading, it is a plain disc)
        ui.fill(body, s / 2.0, c, alpha);
    }
    let g = d * 0.44 * k;
    // a play triangle looks centred a little right of the middle
    let nudge = if icon == "play" { g * 0.08 } else { 0.0 };
    if !icon.is_empty() {
        ui.glyph(cx + nudge, cy, g, icon, [1.0; 3], alpha);
    }
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    hov && ui.click
}

/// A seek line whose played part is a wave, like a phone's media player: while `playing` the wave stands up and runs
/// along, paused it lies down into a straight line. The rest of the line is a thin rail in `rail` (white over a film,
/// the ink on a program's surface); the end of the played part is a short upright pill that grows under the pointer.
/// Presses and drags as [`seek_bar`].
pub fn wave_bar(ui: &mut Ui<'_>, r: [f32; 4], value: &mut f32, alpha: f32, fill: Option<[f32; 3]>, rail: [f32; 3], playing: bool) -> Seek {
    wave_bar_with(ui, r, value, alpha, fill, rail, playing, false)
}

/// [`wave_bar`] for a bar over a picture: the wave has a white halo, so it stays apart from a picture of its own
/// colour (a cover's colour over a video that has that cover's colours).
pub fn wave_bar_over_picture(ui: &mut Ui<'_>, r: [f32; 4], value: &mut f32, alpha: f32, fill: Option<[f32; 3]>, rail: [f32; 3], playing: bool) -> Seek {
    wave_bar_with(ui, r, value, alpha, fill, rail, playing, true)
}

#[allow(clippy::too_many_arguments)]
fn wave_bar_with(ui: &mut Ui<'_>, r: [f32; 4], value: &mut f32, alpha: f32, fill: Option<[f32; 3]>, rail: [f32; 3], playing: bool, halo: bool) -> Seek {
    let key = key_of(r) ^ 0x0300_0000_0000_0000;
    let cy = r[1] + r[3] / 2.0;
    let hot = [r[0] - 8.0, cy - 14.0, r[2] + 16.0, 28.0];
    let hover = alpha > 0.3 && ui.hit(hot);
    let dragging = if alpha > 0.3 { ui.grab(key, hot) } else { ui.grabbed(key) };
    let at = ((ui.mouse[0] - r[0]) / r[2].max(1.0)).clamp(0.0, 1.0);
    if hover || dragging {
        ui.want_cursor(Cursor::Pointer);
    }
    if dragging && (at - *value).abs() > 1e-4 {
        *value = at;
        ui.changed = true;
    }
    let colour = fill.unwrap_or(ui.accent);
    let grown = ui.ease(key + 1, if hover || dragging { 1.0 } else { 0.0 }, 18.0);
    // the wave lies down while held, so the place under the pointer is easy to see
    let rise = ui.ease(key + 2, if playing && !dragging { 1.0 } else { 0.0 }, 5.0);
    let dt = ui.dt();
    let phase = ui.keep(key + 3, 0.0, |p| if rise > 0.001 { (p + dt * 5.0 * rise) % std::f32::consts::TAU } else { p });
    if rise > 0.001 {
        ui.keep_moving();
    }
    let thick = r[3].clamp(2.0, 4.0);
    let fw = (r[2] * value.clamp(0.0, 1.0)).max(0.0);
    let kx = r[0] + fw;
    let gap = 4.0;
    // the rest: a thin straight rail
    if r[2] - fw - gap > 0.5 {
        ui.fill([kx + gap, cy - thick / 2.0, r[2] - fw - gap, thick], thick / 2.0, rail, 0.26 * alpha);
    }
    // the played part: a line of round dots close enough to be one stroke
    let amp = r[3].max(4.0) * 0.9 * rise;
    let length = 24.0;
    let end = (fw - gap).max(0.0);
    let line_y = |x: f32| {
        // calm at both ends, so the wave leaves the start and meets the knob on the line
        let taper = (x / 10.0).min((end - x) / 10.0).clamp(0.0, 1.0);
        cy + amp * taper * (x * std::f32::consts::TAU / length - phase).sin()
    };
    if halo {
        // a few wide white dots under the line (not as many as the line itself: a picture is already a lot to draw)
        let size = thick + 5.0;
        let mut x = 0.0;
        while x <= end {
            ui.fill([r[0] + x - size / 2.0, line_y(x) - size / 2.0, size, size], size / 2.0, [1.0; 3], 0.70 * alpha);
            x += 6.0;
        }
    }
    let mut x = 0.0;
    while x <= end {
        let y = line_y(x);
        ui.fill([r[0] + x - thick / 2.0, y - thick / 2.0, thick, thick], thick / 2.0, colour, 0.98 * alpha);
        x += thick * 0.4;
    }
    // the knob: an upright pill
    let kh = r[3].max(4.0) * 3.2 + 6.0 * grown;
    let kw = thick + 1.5 * grown;
    if halo {
        ui.fill([kx - kw / 2.0 - 2.5, cy - kh / 2.0 - 2.5, kw + 5.0, kh + 5.0], kw / 2.0 + 2.5, [1.0; 3], 0.70 * alpha);
    }
    ui.fill([kx - kw / 2.0, cy - kh / 2.0, kw, kh], kw / 2.0, colour, alpha);
    Seek { hover, dragging, at }
}

// ----------------------------------------------------------------------------------------------------- list rows

/// The background of a row in a list: the accent under a selected row, and a wash that eases in under the pointer.
/// `key` is the row's own (an index or an id with some high bits, so it does not clash with other eased values);
/// `hovered` is whether the pointer is on it (for a row in a [`scroll_area`], ask [`Scrolled::hit`]).
pub fn list_row(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, key: u64, hovered: bool, selected: bool) {
    let wash = ui.ease(key, if hovered { 1.0 } else { 0.0 }, 22.0);
    if let Some(s) = ui.style_rules() {
        let (c, a) = ui.style_colour(if selected { &s.row_selected } else { &s.row_hover });
        let a = a * if selected { 1.0 } else { wash };
        if a > 0.001 {
            ui.fill(r, radius, c, a);
        }
    } else if selected && ui.is_jelly() {
        // pale accent jelly: the row's text stays in ink
        let c = texture::jelly_pale(ui.dark, ui.accent, if ui.dark { 0.55 } else { 0.68 });
        texture::jelly(ui, r, radius, c, wash);
    } else if selected {
        ui.fill(r, radius, ui.accent, 0.28);
    } else if wash > 0.01 {
        ui.fill(r, radius, ui.ink, 0.07 * wash);
    }
}

// ----------------------------------------------------------------------------------------------------- facts panel

/// A glass card at (`x`, `y`), `w` wide, with one line per (name, value): the names (translated) in a faint column,
/// the values as they are, cut short to fit; a value that is a path (starts with '/') loses its start, not its end.
/// Returns the card's height.
pub fn facts_panel(ui: &mut Ui<'_>, x: f32, y: f32, w: f32, lines: &[(&str, String)]) -> f32 {
    let h = 26.0 + lines.len() as f32 * 24.0;
    ui.glass([x, y, w, h], 14.0, 1.15);
    let ink = ui.ink;
    for (i, (k, v)) in lines.iter().enumerate() {
        let ly = y + 26.0 + i as f32 * 24.0;
        ui.text(x + 16.0, ly, k, 12.0, true, ink, 0.5, Align::Left);
        let v = if v.starts_with('/') { fit_start(ui, v, 12.0, false, w - 100.0) } else { fit(ui, v, 12.0, false, w - 100.0) };
        ui.text_raw(x + 88.0, ly, &v, 12.0, false, ink, 0.92, Align::Left);
    }
    h
}

// ------------------------------------------------------------------------------------------------------ scrolling

/// How wide the strip along a scroll area's right edge is where the bar lives (and takes presses).
pub const BAR_ZONE: f32 = 12.0;

/// The strip of `rect` where its scrollbar goes: along the right edge, a little in from the ends.
pub fn bar_track(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] + rect[2] - BAR_ZONE, rect[1] + 3.0, BAR_ZONE, (rect[3] - 6.0).max(0.0)]
}

/// Move `offset` the least so that the span `top..bottom` (content coordinates) is in a view `viewport` tall: the
/// keyboard's cursor row stays in sight.
pub fn reveal(offset: &mut f32, top: f32, bottom: f32, viewport: f32) {
    if top < *offset {
        *offset = top;
    } else if bottom > *offset + viewport {
        *offset = bottom - viewport;
    }
}

/// The keys a scroll area keeps its motion under: from where it is, so each area on a screen has its own, and high
/// enough not to meet the small numbers the widgets hand out.
fn key_of(r: [f32; 4]) -> u64 {
    0x5C40_0000_0000_0000 ^ ((r[0].round() as i64 as u64 & 0xF_FFFF) << 24) ^ ((r[1].round() as i64 as u64 & 0xF_FFFF) << 4)
}

/// The thumb's length and its distance from the top of a `track_h` tall track.
fn thumb(track_h: f32, content: f32, viewport: f32, offset: f32) -> (f32, f32) {
    let max = (content - viewport).max(0.0);
    let len = (track_h * viewport / content.max(1.0)).clamp(28.0f32.min(track_h), track_h);
    let pos = if max > 0.0 { (track_h - len) * (offset / max).clamp(0.0, 1.0) } else { 0.0 };
    (len, pos)
}

/// The pointer on the bar: a press on the thumb drags it from where it was taken, a press beside it brings the thumb's
/// middle under the pointer and drags from there. A press on the bar is used up, so the content under it does not
/// take it. Returns (pointer on the bar, being dragged).
fn bar_input(ui: &mut Ui<'_>, key: u64, track: [f32; 4], content: f32, viewport: f32, offset: &mut f32) -> (bool, bool) {
    let max = (content - viewport).max(0.0);
    if max <= 0.0 || track[3] <= 0.0 {
        return (false, false);
    }
    let hot = ui.hit(track);
    let (len, pos) = thumb(track[3], content, viewport, *offset);
    if ui.click && hot {
        let ty = track[1] + pos;
        let anchor = if ui.mouse[1] >= ty && ui.mouse[1] <= ty + len { ui.mouse[1] - ty } else { len / 2.0 };
        ui.snap(key + 2, anchor);
    }
    let dragging = ui.grab(key + 1, track);
    if ui.click && hot {
        ui.click = false;
        ui.double = false;
    }
    if dragging {
        let anchor = ui.recall(key + 2).unwrap_or(len / 2.0);
        let room = (track[3] - len).max(1.0);
        *offset = ((ui.mouse[1] - anchor - track[1]) / room).clamp(0.0, 1.0) * max;
    }
    (hot, dragging)
}

/// The bar itself: a thin rounded thumb that widens and darkens while the pointer is on it or drags it.
fn bar_draw(ui: &mut Ui<'_>, key: u64, track: [f32; 4], content: f32, viewport: f32, shown: f32, hot: bool, dragging: bool) {
    if content - viewport <= 0.5 || track[3] <= 0.0 {
        return;
    }
    let lift = ui.ease(key + 3, if hot || dragging { 1.0 } else { 0.0 }, 18.0);
    let (len, pos) = thumb(track[3], content, viewport, shown);
    let styled = ui.style_rules();
    let bw = styled.map_or(4.0, |s| s.scroll_width.clamp(2.0, BAR_ZONE - 5.0)) + 3.0 * lift;
    let x = track[0] + track[2] - 3.0 - bw;
    let ink = ui.ink;
    if lift > 0.01 {
        ui.fill([x, track[1], bw, track[3]], bw / 2.0, ink, 0.06 * lift);
    }
    let (colour, alpha) = styled.map_or((ink, 0.26), |s| ui.style_colour(&s.scroll_colour));
    ui.fill([x, track[1] + pos, bw, len], bw / 2.0, colour, (alpha + 0.22 * lift).min(1.0));
}

/// A scrollbar on its own, for a view that scrolls in its own way (a thread anchored at the bottom, a terminal's
/// history): `track` is the strip it lives in (see [`bar_track`]), `content` how tall everything is, `viewport` how
/// much of it shows, `offset` how far down the view is (0 = the top). Call it *before* drawing the content under the
/// strip so a press on the bar is not also taken by the content (or keep the content out of the strip). Returns
/// true while the thumb is dragged; `offset` is changed then.
pub fn scrollbar(ui: &mut Ui<'_>, track: [f32; 4], content: f32, viewport: f32, offset: &mut f32) -> bool {
    let key = key_of(track) ^ 0x0100_0000_0000_0000;
    let (hot, dragging) = bar_input(ui, key, track, content, viewport, offset);
    bar_draw(ui, key, track, content, viewport, *offset, hot, dragging);
    dragging
}

/// What a [`scroll_area`] shows this frame. Draw the content at [`Scrolled::y`] (or for the rows in
/// [`Scrolled::rows`]), then call [`Scrolled::end`].
#[must_use = "call `end` after the content: it closes the clip and draws the bar"]
pub struct Scrolled {
    /// the viewport
    pub rect: [f32; 4],
    /// how far down the content is shown this frame (it glides after the target the program keeps)
    pub offset: f32,
    /// the content's height and the furthest the offset goes
    pub content: f32,
    pub max: f32,
    key: u64,
    track: [f32; 4],
    bar_hot: bool,
    dragging: bool,
    /// the pointer as it was before `fence` hid it, put back by `end`
    fenced: Option<([f32; 2], bool, bool)>,
}

impl Scrolled {
    /// Make the widgets drawn inside deaf to a pointer that is outside the viewport or on the bar, until `end`: a
    /// settings page of sliders and switches that scrolls under a header must not take a press on the header. (A drag
    /// already going on keeps seeing the pointer, so a slider held while the pointer leaves the page does not jump.)
    pub fn fence(mut self, ui: &mut Ui<'_>) -> Scrolled {
        let away = !inside(ui.mouse, self.rect) || self.bar_hot || self.dragging;
        if away && self.fenced.is_none() {
            self.fenced = Some((ui.mouse, ui.click, ui.double));
            if !ui.held {
                ui.mouse = [-1000.0; 2];
            }
            ui.click = false;
            ui.double = false;
        }
        self
    }

    /// Where content `y` (0 = the top of the content) is on the screen.
    pub fn y(&self, content_y: f32) -> f32 {
        self.rect[1] - self.offset + content_y
    }

    /// The rows (of `n`, each `row_h` tall, from the top of the content) that are at least partly in view.
    pub fn rows(&self, row_h: f32, n: usize) -> Range<usize> {
        let first = ((self.offset / row_h).floor().max(0.0) as usize).min(n);
        let last = (((self.offset + self.rect[3]) / row_h).ceil() as usize + 1).min(n);
        first..last.max(first)
    }

    /// Is the pointer on `r`, inside the viewport and not on the bar? (What a row asks before it lights up.)
    pub fn hit(&self, ui: &Ui<'_>, r: [f32; 4]) -> bool {
        ui.hit(r) && inside(ui.mouse, self.rect) && !self.bar_hot && !self.dragging
    }

    /// Can the content move at all (is there more than fits)?
    pub fn scrolls(&self) -> bool {
        self.max > 0.0
    }

    /// Close the clip the area opened and draw its bar over the content.
    pub fn end(self, ui: &mut Ui<'_>) {
        ui.pop_clip();
        if let Some((mouse, click, double)) = self.fenced {
            ui.mouse = mouse;
            // a press on the bar stays used up
            ui.click = click && !self.bar_hot;
            ui.double = double && !self.bar_hot;
        }
        bar_draw(ui, self.key, self.track, self.content, self.rect[3], self.offset, self.bar_hot, self.dragging);
    }
}

/// A viewport `rect` over content `content` tall, scrolled `offset` down (the program keeps it; 0 = the top). Takes the
/// wheel and the touchpad while the pointer is over it, keeps `offset` in range, lets the shown offset glide after it,
/// takes presses on its bar, and clips what follows to `rect` until [`Scrolled::end`] (which draws the bar, hidden
/// when everything fits). The program may move `offset` itself (to the top for a new folder, [`reveal`] for the
/// keyboard) before the call.
///
/// ```ignore
/// let s = widgets::scroll_area(ui, list, n as f32 * ROW_H, &mut self.scroll);
/// for i in s.rows(ROW_H, n) {
///     let r = [list[0], s.y(i as f32 * ROW_H), list[2] - widgets::BAR_ZONE, ROW_H];
///     let hov = s.hit(ui, r);
///     widgets::list_row(ui, r, 8.0, 30_000 + i as u64, hov, i == self.selected);
///     ...
/// }
/// s.end(ui);
/// ```
pub fn scroll_area(ui: &mut Ui<'_>, rect: [f32; 4], content: f32, offset: &mut f32) -> Scrolled {
    let key = key_of(rect);
    let max = (content - rect[3]).max(0.0);
    // the wheel is used up only when it moved something, so an area around this one can still scroll when it fits
    if ui.scroll != 0.0 && max > 0.0 && ui.hit(rect) {
        *offset += ui.scroll;
        ui.scroll = 0.0;
    }
    *offset = offset.clamp(0.0, max);
    let track = bar_track(rect);
    let (bar_hot, dragging) = bar_input(ui, key, track, content, rect[3], offset);
    // a dragged thumb stays under the pointer, and so does a finger; the wheel and jumps glide
    let shown = if dragging || ui.touch {
        ui.snap(key, *offset);
        *offset
    } else {
        ui.ease(key, *offset, 18.0)
    };
    ui.push_clip(rect);
    Scrolled { rect, offset: shown, content, max, key, track, bar_hot, dragging, fenced: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Draw;
    use crate::style::Style;
    use crate::ui::State;

    /// A painter that draws nothing: these tests are about what the widgets do with the pointer.
    struct Blank;
    impl Draw for Blank {
        fn fill(&mut self, _: [f32; 4], _: f32, _: [f32; 3], _: f32) {}
        fn grad(&mut self, _: [f32; 4], _: f32, _: [f32; 3], _: [f32; 3], _: f32) {}
        fn glyph(&mut self, _: f32, _: f32, _: f32, _: &str, _: [f32; 3], _: f32) {}
        fn text(&mut self, _: f32, _: f32, _: &str, _: f32, _: bool, _: [f32; 3], _: f32, _: Align) {}
    }

    const LIST: [f32; 4] = [0.0, 0.0, 300.0, 200.0];

    /// One frame of a 1000 px tall list in a 200 px view; returns (shown offset, the click reached the content, the
    /// wheel was left over).
    fn frame(st: &mut State, offset: &mut f32, content: f32) -> (f32, bool, bool) {
        let mut d = Blank;
        let dt = st.begin_frame();
        let mut ui = Ui::new(&mut d, st, Style::default(), dt);
        let area = scroll_area(&mut ui, LIST, content, offset);
        let shown = area.offset;
        let clicked = ui.click && area.hit(&ui, LIST);
        let wheel_left = ui.scroll != 0.0;
        area.end(&mut ui);
        st.end_frame(false);
        (shown, clicked, wheel_left)
    }

    #[test]
    fn the_wheel_scrolls_within_range() {
        let mut st = State::default();
        let mut off = 0.0;
        st.pointer_move([100.0, 100.0]);
        st.pointer_scroll(120.0);
        let (_, _, left) = frame(&mut st, &mut off, 1000.0);
        assert_eq!(off, 120.0);
        assert!(!left, "the area used the wheel");
        st.pointer_scroll(5000.0);
        frame(&mut st, &mut off, 1000.0);
        assert_eq!(off, 800.0, "no further than the end");
        // content that fits: nothing moves and the wheel is left for whatever is around
        let mut off = 0.0;
        st.pointer_scroll(50.0);
        let (_, _, left) = frame(&mut st, &mut off, 150.0);
        assert_eq!(off, 0.0);
        assert!(left);
    }

    #[test]
    fn the_thumb_drags_and_its_press_is_not_the_contents() {
        let mut st = State::default();
        let mut off = 0.0;
        // the thumb is at the top of the track at the right edge; take it 10 px below its top
        let track = bar_track(LIST);
        let x = track[0] + track[2] - 5.0;
        let grab = [x, track[1] + 10.0];
        st.pointer_move(grab);
        st.pointer_down(grab);
        let (_, clicked, _) = frame(&mut st, &mut off, 1000.0);
        assert!(!clicked, "a press on the bar is the bar's");
        assert_eq!(off, 0.0, "taking the thumb does not move it");
        // drag it down by half the room it has: the view goes half way
        let (len, _) = thumb(track[3], 1000.0, 200.0, 0.0);
        let room = track[3] - len;
        st.pointer_move([x + 40.0, grab[1] + room / 2.0]);
        let (shown, _, _) = frame(&mut st, &mut off, 1000.0);
        assert!((off - 400.0).abs() < 0.5, "{off}");
        assert_eq!(shown, off, "a dragged thumb does not lag");
        st.pointer_up();
        frame(&mut st, &mut off, 1000.0);
        // a press on the content is the content's
        st.pointer_move([50.0, 50.0]);
        st.pointer_down([50.0, 50.0]);
        let (_, clicked, _) = frame(&mut st, &mut off, 1000.0);
        assert!(clicked);
        st.pointer_up();
    }

    #[test]
    fn a_press_beside_the_thumb_jumps_there() {
        let mut st = State::default();
        let mut off = 0.0;
        let track = bar_track(LIST);
        let p = [track[0] + 6.0, track[1] + track[3] - 2.0];
        st.pointer_move(p);
        st.pointer_down(p);
        frame(&mut st, &mut off, 1000.0);
        assert!((off - 800.0).abs() < 0.5, "pressed at the bottom: {off}");
    }

    #[test]
    fn a_seek_bar_follows_a_drag_and_lets_go() {
        let mut st = State::default();
        let r = [100.0, 50.0, 200.0, 6.0];
        let mut v = 0.1;
        let step = |st: &mut State, v: &mut f32, alpha: f32| {
            let mut d = Blank;
            let dt = st.begin_frame();
            let mut ui = Ui::new(&mut d, st, Style::default(), dt);
            let s = seek_bar(&mut ui, r, v, alpha, None);
            st.end_frame(false);
            s
        };
        st.pointer_move([150.0, 53.0]);
        st.pointer_down([150.0, 53.0]);
        let s = step(&mut st, &mut v, 1.0);
        assert!(s.dragging && (v - 0.25).abs() < 1e-3);
        st.pointer_move([400.0, 90.0]);
        let s = step(&mut st, &mut v, 1.0);
        assert!(s.dragging && v == 1.0, "past the end it stays at the end");
        st.pointer_up();
        let s = step(&mut st, &mut v, 1.0);
        assert!(!s.dragging);
        // hidden controls take no presses
        st.pointer_move([150.0, 53.0]);
        st.pointer_down([150.0, 53.0]);
        let s = step(&mut st, &mut v, 0.1);
        assert!(!s.dragging && v == 1.0);
    }
}

#[cfg(test)]
mod number_tests {
    use crate::draw::{Align, Draw};
    use crate::input::{Key, KeyMods};
    use crate::style::Style;
    use crate::ui::{State, Ui};

    struct Blank;
    impl Draw for Blank {
        fn fill(&mut self, _: [f32; 4], _: f32, _: [f32; 3], _: f32) {}
        fn grad(&mut self, _: [f32; 4], _: f32, _: [f32; 3], _: [f32; 3], _: f32) {}
        fn glyph(&mut self, _: f32, _: f32, _: f32, _: &str, _: [f32; 3], _: f32) {}
        fn text(&mut self, _: f32, _: f32, _: &str, _: f32, _: bool, _: [f32; 3], _: f32, _: Align) {}
    }

    const R: [f32; 4] = [10.0, 10.0, 80.0, 22.0];

    /// One frame of a scrub (or of a number field when `field`); returns whether the value changed.
    fn frame(st: &mut State, v: &mut f32, field: bool) -> bool {
        let mut d = Blank;
        let dt = st.begin_frame();
        let mut ui = Ui::new(&mut d, st, Style::default(), dt);
        let changed = if field { ui.number_field(R, "n", v, 0.0, 100.0, " px") } else { ui.scrub(R, v, 0.0, 100.0, "%") };
        let seen = ui.edit_seen;
        st.end_frame(seen);
        changed
    }

    fn typed(st: &mut State, s: &str) {
        for c in s.chars() {
            st.key(Key::Char(c), KeyMods::default());
        }
    }

    #[test]
    fn a_number_field_works_out_what_is_typed() {
        let mut st = State::default();
        let mut v = 3.0;
        frame(&mut st, &mut v, true);
        st.pointer_move([20.0, 20.0]);
        st.pointer_down([20.0, 20.0]);
        frame(&mut st, &mut v, true);
        st.pointer_up();
        st.begin_edit("n", "");
        typed(&mut st, "5+5");
        frame(&mut st, &mut v, true);
        assert_eq!(v, 3.0, "nothing changes while it is typed");
        st.key(Key::Enter, KeyMods::default());
        assert!(frame(&mut st, &mut v, true));
        assert_eq!(v, 10.0);
        // kept within the range, and nonsense leaves the value
        st.begin_edit("n", "");
        typed(&mut st, "50*3");
        st.key(Key::Enter, KeyMods::default());
        frame(&mut st, &mut v, true);
        assert_eq!(v, 100.0);
        st.begin_edit("n", "");
        typed(&mut st, "5/");
        st.key(Key::Enter, KeyMods::default());
        assert!(!frame(&mut st, &mut v, true));
        assert_eq!(v, 100.0);
    }

    #[test]
    fn a_click_on_a_scrub_that_does_not_drag_lets_a_number_be_typed() {
        let mut st = State::default();
        let mut v = 40.0;
        frame(&mut st, &mut v, false);
        st.pointer_move([30.0, 20.0]);
        frame(&mut st, &mut v, false);
        st.pointer_down([30.0, 20.0]);
        frame(&mut st, &mut v, false);
        st.pointer_up();
        frame(&mut st, &mut v, false);
        assert!(st.editing(), "the release made it a field");
        typed(&mut st, "5/8*100");
        st.key(Key::Enter, KeyMods::default());
        assert!(frame(&mut st, &mut v, false));
        assert!((v - 62.5).abs() < 1e-4, "{v}");
        assert!(!st.editing());
    }
}
