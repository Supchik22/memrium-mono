//! Windows of one program as tabs: several windows share one place, one of them is shown, and a row of tabs picks which.
//!
//! The tabs stand in the title bar we draw; a program that draws its own header gets a strip of them above it. A window
//! joins when it is dropped on the header of another window of the same program (or by itself, `Config::window_tabs`),
//! and leaves when its tab is pulled out of the row.
//!
//! The hidden ones are minimized (`Win::tabbed` says why), so hit testing, focus and drawing skip them by themselves.
//! Like tiling, nothing hooks the closing of windows: [`State::tab_sync`] looks at them every tick.

use crate::state::{Deco, Grab, Hit, Placed, State, Win};
use memrium_de::decor;
use memrium_de::renderer::{Align, Label, Panel};
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// The height of the strip above a program that draws its own header.
const STRIP: f32 = 34.0;
/// The widest a tab gets.
const TAB_MAX: f32 = 220.0;
/// A window dropped this far down from the top of another one still joins it (its header, when it draws its own).
const DROP_ZONE: f32 = 40.0;
/// How far up or down a tab is pulled before it comes out as a window.
const PULL: f32 = 28.0;

struct Group {
    ids: Vec<u64>,
    /// which one was shown last: when it closes, its neighbour is shown
    at: usize,
    /// where the shown one stands, for whichever is shown next
    frame: [f32; 4],
    restore: Option<[f32; 4]>,
    tile: Placed,
    ws: usize,
    /// just placed: the program has not drawn at this size yet, so its picture does not say how large the group is
    hold: Option<Instant>,
}

#[derive(Default)]
pub struct Tabs {
    groups: Vec<Group>,
    /// windows already looked at for joining by themselves
    seen: HashSet<u64>,
}

impl State {
    fn index_of(&self, id: u64) -> Option<usize> {
        self.wins.iter().position(|w| w.id == id)
    }

    fn group_of(&self, id: u64) -> Option<usize> {
        self.tabs.groups.iter().position(|g| g.ids.contains(&id))
    }

    fn can_tab(&self, w: &Win) -> bool {
        w.mapped && !w.or && !w.desk && !w.pip() && w.fs.is_none() && !w.app_id.is_empty() && !w.role.fixed_size() && !w.role.is_dialog()
    }

    /// The insets a window has while it is (or is no longer) one of a group.
    fn tab_insets(&self, w: &Win, grouped: bool) -> [f32; 4] {
        if w.fs.is_some() {
            [0.0; 4]
        } else if !grouped {
            self.client_ins(w)
        } else {
            // a maximized window keeps its bar while it has tabs to show in it
            let ours = decor::insets(&self.theme);
            if w.deco == Deco::Server && ours[1] > 0.0 {
                ours
            } else {
                [0.0, STRIP, 0.0, 0.0]
            }
        }
    }

    /// Put window `i` with its frame at `frame`.
    fn tab_place(&mut self, i: usize, frame: [f32; 4]) {
        let w = &mut self.wins[i];
        let (ix, iy) = (w.ins[0] + w.ins[2], w.ins[1] + w.ins[3]);
        w.x.target = frame[0];
        w.y.target = frame[1];
        let maximized = w.restore.is_some() && w.tile == Placed::Snapped(0);
        w.role.configure(Some((((frame[2] - ix) as i32).max(1), ((frame[3] - iy) as i32).max(1))), ((frame[0] + w.ins[0]) as i32, (frame[1] + w.ins[1]) as i32), Some(maximized), None);
    }

    fn set_tab_hidden(&mut self, i: usize, hidden: bool) {
        let w = &mut self.wins[i];
        w.tabbed = hidden;
        w.minimized = hidden;
        w.ws_hidden = false;
        w.min_k.target = if hidden { 1.0 } else { 0.0 };
        w.min_k.x = w.min_k.target;
        w.open_k.x = 1.0;
        w.open_k.target = 1.0;
    }

