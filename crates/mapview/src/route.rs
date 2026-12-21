//! The router: ways (`roads.rs`) become a graph for a way of travelling (on foot, by bike, by car), a point is snapped to
//! the nearest road it may be on, and A* finds the cheapest way between two such points. The answer has the line, the
//! length, the time and the steps ("turn left onto X, 400 m").
//!
//! The cost of an edge is its travel time times a penalty of 1 or more for what is unpleasant (a main road for a walker,
//! a rough surface for a bike); the time itself is kept apart and is what the person is told. Because no penalty is below
//! 1, the straight line at the profile's top speed never overestimates: A* stays exact.

use crate::roads::{Tags, Way};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// How a person travels.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Profile {
    Foot,
    Bike,
    Car,
}

impl Profile {
    /// The fastest the profile ever goes, m/s: the A* guess is the straight distance over this.
    fn top(self) -> f32 {
        match self {
            Profile::Foot => 5.0 / 3.6,
            Profile::Bike => 25.0 / 3.6,
            Profile::Car => 130.0 / 3.6,
        }
    }

    /// Can this profile use the way, which directions (forward, against), at what speed (km/h) and with which penalty?
    fn rule(self, t: &Tags) -> Option<Rule> {
        let hw = t.highway.as_str();
        let no = |s: &str| matches!(s, "no" | "private" | "customers" | "delivery" | "agricultural" | "forestry" | "military");
        let yes = |s: &str| matches!(s, "yes" | "designated" | "permissive" | "official");
        let (own, own_says) = match self {
            Profile::Foot => (t.foot.as_str(), true),
            Profile::Bike => (t.bicycle.as_str(), true),
            Profile::Car => (t.motor.as_str(), true),
        };
        let _ = own_says;
        if no(own) || (no(&t.access) && !yes(own)) {
            return None;
        }
        let (speed, penalty): (f32, f32) = match self {
            Profile::Foot => match hw {
                "footway" | "pedestrian" | "path" | "living_street" | "steps" | "track" | "corridor" => (if t.steps { 3.0 } else { 5.0 }, if hw == "track" { 1.2 } else { 1.0 }),
                "cycleway" => (5.0, 1.15),
                "residential" | "service" | "unclassified" | "road" => (5.0, 1.0),
                "tertiary" | "tertiary_link" => (5.0, 1.1),
                "secondary" | "secondary_link" => (5.0, 1.35),
                "primary" | "primary_link" => (5.0, 1.7),
                _ => return None,
            },
            Profile::Bike => match hw {
                "cycleway" => (18.0, 1.0),
                "path" | "track" => (if t.surface_rough() { 9.0 } else { 14.0 }, if yes(own) { 1.0 } else { 1.3 }),
                "footway" | "pedestrian" => {
                    if !yes(own) {
                        return None;
                    }
                    (8.0, 1.3)
                }
                "living_street" | "residential" | "service" | "unclassified" | "road" => (15.0, 1.0),
                "tertiary" | "tertiary_link" => (17.0, 1.1),
                "secondary" | "secondary_link" => (18.0, 1.4),
                "primary" | "primary_link" => (19.0, 1.9),
                _ => return None,
            },
            Profile::Car => match hw {
                "motorway" => (110.0, 1.0),
                "motorway_link" => (50.0, 1.0),
                "trunk" => (90.0, 1.0),
                "trunk_link" => (45.0, 1.0),
                "primary" => (60.0, 1.0),
                "primary_link" => (40.0, 1.0),
                "secondary" => (50.0, 1.0),
                "secondary_link" => (35.0, 1.0),
                "tertiary" => (45.0, 1.0),
                "tertiary_link" => (30.0, 1.0),
                "unclassified" | "road" => (40.0, 1.0),
                "residential" => (30.0, 1.0),
                "living_street" => (10.0, 1.0),
                "service" => (15.0, 1.3),
                "track" => (15.0, 2.0),
                _ => return None,
            },
        };
        // a posted limit rules the car (and slows nobody down on foot)
        let speed = match (self, t.maxspeed) {
            (Profile::Car, Some(m)) => m.clamp(5.0, 130.0),
            (Profile::Bike, Some(m)) => speed.min(m),
            _ => speed,
        };
        // one way for cars and bikes (a bike may go against it where it says so: not modelled), never for a walker
        let (fwd, back) = match (self, t.oneway) {
            (Profile::Foot, _) | (_, 0) => (true, true),
            (_, 1) => (true, false),
            _ => (false, true),
        };
        Some(Rule { fwd, back, mps: speed / 3.6, penalty })
    }
}

