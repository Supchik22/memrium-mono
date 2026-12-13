//! The General, Appearance and Keyboard pages of Settings.

use super::*;
use crate::theme::{ControlFlavour, ControlLook, ControlSwitch, ScrollClick, ScrollShow, SidebarSize};
use chebrium::ui::Cursor;

#[path = "settings_cursor.rs"]
mod shape_editor;

/// Which shape preset the roundness and the corner smoothing amount to: 0 pill, 1 squircle, 2 rounded square, 3 square.
fn control_shape(round: f32, smoothing: f32) -> usize {
    if round >= 0.95 {
        0
    } else if round >= 0.35 && smoothing >= 0.7 {
        1
    } else if round >= 0.35 {
        2
    } else {
        3
    }
}

/// The (roundness, corner smoothing) of a shape preset; the pill and the square keep the smoothing they had.
fn shape_values(shape: usize, smoothing: f32) -> (f32, f32) {
    match shape {
        0 => (1.0, smoothing),
        1 => (0.55, 1.0),
        2 => (0.55, 0.0),
        _ => (0.0, smoothing),
    }
}

fn group(ui: &mut Ui, r: [f32; 4]) {
    ui.card(r, 12.0);
}

fn separator(ui: &mut Ui, x: f32, y: f32, w: f32) {
    ui.fill([x + 16.0, y, w - 32.0, 1.0], 0.0, ui.ink, 0.09);
}

/// `text` in the language in use, broken into lines of at most `room` px: between words, inside a word only where the
/// word alone is wider than that.
pub(super) fn wrapped(ui: &mut Ui, text: &str, size: f32, room: f32) -> Vec<String> {
    wrap_lines(&crate::i18n::tr(text), room, &mut |s| ui.measure_raw(s, size, false))
}