    /// Show window `id` in its group's place, hiding the one that was there. The caller sets the focus.
    pub fn tab_show(&mut self, id: u64) {
        let Some(g) = self.group_of(id) else { return };
        let Some(i) = self.index_of(id) else { return };
        let others: Vec<u64> = self.tabs.groups[g].ids.iter().copied().filter(|o| *o != id).collect();
        let was = others.iter().copied().find(|&o| self.index_of(o).is_some_and(|i| !self.wins[i].tabbed));
        self.tabs.groups[g].at = self.tabs.groups[g].ids.iter().position(|o| *o == id).unwrap_or(0);
        if !self.wins[i].tabbed {
            return;
        }
        if let Some(j) = was.and_then(|o| self.index_of(o)) {
            self.tab_remember(g, j);
            self.set_tab_hidden(j, true);
        }
        let group = &mut self.tabs.groups[g];
        group.hold = Some(Instant::now());
        let (frame, restore, tile, ws) = (group.frame, group.restore, group.tile, group.ws);
        self.set_tab_hidden(i, false);
        let ins = self.tab_insets(&self.wins[i], true);
        let w = &mut self.wins[i];
        (w.ins, w.restore, w.tile, w.ws) = (ins, restore, tile, ws);
        self.tab_place(i, frame);
        self.wins[i].x.snap();
        self.wins[i].y.snap();
        if let Some(o) = was {
            self.tile_rename(o, id);
        }
        self.invalidate();
    }

    /// Note where the shown window `i` of group `g` is.
    fn tab_remember(&mut self, g: usize, i: usize) {
        let w = &self.wins[i];
        if w.fs.is_some() {
            return;
        }
        let f = Self::frame_rect(w);
        let group = &mut self.tabs.groups[g];
        let settled = group.hold.is_none_or(|t| t.elapsed() > Duration::from_millis(600)) || ((f[2] - group.frame[2]).abs() < 2.0 && (f[3] - group.frame[3]).abs() < 2.0);
        if settled {
            group.hold = None;
            (group.frame[2], group.frame[3]) = (f[2], f[3]);
        }
        (group.frame[0], group.frame[1]) = (w.x.target, w.y.target);
        (group.restore, group.tile, group.ws) = (w.restore, w.tile, w.ws);
    }

    /// Window `id` (with the tabs it has) joins the group of `onto` and is the one shown.
    fn tab_join(&mut self, id: u64, onto: u64) {
        let Some(t) = self.index_of(onto) else { return };
        if id == onto || self.group_of(id).is_some_and(|g| self.group_of(onto) == Some(g)) {
            return;
        }
        let moving = match self.group_of(id) {
            Some(g) => self.tabs.groups.remove(g).ids,
            None => vec![id],
        };
        let g = match self.group_of(onto) {
            Some(g) => g,
            None => {
                let w = &self.wins[t];
                let frame = Self::frame_rect(w);
                self.tabs.groups.push(Group { ids: vec![onto], at: 0, frame, restore: w.restore, tile: w.tile, ws: w.ws, hold: None });
                // the bar (or strip) is new: the program makes room for it inside the same frame
                let ins = self.tab_insets(w, true);
                if ins != self.wins[t].ins {
                    self.wins[t].ins = ins;
                    self.tabs.groups.last_mut().unwrap().hold = Some(Instant::now());
                    self.tab_place(t, frame);
                }
                self.wins[t].grouped = true;
                self.tabs.groups.len() - 1
            }
        };
        for &m in &moving {
            let Some(i) = self.index_of(m) else { continue };
            self.tile_forget(m);
            self.wins[i].grouped = true;
            self.wins[i].scale.target = 1.0;
            self.set_tab_hidden(i, true);
            self.tabs.groups[g].ids.push(m);
        }
        self.tab_show(id);
        if let Some(i) = self.index_of(id) {
            self.focus_window(i);
        }
        self.invalidate();
    }

