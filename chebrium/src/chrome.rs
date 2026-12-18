//! A program's own window header, for programs that ask for [`Decorations::Client`](crate::app::Decorations) or
//! [`None`](crate::app::Decorations): drawn in the style the desktop uses for its windows (macOS traffic lights, KDE's Breeze buttons, GNOME
//! round buttons, Fluent flat buttons), so such a program does not look like a stranger.
//!
//! Call [`resize_borders`] first (a press on the edge starts a resize), then [`titlebar`] or [`controls`], and skip your
//! own click handling when they say the press was theirs.

use crate::app::{Edge, Host};
use crate::appmenu::{Item, Menu};
use crate::draw::Align;
use crate::popmenu::PopMenu;
use crate::theme::Decor;
use crate::ui::{Cursor, inside, Ui};

/// The program's menus drawn in its own header bar, for a desktop that has no menu bar to show them (see
/// [`header_menus`]). The runtime keeps it in [`Host::strip`], draws the open menu over the whole window and hands the entry
/// that was picked to `App::menu_action`.
#[derive(Default)]
pub struct MenuStrip {
    /// which name is open (`usize::MAX`: the single ≡ button that holds all of them)
    pub open: Option<usize>,
    pub pop: Option<PopMenu>,
    /// the pointer as the program saw it before the open menu shielded the window from it
    pub mouse: [f32; 2],
    /// where the names (or the ≡ button) were drawn this frame
    pub rects: Vec<[f32; 4]>,
}

/// Height of a menu name's hover pill.
const NAME_H: f32 = 26.0;
const NAME_PAD: f32 = 20.0;

/// How wide the names of `menus` are in a row (what [`header_menus`] takes when they fit).
pub fn menu_names_width(ui: &mut Ui<'_>, menus: &[Menu]) -> f32 {
    menus.iter().map(|m| ui.measure_raw(&crate::i18n::tr(&m.title), 13.0, false) + NAME_PAD + 2.0).sum()
}

/// The program's menus in its header bar, next to the window's buttons: File Edit View ... in a row starting at `x`, centred
/// on `cy`, as many as fit in `max_w` (else one ≡ button that opens all of them). Nothing when the desktop shows the
/// menus itself (`host.menu_bar`) or the program has none. Returns the width taken, so the header can go on after it; a
/// press on a name is the program's own, so count the returned width as "used" for [`integrated`]. The open menu and what
/// it does are the runtime's: the program only implements `App::menus` and `App::menu_action`, as for the desktop's bar.
pub fn header_menus(ui: &mut Ui<'_>, host: &mut Host, menus: &[Menu], x: f32, cy: f32, max_w: f32) -> f32 {
    header_menus_icon(ui, host, menus, x, cy, max_w, "menu")
}

/// [`header_menus`] with the icon of the single button the menus fold into when they do not fit in `max_w` (`0.0` always
/// folds them): "menu" is the three lines, "ellipsis-vertical" the three dots of a browser's toolbar.
pub fn header_menus_icon(ui: &mut Ui<'_>, host: &mut Host, menus: &[Menu], x: f32, cy: f32, max_w: f32, icon: &str) -> f32 {
    host.strip.rects.clear();
    if host.menu_bar || menus.is_empty() {
        host.strip.open = None;
        host.strip.pop = None;
        return 0.0;
    }
    if host.strip.pop.is_none() {
        host.strip.open = None;
    }
    let ink = ui.ink;
    let compact = menu_names_width(ui, menus) > max_w;
    // an open menu shields the window from the pointer: switching by hovering reads the real one
    let pointer = if host.strip.pop.is_some() { host.strip.mouse } else { ui.mouse };
    let mut open: Option<(usize, [f32; 2])> = None;
    let used;
    if compact {
        let r = [x, cy - 15.0, 30.0, 30.0];
        let hov = inside(pointer, r);
        let on = host.strip.open.is_some();
        let wash = ui.ease(0x5712_00FF, if hov || on { 1.0 } else { 0.0 }, 24.0);
        if wash > 0.01 {
            ui.fill(r, 15.0, ink, 0.10 * wash);
        }
        ui.glyph(r[0] + 15.0, cy, 16.0, icon, ink, 0.85);
        if hov && ui.click {
            open = Some((usize::MAX, [x, cy + 19.0]));
        }
        host.strip.rects.push(r);
        used = 30.0;
    } else {
        let mut nx = x;
        for (i, m) in menus.iter().enumerate() {
            let title = crate::i18n::tr(&m.title).into_owned();
            let w = ui.measure_raw(&title, 13.0, false) + NAME_PAD;
            let r = [nx, cy - NAME_H / 2.0, w, NAME_H];
            let hov = inside(pointer, r);
            let on = host.strip.open == Some(i);
            let wash = ui.ease(0x5712_0000 + i as u64, if hov || on { 1.0 } else { 0.0 }, 24.0);
            if wash > 0.01 {
                ui.fill(r, 8.0, ink, if on { 0.12 } else { 0.07 } * wash);
            }
            ui.text_raw(nx + NAME_PAD / 2.0, cy + 4.6, &title, 13.0, false, ink, 0.9, Align::Left);
            // a press opens it; with another one open, the pointer over this name switches to it
            let switch = host.strip.pop.is_some() && host.strip.open.is_some() && !on;
            if hov && (ui.click || switch) && !m.items.is_empty() {
                open = Some((i, [nx, cy + NAME_H / 2.0 + 3.0]));
            }
            host.strip.rects.push(r);
            nx += w + 2.0;
        }
        used = nx - x;
    }
    if let Some((i, at)) = open {
        let items: Vec<Item> = if i == usize::MAX { menus.iter().map(|m| Item::parent(crate::i18n::tr(&m.title).into_owned(), m.items.clone())).collect() } else { menus[i].items.clone() };
        host.strip.pop = Some(PopMenu::new(at, items));
        host.strip.open = Some(i);
        host.redraw = true;
    }
    used
}

