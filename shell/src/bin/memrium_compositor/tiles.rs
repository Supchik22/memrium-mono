//! Automatic tiling in the compositor: which windows take part, where the tree puts them, and what the keys and the
//! mouse do to it. The tree itself is `memrium_de::tiling`.
//!
//! Nothing here hooks the opening, closing or minimizing of windows: [`State::tile_sync`] looks at the windows every
//! tick and brings the trees (and the windows) up to date, so every way a window can come or go is covered.

use crate::state::{Deco, Grab, Placed, State};
use memrium_de::decor;
use memrium_de::tiling::{neighbour, Dir, Rect, Tree};
use std::collections::{HashMap, HashSet};

/// How far a keypress moves a border, logical px.
const STEP: f32 = 64.0;

#[derive(Default)]
pub struct Tiles {
    /// a tree for every (desktop, monitor) that has tiled windows
    trees: HashMap<(usize, usize), Tree>,
    /// windows the user let float
    floating: HashSet<u64>,
    /// where each window was before it was first tiled: it goes back there when it stops being a tile
    home: HashMap<u64, Rect>,
    /// the rectangle each window was last given
    given: HashMap<u64, Rect>,
    /// the window over its whole desktop for now
    zoomed: Option<u64>,
    /// the tiled window last in use: a new one halves it
    last: Option<u64>,
}

impl State {
    pub fn is_tiled(&self, idx: usize) -> bool {
        let w = &self.wins[idx];
        matches!(w.tile, Placed::Tiled { .. }) && w.restore.is_some()
    }

    fn monitor_of(&self, p: [f32; 2]) -> usize {
        self.mons.iter().position(|m| p[0] >= m[0] && p[0] < m[0] + m[2] && p[1] >= m[1] && p[1] < m[1] + m[3]).unwrap_or(0)
    }

    /// The part of monitor `mon` the tiles share.
    fn tile_area(&self, mon: usize) -> Rect {
        let m = self.mons.get(mon).copied().unwrap_or([0.0, 0.0, self.size[0], self.size[1]]);
        let a = self.work_area_at([m[0] + m[2] / 2.0, m[1] + m[3] / 2.0]);
        let g = self.config.tiling.gap.clamp(0.0, 64.0);
        [a[0] + g, a[1] + g, (a[2] - 2.0 * g).max(200.0), (a[3] - 2.0 * g).max(150.0)]
    }

    fn tile_gap(&self) -> f32 {
        self.config.tiling.gap.clamp(0.0, 64.0)
    }

    fn takes_part(&self, idx: usize) -> bool {
        let w = &self.wins[idx];
        w.mapped
            && !w.or
            && !w.tabbed
            && w.geo[2] > 0.0
            && self.config.tiling.on(w.ws)
            && !self.tiles.floating.contains(&w.id)
            && !w.role.fixed_size()
            && !w.role.is_dialog()
    }

    /// The window the keys act on: the front one that is shown.
    fn front(&self) -> Option<usize> {
        self.wins.iter().rposition(|w| w.mapped && !w.minimized && !w.or)
    }

