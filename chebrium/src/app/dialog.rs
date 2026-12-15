//! More windows of one program: dialogs (settings, a warning, a question) that stay over the main one and can be moved.
//!
//! The program lists the ones it wants ([`App::dialogs`]), each with a number of its own, paints them from its own state
//! ([`App::draw_dialog`]) and is told when the user shuts one ([`App::dialog_closed`]). Nothing is shared by channels
//! or threads: it is the same program drawing more than once. [`alert`] paints a whole warning or question.
//!
//! A dialog is a plain window: software drawn, of one size, no menus, no pictures on the card, no drag and drop.
//!
//! ```ignore
//! fn dialogs(&mut self) -> Vec<DialogSpec> {
//!     self.ask_delete.then(|| DialogSpec::new(1, "Delete?", (380, 180))).into_iter().collect()
//! }
//! fn draw_dialog(&mut self, _id: u32, ui: &mut Ui, size: [f32; 2], host: &mut Host) {
//!     match app::alert(ui, size, host, "triangle-alert", "Delete the note?", "It cannot be undone.", &["Cancel", "Delete"]) {
//!         Some(1) => { self.delete(); self.ask_delete = false; }
//!         Some(_) => self.ask_delete = false,
//!         None => {}
//!     }
//! }
//! fn dialog_closed(&mut self, _id: u32) { self.ask_delete = false; }
//! ```

use super::*;
use super::pip::{Grab, MARGIN, PIP};
use crate::draw::Align;

/// A dialog the program wants open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogSpec {
    /// the program's own number for it: the same number is the same window
    pub id: u32,
    pub title: String,
    pub size: (u32, u32),
}

impl DialogSpec {
    pub fn new(id: u32, title: impl Into<String>, size: (u32, u32)) -> DialogSpec {
        DialogSpec { id, title: title.into(), size }
    }
}

/// A warning or a question filling a dialog: an icon, a heading, the words, and buttons at the bottom right (the last
/// one is the main one). A close button and dragging by the empty part come with it. The index of the button pressed.
pub fn alert(ui: &mut Ui, size: [f32; 2], host: &mut Host, icon: &str, heading: &str, message: &str, buttons: &[&str]) -> Option<usize> {
    let [w, h] = size;
    let (ink, accent) = (ui.ink, ui.accent);
    let mut used = false;
    if crate::widgets::round_button(ui, w - 22.0, 22.0, "x", crate::widgets::Round::ink(26.0).glyph(13.0)) {
        host.quit = true;
    }
    used |= ui.hit([w - 36.0, 8.0, 28.0, 28.0]);
    ui.fill([22.0, 26.0, 44.0, 44.0], 22.0, accent, 0.16);
    ui.glyph(44.0, 48.0, 22.0, icon, accent, 1.0);
    let x = 80.0;
    let head = crate::widgets::fit(ui, heading, 15.0, true, w - x - 44.0);
    ui.text_raw(x, 40.0, &head, 15.0, true, ink, 0.96, Align::Left);
    // the words, wrapped
    let mut y = 64.0;
    for para in message.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && ui.measure_raw(&longer, 13.0, false) > w - x - 24.0 {
                ui.text_raw(x, y, &line, 13.0, false, ink, 0.66, Align::Left);
                y += 19.0;
                line = word.to_string();
            } else {
                line = longer;
            }
        }
        ui.text_raw(x, y, &line, 13.0, false, ink, 0.66, Align::Left);
        y += 19.0;
    }
    let mut pressed = None;
    let mut right = w - 18.0;
    for (i, label) in buttons.iter().enumerate().rev() {
        let bw = (ui.measure_raw(label, 13.0, true) + 36.0).max(86.0);
        let r = [right - bw, h - 50.0, bw, 32.0];
        if ui.button(r, label, i + 1 == buttons.len()) {
            pressed = Some(i);
        }
        used |= ui.hit(r);
        right -= bw + 10.0;
    }
    if ui.click && !used {
        host.drag = true;
    }
    pressed
}

/// What a further window is made of: a window of the desktop, or an overlay above all of them (picture-in-picture).
enum Surf {
    Window(Window),
    Over(LayerSurface),
}