/// The runtime calls this before the program draws: an open header menu is over the window, so the program is shielded
/// from the pointer (give the result to [`strip_end`]). A test harness that draws a program itself calls it too.
pub fn strip_begin(ui: &mut Ui<'_>, host: &mut Host) -> Option<crate::popmenu::Held> {
    host.strip.mouse = ui.mouse;
    host.strip.pop.is_some().then(|| crate::popmenu::shield(ui))
}

/// The runtime calls this after the program drew: the open header menu is drawn over everything. Returns the entry picked
/// (the program's `menu_action` takes it).
pub fn strip_end(ui: &mut Ui<'_>, host: &mut Host, held: Option<crate::popmenu::Held>, size: [f32; 2]) -> Option<u32> {
    let (held, pop) = (held?, host.strip.pop.as_mut()?);
    let out = pop.draw(ui, held, size);
    host.redraw = true;
    if out != crate::popmenu::Outcome::Open {
        host.strip.pop = None;
        host.strip.open = None;
    }
    match out {
        crate::popmenu::Outcome::Chosen(id) => Some(id),
        _ => None,
    }
}

/// Width of the border a press on starts a resize.
const BORDER: f32 = 8.0;

use crate::theme::{ChromeColors, ChromeGlyphs, ChromeShape, WinBtn as Button};

/// How much of the top row the window's buttons take at its left and at its right end (logical px) in the desktop's
/// style, as [`integrated`] lays them out: a toolbar in that row starts and ends clear of them.
pub fn button_room(host: &Host) -> [f32; 2] {
    if let Some(c) = &host.appearance.chrome {
        return if c.right { [0.0, c.room()] } else { [c.room(), 0.0] };
    }
    match host.appearance.decor {
        Decor::Mac => [20.0 + 2.0 * 21.0 + 16.0 + 14.0, 0.0],
        Decor::Gnome => [0.0, 12.0 + 24.0 + 2.0 * 32.0 + 10.0],
        Decor::Kde => [0.0, 8.0 + 3.0 * 30.0 + 6.0],
        _ => [0.0, 3.0 * 46.0 + 6.0],
    }
}

/// How far in from the window's right edge the middle of the outermost button there is (0 when they sit at the left): a
/// list that runs up to the edge puts its scroll bar under it, so the two stand in one line.
pub fn edge_button_inset(host: &Host) -> f32 {
    if let Some(c) = &host.appearance.chrome {
        return if c.right { c.margin + c.hit[0] / 2.0 } else { 0.0 };
    }
    match host.appearance.decor {
        Decor::Mac => 0.0,
        Decor::Gnome => 24.0,
        Decor::Kde => 21.0,
        _ => 23.0,
    }
}

