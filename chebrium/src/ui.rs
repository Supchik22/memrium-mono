//! The immediate-mode widget kit.
//!
//! A program owns a [`State`] (pointer, drag, text editing, running animations) and each frame builds a [`Ui`]
//! over a painter, calls the widgets it wants (`ui.button(..)`, `ui.toggle(..)`, ...) and reads their results.
//! Nothing is retained between frames except what `State` holds, so layout is plain code.
//!
//! ```ignore
//! let dt = state.begin_frame();
//! let mut ui = Ui::new(&mut painter, &mut state, Style::default(), dt);
//! if ui.button([20.0, 20.0, 120.0, 32.0], "Apply", true) { apply(); }
//! let edit_seen = ui.edit_seen;
//! state.end_frame(edit_seen);
//! if state.animating() { request_another_frame(); }
//! ```

use crate::anim::Anims;
use crate::draw::{Align, Draw};
use crate::input::{Key, KeyMods};
use crate::style::Style;
use std::time::Instant;

// (a child of this module so that it can reach what the widgets keep private)
#[path = "texture.rs"]
pub(crate) mod texture;

pub fn inside(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]
}

/// The pointer as [`Ui::hold_input`] put it aside.
#[derive(Clone, Copy, Debug)]
pub struct HeldInput {
    mouse: [f32; 2],
    held: bool,
    click: bool,
    double: bool,
    scroll: f32,
}

/// What a [`Ui::field`] wears besides the text.
#[derive(Clone, Copy, Debug, Default)]
pub struct Field<'a> {
    /// a Lucide sign at the left; the text starts after it
    pub icon: Option<&'a str>,
    /// what to type here, shown while the field is empty
    pub hint: &'a str,
    /// no plate or focus ring of its own (see [`Ui::text_field_bare`])
    pub bare: bool,
    /// dots instead of what is typed
    pub password: bool,
    /// the letters' size, when not the usual one
    pub size: Option<f32>,
}

/// What lives between frames.
/// The pointer's shape over the thing it is on. Widgets ask for one while the pointer is on them (`Ui::want_cursor`); the
/// runtime hands it to the compositor, which draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Default,
    Text,
    Pointer,
    Grab,
    Grabbing,
    Move,
    /// the sides of a column or a window: left-right arrows
    ResizeH,
    ResizeV,
    ResizeNwse,
    ResizeNesw,
    NotAllowed,
    Wait,
    Crosshair,
}

pub struct State {
    /// the shape the widgets of the last frame asked for
    pub cursor: Cursor,
    pub mouse: [f32; 2],
    pub held: bool,
    /// the pointer went down since the last frame
    pub click: bool,
    /// that press was the second of a double click
    pub double: bool,
    /// the modifier keys held right now (kept up to date by the host)
    pub mods: KeyMods,
    /// wheel movement since the last frame, in logical pixels (positive scrolls down)
    pub scroll: f32,
    /// `scroll` comes from a finger (a phone): scroll areas follow it exactly instead of gliding after it
    pub touch: bool,
    last_click: Option<(Instant, [f32; 2])>,
    drag: Option<u64>,
    /// a text field being edited: (field key, text so far)
    edit: Option<(String, String)>,
    /// Enter (true) or Esc (false) was pressed; the field handles it on the next frame
    edit_end: Option<bool>,
    /// the caret (a character index into the text being edited) and the other end of the selection, if any
    edit_cur: usize,
    edit_sel: Option<usize>,
    /// text a Ctrl+C / Ctrl+X in a field wants on the clipboard, and a Ctrl+V that wants the clipboard's text: the runtime
    /// carries both out
    pub clip_out: Option<String>,
    pub want_paste: bool,
    pub anims: Anims,
    last: Option<Instant>,
}

impl Default for State {
    fn default() -> State {
        State { cursor: Cursor::Default, mouse: [-1000.0; 2], held: false, click: false, double: false, mods: KeyMods::default(), scroll: 0.0, touch: false, last_click: None, drag: None, edit: None, edit_end: None, edit_cur: 0, edit_sel: None, clip_out: None, want_paste: false, anims: Anims::default(), last: None }
    }
}

impl State {
    pub fn pointer_move(&mut self, p: [f32; 2]) {
        self.mouse = p;
    }

    pub fn pointer_down(&mut self, p: [f32; 2]) {
        self.mouse = p;
        self.held = true;
        self.click = true;
        let now = Instant::now();
        self.double = self.last_click.is_some_and(|(t, q)| now.duration_since(t).as_millis() < 400 && (q[0] - p[0]).abs() < 6.0 && (q[1] - p[1]).abs() < 6.0);
        // a third quick press starts a new pair
        self.last_click = if self.double { None } else { Some((now, p)) };
    }

    pub fn pointer_scroll(&mut self, dy: f32) {
        self.scroll += dy;
    }

    /// Start editing the text field `key` with `text` already in it (rename on F2, say).
    pub fn begin_edit(&mut self, key: &str, text: &str) {
        self.edit = Some((key.to_string(), text.to_string()));
        // the whole text is selected: typing replaces it (a rename)
        self.edit_cur = text.chars().count();
        self.edit_sel = Some(0);
    }

    pub fn pointer_up(&mut self) {
        self.held = false;
        self.drag = None;
    }

    /// A key press while a text field is being edited. True when it was used.
    pub fn key(&mut self, k: Key, mods: KeyMods) -> bool {
        let Some((_, buf)) = self.edit.as_mut() else { return false };
        let len = buf.chars().count();
        self.edit_cur = self.edit_cur.min(len);
        let byte = |buf: &str, i: usize| buf.char_indices().nth(i).map_or(buf.len(), |(b, _)| b);
        // the selected span, as character indices
        let span = |cur: usize, sel: Option<usize>| sel.map(|a| (a.min(cur), a.max(cur))).filter(|(a, b)| a != b);
        match k {
            Key::Char(c) if mods.ctrl && !mods.alt => match c {
                'a' => {
                    self.edit_sel = Some(0);
                    self.edit_cur = len;
                }
                'c' | 'x' => {
                    if let Some((a, b)) = span(self.edit_cur, self.edit_sel) {
                        self.clip_out = Some(buf[byte(buf, a)..byte(buf, b)].to_string());
                        if c == 'x' {
                            buf.replace_range(byte(buf, a)..byte(buf, b), "");
                            self.edit_cur = a;
                            self.edit_sel = None;
                        }
                    }
                }
                'v' => self.want_paste = true,
                _ => {}
            },
            Key::Char(ch) if !mods.alt => {
                if let Some((a, b)) = span(self.edit_cur, self.edit_sel) {
                    buf.replace_range(byte(buf, a)..byte(buf, b), "");
                    self.edit_cur = a;
                }
                let at = byte(buf, self.edit_cur);
                buf.insert(at, ch);
                self.edit_cur += 1;
                self.edit_sel = None;
            }
            Key::Backspace | Key::Delete => {
                if let Some((a, b)) = span(self.edit_cur, self.edit_sel) {
                    buf.replace_range(byte(buf, a)..byte(buf, b), "");
                    self.edit_cur = a;
                } else if k == Key::Backspace && self.edit_cur > 0 {
                    // Ctrl takes a whole word
                    let mut from = self.edit_cur - 1;
                    if mods.ctrl {
                        let chars: Vec<char> = buf.chars().collect();
                        while from > 0 && chars[from].is_whitespace() {
                            from -= 1;
                        }
                        while from > 0 && !chars[from - 1].is_whitespace() {
                            from -= 1;
                        }
                    }
                    buf.replace_range(byte(buf, from)..byte(buf, self.edit_cur), "");
                    self.edit_cur = from;
                } else if k == Key::Delete && self.edit_cur < len {
                    buf.replace_range(byte(buf, self.edit_cur)..byte(buf, self.edit_cur + 1), "");
                }
                self.edit_sel = None;
            }
            Key::Left | Key::Right | Key::Home | Key::End => {
                let to = match k {
                    Key::Left => match span(self.edit_cur, self.edit_sel) {
                        Some((a, _)) if !mods.shift => a,
                        _ => self.edit_cur.saturating_sub(1),
                    },
                    Key::Right => match span(self.edit_cur, self.edit_sel) {
                        Some((_, b)) if !mods.shift => b,
                        _ => (self.edit_cur + 1).min(len),
                    },
                    Key::Home => 0,
                    _ => len,
                };
                if mods.shift {
                    self.edit_sel.get_or_insert(self.edit_cur);
                } else {
                    self.edit_sel = None;
                }
                self.edit_cur = to;
            }
            Key::Enter => self.edit_end = Some(true),
            Key::Esc => self.edit_end = Some(false),
            _ => {}
        }
        true
    }

    /// Text from the clipboard goes into the field being edited (one line: line breaks become spaces).
    pub fn insert_text(&mut self, text: &str) -> bool {
        let Some((_, buf)) = self.edit.as_mut() else { return false };
        let clean: String = text.chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
        let len = buf.chars().count();
        let cur = self.edit_cur.min(len);
        let byte = |buf: &str, i: usize| buf.char_indices().nth(i).map_or(buf.len(), |(b, _)| b);
        let (a, b) = match self.edit_sel.map(|s| (s.min(cur), s.max(cur))) {
            Some((a, b)) if a != b => (a, b),
            _ => (cur, cur),
        };
        buf.replace_range(byte(buf, a)..byte(buf, b), &clean);
        self.edit_cur = a + clean.chars().count();
        self.edit_sel = None;
        true
    }

    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }

    /// Seconds since the previous frame (at most 50 ms, so a stall does not make things jump).
    pub fn begin_frame(&mut self) -> f32 {
        let now = Instant::now();
        let dt = self.last.map_or(0.016, |t| now.duration_since(t).as_secs_f32()).min(0.05);
        self.last = Some(now);
        self.cursor = Cursor::Default;
        dt
    }

    /// Call after the widgets: drops an edit whose field was not drawn and consumes the click.
    pub fn end_frame(&mut self, edit_seen: bool) {
        if !edit_seen {
            self.edit = None;
            self.edit_end = None;
        }
        if !self.held {
            self.drag = None;
        }
        self.click = false;
        self.double = false;
        self.scroll = 0.0;
    }

    /// Is something still moving? When not, the program may stop drawing until the next input.
    pub fn animating(&mut self) -> bool {
        let moving = self.anims.take_moving();
        if !moving {
            self.last = None;
        }
        moving || self.drag.is_some()
    }
}

pub struct Ui<'a> {
    pub d: &'a mut dyn Draw,
    pub mouse: [f32; 2],
    pub held: bool,
    pub click: bool,
    pub double: bool,
    pub mods: KeyMods,
    pub scroll: f32,
    /// the scroll comes from a finger (see `State::touch`)
    pub touch: bool,
    drag: &'a mut Option<u64>,
    edit: &'a mut Option<(String, String)>,
    edit_end: &'a mut Option<bool>,
    edit_cur: &'a mut usize,
    edit_sel: &'a mut Option<usize>,
    /// the field being edited was drawn this frame (otherwise its page is gone and the edit is dropped)
    pub edit_seen: bool,
    pub ink: [f32; 3],
    pub accent: [f32; 3],
    pub dark: bool,
    /// how switches, sliders and pickers are built (the desktop's choice)
    pub controls: crate::style::Controls,
    /// the colour the next widgets use instead of the accent (see `tinted`)
    tint: Option<[f32; 3]>,
    next: u64,
    /// the text field being drawn hides what is typed (a password)
    mask: bool,
    /// the field draws no plate of its own (it sits on one the program drew: a glass composer)
    bare: bool,
    /// the size of the letters in a text field
    field_text: f32,
    /// where a field's text starts, from its left edge
    field_lead: f32,
    /// a control changed a value this frame
    pub changed: bool,
    anim: &'a mut Anims,
    cursor: &'a mut Cursor,
    pub(crate) dt: f32,
}