    /// Bring trees and windows up to date.
    pub fn tile_sync(&mut self) {
        if self.config.tiling.desks.is_empty() && self.tiles.trees.is_empty() && self.tiles.given.is_empty() {
            return;
        }
        let ids: Vec<(u64, usize)> = (0..self.wins.len()).filter(|&i| self.takes_part(i)).map(|i| (self.wins[i].id, self.wins[i].ws)).collect();
        // each window stays on the monitor whose tree has it; a new one opens where the pointer is
        let mut groups: HashMap<(usize, usize), Vec<u64>> = HashMap::new();
        let here = self.monitor_of(self.mouse);
        for &(id, ws) in &ids {
            let mon = self.tiles.trees.iter().find(|((w, _), t)| *w == ws && t.has(id)).map_or(here, |((_, m), _)| *m);
            let mon = if mon < self.mons.len().max(1) { mon } else { 0 };
            groups.entry((ws, mon)).or_default().push(id);
        }
        self.tiles.trees.retain(|k, _| groups.contains_key(k));
        let (gap, last) = (self.tile_gap(), self.tiles.last);
        for (&(ws, mon), present) in &groups {
            let area = self.tile_area(mon);
            let (hidden, least) = self.tile_limits(present);
            let tree = self.tiles.trees.entry((ws, mon)).or_default();
            tree.limit(hidden, least);
            tree.sync(present, last, area, gap);
        }
        if let Some(id) = self.front().map(|i| self.wins[i].id).filter(|id| ids.iter().any(|p| p.0 == *id)) {
            // a window zoomed over the others gives way when another is taken up
            if self.tiles.zoomed.is_some_and(|z| z != id) {
                self.tiles.zoomed = None;
            }
            self.tiles.last = Some(id);
        }
        let dragged = match &self.grab {
            Some(Grab::Move { surf, .. }) => self.win_index(surf).map(|i| self.wins[i].id),
            _ => None,
        };
        let mut places: Vec<(u64, Rect)> = Vec::new();
        for (&(_, mon), tree) in &self.tiles.trees {
            let area = self.tile_area(mon);
            places.extend(tree.layout(area, gap).into_iter().map(|(id, r)| (id, if self.tiles.zoomed == Some(id) { area } else { r })));
        }
        for (id, r) in places {
            if Some(id) != dragged {
                self.tile_place(id, r);
            }
        }
        // windows that are tiles no longer (floated, or tiling turned off) go back where they were
        let gone: Vec<u64> = self.tiles.given.keys().copied().filter(|id| !ids.iter().any(|p| p.0 == *id) && Some(*id) != dragged).collect();
        for id in gone {
            let Some(i) = self.wins.iter().position(|w| w.id == id) else {
                self.tiles.given.remove(&id);
                self.tiles.home.remove(&id);
                self.tiles.floating.remove(&id);
                continue;
            };
            self.tile_release(i);
        }
    }

    /// Of these windows: the minimized ones, and the smallest frame each can have.
    fn tile_limits(&self, ids: &[u64]) -> (HashSet<u64>, HashMap<u64, [f32; 2]>) {
        let (mut hidden, mut least) = (HashSet::new(), HashMap::new());
        let titled = if self.config.tiling.titles { decor::insets(&self.theme) } else { [0.0; 4] };
        for w in self.wins.iter().filter(|w| ids.contains(&w.id)) {
            // (hidden with its desktop is not minimized)
            if w.minimized && !w.ws_hidden {
                hidden.insert(w.id);
            }
            let (mw, mh) = w.role.min_size();
            if mw > 0.0 || mh > 0.0 {
                let ins = if w.deco == Deco::Server { titled } else { w.ins };
                least.insert(w.id, [mw + ins[0] + ins[2], mh + ins[1] + ins[3]]);
            }
        }
        (hidden, least)
    }

    /// Window `new` is shown where `old` was (tabs): it takes over its tile.
    pub fn tile_rename(&mut self, old: u64, new: u64) {
        for t in self.tiles.trees.values_mut() {
            t.rename(old, new);
        }
        if let Some(r) = self.tiles.given.remove(&old) {
            self.tiles.given.insert(new, r);
        }
        if let Some(r) = self.tiles.home.remove(&old) {
            self.tiles.home.insert(new, r);
        }
        if self.tiles.floating.remove(&old) {
            self.tiles.floating.insert(new);
        }
        if self.tiles.last == Some(old) {
            self.tiles.last = Some(new);
        }
    }

    /// Window `id` went behind a tab: its tile is not its own any more.
    pub fn tile_forget(&mut self, id: u64) {
        self.tiles.given.remove(&id);
        self.tiles.home.remove(&id);
    }

    /// Something else changed window `id` (a theme with other frames): the next sync places it anew.
    pub fn tile_forget_place(&mut self, id: u64) {
        if let Some(r) = self.tiles.given.get_mut(&id) {
            *r = [0.0; 4];
        }
    }