    /// Window `id` leaves its group and stands on its own, at the size it had in it.
    fn tab_detach(&mut self, id: u64) {
        let Some(g) = self.group_of(id) else { return };
        let ids = self.tabs.groups[g].ids.clone();
        if self.index_of(id).is_some_and(|i| !self.wins[i].tabbed) {
            // its neighbour takes the place first
            let k = ids.iter().position(|o| *o == id).unwrap_or(0);
            let next = ids.get(k + 1).or_else(|| ids.get(k.wrapping_sub(1))).copied();
            if let Some(next) = next {
                self.tab_show(next);
            }
        }
        let Some(i) = self.index_of(id) else { return };
        let group = &self.tabs.groups[g];
        let (mut frame, restore) = (group.frame, group.restore);
        if let Some(r) = restore {
            (frame[2], frame[3]) = (r[2], r[3]);
        }
        self.tabs.groups[g].ids.retain(|o| *o != id);
        self.tabs.groups[g].at = self.tabs.groups[g].ids.iter().position(|o| self.index_of(*o).is_some_and(|j| !self.wins[j].tabbed)).unwrap_or(0);
        self.set_tab_hidden(i, false);
        self.wins[i].grouped = false;
        let ins = self.tab_insets(&self.wins[i], false);
        let w = &mut self.wins[i];
        (w.ins, w.restore, w.tile) = (ins, None, Placed::Snapped(0));
        self.tab_place(i, frame);
        self.focus_window(i);
        self.invalidate();
    }

    /// Bring the groups up to date with the windows: closed ones leave, a group of one is a window again, and a new window
    /// joins its program's others when the setting says so.
    pub fn tab_sync(&mut self) {
        let alive: HashSet<u64> = self.wins.iter().map(|w| w.id).collect();
        self.tabs.seen.retain(|id| alive.contains(id));
        let mut changed = false;
        let mut g = 0;
        while g < self.tabs.groups.len() {
            let before = self.tabs.groups[g].ids.len();
            self.tabs.groups[g].ids.retain(|id| alive.contains(id));
            let ids = self.tabs.groups[g].ids.clone();
            changed |= ids.len() != before;
            let shown = ids.iter().copied().find(|&id| self.index_of(id).is_some_and(|i| !self.wins[i].tabbed));
            match shown {
                Some(id) => {
                    let i = self.index_of(id).unwrap();
                    self.tabs.groups[g].at = ids.iter().position(|o| *o == id).unwrap_or(0);
                    self.tab_remember(g, i);
                }
                // the one shown was closed
                None if !ids.is_empty() => {
                    let next = ids[self.tabs.groups[g].at.min(ids.len() - 1)];
                    self.tab_show(next);
                    self.apply_focus();
                }
                None => {}
            }
            if ids.len() < 2 {
                if let Some(i) = ids.first().and_then(|&id| self.index_of(id)) {
                    let frame = self.tabs.groups[g].frame;
                    self.wins[i].grouped = false;
                    let ins = self.tab_insets(&self.wins[i], false);
                    if ins != self.wins[i].ins {
                        self.wins[i].ins = ins;
                        self.tab_place(i, frame);
                    }
                }
                self.tabs.groups.remove(g);
                changed = true;
                continue;
            }
            // something else (a theme, maximizing, fullscreen) may have given a window other insets: the bar stays
            let group = &self.tabs.groups[g];
            let (frame, restore, tile, ws) = (group.frame, group.restore, group.tile, group.ws);
            for id in ids {
                let Some(i) = self.index_of(id) else { continue };
                self.wins[i].grouped = true;
                let ins = self.tab_insets(&self.wins[i], true);
                if self.wins[i].tabbed {
                    let w = &mut self.wins[i];
                    (w.restore, w.tile, w.ws) = (restore, tile, ws);
                    (w.x.target, w.y.target) = (frame[0], frame[1]);
                } else if ins != self.wins[i].ins && self.wins[i].fs.is_none() {
                    self.wins[i].ins = ins;
                    self.tab_place(i, frame);
                    self.tabs.groups[g].hold = Some(Instant::now());
                    changed = true;
                }
            }
            g += 1;
        }
        self.tab_auto_join();
        if changed {
            self.invalidate();
        }
    }

    fn tab_auto_join(&mut self) {
        let new: Vec<u64> = self.wins.iter().filter(|w| w.mapped && !self.tabs.seen.contains(&w.id)).map(|w| w.id).collect();
        for id in new {
            self.tabs.seen.insert(id);
            if !self.config.window_tabs {
                continue;
            }
            let Some(i) = self.index_of(id).filter(|&i| self.can_tab(&self.wins[i])) else { continue };
            let w = &self.wins[i];
            let onto = self.wins.iter().rev().find(|o| o.id != id && o.app_id == w.app_id && o.ws == w.ws && !o.minimized && self.tabs.seen.contains(&o.id) && self.can_tab(o)).map(|o| o.id);
            if let Some(onto) = onto {
                self.tab_join(id, onto);
            }
        }
    }

