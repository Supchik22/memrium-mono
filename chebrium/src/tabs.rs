//! A strip of tabs for a title row or a toolbar, shaped like a browser's: the open tab rises out of the page, the rest lie
//! flat; opening and closing glide, a tab you take by the title follows the pointer and the others slide out of its way.
//!
//! The caller keeps one [`TabStrip`] for as long as the tabs are on screen, describes the tabs each frame as
//! [`TabSpec`]s (an `id` that stays with a tab however they are ordered is what the animation follows), and acts on the
//! [`TabEvent`]s that come back. Looks are parameters of [`TabStyle`], never branches in the program.
//!
//! ```ignore
//! let specs: Vec<TabSpec> = docs.iter().map(|d| TabSpec::new(d.id, &d.name).icon("file-text").dirty(d.dirty)).collect();
//! let out = self.strip.draw(ui, [x, 0.0, w, 46.0], &specs, self.open, &TabStyle::default().page(sheet, solid));
//! for e in out.events {
//!     match e {
//!         TabEvent::Select(i) => self.open = i,
//!         TabEvent::Close(i) => self.close(i),
//!         TabEvent::New => self.new_tab(),
//!         TabEvent::Move { from, to } => { self.docs.swap_move(from, to); self.open = to }
//!         TabEvent::Context(i, at) => self.menu_for(i, at),
//!     }
//! }
//! host.redraw |= out.moving;
//! used |= out.used; // for `chrome::integrated`: a press on a tab is not a drag of the window
//! ```

use crate::draw::Align;
use crate::picture::Pic;
use crate::ui::{Cursor, Ui};
use crate::widgets;
use std::collections::HashMap;
use std::sync::Arc;

/// How a tab is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Shape {
    /// The open tab is a block of the page's colour rising out of the row, with feet that flow into the page.
    #[default]
    Chrome,
    /// Every tab is a pill; the open one is filled with the accent.
    Pill,
    /// Plain tabs; the open one has an accent line under it.
    Underline,
    /// Plain tabs; the open one has a soft square plate.
    Flat,
}

/// When a tab shows its close button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CloseButton {
    /// On the tab under the pointer and on the open one.
    #[default]
    Hover,
    Always,
    /// Only on the open tab.
    Active,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Side {
    Left,
    #[default]
    Right,
}

/// What happens when there are more tabs than room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Overflow {
    /// The tabs get narrower, down to a floor.
    #[default]
    Shrink,
    /// The tabs keep their least width and the strip scrolls (wheel; the open tab is kept in view).
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NewButton {
    /// A `+` right after the last tab.
    #[default]
    Inline,
    /// A `+` at the right end of the strip.
    Edge,
    None,
}

/// Every look of the strip. `TabStyle::default()` is a browser's.
#[derive(Clone, Debug, PartialEq)]
pub struct TabStyle {
    pub shape: Shape,
    /// empty space above the tabs in the strip's rectangle
    pub top: f32,
    pub min_width: f32,
    pub max_width: f32,
    /// a pinned tab shows its icon only
    pub pinned_width: f32,
    /// the space between tabs (negative: they overlap)
    pub gap: f32,
    /// the corner of a tab (and of the feet)
    pub radius: f32,
    /// the Chrome shape's feet; off leaves a plain rounded block
    pub feet: bool,
    /// hairlines between tabs that lie side by side
    pub separators: bool,
    pub icons: bool,
    pub close: CloseButton,
    pub close_side: Side,
    /// an unsaved tab shows a dot where the close button is until the pointer comes
    pub dirty_dot: bool,
    pub font: f32,
    pub bold_active: bool,
    /// the open tab is this many times as wide as the others, in shares of the free room (0: the same)
    pub active_grow: f32,
    /// speed of the glide of positions and widths (0 turns the animation off)
    pub glide: f32,
    /// how tightly a dragged tab follows the pointer (higher is tighter; 0: exactly)
    pub follow: f32,
    pub reorder: bool,
    /// the wheel over the strip changes the open tab (when it does not scroll)
    pub wheel_switch: bool,
    pub double_click_new: bool,
    pub new_button: NewButton,
    pub overflow: Overflow,
    /// what the open tab is made of in the Chrome and Flat shapes: colour and opacity of the page it joins
    pub page: Option<([f32; 3], f32)>,
    pub hover_alpha: f32,
    pub inactive_alpha: f32,
    /// thickness of the open tab's line in the Underline shape
    pub bar: f32,
}