/// The buttons of the window in the desktop's style, laid out from the window's `x0..x1` and centred on `cy`. `alpha` fades
/// them (an overlay that hides). Returns true when a press was on one of them.
pub fn controls(ui: &mut Ui<'_>, host: &mut Host, x0: f32, x1: f32, cy: f32, alpha: f32) -> bool {
    let look = host.appearance.clone();
    // the program's own ink: white on a player's black, dark on a light window
    let ink = ui.ink;
    let mut used = false;
    // (button, rectangle) from the desktop's layout
    let themed = look.chrome;
    let buttons: Vec<(Button, [f32; 4])> = if let Some(c) = &themed {
        // the shell's own layout: the same side, order and spacing the compositor uses on a framed window
        let bar = c.shape == ChromeShape::Bar;
        let (bw, bh) = if bar { (c.hit[0], cy * 2.0) } else { (c.hit[0], c.hit[1]) };
        c.order
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let off = c.margin + i as f32 * (bw + c.gap);
                let bx = if c.right { x1 - off - bw } else { x0 + off };
                (*b, [bx, cy - bh / 2.0, bw, bh])
            })
            .collect()
    } else {
        match look.decor {
        Decor::Mac => [Button::Close, Button::Minimize, Button::Maximize].iter().enumerate().map(|(i, b)| (*b, [x0 + 20.0 + i as f32 * 21.0, cy - 8.0, 16.0, 16.0])).collect(),
        Decor::Gnome => [Button::Close, Button::Maximize, Button::Minimize].iter().enumerate().map(|(i, b)| (*b, [x1 - 12.0 - 24.0 - i as f32 * 32.0, cy - 12.0, 24.0, 24.0])).collect(),
        Decor::Kde => [Button::Close, Button::Maximize, Button::Minimize].iter().enumerate().map(|(i, b)| (*b, [x1 - 8.0 - 26.0 - i as f32 * 30.0, cy - 13.0, 26.0, 26.0])).collect(),
        _ => [Button::Close, Button::Maximize, Button::Minimize].iter().enumerate().map(|(i, b)| (*b, [x1 - 46.0 - i as f32 * 46.0, cy - 16.0, 46.0, 32.0])).collect(),
        }
    };
    let any_hover = buttons.iter().any(|(_, r)| ui.hit(*r)) && alpha > 0.3;
    let jelly = themed.is_some_and(|c| c.jelly);
    // (dots grow into buttons while the pointer is over any of them)
    let grow_key = ui.id() * 64 + 63;
    let grow = ui.ease(grow_key, if any_hover { 1.0 } else { 0.0 }, 22.0);
    for (b, r) in buttons {
        // a window of one size has a maximise button that does nothing, and looks it
        let inert = b == Button::Maximize && host.fixed;
        let alpha = if inert { alpha * 0.3 } else { alpha };
        let hov = alpha > 0.3 && ui.hit(r) && !inert;
        let key = ui.id() * 64;
        let wash = ui.ease(key, if hov { 1.0 } else { 0.0 }, 22.0);
        let (mx, my) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        // the theme's window buttons; the traffic lights keep their own plain marks
        let lights = themed.map_or(look.decor == Decor::Mac, |c| c.colors == ChromeColors::Traffic);
        let icon = match b {
            Button::Close => if lights { "x" } else { "window-close" },
            Button::Minimize => if lights { "minus" } else { "window-minimize" },
            Button::Maximize => match (host.maximized, lights) {
                (true, true) => "copy",
                (true, false) => "window-restore",
                (false, true) => "square",
                (false, false) => "window-maximize",
            },
        };
        if let Some(c) = &themed {
            let focused = host.activated;
            let close = b == Button::Close;
            let red = [0.86, 0.30, 0.25];
            let grey = [0.74, 0.74, 0.76];
            let plate_always = !matches!(c.shape, ChromeShape::Flat | ChromeShape::Bar);
            let side = if c.shape == ChromeShape::Bar { r[2].min(r[3]) } else { c.dot };
            let rad = match c.shape {
                ChromeShape::Circle | ChromeShape::Pill | ChromeShape::Dot => side / 2.0,
                ChromeShape::Rounded => side * 0.28,
                ChromeShape::Square => 3.0,
                ChromeShape::Flat => r[2].min(r[3]) * 0.2,
                ChromeShape::Bar => 0.0,
            };
            // (plate colour, plate opacity, glyph colour)
            let (plate, pa, glyph) = match c.colors {
                ChromeColors::Traffic => {
                    let col = if !focused {
                        grey
                    } else {
                        match b {
                            Button::Close => [1.0, 0.37, 0.34],
                            Button::Minimize => [1.0, 0.75, 0.18],
                            Button::Maximize => [0.16, 0.80, 0.26],
                        }
                    };
                    (col, 1.0, [0.25, 0.08, 0.06])
                }
                ChromeColors::Accent => (if focused { look.accent } else { grey }, 1.0, [1.0; 3]),
                ChromeColors::Mono => (ink, 0.10 + 0.10 * wash, ink),
                ChromeColors::CloseRed => {
                    if close {
                        (red, if focused { 1.0 } else { 0.6 }, [1.0; 3])
                    } else {
                        (ink, 0.10 + 0.10 * wash, ink)
                    }
                }
            };
            let (pw, ph) = match c.shape {
                ChromeShape::Bar => (r[2], r[3]),
                ChromeShape::Pill => (side * 1.7, side),
                ChromeShape::Dot => (side * (0.42 + 0.58 * grow), side * (0.42 + 0.58 * grow)),
                _ => (side, side),
            };
            let rad = if c.shape == ChromeShape::Dot { pw / 2.0 } else { rad };
            let plate_r = [mx - pw / 2.0, my - ph / 2.0, pw, ph];
            // jelly controls make opaque plates jelly too (a faint one stays a wash)
            if plate_always && jelly && pa >= 0.99 && alpha >= 0.98 {
                crate::ui::texture::jelly(ui, plate_r, rad, plate, wash);
            } else if plate_always {
                ui.fill(plate_r, rad, plate, pa * alpha);
                if wash > 0.01 {
                    ui.fill(plate_r, rad, [1.0; 3], 0.18 * wash * alpha);
                }
            } else if wash > 0.01 {
                let (col, a) = if close { (red, 0.95) } else { (ink, 0.12) };
                ui.fill(r, rad, col, a * wash * alpha);
            }
            let show = match c.glyphs {
                ChromeGlyphs::Always => true,
                ChromeGlyphs::Hover => any_hover && focused,
                ChromeGlyphs::Never => false,
            };
            if show && (c.shape != ChromeShape::Dot || grow > 0.6) {
                let gc = if plate_always { glyph } else if close && wash > 0.5 { [1.0; 3] } else { ink };
                let plus = c.colors == ChromeColors::Traffic && c.shape == ChromeShape::Circle && b == Button::Maximize;
                let name = if plus { "plus" } else { icon };
                ui.glyph(mx, my, (pw.min(ph) * 0.6).clamp(8.0, 12.0), name, gc, if focused { 0.9 } else { 0.5 } * alpha);
            }
        } else {
        match look.decor {
            Decor::Mac => {
                let c = match b {
                    Button::Close => [1.0, 0.37, 0.34],
                    Button::Minimize => [1.0, 0.75, 0.18],
                    Button::Maximize => [0.16, 0.80, 0.26],
                };
                if jelly && alpha >= 0.98 {
                    crate::ui::texture::jelly(ui, [mx - 6.5, my - 6.5, 13.0, 13.0], 6.5, c, wash);
                } else {
                    ui.fill([mx - 6.5, my - 6.5, 13.0, 13.0], 6.5, c, alpha);
                }
                if any_hover {
                    ui.glyph(mx, my, 9.0, icon, [0.25, 0.08, 0.06], 0.7 * alpha);
                }
            }
            Decor::Gnome => {
                ui.fill([mx - 12.0, my - 12.0, 24.0, 24.0], 12.0, ink, (0.07 + 0.09 * wash) * alpha);
                ui.glyph(mx, my, 11.0, icon, ink, 0.9 * alpha);
            }
            Decor::Kde => {
                // Breeze: a flat glyph, a round wash under the pointer, the close button turns red with a white glyph
                if b == Button::Close && wash > 0.01 {
                    ui.fill([mx - 13.0, my - 13.0, 26.0, 26.0], 13.0, [0.85, 0.27, 0.33], wash * alpha);
                } else if wash > 0.01 {
                    ui.fill([mx - 13.0, my - 13.0, 26.0, 26.0], 13.0, ink, 0.12 * wash * alpha);
                }
                ui.glyph(mx, my, 13.0, icon, if b == Button::Close && wash > 0.5 { [1.0; 3] } else { ink }, 0.9 * alpha);
            }
            _ => {
                if b == Button::Close && wash > 0.01 {
                    ui.fill(r, 0.0, [0.77, 0.17, 0.17], wash * alpha);
                } else if wash > 0.01 {
                    ui.fill(r, 0.0, ink, 0.08 * wash * alpha);
                }
                ui.glyph(mx, my, 11.0, icon, if b == Button::Close && wash > 0.5 { [1.0; 3] } else { ink }, 0.9 * alpha);
            }
        }
        }
        if ui.click && hov {
            used = true;
            match b {
                Button::Close => host.quit = true,
                Button::Minimize => host.minimize = true,
                Button::Maximize => host.toggle_maximize = !host.fixed,
            }
        }
    }
    used
}