    /// Put window `id` into `r`, unless it is there already.
    fn tile_place(&mut self, id: u64, r: Rect) {
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        let titled = self.config.tiling.titles;
        let placed = Placed::Tiled { titled };
        let w = &self.wins[i];
        if w.fs.is_some() || (w.tile == placed && w.restore.is_some() && self.tiles.given.get(&id) == Some(&r) && w.x.target == r[0] && w.y.target == r[1]) {
            return;
        }
        let ins = if titled { decor::insets(&self.theme) } else { [0.0; 4] };
        let frame = Self::frame_rect(w);
        let home = *self.tiles.home.entry(id).or_insert(w.restore.unwrap_or(frame));
        self.tiles.given.insert(id, r);
        let w = &mut self.wins[i];
        w.restore = Some(home);
        w.tile = placed;
        if w.deco == Deco::Server {
            w.ins = ins;
        }
        let (ix, iy) = (w.ins[0] + w.ins[2], w.ins[1] + w.ins[3]);
        w.x.target = r[0];
        w.y.target = r[1];
        w.role.configure(Some((((r[2] - ix) as i32).max(1), ((r[3] - iy) as i32).max(1))), ((r[0] + w.ins[0]) as i32, (r[1] + w.ins[1]) as i32), Some(false), None);
    }

    /// Give a window back the place it had before it was a tile.
    fn tile_release(&mut self, i: usize) {
        let id = self.wins[i].id;
        self.tiles.given.remove(&id);
        let home = self.tiles.home.remove(&id);
        if !matches!(self.wins[i].tile, Placed::Tiled { .. }) {
            return;
        }
        let normal = decor::insets(&self.theme);
        let area = self.work_area();
        let w = &mut self.wins[i];
        let comfy = [area[0] + area[2] * 0.14, area[1] + area[3] * 0.10, area[2] * 0.72, area[3] * 0.80];
        // (a window born into a tile has no place of its own to speak of)
        let r = home.filter(|r| r[2] >= 240.0 && r[3] >= 160.0).unwrap_or(comfy);
        (w.restore, w.tile) = (None, Placed::Snapped(0));
        if w.deco == Deco::Server {
            w.ins = normal;
        }
        let (ix, iy) = (w.ins[0] + w.ins[2], w.ins[1] + w.ins[3]);
        w.x.target = r[0];
        w.y.target = r[1];
        w.role.configure(Some((((r[2] - ix) as i32).max(1), ((r[3] - iy) as i32).max(1))), ((r[0] + w.ins[0]) as i32, (r[1] + w.ins[1]) as i32), Some(false), None);
    }

    pub fn toggle_tiling(&mut self) {
        let on = self.config.tiling.toggle(self.workspace);
        self.config.save();
        self.tiles.zoomed = None;
        self.panel_edit = None;
        self.panel_drag = None;
        self.shot_notice = Some((if on { "Tiling on" } else { "Tiling off" }.to_string(), 1.4));
        self.tile_sync();
        self.invalidate();
    }

    pub fn tile_zoom(&mut self, idx: usize) {
        let id = self.wins[idx].id;
        self.tiles.zoomed = (self.tiles.zoomed != Some(id)).then_some(id);
        self.focus_window(idx);
        self.invalidate();
    }

    pub fn tile_toggle_float(&mut self) {
        let Some(i) = self.front() else { return };
        if !self.config.tiling.on(self.wins[i].ws) {
            return;
        }
        let id = self.wins[i].id;
        if !self.tiles.floating.remove(&id) {
            self.tiles.floating.insert(id);
        }
        self.tile_sync();
        self.focus_window(i);
        self.invalidate();
    }

    /// The tiles of the front window's desktop on every monitor, and the front one's id.
    fn tile_places(&self) -> Option<(u64, Vec<(u64, Rect)>)> {
        let i = self.front()?;
        let (id, ws, gap) = (self.wins[i].id, self.wins[i].ws, self.tile_gap());
        let places = self.tiles.trees.iter().filter(|((w, _), _)| *w == ws).flat_map(|(&(_, mon), t)| t.layout(self.tile_area(mon), gap)).collect();
        Some((id, places))
    }