impl Surf {
    fn wl_surface(&self) -> &wl_surface::WlSurface {
        match self {
            Surf::Window(w) => w.wl_surface(),
            Surf::Over(l) => l.wl_surface(),
        }
    }

    fn commit(&self) {
        match self {
            Surf::Window(w) => w.commit(),
            Surf::Over(l) => l.commit(),
        }
    }
}

pub(super) struct Dialog {
    window: Surf,
    /// an overlay: its distances from the right and bottom edges of the screen, and what a press is doing to it
    at: [i32; 2],
    grab: Option<Grab>,
    pressed_at: [f32; 2],
    /// height to width, kept while a picture-in-picture is sized
    shape: f32,
    pub(super) spec: DialogSpec,
    width: u32,
    height: u32,
    scale: i32,
    frac: Option<f32>,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    configured: bool,
    dirty: bool,
    frame_pending: bool,
    state: State,
    frame: Frame,
    pool: SlotPool,
    buffers: Vec<Kept>,
    host: Host,
    shadow: Option<WindowShadow>,
    shown_cursor: Option<crate::ui::Cursor>,
    /// the user did something since the last frame: the main window may have to be drawn anew too
    input: bool,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        if let Some(f) = self.fractional.take() {
            f.destroy();
        }
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
    }
}

/// Marks the fractional scale of a dialog's surface apart from the main window's: the dialog's number.
pub(super) struct DialogScale(u32);

impl<A: App + 'static> wayland_client::Dispatch<WpFractionalScaleV1, DialogScale> for Runtime<A> {
    fn event(rt: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, of: &DialogScale, _: &Connection, _: &QueueHandle<Self>) {
        let wp_fractional_scale_v1::Event::PreferredScale { scale } = event else { return };
        let s = scale as f32 / 120.0;
        if let Some(d) = rt.dialog_mut(of.0) {
            if d.frac != Some(s) {
                d.frac = Some(s);
                rt.schedule_dialog(of.0);
            }
        }
    }
}