fn wrap_lines(text: &str, room: f32, width: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if width(&longer) <= room {
            line = longer;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for ch in word.chars() {
            line.push(ch);
            // (a single letter stays, however narrow the room is)
            if width(&line) > room && line.chars().count() > 1 {
                line.pop();
                lines.push(std::mem::take(&mut line));
                line.push(ch);
            }
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// The line pitch of wrapped text of `size`.
pub(super) fn line_pitch(size: f32) -> f32 {
    (size * 1.28).round()
}

/// Wrapped lines drawn centred on `cy` (text of one line sits where `Ui::row` puts it).
pub(super) fn lines_at(ui: &mut Ui, x: f32, cy: f32, lines: &[String], size: f32, alpha: f32) {
    let pitch = line_pitch(size);
    let first = cy + 4.5 - (lines.len() as f32 - 1.0) * pitch / 2.0;
    for (i, line) in lines.iter().enumerate() {
        ui.text_raw(x, first + i as f32 * pitch, line, size, false, ui.ink, alpha, Align::Left);
    }
}

/// How tall a row is whose label takes `lines` lines, and never less than `least`.
pub(super) fn row_height(lines: usize, size: f32, least: f32) -> f32 {
    (lines as f32 * line_pitch(size) + 8.0).max(least)
}

/// A label with a wide control after it: in one row when both fit, else the control goes under the label. Returns the
/// control's box and how much taller that made the row.
fn control_box(ui: &mut Ui, label: &str, x: f32, top: f32, cw: f32, want: f32) -> ([f32; 4], f32) {
    if ui.measure(label, 13.0, false) + 12.0 + want <= cw - 32.0 {
        ([x + cw - 16.0 - want, top + 12.0, want, 28.0], 0.0)
    } else {
        let w = (cw - 32.0).min(want);
        ([x + cw - 16.0 - w, top + 46.0, w, 28.0], 36.0)
    }
}

/// A round radio button with its label; true when it was clicked.
fn radio(ui: &mut Ui, x: f32, y: f32, w: f32, label: &str, on: bool) -> bool {
    let hot = ui.hit([x, y - 13.0, w, 26.0]);
    let key = ui.id() * 64;
    let t = ui.ease(key, if on { 1.0 } else { 0.0 }, 18.0);
    // the ring fills with the accent and the dot grows in (and shrinks out of the one that was left)
    ui.fill([x, y - 8.0, 16.0, 16.0], 8.0, ui.ink, (if hot { 0.30 } else { 0.20 }) * (1.0 - t));
    ui.fill([x + 1.5, y - 6.5, 13.0, 13.0], 6.5, if ui.dark { [0.189, 0.189, 0.189] } else { [1.0; 3] }, 1.0 - t);
    ui.fill([x, y - 8.0, 16.0, 16.0], 8.0, ui.accent, t);
    let dot = 6.0 * t;
    ui.fill([x + 8.0 - dot / 2.0, y - dot / 2.0, dot, dot], dot / 2.0, [1.0; 3], t);
    ui.text(x + 26.0, y + 4.5, label, 13.0, false, ui.ink, 0.92, Align::Left);
    ui.click && hot && !on
}

/// A tiny desktop: the wallpaper with a window in the light or dark style (or both halves, for Auto).
fn mode_card(ui: &mut Ui, r: [f32; 4], kind: u8, selected: bool) {
    if selected {
        ui.fill([r[0] - 3.0, r[1] - 3.0, r[2] + 6.0, r[3] + 6.0], 11.0, ui.accent, 1.0);
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 9.0, if ui.dark { [0.149, 0.149, 0.149] } else { [1.0; 3] }, 1.0);
    }
    ui.grad(r, 8.0, [0.36, 0.52, 0.96], [0.86, 0.42, 0.68], 1.0);
    let win = [r[0] + 10.0, r[1] + 16.0, r[2] - 20.0, r[3] - 16.0];
    let draw = |ui: &mut Ui, w: [f32; 4], dark: bool| {
        let (body, line) = if dark { ([0.161, 0.161, 0.161], [0.8; 3]) } else { ([0.97, 0.97, 1.0], [0.35; 3]) };
        ui.fill(w, 4.0, body, 1.0);
        ui.fill([w[0] + 5.0, w[1] + 6.0, w[2] * 0.5, 3.0], 1.5, line, 0.6);
        ui.fill([w[0] + 5.0, w[1] + 13.0, w[2] * 0.35, 3.0], 1.5, line, 0.35);
        for (i, c) in [[1.0, 0.37, 0.34], [1.0, 0.74, 0.18], [0.16, 0.78, 0.25]].iter().enumerate() {
            ui.fill([w[0] + w[2] - 20.0 + i as f32 * 6.0, w[1] + 4.0, 4.0, 4.0], 2.0, *c, 0.9);
        }
    };
    match kind {
        0 => draw(ui, win, false),
        1 => draw(ui, win, true),
        _ => {
            draw(ui, win, false);
            // the right half in the dark style
            let half = [win[0] + win[2] / 2.0, win[1], win[2] / 2.0, win[3]];
            ui.fill(half, 0.0, [0.14, 0.16, 0.23], 1.0);
            ui.fill([half[0] + 4.0, half[1] + 6.0, half[2] * 0.4, 3.0], 1.5, [0.8; 3], 0.6);
            ui.fill([half[0] + 4.0, half[1] + 13.0, half[2] * 0.3, 3.0], 1.5, [0.8; 3], 0.35);
        }
    }
}

/// A colour swatch that is a ring of hues (the "pick your own" button).
fn rainbow(ui: &mut Ui, cx: f32, cy: f32) {
    ui.fill([cx - 11.0, cy - 11.0, 22.0, 22.0], 11.0, [0.5; 3], 1.0);
    for i in 0..10 {
        let a = i as f32 / 10.0 * std::f32::consts::TAU;
        let c = theme::hsv_to_rgb(i as f32 / 10.0, 0.85, 1.0);
        ui.fill([cx + a.cos() * 6.0 - 5.0, cy + a.sin() * 6.0 - 5.0, 10.0, 10.0], 5.0, c, 1.0);
    }
    ui.fill([cx - 5.0, cy - 5.0, 10.0, 10.0], 5.0, [1.0; 3], 0.9);
}

pub(super) fn page_appearance(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, hsv: &mut Option<[f32; 3]>, open: &mut bool) {
    ui.text(x, y + 52.0, "Colours", 22.0, true, ui.ink, 0.97, Align::Left);
    let gy = y + 76.0;
    group(ui, [x, gy, cw, 370.0]);
    let (px, pw) = (x + 16.0, cw - 32.0);

    // ---- light / dark / auto
    ui.row(px, gy + 44.0, "Appearance");
    let current = if ctx.theme.auto_dark { 2 } else if ctx.theme.dark { 1 } else { 0 };
    for (i, name) in ["Light", "Dark", "Auto"].iter().enumerate() {
        let r = [x + cw - 16.0 - (3 - i) as f32 * 92.0 + 6.0, gy + 12.0, 80.0, 56.0];
        mode_card(ui, r, i as u8, current == i);
        ui.text(r[0] + r[2] / 2.0, r[1] + 76.0, name, 11.5, current == i, ui.ink, 0.9, Align::Center);
        if ui.click && ui.hit(r) && current != i {
            match i {
                0 => {
                    ctx.theme.auto_dark = false;
                    ctx.theme.dark = false;
                }
                1 => {
                    ctx.theme.auto_dark = false;
                    ctx.theme.dark = true;
                }
                _ => ctx.theme.auto_dark = true,
            }
            ui.changed = true;
        }
    }
    separator(ui, x, gy + 104.0, cw);

    // ---- accent colour
    let ay = gy + 104.0 + 34.0;
    ui.row(px, ay, "Accent colour");
    // (our own set: the blue, teal and pink the shell grew up with, and some less usual ones)
    let accents: [(&str, [f32; 3]); 8] = [
        ("Blue", [0.17, 0.47, 0.96]),
        ("Teal", [0.315, 0.633, 0.70]),
        ("Pink", [0.95, 0.30, 0.60]),
        ("Lilac", [0.64, 0.56, 0.95]),
        ("Coral", [1.0, 0.46, 0.36]),
        ("Lime", [0.62, 0.82, 0.25]),
        ("Sand", [0.86, 0.70, 0.42]),
        ("Slate", [0.45, 0.47, 0.52]),
    ];
    let slots = accents.len() + 1;
    let named = accents.iter().position(|(_, c)| (ctx.theme.accent[0] - c[0]).abs() < 0.01 && (ctx.theme.accent[1] - c[1]).abs() < 0.01 && (ctx.theme.accent[2] - c[2]).abs() < 0.01);
    let mut caption = String::from("Custom colour");
    for s in 0..slots {
        let cx = x + cw - 28.0 - (slots - 1 - s) as f32 * 32.0;
        let r = [cx - 12.0, ay - 12.0, 24.0, 24.0];
        let selected = if s == 0 { named.is_none() || *open } else { named == Some(s - 1) && !*open };
        // the ring around the chosen colour grows in, and shrinks away from the one that was left
        let key = ui.id() * 64;
        let t = ui.ease(key, if selected { 1.0 } else { 0.0 }, 16.0);
        if t > 0.01 {
            let grow = 3.0 * (0.4 + 0.6 * t);
            ui.fill([r[0] - grow, r[1] - grow, r[2] + 2.0 * grow, r[3] + 2.0 * grow], 12.0 + grow, ui.ink, 0.30 * t);
            let g2 = grow * 0.5;
            ui.fill([r[0] - g2, r[1] - g2, r[2] + 2.0 * g2, r[3] + 2.0 * g2], 12.0 + g2, if ui.dark { [0.189, 0.189, 0.189] } else { [1.0; 3] }, t);
        }
        if s == 0 {
            rainbow(ui, cx, ay);
        } else {
            ui.fill(r, 12.0, accents[s - 1].1, 1.0);
            if selected {
                caption = accents[s - 1].0.to_string();
            }
        }
        if ui.click && ui.hit(r) {
            if s == 0 {
                *open = !*open;
            } else {
                *open = false;
                ctx.theme.accent = accents[s - 1].1;
                ui.changed = true;
            }
        }
    }
    ui.text(x + cw - 28.0 - (slots as f32 - 1.0) * 16.0, ay + 34.0, &caption, 11.0, false, ui.ink, 0.6, Align::Center);
    separator(ui, x, gy + 104.0 + 74.0, cw);

    // ---- the colour of what destroys
    let dy = gy + 104.0 + 74.0 + 28.0;
    ui.row(px, dy, "Danger colour");
    let dangers: [[f32; 3]; 5] = [chebrium::style::DANGER, [0.80, 0.10, 0.20], [0.95, 0.24, 0.45], [0.93, 0.40, 0.08], [0.75, 0.22, 0.60]];
    for (s, c) in dangers.into_iter().enumerate() {
        let cx = x + cw - 28.0 - (dangers.len() - 1 - s) as f32 * 32.0;
        let r = [cx - 12.0, dy - 12.0, 24.0, 24.0];
        if (0..3).all(|i| (ctx.theme.ui.danger[i] - c[i]).abs() < 0.01) {
            ui.fill([r[0] - 3.0, r[1] - 3.0, r[2] + 6.0, r[3] + 6.0], 15.0, ui.ink, 0.30);
            ui.fill([r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0], 13.5, if ui.dark { [0.189; 3] } else { [1.0; 3] }, 1.0);
        }
        ui.fill(r, 12.0, c, 1.0);
        if ui.click && ui.hit(r) {
            ctx.theme.ui.danger = c;
            ui.changed = true;
        }
    }
    separator(ui, x, gy + 104.0 + 74.0 + 56.0, cw);

    // ---- the rest of the group
    let mut f = Form::new(px, gy + 104.0 + 74.0 + 56.0 + 24.0, pw, 46.0);
    f.pick(ui, "Sidebar icon size", &mut ctx.theme.ui.sidebar, &[(SidebarSize::Small, "Small"), (SidebarSize::Medium, "Medium"), (SidebarSize::Large, "Large")]);
    f.toggle(ui, "Allow wallpaper tinting in windows", &mut ctx.theme.ui.wall_tint);

    // ---- scroll bars (or, while it is open, the custom colour editor in their place)
    let sy = gy + 370.0 + 16.0;
    if *open {
        group(ui, [x, sy, cw, 190.0]);
        accent_custom(ui, ctx, hsv, px, sy + 30.0, pw);
        return;
    }
    group(ui, [x, sy, cw, 232.0]);
    ui.row(px, sy + 24.0, "Show scroll bars");
    for (i, (v, label)) in [(ScrollShow::Auto, "Automatically based on mouse or trackpad"), (ScrollShow::Scrolling, "When scrolling"), (ScrollShow::Always, "Always")].into_iter().enumerate() {
        if radio(ui, px, sy + 54.0 + i as f32 * 28.0, pw, label, ctx.theme.ui.scrollbars == v) {
            ctx.theme.ui.scrollbars = v;
            ui.changed = true;
        }
    }
    separator(ui, x, sy + 124.0, cw);
    ui.row(px, sy + 150.0, "Click in the scroll bar to");
    for (i, (v, label)) in [(ScrollClick::Page, "Jump to the next page"), (ScrollClick::Spot, "Jump to the spot that's clicked")].into_iter().enumerate() {
        if radio(ui, px, sy + 178.0 + i as f32 * 28.0, pw, label, ctx.theme.ui.scroll_click == v) {
            ctx.theme.ui.scroll_click = v;
            ui.changed = true;
        }
    }
}

/// How the controls look: the style file, or, without one, each part chosen by hand; then what other programs get.
pub(super) fn page_controls(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, gtk_note: &mut String) {
    ui.text(x, y + 52.0, "Controls", 22.0, true, ui.ink, 0.97, Align::Left);
    let (px, pw) = (x + 16.0, cw - 32.0);
    // ---- the style file: one chosen look for every program, and its measures to turn
    let top = y + 76.0;
    let cy = top + style_file(ui, ctx, x, top, cw) + 16.0;
    // with a style file the choices below would change nothing, so they are not offered
    let gy = if chebrium::stylesheet::active().is_some() {
        ui.text(px, cy + 6.0, "The style file sets the controls. Choose Off above to pick each part by hand.", 12.0, false, ui.ink, 0.55, Align::Left);
        cy + 26.0
    } else {
        let tall = 60.0 + (10 + chebrium::style::PARTS.len()) as f32 * 46.0 + 2.0 * 34.0 - 14.0;
        group(ui, [x, cy, cw, tall]);
        ui.section(px, cy + 26.0, "CONTROLS");
        let c = &mut ctx.theme.ui.controls;
        let mut f = Form::new(px, cy + 60.0, pw, 46.0);
        // a whole look in one go: the controls of Memrium Design (flat tonal fills, a handle slider, pill buttons, filled fields)
        let mut preset = 0u8;
        if f.pick(ui, "Preset", &mut preset, &[(0, "Custom"), (1, "Memrium Design"), (2, "Adwaita")]) && preset != 0 {
            *c = if preset == 2 { crate::theme::ControlStyle::adwaita() } else { crate::theme::ControlStyle::memrium_design() };
        }
        f.pick(ui, "Style", &mut c.look, &[(ControlLook::Keys, "Keys"), (ControlLook::Flat, "Flat"), (ControlLook::Mono, "Mono"), (ControlLook::Jelly, "Jelly")]);
        // the shape is a preset of the two sliders below and of the corner smoothing of the whole desktop: a squircle is a rounded square whose
        // corners bend in gradually (not a circle's arc)
        let corners = &mut ctx.theme.ui.corners;
        let mut shape = control_shape(c.round, *corners);
        if f.pick(ui, "Shape", &mut shape, &[(0, "Pill"), (1, "Squircle"), (2, "Rounded"), (3, "Square")]) {
            let (round, smooth) = shape_values(shape, *corners);
            c.round = round;
            *corners = smooth;
        }
        f.pick(ui, "Mono flavour", &mut c.flavour, &[(ControlFlavour::Plain, "Plain"), (ControlFlavour::Halo, "Halo"), (ControlFlavour::Edge, "Edge"), (ControlFlavour::Aurora, "Aurora"), (ControlFlavour::Line, "Line"), (ControlFlavour::Tint, "Tint")]);
        for (i, p) in chebrium::style::PARTS.iter().enumerate() {
            let looks: Vec<(u8, &str)> = p.2.iter().enumerate().map(|(k, l)| (k as u8, l.1)).collect();
            f.pick(ui, p.1, &mut c.parts[i], &looks);
        }
        f.pick(ui, "Switches", &mut c.switch, &[(ControlSwitch::Texture, "Texture"), (ControlSwitch::Classic, "Classic"), (ControlSwitch::Handle, "Handle"), (ControlSwitch::Ring, "Ring"), (ControlSwitch::Tick, "Tick"), (ControlSwitch::Drop, "Drop"), (ControlSwitch::Wave, "Wave"), (ControlSwitch::Comb, "Comb"), (ControlSwitch::Beads, "Beads"), (ControlSwitch::Orbit, "Arc"), (ControlSwitch::Ink, "Ink")]);
        f.slider(ui, "Depth", &mut c.depth, 0.0, 1.5, "");
        f.slider(ui, "Roundness", &mut c.round, 0.0, 1.0, "");
        f.slider(ui, "Thickness", &mut c.thickness, 0.0, 1.0, "");
        f.pick(ui, "Chosen segment", &mut c.accent_pick, &[(false, "Light"), (true, "Accent")]);
        f.toggle(ui, "Several accent colours", &mut c.multi);
        cy + tall + 16.0
    };
    group(ui, [x, gy, cw, 320.0]);
    ui.section(px, gy + 26.0, "GTK THEME");
    let mut f = Form::new(px, gy + 60.0, pw, 46.0);
    ui.row(px, f.y, "Take light or dark and the accent");
    if ui.button([x + cw - 16.0 - 176.0, f.y - 15.0, 176.0, 30.0], "Take from the GTK theme", false) {
        *gtk_note = match crate::gtk::read() {
            Some(look) => {
                crate::gtk::apply(ctx.theme, &look);
                ui.changed = true;
                format!("{}: {}{}", look.name, if look.dark { "dark" } else { "light" }, if look.accent.is_some() { ", accent set" } else { ", no accent in this theme" })
            }
            None => "No GTK theme found".to_string(),
        };
    }
    f.skip(f.pitch);
    f.toggle(ui, "Keep following it", &mut ctx.theme.ui.follow_gtk);
    if !gtk_note.is_empty() {
        ui.text_raw(px, f.y - 12.0, gtk_note, 11.5, false, ui.ink, 0.6, Align::Left);
    }
    separator(ui, x, f.y - 14.0, cw);
    ui.section(px, f.y + 12.0, "OTHER PROGRAMS");
    f.skip(30.0);
    f.toggle(ui, "Give them the shell's look", &mut ctx.theme.ui.style_apps);
    f.toggle(ui, "Window frame follows the program", &mut ctx.theme.window.adapt);
    // the icon theme they get: a click goes to the next installed one
    ui.row(px, f.y, "Icon theme");
    let themes = crate::apps::installed_icon_themes();
    let label = ctx.theme.ui.icon_theme.clone().unwrap_or_else(|| "Unchanged".to_string());
    if ui.button([x + cw - 16.0 - 176.0, f.y - 15.0, 176.0, 30.0], &label, false) && !themes.is_empty() {
        let at = ctx.theme.ui.icon_theme.as_ref().and_then(|t| themes.iter().position(|n| n == t));
        ctx.theme.ui.icon_theme = match at {
            None => themes.first().cloned(),
            Some(i) if i + 1 < themes.len() => Some(themes[i + 1].clone()),
            Some(_) => None,
        };
        ui.changed = true;
    }
    f.skip(f.pitch);
}

pub(super) fn page_general(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    ui.text(x, y + 52.0, "General", 22.0, true, ui.ink, 0.97, Align::Left);
    // the language is not part of the theme: it goes to the shell as an action
    let mut choice: &str = ctx.language;
    let mut opts: Vec<(&str, &str)> = vec![("auto", "Auto")];
    opts.extend(crate::i18n::LANGUAGES.iter().copied());
    let mut f = Form::new(x, y + 100.0, cw, 40.0);
    if f.pick(ui, "Language", &mut choice, &opts) {
        actions.push(SettingsAction::SetLanguage(choice.to_string()));
    }

    f.pitch = 36.0;
    let cfg = &mut *ctx.cfg;
    ui.section(x, f.y - 2.0, "SCREENSHOTS");
    f.skip(22.0);
    let s = &mut cfg.screenshots;
    f.pick(ui, "Save to", &mut s.target, &[(crate::shots::ShotTarget::Folder, "Folder"), (crate::shots::ShotTarget::Clipboard, "Clipboard"), (crate::shots::ShotTarget::Both, "Both")]);
    f.toggle(ui, "Flash", &mut s.flash);
    f.toggle(ui, "Notice in the corner", &mut s.notice);
    f.toggle(ui, "Shutter sound", &mut s.sound);
    f.slider(ui, "Volume", &mut s.volume, 0.0, 1.5, "");
    f.pick(ui, "Recording speed", &mut s.record_fps, &[(15, "15 fps"), (30, "30 fps"), (60, "60 fps")]);
    f.text(ui, "Folder", "shots-dir", &mut s.dir, None);
    ui.section(x, f.y - 2.0, "WIDGETS PANEL");
    f.skip(22.0);
    f.text(ui, "Weather city", "weather-city", &mut cfg.weather_city, Some("empty = off"));
}

/// How shortcuts are written in menus: what the Super key is called, whether Ctrl, Alt and Shift are symbols, and a
/// sample menu that shows it. Returns the height it took (from `y`).
fn labels_block(ui: &mut Ui, style: &mut crate::keys::KeyStyle, x: f32, y: f32, cw: f32) -> f32 {
    use crate::keys::{SuperLabel, SUPER_LABELS};
    ui.section(x, y, "SHORTCUT LABELS");
    let custom = style.super_label == SuperLabel::Custom;
    let gy = y + 12.0;
    let (super_box, more) = control_box(ui, "Super key is shown as", x, gy, cw, 340.0);
    let symbols = wrapped(ui, "Use ⌃ ⌥ ⇧ ␣ for Ctrl, Alt, Shift and Space", 13.0, cw - 32.0 - 56.0);
    let symbols_h = row_height(symbols.len(), 13.0, 52.0);
    let h = 52.0 + more + if custom { 44.0 } else { 0.0 } + symbols_h;
    group(ui, [x, gy, cw, h]);
    let rx = x + cw - 16.0;
    ui.row(x + 16.0, gy + 31.0, "Super key is shown as");
    let labels: Vec<&str> = SUPER_LABELS.iter().map(|s| s.1).collect();
    let mut sel = SUPER_LABELS.iter().position(|(l, _)| *l == style.super_label).unwrap_or(0);
    if ui.segmented(super_box, &labels, &mut sel) {
        style.super_label = SUPER_LABELS[sel].0;
    }
    let mut cy = gy + 52.0 + more;
    if custom {
        separator(ui, x, cy, cw);
        ui.row(x + 16.0, cy + 28.0, "Text");
        ui.text_field([rx - 200.0, cy + 9.0, 200.0, 26.0], "super-custom", &mut style.super_custom);
        cy += 44.0;
    }
    separator(ui, x, cy, cw);
    lines_at(ui, x + 16.0, cy + symbols_h / 2.0 + 1.0, &symbols, 13.0, 0.92);
    ui.toggle(rx - 44.0, cy + symbols_h / 2.0 - 12.0, &mut style.symbols);

    // ---- a sample menu, written the way the choice makes it
    let py = gy + h + 14.0;
    ui.text(x + 4.0, py + 8.0, "Preview", 12.0, true, ui.ink, 0.5, Align::Left);
    let rows = [("Open Files", "Super+E"), ("Open terminal", "Ctrl+Alt+T"), ("Search", "Super+S"), ("Previous window", "Alt+Tab")];
    let card = [x, py + 18.0, cw.min(360.0), rows.len() as f32 * 30.0 + 16.0];
    ui.fill(card, 12.0, if ui.dark { [0.18, 0.18, 0.18] } else { [1.0, 1.0, 1.0] }, 1.0);
    ui.fill(card, 12.0, ui.ink, 0.05);
    for (i, (name, chord)) in rows.iter().enumerate() {
        let ry = card[1] + 8.0 + i as f32 * 30.0;
        ui.text(card[0] + 16.0, ry + 20.0, name, 13.0, false, ui.ink, 0.92, Align::Left);
        ui.text_raw(card[0] + card[2] - 16.0, ry + 20.0, &style.show(chord), 12.5, false, ui.ink, 0.62, Align::Right);
    }
    py + 18.0 + card[3] + 30.0 - y
}

/// The keyboard layouts: the ones in use, in the order they are cycled, the ones that can be added and how to switch.
/// Writes into the input preferences; returns the height it took (from `y`).
fn layouts_block(ui: &mut Ui, input: &mut crate::input::InputPrefs, x: f32, y: f32, cw: f32) -> f32 {
    use crate::input::{join_layouts, layout_entries, layout_name, switch_index, with_switch, COMMON_LAYOUTS, SWITCH_KEYS};
    // what is in use now, whether it came from the config or from the system
    let (l, v, o) = crate::input::xkb_settings(input);
    let mut list = layout_entries(&l, &v);
    if list.is_empty() {
        list.push(("us".into(), String::new()));
    }
    let before = list.clone();
    let mut options = o.clone();
    ui.section(x, y, "LAYOUTS");
    let rows = list.len() as f32;
    let gy = y + 12.0;
    let h = rows * 40.0 + 8.0;
    group(ui, [x, gy, cw, h]);
    let rx = x + cw - 16.0;
    let (mut up, mut down, mut remove) = (None, None, None);
    let n = list.len();
    for (i, (code, var)) in list.iter().enumerate() {
        let cy = gy + 24.0 + i as f32 * 40.0;
        if i > 0 {
            separator(ui, x, cy - 20.0, cw);
        }
        let name = layout_name(code);
        ui.text_raw(x + 16.0, cy + 4.5, &name, 13.0, false, ui.ink, 0.92, Align::Left);
        let sub = if var.is_empty() { code.to_uppercase() } else { format!("{} · {var}", code.to_uppercase()) };
        let nw = ui.measure_raw(&name, 13.0, false);
        ui.text_raw(x + 16.0 + nw + 10.0, cy + 4.5, &sub, 11.5, false, ui.ink, 0.45, Align::Left);
        for (k, (icon, on)) in [("chevron-up", i > 0), ("chevron-down", i + 1 < n), ("x", n > 1)].into_iter().enumerate() {
            let r = [rx - 28.0 * (3 - k) as f32 + 4.0, cy - 12.0, 24.0, 24.0];
            let hov = on && ui.hit(r);
            if hov {
                ui.fill(r, 6.0, ui.ink, 0.10);
            }
            ui.glyph(r[0] + 12.0, r[1] + 12.0, 14.0, icon, ui.ink, if on { 0.8 } else { 0.2 });
            if on && hov && ui.click {
                match k {
                    0 => up = Some(i),
                    1 => down = Some(i),
                    _ => remove = Some(i),
                }
            }
        }
    }
    if let Some(i) = up {
        list.swap(i, i - 1);
    }
    if let Some(i) = down {
        list.swap(i, i + 1);
    }
    if let Some(i) = remove {
        list.remove(i);
    }

    // ---- what can be added
    let ay = gy + h + 14.0;
    ui.text(x + 4.0, ay + 8.0, "Add a layout", 12.0, true, ui.ink, 0.5, Align::Left);
    let (mut cx, mut cy) = (x, ay + 18.0);
    let free: Vec<&(&str, &str)> = COMMON_LAYOUTS.iter().filter(|(c, _)| !list.iter().any(|e| e.0 == *c)).collect();
    for (code, name) in free {
        let w = ui.measure_raw(name, 12.0, false) + 22.0;
        if cx + w > x + cw {
            cx = x;
            cy += 32.0;
        }
        let r = [cx, cy, w, 26.0];
        let hov = ui.hit(r);
        ui.fill(r, 13.0, ui.ink, if hov { 0.13 } else { 0.07 });
        ui.text_raw(cx + w / 2.0, cy + 17.5, name, 12.0, false, ui.ink, 0.9, Align::Center);
        if hov && ui.click {
            list.push((code.to_string(), String::new()));
        }
        cx += w + 8.0;
    }
    let sy = cy + 54.0;

    // ---- the switch
    ui.section(x, sy, "SWITCHING");
    let wy = sy + 12.0;
    let (switch_box, more) = control_box(ui, "Switch with", x, wy, cw, 470.0);
    group(ui, [x, wy, cw, 52.0 + more]);
    ui.row(x + 16.0, wy + 31.0, "Switch with");
    let labels: Vec<&str> = SWITCH_KEYS.iter().map(|s| s.1).collect();
    let mut sel = switch_index(&options);
    if ui.segmented(switch_box, &labels, &mut sel) {
        options = with_switch(&options, sel);
    }

    if list != before || options != o {
        let (nl, nv) = join_layouts(&list);
        input.xkb_layout = nl;
        input.xkb_variant = nv;
        input.xkb_options = options;
    }
    sy + 12.0 + 52.0 + more + 30.0 - y
}

pub(super) fn page_keys(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    use crate::keys::{normalize, ACTIONS};
    ui.text(x, y + 52.0, "Keyboard", 22.0, true, ui.ink, 0.97, Align::Left);
    let used = layouts_block(ui, &mut ctx.cfg.input, x, y + 94.0, cw);
    let y = y + used;
    let used = labels_block(ui, &mut ctx.cfg.keys.style, x, y + 94.0, cw);
    let y = y + used;
    ui.section(x, y + 94.0, "SHORTCUTS");
    let note = wrapped(ui, "Shortcuts are written like Ctrl+Alt+T or Super+Up. Empty turns one off.", 12.0, cw);
    let note_h = (note.len() - 1) as f32 * line_pitch(12.0);
    lines_at(ui, x, y + 115.5 + note_h / 2.0, &note, 12.0, 0.55);
    let top = y + 142.0 + note_h;
    let keys = &mut ctx.cfg.keys;
    let labels: Vec<String> = ACTIONS.iter().map(|(_, label, _)| crate::i18n::tr(label).into_owned()).collect();
    let sheet = ShortcutSheet::new(cw, &labels, &mut |s| ui.measure_raw(s, 12.0, false));
    for (i, (id, _, _)) in ACTIONS.iter().enumerate() {
        let row = &sheet.rows[i];
        let (cx, cy) = (x + row.x, top + row.y);
        lines_at(ui, cx, cy, &row.lines, 12.0, 0.9);
        let mut chord = keys.chord(id);
        let before = chord.clone();
        let field = [cx + sheet.col - sheet.field, cy - 13.0, sheet.field, 26.0];
        if ui.text_field(field, &format!("key-{id}"), &mut chord) && chord != before {
            // keep what was typed, spelled the usual way
            keys.set(id, chord.trim().to_string());
        }
        // a shortcut used twice only works for the first action: say so
        let mine = normalize(&keys.chord(id));
        if !mine.is_empty() && ACTIONS.iter().any(|(o, ..)| o != id && normalize(&keys.chord(o)) == mine && ACTIONS.iter().position(|(a, ..)| a == o) < Some(i)) {
            ui.fill([field[0] - 9.0, cy - 5.0, 6.0, 10.0], 3.0, [0.95, 0.35, 0.3], 0.9);
        }
    }
    let by = top + sheet.height + 18.0;
    ui.section(x, by, "RUN A PROGRAM");
    while keys.commands.len() < 3 {
        keys.commands.push(Default::default());
    }
    for i in 0..3 {
        let cy = by + 30.0 + i as f32 * 38.0;
        let c = &mut keys.commands[i];
        ui.text_field([x, cy - 13.0, 150.0, 26.0], &format!("cmd-key-{i}"), &mut c.keys);
        ui.text_field([x + 162.0, cy - 13.0, cw - 162.0, 26.0], &format!("cmd-run-{i}"), &mut c.run);
    }
    ui.text(x, by + 30.0 + 3.0 * 38.0, "Shortcut on the left, command on the right.", 12.0, false, ui.ink, 0.55, Align::Left);
}

/// Where the shortcuts' rows go: each label wrapped into what its field leaves free, in two columns while there is
/// room for them.
struct ShortcutSheet {
    col: f32,
    field: f32,
    height: f32,
    rows: Vec<ShortcutRow>,
}

struct ShortcutRow {
    x: f32,
    /// the middle of the row
    y: f32,
    lines: Vec<String>,
}

impl ShortcutSheet {
    const GAP: f32 = 24.0;
    /// between a label and its field: the red dot of a shortcut used twice stands in it
    const CLEAR: f32 = 16.0;

    fn new(cw: f32, labels: &[String], width: &mut dyn FnMut(&str) -> f32) -> ShortcutSheet {
        let half = (cw - Self::GAP) / 2.0;
        // two columns only while a label keeps some words to a line
        let cols = if half >= 280.0 { 2 } else { 1 };
        let col = if cols == 2 { half } else { cw };
        let field = 138f32.min(col * 0.45);
        let room = (col - field - Self::CLEAR).max(30.0);
        let wrapped: Vec<Vec<String>> = labels.iter().map(|l| wrap_lines(l, room, width)).collect();
        // the second column starts at half of the height, not of the count: some rows are taller
        let tall: Vec<f32> = wrapped.iter().map(|l| row_height(l.len(), 12.0, 36.0)).collect();
        let all: f32 = tall.iter().sum();
        let (mut at, mut column, mut height) = (0.0f32, 0usize, 0.0f32);
        let mut rows = Vec::with_capacity(labels.len());
        for (lines, h) in wrapped.into_iter().zip(tall) {
            if column + 1 < cols && at + h / 2.0 > all / cols as f32 {
                column += 1;
                at = 0.0;
            }
            rows.push(ShortcutRow { x: column as f32 * (col + Self::GAP), y: at + h / 2.0, lines });
            at += h;
            height = height.max(at);
        }
        ShortcutSheet { col, field, height, rows }
    }
}

/// A settings row whose slider track shows the colours it goes through (lined up with the Form's plain sliders).
fn colour_row(ui: &mut Ui, f: &mut Form, label: &str, v: &mut f32, colour: &dyn Fn(f32) -> [f32; 3]) {
    ui.row(f.x, f.y, label);
    ui.gradient_slider([f.x + 150.0, f.y - 6.0, f.cw - 230.0, 12.0], v, colour);
    f.skip(f.pitch);
}

/// One drawn cursor shape with these preferences, in `r` (logical px). The picture lives in the shell's icon atlas: the
/// shell draws it when a page asks for it (`want`), the next frame shows it.
/// `slot` names the place on the page: a place has one cell of the atlas, drawn over when what it shows changes.
#[allow(clippy::too_many_arguments)]
fn cursor_preview(ui: &mut Ui, r: [f32; 4], slot: &str, shape: crate::cursor::Shape, prefs: &crate::cursor::CursorPrefs, cell: &dyn Fn(&str) -> Option<u32>, want: &mut Vec<String>) {
    let key = crate::cursor::preview_key(slot, shape, prefs, ui.accent);
    if let Some(c) = cell(crate::cursor::preview_slot(&key)).or_else(|| cell(&key)) {
        ui.d.image(r, 0.0, c);
    }
    // (wanted every frame: the shell draws the cell again only when the key is another)
    want.push(key);
}

pub(super) fn page_mouse(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    use crate::input::Accel;
    ui.text(x, y + 52.0, "Mouse", 22.0, true, ui.ink, 0.97, Align::Left);
    let input = &mut ctx.cfg.input;
    let n = y + 94.0;
    let (px, rx) = (x + 16.0, x + cw - 16.0);
    ui.section(x, n, "POINTER");
    let py = n + 12.0;
    group(ui, [x, py, cw, 196.0]);
    ui.row(px, py + 30.0, "Speed");
    ui.slider([rx - 300.0, py + 20.0, 240.0, 20.0], &mut input.pointer_speed, -1.0, 1.0, "");
    separator(ui, x, py + 58.0, cw);
    ui.row(px, py + 88.0, "Acceleration");
    let mut acc = if input.accel == Accel::Flat { 1 } else { 0 };
    if ui.segmented([rx - 190.0, py + 74.0, 190.0, 28.0], &["Adaptive", "Flat"], &mut acc) {
        input.accel = if acc == 1 { Accel::Flat } else { Accel::Adaptive };
    }
    separator(ui, x, py + 116.0, cw);
    ui.row(px, py + 142.0, "Natural scrolling");
    ui.toggle(rx - 44.0, py + 130.0, &mut input.natural_scroll);
    ui.row(px, py + 178.0, "Left-handed");
    ui.toggle(rx - 44.0, py + 166.0, &mut input.left_handed);

    // ---- hot corners: what the pointer does when it is pushed into a corner
    const ACTIONS: [(&str, &str); 5] = [("", "Off"), ("overview", "Windows"), ("show-desktop", "Desktop"), ("launcher", "Apps"), ("lock", "Lock")];
    let hy = py + 196.0 + 34.0;
    ui.section(x, hy, "HOT CORNERS");
    let gy = hy + 12.0;
    group(ui, [x, gy, cw, 4.0 * 46.0 + 12.0]);
    let names = ["Top left", "Top right", "Bottom left", "Bottom right"];
    let labels: Vec<&str> = ACTIONS.iter().map(|a| a.1).collect();
    for (i, name) in names.iter().enumerate() {
        let ry = gy + 6.0 + i as f32 * 46.0;
        if i > 0 {
            separator(ui, x, ry, cw);
        }
        ui.row(px, ry + 29.0, name);
        let mut sel = ACTIONS.iter().position(|a| a.0 == input.hot_corners[i]).unwrap_or(0);
        if ui.segmented([rx - 340.0, ry + 9.0, 340.0, 28.0], &labels, &mut sel) {
            input.hot_corners[i] = ACTIONS[sel].0.to_string();
        }
    }
    ui.text(x + 4.0, gy + 4.0 * 46.0 + 30.0, "Push the pointer into a corner. Not while a game or a video is full screen.", 12.0, false, ui.ink, 0.55, Align::Left);
}

pub(super) fn page_touchpad(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    ui.text(x, y + 52.0, "Touchpad", 22.0, true, ui.ink, 0.97, Align::Left);
    let input = &mut ctx.cfg.input;
    let (px, rx) = (x + 16.0, x + cw - 16.0);
    ui.section(x, y + 94.0, "CLICKING AND SCROLLING");
    let py = y + 106.0;
    group(ui, [x, py, cw, 92.0]);
    ui.row(px, py + 30.0, "Tap to click");
    ui.toggle(rx - 44.0, py + 18.0, &mut input.tap_to_click);
    separator(ui, x, py + 46.0, cw);
    ui.row(px, py + 76.0, "Natural scrolling");
    ui.toggle(rx - 44.0, py + 64.0, &mut input.natural_scroll);
    ui.text(x + 4.0, py + 118.0, "Three fingers: up shows all windows, sideways switches desktops.", 12.0, false, ui.ink, 0.55, Align::Left);
    let n = y + 106.0 + 92.0 + 56.0;
    // ---- the touchpad test: every finger on the pad, where it is
    let _n = {
        let snap = crate::touchpad::SNAP.lock().map(|s| s.clone()).unwrap_or_else(|_| crate::touchpad::Snap::new());
        ui.section(x, n, "TOUCHPAD TEST");
        let top = n + 12.0;
        let ph = 250.0;
        group(ui, [x, top, cw, ph]);
        if !snap.present {
            ui.text(x + cw / 2.0, top + ph / 2.0, "No touchpad with multi-touch found", 13.0, false, ui.ink, 0.55, Align::Center);
        } else {
            // the pad, as wide as the real one is wide for its height
            let ph_pad = ph - 32.0;
            let pw = (ph_pad * snap.aspect).min(cw - 220.0);
            let ph_pad = (pw / snap.aspect).min(ph_pad);
            let pad = [x + 16.0, top + 16.0, pw, ph_pad];
            ui.fill(pad, 14.0, ui.ink, 0.07);
            ui.fill([pad[0] + 1.0, pad[1] + 1.0, pad[2] - 2.0, pad[3] - 2.0], 13.0, if ui.dark { [0.10, 0.11, 0.14] } else { [0.97, 0.98, 1.0] }, 1.0);
            if snap.fingers.is_empty() {
                ui.text(pad[0] + pad[2] / 2.0, pad[1] + pad[3] / 2.0 + 4.0, "Put your fingers on the touchpad", 12.5, false, ui.ink, 0.45, Align::Center);
            }
            const HUES: [[f32; 3]; 6] = [[1.0, 0.35, 0.45], [0.30, 0.65, 1.0], [0.35, 0.85, 0.50], [1.0, 0.75, 0.25], [0.70, 0.45, 1.0], [0.25, 0.85, 0.85]];
            for (i, f) in snap.fingers.iter().enumerate() {
                let c = HUES[i % HUES.len()];
                let r = 15.0 + 9.0 * f.press;
                let (cx, cy) = (pad[0] + 14.0 + f.x * (pad[2] - 28.0), pad[1] + 14.0 + f.y * (pad[3] - 28.0));
                ui.fill([cx - r - 5.0, cy - r - 5.0, 2.0 * r + 10.0, 2.0 * r + 10.0], r + 5.0, c, 0.22);
                ui.fill([cx - r, cy - r, 2.0 * r, 2.0 * r], r, c, 0.92);
                ui.text(cx, cy + 4.5, &format!("{}", i + 1), 13.0, true, [1.0; 3], 1.0, Align::Center);
            }
            // the numbers beside it
            let tx = pad[0] + pad[2] + 24.0;
            ui.text(tx, top + 40.0, "Fingers now", 12.0, false, ui.ink, 0.55, Align::Left);
            ui.text(tx, top + 74.0, &format!("{}", snap.fingers.len()), 30.0, true, ui.ink, 0.95, Align::Left);
            ui.text(tx, top + 110.0, &format!("Most at once: {}", snap.peak), 12.5, false, ui.ink, 0.7, Align::Left);
            ui.text(tx, top + 132.0, &format!("Touches: {}", snap.touches), 12.5, false, ui.ink, 0.7, Align::Left);
            for (i, f) in snap.fingers.iter().enumerate().take(5) {
                let c = HUES[i % HUES.len()];
                let yy = top + 162.0 + i as f32 * 17.0;
                ui.fill([tx, yy - 8.0, 9.0, 9.0], 4.5, c, 0.95);
                ui.text(tx + 16.0, yy, &format!("{}  x {:.0}%  y {:.0}%", i + 1, f.x * 100.0, f.y * 100.0), 11.0, false, ui.ink, 0.65, Align::Left);
            }
        }
        top + ph + 34.0
    };
}

pub(super) fn page_cursor(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    use crate::cursor::{BusyStyle, CursorLook, LaunchAnim, Shape, BUSY_STYLES, EDGES, LAUNCH_ANIMS, LOOKS};
    ui.text(x, y + 52.0, "Cursor", 22.0, true, ui.ink, 0.97, Align::Left);
    let input = &mut ctx.cfg.input;
    const PITCH: f32 = 46.0;
    // a card of `rows` rows under a small heading, with lines between the rows; the Form that fills it, and where the
    // next heading goes
    let card = |ui: &mut Ui, top: f32, heading: &str, rows: usize| -> (Form, f32) {
        ui.section(x, top, heading);
        let h = rows as f32 * PITCH + 12.0;
        group(ui, [x, top + 12.0, cw, h]);
        for i in 1..rows {
            separator(ui, x, top + 18.0 + i as f32 * PITCH, cw);
        }
        (Form::new(x + 16.0, top + 18.0 + PITCH / 2.0, cw - 32.0, PITCH), top + 12.0 + h + 34.0)
    };

    // ---- which cursor, and how big
    let c = &mut input.cursor;
    let (mut f, mut next) = card(ui, y + 94.0, "CURSOR", if c.morph { 7 } else { 6 });
    let mut themes = vec![String::new()];
    themes.extend(crate::cursor_theme::installed());
    let missing = !c.theme.is_empty() && !themes.contains(&c.theme);
    if missing {
        // a theme that went away stays in the list until another is picked, so the setting is not lost by a glance
        themes.insert(1, c.theme.clone());
    }
    let at = themes.iter().position(|t| *t == c.theme).unwrap_or(0);
    let shown = if c.theme.is_empty() { "Memrium (drawn)".to_string() } else { c.theme.clone() };
    let step = f.stepper(ui, "Theme", &shown);
    if step != 0 {
        c.theme = themes[(at as i32 + step).rem_euclid(themes.len() as i32) as usize].clone();
    }
    f.slider(ui, "Size", &mut c.size, 16.0, 64.0, " px");
    c.size = c.size.round();
    f.toggle(ui, "Change the cursor by what it points at", &mut c.dynamic);
    f.toggle(ui, "Shake to find the cursor", &mut c.shake_to_find);
    f.toggle(ui, "Hide the cursor while typing", &mut c.hide_typing);
    f.toggle(ui, "Change shape smoothly", &mut c.morph);
    if c.morph {
        f.slider(ui, "Change speed", &mut c.morph_speed, 0.5, 2.0, "×");
        c.morph_speed = (c.morph_speed * 20.0).round() / 20.0;
    }
    let drawn = c.theme.is_empty() || missing;
    if !c.theme.is_empty() {
        let note = if missing { "This theme is not installed any more: the drawn cursor is shown." } else { "The theme's own pictures are shown, and programs are told to use it too." };
        ui.text(x + 4.0, next - 14.0, note, 12.0, false, ui.ink, 0.55, Align::Left);
        next += 14.0;
    }

    // ---- a large cursor, and a place to try the shapes with the real pointer
    let ph = 196.0;
    ui.section(x, next, "PREVIEW");
    let top = next + 12.0;
    group(ui, [x, top, cw, ph]);
    let hero = [x + 16.0, top + 16.0, 200.0, 120.0];
    // a scrap of the accent colour for the cursor to stand on, as it will on a wallpaper
    ui.grad(hero, 12.0, ui.accent, [ui.accent[0] * 0.55, ui.accent[1] * 0.55, ui.accent[2] * 0.7], 0.55);
    if drawn {
        cursor_preview(ui, [hero[0] + hero[2] / 2.0 - 38.0, hero[1] + hero[3] / 2.0 - 38.0, 76.0, 76.0], "hero", Shape::Default, c, ctx.app_icon, ctx.want_icons);
    } else {
        ui.text(hero[0] + hero[2] / 2.0, hero[1] + hero[3] / 2.0 + 4.0, "The theme's own cursor", 12.0, false, [1.0; 3], 0.9, Align::Center);
    }
    // try it here: the pointer itself changes over each of these
    let tx0 = hero[0] + hero[2] + 14.0;
    let tw = (x + cw - 16.0 - tx0 - 2.0 * 10.0) / 3.0;
    let tries: [(&str, &str, Cursor); 3] = [("A link", "Hover the link", Cursor::Pointer), ("Text", "Hover the lines", Cursor::Text), ("Window edge", "Hover here", Cursor::ResizeNwse)];
    for (k, (title, hint, cur)) in tries.iter().enumerate() {
        let r = [tx0 + k as f32 * (tw + 10.0), hero[1], tw, hero[3]];
        let hov = ui.hit(r);
        ui.fill(r, 12.0, ui.ink, if hov { 0.10 } else { 0.06 });
        ui.text(r[0] + 12.0, r[1] + 22.0, title, 12.5, true, ui.ink, 0.9, Align::Left);
        ui.text(r[0] + 12.0, r[1] + r[3] - 12.0, hint, 10.5, false, ui.ink, 0.5, Align::Left);
        match k {
            0 => {
                ui.text(r[0] + 12.0, r[1] + 58.0, "memrium.desktop", 13.0, false, ui.accent, 1.0, Align::Left);
                let lw = ui.measure("memrium.desktop", 13.0, false);
                ui.fill([r[0] + 12.0, r[1] + 61.0, lw, 1.0], 0.0, ui.accent, 0.9);
            }
            1 => {
                for (i, wd) in [0.82f32, 0.64, 0.74].iter().enumerate() {
                    ui.fill([r[0] + 12.0, r[1] + 44.0 + i as f32 * 12.0, (r[2] - 24.0) * wd, 5.0], 2.5, ui.ink, 0.22);
                }
            }
            _ => {
                // the corner of a small window
                let wr = [r[0] + r[2] - 74.0, r[1] + 34.0, 56.0, 42.0];
                ui.fill(wr, 8.0, ui.ink, 0.14);
                ui.fill([wr[0] + wr[2] - 10.0, wr[1] + wr[3] - 10.0, 6.0, 6.0], 3.0, ui.accent, 0.9);
            }
        }
        if hov {
            ui.want_cursor(*cur);
        }
    }
    // every drawn shape, small, with the choices below
    if drawn {
        let shapes = crate::cursor::PREVIEW_SHAPES;
        let room = cw - 32.0;
        let pitch = (room / shapes.len() as f32).min(48.0);
        let sx = x + 16.0 + (room - pitch * shapes.len() as f32) / 2.0;
        for (i, sh) in shapes.iter().enumerate() {
            let side = pitch.min(38.0);
            cursor_preview(ui, [sx + pitch * i as f32 + (pitch - side) / 2.0, top + ph - 32.0 - side / 2.0, side, side], &format!("strip{i}"), *sh, c, ctx.app_icon, ctx.want_icons);
        }
    }
    next = top + ph + 34.0;

    // ---- the look of the drawn cursor
    if drawn {
        let custom = c.look == CursorLook::Custom;
        let (mut f, n) = card(ui, next, "LOOK", if custom { 7 } else { 4 });
        next = n;
        f.pick(ui, "Colour", &mut c.look, &LOOKS);
        if custom {
            let mut hue = c.hue / 360.0;
            colour_row(ui, &mut f, "Hue", &mut hue, &|t| theme::hsv_to_rgb(t, 1.0, 1.0));
            c.hue = (hue * 360.0).round();
            let (h, s, v) = (c.hue / 360.0, c.sat, c.bright);
            colour_row(ui, &mut f, "Saturation", &mut c.sat, &|t| theme::hsv_to_rgb(h, t, v.max(0.5)));
            colour_row(ui, &mut f, "Brightness", &mut c.bright, &|t| theme::hsv_to_rgb(h, s, t));
        }
        f.slider_text(ui, "Outline", &mut c.outline, 0.0, 3.0, &|v| if v < 0.05 { "None".into() } else { format!("{v:.1} px") });
        c.outline = (c.outline * 10.0).round() / 10.0;
        f.pick(ui, "Outline colour", &mut c.edge, &EDGES);
        let mut shadow = (c.shadow * 100.0).round();
        f.slider_text(ui, "Shadow", &mut shadow, 0.0, 100.0, &|v| if v < 0.5 { "Off".into() } else { format!("{v:.0}%") });
        c.shadow = shadow.round() / 100.0;

        // ---- each shape's own choice: the choices are the cursors themselves, the last is the shape built with sliders
        ui.section(x, next, "SHAPES");
        let mut pv = shape_editor::Previews { cell: ctx.app_icon, want: &mut *ctx.want_icons };
        next = shape_editor::shapes(ui, &mut pv, c, x, next + 12.0, cw) + 34.0;
    }

    // ---- the busy cursor
    let (mut f, mut n) = card(ui, next, "LOADING", if drawn { 2 } else { 1 });
    let busy_editor = drawn && c.custom.busy.on;
    if drawn {
        let mut style: Option<BusyStyle> = (!c.custom.busy.on).then_some(c.busy);
        let mut opts: Vec<(Option<BusyStyle>, &str)> = BUSY_STYLES.iter().map(|(v, name)| (Some(*v), *name)).collect();
        opts.push((None, "Custom"));
        if f.pick(ui, "Style", &mut style, &opts) {
            match style {
                Some(s) => {
                    c.busy = s;
                    c.custom.busy.on = false;
                }
                None => {
                    let base = c.clone();
                    c.custom.busy.choose(&base);
                }
            }
        }
    }
    f.slider(ui, "Speed", &mut c.busy_speed, 0.25, 3.0, "×");
    c.busy_speed = (c.busy_speed * 20.0).round() / 20.0;
    if busy_editor {
        let mut pv = shape_editor::Previews { cell: ctx.app_icon, want: &mut *ctx.want_icons };
        n = shape_editor::busy(ui, &mut pv, c, x, n - 24.0, cw) + 34.0;
    }

    // ---- the starting program's icon beside the busy cursor
    let rows = match (c.launch_icon, c.launch_anim) {
        (false, _) => 1,
        (true, LaunchAnim::Still) => 5,
        (true, LaunchAnim::Pulse) => 6,
        (true, LaunchAnim::Bounce) => 7,
    };
    let (mut f, n) = card(ui, n, "STARTING PROGRAM", rows);
    f.toggle(ui, "Show the program's icon beside the cursor while it starts", &mut c.launch_icon);
    if c.launch_icon {
        f.pick(ui, "Animation", &mut c.launch_anim, &LAUNCH_ANIMS);
        f.slider(ui, "Icon size", &mut c.launch_size, 12.0, 48.0, " px");
        c.launch_size = c.launch_size.round();
        f.slider(ui, "Distance", &mut c.launch_dx, 0.0, 24.0, " px");
        c.launch_dx = c.launch_dx.round();
        f.slider(ui, "Up / down", &mut c.launch_dy, -24.0, 24.0, " px");
        c.launch_dy = c.launch_dy.round();
        if c.launch_anim == LaunchAnim::Bounce {
            f.slider(ui, "Bounce height", &mut c.launch_height, 0.0, 32.0, " px");
            c.launch_height = c.launch_height.round();
        }
        if c.launch_anim != LaunchAnim::Still {
            f.slider(ui, "Speed", &mut c.launch_speed, 0.25, 3.0, "×");
            c.launch_speed = (c.launch_speed * 20.0).round() / 20.0;
        }
    }
    let _ = n;
}

pub(super) fn page_themes(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>, share: &mut (String, String)) {
    ui.text(x, y + 52.0, "Templates", 22.0, true, ui.ink, 0.97, Align::Left);
    ui.section(x, y + 86.0, "READY-MADE LOOKS");
    let gap = 14.0;
    let cardw = (cw - gap * 2.0) / 3.0;
    for (i, (id, name)) in ctx.presets.iter().take(9).enumerate() {
        let (col, row) = (i % 3, i / 3);
        let r = [x + col as f32 * (cardw + gap), y + 98.0 + row as f32 * 128.0, cardw, 116.0];
        let selected = id == ctx.preset_id;
        let hov = ui.hit(r);
        ui.fill(r, 12.0, ui.ink, if hov { 0.10 } else { 0.06 });
        if selected {
            ui.fill([r[0] - 2.0, r[1] - 2.0, r[2] + 4.0, r[3] + 4.0], 14.0, ui.accent, 0.9);
            ui.fill(r, 12.0, if ui.dark { [0.149, 0.149, 0.149] } else { [0.96, 0.97, 1.0] }, 1.0);
        }
        mini_preview(ui, [r[0] + 8.0, r[1] + 8.0, r[2] - 16.0, 74.0], id);
        ui.text(r[0] + r[2] / 2.0, r[1] + 102.0, name, 12.5, selected, ui.ink, 0.95, Align::Center);
        if ui.click && hov && !selected {
            actions.push(SettingsAction::Preset(id.clone()));
        }
    }
    let rows = ((ctx.presets.len().min(9) + 2) / 3).max(1) as f32;
    let by = y + 98.0 + rows * 128.0 + 18.0;
    ui.section(x, by, "SHARE");
    let btn_w = 200.0;
    let field_w = cw - 110.0 - btn_w - 12.0;
    let mut yy = by + 34.0;
    ui.row(x, yy, "Name");
    ui.text_field([x + 110.0, yy - 13.0, field_w, 26.0], "share-name", &mut share.0);
    if ui.button([x + cw - btn_w, yy - 14.0, btn_w, 28.0], "Save this look as a template", true) && !share.0.trim().is_empty() {
        actions.push(SettingsAction::SaveTemplate(share.0.trim().to_string()));
    }
    yy += 44.0;
    ui.row(x, yy, "Template file");
    ui.text_field([x + 110.0, yy - 13.0, field_w, 26.0], "share-file", &mut share.1);
    if ui.button([x + cw - btn_w, yy - 14.0, btn_w, 28.0], "Import a template file", false) && !share.1.trim().is_empty() {
        actions.push(SettingsAction::ImportTemplate(share.1.trim().to_string()));
    }
    let mut f = Form::new(x, yy + 36.0, cw, 42.0);
    f.note(ui, "Templates are plain files in ~/.config/memrium/themes: copy one to share it.", true);
}


pub(super) fn page_displays(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>, sel: &mut usize) {
    use crate::display::{self, mode_text, Side};
    ui.text(x, y + 52.0, "Displays", 22.0, true, ui.ink, 0.97, Align::Left);
    if ctx.monitors.is_empty() {
        ui.text(x, y + 100.0, "The monitors are managed by the session. Run the shell from a TTY to arrange them.", 13.0, false, ui.ink, 0.7, Align::Left);
        return;
    }
    let monitors = ctx.monitors;
    let prefs = &mut ctx.cfg.display;
    let placed = display::place(monitors, prefs);

    // ---- the arrangement: each monitor as a rectangle, to scale
    ui.section(x, y + 86.0, "ARRANGEMENT");
    let area = [x, y + 100.0, cw, 170.0];
    ui.fill(area, 12.0, ui.ink, 0.05);
    let (bx0, by0, bx1, by1) = display::bounds(&placed);
    let (bw, bh) = ((bx1 - bx0).max(1) as f32, (by1 - by0).max(1) as f32);
    let k = ((area[2] - 40.0) / bw).min((area[3] - 40.0) / bh).min(0.12);
    let (ox, oy) = (area[0] + (area[2] - bw * k) / 2.0, area[1] + (area[3] - bh * k) / 2.0);
    *sel = (*sel).min(monitors.len().saturating_sub(1));
    for p in &placed {
        let r = [ox + (p.x - bx0) as f32 * k, oy + (p.y - by0) as f32 * k, p.w as f32 * k, p.h as f32 * k];
        let idx = monitors.iter().position(|m| m.name == p.name).unwrap_or(0);
        let on = *sel == idx;
        let hov = ui.hit(r);
        if on {
            ui.fill([r[0] - 2.0, r[1] - 2.0, r[2] + 4.0, r[3] + 4.0], 7.0, ui.accent, 1.0);
        }
        ui.grad(r, 5.0, [0.36, 0.52, 0.96], [0.62, 0.40, 0.80], if hov { 0.9 } else { 1.0 });
        if p.primary {
            ui.fill([r[0], r[1], r[2], 5.0], 3.0, [1.0; 3], 0.85);
        }
        ui.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + 4.5, &p.name, 12.0, true, [1.0; 3], 0.95, Align::Center);
        if ui.click && hov {
            *sel = idx;
        }
    }

    // ---- the selected monitor
    let m = &monitors[*sel];
    let is_main = placed.iter().any(|p| p.primary && p.name == m.name);
    let enabled = !prefs.disabled.contains(&m.name);
    ui.text(x, y + 288.0, &m.name, 11.5, true, ui.ink, 0.55, Align::Left);
    let mut f = Form::new(x, y + 322.0, cw, 42.0);
    // resolution and refresh rate
    let cur = display::chosen_mode(m, prefs);
    let at = m.modes.iter().position(|c| *c == cur).unwrap_or(0);
    let step = f.stepper(ui, "Resolution", &format!("{}×{} · {} Hz", cur.0, cur.1, cur.2));
    if step != 0 && !m.modes.is_empty() {
        let n = (at as i32 + step).rem_euclid(m.modes.len() as i32) as usize;
        let text = mode_text(m.modes[n]);
        if n == 0 {
            prefs.modes.remove(&m.name);
        } else {
            prefs.modes.insert(m.name.clone(), text);
        }
        ui.changed = true;
    }
    if is_main {
        ui.row(f.x, f.y, "Main display");
        ui.text(f.x + f.cw, f.y + 4.5, "this monitor carries the menu bar and the Dock", 12.0, false, ui.ink, 0.6, Align::Right);
        f.y += f.pitch;
    } else {
        let mut on = enabled;
        f.toggle(ui, "Use this display", &mut on);
        if on != enabled {
            if on {
                prefs.disabled.retain(|n| n != &m.name);
            } else {
                prefs.disabled.push(m.name.clone());
            }
            ui.changed = true;
        }
        ui.row(f.x, f.y, "Make it the main display");
        if ui.button([f.x + f.cw - 130.0, f.y - 14.0, 130.0, 28.0], "Make main", false) {
            prefs.primary = m.name.clone();
            prefs.disabled.retain(|n| n != &m.name);
            ui.changed = true;
        }
        f.y += f.pitch;
    }
    f.skip(8.0);
    ui.section(x, f.y, "ALL DISPLAYS");
    f.skip(26.0);
    f.pick(ui, "Other displays are", &mut prefs.side, &[(Side::Left, "Left"), (Side::Right, "Right")]);
    let mut scale = prefs.scale;
    f.pick(ui, "Interface size", &mut scale, &[(0.0, "Auto"), (0.75, "75%"), (1.0, "100%"), (1.25, "125%"), (1.5, "150%"), (2.0, "200%")]);
    if scale != prefs.scale {
        prefs.scale = scale;
    }
    let mut ss = prefs.supersample;
    f.pick(ui, "Scaled rendering", &mut ss, &[(1.0, "Off"), (1.5, "1.5×"), (2.0, "2×")]);
    if ss != prefs.supersample {
        prefs.supersample = ss;
    }
    f.note(ui, "Draws in a higher resolution and shrinks it to the screen: smoother lines and text, sharper programs.", true);
    f.note(ui, "With a smaller interface size it fits more on the screen than it has pixels. Heavier on the graphics card.", true);
    f.skip(8.0);
    if ui.button([x + cw - 140.0, f.y - 14.0, 140.0, 32.0], "Apply", true) {
        actions.push(SettingsAction::ApplyDisplays);
    }
    ui.text(x, f.y + 6.0, "Changes take effect when you press Apply.", 12.0, false, ui.ink, 0.55, Align::Left);
}

#[cfg(test)]
mod sheet_tests {
    use super::{wrap_lines, ShortcutSheet};

    #[test]
    fn no_label_reaches_its_field() {
        let mut width = |s: &str| s.chars().count() as f32 * 7.0;
        let mut labels: Vec<String> = crate::keys::ACTIONS.iter().map(|(_, l, _)| l.to_string()).collect();
        // a long translation, a word that cannot be broken between words, a script without spaces
        labels.extend(["Показати всі вікна (огляд; три пальці вгору на тачпаді) і ще трохи слів".to_string(), "Verknüpfungsverwaltungseinstellungen".repeat(2), "显示所有窗口".repeat(8), String::new()]);
        for cw in [240.0, 378.0, 470.0, 583.0, 584.0, 648.0, 780.0] {
            let sheet = ShortcutSheet::new(cw, &labels, &mut width);
            let room = sheet.col - sheet.field - ShortcutSheet::CLEAR;
            assert_eq!(sheet.rows.len(), labels.len());
            let mut last: std::collections::HashMap<i32, f32> = Default::default();
            for (row, label) in sheet.rows.iter().zip(&labels) {
                assert!(row.x + sheet.col <= cw + 0.1, "{cw}: a column leaves the page");
                for line in &row.lines {
                    assert!(width(line) <= room.max(30.0) + 0.1, "{cw}: {line:?} is under the field");
                }
                let half = super::row_height(row.lines.len(), 12.0, 36.0) / 2.0;
                let end = last.entry(row.x as i32).or_insert(0.0);
                assert!(row.y - half >= *end - 0.1, "{cw}: {label:?} covers the row above");
                *end = row.y + half;
                assert!(*end <= sheet.height + 0.1);
                let spaceless = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
                assert_eq!(spaceless(&row.lines.concat()), spaceless(label), "{cw}: text was lost");
            }
            assert_eq!(last.len(), if cw >= 584.0 { 2 } else { 1 }, "{cw}");
        }
        assert_eq!(wrap_lines("", 50.0, &mut width), [""]);
    }
}

/// The style file's group: which style, and (with one chosen) sliders for what it says, written back as the user's own
/// "mine". Returns the group's height.
fn style_file(ui: &mut Ui<'_>, ctx: &mut SettingsCtx<'_>, x: f32, y: f32, cw: f32) -> f32 {
    use chebrium::stylesheet as sheets;
    let (px, pw) = (x + 16.0, cw - 32.0);
    let current = sheets::active();
    let names = sheets::names();
    // (more than eight choices take two rows)
    let many = if names.len() + 1 + sheets::user_path().exists() as usize > 8 { 34.0 } else { 0.0 };
    let height = many + if current.is_some() { 60.0 + 9.0 * 46.0 + 2.0 * 34.0 + 24.0 } else { 60.0 + 46.0 + 34.0 };
    group(ui, [x, y, cw, height]);
    ui.section(px, y + 26.0, "STYLE FILE");
    let mut f = Form::new(px, y + 60.0, pw, 46.0);
    // the choices: none, then every style; `style.css` alone counts as "own file"
    let chosen = sheets::chosen();
    let mut options: Vec<String> = vec![sheets::OFF.into()];
    options.extend(names.iter().take(12).cloned());
    if sheets::user_path().exists() {
        options.push(String::new());
    }
    let label = |n: &str| match n {
        "" => "style.css".to_string(),
        n => n.chars().next().map(|c| c.to_uppercase().collect::<String>() + &n[c.len_utf8()..]).unwrap_or_default(),
    };
    let labels: Vec<String> = options.iter().map(|n| label(n)).collect();
    let shown: Vec<(usize, &str)> = labels.iter().enumerate().map(|(i, l)| (i, l.as_str())).collect();
    let mut at = options.iter().position(|n| *n == chosen).unwrap_or(0);
    // (with nothing said and no style.css, nothing is chosen: the first, "Off")
    let mut wrote = false;
    if f.pick(ui, "Style", &mut at, &shown) {
        wrote = sheets::choose(&options[at]).is_ok();
    }
    if let Some(sheet) = current {
        let before = sheet.rules(ctx.theme.dark).clone();
        let mut r = before.clone();
        let mut pc = r.roundness * 100.0;
        f.slider(ui, "Corners", &mut pc, 0.0, 100.0, "%");
        r.roundness = (pc / 100.0).clamp(0.0, 1.0);
        let mut motion = r.motion * 100.0;
        f.slider(ui, "Motion", &mut motion, 40.0, 250.0, "%");
        r.motion = motion / 100.0;
        f.slider(ui, "Rail", &mut r.rail, 2.0, 18.0, "px");
        f.slider(ui, "Knob", &mut r.knob, 8.0, 28.0, "px");
        f.slider(ui, "Knob gap", &mut r.gap, 0.0, 8.0, "px");
        f.slider(ui, "Container corners", &mut r.radius, 0.0, 34.0, "px");
        let looks: Vec<(u8, &str)> = chebrium::style::PARTS[0].2.iter().enumerate().map(|(k, l)| (k as u8, l.1)).collect();
        f.pick(ui, "Slider", &mut r.slider, &looks);
        let switches: Vec<(chebrium::style::SwitchLook, &str)> = chebrium::style::SwitchLook::ALL.into_iter().zip(["Texture", "Classic", "Handle", "Ring", "Tick", "Drop", "Wave", "Comb", "Beads", "Arc", "Ink"]).collect();
        f.pick(ui, "Switch", &mut r.switch, &switches);
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        let changed = !near(r.roundness * 100.0, before.roundness * 100.0) || !near(r.motion * 100.0, before.motion * 100.0) || !near(r.rail, before.rail) || !near(r.knob, before.knob) || !near(r.gap, before.gap) || !near(r.radius, before.radius) || r.slider != before.slider || r.switch != before.switch;
        // an edit of another style starts "mine" from it; the built-in ones and style.css stay as they are
        if changed && !wrote {
            let base = sheets::text_of(&chosen).unwrap_or_default();
            let _ = std::fs::create_dir_all(sheets::styles_dir());
            wrote = std::fs::write(sheets::styles_dir().join("mine.css"), sheets::edited(&base, &r)).is_ok() && sheets::choose("mine").is_ok();
        }
        ui.text(px, f.y - 10.0, "Your changes are kept as the style \"mine\"", 11.5, false, ui.ink, 0.55, Align::Left);
    } else {
        ui.text(px, f.y - 10.0, "One look for every program, Qt and GTK too", 11.5, false, ui.ink, 0.55, Align::Left);
    }
    if wrote {
        // Qt and GTK programs take the new values too
        crate::theme::export_appearance(ctx.theme, ctx.language);
        ui.changed = true;
    }
    height
}