impl<'a> Ui<'a> {
    pub fn new(d: &'a mut dyn Draw, state: &'a mut State, style: Style, dt: f32) -> Ui<'a> {
        let State { mouse, held, click, double, mods, scroll, touch, drag, edit, edit_end, edit_cur, edit_sel, anims, cursor, .. } = state;
        Ui { d, mouse: *mouse, held: *held, click: *click, double: *double, mods: *mods, scroll: *scroll, touch: *touch, drag, edit, edit_end, edit_cur, edit_sel, edit_seen: false, ink: style.ink, accent: style.accent, dark: style.dark, controls: style.controls, tint: None, next: 0, mask: false, bare: false, field_text: 12.5, field_lead: 9.0, changed: false, anim: anims, cursor, dt }
    }

    /// Start editing the text field `key` with `text` already in it (rename on F2, say).
    pub fn begin_edit(&mut self, key: &str, text: &str) {
        *self.edit = Some((key.to_string(), text.to_string()));
        *self.edit_cur = text.chars().count();
        *self.edit_sel = Some(0);
    }

    /// Is some text field being edited?
    /// The text of field `key` as it is being typed (None when that field is not being edited): a filter that narrows
    /// a list with every letter reads it, while `text_field` itself hands the text over only on Enter.
    pub fn edit_text(&self, key: &str) -> Option<&str> {
        self.edit.as_ref().filter(|(k, _)| k == key).map(|(_, t)| t.as_str())
    }

    /// Stop editing whatever field is being edited, keeping its old value (the program moved on: another folder).
    pub fn end_edit(&mut self) {
        *self.edit = None;
    }

    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }

    /// Ask for a pointer shape while the pointer is on something (the first ask of a frame wins, except that a text
    /// beam beats a hand).
    pub fn want_cursor(&mut self, c: Cursor) {
        if *self.cursor == Cursor::Default || c == Cursor::Text {
            *self.cursor = c;
        }
    }

    /// Glide a value towards `target` (a sliding highlight, a switch knob ...): `speed` is how fast, per second.
    pub fn ease(&mut self, key: u64, target: f32, speed: f32) -> f32 {
        let motion = self.style_rules().map_or(1.0, |s| s.motion);
        self.anim.ease(key, target, speed * motion, self.dt)
    }

    /// What the style file says for this window's light or dark, when there is one.
    pub fn style_rules(&self) -> Option<&'static crate::stylesheet::Rules> {
        self.controls.sheet.map(|s| s.rules(self.dark))
    }

    /// A colour of the style file worked out for this window, as (colour, alpha).
    pub fn style_colour(&self, c: &crate::stylesheet::Colour) -> ([f32; 3], f32) {
        c.resolve(self.accent, self.ink)
    }

    fn style_fill(&mut self, r: [f32; 4], radius: f32, c: &crate::stylesheet::Colour, fade: f32) {
        let (rgb, a) = self.style_colour(c);
        self.fill(r, radius, rgb, a * fade);
    }

    /// Draw `f` in the looks of a place the style file can speak of by name (`slider.volume { }`); `usual` is what the
    /// program gives it when the file says nothing.
    pub fn place<R>(&mut self, name: &str, usual: crate::design::Variant, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.controls;
        self.controls = usual.apply(saved);
        if let Some(p) = self.style_rules().and_then(|s| s.places.iter().find(|p| p.name == name)) {
            if let Some(slider) = p.slider {
                self.controls.parts[0] = slider;
            }
            if let Some(switch) = p.switch {
                self.controls.switch = switch;
            }
        }
        let tint = self.style_rules().and_then(|s| s.places.iter().find(|p| p.name == name)?.colour.clone());
        let accent = self.accent;
        if let Some(c) = tint {
            self.accent = self.style_colour(&c).0;
        }
        let out = f(self);
        self.accent = accent;
        self.controls = saved;
        out
    }

    /// Something drawn this frame moves on its own (a wave, a spinner): the host draws the next frame too.
    pub fn keep_moving(&mut self) {
        self.anim.keep_moving();
    }

    /// A value kept between frames under `key` (none yet: `start`), set to what `step` makes of it.
    pub fn keep(&mut self, key: u64, start: f32, step: impl FnOnce(f32) -> f32) -> f32 {
        let v = step(self.anim.get(key).unwrap_or(start));
        self.anim.set(key, v);
        v
    }

    /// Seconds since the previous frame: a program's own springs step by it.
    pub fn dt(&self) -> f32 {
        self.dt
    }

    /// Device pixels per logical pixel.
    pub fn px(&self) -> f32 {
        self.d.device_scale().max(0.25)
    }

    /// A logical coordinate moved onto the nearest device pixel boundary: an edge there is drawn crisp, not smeared
    /// over two pixels.
    pub fn on_grid(&self, v: f32) -> f32 {
        let s = self.px();
        (v * s).round() / s
    }

    /// A rectangle whose four edges sit on device pixel boundaries.
    pub fn grid_rect(&self, r: [f32; 4]) -> [f32; 4] {
        let (x0, y0, x1, y1) = (self.on_grid(r[0]), self.on_grid(r[1]), self.on_grid(r[0] + r[2]), self.on_grid(r[1] + r[3]));
        [x0, y0, x1 - x0, y1 - y0]
    }

    /// `n` whole device pixels, in logical pixels (at least one).
    pub fn dev_px(&self, n: f32) -> f32 {
        let s = self.px();
        (n * s).round().max(1.0) / s
    }

    /// Jump an eased value to `value` with no glide.
    pub fn snap(&mut self, key: u64, value: f32) {
        self.anim.set(key, value);
    }

    /// A value a widget keeps under `key` (set with `snap`, or the current point of an `ease`).
    pub fn recall(&self, key: u64) -> Option<f32> {
        self.anim.get(key)
    }

    /// A drag of a widget's own (a scrollbar's thumb): a press on `hot` makes `key` the thing being dragged, so no other
    /// control takes the pointer, and this is true for as long as the button stays down. `key` must not clash with the
    /// small numbers `id` hands out (use high bits).
    pub fn grab(&mut self, key: u64, hot: [f32; 4]) -> bool {
        if self.click && self.hit(hot) {
            *self.drag = Some(key);
        }
        self.held && *self.drag == Some(key)
    }

    /// Is the widget under `key` being dragged right now (see `grab`)?
    pub fn grabbed(&self, key: u64) -> bool {
        self.held && *self.drag == Some(key)
    }

    pub fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Is the pointer over `r`?
    pub fn hit(&self, r: [f32; 4]) -> bool {
        inside(self.mouse, r)
    }

    pub fn fill(&mut self, r: [f32; 4], radius: f32, c: [f32; 3], alpha: f32) {
        self.d.fill(r, radius, c, alpha);
    }

    pub fn grad(&mut self, r: [f32; 4], radius: f32, top: [f32; 3], bot: [f32; 3], alpha: f32) {
        self.d.grad(r, radius, top, bot, alpha);
    }

    pub fn glyph(&mut self, cx: f32, cy: f32, size: f32, name: &str, c: [f32; 3], a: f32) {
        self.d.glyph(cx, cy, size, name, c, a);
    }

    /// A line of text in the language in use: `t` is the English text (its key in the catalogue). Text that is data (a
    /// file name, a title, a number) goes through `text_raw`, which shows it as it is.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, y: f32, t: &str, size: f32, bold: bool, c: [f32; 3], a: f32, align: Align) {
        let shown = crate::i18n::tr(t);
        self.d.text(x, y, &shown, size, bold, c, a, align);
    }

    /// Text that is shown exactly as it is: names, titles, times, anything typed by the user.
    #[allow(clippy::too_many_arguments)]
    pub fn text_raw(&mut self, x: f32, y: f32, t: &str, size: f32, bold: bool, c: [f32; 3], a: f32, align: Align) {
        self.d.text(x, y, t, size, bold, c, a, align);
    }

    /// Width of `t` in the language in use.
    pub fn measure(&mut self, t: &str, size: f32, bold: bool) -> f32 {
        let shown = crate::i18n::tr(t);
        self.d.measure(&shown, size, bold)
    }

    /// Width of text shown as it is.
    pub fn measure_raw(&mut self, t: &str, size: f32, bold: bool) -> f32 {
        self.d.measure(t, size, bold)
    }

    /// A panel of glass for what floats over content (a control pill, a tooltip): over the program's own picture it
    /// blurs and bends what is behind it. (The software painter cannot see other windows; the shell frosts those.)
    /// A menu's sheet of glass; false where there is none and the menu is to paint its own (see `Draw::menu_glass`).
    pub fn menu_glass(&mut self, r: [f32; 4], radius: f32, strength: f32) -> bool {
        self.d.menu_glass(r, radius, strength, self.dark)
    }

    /// Frosted glass with no shadow round it; false when the painter or the theme has none.
    pub fn bare_glass(&mut self, r: [f32; 4], radius: f32, strength: f32) -> bool {
        self.d.bare_glass(r, radius, strength, self.dark)
    }

    pub fn glass(&mut self, r: [f32; 4], radius: f32, strength: f32) {
        self.d.glass(r, radius, strength, self.dark);
    }

    /// The controls are the `Jelly` texture: the widgets that draw themselves (a checkbox, a radio, a menu's highlight, a
    /// selected row ...) are jelly too.
    pub fn is_jelly(&self) -> bool {
        self.controls.kind == crate::style::ControlKind::Jelly
    }

    /// Clip what follows to `r` until `pop_clip` (clips nest).
    pub fn push_clip(&mut self, r: [f32; 4]) {
        self.d.push_clip(r);
    }

    pub fn pop_clip(&mut self) {
        self.d.pop_clip();
    }

    /// Draw (a part of) a picture into `r`.
    pub fn picture(&mut self, r: [f32; 4], pic: &std::sync::Arc<crate::picture::Pic>, src: [f32; 4], alpha: f32) {
        self.d.picture(r, pic, src, alpha);
    }

    /// The corner of a button of this size: a pill at full roundness, squarer as Roundness goes down (like the knobs).
    fn button_radius(&self, r: [f32; 4]) -> f32 {
        self.controls.radius(r[2].min(r[3]) / 2.0)
    }

    /// The box a group of rows sits in, in the texture of the controls.
    pub fn card(&mut self, r: [f32; 4], radius: f32) {
        texture::card(self, r, radius);
    }

    pub fn button(&mut self, r: [f32; 4], label: &str, primary: bool) -> bool {
        let hov = self.hit(r);
        if hov {
            self.want_cursor(Cursor::Pointer);
        }
        let rad = self.button_radius(r);
        if self.controls.parts[3] != 0 {
            let colour = self.button_look(r, rad, primary, hov);
            self.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + 4.5, label, 12.5, primary, colour, 0.95, Align::Center);
        } else if texture::is_textured(self.controls.kind) {
            let key = self.id() * 64 + 11;
            let k = self.ease(key, if hov { 1.0 } else { 0.0 }, 22.0);
            texture::button(self, r, rad, primary, k);
            let (colour, a) = if primary { (texture::on_solid(self), 1.0) } else { (self.ink, 0.95) };
            self.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + 4.5, label, 12.5, primary, colour, a, Align::Center);
        } else if primary {
            self.fill(r, rad, self.accent, if hov { 0.95 } else { 0.85 });
            self.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + 4.5, label, 12.5, true, [1.0; 3], 1.0, Align::Center);
        } else {
            self.fill(r, rad, self.ink, if hov { 0.14 } else { 0.08 });
            self.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + 4.5, label, 12.5, false, self.ink, 0.95, Align::Center);
        }
        self.click && hov
    }

    /// Let nothing drawn from now on feel the pointer or the wheel (what lies under a [`crate::design::confirm`]); give
    /// what this returns back to [`Ui::release_input`].
    pub fn hold_input(&mut self) -> HeldInput {
        let held = HeldInput { mouse: self.mouse, held: self.held, click: self.click, double: self.double, scroll: self.scroll };
        (self.mouse, self.held, self.click, self.double, self.scroll) = ([-1.0e6; 2], false, false, false, 0.0);
        held
    }

    pub fn release_input(&mut self, h: HeldInput) {
        (self.mouse, self.held, self.click, self.double, self.scroll) = (h.mouse, h.held, h.click, h.double, h.scroll);
    }

    /// A button that destroys something (Delete, Remove): filled with the danger colour, whatever the accent.
    pub fn danger_button(&mut self, r: [f32; 4], label: &str) -> bool {
        let usual = (self.accent, self.tint);
        (self.accent, self.tint) = (crate::style::danger(), None);
        let clicked = self.button(r, label, true);
        (self.accent, self.tint) = usual;
        clicked
    }

    /// A button with a Lucide glyph before its label (the glyph alone when the label is empty).
    pub fn icon_button(&mut self, r: [f32; 4], glyph: &str, label: &str, primary: bool) -> bool {
        let hov = self.hit(r);
        if hov {
            self.want_cursor(Cursor::Pointer);
        }
        let mut colour = if primary { texture::on_solid(self) } else { self.ink };
        let rad = self.button_radius(r);
        if self.controls.parts[3] != 0 {
            colour = self.button_look(r, rad, primary, hov);
        } else if texture::is_textured(self.controls.kind) {
            let key = self.id() * 64 + 12;
            let k = self.ease(key, if hov { 1.0 } else { 0.0 }, 22.0);
            texture::button(self, r, rad, primary, k);
        } else if primary {
            self.fill(r, rad, self.accent, if hov { 0.95 } else { 0.85 });
        } else {
            self.fill(r, rad, self.ink, if hov { 0.14 } else { 0.08 });
        }
        let (gw, gap) = (15.0, if label.is_empty() { 0.0 } else { 7.0 });
        // a label that is too long for the button is cut short
        let room = r[2] - gw - gap - 14.0;
        let mut label = label.to_string();
        if !label.is_empty() && self.measure(&label, 12.5, primary) > room {
            while label.chars().count() > 1 && self.measure(&format!("{label}…"), 12.5, primary) > room {
                label.pop();
            }
            label.push('…');
        }
        let label = label.as_str();
        let tw = if label.is_empty() { 0.0 } else { self.measure(label, 12.5, primary) };
        let x0 = r[0] + ((r[2] - (gw + gap + tw)) / 2.0).max(4.0);
        let cy = r[1] + r[3] / 2.0;
        self.glyph(x0 + gw / 2.0, cy, gw, glyph, colour, if primary { 1.0 } else { 0.9 });
        if !label.is_empty() {
            self.text(x0 + gw + gap, cy + 4.5, label, 12.5, primary, colour, if primary { 1.0 } else { 0.95 }, Align::Left);
        }
        self.click && hov
    }

    /// A text field that shows dots instead of what is typed.
    pub fn password_field(&mut self, r: [f32; 4], key: &str, value: &mut String) -> bool {
        self.mask = true;
        let changed = self.text_field(r, key, value);
        self.mask = false;
        changed
    }

    /// A text field without a plate or focus ring of its own: only the text, the selection and the caret. For a field
    /// that sits on a panel the program draws itself (a glass composer, a search pill).
    pub fn text_field_bare(&mut self, r: [f32; 4], key: &str, value: &mut String) -> bool {
        self.bare = true;
        let changed = self.text_field(r, key, value);
        self.bare = false;
        changed
    }

    /// [`Ui::text_field_bare`] with letters of `size` px instead of the usual 12.5.
    pub fn text_field_bare_sized(&mut self, r: [f32; 4], key: &str, value: &mut String, size: f32) -> bool {
        let usual = std::mem::replace(&mut self.field_text, size);
        let changed = self.text_field_bare(r, key, value);
        self.field_text = usual;
        changed
    }

    /// A field for a number that also takes arithmetic: `5+5`, `5/8`, `(2+3)*4`, `2^10`, `sqrt(2)`, `pi/4`, a comma or a
    /// point as the decimal mark (see [`crate::calc`]). It shows the value with `unit` after it; while it is being typed,
    /// an expression's result is shown greyed at the right end, and Enter (or a click elsewhere) puts the result, kept
    /// within `min..=max`, into `v`. Something that is not a number or an expression leaves `v` as it was. True when `v`
    /// changed.
    #[allow(clippy::too_many_arguments)]
    pub fn number_field(&mut self, r: [f32; 4], key: &str, v: &mut f32, min: f32, max: f32, unit: &str) -> bool {
        let mut text = format!("{}{}", fmt_num(*v), unit);
        let mut out = false;
        if self.text_field(r, key, &mut text) {
            if let Some(x) = crate::calc::eval_field(&text, unit) {
                let x = (x as f32).clamp(min.min(max), max.max(min));
                if x != *v {
                    *v = x;
                    out = true;
                    self.changed = true;
                }
            }
        }
        // the result of what is being typed, before it is applied
        if let Some(typed) = self.edit_text(key).map(str::to_string) {
            if crate::calc::is_expression(&typed) {
                if let Some(x) = crate::calc::eval_field(&typed, unit) {
                    let shown = format!("= {}{}", fmt_result(x), unit);
                    let ink = self.ink;
                    self.text_raw(r[0] + r[2] - 9.0, r[1] + r[3] / 2.0 + 4.5, &shown, 12.5, false, ink, 0.45, Align::Right);
                }
            }
        }
        out
    }

    /// A [`Ui::text_field`] dressed as [`Field`] says: a sign at its left and a hint that shows while nothing is typed,
    /// focused or not. Draw hints through this, not over a field: the text and the caret start where the hint does.
    pub fn field(&mut self, r: [f32; 4], key: &str, value: &mut String, f: Field<'_>) -> bool {
        let lead = if f.icon.is_some() { 36.0 } else { 9.0 };
        let size = f.size.unwrap_or(self.field_text);
        let usual = (self.field_lead, self.field_text, self.bare, self.mask);
        (self.field_lead, self.field_text, self.bare, self.mask) = (lead, size, usual.2 || f.bare, usual.3 || f.password);
        let changed = self.text_field(r, key, value);
        (self.field_lead, self.field_text, self.bare, self.mask) = usual;
        let (ink, mid) = (self.ink, r[1] + r[3] / 2.0);
        if let Some(icon) = f.icon {
            self.glyph(r[0] + 18.0, mid, 15.0, icon, ink, 0.5);
        }
        if self.edit_text(key).unwrap_or(value).is_empty() {
            self.text_raw(r[0] + lead, mid + 4.5, f.hint, size, false, ink, 0.45, Align::Left);
        }
        changed
    }

    /// The [`Ui::field`] every search wears: a magnifier and a hint.
    pub fn search_field(&mut self, r: [f32; 4], key: &str, value: &mut String, hint: &str) -> bool {
        self.field(r, key, value, Field { icon: Some("search"), hint, ..Field::default() })
    }

    /// A single-line text field. Click to edit, Enter or a click elsewhere to apply, Esc to cancel.
    pub fn text_field(&mut self, r: [f32; 4], key: &str, value: &mut String) -> bool {
        let size = self.field_text;
        let mut changed = false;
        let mut active = self.edit.as_ref().is_some_and(|(k, _)| k == key);
        if active {
            match self.edit_end.take() {
                Some(true) => {
                    if let Some((_, buf)) = self.edit.take() {
                        changed = buf != *value;
                        if changed {
                            *value = buf;
                        }
                    }
                    active = false;
                }
                Some(false) => {
                    *self.edit = None;
                    active = false;
                }
                None => {}
            }
        }
        let hov = self.hit(r);
        if hov {
            self.want_cursor(Cursor::Text);
        }
        if self.click {
            if hov && !active {
                *self.edit = Some((key.to_string(), value.clone()));
                *self.edit_cur = value.chars().count();
                *self.edit_sel = None;
                active = true;
            } else if hov && active {
                // a click inside puts the caret between the letters nearest to it
                if let Some((_, buf)) = self.edit.clone() {
                    let want = self.mouse[0] - (r[0] + self.field_lead);
                    let mut best = (f32::MAX, 0usize);
                    let n = buf.chars().count();
                    for i in 0..=n {
                        let prefix: String = buf.chars().take(i).collect();
                        let w = if self.mask { self.measure_raw(&"•".repeat(i), size, false) } else { self.measure_raw(&prefix, size, false) };
                        if (w - want).abs() < best.0 {
                            best = ((w - want).abs(), i);
                        }
                    }
                    *self.edit_cur = best.1;
                    *self.edit_sel = None;
                }
            } else if !hov && active {
                if let Some((_, buf)) = self.edit.take() {
                    changed |= buf != *value;
                    if buf != *value {
                        *value = buf;
                    }
                }
                active = false;
            }
        }
        if active {
            self.edit_seen = true;
        }
        if let (false, Some(s)) = (self.bare, self.style_rules()) {
            let rad = s.field_radius.min(r[3] / 2.0);
            if active {
                self.style_fill([r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0], rad + 1.5, &s.field_focus, 1.0);
                let page = crate::design::Tonal::new(self.accent, self.dark).surface;
                self.fill(r, rad, page, 1.0);
            }
            let fill = self.style_colour(if active || hov { &s.field_hover } else { &s.field_bg });
            self.hairline(r, rad, s.field_border.as_ref().filter(|_| !active), fill);
        } else if !self.bare {
            if active {
                self.fill([r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0], 8.0, self.accent, 0.55);
            }
            let rad = self.controls.radius(r[2].min(r[3]) / 2.0).min(r[3] / 2.0);
            if self.controls.parts[4] != 0 {
                self.field_look(r, rad, hov || active);
            } else if texture::is_textured(self.controls.kind) {
                texture::field(self, r, rad, hov || active);
            } else {
                self.fill(r, rad, self.ink, if active || hov { 0.12 } else { 0.07 });
            }
        }
        let hide = |s: &str, mask: bool| if mask { "•".repeat(s.chars().count()) } else { s.to_string() };
        let mask = self.mask;
        match (active, self.edit.clone()) {
            (true, Some((_, buf))) => {
                let len = buf.chars().count();
                let cur = (*self.edit_cur).min(len);
                let before = |n: usize| -> String { hide(&buf.chars().take(n).collect::<String>(), mask) };
                let x0 = r[0] + self.field_lead;
                // the selection, then the text, then the caret
                if let Some(a) = *self.edit_sel {
                    let (lo, hi) = (a.min(cur), a.max(cur).min(len));
                    if lo != hi {
                        let (xa, xb) = (x0 + self.measure_raw(&before(lo), size, false), x0 + self.measure_raw(&before(hi), size, false));
                        self.fill([xa, r[1] + 4.0, xb - xa, r[3] - 8.0], 3.0, self.accent, 0.4);
                    }
                }
                self.text_raw(x0, r[1] + r[3] / 2.0 + 4.5, &hide(&buf, mask), size, false, self.ink, 0.95, Align::Left);
                let cx = x0 + self.measure_raw(&before(cur), size, false);
                self.fill([cx, r[1] + 5.0, 1.5, r[3] - 10.0], 0.0, self.ink, 0.9);
            }
            _ => self.text_raw(r[0] + self.field_lead, r[1] + r[3] / 2.0 + 4.5, &hide(value, mask), size, false, self.ink, 0.95, Align::Left),
        }
        if changed {
            self.changed = true;
        }
        changed
    }

    /// A slider whose track shows what the value does: `colour(t)` is the colour at position `t` (0 .. 1).
    pub fn gradient_slider(&mut self, r: [f32; 4], v: &mut f32, colour: &dyn Fn(f32) -> [f32; 3]) {
        let id = self.id();
        let hot = [r[0] - 8.0, r[1] - 8.0, r[2] + 16.0, r[3] + 16.0];
        if self.click && self.hit(hot) {
            *self.drag = Some(id);
        }
        if self.held && *self.drag == Some(id) {
            let nv = ((self.mouse[0] - r[0]) / r[2]).clamp(0.0, 1.0);
            if (nv - *v).abs() > 1e-4 {
                *v = nv;
                self.changed = true;
            }
        }
        // round ends as wide as the track is high, and a step every few px between them (fine enough to read as a gradient;
        // the steps overlap by a hair so no seams show)
        let cap = (r[3] / 2.0).min(r[2] / 2.0);
        self.fill([r[0], r[1], 2.0 * cap, r[3]], cap, colour(0.0), 1.0);
        self.fill([r[0] + r[2] - 2.0 * cap, r[1], 2.0 * cap, r[3]], cap, colour(1.0), 1.0);
        let body = r[2] - 2.0 * cap;
        let n = (body / 5.0).ceil().clamp(1.0, 90.0);
        let sw = body / n;
        for i in 0..n as usize {
            let x = r[0] + cap + i as f32 * sw;
            let over = if i + 1 < n as usize { 0.8 } else { 0.0 };
            self.fill([x, r[1], sw + over, r[3]], 0.0, colour((x + sw / 2.0 - r[0]) / r[2]), 1.0);
        }
        let kx = r[0] + r[2] * v.clamp(0.0, 1.0);
        let cy = r[1] + r[3] / 2.0;
        self.fill([kx - 11.0, cy - 11.0, 22.0, 22.0], 11.0, [0.0; 3], 0.20);
        if self.is_jelly() {
            let white = texture::jelly_white(self.dark);
            texture::jelly(self, [kx - 10.0, cy - 10.0, 20.0, 20.0], 10.0, white, 0.0);
        } else {
            self.fill([kx - 10.0, cy - 10.0, 20.0, 20.0], 10.0, [1.0; 3], 1.0);
        }
        self.fill([kx - 7.0, cy - 7.0, 14.0, 14.0], 7.0, colour(*v), 1.0);
    }

    /// The colour for a kind of thing: the accent, or with several accents its own.
    pub fn tone(&self, tone: crate::style::Tone) -> [f32; 3] {
        self.controls.tone(self.accent, tone)
    }

    /// Run `f` with the controls it draws in the colour of `tone` (switches, sliders, pickers).
    pub fn tinted<R>(&mut self, tone: crate::style::Tone, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.tint;
        self.tint = Some(self.tone(tone));
        let r = f(self);
        self.tint = saved;
        r
    }

    /// Like `tinted`, with a colour at hand.
    pub fn tinted_with<R>(&mut self, colour: [f32; 3], f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.tint;
        self.tint = Some(colour);
        let r = f(self);
        self.tint = saved;
        r
    }

    fn accent_now(&self) -> [f32; 3] {
        self.tint.unwrap_or(self.accent)
    }

    fn flat(&self) -> bool {
        self.controls.kind == crate::style::ControlKind::Flat
    }

    /// A groove sunk into the surface (a switch's track, a slider's rail): a darker bed with its upper edge in shade, and
    /// the accent over it as far as `filled` (0..1) of its length. Flat controls have a plain fill instead.
    fn groove(&mut self, r: [f32; 4], radius: f32, filled: f32) {
        let radius = self.controls.radius(radius);
        if texture::is_textured(self.controls.kind) {
            texture::groove(self, r, radius, filled);
            return;
        }
        if self.flat() {
            self.fill(r, radius, self.ink, 0.22 * (1.0 - filled));
            if filled > 0.0 {
                self.fill(r, radius, self.accent_now(), filled);
            }
            return;
        }
        // (in the dark a pale bed: a black one disappears into a dark card, and an off switch could not be seen)
        let (bed, a) = if self.dark { ([1.0, 1.0, 1.0], 0.16) } else { (self.ink, 0.17) };
        // sunk in: the bed darker towards its upper edge, as one gradient over the groove's own shape (a separate band
        // of shade could not follow the curve of the ends and would stop in a visible step)
        let depth = self.controls.depth.min(1.2);
        let top = bed.map(|v| v * (1.0 - (if self.dark { 0.45 } else { 0.6 }) * depth.min(1.0)));
        self.grad(r, radius, top, bed, a * (1.0 + 0.25 * depth));
        if filled > 0.0 {
            self.fill(r, radius, self.accent_now(), filled);
        }
    }

    /// The accent in a slider's groove up to where its knob is.
    fn groove_fill(&mut self, r: [f32; 4], radius: f32) {
        if r[2] < 1.0 {
            return;
        }
        let radius = self.controls.radius(radius);
        let a = self.accent_now();
        if texture::is_textured(self.controls.kind) {
            texture::groove_fill(self, [r[0], r[1], r[2].max(radius * 2.0), r[3]], radius);
        } else if self.flat() {
            self.fill([r[0], r[1], r[2].max(radius * 2.0), r[3]], radius, a, 1.0);
        } else {
            // sunk like the groove: darker towards the upper edge, one gradient over its own shape
            let k = 1.0 - 0.16 * self.controls.depth.min(1.2);
            self.grad([r[0], r[1], r[2].max(radius * 2.0), r[3]], radius, a.map(|v| v * k), a, 1.0);
        }
    }

    /// A knob `w` wide and `h` tall: a disc when they are equal, a squashed pill when it is wider (slim controls).
    fn knob_wh(&mut self, c: [f32; 2], w: f32, h: f32, wash: f32) {
        let r = [c[0] - w / 2.0, c[1] - h / 2.0, w, h];
        if self.flat() {
            let rad = self.controls.radius(h / 2.0);
            self.fill(r, rad, [0.0; 3], 0.18);
            self.fill([r[0] + 1.0, r[1] + 1.0, w - 2.0, h - 2.0], (rad - 1.0).max(0.0), [1.0; 3], 1.0);
            return;
        }
        let (face, ring, shadow) = if self.dark { ([0.72, 0.76, 0.82], [0.88, 0.91, 0.95], ([0.0, 0.0, 0.0], 0.42)) } else { ([0.93, 0.95, 0.97], [1.0, 1.0, 1.0], ([0.30, 0.38, 0.46], 0.30)) };
        let wsh = self.ease(0x4b0b + (c[1] as u64) * 4096 + (c[0] as u64 / 64), wash, 20.0);
        if texture::is_textured(self.controls.kind) {
            texture::knob(self, r, wsh);
            return;
        }
        let (round, depth) = (self.controls.round, self.controls.depth);
        crate::retro::key_body_shaped(self, r, face, ring, shadow, wsh, 0.0, round, depth);
    }

    /// Draw what `f` draws with the sliders and switches of `variant`, then go back to the look there was.
    pub fn variant<R>(&mut self, variant: crate::design::Variant, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.controls;
        self.controls = variant.apply(saved);
        let out = f(self);
        self.controls = saved;
        out
    }

    pub fn toggle(&mut self, x: f32, y: f32, on: &mut bool) {
        // it takes the place of a 44 x 24 switch whatever its thickness: the track is lower when slim (centred in that
        // place) and the knob a squashed pill
        let hit = [x, y, 44.0, 24.0];
        let (tw, th) = (self.controls.thick(40.0, 44.0), self.controls.thick(16.0, 24.0));
        let r = [x + (44.0 - tw) / 2.0, y + (24.0 - th) / 2.0, tw, th];
        let hov = self.hit(hit);
        if hov {
            self.want_cursor(Cursor::Pointer);
        }
        let key = self.id() * 64;
        let t = self.ease(key, if *on { 1.0 } else { 0.0 }, 16.0);
        // a groove that fills with the accent as the knob goes over, and a round domed knob like a key of the calculator
        let saved = self.tint;
        if self.tint.is_none() {
            self.tint = Some(self.tone(crate::style::Tone::Success));
        }
        if crate::playful::is_switch(self.controls.switch) {
            let acc = self.accent_now();
            self.tint = saved;
            if self.click && hov {
                *on = !*on;
                self.changed = true;
            }
            crate::playful::switch(self, self.controls.switch, key, hit, t, if *on { 1.0 } else { 0.0 }, acc, hov);
            return;
        }
        if self.controls.switch != crate::style::SwitchLook::Texture {
            let acc = self.accent_now();
            self.tint = saved;
            self.switch_look(r, t, acc, hov);
            if self.click && hov {
                *on = !*on;
                self.changed = true;
            }
            return;
        }
        self.groove(r, th / 2.0, t);
        self.tint = saved;
        if self.flat() {
            // the knob stretches a little on its way over
            let (kh, kw) = (th - 4.0, self.controls.thick(17.0, 20.0));
            let travel = tw - 4.0 - kw;
            let stretch = 8.0 * 4.0 * t * (1.0 - t);
            let rad = self.controls.radius(kh / 2.0);
            self.fill([r[0] + 2.0 + travel * t - stretch * t, r[1] + 2.0, kw + stretch, kh], rad, [1.0; 3], 1.0);
        } else {
            let (kh, kw) = (self.controls.thick(14.0, 21.0), self.controls.thick(20.0, 21.0));
            let travel = tw - 3.0 - kw;
            let cy = r[1] + th / 2.0 - self.controls.thick(0.0, 1.0);
            self.knob_wh([r[0] + 1.5 + kw / 2.0 + travel * t, cy], kw, kh, if hov { 1.0 } else { 0.0 });
        }
        if self.click && hov {
            *on = !*on;
            self.changed = true;
        }
    }

    /// A fill, with a hairline of `border` round it when the style has one (the fill must then be solid).
    fn hairline(&mut self, r: [f32; 4], rad: f32, border: Option<&crate::stylesheet::Colour>, fill: ([f32; 3], f32)) {
        match border {
            Some(edge) => {
                self.style_fill(r, rad, edge, 1.0);
                let line = self.dev_px(1.0);
                self.fill([r[0] + line, r[1] + line, r[2] - 2.0 * line, r[3] - 2.0 * line], (rad - line).max(0.0), fill.0, fill.1);
            }
            None => self.fill(r, rad, fill.0, fill.1),
        }
    }

    /// A push button in one of the looks of `PARTS`; the colour its label wants.
    fn button_look(&mut self, r: [f32; 4], rad: f32, primary: bool, hov: bool) -> [f32; 3] {
        let (ink, acc, dark) = (self.ink, self.accent, self.dark);
        let h = if hov { 1.0 } else { 0.0 };
        let line = 1.5;
        if let (1, Some(sheet)) = (self.controls.parts[3], self.controls.sheet) {
            let s = sheet.rules(dark);
            let (back, label) = match (primary, hov) {
                (true, false) => (&s.primary, &s.primary_text),
                (true, true) => (&s.primary_hover, &s.primary_text),
                (false, false) => (&s.button, &s.button_text),
                (false, true) => (&s.button_hover, &s.button_text),
            };
            let (c, a) = back.resolve(acc, ink);
            let border = match (&s.button_border_hover, hov) {
                (Some(over), true) => Some(over),
                _ if primary => s.button_border.as_ref().map(|_| &s.primary_hover),
                _ => s.button_border.as_ref(),
            };
            self.hairline(r, rad, border, (c, a));
            return label.resolve(acc, ink).0;
        }
        match self.controls.parts[3] {
            1 => {
                if primary {
                    self.fill(r, rad, acc, 0.9 + 0.1 * h);
                    [1.0; 3]
                } else {
                    self.fill(r, rad, ink, 0.08 + 0.06 * h);
                    ink
                }
            }
            2 => {
                let c = if primary { acc } else { ink };
                self.fill(r, rad, c, if primary { 1.0 } else { 0.30 });
                let inner = [r[0] + line, r[1] + line, r[2] - 2.0 * line, r[3] - 2.0 * line];
                self.fill(inner, (rad - line).max(0.0), if dark { [0.12, 0.125, 0.16] } else { [1.0; 3] }, 1.0);
                self.fill(inner, (rad - line).max(0.0), c, 0.07 * h + if primary { 0.0 } else { 0.0 });
                c
            }
            3 => {
                if primary {
                    self.fill(r, rad, acc, 0.16 + 0.10 * h);
                    acc
                } else {
                    self.fill(r, rad, ink, 0.06 + 0.05 * h);
                    ink
                }
            }
            5 => {
                // libadwaita: 10 % ink (15 % under the pointer), the main one solid in the accent
                if primary {
                    self.fill(r, rad, acc, 1.0);
                    self.fill(r, rad, [1.0; 3], 0.10 * h);
                    [1.0; 3]
                } else {
                    self.fill(r, rad, ink, 0.10 + 0.05 * h);
                    ink
                }
            }
            _ => {
                // lift: a flat body standing on its own shadow
                let c = if primary { acc } else if dark { [0.30, 0.31, 0.37] } else { [0.97, 0.97, 0.98] };
                self.fill([r[0], r[1] + 2.5 - 1.5 * h, r[2], r[3]], rad, [0.0; 3], 0.20);
                self.fill([r[0], r[1] - 1.5 * h, r[2], r[3]], rad, c, 1.0);
                if primary { [1.0; 3] } else { ink }
            }
        }
    }

    /// A text field's box in one of the looks of `PARTS`.
    fn field_look(&mut self, r: [f32; 4], rad: f32, lit: bool) {
        let (ink, acc, dark) = (self.ink, self.accent, self.dark);
        match self.controls.parts[4] {
            1 => {
                self.fill([r[0], r[1] + r[3] - 1.5, r[2], 1.5], 0.75, if lit { acc } else { ink }, if lit { 1.0 } else { 0.30 });
            }
            2 => {
                let c = if lit { acc } else { ink };
                self.fill(r, rad, c, if lit { 1.0 } else { 0.30 });
                self.fill([r[0] + 1.5, r[1] + 1.5, r[2] - 3.0, r[3] - 3.0], (rad - 1.5).max(0.0), if dark { [0.12, 0.125, 0.16] } else { [1.0; 3] }, 1.0);
            }
            4 => {
                // libadwaita: 10 % ink, a ring of the accent while it is being typed in
                let rr = rad.min(9.0);
                if lit {
                    self.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], rr + 1.0, acc, 1.0);
                    self.fill(r, rr, if dark { [0.14, 0.14, 0.16] } else { [1.0; 3] }, 1.0);
                } else {
                    self.fill(r, rr, ink, 0.10);
                }
            }
            _ => self.fill(r, rad.min(8.0), ink, if lit { 0.12 } else { 0.08 }),
        }
    }

    /// The box of a check box or radio button as the style file has it: a ringed bed that the accent grows over.
    fn style_box(&mut self, r: [f32; 4], s: &'static crate::stylesheet::Rules, radius: f32, t: f32, hov: bool) {
        self.style_fill(r, radius, &s.check_border, if hov { 1.4 } else { 1.0 });
        self.style_fill([r[0] + 1.5, r[1] + 1.5, r[2] - 3.0, r[3] - 3.0], (radius - 1.5).max(0.0), &s.check_bg, 1.0);
        if t > 0.01 {
            let grow = r[2] * (0.55 + 0.45 * t);
            let g = [r[0] + (r[2] - grow) / 2.0, r[1] + (r[3] - grow) / 2.0, grow, grow];
            match &s.check_on_border {
                Some(edge) => {
                    self.style_fill(g, radius * grow / r[2], edge, t);
                    let (c, a) = self.style_colour(&s.check_on);
                    self.fill([g[0] + 1.5, g[1] + 1.5, g[2] - 3.0, g[3] - 3.0], (radius * grow / r[2] - 1.5).max(0.0), c, a * t);
                }
                None => self.style_fill(g, radius * grow / r[2], &s.check_on, t),
            }
        }
    }

    /// The box of a check box in one of the looks of `PARTS`; `t` 0 (off) .. 1 (on).
    fn check_look(&mut self, r: [f32; 4], t: f32, hov: bool) {
        let (ink, acc, dark) = (self.ink, self.accent, self.dark);
        let fresh = if dark { [0.12, 0.125, 0.16] } else { [1.0; 3] };
        let (rad, line) = match self.controls.parts[1] {
            1 => (3.0, 1.5),
            2 => (9.0, 1.5),
            _ => (5.0, 1.5),
        };
        let look = self.controls.parts[1];
        if look == 5 {
            // libadwaita: a box of 15 % ink, solid accent with a white tick when on
            self.fill(r, 5.0, if t > 0.5 { acc } else { ink }, if t > 0.5 { 1.0 } else if hov { 0.22 } else { 0.15 });
            self.glyph(r[0] + 9.0, r[1] + 9.0, 13.0 * (0.6 + 0.4 * t), "check", [1.0; 3], t);
        } else if look == 3 {
            // no box: an outline that the tick fills
            self.fill(r, rad, ink, if hov { 0.35 } else { 0.22 });
            self.fill([r[0] + line, r[1] + line, r[2] - 2.0 * line, r[3] - 2.0 * line], rad - line, fresh, 1.0);
            self.glyph(r[0] + 9.0, r[1] + 9.0, 15.0 * (0.6 + 0.4 * t), "check", acc, t);
        } else if look == 4 {
            self.fill(r, rad, acc, 0.10 + 0.16 * t + if hov { 0.05 } else { 0.0 });
            self.glyph(r[0] + 9.0, r[1] + 9.0, 13.0 * (0.6 + 0.4 * t), "check", acc, t);
        } else {
            self.fill(r, rad, if t > 0.5 { acc } else { ink }, if t > 0.5 { 1.0 } else if hov { 0.35 } else { 0.28 });
            self.fill([r[0] + line, r[1] + line, r[2] - 2.0 * line, r[3] - 2.0 * line], (rad - line).max(0.0), fresh, 1.0 - t);
            self.glyph(r[0] + 9.0, r[1] + 9.0, 13.0 * (0.6 + 0.4 * t), "check", [1.0; 3], t);
        }
    }

    /// A radio button in one of the looks of `PARTS`.
    fn radio_look(&mut self, r: [f32; 4], t: f32, hov: bool) {
        let (ink, acc, dark) = (self.ink, self.accent, self.dark);
        let fresh = if dark { [0.12, 0.125, 0.16] } else { [1.0; 3] };
        let (cx, cy) = (r[0] + 9.0, r[1] + 9.0);
        match self.controls.parts[2] {
            1 => {
                self.fill(r, 9.0, if t > 0.5 { acc } else { ink }, if t > 0.5 { 1.0 } else if hov { 0.35 } else { 0.28 });
                self.fill([r[0] + 1.5, r[1] + 1.5, 15.0, 15.0], 7.5, fresh, 1.0);
                let d = 9.0 * t;
                self.fill([cx - d / 2.0, cy - d / 2.0, d, d], d / 2.0, acc, t);
            }
            2 => {
                let ring = 1.5 + 2.0 * t;
                self.fill(r, 9.0, if t > 0.5 { acc } else { ink }, if t > 0.5 { 1.0 } else if hov { 0.35 } else { 0.28 });
                self.fill([r[0] + ring, r[1] + ring, 18.0 - 2.0 * ring, 18.0 - 2.0 * ring], 9.0 - ring, fresh, 1.0);
            }
            _ => {
                self.fill(r, 9.0, ink, if hov { 0.20 } else { 0.13 });
                self.fill([r[0] + 1.0, r[1] + 1.0, 16.0, 16.0], 8.0, fresh, 1.0 - t);
                self.fill(r, 9.0, acc, t);
                let d = 7.0 * t;
                self.fill([cx - d / 2.0, cy - d / 2.0, d, d], d / 2.0, [1.0; 3], t);
            }
        }
    }

    /// A slider's rail and knob in one of the looks of `PARTS` (2 hairline, 3 volume bar, 4 bead, 5 glow, 6 disc handle).
    fn slider_look(&mut self, look: u8, track: [f32; 4], kx: f32, cy: f32, lit: bool) {
        let (ink, acc, dark) = (self.ink, self.accent, self.dark);
        let white = [1.0; 3];
        let rad = track[3] / 2.0;
        let (x, w) = (track[0], track[2]);
        let reach = (kx - x).max(0.0);
        match look {
            2 => {
                self.fill(track, rad, ink, 0.18);
                self.fill([x, track[1], reach, track[3]], rad, acc, 1.0);
                self.fill([kx - 8.0, cy - 8.0, 16.0, 16.0], 8.0, acc, 1.0);
                self.fill([kx - 5.5, cy - 5.5, 11.0, 11.0], 5.5, if dark { [0.12, 0.125, 0.16] } else { white }, 1.0);
            }
            3 => {
                self.fill(track, rad, ink, if dark { 0.16 } else { 0.10 });
                self.fill([x, track[1], reach.max(track[3]), track[3]], rad, acc, 1.0);
                self.fill([x + 6.0, track[1] + 3.0, (reach.max(track[3]) - 12.0).max(0.0), 4.0], 2.0, white, 0.22);
            }
            4 => {
                self.fill(track, rad, ink, 0.14);
                self.fill([x, track[1], reach, track[3]], rad, acc, 1.0);
                self.fill([kx - 13.0, cy - 10.0, 26.0, 26.0], 13.0, [0.0; 3], 0.14);
                self.fill([kx - 13.0, cy - 13.0, 26.0, 26.0], 13.0, if dark { [0.88, 0.89, 0.93] } else { white }, 1.0);
            }
            7 => {
                // libadwaita: a trough of 15 % ink, the accent up to the knob, a white knob with a soft shadow under it
                self.fill(track, rad, ink, if lit { 0.20 } else { 0.15 });
                self.fill([x, track[1], reach.max(track[3]), track[3]], rad, acc, 1.0);
                let k = crate::design::KNOB;
                self.fill([kx - k / 2.0, cy - k / 2.0 + 2.0, k, k], k / 2.0, [0.0, 0.0, 0.02], 0.10);
                self.fill([kx - k / 2.0, cy - k / 2.0 + 1.0, k, k], k / 2.0, [0.0, 0.0, 0.02], 0.12);
                self.fill([kx - k / 2.0, cy - k / 2.0, k, k], k / 2.0, if dark { [0.94, 0.94, 0.96] } else { white }, 1.0);
            }
            _ => {
                self.fill(track, rad, ink, 0.12);
                self.grad([x, track[1], reach, track[3]], rad, [acc[0] * 0.4 + 0.6, acc[1] * 0.4 + 0.6, acc[2] * 0.4 + 0.6], acc, 1.0);
                for (g, a) in [(18.0, 0.10), (12.0, 0.16), (6.0, 0.26)] {
                    let s = g + 12.0 + if lit { 3.0 } else { 0.0 };
                    self.fill([kx - s / 2.0, cy - s / 2.0, s, s], s / 2.0, acc, a);
                }
                self.fill([kx - 8.0, cy - 8.0, 16.0, 16.0], 8.0, white, 1.0);
            }
        }
        let _ = w;
    }

    /// A switch in one of the looks of its own (`SwitchLook`), `r` its track, `t` 0 (off) .. 1 (on).
    fn switch_look(&mut self, r: [f32; 4], t: f32, acc: [f32; 3], hov: bool) {
        use crate::style::SwitchLook as S;
        let (dark, ink) = (self.dark, self.ink);
        let white = [1.0; 3];
        let off = if dark { [0.26, 0.27, 0.33] } else { [0.84, 0.85, 0.89] };
        let mixc = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
        let col = mixc(off, acc, t);
        let [x, y, w, h] = r;
        let k = h - 6.0;
        let kx = x + 3.0 + t * (w - h);
        let wash = if hov { 0.06 } else { 0.0 };
        match self.controls.switch {
            // (the playful looks are drawn by `playful` before this is reached)
            S::Classic | S::Texture | S::Drop | S::Wave | S::Comb | S::Beads | S::Orbit | S::Ink => {
                self.fill(r, h / 2.0, col, 1.0);
                self.fill([kx, y + 4.0, k, k], k / 2.0, [0.0; 3], 0.16);
                self.fill([kx, y + 3.0, k, k], k / 2.0, white, 1.0);
                self.fill([kx, y + 3.0, k, k], k / 2.0, ink, wash);
            }
            S::Handle => {
                // the same pieces as the slider's disc handle: an accent rail, a pale bed, a round handle with a small gap round it
                let hd = (h - 4.0).min(crate::design::KNOB);
                let gap = 3.0;
                let cx = x + hd / 2.0 + 1.0 + t * (w - hd - 2.0);
                let (l, rr) = ((cx - hd / 2.0 - gap - x).max(0.0), (x + w - cx - hd / 2.0 - gap).max(0.0));
                let th = hd * crate::design::RAIL / crate::design::KNOB;
                if l > 0.5 {
                    self.fill([x, y + (h - th) / 2.0, l, th], th / 2.0, acc, 1.0);
                }
                if rr > 0.5 {
                    self.fill([x + w - rr, y + (h - th) / 2.0, rr, th], th / 2.0, off, 1.0);
                }
                self.fill([cx - hd / 2.0, y + (h - hd) / 2.0, hd, hd], hd / 2.0, acc, 1.0);
            }
            S::Ring => {
                let fresh = if dark { [0.10, 0.105, 0.13] } else { white };
                self.fill(r, h / 2.0, mixc(ink, acc, t), 0.35 + 0.65 * t);
                self.fill([x + 2.5, y + 2.5, w - 5.0, h - 5.0], (h - 5.0) / 2.0, fresh, 1.0 - t);
                let d = h * 0.34;
                let cx = x + h / 2.0 - d / 2.0 + t * (w - h);
                self.fill([cx, y + (h - d) / 2.0, d, d], d / 2.0, mixc(ink, white, t), 0.45 + 0.55 * t);
            }
            S::Tick => {
                self.fill(r, h / 2.0, col, 1.0);
                self.fill([kx, y + 3.0, k, k], k / 2.0, white, 1.0);
                self.fill([kx, y + 3.0, k, k], k / 2.0, ink, wash);
                let c = [kx + k / 2.0, y + h / 2.0];
                self.glyph(c[0], c[1], 13.0, if t > 0.5 { "check" } else { "x" }, if t > 0.5 { acc } else { ink }, if t > 0.5 { 1.0 } else { 0.45 });
            }
        }
    }

    /// A check box with its label to the right; the whole row (box and words) is the target. `y` is the top of the 20 px row.
    pub fn checkbox(&mut self, x: f32, y: f32, label: &str, on: &mut bool) {
        let w = 28.0 + self.measure(label, 13.0, false);
        let hov = self.hit([x, y, w, 20.0]);
        if hov {
            self.want_cursor(Cursor::Pointer);
        }
        let key = self.id() * 64;
        let t = self.ease(key, if *on { 1.0 } else { 0.0 }, 18.0);
        let r = [x, y + 1.0, 18.0, 18.0];
        let (ink, accent) = (self.ink, self.accent);
        if let Some(s) = self.style_rules() {
            self.style_box(r, s, s.check_radius, t, hov);
            if t > 0.01 {
                let mark = self.style_colour(&s.check_mark).0;
                self.glyph(r[0] + 9.0, r[1] + 9.0, 13.0 * (0.6 + 0.4 * t), "check", mark, t);
            }
            self.text(x + 28.0, y + 14.5, label, 13.0, false, ink, 0.92, Align::Left);
            if self.click && hov {
                *on = !*on;
                self.changed = true;
            }
            return;
        }
        if self.controls.parts[1] != 0 {
            self.check_look(r, t, hov);
            self.text(x + 28.0, y + 14.5, label, 13.0, false, ink, 0.92, Align::Left);
            if self.click && hov {
                *on = !*on;
                self.changed = true;
            }
            return;
        }
        // an empty bed that the accent grows over, a hairline ring while it is off
        self.fill(r, 5.0, ink, if hov { 0.20 } else { 0.13 });
        self.fill([r[0] + 1.0, r[1] + 1.0, 16.0, 16.0], 4.0, if self.dark { [0.13, 0.13, 0.17] } else { [1.0; 3] }, 1.0 - t);
        if t > 0.01 {
            let grow = 18.0 * (0.55 + 0.45 * t);
            let g = [r[0] + (18.0 - grow) / 2.0, r[1] + (18.0 - grow) / 2.0, grow, grow];
            if self.is_jelly() {
                // a square of accent jelly that swells in
                texture::jelly(self, g, 5.0 * grow / 18.0, accent, if hov { 1.0 } else { 0.0 });
            } else {
                self.fill(g, 5.0 * grow / 18.0, accent, t);
            }
            self.glyph(r[0] + 9.0, r[1] + 9.0, 13.0 * (0.6 + 0.4 * t), "check", [1.0; 3], t);
        }
        self.text(x + 28.0, y + 14.5, label, 13.0, false, ink, 0.92, Align::Left);
        if self.click && hov {
            *on = !*on;
            self.changed = true;
        }
    }

    /// A radio button with its label; picks `index` in `sel` when it is clicked. Returns true when it was.
    pub fn radio(&mut self, x: f32, y: f32, label: &str, sel: &mut usize, index: usize) -> bool {
        let w = 28.0 + self.measure(label, 13.0, false);
        let hov = self.hit([x, y, w, 20.0]);
        if hov {
            self.want_cursor(Cursor::Pointer);
        }
        let key = self.id() * 64;
        let on = *sel == index;
        let t = self.ease(key, if on { 1.0 } else { 0.0 }, 18.0);
        let (ink, accent) = (self.ink, self.accent);
        if let Some(s) = self.style_rules() {
            // a ring that turns to the accent, with a dot of it inside
            let (cx, cy) = (x + 9.0, y + 10.0);
            self.style_fill([x, y + 1.0, 18.0, 18.0], 9.0, &s.check_border, if hov { 1.4 } else { 1.0 });
            self.style_fill([x, y + 1.0, 18.0, 18.0], 9.0, s.check_on_border.as_ref().unwrap_or(&s.check_on), t);
            self.style_fill([x + 1.5, y + 2.5, 15.0, 15.0], 7.5, &s.check_bg, 1.0);
            if t > 0.01 {
                let d = 9.0 * t;
                self.style_fill([cx - d / 2.0, cy - d / 2.0, d, d], d / 2.0, s.check_on_border.as_ref().unwrap_or(&s.check_on), t);
            }
            self.text(x + 28.0, y + 14.5, label, 13.0, false, ink, 0.92, Align::Left);
            if self.click && hov && !on {
                *sel = index;
                self.changed = true;
                return true;
            }
            return false;
        }
        if self.controls.parts[2] != 0 {
            self.radio_look([x, y + 1.0, 18.0, 18.0], t, hov);
            self.text(x + 28.0, y + 14.5, label, 13.0, false, ink, 0.92, Align::Left);
            if self.click && hov && !on {
                *sel = index;
                self.changed = true;
                return true;
            }
            return false;
        }
        self.fill([x, y + 1.0, 18.0, 18.0], 9.0, ink, if hov { 0.20 } else { 0.13 });
        self.fill([x + 1.0, y + 2.0, 16.0, 16.0], 8.0, if self.dark { [0.13, 0.13, 0.17] } else { [1.0; 3] }, 1.0 - t);
        if t > 0.01 {
            if self.is_jelly() {
                let g = 18.0 * (0.55 + 0.45 * t);
                texture::jelly(self, [x + 9.0 - g / 2.0, y + 10.0 - g / 2.0, g, g], g / 2.0, accent, if hov { 1.0 } else { 0.0 });
            } else {
                self.fill([x, y + 1.0, 18.0, 18.0], 9.0, accent, t);
            }
            let d = 7.0 * t;
            self.fill([x + 9.0 - d / 2.0, y + 10.0 - d / 2.0, d, d], d / 2.0, [1.0; 3], t);
        }
        self.text(x + 28.0, y + 14.5, label, 13.0, false, ink, 0.92, Align::Left);
        if self.click && hov && !on {
            *sel = index;
            self.changed = true;
            return true;
        }
        false
    }

    /// Horizontal slider; `r` is the track area. The number after it is a handle too (see `scrub`): drag it sideways to change the
    /// value, and its digits roll when it changes.
    pub fn slider(&mut self, r: [f32; 4], v: &mut f32, min: f32, max: f32, unit: &str) {
        self.slider_bare(r, v, min, max);
        let cy = r[1] + r[3] / 2.0;
        let text = format!("{}{}", fmt_num(*v), unit);
        let w = (text.chars().count() as f32 * 7.4 + 16.0).clamp(40.0, 96.0);
        // (its text starts 8 px inside, where the bare number used to start)
        self.scrub([r[0] + r[2] + 10.0, cy - 11.0, w, 22.0], v, min, max, unit);
    }

    /// A number that is dragged sideways to change it: the pointer anywhere on `r` takes hold of it, the whole `min..max` is about 220 px
    /// of travel, Shift makes it ten times finer. The digits roll like an odometer (up when the value rises, down when it falls). A soft
    /// pill shows that it can be taken hold of. True when the value changed.
    pub fn scrub(&mut self, r: [f32; 4], v: &mut f32, min: f32, max: f32, unit: &str) -> bool {
        let id = self.id();
        let key = ROLL_KEYS + id * 4096;
        // a click that did not drag turned it into a field: a number or arithmetic is typed in (see `number_field`)
        let field = format!("\u{1}scrub{id}");
        if self.edit_text(&field).is_some() {
            return self.number_field(r, &field, v, min, max, unit);
        }
        let hot = self.hit(r);
        let grab = SCRUB_KEYS + id;
        let dragging = self.grabbed(grab);
        // released without moving: start typing
        if self.recall(key + 3007).unwrap_or(0.0) > 0.5 && !dragging && !self.held {
            self.snap(key + 3007, 0.0);
            let still = self.recall(key + 3006).is_some_and(|x| (x - self.mouse[0]).abs() < 3.0);
            if still && hot {
                let shown = fmt_num(*v);
                self.begin_edit(&field, &shown);
                return self.number_field(r, &field, v, min, max, unit);
            }
        }
        if hot || dragging {
            self.want_cursor(Cursor::ResizeH);
        }
        let before = *v;
        if self.grab(grab, r) {
            if self.click {
                // where it began: the exact value (not the rounded one, or a slow drag would never move) and the pointer
                self.snap(key + 3000, *v);
                self.snap(key + 3001, self.mouse[0]);
                self.snap(key + 3006, self.mouse[0]);
            }
            self.snap(key + 3007, 1.0);
            let last = self.recall(key + 3001).unwrap_or(self.mouse[0]);
            self.snap(key + 3001, self.mouse[0]);
            let range = (max - min).max(1e-6);
            let fine = if self.mods.shift { 0.1 } else { 1.0 };
            let raw = (self.recall(key + 3000).unwrap_or(*v) + (self.mouse[0] - last) / 220.0 * range * fine).clamp(min, max);
            self.snap(key + 3000, raw);
            let step = scrub_step(range);
            let nv = ((raw / step).round() * step).clamp(min, max);
            if (nv - *v).abs() > 1e-6 {
                *v = nv;
                self.changed = true;
            }
        }
        // which way the digits roll: the way the value went since it was last shown (the slider's own rail may have moved it
        // before this was called, so the value at the start of this call says nothing)
        if let Some(shown) = self.recall(key + 3005) {
            if *v > shown + 1e-6 {
                self.snap(key + 3002, 1.0);
            } else if *v < shown - 1e-6 {
                self.snap(key + 3002, -1.0);
            }
        }
        self.snap(key + 3005, *v);
        let dir = self.recall(key + 3002).unwrap_or(1.0);
        let wash = self.ease(key + 3003, if hot || dragging { 1.0 } else { 0.0 }, 18.0);
        let held = self.ease(key + 3004, if dragging { 1.0 } else { 0.0 }, 18.0);
        let pill = r[3] / 2.0;
        if wash > 0.01 {
            self.fill(r, pill, self.ink, 0.07 * wash);
        }
        if held > 0.01 {
            self.fill(r, pill, self.accent_now(), 0.16 * held);
        }
        let text = format!("{}{}", fmt_num(*v), unit);
        self.rolling(key, r[0] + 8.0, r[1] + r[3] / 2.0 + 4.5, &text, 12.0, false, self.ink, 0.7 + 0.25 * wash, dir);
        *v != before
    }

    /// Text whose leading number rolls like an odometer when it changes. A digit that changes slides out while the new one comes in from
    /// below (`dir` > 0: the value went up) or from above (`dir` < 0), a little behind the one before it. Every digit has the same
    /// width, so the number does not shiver. What follows the number (a unit) is plain text. `key` names this number between frames:
    /// it must be a multiple of 4096 above `ROLL_KEYS`. Left aligned; returns the width drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn rolling(&mut self, key: u64, x: f32, y: f32, text: &str, size: f32, bold: bool, c: [f32; 3], a: f32, dir: f32) -> f32 {
        let (num, rest) = split_number(text);
        let chars: Vec<char> = num.chars().take(32).collect();
        let before = self.recall(key + 4090).map_or(chars.len(), |n| n as usize).min(32);
        self.snap(key + 4090, chars.len() as f32);
        let n = chars.len().max(before);
        let line = size * 1.25;
        let dir = if dir < 0.0 { -1.0 } else { 1.0 };
        // everything that moves stays inside the line of text
        let total: f32 = chars.iter().map(|ch| roll_cell(*ch, size)).sum();
        self.push_clip([x - 2.0, y - size * 0.95, total + 4.0 + size * 0.6, size * 1.35]);
        let mut cx = x;
        for i in 0..n {
            let ch = chars.get(i).copied().unwrap_or(' ');
            let w = if i < chars.len() { roll_cell(ch, size) } else { roll_cell('0', size) };
            let k = key + i as u64 * 8;
            let code = ch as u32 as f32;
            match self.recall(k) {
                None => {
                    self.snap(k, code);
                    self.snap(k + 1, code);
                    self.snap(k + 2, 1.0);
                    self.snap(k + 3, dir);
                }
                Some(cur) if cur != code => {
                    self.snap(k + 1, cur);
                    self.snap(k, code);
                    self.snap(k + 2, 0.0);
                    self.snap(k + 3, dir);
                }
                _ => {}
            }
            // (a digit that changes soon after another one starts again from where it is: it never jumps)
            let p = self.ease(k + 2, 1.0, 13.0);
            let (from, d) = (char::from_u32(self.recall(k + 1).unwrap_or(32.0) as u32).unwrap_or(' '), self.recall(k + 3).unwrap_or(1.0));
            let mid = cx + w / 2.0;
            if p >= 0.999 {
                if ch != ' ' {
                    self.text_raw(mid, y, &ch.to_string(), size, bold, c, a, Align::Center);
                }
            } else {
                if from != ' ' {
                    self.text_raw(mid, y - d * p * line, &from.to_string(), size, bold, c, a * (1.0 - p), Align::Center);
                }
                if ch != ' ' {
                    self.text_raw(mid, y + d * (1.0 - p) * line, &ch.to_string(), size, bold, c, a * p, Align::Center);
                }
            }
            if i < chars.len() {
                cx += w;
            }
        }
        self.pop_clip();
        if !rest.is_empty() {
            self.text_raw(cx + 1.0, y, rest, size, bold, c, a, Align::Left);
        }
        (cx - x) + if rest.is_empty() { 0.0 } else { 1.0 + self.measure_raw(rest, size, bold) }
    }

    /// The slider without the number after it (a seek line, a volume): the same groove and knob. Returns true while
    /// the knob is being dragged, so a caller can act on the release (a player seeks once the pointer lets go).
    pub fn slider_bare(&mut self, r: [f32; 4], v: &mut f32, min: f32, max: f32) -> bool {
        let id = self.id();
        let hot = [r[0] - 6.0, r[1] - 8.0, r[2] + 12.0, r[3] + 16.0];
        if self.hit(hot) || *self.drag == Some(id) {
            self.want_cursor(Cursor::Pointer);
        }
        if self.click && self.hit(hot) {
            *self.drag = Some(id);
        }
        let look = self.controls.parts[0];
        if look >= crate::playful::FIRST_SLIDER {
            let held = self.held && *self.drag == Some(id);
            if held {
                let nv = min + ((self.mouse[0] - r[0]) / r[2].max(1.0)).clamp(0.0, 1.0) * (max - min);
                if (nv - *v).abs() > 1e-4 {
                    *v = nv;
                    self.changed = true;
                }
            }
            let t = ((*v - min) / (max - min)).clamp(0.0, 1.0);
            let (acc, hover) = (self.accent_now(), self.hit(hot));
            crate::playful::slider(self, look, id * 64, r, t, acc, held, hover);
            return held;
        }
        let round = look == 6;
        let adw = look == 7;
        let handle = look == 1 || round || (look == 0 && self.controls.kind == crate::style::ControlKind::Jelly);
        // 2 hairline, 3 volume bar, 4 bead, 5 glow: their own rail and knob
        let other = (2..6).contains(&look) || adw;
        let sheet = self.controls.sheet.filter(|_| round).map(|s| s.rules(self.dark));
        let dot = sheet.map_or(crate::design::DOT, |s| s.knob);
        let (kw, kh) = if round { (dot, dot) } else if adw { (crate::design::KNOB, crate::design::KNOB) } else if handle { (6.0, 30.0) } else if other { [(16.0, 16.0), (2.0, 22.0), (26.0, 26.0), (16.0, 16.0)][look as usize - 2] } else if self.flat() { (self.controls.thick(18.0, 16.0), self.controls.thick(11.0, 16.0)) } else { (self.controls.thick(20.0, 21.0), self.controls.thick(13.0, 21.0)) };
        // the knob stays on the track: at either end its side is flush with the track's end
        let travel = (r[2] - kw).max(1.0);
        let x0 = r[0] + kw / 2.0;
        // how far the pointer is dragged past an end (px; minus: past the start), for the knob's squash
        let mut over = 0.0;
        if self.held && *self.drag == Some(id) {
            let raw = (self.mouse[0] - x0) / travel;
            let t = raw.clamp(0.0, 1.0);
            over = (raw - t) * travel;
            let nv = min + t * (max - min);
            if (nv - *v).abs() > 1e-4 {
                *v = nv;
                self.changed = true;
            }
        }
        let t = ((*v - min) / (max - min)).clamp(0.0, 1.0);
        let cy = r[1] + r[3] / 2.0;
        // a groove with the accent filling it to the knob's middle, and a round domed knob
        // slim: a thin rail and a knob squashed into a short pill
        let rail = if adw { crate::design::RAIL } else if other { [2.0, 22.0, 5.0, 8.0][look as usize - 2] } else if round { sheet.map_or(crate::design::RAIL, |s| s.rail) } else if handle { self.controls.thick(10.0, 14.0) } else if self.flat() { self.controls.thick(3.0, 6.0) } else { self.controls.thick(4.0, 8.0) };
        let track = self.grid_rect([r[0], cy - rail / 2.0, r[2], rail]);
        if !handle && !other {
            self.groove(track, track[3] / 2.0, 0.0);
        }
        let mut kx = x0 + travel * t;
        // pressed against the end: the further past it, the flatter (with less and less give), and it springs back
        // when let go; the side against the end stays where it is
        let push = (1.0 - (-over.abs() / 40.0).exp()) * over.signum();
        let squash = self.ease(id * 64 + 7, push, if over != 0.0 { 30.0 } else { 14.0 });
        let sq = squash.abs().min(1.0);
        let (w, h) = (kw * (1.0 - 0.32 * sq), kh * (1.0 + 0.14 * sq));
        if squash > 0.0 {
            kx = r[0] + r[2] - w / 2.0;
        } else if squash < 0.0 {
            kx = r[0] + w / 2.0;
        }
        let held = *self.drag == Some(id);
        if other {
            self.slider_look(look, track, kx, cy, held || self.hit(hot));
            return held && self.held;
        }
        if handle {
            // a tall pill handle with a gap round it: the accent runs up to it, a pale bed from it to the end
            let (dark, ink, acc) = (self.dark, self.ink, self.accent_now());
            let grow = self.ease(id * 64 + 9, if held && self.held { 1.0 } else if self.hit(hot) { 0.5 } else { 0.0 }, 18.0);
            let (hw, hh) = (w + 2.0 * grow, h + if round { 2.0 } else { 4.0 } * grow);
            let gap = if round { sheet.map_or(3.0, |s| s.gap) } else { 5.0 };
            let rad = track[3] / 2.0;
            let bed = if dark { [0.24, 0.25, 0.31] } else { [0.86, 0.87, 0.91] };
            // the style file may colour both sides
            let (acc, bed) = sheet.map_or((acc, bed), |s| (s.slider_colour.resolve(acc, ink).0, s.bed.resolve(acc, ink).0));
            let left = (kx - hw / 2.0 - gap - track[0]).max(0.0);
            let right = (track[0] + track[2] - (kx + hw / 2.0 + gap)).max(0.0);
            if left > 0.5 {
                self.fill([track[0], track[1], left, track[3]], rad, acc, 1.0);
            }
            if right > 0.5 {
                self.fill([track[0] + track[2] - right, track[1], right, track[3]], rad, bed, 1.0);
            }
            let knob = [kx - hw / 2.0, cy - hh / 2.0, hw, hh];
            let fill = sheet.and_then(|s| s.knob_colour.as_ref()).map_or((acc, 1.0), |c| self.style_colour(c));
            let edge = sheet.and_then(|s| if grow > 0.2 && s.knob_border.is_some() { Some(&s.slider_colour) } else { s.knob_border.as_ref() });
            self.hairline(knob, hw / 2.0, edge, fill);
            return held && self.held;
        }
        self.groove_fill([track[0], track[1], (kx - track[0]).max(0.0), track[3]], track[3] / 2.0);
        // at rest on the pixel grid (a knob between pixels has soft sides)
        let knob = [kx - w / 2.0, cy - h / 2.0, w, h];
        let knob = if sq < 1e-3 && !(held && self.held) { self.grid_rect(knob) } else { knob };
        self.knob_wh([knob[0] + knob[2] / 2.0, knob[1] + knob[3] / 2.0], knob[2], knob[3], if held || self.hit(hot) { 1.0 } else { 0.0 });
        held && self.held
    }

    /// Segmented control: a groove with a domed, ringed pill (like the knob of a switch) under the chosen label, which
    /// slides to the new choice with a little squeeze on the way; returns true when the selection changed.
    pub fn segmented(&mut self, r: [f32; 4], opts: &[&str], sel: &mut usize) -> bool {
        let n = opts.len().max(1) as f32;
        let flat = self.flat();
        // pixel perfect: the groove and the resting pill have every edge on a device pixel
        let r = self.grid_rect(r);
        let styled = self.style_rules();
        match styled {
            Some(s) => {
                let rad = self.controls.radius((r[3] / 2.0).min(14.0));
                self.style_fill(r, rad, &s.segment_bg, 1.0);
            }
            None => self.groove(r, (r[3] / 2.0).min(14.0), 0.0),
        }
        // the pill fills the groove's height edge to edge (no margin round it: any gap reads as a seam)
        let inset = 0.0;
        let sw = (r[2] - 2.0 * inset) / n;
        let base = self.id() * 64;
        let pos = self.ease(base, *sel as f32, 15.0);
        let travel = (pos - pos.round()).abs();
        let squeeze = 1.0 - 0.10 * (travel * 2.0).min(1.0);
        let (ph, py) = (r[3] - 2.0 * inset, r[1] + inset);
        let pill = [r[0] + inset + pos * sw + sw * (1.0 - squeeze) / 2.0, py + ph * (1.0 - squeeze) / 2.0, sw * squeeze, ph * squeeze];
        // at rest on the grid; while it glides it moves smoothly
        let pill = if travel < 1e-3 { self.grid_rect(pill) } else { pill };
        let (mut face, mut ring, shadow) = if self.dark { ([0.377, 0.377, 0.377], [0.58, 0.63, 0.72], ([0.0, 0.0, 0.0], 0.0)) } else { ([0.95, 0.96, 0.98], [1.0, 1.0, 1.0], ([0.30, 0.38, 0.46], 0.0)) };
        let accent_pick = self.controls.accent_pick;
        if accent_pick {
            face = [self.accent_now()[0] * 0.9 + 0.1, self.accent_now()[1] * 0.9 + 0.1, self.accent_now()[2] * 0.9 + 0.1];
            // the rim only a shade lighter than the face: a pale rim reads as a gap between the pill and the groove
            ring = face.map(|v| v + (1.0 - v) * 0.16);
        }
        if let Some(s) = styled {
            let rad = self.controls.radius((pill[3] / 2.0).min(14.0));
            self.style_fill(pill, rad, &s.segment_selected, 1.0);
        } else if flat {
            // the same roundness as the groove it sits in: a squarer pill in a round groove reads as a mistake
            let rad = self.controls.radius((pill[3] / 2.0).min(14.0));
            self.fill(pill, rad, if accent_pick { self.accent_now() } else { [1.0; 3] }, if accent_pick { 1.0 } else if self.dark { 0.20 } else { 0.95 });
        } else if texture::is_textured(self.controls.kind) {
            texture::pill(self, pill, accent_pick);
        } else {
            let (round, depth) = (self.controls.round, self.controls.depth);
            if self.dark && !accent_pick {
                crate::retro::key_body_dark_shadowed(self, pill, [0.299, 0.299, 0.299], 0.0, 0.0, round, depth, 0.0);
            } else {
                crate::retro::key_body_shaped(self, pill, face, ring, shadow, 0.0, 0.0, round, depth);
            }
        }
        let mut changed = false;
        for (i, o) in opts.iter().enumerate() {
            let sr = [r[0] + inset + i as f32 * sw, py, sw, ph];
            let selected = i == *sel;
            let hov = self.hit(sr);
            if hov {
                self.want_cursor(Cursor::Pointer);
            }
            // the label takes the selected look as the pill arrives under it
            let near = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0);
            let hover = self.ease(base + 1 + i as u64, if hov && !selected { 1.0 } else { 0.0 }, 22.0);
            // on an accent-coloured pill the label is white
            let on_pill = if matches!(self.controls.kind, crate::style::ControlKind::Mono | crate::style::ControlKind::Jelly) { texture::on_solid(self) } else if accent_pick { [1.0; 3] } else { self.ink };
            let on_pill = styled.map_or(on_pill, |s| self.style_colour(&s.segment_text).0);
            let text = [0, 1, 2].map(|c| self.ink[c] + (on_pill[c] - self.ink[c]) * near);
            self.text(sr[0] + sr[2] / 2.0, sr[1] + sr[3] / 2.0 + 4.5, o, 12.0, selected, text, 0.72 + 0.28 * near + 0.1 * hover, Align::Center);
            if self.click && hov && !selected {
                *sel = i;
                changed = true;
            }
        }
        if changed {
            self.changed = true;
        }
        changed
    }

    /// A row's label, vertically centred on `y`.
    pub fn row(&mut self, x: f32, y: f32, label: &str) {
        self.text(x, y + 4.5, label, 13.0, false, self.ink, 0.92, Align::Left);
    }

    /// A small heading above a group of rows.
    pub fn section(&mut self, x: f32, y: f32, label: &str) {
        self.text(x, y, label, 11.5, true, self.ink, 0.55, Align::Left);
    }
}