impl Tags {
    fn surface_rough(&self) -> bool {
        matches!(self.surface.as_str(), "dirt" | "ground" | "sand" | "mud" | "grass" | "gravel" | "unpaved" | "earth" | "cobblestone" | "sett" | "pebblestone")
    }
}

#[derive(Clone, Copy)]
struct Rule {
    fwd: bool,
    back: bool,
    mps: f32,
    penalty: f32,
}

#[derive(Clone, Copy)]
struct Edge {
    to: u32,
    /// metres
    len: f32,
    /// seconds
    secs: f32,
    /// seconds with the penalty
    cost: f32,
    /// which way (index into `Graph::ways`) it is of
    way: u32,
}

/// A piece of road between two neighbouring nodes of a way, for snapping.
#[derive(Clone, Copy)]
struct Seg {
    a: u32,
    b: u32,
    way: u32,
    rule: Rule,
}

struct WayInfo {
    name: String,
    highway: String,
}

/// The roads of an area for one profile.
pub struct Graph {
    pub profile: Profile,
    /// (lon, lat)
    pts: Vec<[f64; 2]>,
    adj: Vec<Vec<Edge>>,
    segs: Vec<Seg>,
    ways: Vec<WayInfo>,
}

/// A point put on a road: the segment, how far along it (0 at its first node, 1 at its last) and the point itself.
#[derive(Clone, Copy, Debug)]
pub struct Snap {
    seg: usize,
    t: f64,
    /// (lon, lat) on the road
    pub at: [f64; 2],
    /// how far the point asked for is from the road, metres
    pub off_m: f64,
}

/// What a turn is, for the words of the step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    Depart,
    Straight,
    SlightLeft,
    Left,
    SharpLeft,
    SlightRight,
    Right,
    SharpRight,
    UTurn,
    Arrive,
}

/// "Turn left onto X, 400 m".
#[derive(Clone, Debug)]
pub struct Step {
    pub turn: Turn,
    pub name: String,
    pub highway: String,
    pub dist_m: f64,
    pub secs: f64,
    /// where the step starts, (lon, lat)
    pub at: [f64; 2],
}

#[derive(Clone, Debug)]
pub struct Route {
    pub profile: Profile,
    /// the line along the roads, (lon, lat), from the snapped start to the snapped end
    pub line: Vec<[f64; 2]>,
    pub dist_m: f64,
    pub secs: f64,
    pub steps: Vec<Step>,
    /// the walk from the point asked for to the road, and from the road to the other point (metres): a straight line
    pub off_start_m: f64,
    pub off_end_m: f64,
}

/// Why there is no route.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// no road this profile can use within reach of the point
    NoRoadNear,
    /// the two points are on roads that do not join (in the data that was read)
    NotConnected,
}

/// How far a point may be from the road it is put on, metres.
const SNAP_MAX: f64 = 400.0;

/// Metres between two (lon, lat) points.
pub fn dist_m(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (p1, p2) = (a[1].to_radians(), b[1].to_radians());
    let (dp, dl) = ((b[1] - a[1]).to_radians(), (b[0] - a[0]).to_radians());
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6_371_008.8 * h.sqrt().asin()
}