/// A whole header across the top of the window (`w` wide): the buttons, the title, a line under it, and the drag area.
/// The height is the desktop's header height (`host.appearance.titlebar`); returns it so the content can start below.
pub fn titlebar(ui: &mut Ui<'_>, host: &mut Host, w: f32, title: &str) -> f32 {
    let look = host.appearance.clone();
    let h = look.titlebar.clamp(28.0, 56.0);
    let ink = ui.ink;
    let cy = h / 2.0;
    ui.fill([0.0, h - 1.0, w, 1.0], 0.0, ink, 0.08);
    let on_button = controls(ui, host, 0.0, w, cy, 1.0);
    let (tx, align) = match look.decor {
        Decor::Win11 | Decor::Aero => (16.0, Align::Left),
        _ => (w / 2.0, Align::Center),
    };
    let max_w = (w - 200.0).max(60.0);
    let mut t = title.to_string();
    while t.chars().count() > 1 && ui.measure_raw(&t, 13.0, true) > max_w {
        t.pop();
    }
    ui.text_raw(tx, cy + 4.5, &t, 13.0, look.decor != Decor::Win11, ink, 0.9, align);
    // a press on the header (not on a button) moves the window; twice maximises it
    if ui.click && !on_button && ui.mouse[1] >= 0.0 && ui.mouse[1] < h && ui.mouse[0] >= 0.0 && ui.mouse[0] < w {
        if ui.double {
            host.toggle_maximize = !host.fixed;
        } else {
            host.drag = true;
        }
    }
    h
}