/// Where the cells of rolling numbers and the drags of scrubbed numbers keep their values (high keys: the small numbers are the widgets').
pub const ROLL_KEYS: u64 = 0x5C00_0000;
const SCRUB_KEYS: u64 = 0x5D00_0000;

/// How far a scrubbed value moves at a time: whole numbers for a big range, tenths, hundredths for a small one.
fn scrub_step(range: f32) -> f32 {
    if range >= 30.0 {
        1.0
    } else if range >= 4.0 {
        0.1
    } else {
        0.01
    }
}

/// The number at the start of `text` (digits, a sign, a point, a colon) and what follows it.
fn split_number(text: &str) -> (&str, &str) {
    let end = text.char_indices().find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ':'))).map_or(text.len(), |(i, _)| i);
    text.split_at(end)
}

/// The width of one place of a rolling number: all digits the same, the point and colon narrow.
fn roll_cell(c: char, size: f32) -> f32 {
    match c {
        '0'..='9' => size * 0.60,
        '.' | ',' | ':' => size * 0.30,
        '-' | '+' => size * 0.56,
        _ => size * 0.5,
    }
}

/// A computed number for showing: up to six decimals, without the zeros at the end.
pub fn fmt_result(v: f64) -> String {
    let s = format!("{:.6}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

pub fn fmt_num(v: f32) -> String {
    if v.abs() >= 10.0 || (v - v.round()).abs() < 0.005 {
        format!("{:.0}", v)
    } else {
        format!("{:.2}", v)
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    fn editing(text: &str) -> State {
        let mut st = State::default();
        st.begin_edit("f", text);
        st
    }

    fn typed(st: &mut State, s: &str) {
        for c in s.chars() {
            st.key(Key::Char(c), KeyMods::default());
        }
    }

    fn ctrl() -> KeyMods {
        KeyMods { ctrl: true, ..KeyMods::default() }
    }

    #[test]
    fn typing_replaces_the_selected_text_and_backspace_erases() {
        let mut st = editing("photo.png");
        // begin_edit selects everything
        typed(&mut st, "ab");
        assert_eq!(st.edit.as_ref().unwrap().1, "ab");
        st.key(Key::Backspace, KeyMods::default());
        assert_eq!(st.edit.as_ref().unwrap().1, "a");
        st.key(Key::Backspace, KeyMods::default());
        st.key(Key::Backspace, KeyMods::default());
        assert_eq!(st.edit.as_ref().unwrap().1, "");
    }

    #[test]
    fn the_caret_moves_and_inserts_in_the_middle() {
        let mut st = editing("ac");
        st.key(Key::Home, KeyMods::default());
        st.key(Key::Right, KeyMods::default());
        typed(&mut st, "b");
        assert_eq!(st.edit.as_ref().unwrap().1, "abc");
        st.key(Key::Delete, KeyMods::default());
        assert_eq!(st.edit.as_ref().unwrap().1, "ab");
        st.key(Key::End, KeyMods::default());
        typed(&mut st, "ї");
        assert_eq!(st.edit.as_ref().unwrap().1, "abї", "letters outside ASCII work");
    }

    #[test]
    fn ctrl_a_c_x_v_use_the_clipboard() {
        let mut st = editing("hello world");
        st.key(Key::Char('a'), ctrl());
        st.key(Key::Char('c'), ctrl());
        assert_eq!(st.clip_out.take().as_deref(), Some("hello world"));
        st.key(Key::Char('x'), ctrl());
        assert_eq!(st.clip_out.take().as_deref(), Some("hello world"));
        assert_eq!(st.edit.as_ref().unwrap().1, "");
        st.key(Key::Char('v'), ctrl());
        assert!(st.want_paste);
        assert!(st.insert_text("pasted\ntext"));
        assert_eq!(st.edit.as_ref().unwrap().1, "pasted text");
        // Ctrl+Backspace takes a word
        st.key(Key::Backspace, ctrl());
        assert_eq!(st.edit.as_ref().unwrap().1, "pasted ");
    }

    #[test]
    fn shift_arrows_select_and_typing_replaces() {
        let mut st = editing("abcd");
        st.key(Key::End, KeyMods::default());
        let shift = KeyMods { shift: true, ..KeyMods::default() };
        st.key(Key::Left, shift);
        st.key(Key::Left, shift);
        typed(&mut st, "X");
        assert_eq!(st.edit.as_ref().unwrap().1, "abX");
    }
}

#[cfg(test)]
mod slider_tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::soft::{Gfx, SoftDraw};

    const W: usize = 240;
    const H: usize = 40;

    /// One frame of a slider over x 20..220; returns the pixels (BGRA) and the value.
    fn frame(st: &mut State, gfx: &mut Gfx, v: &mut f32) -> Vec<u8> {
        let mut buf = vec![0u8; W * H * 4];
        {
            let mut canvas = Canvas::new(&mut buf, W, H);
            let mut painter = SoftDraw::new(&mut canvas, gfx);
            let dt = st.begin_frame();
            let mut ui = Ui::new(&mut painter, st, Style::new(false, [0.2, 0.5, 1.0]), dt);
            ui.slider_bare([20.0, 10.0, 200.0, 20.0], v, 0.0, 1.0);
            let seen = ui.edit_seen;
            st.end_frame(seen);
        }
        if let Ok(dir) = std::env::var("TMP_SHOT_DIR") {
            let mut rgba = buf.clone();
            rgba.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            let n = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
            let _ = image::save_buffer(std::path::Path::new(&dir).join(format!("slider-{n}.png")), &rgba, W as u32, H as u32, image::ColorType::Rgba8);
        }
        buf
    }

    /// The columns (x) where something is painted on the knob's row.
    fn painted(buf: &[u8], y: usize) -> (usize, usize) {
        let xs: Vec<usize> = (0..W).filter(|&x| buf[(y * W + x) * 4 + 3] > 20).collect();
        (*xs.first().unwrap_or(&0), *xs.last().unwrap_or(&0))
    }

    #[test]
    fn the_knob_ends_flush_with_the_track_and_squashes_when_pushed_past_it() {
        let (mut st, mut gfx) = (State::default(), Gfx::new());
        let mut v = 1.0;
        let buf = frame(&mut st, &mut gfx, &mut v);
        // at the end the knob does not stick out past the track (220), a pixel of anti-aliasing at most
        let (_, right) = painted(&buf, 23);
        assert!(right <= 220, "knob reaches x {right}");
        // dragged far past the end: still at the end, the value at most 1, the knob narrower than at rest
        // the knob's width on a row below the rail (only the knob is painted there)
        let knob_w = |buf: &[u8]| {
            let (l, r) = painted(buf, 23);
            r - l
        };
        let rest = knob_w(&buf);
        st.pointer_move([205.0, 20.0]);
        frame(&mut st, &mut gfx, &mut v);
        st.pointer_down([205.0, 20.0]);
        frame(&mut st, &mut gfx, &mut v);
        st.pointer_move([300.0, 20.0]);
        let mut last = Vec::new();
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(4));
            last = frame(&mut st, &mut gfx, &mut v);
        }
        assert!(v <= 1.0 && v > 0.99, "{v}");
        let pushed = knob_w(&last);
        assert!(pushed + 3 < rest, "pushed {pushed} vs at rest {rest}");
        assert!(painted(&last, 23).1 <= 220);
        // let go: it springs back to its own width
        st.pointer_up();
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(4));
            last = frame(&mut st, &mut gfx, &mut v);
        }
        assert_eq!(knob_w(&last), rest);
    }
}

