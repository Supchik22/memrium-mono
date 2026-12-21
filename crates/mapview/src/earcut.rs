//! Triangulation of a polygon with holes (ear clipping, with the holes joined to the outline by bridges): the shapes of
//! the map (a park with a pond in it, a building round a courtyard) become triangles the card can draw. After the
//! well-known "earcut" algorithm, without its z-order speed-up (the shapes of one tile are small enough).

const NIL: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Node {
    /// the index of the point in the list the caller gave
    i: usize,
    x: f64,
    y: f64,
    prev: usize,
    next: usize,
    steiner: bool,
}

struct Ear {
    n: Vec<Node>,
    out: Vec<u32>,
}

/// The triangles of the polygon `outer` with `holes`, as indices into `outer` followed by each hole in turn.
pub fn earcut(outer: &[[f32; 2]], holes: &[Vec<[f32; 2]>]) -> Vec<u32> {
    if outer.len() < 3 {
        return Vec::new();
    }
    let mut e = Ear { n: Vec::new(), out: Vec::new() };
    let Some(mut list) = e.linked_list(outer, 0, true) else { return Vec::new() };
    if e.n[list].next == e.n[list].prev {
        return Vec::new();
    }
    if !holes.is_empty() {
        let mut queue = Vec::new();
        let mut offset = outer.len();
        for h in holes {
            if h.len() >= 3 {
                if let Some(l) = e.linked_list(h, offset, false) {
                    if e.n[l].next == l {
                        e.n[l].steiner = true;
                    }
                    queue.push(e.leftmost(l));
                }
            }
            offset += h.len();
        }
        queue.sort_by(|a, b| e.n[*a].x.total_cmp(&e.n[*b].x));
        for h in queue {
            list = e.eliminate_hole(h, list);
        }
    }
    e.earcut_linked(Some(list), 0);
    e.out
}

fn area(p: &Node, q: &Node, r: &Node) -> f64 {
    (q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
}

fn point_in_triangle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
    (cx - px) * (ay - py) >= (ax - px) * (cy - py) && (ax - px) * (by - py) >= (bx - px) * (ay - py) && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}

fn sign(v: f64) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn on_segment(p: &Node, q: &Node, r: &Node) -> bool {
    q.x <= p.x.max(r.x) && q.x >= p.x.min(r.x) && q.y <= p.y.max(r.y) && q.y >= p.y.min(r.y)
}

impl Ear {
    fn node(&mut self, i: usize, x: f64, y: f64) -> usize {
        self.n.push(Node { i, x, y, prev: NIL, next: NIL, steiner: false });
        self.n.len() - 1
    }

    fn insert(&mut self, i: usize, x: f64, y: f64, last: Option<usize>) -> usize {
        let p = self.node(i, x, y);
        match last {
            None => {
                self.n[p].prev = p;
                self.n[p].next = p;
            }
            Some(l) => {
                let nx = self.n[l].next;
                self.n[p].next = nx;
                self.n[p].prev = l;
                self.n[nx].prev = p;
                self.n[l].next = p;
            }
        }
        p
    }

    fn linked_list(&mut self, pts: &[[f32; 2]], offset: usize, clockwise: bool) -> Option<usize> {
        let mut sum = 0.0f64;
        let mut j = pts.len() - 1;
        for i in 0..pts.len() {
            sum += (pts[j][0] as f64 - pts[i][0] as f64) * (pts[i][1] as f64 + pts[j][1] as f64);
            j = i;
        }
        let mut last: Option<usize> = None;
        if clockwise == (sum > 0.0) {
            for (i, p) in pts.iter().enumerate() {
                last = Some(self.insert(offset + i, p[0] as f64, p[1] as f64, last));
            }
        } else {
            for (i, p) in pts.iter().enumerate().rev() {
                last = Some(self.insert(offset + i, p[0] as f64, p[1] as f64, last));
            }
        }
        let l = last?;
        let nx = self.n[l].next;
        if self.equals(l, nx) {
            self.remove(l);
            return Some(self.n[l].next);
        }
        Some(l)
    }

    fn equals(&self, a: usize, b: usize) -> bool {
        self.n[a].x == self.n[b].x && self.n[a].y == self.n[b].y
    }

    fn remove(&mut self, p: usize) {
        let (pr, nx) = (self.n[p].prev, self.n[p].next);
        self.n[nx].prev = pr;
        self.n[pr].next = nx;
    }

    fn area_at(&self, p: usize) -> f64 {
        let n = &self.n[p];
        area(&self.n[n.prev], n, &self.n[n.next])
    }