/// The compass bearing from `a` to `b`, degrees clockwise from north.
fn bearing(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (p1, p2) = (a[1].to_radians(), b[1].to_radians());
    let dl = (b[0] - a[0]).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

impl Graph {
    pub fn build(ways: &[Way], profile: Profile) -> Graph {
        let mut g = Graph { profile, pts: Vec::new(), adj: Vec::new(), segs: Vec::new(), ways: Vec::new() };
        let mut index: HashMap<i64, u32> = HashMap::new();
        for w in ways {
            let Some(rule) = profile.rule(&w.tags) else { continue };
            if !rule.fwd && !rule.back {
                continue;
            }
            let wi = g.ways.len() as u32;
            g.ways.push(WayInfo { name: w.tags.name.clone(), highway: w.tags.highway.clone() });
            let ids: Vec<u32> = w
                .nodes
                .iter()
                .zip(&w.pts)
                .map(|(&n, &p)| {
                    *index.entry(n).or_insert_with(|| {
                        g.pts.push(p);
                        g.adj.push(Vec::new());
                        (g.pts.len() - 1) as u32
                    })
                })
                .collect();
            for i in 0..ids.len() - 1 {
                let (a, b) = (ids[i], ids[i + 1]);
                if a == b {
                    continue;
                }
                let len = dist_m(g.pts[a as usize], g.pts[b as usize]) as f32;
                let secs = len / rule.mps;
                let mut edge = |from: u32, to: u32| g.adj[from as usize].push(Edge { to, len, secs, cost: secs * rule.penalty, way: wi });
                if rule.fwd {
                    edge(a, b);
                }
                if rule.back {
                    edge(b, a);
                }
                g.segs.push(Seg { a, b, way: wi, rule });
            }
        }
        g
    }

    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    pub fn nodes(&self) -> usize {
        self.pts.len()
    }

    /// The nearest road (within `SNAP_MAX`) to a point: the closest point on any segment.
    pub fn snap(&self, p: [f64; 2]) -> Option<Snap> {
        // a flat plane round the point: metres east and north
        let k = p[1].to_radians().cos();
        let flat = |q: [f64; 2]| [(q[0] - p[0]) * k * 111_320.0, (q[1] - p[1]) * 110_540.0];
        let mut best: Option<(f64, usize, f64)> = None;
        for (i, s) in self.segs.iter().enumerate() {
            let (a, b) = (flat(self.pts[s.a as usize]), flat(self.pts[s.b as usize]));
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 { ((-a[0]) * dx + (-a[1]) * dy) / l2 } else { 0.0 }.clamp(0.0, 1.0);
            let d = (a[0] + dx * t).hypot(a[1] + dy * t);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, i, t));
            }
        }
        let (d, seg, t) = best.filter(|b| b.0 <= SNAP_MAX)?;
        let s = self.segs[seg];
        let (a, b) = (self.pts[s.a as usize], self.pts[s.b as usize]);
        Some(Snap { seg, t, at: [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], off_m: d })
    }

    /// The cheapest route between two points (lon, lat).
    pub fn route(&self, from: [f64; 2], to: [f64; 2]) -> Result<Route, Fail> {
        let (s, g) = (self.snap(from).ok_or(Fail::NoRoadNear)?, self.snap(to).ok_or(Fail::NoRoadNear)?);
        self.route_snapped(s, g)
    }

    fn route_snapped(&self, s: Snap, g: Snap) -> Result<Route, Fail> {
        let (sg, gg) = (self.segs[s.seg], self.segs[g.seg]);
        let seg_len = |q: Seg| dist_m(self.pts[q.a as usize], self.pts[q.b as usize]) as f32;
        let (slen, glen) = (seg_len(sg), seg_len(gg));
        // the cost of a stretch of a segment, as secs and as cost
        let pay = |q: Seg, len: f32, frac: f64| -> (f32, f32) {
            let secs = len * frac as f32 / q.rule.mps;
            (secs, secs * q.rule.penalty)
        };
        // where the search starts: the node ahead of the start on the segment, each way it may be left
        let mut starts: Vec<(u32, f32, f32, f32)> = Vec::new(); // node, cost, secs, metres
        if sg.rule.fwd {
            let (sec, c) = pay(sg, slen, 1.0 - s.t);
            starts.push((sg.b, c, sec, slen * (1.0 - s.t as f32)));
        }
        if sg.rule.back {
            let (sec, c) = pay(sg, slen, s.t);
            starts.push((sg.a, c, sec, slen * s.t as f32));
        }
        // where it ends: the node the goal is reached from
        let mut ends: HashMap<u32, (f32, f32, f32)> = HashMap::new(); // node -> (cost, secs, metres) of the last stretch
        if gg.rule.fwd {
            let (sec, c) = pay(gg, glen, g.t);
            ends.insert(gg.a, (c, sec, glen * g.t as f32));
        }
        if gg.rule.back {
            let (sec, c) = pay(gg, glen, 1.0 - g.t);
            ends.entry(gg.b).or_insert((c, sec, glen * (1.0 - g.t as f32)));
        }
        // on the same segment, in the direction it allows: no need to go round
        let mut direct: Option<(f32, f32, f32)> = None;
        if s.seg == g.seg {
            let ahead = g.t >= s.t;
            if (ahead && sg.rule.fwd) || (!ahead && sg.rule.back) {
                let frac = (g.t - s.t).abs();
                let (sec, c) = pay(sg, slen, frac);
                direct = Some((c, sec, slen * frac as f32));
            }
        }

        let n = self.pts.len();
        let mut best = vec![f32::INFINITY; n];
        let mut from: Vec<Option<(u32, Edge)>> = vec![None; n];
        let mut origin = vec![usize::MAX; n]; // which start the path came from
        let top = self.profile.top();
        let guess = |v: u32, target: [f64; 2]| (dist_m(self.pts[v as usize], target) as f32) / top;
        let target = g.at;
        let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        for (i, &(v, c, ..)) in starts.iter().enumerate() {
            if c < best[v as usize] {
                best[v as usize] = c;
                origin[v as usize] = i;
                heap.push(Reverse(((c + guess(v, target)).to_bits(), v)));
            }
        }
        // the best total found so far for a way that ends at the goal
        let mut found: Option<(f32, u32)> = None;
        while let Some(Reverse((key, v))) = heap.pop() {
            let f = f32::from_bits(key);
            if let Some((tot, _)) = found {
                if f >= tot {
                    break;
                }
            }
            let c = best[v as usize];
            if f > c + guess(v, target) + 1e-3 {
                continue; // an old entry
            }
            if let Some(&(lc, ..)) = ends.get(&v) {
                if found.is_none_or(|(tot, _)| c + lc < tot) {
                    found = Some((c + lc, v));
                }
            }
            for e in &self.adj[v as usize] {
                let nc = c + e.cost;
                if nc < best[e.to as usize] {
                    best[e.to as usize] = nc;
                    from[e.to as usize] = Some((v, *e));
                    origin[e.to as usize] = origin[v as usize];
                    heap.push(Reverse(((nc + guess(e.to, target)).to_bits(), e.to)));
                }
            }
        }
        // the better of the direct stretch and the way round
        let round = found.map(|(c, _)| c);
        if let Some((dc, dsec, dm)) = direct {
            if round.is_none_or(|r| dc <= r) {
                let line = vec![s.at, g.at];
                let way = &self.ways[sg.way as usize];
                let steps = vec![
                    Step { turn: Turn::Depart, name: way.name.clone(), highway: way.highway.clone(), dist_m: dm as f64, secs: dsec as f64, at: s.at },
                    Step { turn: Turn::Arrive, name: String::new(), highway: String::new(), dist_m: 0.0, secs: 0.0, at: g.at },
                ];
                let _ = dc;
                return Ok(Route { profile: self.profile, line, dist_m: dm as f64, secs: dsec as f64, steps, off_start_m: s.off_m, off_end_m: g.off_m });
            }
        }
        let (_, last) = found.ok_or(Fail::NotConnected)?;
        // walk back from the last node to the start, collecting the edges
        let mut edges: Vec<(u32, Edge)> = Vec::new(); // (from node, edge)
        let mut v = last;
        while let Some((p, e)) = from[v as usize] {
            edges.push((p, e));
            v = p;
        }
        edges.reverse();
        let first = v;
        let (_, c0, sec0, m0) = *starts.iter().find(|st| st.0 == first).ok_or(Fail::NotConnected)?;
        let _ = c0;
        let (_, lsec, lm) = {
            let e = ends[&last];
            (e.0, e.1, e.2)
        };
        let mut line = vec![s.at, self.pts[first as usize]];
        let mut dist = m0 as f64 + lm as f64;
        let mut secs = sec0 as f64 + lsec as f64;
        for (_, e) in &edges {
            line.push(self.pts[e.to as usize]);
            dist += e.len as f64;
            secs += e.secs as f64;
        }
        line.push(g.at);
        // the steps: a new one wherever the road's name (or, with no name, its kind) changes
        let start_way = sg.way;
        let end_way = gg.way;
        let steps = self.steps(&s, first, m0, sec0, start_way, &edges, last, lm, lsec, end_way, &g);
        Ok(Route { profile: self.profile, line, dist_m: dist, secs, steps, off_start_m: s.off_m, off_end_m: g.off_m })
    }

    #[allow(clippy::too_many_arguments)]
    fn steps(&self, s: &Snap, first: u32, m0: f32, sec0: f32, start_way: u32, edges: &[(u32, Edge)], last: u32, lm: f32, lsec: f32, end_way: u32, g: &Snap) -> Vec<Step> {
        let key = |w: u32| {
            let i = &self.ways[w as usize];
            if i.name.is_empty() { format!("\u{0}{}", i.highway) } else { i.name.clone() }
        };
        // the pieces of the path: (way, from point, to point, metres, seconds)
        let mut pieces: Vec<(u32, [f64; 2], [f64; 2], f64, f64)> = Vec::new();
        pieces.push((start_way, s.at, self.pts[first as usize], m0 as f64, sec0 as f64));
        for (p, e) in edges {
            pieces.push((e.way, self.pts[*p as usize], self.pts[e.to as usize], e.len as f64, e.secs as f64));
        }
        pieces.push((end_way, self.pts[last as usize], g.at, lm as f64, lsec as f64));
        let mut steps: Vec<Step> = Vec::new();
        let mut prev_dir: Option<f64> = None;
        let mut cur: Option<(String, u32)> = None;
        for (w, a, b, m, sec) in pieces {
            if m < 0.5 {
                continue; // a zero-length stub at the snapped point: no step of its own
            }
            let dir = bearing(a, b);
            let k = key(w);
            let same = cur.as_ref().is_some_and(|c| c.0 == k);
            // a short unnamed bit that goes on straight (a crossing, a bend of a path) is part of the step before it
            let turn_here = prev_dir.map(|p| turn_of((dir - p + 540.0).rem_euclid(360.0) - 180.0));
            let a_bit = !steps.is_empty() && self.ways[w as usize].name.is_empty() && turn_here == Some(Turn::Straight);
            if same || a_bit {
                let st = steps.last_mut().unwrap();
                st.dist_m += m;
                st.secs += sec;
            } else {
                let info = &self.ways[w as usize];
                let turn = match prev_dir {
                    None => Turn::Depart,
                    Some(p) => turn_of((dir - p + 540.0).rem_euclid(360.0) - 180.0),
                };
                steps.push(Step { turn, name: info.name.clone(), highway: info.highway.clone(), dist_m: m, secs: sec, at: a });
                cur = Some((k, w));
            }
            prev_dir = Some(dir);
        }
        // (a step whose road has no name keeps the kind of road for its words)
        steps.push(Step { turn: Turn::Arrive, name: String::new(), highway: String::new(), dist_m: 0.0, secs: 0.0, at: g.at });
        steps
    }
}