#[cfg(test)]
mod scrub_tests {
    use super::*;

    /// A painter that only writes down the text it is asked to draw: (text, x, baseline, alpha).
    #[derive(Default)]
    struct Words(Vec<(String, f32, f32, f32)>);

    impl Draw for Words {
        fn fill(&mut self, _: [f32; 4], _: f32, _: [f32; 3], _: f32) {}
        fn grad(&mut self, _: [f32; 4], _: f32, _: [f32; 3], _: [f32; 3], _: f32) {}
        fn glyph(&mut self, _: f32, _: f32, _: f32, _: &str, _: [f32; 3], _: f32) {}
        fn text(&mut self, x: f32, y: f32, text: &str, _: f32, _: bool, _: [f32; 3], alpha: f32, _: Align) {
            self.0.push((text.to_string(), x, y, alpha));
        }
    }

    const R: [f32; 4] = [10.0, 10.0, 60.0, 22.0];

    /// One frame of a scrubbed number over 0..100; `dt` is the time it takes. Returns the text drawn.
    fn frame(st: &mut State, v: &mut f32, dt: f32) -> Vec<(String, f32, f32, f32)> {
        let mut words = Words::default();
        {
            let mut ui = Ui::new(&mut words, st, Style::new(false, [0.2, 0.5, 1.0]), dt);
            ui.scrub(R, v, 0.0, 100.0, "%");
        }
        st.end_frame(false);
        words.0
    }