    /// Without the doubled and the collinear points.
    fn filter(&mut self, start: usize, end: Option<usize>) -> usize {
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            let mut again = false;
            let nx = self.n[p].next;
            if !self.n[p].steiner && (self.equals(p, nx) || self.area_at(p) == 0.0) {
                let pr = self.n[p].prev;
                self.remove(p);
                p = pr;
                end = pr;
                if p == self.n[p].next {
                    break;
                }
                again = true;
            } else {
                p = self.n[p].next;
            }
            if !(again || p != end) {
                break;
            }
        }
        end
    }

    fn earcut_linked(&mut self, ear: Option<usize>, pass: u8) {
        let Some(mut ear) = ear else { return };
        let mut stop = ear;
        let mut guard = 0usize;
        let limit = self.n.len() * self.n.len() + 1000;
        while self.n[ear].prev != self.n[ear].next {
            guard += 1;
            if guard > limit {
                return;
            }
            let (prev, next) = (self.n[ear].prev, self.n[ear].next);
            if self.is_ear(ear) {
                self.out.extend_from_slice(&[self.n[prev].i as u32, self.n[ear].i as u32, self.n[next].i as u32]);
                self.remove(ear);
                ear = self.n[next].next;
                stop = self.n[next].next;
                continue;
            }
            ear = next;
            if ear == stop {
                match pass {
                    0 => {
                        let f = self.filter(ear, None);
                        self.earcut_linked(Some(f), 1);
                    }
                    1 => {
                        let f = self.filter(ear, None);
                        let c = self.cure_local_intersections(f);
                        self.earcut_linked(Some(c), 2);
                    }
                    _ => self.split_earcut(ear),
                }
                break;
            }
        }
    }

    fn is_ear(&self, e: usize) -> bool {
        let (b, a, c) = (&self.n[e], &self.n[self.n[e].prev], &self.n[self.n[e].next]);
        if area(a, b, c) >= 0.0 {
            return false;
        }
        let mut p = self.n[self.n[e].next].next;
        let a_idx = self.n[e].prev;
        while p != a_idx {
            let q = &self.n[p];
            if point_in_triangle(a.x, a.y, b.x, b.y, c.x, c.y, q.x, q.y) && area(&self.n[q.prev], q, &self.n[q.next]) >= 0.0 {
                return false;
            }
            p = q.next;
        }
        true
    }

    fn cure_local_intersections(&mut self, mut start: usize) -> usize {
        let mut p = start;
        loop {
            let a = self.n[p].prev;
            let b = self.n[self.n[p].next].next;
            let pn = self.n[p].next;
            if !self.equals(a, b) && self.intersects(a, p, pn, b) && self.locally_inside(a, b) && self.locally_inside(b, a) {
                self.out.extend_from_slice(&[self.n[a].i as u32, self.n[p].i as u32, self.n[b].i as u32]);
                self.remove(p);
                self.remove(self.n[p].next);
                p = b;
                start = b;
            }
            p = self.n[p].next;
            if p == start {
                break;
            }
        }
        self.filter(p, None)
    }

    fn split_earcut(&mut self, start: usize) {
        let mut a = start;
        loop {
            let mut b = self.n[self.n[a].next].next;
            while b != self.n[a].prev {
                if self.n[a].i != self.n[b].i && self.valid_diagonal(a, b) {
                    let c = self.split_polygon(a, b);
                    let an = self.n[a].next;
                    let a2 = self.filter(a, Some(an));
                    let cn = self.n[c].next;
                    let c2 = self.filter(c, Some(cn));
                    self.earcut_linked(Some(a2), 0);
                    self.earcut_linked(Some(c2), 0);
                    return;
                }
                b = self.n[b].next;
            }
            a = self.n[a].next;
            if a == start {
                break;
            }
        }
    }

    fn eliminate_hole(&mut self, hole: usize, outer: usize) -> usize {
        let Some(bridge) = self.find_hole_bridge(hole, outer) else { return outer };
        let rev = self.split_polygon(bridge, hole);
        let rn = self.n[rev].next;
        self.filter(rev, Some(rn));
        let bn = self.n[bridge].next;
        self.filter(bridge, Some(bn))
    }

    fn find_hole_bridge(&self, hole: usize, outer: usize) -> Option<usize> {
        let mut p = outer;
        let (hx, hy) = (self.n[hole].x, self.n[hole].y);
        let mut qx = f64::NEG_INFINITY;
        let mut m: Option<usize> = None;
        loop {
            let (pn, nn) = (&self.n[p], &self.n[self.n[p].next]);
            if hy <= pn.y && hy >= nn.y && nn.y != pn.y {
                let x = pn.x + (hy - pn.y) * (nn.x - pn.x) / (nn.y - pn.y);
                if x <= hx && x > qx {
                    qx = x;
                    m = Some(if pn.x < nn.x { p } else { pn.next });
                    if x == hx {
                        return m;
                    }
                }
            }
            p = pn.next;
            if p == outer {
                break;
            }
        }
        let mut m = m?;
        let stop = m;
        let (mx, my) = (self.n[m].x, self.n[m].y);
        let mut tan_min = f64::INFINITY;
        p = m;
        loop {
            let q = &self.n[p];
            if hx >= q.x && q.x >= mx && hx != q.x && point_in_triangle(if hy < my { hx } else { qx }, hy, mx, my, if hy < my { qx } else { hx }, hy, q.x, q.y) {
                let tan = (hy - q.y).abs() / (hx - q.x);
                if self.locally_inside(p, hole) && (tan < tan_min || (tan == tan_min && q.x > self.n[m].x)) {
                    m = p;
                    tan_min = tan;
                }
            }
            p = q.next;
            if p == stop {
                break;
            }
        }
        Some(m)
    }

    fn leftmost(&self, start: usize) -> usize {
        let mut p = start;
        let mut l = start;
        loop {
            let (a, b) = (&self.n[p], &self.n[l]);
            if a.x < b.x || (a.x == b.x && a.y < b.y) {
                l = p;
            }
            p = a.next;
            if p == start {
                break;
            }
        }
        l
    }

    fn valid_diagonal(&self, a: usize, b: usize) -> bool {
        let (na, nb) = (&self.n[a], &self.n[b]);
        self.n[na.next].i != nb.i
            && self.n[na.prev].i != nb.i
            && !self.intersects_polygon(a, b)
            && ((self.locally_inside(a, b) && self.locally_inside(b, a) && self.middle_inside(a, b) && (area(&self.n[na.prev], na, &self.n[nb.prev]) != 0.0 || area(na, &self.n[nb.prev], nb) != 0.0))
                || (self.equals(a, b) && self.area_at(a) > 0.0 && self.area_at(b) > 0.0))
    }

    fn intersects(&self, p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
        let (p1, q1, p2, q2) = (&self.n[p1], &self.n[q1], &self.n[p2], &self.n[q2]);
        let (o1, o2, o3, o4) = (sign(area(p1, q1, p2)), sign(area(p1, q1, q2)), sign(area(p2, q2, p1)), sign(area(p2, q2, q1)));
        if o1 != o2 && o3 != o4 {
            return true;
        }
        (o1 == 0 && on_segment(p1, p2, q1)) || (o2 == 0 && on_segment(p1, q2, q1)) || (o3 == 0 && on_segment(p2, p1, q2)) || (o4 == 0 && on_segment(p2, q1, q2))
    }

    fn intersects_polygon(&self, a: usize, b: usize) -> bool {
        let mut p = a;
        loop {
            let pn = self.n[p].next;
            if self.n[p].i != self.n[a].i && self.n[pn].i != self.n[a].i && self.n[p].i != self.n[b].i && self.n[pn].i != self.n[b].i && self.intersects(p, pn, a, b) {
                return true;
            }
            p = pn;
            if p == a {
                return false;
            }
        }
    }

    fn locally_inside(&self, a: usize, b: usize) -> bool {
        let (na, nb) = (&self.n[a], &self.n[b]);
        let (pr, nx) = (&self.n[na.prev], &self.n[na.next]);
        if area(pr, na, nx) < 0.0 {
            area(na, nb, nx) >= 0.0 && area(na, pr, nb) >= 0.0
        } else {
            area(na, nb, pr) < 0.0 || area(na, nx, nb) < 0.0
        }
    }

    fn middle_inside(&self, a: usize, b: usize) -> bool {
        let (px, py) = ((self.n[a].x + self.n[b].x) / 2.0, (self.n[a].y + self.n[b].y) / 2.0);
        let mut p = a;
        let mut inside = false;
        loop {
            let (q, r) = (&self.n[p], &self.n[self.n[p].next]);
            if (q.y > py) != (r.y > py) && r.y != q.y && px < (r.x - q.x) * (py - q.y) / (r.y - q.y) + q.x {
                inside = !inside;
            }
            p = q.next;
            if p == a {
                return inside;
            }
        }
    }

    /// Cut the ring in two along the line a-b, each part with its own copy of the two ends; returns the copy of b.
    fn split_polygon(&mut self, a: usize, b: usize) -> usize {
        let (ia, xa, ya) = (self.n[a].i, self.n[a].x, self.n[a].y);
        let (ib, xb, yb) = (self.n[b].i, self.n[b].x, self.n[b].y);
        let a2 = self.node(ia, xa, ya);
        let b2 = self.node(ib, xb, yb);
        let an = self.n[a].next;
        let bp = self.n[b].prev;
        self.n[a].next = b;
        self.n[b].prev = a;
        self.n[a2].next = an;
        self.n[an].prev = a2;
        self.n[b2].next = a2;
        self.n[a2].prev = b2;
        self.n[bp].next = b2;
        self.n[b2].prev = bp;
        b2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri_area(pts: &[[f32; 2]], t: &[u32]) -> f64 {
        t.chunks(3)
            .map(|c| {
                let (a, b, d) = (pts[c[0] as usize], pts[c[1] as usize], pts[c[2] as usize]);
                (((b[0] - a[0]) as f64 * (d[1] - a[1]) as f64 - (d[0] - a[0]) as f64 * (b[1] - a[1]) as f64) / 2.0).abs()
            })
            .sum()
    }

    fn ring_area(r: &[[f32; 2]]) -> f64 {
        let mut s = 0.0;
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            s += a[0] as f64 * b[1] as f64 - b[0] as f64 * a[1] as f64;
        }
        (s / 2.0).abs()
    }

    fn all(outer: &[[f32; 2]], holes: &[Vec<[f32; 2]>]) -> Vec<[f32; 2]> {
        let mut v = outer.to_vec();
        for h in holes {
            v.extend_from_slice(h);
        }
        v
    }

    #[test]
    fn a_square_is_two_triangles_and_a_square_with_a_hole_has_the_area_left() {
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let t = earcut(&sq, &[]);
        assert_eq!(t.len(), 6);
        assert!((tri_area(&sq, &t) - 100.0).abs() < 1e-6);
        let hole = vec![[3.0, 3.0], [3.0, 6.0], [6.0, 6.0], [6.0, 3.0]];
        let t = earcut(&sq, &[hole.clone()]);
        let pts = all(&sq, &[hole.clone()]);
        assert!((tri_area(&pts, &t) - (100.0 - 9.0)).abs() < 1e-4, "area {}", tri_area(&pts, &t));
        // two holes
        let hole2 = vec![[7.0, 1.0], [9.0, 1.0], [9.0, 2.0], [7.0, 2.0]];
        let t = earcut(&sq, &[hole.clone(), hole2.clone()]);
        let pts = all(&sq, &[hole, hole2]);
        assert!((tri_area(&pts, &t) - (100.0 - 9.0 - 2.0)).abs() < 1e-4, "area {}", tri_area(&pts, &t));
    }

    #[test]
    fn a_concave_shape_and_a_star_are_filled_exactly() {
        let l = [[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]];
        let t = earcut(&l, &[]);
        assert!((tri_area(&l, &t) - ring_area(&l)).abs() < 1e-6);
        let star: Vec<[f32; 2]> = (0..20).map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            let r = if i % 2 == 0 { 10.0 } else { 4.0 };
            [r * a.cos(), r * a.sin()]
        }).collect();
        let t = earcut(&star, &[]);
        assert!((tri_area(&star, &t) - ring_area(&star)).abs() < 1e-3, "{} vs {}", tri_area(&star, &t), ring_area(&star));
        // either winding
        let rev: Vec<[f32; 2]> = star.iter().rev().copied().collect();
        assert!((tri_area(&rev, &earcut(&rev, &[])) - ring_area(&rev)).abs() < 1e-3);
    }

    #[test]
    fn a_rough_outline_with_many_points_is_filled_and_nothing_loops_on_rubbish() {
        // a wobbly circle of 400 points with a wobbly pond in it
        let wob = |n: usize, r: f32, k: f32| -> Vec<[f32; 2]> {
            (0..n).map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let rr = r * (1.0 + 0.12 * (a * k).sin());
                [rr * a.cos() + 50.0, rr * a.sin() + 50.0]
            }).collect()
        };
        let outer = wob(400, 40.0, 7.0);
        let pond = wob(120, 12.0, 5.0);
        let t = earcut(&outer, &[pond.clone()]);
        let pts = all(&outer, &[pond.clone()]);
        let want = ring_area(&outer) - ring_area(&pond);
        assert!((tri_area(&pts, &t) - want).abs() < want * 0.002, "{} vs {want}", tri_area(&pts, &t));
        // rubbish: a line, doubled points, a self-crossing bow tie: no panic, no endless loop
        let _ = earcut(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]], &[]);
        let _ = earcut(&[[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [1.0, 0.0]], &[]);
        let _ = earcut(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]], &[]);
    }
}
