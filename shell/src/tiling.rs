//! Automatic tiling: the windows of a desktop share its screen as a tree of splits. A new window halves the one in
//! use along its longer side, a closed one gives its place back; nothing is ever arranged by hand unless one wants to.
//! This is the tree alone (which window has which rectangle); the compositor moves the windows.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// How many desktops there are.
pub const WORKSPACES: usize = 4;

/// What the config keeps of tiling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TilingPrefs {
    /// the desktops that tile (by number; the others stay free-floating)
    pub desks: Vec<usize>,
    /// space between tiled windows and round them, logical px
    pub gap: f32,
    /// tiled windows keep their title bars
    pub titles: bool,
    /// while any desktop tiles, one status bar stands in for the usual panels and the Dock
    pub bar: bool,
}

impl Default for TilingPrefs {
    fn default() -> Self {
        TilingPrefs { desks: Vec::new(), gap: 8.0, titles: false, bar: true }
    }
}

impl TilingPrefs {
    pub fn on(&self, desk: usize) -> bool {
        self.desks.contains(&desk)
    }

    /// Is the status bar of tiling the one to show?
    pub fn status_bar(&self) -> bool {
        self.bar && !self.desks.is_empty()
    }

    /// Turn tiling of `desk` on or off; says which it is now.
    pub fn toggle(&mut self, desk: usize) -> bool {
        if self.on(desk) {
            self.desks.retain(|d| *d != desk);
            false
        } else {
            self.desks.push(desk);
            true
        }
    }
}

/// A way across the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    /// along the x axis
    fn horizontal(self) -> bool {
        matches!(self, Dir::Left | Dir::Right)
    }
}

/// x, y, width, height
pub type Rect = [f32; 4];

/// The smallest share of a split a window can be squeezed to.
const LEAST: f32 = 0.12;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Leaf(u64),
    /// two parts, side by side (`columns`) or one over the other; `ratio` is the first one's share
    Split { columns: bool, ratio: f32, a: Box<Node>, b: Box<Node> },
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    root: Option<Node>,
    limits: Limits,
}

/// What of its windows bears on the rectangles.
#[derive(Clone, Debug, Default)]
struct Limits {
    /// windows out of sight (minimized): they keep their place in the tree and take no room meanwhile
    hidden: HashSet<u64>,
    /// the smallest width and height a window can be
    least: HashMap<u64, [f32; 2]>,
}

fn halves(r: Rect, columns: bool, ratio: f32, gap: f32) -> (Rect, Rect) {
    if columns {
        let w = ((r[2] - gap) * ratio).round();
        ([r[0], r[1], w, r[3]], [r[0] + w + gap, r[1], r[2] - w - gap, r[3]])
    } else {
        let h = ((r[3] - gap) * ratio).round();
        ([r[0], r[1], r[2], h], [r[0], r[1] + h + gap, r[2], r[3] - h - gap])
    }
}

impl Node {
    fn shown(&self, l: &Limits) -> bool {
        match self {
            Node::Leaf(id) => !l.hidden.contains(id),
            Node::Split { a, b, .. } => a.shown(l) || b.shown(l),
        }
    }

    /// The smallest width and height the shown windows in here need.
    fn least(&self, l: &Limits, gap: f32) -> [f32; 2] {
        match self {
            Node::Leaf(id) => l.least.get(id).copied().unwrap_or_default(),
            Node::Split { columns, a, b, .. } => match (a.shown(l), b.shown(l)) {
                (true, true) => {
                    let (p, q) = (a.least(l, gap), b.least(l, gap));
                    if *columns {
                        [p[0] + gap + q[0], p[1].max(q[1])]
                    } else {
                        [p[0].max(q[0]), p[1] + gap + q[1]]
                    }
                }
                (true, false) => a.least(l, gap),
                _ => b.least(l, gap),
            },
        }
    }

    fn has(&self, id: u64) -> bool {
        match self {
            Node::Leaf(l) => *l == id,
            Node::Split { a, b, .. } => a.has(id) || b.has(id),
        }
    }

    fn walk(&self, r: Rect, gap: f32, l: &Limits, out: &mut Vec<(u64, Rect)>) {
        match self {
            Node::Leaf(id) if !l.hidden.contains(id) => out.push((*id, r)),
            Node::Leaf(_) => {}
            Node::Split { columns, ratio, a, b } => {
                let (ra, rb) = parts(r, *columns, *ratio, gap, a, b, l);
                a.walk(ra, gap, l, out);
                b.walk(rb, gap, l, out);
            }
        }
    }