impl Default for TabStyle {
    fn default() -> TabStyle {
        TabStyle {
            shape: Shape::Chrome,
            top: 6.0,
            min_width: 90.0,
            max_width: 240.0,
            pinned_width: 42.0,
            gap: 0.0,
            radius: 10.0,
            feet: true,
            separators: true,
            icons: true,
            close: CloseButton::Hover,
            close_side: Side::Right,
            dirty_dot: true,
            font: 13.0,
            bold_active: false,
            active_grow: 0.0,
            glide: 18.0,
            follow: 38.0,
            reorder: true,
            wheel_switch: false,
            double_click_new: true,
            new_button: NewButton::Inline,
            overflow: Overflow::Shrink,
            page: None,
            hover_alpha: 0.09,
            inactive_alpha: 0.62,
            bar: 2.0,
        }
    }
}

impl TabStyle {
    /// The page the open tab joins: its colour and opacity (what you fill the window below the strip with).
    pub fn page(mut self, colour: [f32; 3], alpha: f32) -> TabStyle {
        self.page = Some((colour, alpha));
        self
    }

    pub fn shape(mut self, s: Shape) -> TabStyle {
        self.shape = s;
        self
    }
}

/// One tab, as the program describes it this frame.
#[derive(Clone, Debug)]
pub struct TabSpec<'a> {
    /// stays with the tab through reordering, closing and opening others: the animation follows it
    pub id: u64,
    pub title: &'a str,
    pub icon: Option<&'a str>,
    pub dirty: bool,
    pub pinned: bool,
    /// a mark of the tab's own colour (a dot beside the icon, the line in the Underline shape)
    pub colour: Option<[f32; 3]>,
}

impl<'a> TabSpec<'a> {
    pub fn new(id: u64, title: &'a str) -> TabSpec<'a> {
        TabSpec { id, title, icon: None, dirty: false, pinned: false, colour: None }
    }

    pub fn icon(mut self, name: &'a str) -> TabSpec<'a> {
        self.icon = Some(name);
        self
    }

    pub fn dirty(mut self, on: bool) -> TabSpec<'a> {
        self.dirty = on;
        self
    }

    pub fn pinned(mut self, on: bool) -> TabSpec<'a> {
        self.pinned = on;
        self
    }