    #[test]
    fn dragging_the_number_sideways_changes_the_value_and_shift_makes_it_finer() {
        let mut st = State::default();
        let mut v = 50.0;
        frame(&mut st, &mut v, 0.016);
        st.pointer_move([30.0, 20.0]);
        frame(&mut st, &mut v, 0.016);
        st.pointer_down([30.0, 20.0]);
        frame(&mut st, &mut v, 0.016);
        // 110 px of the 220 that make the whole range: half of it
        st.pointer_move([140.0, 20.0]);
        frame(&mut st, &mut v, 0.016);
        assert!((v - 100.0).abs() < 1.5, "50 + half the range is the end: {v}");
        st.pointer_move([30.0, 20.0]);
        frame(&mut st, &mut v, 0.016);
        assert!((v - 50.0).abs() < 1.5, "back where it began: {v}");
        // a slow drag still moves it (the exact value is kept, not the rounded one)
        for x in 31..=45 {
            st.pointer_move([x as f32, 20.0]);
            frame(&mut st, &mut v, 0.016);
        }
        assert!(v > 54.0, "15 px of slow drag: {v}");
        // Shift: a tenth of that
        st.mods.shift = true;
        let at = v;
        st.pointer_move([145.0, 20.0]);
        frame(&mut st, &mut v, 0.016);
        assert!((v - at - 5.0).abs() < 1.5, "100 px with Shift is 5, not 50: {} -> {}", at, v);
        st.pointer_up();
        let kept = v;
        st.pointer_move([10.0, 20.0]);
        frame(&mut st, &mut v, 0.016);
        assert_eq!(v, kept, "the value stays when the pointer lets go");
    }