    fn leaves(&self, out: &mut Vec<u64>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { a, b, .. } => {
                a.leaves(out);
                b.leaves(out);
            }
        }
    }

    /// The tree without `id`: its sibling takes the whole of their split.
    fn without(self, id: u64) -> Option<Node> {
        match self {
            Node::Leaf(l) => (l != id).then_some(Node::Leaf(l)),
            Node::Split { columns, ratio, a, b } => match (a.without(id), b.without(id)) {
                (Some(a), Some(b)) => Some(Node::Split { columns, ratio, a: Box::new(a), b: Box::new(b) }),
                (one, other) => one.or(other),
            },
        }
    }

    fn rename(&mut self, x: u64, y: u64) {
        match self {
            Node::Leaf(l) if *l == x => *l = y,
            Node::Leaf(l) if *l == y => *l = x,
            Node::Leaf(_) => {}
            Node::Split { a, b, .. } => {
                a.rename(x, y);
                b.rename(x, y);
            }
        }
    }

    /// Move the border on the `dir` side of window `id` to `at` (a coordinate on that axis). The nearest split that has
    /// such a border takes it; false when the window touches the screen's edge there.
    fn set_border(&mut self, id: u64, dir: Dir, at: f32, r: Rect, gap: f32, l: &Limits) -> bool {
        let Node::Split { columns, ratio, a, b } = self else { return false };
        let (ra, rb) = parts(r, *columns, *ratio, gap, a, b, l);
        let both = a.shown(l) && b.shown(l);
        let first = a.has(id);
        let deeper = if first { a.set_border(id, dir, at, ra, gap, l) } else { b.set_border(id, dir, at, rb, gap, l) };
        // (with one side out of sight there is no border here to move)
        if !both {
            return deeper;
        }
        if deeper {
            return true;
        }
        // the first part has the border after it (right, down), the second the one before it (left, up)
        let after = matches!(dir, Dir::Right | Dir::Down);
        if *columns != dir.horizontal() || first != after {
            return false;
        }
        let (from, size) = if *columns { (r[0], r[2]) } else { (r[1], r[3]) };
        let share = if first { at - from } else { at - from - gap };
        *ratio = (share / (size - gap).max(1.0)).clamp(LEAST, 1.0 - LEAST);
        true
    }
}

/// The rectangles of the two parts of a split: as `ratio` says, but a side with nothing to show gives all to the
/// other, and neither is made smaller than its windows can be (when both cannot have that, they share by their needs).
fn parts(r: Rect, columns: bool, ratio: f32, gap: f32, a: &Node, b: &Node, l: &Limits) -> (Rect, Rect) {
    match (a.shown(l), b.shown(l)) {
        (true, true) => {}
        (true, false) => return (r, [0.0; 4]),
        _ => return ([0.0; 4], r),
    }
    let axis = if columns { 0 } else { 1 };
    let room = (r[2 + axis] - gap).max(1.0);
    let (p, q) = (a.least(l, gap)[axis], b.least(l, gap)[axis]);
    let first = if p + q > room { room * p / (p + q) } else { (room * ratio).clamp(p, room - q) };
    halves(r, columns, first / room, gap)
}

impl Tree {
    /// Which windows are out of sight and how small each can be.
    pub fn limit(&mut self, hidden: HashSet<u64>, least: HashMap<u64, [f32; 2]>) {
        self.limits = Limits { hidden, least };
    }