    pub fn colour(mut self, c: [f32; 3]) -> TabSpec<'a> {
        self.colour = Some(c);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TabEvent {
    Select(usize),
    Close(usize),
    New,
    /// the tab at `from` was dragged to `to`: put it there in your list
    Move { from: usize, to: usize },
    /// the right button on a tab, and where
    Context(usize, [f32; 2]),
}

#[derive(Debug, Default)]
pub struct Out {
    pub events: Vec<TabEvent>,
    /// the pointer is on a tab, the `+` or a drag is under way: a press here is not the window's to drag
    pub used: bool,
    /// something is still gliding: ask for another frame
    pub moving: bool,
}

#[derive(Clone, Debug)]
struct Slot {
    id: u64,
    x: f32,
    w: f32,
    /// false: the tab is gone and its slot is closing
    live: bool,
    /// an eased 0..1 of being hovered, and of being the open tab
    hover: f32,
    open: f32,
}

#[derive(Clone, Debug)]
struct Drag {
    id: u64,
    /// where on the tab it was taken
    grab: f32,
    start: f32,
    moved: bool,
}

#[derive(Default)]
pub struct TabStrip {
    slots: Vec<Slot>,
    drag: Option<Drag>,
    scroll: f32,
    scroll_goal: f32,
    /// the strip's rectangle and the live tabs' rectangles of the last frame
    pub rect: [f32; 4],
    rects: Vec<[f32; 4]>,
    feet: HashMap<(u32, u32, u32, u32), Arc<Pic>>,
}

// ---- the parts that need no window, tested below

/// The widths of the live tabs: shares of the free room, pinned ones fixed, kept between the least and the most.
pub fn plan(pinned: &[bool], open: usize, avail: f32, style: &TabStyle) -> Vec<f32> {
    let n = pinned.len();
    let fixed: f32 = pinned.iter().filter(|p| **p).count() as f32 * style.pinned_width;
    let gaps = style.gap * n.saturating_sub(1) as f32;
    let weight = |i: usize| if i == open { 1.0 + style.active_grow } else { 1.0 };
    let shares: f32 = (0..n).filter(|i| !pinned[*i]).map(weight).sum();
    let free = (avail - fixed - gaps).max(0.0);
    let floor = match style.overflow {
        Overflow::Scroll => style.min_width,
        Overflow::Shrink => style.min_width.min(44.0),
    };
    (0..n)
        .map(|i| {
            if pinned[i] {
                style.pinned_width
            } else if shares > 0.0 {
                (free * weight(i) / shares).clamp(floor, style.max_width.max(floor))
            } else {
                style.min_width
            }
        })
        .collect()
}

/// Make `slots` agree with `ids`: new tabs start closed, gone ones are kept (not live) beside the tab they were after,
/// and live ones follow the order of `ids`.
fn reconcile(slots: &mut Vec<Slot>, ids: &[u64], at: f32) {
    // a closing slot stays after the live tab that came before it
    let mut ghosts: Vec<(Option<u64>, Slot)> = Vec::new();
    let mut last_live: Option<u64> = None;
    let mut live: HashMap<u64, Slot> = HashMap::new();
    for s in slots.drain(..) {
        if ids.contains(&s.id) {
            last_live = Some(s.id);
            live.insert(s.id, Slot { live: true, ..s });
        } else {
            ghosts.push((last_live, Slot { live: false, ..s }));
        }
    }
    for g in ghosts.iter().filter(|g| g.0.is_none()) {
        slots.push(g.1.clone());
    }
    for id in ids {
        slots.push(live.remove(id).unwrap_or(Slot { id: *id, x: at, w: 0.0, live: true, hover: 0.0, open: 0.0 }));
        for g in ghosts.iter().filter(|g| g.0 == Some(*id)) {
            slots.push(g.1.clone());
        }
    }
}

fn approach(cur: f32, target: f32, speed: f32, dt: f32) -> f32 {
    if speed <= 0.0 || (cur - target).abs() < 0.25 {
        return target;
    }
    cur + (target - cur) * (1.0 - (-speed * dt).exp())
}

impl TabStrip {
    /// The live tabs' rectangles as drawn last (for a middle click or a context menu the program catches itself).
    pub fn rects(&self) -> &[[f32; 4]] {
        &self.rects
    }

    pub fn tab_at(&self, p: [f32; 2]) -> Option<usize> {
        self.rects.iter().position(|r| p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3])
    }