    // ------------------------------------------------------------ dragging

    /// The window the dragged window `i` would join if let go now: the top one under the pointer, when it is the same
    /// program's and the pointer is on its header.
    fn tab_target(&self, i: usize) -> Option<u64> {
        let dragged = &self.wins[i];
        if !self.can_tab(dragged) {
            return None;
        }
        let p = self.mouse;
        let under = self.wins.iter().enumerate().rev().find(|(j, w)| *j != i && w.mapped && !w.minimized && !w.or && Self::in_rect(p, Self::frame_rect(w)))?.1;
        let zone = under.ins[1].max(DROP_ZONE);
        (p[1] < Self::frame_rect(under)[1] + zone && under.app_id == dragged.app_id && self.can_tab(under)).then_some(under.id)
    }

    /// While a window is dragged: ring the one it would join.
    pub fn tab_drag_hint(&mut self) {
        let target = match &self.grab {
            Some(Grab::Move { surf, .. }) => self.win_index(surf).and_then(|i| self.tab_target(i)),
            _ => None,
        };
        for w in &mut self.wins {
            let hint = Some(w.id) == target;
            if w.drop_hint != hint {
                w.drop_hint = hint;
            }
        }
    }

    /// The dragged window `i` was let go: did it join another?
    pub fn tab_drop(&mut self, i: usize) -> bool {
        let target = self.tab_target(i);
        for w in &mut self.wins {
            w.drop_hint = false;
        }
        let Some(onto) = target else { return false };
        self.tab_join(self.wins[i].id, onto);
        true
    }

    /// A tab is held and the pointer moved: along the row it changes places, out of the row it becomes a window.
    pub fn tab_drag(&mut self, id: u64, start: [f32; 2]) {
        let p = self.mouse;
        if (p[1] - start[1]).abs() > PULL {
            self.grab = None;
            self.tab_detach(id);
            let Some(i) = self.index_of(id) else { return };
            let Some(surf) = self.wins[i].role.surface() else { return };
            let width = Self::frame_rect(&self.wins[i])[2];
            let off = [(width / 4.0).min(160.0), self.wins[i].ins[1].max(24.0) / 2.0];
            let w = &mut self.wins[i];
            (w.x.target, w.y.target) = (p[0] - off[0], p[1] - off[1]);
            w.x.snap();
            w.y.snap();
            w.scale.target = 1.018;
            self.grab = Some(Grab::Move { surf, off, start: [f32::MAX; 2] });
            return;
        }
        let Some(g) = self.group_of(id) else { return };
        let Some(i) = self.wins.iter().position(|w| self.tabs.groups[g].ids.contains(&w.id) && !w.tabbed) else { return };
        let over = self.tab_rects(i).iter().find(|(_, r, _)| p[0] >= r[0] && p[0] <= r[0] + r[2]).map(|t| t.0);
        let ids = &mut self.tabs.groups[g].ids;
        let (Some(a), Some(b)) = (ids.iter().position(|o| *o == id), over.and_then(|o| ids.iter().position(|x| *x == o))) else { return };
        if a != b {
            ids.swap(a, b);
            self.invalidate();
        }
    }

    // ------------------------------------------------------------ the row of tabs

    /// The tabs in window `i`'s bar: whose each is, its box, and the box of its close mark.
    fn tab_rects(&self, i: usize) -> Vec<(u64, [f32; 4], [f32; 4])> {
        let w = &self.wins[i];
        let bar = w.ins[1];
        if !w.grouped || w.tabbed || bar <= 0.0 {
            return Vec::new();
        }
        let Some(g) = self.group_of(w.id) else { return Vec::new() };
        let ids = &self.tabs.groups[g].ids;
        let f = Self::frame_rect(w);
        let (x0, x1) = if w.deco == Deco::Server && decor::insets(&self.theme)[1] > 0.0 { decor::title_span(&self.theme, f) } else { (f[0] + 8.0, f[0] + f[2] - 8.0) };
        let width = ((x1 - x0) / ids.len() as f32).min(TAB_MAX).max(1.0);
        let (y, h) = (f[1] + 4.0, (bar - 8.0).max(16.0));
        ids.iter()
            .enumerate()
            .map(|(k, &id)| {
                let r = [x0 + k as f32 * width, y, width - 2.0, h];
                (id, r, [r[0] + r[2] - 22.0, y + (h - 18.0) / 2.0, 18.0, 18.0])
            })
            .collect()
    }