/// For a program whose content runs up under the title row (a sidebar down the full height, a toolbar in the header): the
/// window's buttons are drawn over it in the desktop's style, and a press on the bare part of the top `bar_h` px moves
/// the window (twice maximises it). Call it last in the frame, after the widgets; `used` says one of them took the press.
/// On a Mac-style desktop the buttons sit at the left, so keep the first 80 px of the sidebar's top clear.
pub fn integrated(ui: &mut Ui<'_>, host: &mut Host, size: [f32; 2], bar_h: f32, used: bool) -> bool {
    let [w, _] = size;
    let on_button = controls(ui, host, 0.0, w, bar_h / 2.0, 1.0);
    let bare = ui.click && !used && !on_button && ui.mouse[1] >= BORDER && ui.mouse[1] < bar_h && ui.mouse[0] >= BORDER && ui.mouse[0] < w - BORDER;
    if bare {
        if ui.double {
            host.toggle_maximize = !host.fixed;
        } else {
            host.drag = true;
        }
    }
    on_button || bare
}

/// Over the edge or corner of the window the pointer shows it can be pulled; a press there starts a resize. Returns
/// true when it did (the press is used up).
pub fn resize_borders(ui: &Ui<'_>, host: &mut Host, size: [f32; 2]) -> bool {
    if host.maximized || host.fixed {
        return false;
    }
    let [x, y] = ui.mouse;
    let [w, h] = size;
    let (l, r, t, b) = (x < BORDER, x > w - BORDER, y < BORDER, y > h - BORDER);
    let edge = match (l, r, t, b) {
        (true, _, true, _) => Edge::TopLeft,
        (_, true, true, _) => Edge::TopRight,
        (true, _, _, true) => Edge::BottomLeft,
        (_, true, _, true) => Edge::BottomRight,
        (true, ..) => Edge::Left,
        (_, true, ..) => Edge::Right,
        (_, _, true, _) => Edge::Top,
        (_, _, _, true) => Edge::Bottom,
        _ => return false,
    };
    host.cursor = Some(match edge {
        Edge::Left | Edge::Right => Cursor::ResizeH,
        Edge::Top | Edge::Bottom => Cursor::ResizeV,
        Edge::TopLeft | Edge::BottomRight => Cursor::ResizeNwse,
        Edge::TopRight | Edge::BottomLeft => Cursor::ResizeNesw,
    });
    if !ui.click {
        return false;
    }
    host.resize = Some(edge);
    true
}