/// A change of direction in degrees (positive to the right) as a turn.
fn turn_of(d: f64) -> Turn {
    match d.abs() {
        a if a < 20.0 => Turn::Straight,
        a if a < 50.0 => if d > 0.0 { Turn::SlightRight } else { Turn::SlightLeft },
        a if a < 130.0 => if d > 0.0 { Turn::Right } else { Turn::Left },
        a if a < 170.0 => if d > 0.0 { Turn::SharpRight } else { Turn::SharpLeft },
        _ => Turn::UTurn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::Tags;

    /// A way along `pts` (lon, lat) with node ids from `ids`.
    fn way(id: u64, ids: &[i64], pts: &[[f64; 2]], highway: &str, name: &str, oneway: i8) -> Way {
        Way { id, nodes: ids.to_vec(), pts: pts.to_vec(), tags: Tags { highway: highway.into(), name: name.into(), oneway, ..Tags::default() } }
    }

    const D: f64 = 0.001; // about 70 m east, 111 m north

    /// A square of streets 3 x 3 nodes: nodes 10*row+col, rows going north, with names.
    fn grid() -> Vec<Way> {
        let p = |c: i64, r: i64| [30.5 + c as f64 * D, 50.4 + r as f64 * D];
        let mut ways = Vec::new();
        for r in 0..3 {
            ways.push(way(100 + r as u64, &[10 * r, 10 * r + 1, 10 * r + 2], &[p(0, r), p(1, r), p(2, r)], "residential", &format!("Row {r}"), 0));
        }
        for c in 0..3 {
            ways.push(way(200 + c as u64, &[c, 10 + c, 20 + c], &[p(c, 0), p(c, 1), p(c, 2)], "residential", &format!("Col {c}"), 0));
        }
        ways
    }

    #[test]
    fn distances_and_bearings_are_right() {
        let a = [30.5, 50.4];
        assert!((dist_m(a, [30.5, 50.401]) - 111.2).abs() < 0.5);
        assert!((bearing(a, [30.5, 50.401]) - 0.0).abs() < 0.01);
        assert!((bearing(a, [30.501, 50.4]) - 90.0).abs() < 0.1);
        assert_eq!(turn_of(-90.0), Turn::Left);
        assert_eq!(turn_of(10.0), Turn::Straight);
        assert_eq!(turn_of(175.0), Turn::UTurn);
    }

    #[test]
    fn the_route_in_a_grid_is_the_shortest_and_its_steps_name_the_turns() {
        let g = Graph::build(&grid(), Profile::Foot);
        // from the south-west corner to the north-east: 2 blocks east and 2 north, either way round
        let r = g.route([30.5, 50.4], [30.502, 50.402]).unwrap();
        let expect = dist_m([30.5, 50.4], [30.502, 50.4]) + 2.0 * 111.2;
        assert!((r.dist_m - expect).abs() < 2.0, "{} vs {expect}", r.dist_m);
        // on foot: 5 km/h
        assert!((r.secs - r.dist_m / (5.0 / 3.6)).abs() < 1.0);
        assert_eq!(r.steps.first().unwrap().turn, Turn::Depart);
        assert_eq!(r.steps.last().unwrap().turn, Turn::Arrive);
        assert_eq!(r.steps.len(), 3, "a street, a turn onto the next, arrive: {:?}", r.steps.iter().map(|s| (s.turn, &s.name)).collect::<Vec<_>>());
        assert!(matches!(r.steps[1].turn, Turn::Left | Turn::Right));
        let total: f64 = r.steps.iter().map(|s| s.dist_m).sum();
        assert!((total - r.dist_m).abs() < 1.0, "the steps add up to the route");
        assert_eq!((r.line.first().copied(), r.line.last().copied()), (Some([30.5, 50.4]), Some([30.502, 50.402])));
        // unnamed bits that go straight on do not make steps of their own
        let p = |c: f64, r: f64| [30.5 + c * D, 50.4 + r * D];
        let ways = vec![
            way(1, &[0, 1], &[p(0.0, 0.0), p(1.0, 0.0)], "residential", "Main", 0),
            way(2, &[1, 2], &[p(1.0, 0.0), p(2.0, 0.0)], "footway", "", 0),
            way(3, &[2, 3], &[p(2.0, 0.0), p(3.0, 0.0)], "service", "", 0),
        ];
        let bits = Graph::build(&ways, Profile::Foot).route(p(0.0, 0.0), p(3.0, 0.0)).unwrap();
        assert_eq!(bits.steps.len(), 2, "{:?}", bits.steps.iter().map(|s| (s.turn, &s.name, s.dist_m)).collect::<Vec<_>>());
        assert!((bits.steps[0].dist_m - bits.dist_m).abs() < 1.0);
    }

    #[test]
    fn a_point_beside_the_road_is_put_on_it_and_one_far_away_is_refused() {
        let g = Graph::build(&grid(), Profile::Foot);
        let s = g.snap([30.5005, 50.3999]).unwrap();
        assert!(s.off_m < 20.0 && (s.at[1] - 50.4).abs() < 1e-6);
        assert!(g.snap([31.0, 51.0]).is_none());
        assert_eq!(g.route([31.0, 51.0], [30.5, 50.4]).unwrap_err(), Fail::NoRoadNear);
    }

    #[test]
    fn one_way_streets_are_obeyed_by_cars_and_ignored_by_walkers() {
        // a loop: the short side (0 -> 1) is one way eastwards, the way back is a longer detour
        let p = |c: f64, r: f64| [30.5 + c * D, 50.4 + r * D];
        let ways = vec![
            way(1, &[0, 1], &[p(0.0, 0.0), p(1.0, 0.0)], "residential", "Short", 1),
            way(2, &[1, 2, 3, 0], &[p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0), p(0.0, 0.0)], "residential", "Around", 0),
        ];
        let back = (p(1.0, 0.0), p(0.0, 0.0));
        let car = Graph::build(&ways, Profile::Car).route(back.0, back.1).unwrap();
        let foot = Graph::build(&ways, Profile::Foot).route(back.0, back.1).unwrap();
        assert!(car.dist_m > 250.0, "the car goes round: {}", car.dist_m);
        assert!(foot.dist_m < 80.0, "the walker goes against the arrow: {}", foot.dist_m);
        // east along the short side the car may go at once
        let there = Graph::build(&ways, Profile::Car).route(back.1, back.0).unwrap();
        assert!(there.dist_m < 80.0);
    }

    #[test]
    fn each_profile_uses_only_the_roads_it_may() {
        let p = |c: f64| [30.5 + c * D, 50.4];
        let ways = vec![
            way(1, &[0, 1], &[p(0.0), p(1.0)], "footway", "Path", 0),
            way(2, &[1, 2], &[p(1.0), p(2.0)], "motorway", "Highway", 1),
            way(3, &[2, 3], &[p(2.0), p(3.0)], "steps", "", 0),
        ];
        assert!(!Graph::build(&ways, Profile::Foot).is_empty());
        assert!(Graph::build(&ways, Profile::Foot).route(p(0.0), p(1.0)).is_ok());
        // no motorway for a walker: the far end is out of reach
        assert_eq!(Graph::build(&ways, Profile::Foot).route(p(0.0), p(3.0)).unwrap_err(), Fail::NotConnected);
        // no footway and no steps for a car: only the motorway is in its graph
        assert_eq!(Graph::build(&ways, Profile::Car).nodes(), 2);
        // a private road is closed to all
        let mut closed = way(4, &[7, 8], &[p(0.0), p(1.0)], "residential", "Mine", 0);
        closed.tags.access = "private".into();
        assert!(Graph::build(&[closed], Profile::Foot).is_empty());
    }

    #[test]
    fn two_points_on_one_street_go_straight_and_the_car_prefers_the_faster_road() {
        let g = Graph::build(&grid(), Profile::Foot);
        let r = g.route([30.5003, 50.4], [30.5017, 50.4]).unwrap();
        assert!((r.dist_m - dist_m([30.5003, 50.4], [30.5017, 50.4])).abs() < 1.0);
        assert_eq!(r.steps.len(), 2);
        // a longer way round on a fast road beats the short slow one for a car
        let p = |c: f64, r: f64| [30.5 + c * D, 50.4 + r * D];
        let ways = vec![
            way(1, &[0, 1], &[p(0.0, 0.0), p(4.0, 0.0)], "living_street", "Slow", 0),
            way(2, &[0, 2, 3, 1], &[p(0.0, 0.0), p(0.0, 0.5), p(4.0, 0.5), p(4.0, 0.0)], "primary", "Fast", 0),
        ];
        let r = Graph::build(&ways, Profile::Car).route(p(0.0, 0.0), p(4.0, 0.0)).unwrap();
        assert!(r.steps.iter().any(|s| s.name == "Fast") && !r.steps.iter().any(|s| s.name == "Slow"));
    }

    #[test]
    fn a_route_over_the_made_up_city_crosses_tiles_and_is_not_longer_than_the_blocks_say() {
        use crate::roads;
        let (a, b) = ([30.5191, 50.4501], [30.5391, 50.4601]);
        let keys = roads::tiles_between(a, b).unwrap();
        let ways = roads::merge(keys.iter().map(|&k| roads::fake_tile(k)).collect());
        let g = Graph::build(&ways, Profile::Foot);
        let r = g.route(a, b).unwrap();
        let straight = dist_m(a, b);
        // streets are a grid: between the straight line and its sum of a leg east and a leg north, give or take a block
        assert!(r.dist_m >= straight * 0.99 && r.dist_m < straight * 1.5 + 700.0, "{} for {straight}", r.dist_m);
    }

    /// Real roads (needs the network the first time; later the disk cache): Maidan to the Lavra, three ways.
    #[test]
    #[ignore]
    fn kyiv_maidan_to_the_lavra_on_real_roads() {
        use crate::roads;
        let (a, b) = ([30.5234, 50.4501], [30.5586, 50.4346]);
        let keys = roads::tiles_between(a, b).unwrap();
        let t0 = std::time::Instant::now();
        let mut tiles = Vec::new();
        for k in &keys {
            tiles.push(roads::load_tile(roads::Source::Overpass, *k).unwrap_or_else(|e| panic!("{k:?}: {}", e.msg)));
        }
        let ways = roads::merge(tiles);
        eprintln!("{} tiles, {} ways in {:.1} s", keys.len(), ways.len(), t0.elapsed().as_secs_f32());
        for profile in [Profile::Foot, Profile::Bike, Profile::Car] {
            let t = std::time::Instant::now();
            let g = Graph::build(&ways, profile);
            let built = t.elapsed();
            let t = std::time::Instant::now();
            let r = g.route(a, b).unwrap();
            eprintln!(
                "{profile:?}: graph {} nodes in {built:?}, route in {:?}: {:.2} km, {:.1} min, {} steps, off {:.0}/{:.0} m",
                g.nodes(), t.elapsed(), r.dist_m / 1000.0, r.secs / 60.0, r.steps.len(), r.off_start_m, r.off_end_m
            );
            for s in r.steps.iter().take(6) {
                eprintln!("   {:?} {} {:.0} m", s.turn, s.name, s.dist_m);
            }
            assert!(r.dist_m > dist_m(a, b) * 0.99 && r.dist_m < dist_m(a, b) * 2.5);
        }
    }

    /// The same on our own vector tiles instead of Overpass (needs the tile server the first time).
    #[test]
    #[ignore]
    fn kyiv_on_our_vector_tiles() {
        for (a, b) in [([30.5234, 50.4501], [30.5586, 50.4346]), ([30.4700, 50.4500], [30.5400, 50.4400])] {
            for profile in [Profile::Foot, Profile::Bike, Profile::Car] {
                let t = std::time::Instant::now();
                let r = crate::directions::find(crate::roads::Source::Vector, profile, a, b).unwrap_or_else(|e| panic!("{profile:?}: {e}"));
                eprintln!("{profile:?}: {:.2} km (straight {:.2}), {:.1} min, {} steps, off {:.0}/{:.0} m, {:?}", r.dist_m / 1000.0, dist_m(a, b) / 1000.0, r.secs / 60.0, r.steps.len(), r.off_start_m, r.off_end_m, t.elapsed());
                for s in r.steps.iter().take(5) {
                    eprintln!("   {:?} {:?} {:.0} m", s.turn, s.name, s.dist_m);
                }
                assert!(r.dist_m > dist_m(a, b) * 0.99 && r.dist_m < dist_m(a, b) * 2.2);
            }
        }
    }
}