    pub fn tile_focus(&mut self, dir: Dir) {
        let Some((id, places)) = self.tile_places() else {
            return;
        };
        // from a floating window the arrows lead back to the tiles
        let next = if places.iter().any(|p| p.0 == id) { neighbour(&places, id, dir) } else { places.first().map(|p| p.0) };
        if let Some(i) = next.and_then(|n| self.wins.iter().position(|w| w.id == n)) {
            self.focus_window(i);
            self.invalidate();
        }
    }

    pub fn tile_move(&mut self, dir: Dir) {
        let Some((id, places)) = self.tile_places() else { return };
        let Some(other) = neighbour(&places, id, dir) else { return };
        self.tile_trade(id, other);
        self.tile_sync();
        self.invalidate();
    }

    /// Two tiles trade places, also across monitors.
    fn tile_trade(&mut self, a: u64, b: u64) {
        let key = |id: u64| self.tiles.trees.iter().find(|(_, t)| t.has(id)).map(|(k, _)| *k);
        let (Some(ka), Some(kb)) = (key(a), key(b)) else { return };
        if ka == kb {
            if let Some(t) = self.tiles.trees.get_mut(&ka) {
                t.swap(a, b);
            }
            return;
        }
        // across monitors: each is put where the other was
        let gap = self.tile_gap();
        for (k, out, into) in [(ka, a, b), (kb, b, a)] {
            let area = self.tile_area(k.1);
            if let Some(t) = self.tiles.trees.get_mut(&k) {
                t.insert(into, Some(out), area, gap);
                t.swap(into, out);
                t.remove(out);
            }
        }
    }

    pub fn tile_size(&mut self, dir: Dir) {
        let Some(i) = self.front() else { return };
        let (id, gap) = (self.wins[i].id, self.tile_gap());
        let Some(key) = self.tiles.trees.iter().find(|(_, t)| t.has(id)).map(|(k, _)| *k) else { return };
        let area = self.tile_area(key.1);
        if let Some(t) = self.tiles.trees.get_mut(&key) {
            t.nudge(id, dir, STEP, area, gap);
        }
        self.tile_sync();
        self.invalidate();
    }

    /// The pointer drags `edges` (left 1, right 2, top 4, bottom 8) of a tiled window.
    pub fn tile_drag_border(&mut self, idx: usize, edges: u8) {
        let (id, gap, mouse) = (self.wins[idx].id, self.tile_gap(), self.mouse);
        let Some(key) = self.tiles.trees.iter().find(|(_, t)| t.has(id)).map(|(k, _)| *k) else { return };
        let area = self.tile_area(key.1);
        if let Some(t) = self.tiles.trees.get_mut(&key) {
            for (bit, dir, at) in [(1, Dir::Left, mouse[0]), (2, Dir::Right, mouse[0]), (4, Dir::Up, mouse[1]), (8, Dir::Down, mouse[1])] {
                if edges & bit != 0 {
                    t.set_border(id, dir, at, area, gap);
                }
            }
        }
        self.tile_sync();
        self.invalidate();
    }

    /// A window carried with the pointer was let go on a tiled desktop.
    pub fn tile_drop(&mut self, idx: usize) {
        let id = self.wins[idx].id;
        let (p, gap) = (self.mouse, self.tile_gap());
        let ws = self.wins[idx].ws;
        let mon = self.monitor_of(p);
        let under = self.tiles.trees.get(&(ws, mon)).and_then(|t| {
            t.layout(self.tile_area(mon), gap).into_iter().find(|(o, r)| *o != id && p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]).map(|x| x.0)
        });
        match under {
            Some(other) => self.tile_trade(id, other),
            None => {
                // carried to an empty part of another monitor: it joins that one's tiles
                let old = self.tiles.trees.iter().find(|(_, t)| t.has(id)).map(|(k, _)| *k);
                if let Some(old) = old.filter(|k| *k != (ws, mon)) {
                    if let Some(t) = self.tiles.trees.get_mut(&old) {
                        t.remove(id);
                    }
                    let area = self.tile_area(mon);
                    self.tiles.trees.entry((ws, mon)).or_default().insert(id, None, area, gap);
                }
            }
        }
        // (whatever the drag did to it, it is placed anew)
        self.tiles.given.insert(id, [0.0; 4]);
        self.tile_sync();
    }
}