    pub fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.moved)
    }

    /// The foot of the open tab: the corner between its side and the page, filled, with a hollow curve.
    fn foot(&mut self, ui: &mut Ui<'_>, colour: [f32; 3], alpha: f32, r: f32, left: bool) -> Arc<Pic> {
        let key = (((colour[0] * 255.0) as u32) << 16 | ((colour[1] * 255.0) as u32) << 8 | (colour[2] * 255.0) as u32, (alpha * 255.0) as u32, r.round() as u32, left as u32);
        let _ = &ui;
        self.feet
            .entry(key)
            .or_insert_with(|| {
                let n = (r.round() as u32 * 3).max(6);
                let mut px = vec![0u8; (n * n * 4) as usize];
                for y in 0..n {
                    for x in 0..n {
                        // the curve's centre is the box's top corner away from the tab
                        let (u, v) = if left { (x as f32 + 0.5, y as f32 + 0.5) } else { ((n - 1 - x) as f32 + 0.5, y as f32 + 0.5) };
                        let d = (u * u + v * v).sqrt();
                        let a = (d - n as f32 + 0.5).clamp(0.0, 1.0) * alpha;
                        let i = ((y * n + x) * 4) as usize;
                        px[i..i + 4].copy_from_slice(&[(colour[0] * 255.0) as u8, (colour[1] * 255.0) as u8, (colour[2] * 255.0) as u8, (a * 255.0) as u8]);
                    }
                }
                Arc::new(Pic::from_rgba(n, n, &px))
            })
            .clone()
    }

    #[allow(clippy::too_many_lines)]
    pub fn draw(&mut self, ui: &mut Ui<'_>, rect: [f32; 4], tabs: &[TabSpec<'_>], open: usize, style: &TabStyle) -> Out {
        let mut out = Out::default();
        self.rect = rect;
        let dt = ui.dt();
        let (ink, accent, dark) = (ui.ink, ui.accent, ui.dark);
        let ids: Vec<u64> = tabs.iter().map(|t| t.id).collect();
        let at = rect[0] - self.scroll;
        reconcile(&mut self.slots, &ids, at);
        let n = tabs.len();
        let open = open.min(n.saturating_sub(1));
        let (page, page_a) = style.page.unwrap_or_else(|| (crate::design::Tonal::new(accent, dark).container, if dark { 0.32 } else { 0.86 }));
        let top = rect[1] + style.top;
        let h = rect[3] - style.top;
        let button = if style.new_button == NewButton::None { 0.0 } else { 34.0 };
        // ---- widths and where they put the tabs
        let ghosts: f32 = self.slots.iter().filter(|s| !s.live).map(|s| s.w).sum();
        let avail = (rect[2] - button - ghosts).max(40.0);
        let pinned: Vec<bool> = tabs.iter().map(|t| t.pinned).collect();
        let want = plan(&pinned, open, avail, style);
        let mut cursor = rect[0] - self.scroll;
        let mut live_i = 0;
        let mut moving = false;
        let drag_id = self.drag.as_ref().filter(|d| d.moved).map(|d| d.id);
        for s in self.slots.iter_mut() {
            let target = if s.live { want[live_i] } else { 0.0 };
            let was = s.w;
            s.w = approach(s.w, target, style.glide, dt);
            moving |= (s.w - target).abs() > 0.25 || was != s.w && (s.w - target).abs() > 0.25;
            if s.live {
                let is_open = live_i == open;
                s.open = approach(s.open, if is_open { 1.0 } else { 0.0 }, if style.glide > 0.0 { style.glide * 1.4 } else { 0.0 }, dt);
                moving |= (s.open - if is_open { 1.0 } else { 0.0 }).abs() > 0.01;
                live_i += 1;
            }
            if Some(s.id) != drag_id {
                let was_x = s.x;
                s.x = approach(s.x, cursor, style.glide * 1.3, dt);
                moving |= (s.x - cursor).abs() > 0.25 || was_x != s.x && (s.x - cursor).abs() > 0.25;
            }
            cursor += s.w + style.gap;
        }
        self.slots.retain(|s| s.live || s.w > 0.5);
        let content_end = cursor - style.gap + self.scroll;
        // ---- scrolling when the tabs do not fit
        if style.overflow == Overflow::Scroll {
            let view = rect[2] - button;
            let max = (content_end - rect[0] - view).max(0.0);
            let strip = [rect[0], rect[1], rect[2] - button, rect[3]];
            if ui.scroll != 0.0 && ui.hit(strip) && max > 0.0 {
                self.scroll_goal = (self.scroll_goal + ui.scroll).clamp(0.0, max);
                ui.scroll = 0.0;
            }
            if let Some(s) = self.slots.iter().filter(|s| s.live).nth(open) {
                let (a, b) = (s.x + self.scroll - rect[0], s.x + self.scroll - rect[0] + s.w);
                if self.drag.is_none() && (a < self.scroll_goal || b > self.scroll_goal + view) && moving == false {
                    self.scroll_goal = if a < self.scroll_goal { a } else { b - view }.clamp(0.0, max);
                }
            }
            self.scroll_goal = self.scroll_goal.clamp(0.0, max);
            let before = self.scroll;
            self.scroll = approach(self.scroll, self.scroll_goal, 16.0, dt);
            moving |= (self.scroll - before).abs() > 0.01 || (self.scroll - self.scroll_goal).abs() > 0.25;
        } else {
            self.scroll = 0.0;
            self.scroll_goal = 0.0;
            if style.wheel_switch && n > 1 && ui.scroll != 0.0 && ui.hit(rect) {
                let to = if ui.scroll > 0.0 { (open + 1).min(n - 1) } else { open.saturating_sub(1) };
                ui.scroll = 0.0;
                if to != open {
                    out.events.push(TabEvent::Select(to));
                }
            }
        }
        // ---- the dragged tab follows the pointer
        let strip_right = rect[0] + rect[2] - button;
        if let Some(d) = self.drag.clone() {
            if ui.held {
                if !d.moved && (ui.mouse[0] - d.start).abs() > 5.0 {
                    if let Some(dd) = self.drag.as_mut() {
                        dd.moved = true;
                    }
                }
            } else {
                self.drag = None;
            }
        }
        if let Some(d) = self.drag.clone().filter(|d| d.moved) {
            if let Some(i) = self.slots.iter().position(|s| s.id == d.id) {
                let w = self.slots[i].w;
                // (it may go to the end of the tabs, not beyond: the last place is reachable however wide it is)
                let limit = content_end.min(strip_right).max(rect[0] + w);
                let target = (ui.mouse[0] - d.grab).clamp(rect[0], limit - w);
                let x = approach(self.slots[i].x, target, style.follow, dt);
                self.slots[i].x = x;
                moving = true;
                // its leading edge past the middle of a neighbour: they change places
                let (left, right) = (x, x + w);
                let from = self.slots.iter().filter(|s| s.live).position(|s| s.id == d.id).unwrap_or(0);
                let others: Vec<(usize, f32)> = self.slots.iter().filter(|s| s.live).enumerate().filter(|(_, s)| s.id != d.id).map(|(k, s)| (k, s.x + s.w / 2.0)).collect();
                let ahead = others.iter().filter(|(k, c)| *k > from && right > *c).count();
                let behind = others.iter().filter(|(k, c)| *k < from && left < *c).count();
                let to = from + ahead - behind;
                if to != from {
                    out.events.push(TabEvent::Move { from, to });
                }
                ui.want_cursor(Cursor::Grabbing);
            }
        }
        // ---- draw: the resting tabs, then the open one, then the one in the hand
        ui.push_clip([rect[0], rect[1], rect[2] - button, rect[3] + 1.0]);
        self.rects.clear();
        let live: Vec<usize> = (0..self.slots.len()).filter(|i| self.slots[*i].live).collect();
        let hover_live = if self.drag.as_ref().is_some_and(|d| d.moved) {
            None
        } else {
            live.iter().position(|&si| {
                let s = &self.slots[si];
                ui.hit([s.x, top, s.w, h])
            })
        };
        for (k, &si) in live.iter().enumerate() {
            let s = &self.slots[si];
            self.rects.push([s.x, top, s.w, h]);
            let _ = k;
        }
        let order: Vec<usize> = {
            let mut o: Vec<usize> = (0..self.slots.len()).collect();
            // (closing tabs first, so the open one and the dragged one are on top)
            o.sort_by_key(|&si| {
                let s = &self.slots[si];
                if Some(s.id) == drag_id { 3 } else if s.live && live.iter().position(|&l| l == si) == Some(open) { 2 } else if s.live { 1 } else { 0 }
            });
            o
        };
        let mut close_hit = None;
        let mut select = None;
        for &si in &order {
            let li = live.iter().position(|&l| l == si);
            let s = self.slots[si].clone();
            if s.w < 2.0 {
                continue;
            }
            let (x, w) = (s.x, s.w);
            let spec = li.map(|l| &tabs[l]);
            let is_open = li == Some(open);
            let hov = li.is_some() && li == hover_live && drag_id.is_none();
            let fade = (w / style.min_width.min(60.0)).clamp(0.0, 1.0);
            // the body
            let hov_t = approach(s.hover, if hov { 1.0 } else { 0.0 }, 30.0, dt);
            self.slots[si].hover = hov_t;
            moving |= (hov_t - if hov { 1.0 } else { 0.0 }).abs() > 0.02;
            let lift = if Some(s.id) == drag_id { 1.0 } else { 0.0 };
            match style.shape {
                Shape::Chrome => {
                    if is_open || s.open > 0.01 && li.is_some() {
                        let a = page_a * s.open.max(if is_open { 1.0 } else { 0.0 });
                        ui.push_clip([x - style.radius, rect[1], w + 2.0 * style.radius, rect[1] + rect[3] - rect[1]]);
                        ui.fill([x, top, w, h + 16.0], style.radius, page, a);
                        if style.feet && is_open && s.open > 0.95 {
                            let fr = style.radius.min(h * 0.5);
                            let l = self.foot(ui, page, page_a, fr, true);
                            let rr = self.foot(ui, page, page_a, fr, false);
                            let by = rect[1] + rect[3] - fr;
                            ui.picture([x - fr, by, fr, fr], &l, [0.0, 0.0, 1.0, 1.0].map(|v| v * (fr.round() as f32 * 3.0).max(6.0)), 1.0);
                            ui.picture([x + w, by, fr, fr], &rr, [0.0, 0.0, 1.0, 1.0].map(|v| v * (fr.round() as f32 * 3.0).max(6.0)), 1.0);
                        }
                        ui.pop_clip();
                    }
                    if !is_open && hov_t > 0.01 {
                        ui.fill([x + 2.0, top + 3.0, w - 4.0, h - 6.0], style.radius - 1.0, ink, style.hover_alpha * hov_t);
                    }
                }
                Shape::Pill => {
                    let rr = (h - 8.0) / 2.0;
                    if s.open > 0.01 && li.is_some() {
                        ui.fill([x + 2.0, top + 4.0, w - 4.0, h - 8.0], rr, accent, 0.9 * s.open);
                    } else if hov_t > 0.01 {
                        ui.fill([x + 2.0, top + 4.0, w - 4.0, h - 8.0], rr, ink, style.hover_alpha * hov_t);
                    }
                }
                Shape::Underline => {
                    if hov_t > 0.01 && !is_open {
                        ui.fill([x + 2.0, top + 3.0, w - 4.0, h - 6.0], 6.0, ink, style.hover_alpha * hov_t);
                    }
                    if s.open > 0.01 && li.is_some() {
                        let c = spec.and_then(|t| t.colour).unwrap_or(accent);
                        let bw = (w - 16.0) * s.open;
                        ui.fill([x + (w - bw) / 2.0, top + h - style.bar - 1.0, bw, style.bar], style.bar / 2.0, c, 1.0);
                    }
                }
                Shape::Flat => {
                    if s.open > 0.01 && li.is_some() {
                        ui.fill([x + 2.0, top + 3.0, w - 4.0, h - 6.0], 6.0, ink, 0.10 * s.open);
                    } else if hov_t > 0.01 {
                        ui.fill([x + 2.0, top + 3.0, w - 4.0, h - 6.0], 6.0, ink, style.hover_alpha * hov_t);
                    }
                }
            }
            let Some(spec) = spec else { continue };
            // a hairline on the left of a resting tab, unless it or its neighbour is lit
            if style.separators && matches!(style.shape, Shape::Chrome | Shape::Flat | Shape::Underline) && s.open < 0.5 && hov_t < 0.1 && lift == 0.0 {
                let prev_lit = li.and_then(|l| l.checked_sub(1)).is_some_and(|p| p == open || Some(p) == hover_live);
                if li.is_some_and(|l| l > 0) && !prev_lit {
                    ui.fill([x - style.gap.max(0.0) / 2.0, top + 10.0, 1.0, h - 20.0], 0.0, ink, 0.16 * fade);
                }
            }
            // what is on it: close button, icon, title
            let text_a = (if is_open { 0.95 } else { style.inactive_alpha + (0.95 - style.inactive_alpha) * hov_t }) * fade;
            let on_accent = style.shape == Shape::Pill && s.open > 0.5;
            let tc = if on_accent { ui.on_plate() } else { ink };
            let shows_close = !spec.pinned
                && w >= 64.0
                && match style.close {
                    CloseButton::Never => false,
                    CloseButton::Always => true,
                    CloseButton::Active => is_open,
                    CloseButton::Hover => is_open || hov,
                };
            let cs = 22.0;
            let cy = top + h / 2.0 + if style.shape == Shape::Underline { -1.0 } else { 0.0 } + 1.0;
            let (close_x, mut left, mut right) = match style.close_side {
                Side::Right => (x + w - 8.0 - cs, x + 12.0, x + w - 10.0),
                Side::Left => (x + 8.0, x + 12.0, x + w - 12.0),
            };
            let slot_used = shows_close || (spec.dirty && style.dirty_dot && !spec.pinned && w >= 64.0);
            if slot_used {
                match style.close_side {
                    Side::Right => right = close_x - 2.0,
                    Side::Left => left = close_x + cs + 2.0,
                }
            }
            let cr = [close_x, cy - cs / 2.0, cs, cs];
            if slot_used && li.is_some() {
                let over = shows_close && ui.hit(cr) && drag_id.is_none();
                if shows_close {
                    if over {
                        ui.fill(cr, cs / 2.0, tc, 0.15);
                        ui.want_cursor(Cursor::Pointer);
                        if ui.click {
                            close_hit = li;
                        }
                    }
                    ui.glyph(cr[0] + cs / 2.0, cr[1] + cs / 2.0, 12.0, "x", tc, (if over { 0.95 } else { 0.55 }) * fade);
                } else {
                    ui.fill([cr[0] + 7.0, cr[1] + 7.0, 8.0, 8.0], 4.0, accent, fade);
                }
            }
            if spec.pinned {
                if let Some(ic) = spec.icon {
                    ui.glyph(x + w / 2.0, cy, 15.0, ic, tc, text_a);
                }
            } else {
                if let (Some(c), true) = (spec.colour, style.shape != Shape::Underline) {
                    ui.fill([left, cy - 3.0, 6.0, 6.0], 3.0, c, fade);
                    left += 11.0;
                }
                if let (Some(ic), true) = (spec.icon, style.icons) {
                    if w >= 56.0 {
                        ui.glyph(left + 7.0, cy, 14.0, ic, tc, text_a * 0.9);
                        left += 21.0;
                    }
                }
                let room = (right - left).max(0.0);
                if room > 12.0 {
                    let shown = widgets::fit(ui, spec.title, style.font, is_open && style.bold_active, room);
                    ui.text_raw(left, cy + style.font * 0.36, &shown, style.font, is_open && style.bold_active, tc, text_a, Align::Left);
                }
            }
            // a press on the body takes the tab (and starts a drag)
            let over_close = slot_used && shows_close && ui.hit(cr);
            if li.is_some() && hov && !over_close {
                if ui.click && close_hit.is_none() {
                    select = li;
                }
                if ui.right_click {
                    out.events.push(TabEvent::Context(li.unwrap_or(0), ui.mouse));
                }
            }
            out.used |= hov;
        }
        ui.pop_clip();
        // ---- the new-tab button
        let plus = match style.new_button {
            NewButton::None => None,
            NewButton::Edge => Some([rect[0] + rect[2] - 32.0, top + (h - 28.0) / 2.0, 28.0, 28.0]),
            NewButton::Inline => {
                let end = self.slots.iter().map(|s| s.x + s.w).fold(rect[0], f32::max).min(rect[0] + rect[2] - 32.0);
                Some([end + 4.0, top + (h - 28.0) / 2.0, 28.0, 28.0])
            }
        };
        if let Some(p) = plus {
            let over = ui.hit(p) && drag_id.is_none();
            if over {
                ui.fill(p, 14.0, ink, 0.12);
                ui.want_cursor(Cursor::Pointer);
            }
            ui.glyph(p[0] + 14.0, p[1] + 14.0, 15.0, "plus", ink, if over { 0.95 } else { 0.6 });
            if over && ui.click {
                out.events.push(TabEvent::New);
            }
            out.used |= over;
        }
        if style.double_click_new && ui.double && ui.hit(rect) && hover_live.is_none() && plus.map_or(true, |p| !ui.hit(p)) && select.is_none() {
            out.events.push(TabEvent::New);
        }
        if let Some(i) = close_hit {
            out.events.push(TabEvent::Close(i));
        }
        if let Some(i) = select {
            if i != open {
                out.events.push(TabEvent::Select(i));
            }
            if style.reorder && n > 1 && !tabs[i].pinned {
                if let Some(s) = self.slots.iter().filter(|s| s.live).nth(i) {
                    self.drag = Some(Drag { id: s.id, grab: ui.mouse[0] - s.x, start: ui.mouse[0], moved: false });
                }
            }
        }
        out.used |= self.drag.is_some();
        out.moving = moving || self.drag.as_ref().is_some_and(|d| d.moved) || self.slots.iter().any(|s| !s.live);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: u64, live: bool, w: f32) -> Slot {
        Slot { id, x: 0.0, w, live, hover: 0.0, open: 0.0 }
    }

    #[test]
    fn tabs_share_the_room_between_the_least_and_the_most() {
        let st = TabStyle::default();
        assert_eq!(plan(&[false; 3], 0, 600.0, &st), vec![200.0; 3]);
        // few tabs stop at the most
        assert_eq!(plan(&[false; 2], 0, 900.0, &st), vec![240.0; 2]);
        // many tabs shrink below the usual least, to the floor
        let w = plan(&[false; 20], 0, 600.0, &st);
        assert!(w.iter().all(|w| (*w - 44.0).abs() < 1e-3));
        // scrolling keeps the least width
        let sc = TabStyle { overflow: Overflow::Scroll, ..TabStyle::default() };
        assert!(plan(&[false; 20], 0, 600.0, &sc).iter().all(|w| (*w - 90.0).abs() < 1e-3));
    }

    #[test]
    fn pinned_tabs_are_narrow_and_the_open_one_can_grow() {
        let st = TabStyle { active_grow: 1.0, ..TabStyle::default() };
        let w = plan(&[true, false, false], 1, 500.0, &st);
        assert_eq!(w[0], 42.0);
        assert!(w[1] > w[2]);
        assert!((w[0] + w[1] + w[2] - 500.0).abs() < 1.0 || w[1] == 240.0);
    }

    #[test]
    fn a_new_tab_starts_closed_and_a_gone_one_stays_to_close() {
        let mut slots = vec![s(1, true, 100.0), s(2, true, 100.0), s(3, true, 100.0)];
        reconcile(&mut slots, &[1, 3, 4], 500.0);
        let order: Vec<(u64, bool)> = slots.iter().map(|s| (s.id, s.live)).collect();
        // 2 is going, beside 1; 4 is new at the end
        assert_eq!(order, vec![(1, true), (2, false), (3, true), (4, true)]);
        assert_eq!(slots[3].w, 0.0);
        assert_eq!(slots[3].x, 500.0);
        assert_eq!(slots[1].w, 100.0);
    }

    #[test]
    fn live_tabs_follow_the_order_the_program_gives() {
        let mut slots = vec![s(1, true, 100.0), s(2, true, 100.0), s(3, true, 100.0)];
        reconcile(&mut slots, &[3, 1, 2], 0.0);
        assert_eq!(slots.iter().map(|s| s.id).collect::<Vec<_>>(), vec![3, 1, 2]);
        // a ghost whose tab was first stays first
        let mut slots = vec![s(9, false, 50.0), s(1, true, 100.0)];
        reconcile(&mut slots, &[1], 0.0);
        assert_eq!(slots.iter().map(|s| s.id).collect::<Vec<_>>(), vec![9, 1]);
    }

    #[test]
    fn the_glide_arrives_and_stops() {
        let mut v = 0.0;
        for _ in 0..200 {
            v = approach(v, 100.0, 18.0, 1.0 / 60.0);
        }
        assert_eq!(v, 100.0);
        assert_eq!(approach(10.0, 50.0, 0.0, 0.016), 50.0);
    }
}