impl<A: App + 'static> Runtime<A> {
    /// The number of the dialog whose surface this is.
    pub(super) fn dialog_of(&self, surface: &wl_surface::WlSurface) -> Option<u32> {
        self.dialogs.iter().find(|d| d.window.wl_surface() == surface).map(|d| d.spec.id)
    }

    fn dialog_mut(&mut self, id: u32) -> Option<&mut Dialog> {
        self.dialogs.iter_mut().find(|d| d.spec.id == id)
    }

    /// Open, replace and close dialogs as the program now wants them.
    pub(super) fn sync_dialogs(&mut self) {
        let want = self.app.dialogs();
        let pip = self.app.pip();
        let gone: Vec<u32> = self.dialogs.iter().filter(|d| if d.spec.id == PIP { pip.is_none() } else { !want.contains(&d.spec) }).map(|d| d.spec.id).collect();
        for id in gone {
            self.close_dialog(id);
        }
        for spec in want {
            if self.dialog_mut(spec.id).is_none() {
                self.open_dialog(spec);
            }
        }
        if let Some(p) = pip {
            if self.dialog_mut(PIP).is_none() {
                self.open_dialog(DialogSpec::new(PIP, p.title, p.size));
                self.schedule_dialog(PIP);
            }
        }
    }

    fn open_dialog(&mut self, spec: DialogSpec) {
        let (width, height) = spec.size;
        let Ok(pool) = SlotPool::new((width * height * 4) as usize, &self.shm) else { return };
        let surface = self.compositor_state.create_surface(&self.qh);
        let pip = spec.id == PIP;
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, &self.qh, ()));
        let fractional = self.fractional_manager.as_ref().map(|m| m.get_fractional_scale(&surface, &self.qh, DialogScale(spec.id)));
        let window = match self.layer_shell.as_ref().filter(|_| pip) {
            Some(shell) => {
                let over = shell.create_layer_surface(&self.qh, surface, OverLayer::Overlay, Some("chebrium-pip"), None);
                over.set_anchor(Anchor::BOTTOM | Anchor::RIGHT);
                over.set_margin(0, MARGIN, MARGIN, 0);
                over.set_size(width, height);
                over.set_keyboard_interactivity(KeyboardInteractivity::None);
                over.commit();
                Surf::Over(over)
            }
            None => {
                let window = self.xdg_shell.create_window(surface, WindowDecorations::RequestClient, &self.qh);
                window.set_title(spec.title.clone());
                if pip {
                    window.set_app_id(format!("{}.pip", self.app_id));
                    window.set_min_size(Some((200, 112)));
                } else {
                    // over the main window, or over the dialog opened last (a question asked from the settings)
                    let parent = self.dialogs.iter().rev().find_map(|d| match &d.window {
                        Surf::Window(w) if d.spec.id != PIP => Some(w),
                        _ => None,
                    });
                    window.set_parent(Some(parent.unwrap_or(&self.window)));
                    window.set_app_id(self.app_id.clone());
                    window.set_min_size(Some(spec.size));
                    window.set_max_size(Some(spec.size));
                }
                window.commit();
                Surf::Window(window)
            }
        };
        self.dialogs.push(Dialog {
            window,
            at: [MARGIN, MARGIN],
            grab: None,
            pressed_at: [0.0; 2],
            shape: height as f32 / width.max(1) as f32,
            width,
            height,
            scale: self.scale,
            frac: self.frac,
            viewport,
            fractional,
            configured: false,
            dirty: false,
            frame_pending: false,
            state: State::default(),
            frame: Frame::default(),
            pool,
            buffers: Vec::new(),
            host: Host { fixed: true, activated: true, ..Host::default() },
            shadow: self.shadow.as_ref().map(WindowShadow::another),
            shown_cursor: None,
            input: false,
            spec,
        });
    }

    fn close_dialog(&mut self, id: u32) {
        self.dialogs.retain(|d| d.spec.id != id);
        if self.pointer_on_dialog == Some(id) {
            self.pointer_on_dialog = None;
            self.shown_cursor = None;
        }
        if self.keys_on_dialog == Some(id) {
            self.keys_on_dialog = None;
        }
    }

    /// The user shut a dialog (its close button, Esc, or the desktop).
    pub(super) fn dismiss_dialog(&mut self, id: u32) {
        self.close_dialog(id);
        if id == PIP {
            self.app.pip_closed();
        } else {
            self.app.dialog_closed(id);
        }
        self.schedule();
        self.sync_dialogs();
    }

    pub(super) fn schedule_dialog(&mut self, id: u32) {
        let Some(d) = self.dialog_mut(id) else { return };
        d.dirty = true;
        if d.configured && !d.frame_pending {
            self.draw_dialog(id);
        }
    }

    pub(super) fn schedule_dialogs(&mut self) {
        let ids: Vec<u32> = self.dialogs.iter().map(|d| d.spec.id).collect();
        for id in ids {
            self.schedule_dialog(id);
        }
    }

    pub(super) fn dialog_frame_done(&mut self, id: u32) {
        let Some(d) = self.dialog_mut(id) else { return };
        d.frame_pending = false;
        if d.dirty {
            self.draw_dialog(id);
        }
    }

    pub(super) fn dialog_scale(&mut self, id: u32, factor: i32) {
        let Some(d) = self.dialog_mut(id) else { return };
        if factor != d.scale {
            d.scale = factor.max(1);
            self.schedule_dialog(id);
        }
    }

    /// The desktop gives a picture-in-picture that is a window a new size: its proportions stay.
    pub(super) fn pip_sized(&mut self, width: Option<u32>) {
        if let Some(d) = self.dialog_mut(PIP) {
            if let Some(w) = width {
                d.width = w;
                d.height = (w as f32 * d.shape).round().max(1.0) as u32;
            }
        }
    }

    pub(super) fn dialog_configured(&mut self, id: u32) {
        let Some(d) = self.dialog_mut(id) else { return };
        d.configured = true;
        self.schedule_dialog(id);
    }

    pub(super) fn dialog_pointer(&mut self, id: u32, kind: &PointerEventKind, p: [f32; 2]) {
        let qh = self.qh.clone();
        let Some(d) = self.dialog_mut(id) else { return };
        match *kind {
            PointerEventKind::Enter { .. } => {
                d.shown_cursor = None;
                d.state.pointer_move(p);
            }
            PointerEventKind::Motion { .. } => {
                d.state.pointer_move(p);
                // (one step per frame: until the last one is on the screen the pointer's place says nothing new)
                if let (Some(grab), false, Surf::Over(over)) = (d.grab, d.frame_pending, &d.window) {
                    match grab {
                        Grab::Move(from) => {
                            d.at = [(d.at[0] - (p[0] - from[0]).round() as i32).max(0), (d.at[1] - (p[1] - from[1]).round() as i32).max(0)];
                            over.set_margin(0, d.at[0], d.at[1], 0);
                            let surface = over.wl_surface().clone();
                            surface.frame(&qh, surface.clone());
                            over.commit();
                            d.frame_pending = true;
                        }
                        Grab::Size(from) => {
                            let width = (d.width as f32 - (p[0] - from[0])).round().clamp(200.0, 1600.0);
                            d.width = width as u32;
                            d.height = (width * d.shape).round().max(1.0) as u32;
                            over.set_size(d.width, d.height);
                            d.dirty = true;
                        }
                    }
                }
            }
            PointerEventKind::Leave { .. } => d.state.pointer_move([-1000.0; 2]),
            PointerEventKind::Press { button, .. } if button == BTN_LEFT => {
                d.state.pointer_down(p);
                d.pressed_at = p;
                d.input = true;
            }
            PointerEventKind::Press { button, .. } if button == BTN_RIGHT => {
                d.state.pointer_right_down(p);
                d.input = true;
            }
            PointerEventKind::Release { button, .. } if button == BTN_LEFT => {
                d.state.pointer_up();
                d.grab = None;
                d.input = true;
            }
            PointerEventKind::Axis { vertical, .. } => {
                let dy = if vertical.discrete != 0 { vertical.discrete as f32 * 40.0 } else { vertical.absolute as f32 };
                d.state.pointer_scroll(dy);
            }
            _ => {}
        }
    }

    pub(super) fn dialog_modifiers(&mut self, mods: KeyMods) {
        for d in &mut self.dialogs {
            d.state.mods = mods;
        }
    }

    /// A key while a dialog has the keyboard: its text fields first; Esc shuts it.
    pub(super) fn dialog_key(&mut self, id: u32, key: Key, mods: KeyMods) {
        let Some(d) = self.dialog_mut(id) else { return };
        d.input = true;
        if !d.state.key(key, mods) && key == Key::Esc {
            self.dismiss_dialog(id);
        } else {
            self.schedule_dialog(id);
        }
    }

    fn draw_dialog(&mut self, id: u32) {
        if id == PIP {
            // a hidden main window draws nothing, and so reads nothing: what arrived is read here
            self.app.tick(&mut self.host);
            if self.app.pip().is_none() {
                self.close_dialog(PIP);
                self.schedule();
                return;
            }
        }
        let Some(d) = self.dialogs.iter_mut().find(|d| d.spec.id == id) else { return };
        d.dirty = false;
        d.host.appearance = self.host.appearance.clone();
        let look = &d.host.appearance;
        if let Some(shadow) = &mut d.shadow {
            let radius = look.foreign.then(|| look.radius.clamp(0.0, 40.0).round() as usize);
            shadow.set(d.window.wl_surface(), radius, &self.shm, &self.qh);
        }
        let fs = match (&d.viewport, d.frac) {
            (Some(_), Some(f)) => f.max(0.5),
            _ => d.scale as f32,
        };
        let (w, h) = ((d.width as f32 * fs).round() as usize, (d.height as f32 * fs).round() as usize);
        d.frame.resize(w, h);
        crate::canvas::set_corner_smoothing(look.corners);
        crate::canvas::set_glass_look(crate::canvas::GlassLook { look: look.glass_look, tint: look.glass_tint, border: look.glass_border, dark: look.dark, drop: look.glass_drop });
        // solid: there is a window of the same program right behind
        let (bg, _) = self.app.background(look);
        let style = self.app.style(look);
        let dt = d.state.begin_frame();
        d.host.scale = fs;
        d.host.cursor = None;
        let size = [d.width as f32, d.height as f32];
        let mut recorder = Recorder::new(&mut self.gfx, fs);
        let mut ui = Ui::new(&mut recorder, &mut d.state, style, dt);
        if id == PIP {
            self.app.draw_pip(&mut ui, size, &mut d.host);
        } else {
            self.app.draw_dialog(id, &mut ui, size, &mut d.host);
        }
        let seen = ui.edit_seen;
        let cmds = recorder.cmds;
        let (drag, resize) = (std::mem::take(&mut d.host.drag), d.host.resize.take());
        match &d.window {
            Surf::Window(window) => {
                if let Some(seat) = &self.seat {
                    if let Some(edge) = resize {
                        window.resize(seat, self.serial, edge.raw());
                    } else if drag {
                        window.move_(seat, self.serial);
                    }
                }
            }
            Surf::Over(_) if resize.is_some() => d.grab = Some(Grab::Size(d.pressed_at)),
            Surf::Over(_) if drag => d.grab = Some(Grab::Move(d.pressed_at)),
            Surf::Over(_) => {}
        }
        // the pointer's shape, while it is here
        let want = d.host.cursor.unwrap_or(d.state.cursor);
        if self.pointer_on_dialog == Some(id) && d.shown_cursor != Some(want) && self.enter_serial != 0 {
            if let Some(dev) = &self.shape_device {
                dev.set_shape(self.enter_serial, shape_of(want));
                d.shown_cursor = Some(want);
            }
        }
        d.state.end_frame(seen);
        let more = d.state.animating() || std::mem::take(&mut d.host.redraw);
        d.dirty |= more;
        let surface = d.window.wl_surface().clone();
        let (pool, buffers) = (&mut d.pool, &mut d.buffers);
        let mut chosen = None;
        let chosen_out = &mut chosen;
        let damage = d.frame.update_into(cmds, &mut self.gfx, (bg, 1.0), fs, move |damage: &[[i32; 4]]| {
            let i = ready_buffer(pool, buffers, w, h, damage)?;
            *chosen_out = Some(i);
            buffers[i].buffer.canvas(pool)
        });
        if let (Some(damage), Some(i)) = (damage, chosen) {
            for (k, kept) in d.buffers.iter_mut().enumerate() {
                if k != i {
                    kept.stale.extend_from_slice(&damage);
                }
            }
            if d.host.appearance.foreign {
                let radius = d.host.appearance.radius.clamp(0.0, 40.0) * fs;
                if let Some(px) = d.buffers[i].buffer.canvas(&mut d.pool) {
                    round_corners(px, w, h, radius, &damage);
                    let (tone, alpha) = edge_line(d.host.appearance.dark);
                    outline(px, w, h, radius, fs.max(1.0), tone, alpha, &damage);
                }
            }
            let kept = d.buffers.remove(i);
            d.buffers.push(kept);
            match (&d.viewport, d.frac) {
                (Some(v), Some(_)) => {
                    surface.set_buffer_scale(1);
                    v.set_destination(d.width as i32, d.height as i32);
                }
                _ => surface.set_buffer_scale(d.scale),
            }
            for r in &damage {
                surface.damage_buffer(r[0], r[1], r[2] - r[0], r[3] - r[1]);
            }
            surface.frame(&self.qh, surface.clone());
            if d.buffers.last().expect("just pushed").buffer.attach_to(&surface).is_ok() {
                d.window.commit();
                d.frame_pending = true;
            }
        } else if more || !d.frame.is_valid() {
            d.dirty = true;
            surface.frame(&self.qh, surface.clone());
            d.window.commit();
            d.frame_pending = true;
        }
        let (input, quit) = (std::mem::take(&mut d.input), std::mem::take(&mut d.host.quit));
        if quit {
            self.dismiss_dialog(id);
            return;
        }
        if input {
            // what was changed here shows in the main window
            self.schedule();
            self.sync_dialogs();
        }
    }
}