    /// The tab (or its close mark) at `p` in window `i`.
    pub fn tab_at(&self, i: usize, p: [f32; 2]) -> Option<Hit> {
        let (id, r, close) = self.tab_rects(i).into_iter().find(|(_, r, _)| Self::in_rect(p, *r))?;
        // (a tab too narrow for its mark is only a tab)
        Some(if r[2] > 56.0 && Self::in_rect(p, close) { Hit::TabClose(id) } else { Hit::Tab(id) })
    }

    /// The bar's tabs, drawn: the strip behind them (for a program with its own header), the tabs and their names.
    pub fn tab_panels(&mut self, i: usize, focused: bool) -> Vec<Panel> {
        let w = &self.wins[i];
        let f = Self::frame_rect(w);
        let server = w.deco == Deco::Server && decor::insets(&self.theme)[1] > 0.0;
        let dark = if server { w.chrome_theme(&self.theme).dark } else { w.content_dark.unwrap_or(self.theme.dark) };
        let mut out = Vec::new();
        if !server {
            let c = if dark { [0.15, 0.155, 0.17] } else { [0.91, 0.915, 0.93] };
            let radius = self.theme.window.radius.min(18.0);
            // (a little taller than the bar: the program's rounded top corners show this, not the desktop)
            let h = w.ins[1] + radius;
            out.push(Panel::solid(f[0] + f[2] / 2.0, f[1] + h / 2.0, f[2], h, radius, c, c).flat());
        }
        let ink: [f32; 3] = if dark { [0.95, 0.96, 0.98] } else { [0.10, 0.11, 0.14] };
        let wash: [f32; 3] = if dark { [1.0; 3] } else { [0.0; 3] };
        let fade = if focused { 1.0 } else { 0.6 };
        let mouse = self.mouse;
        let mut labels = Vec::new();
        for (id, r, close) in self.tab_rects(i) {
            let shown = id == w.id;
            let hover = Self::in_rect(mouse, r);
            let a = if shown { 0.14 } else if hover { 0.07 } else { 0.0 };
            if a > 0.0 {
                out.push(Panel::solid(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, r[2], r[3], 8.0, wash, wash).flat().alpha(a));
            } else {
                out.push(Panel::solid(r[0] + r[2] + 1.0, r[1] + r[3] / 2.0, 1.0, r[3] * 0.55, 0.0, wash, wash).flat().alpha(0.18));
            }
            let marked = r[2] > 56.0 && (shown || hover);
            if marked {
                let (cx, cy) = (close[0] + close[2] / 2.0, close[1] + close[3] / 2.0);
                if Self::in_rect(mouse, close) {
                    out.push(Panel::solid(cx, cy, close[2], close[3], 9.0, wash, wash).flat().alpha(0.16));
                }
                out.push(Panel::glyph(cx, cy, 9.0, "window-close", ink, 0.8 * fade));
            }
            let title = self.index_of(id).map(|j| self.wins[j].title.clone()).unwrap_or_default();
            let room = r[2] - 20.0 - if marked { 18.0 } else { 0.0 };
            let text = self.tab_title(&title, room);
            labels.push(Label::new(text, r[0] + 10.0, r[1] + r[3] / 2.0 + 4.5, 12.5, shown, ink, if shown { 0.95 } else { 0.62 } * fade, Align::Left));
        }
        out.extend(self.renderer.label_panels(&labels));
        out
    }

    fn tab_title(&self, title: &str, room: f32) -> String {
        if self.renderer.text_width(title, 12.5, true) <= room {
            return title.to_string();
        }
        let mut s: String = title.chars().take(80).collect();
        while s.pop().is_some() {
            let cut = format!("{}…", s.trim_end());
            if self.renderer.text_width(&cut, 12.5, true) <= room {
                return cut;
            }
        }
        String::new()
    }
}