    /// Every window of the tree, shown or not.
    pub fn windows(&self) -> Vec<u64> {
        let mut out = Vec::new();
        if let Some(n) = &self.root {
            n.leaves(&mut out);
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    pub fn has(&self, id: u64) -> bool {
        self.root.as_ref().is_some_and(|n| n.has(id))
    }

    /// Every shown window and its rectangle in `area`.
    pub fn layout(&self, area: Rect, gap: f32) -> Vec<(u64, Rect)> {
        let mut out = Vec::new();
        if let Some(n) = &self.root {
            n.walk(area, gap, &self.limits, &mut out);
        }
        out
    }

    /// Make the tree hold exactly `present`: those gone leave, the new ones each halve `focused` (or the last window).
    pub fn sync(&mut self, present: &[u64], focused: Option<u64>, area: Rect, gap: f32) {
        for id in self.windows() {
            if !present.contains(&id) {
                self.remove(id);
            }
        }
        let mut near = focused;
        for &id in present {
            if !self.has(id) {
                self.insert(id, near, area, gap);
                near = Some(id);
            }
        }
    }

    pub fn insert(&mut self, id: u64, near: Option<u64>, area: Rect, gap: f32) {
        let places = self.layout(area, gap);
        let Some(&(target, r)) = places.iter().find(|p| Some(p.0) == near).or_else(|| places.last()) else {
            // nothing in sight: beside whatever waits out of it
            self.root = Some(match self.root.take() {
                Some(n) => Node::Split { columns: area[2] >= area[3], ratio: 0.5, a: Box::new(n), b: Box::new(Node::Leaf(id)) },
                None => Node::Leaf(id),
            });
            return;
        };
        fn split(n: &mut Node, target: u64, id: u64, columns: bool) {
            match n {
                Node::Leaf(l) if *l == target => *n = Node::Split { columns, ratio: 0.5, a: Box::new(Node::Leaf(target)), b: Box::new(Node::Leaf(id)) },
                Node::Leaf(_) => {}
                Node::Split { a, b, .. } => {
                    split(a, target, id, columns);
                    split(b, target, id, columns);
                }
            }
        }
        if let Some(root) = &mut self.root {
            split(root, target, id, r[2] >= r[3]);
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.root = self.root.take().and_then(|n| n.without(id));
    }

    /// Another window takes the place of `old`.
    pub fn rename(&mut self, old: u64, new: u64) {
        if let Some(root) = &mut self.root {
            if root.has(old) && !root.has(new) {
                root.rename(old, new);
            }
        }
    }

    /// Two windows trade places.
    pub fn swap(&mut self, a: u64, b: u64) {
        if let Some(root) = &mut self.root {
            if root.has(a) && root.has(b) {
                root.rename(a, b);
            }
        }
    }

    /// Move the border on the `dir` side of `id` to the coordinate `at`.
    pub fn set_border(&mut self, id: u64, dir: Dir, at: f32, area: Rect, gap: f32) -> bool {
        let limits = &self.limits;
        self.root.as_mut().is_some_and(|n| n.has(id) && n.set_border(id, dir, at, area, gap, limits))
    }

    /// Grow `id` by `step` px towards `dir`; where it already touches the screen's edge, pull the opposite border that
    /// way instead (as i3 does: the arrow says which way the border goes).
    pub fn nudge(&mut self, id: u64, dir: Dir, step: f32, area: Rect, gap: f32) -> bool {
        let Some(&(_, r)) = self.layout(area, gap).iter().find(|p| p.0 == id) else { return false };
        let (edge, sign, other) = match dir {
            Dir::Left => (r[0], -1.0, (Dir::Right, r[0] + r[2])),
            Dir::Right => (r[0] + r[2], 1.0, (Dir::Left, r[0])),
            Dir::Up => (r[1], -1.0, (Dir::Down, r[1] + r[3])),
            Dir::Down => (r[1] + r[3], 1.0, (Dir::Up, r[1])),
        };
        self.set_border(id, dir, edge + sign * step, area, gap) || self.set_border(id, other.0, other.1 + sign * step, area, gap)
    }
}

/// The window next to `from` in the direction `dir` among `places`: of those wholly that way, the nearest, and of
/// equally near ones the one that shares the most of the side.
pub fn neighbour(places: &[(u64, Rect)], from: u64, dir: Dir) -> Option<u64> {
    let &(_, f) = places.iter().find(|p| p.0 == from)?;
    let overlap = |r: Rect| {
        let (a, al, b, bl) = if dir.horizontal() { (f[1], f[3], r[1], r[3]) } else { (f[0], f[2], r[0], r[2]) };
        (a + al).min(b + bl) - a.max(b)
    };
    let away = |r: Rect| match dir {
        Dir::Left => f[0] - (r[0] + r[2]),
        Dir::Right => r[0] - (f[0] + f[2]),
        Dir::Up => f[1] - (r[1] + r[3]),
        Dir::Down => r[1] - (f[1] + f[3]),
    };
    places
        .iter()
        .filter(|(id, r)| *id != from && away(*r) >= -1.0 && overlap(*r) > 0.0)
        .min_by(|x, y| away(x.1).total_cmp(&away(y.1)).then(overlap(y.1).total_cmp(&overlap(x.1))))
        .map(|p| p.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = [0.0, 0.0, 1600.0, 900.0];

    fn three() -> Tree {
        let mut t = Tree::default();
        t.sync(&[1], None, AREA, 10.0);
        t.sync(&[1, 2], Some(1), AREA, 10.0);
        t.sync(&[1, 2, 3], Some(2), AREA, 10.0);
        t
    }

    fn rect(t: &Tree, id: u64) -> Rect {
        t.layout(AREA, 10.0).into_iter().find(|p| p.0 == id).unwrap().1
    }

    #[test]
    fn a_new_window_halves_the_one_in_use_along_its_longer_side() {
        let t = three();
        assert_eq!(rect(&t, 1), [0.0, 0.0, 795.0, 900.0]);
        // the right half is taller than wide: it was split one over the other
        assert_eq!(rect(&t, 2), [805.0, 0.0, 795.0, 445.0]);
        assert_eq!(rect(&t, 3), [805.0, 455.0, 795.0, 445.0]);
    }

    #[test]
    fn a_closed_window_gives_its_place_back() {
        let mut t = three();
        t.sync(&[1, 3], None, AREA, 10.0);
        assert_eq!(rect(&t, 3), [805.0, 0.0, 795.0, 900.0]);
        t.sync(&[], None, AREA, 10.0);
        assert!(t.is_empty());
    }

    #[test]
    fn the_arrows_find_the_window_next_door() {
        let p = three().layout(AREA, 10.0);
        assert_eq!(neighbour(&p, 1, Dir::Right), Some(2));
        assert_eq!(neighbour(&p, 3, Dir::Up), Some(2));
        assert_eq!(neighbour(&p, 3, Dir::Left), Some(1));
        assert_eq!(neighbour(&p, 1, Dir::Left), None);
        assert_eq!(neighbour(&p, 2, Dir::Up), None);
    }

    #[test]
    fn borders_move_and_windows_trade_places() {
        let mut t = three();
        assert!(t.set_border(2, Dir::Left, 1000.0, AREA, 10.0));
        assert_eq!(rect(&t, 2)[0], 1000.0);
        assert!(!t.set_border(1, Dir::Left, 100.0, AREA, 10.0), "the screen's edge is not a border");
        // at the right edge, "right" pulls the left border right
        assert!(t.nudge(2, Dir::Right, 40.0, AREA, 10.0));
        assert_eq!(rect(&t, 2)[0], 1040.0);
        assert!(t.set_border(1, Dir::Right, 5000.0, AREA, 10.0));
        assert!(rect(&t, 2)[2] > 150.0, "nothing is squeezed away");
        let before = rect(&t, 1);
        t.swap(1, 3);
        assert_eq!(rect(&t, 3), before);
    }

    #[test]
    fn a_minimized_window_comes_back_where_it_was() {
        let mut t = three();
        let before = t.layout(AREA, 10.0);
        t.limit(HashSet::from([2]), HashMap::new());
        t.sync(&[1, 2, 3], Some(1), AREA, 10.0);
        assert_eq!(rect(&t, 3), [805.0, 0.0, 795.0, 900.0], "its neighbour has the room meanwhile");
        t.limit(HashSet::new(), HashMap::new());
        assert_eq!(t.layout(AREA, 10.0), before);
        // with every window out of sight a new one gets the screen, and the others are not forgotten
        t.limit(HashSet::from([1, 2, 3]), HashMap::new());
        t.sync(&[1, 2, 3, 4], None, AREA, 10.0);
        assert_eq!(t.layout(AREA, 10.0), vec![(4, AREA)]);
        assert_eq!(t.windows().len(), 4);
    }

    #[test]
    fn no_window_is_made_smaller_than_it_can_be() {
        let mut t = three();
        t.limit(HashSet::new(), HashMap::from([(3, [1000.0, 600.0])]));
        assert_eq!(rect(&t, 3), [600.0, 300.0, 1000.0, 600.0]);
        assert_eq!(rect(&t, 1)[2], 590.0);
        assert!(t.set_border(1, Dir::Right, 1500.0, AREA, 10.0));
        assert_eq!(rect(&t, 3)[2], 1000.0, "a drag stops at it too");
        // more than the screen holds: shared by need, nothing off the screen
        t.limit(HashSet::new(), HashMap::from([(1, [1500.0, 0.0]), (3, [1500.0, 0.0])]));
        let (a, b) = (rect(&t, 1), rect(&t, 3));
        assert!(a[2] == b[2] && b[0] + b[2] <= 1600.0, "{a:?} {b:?}");
    }

    #[test]
    fn desktops_are_turned_on_one_by_one() {
        let mut p = TilingPrefs::default();
        assert!(p.toggle(2) && p.on(2) && !p.on(0));
        assert!(!p.toggle(2) && !p.on(2));
    }
}