    #[test]
    fn a_changed_digit_rolls_up_when_the_value_rises_and_down_when_it_falls() {
        let mut st = State::default();
        let mut v = 10.0;
        // settled: one text for each digit, the unit after them
        let first = frame(&mut st, &mut v, 0.016);
        assert_eq!(first.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["1", "0", "%"]);
        // the value goes up: the old 0 leaves upward (baseline above where it was), the new 1 comes from below
        v = 11.0;
        let rolling = frame(&mut st, &mut v, 0.016);
        let base = first[1].2;
        let old = rolling.iter().find(|w| w.0 == "0").expect("the old digit is still there");
        let new = rolling.iter().find(|w| w.0 == "1" && w.1 == old.1).expect("the new digit comes in");
        assert!(old.2 < base && new.2 > base, "old {} / new {} round the baseline {}", old.2, new.2, base);
        assert!(old.3 < 1.0 && new.3 < 1.0, "both are part way");
        // later it has settled: no old digit left
        let mut last = Vec::new();
        for _ in 0..40 {
            last = frame(&mut st, &mut v, 0.05);
        }
        assert_eq!(last.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["1", "1", "%"]);
        assert!(last.iter().all(|w| w.3 > 0.69 && (w.2 - base).abs() < 0.01));
        // the value falls: the other way round
        v = 10.0;
        let falling = frame(&mut st, &mut v, 0.016);
        let old = falling.iter().find(|w| w.0 == "1" && w.1 > first[0].1 + 1.0).expect("the old digit");
        let new = falling.iter().find(|w| w.0 == "0").expect("the new digit");
        // the old digit leaves downward, the new one comes from above
        assert!(old.2 > base && new.2 < base, "old {} / new {} round the baseline {}", old.2, new.2, base);
    }

    #[test]
    fn the_numbers_digits_have_one_width_and_the_unit_follows() {
        assert_eq!(split_number("35%"), ("35", "%"));
        assert_eq!(split_number("-0.75 px"), ("-0.75", " px"));
        assert_eq!(split_number("Auto"), ("", "Auto"));
        assert_eq!(roll_cell('1', 12.0), roll_cell('8', 12.0));
        assert!(roll_cell('.', 12.0) < roll_cell('8', 12.0));
    }
}
