//! Roads from our own vector tiles (OpenFreeMap, OpenMapTiles schema, zoom 14) instead of Overpass: the same tiles the map
//! is drawn from, so a route needs no second server, and the tiles stay on the disk for offline use.
//!
//! A vector tile has no node ids, so the junctions are found from the geometry: a vertex is named by its place on the
//! world's grid of the tile's units (about 0.6 m), so two roads through the same vertex meet. Simplified tiles may drop
//! the vertex where a side road ends on a through road, and neighbouring tiles are cut at slightly different places, so
//! `join` also fastens a road's loose end onto a road passing within a few metres of it.
//! Names live in the `transportation_name` layer; each road takes the name of the named line that lies along it.

use crate::roads::{Tags, Way};
use crate::vector::{self, Feature, Geom, VTile};
use std::collections::HashMap;

/// Grid units added so that a vertex a little outside the world's edge tile still has a positive number.
const OFF: i64 = 1 << 20;
/// A loose end this near (grid units, about 0.6 m each) another road is fastened to it.
const SNAP: f64 = 6.0;
/// The wider reach for the loose ends of pieces cut off from the main network (about 15 m).
const REACH: f64 = 25.0;
/// Cell of the lookup grid.
const CELL: f64 = 16.0;

fn node_id(gx: i64, gy: i64) -> i64 {
    ((gx + OFF) << 28) | (gy + OFF)
}

fn grid_of(id: i64) -> [f64; 2] {
    [((id >> 28) - OFF) as f64, ((id & ((1 << 28) - 1)) - OFF) as f64]
}

fn lonlat(g: [f64; 2], units_per_tile: f64, z: u8) -> [f64; 2] {
    let n = (1u64 << z) as f64;
    let (lon, lat) = crate::geo::to_lonlat([g[0] / units_per_tile / n, g[1] / units_per_tile / n]);
    [lon, lat]
}

/// What OpenMapTiles calls a road, in the words of the router. `None`: not a road for anybody on the ground.
fn highway(f: &Feature) -> Option<(String, bool)> {
    let ramp = f.num("ramp").is_some_and(|r| r > 0.0);
    let class = f.str("class");
    let sub = f.str("subclass");
    let h = match class {
        "motorway" | "trunk" | "primary" | "secondary" | "tertiary" => {
            if ramp {
                format!("{class}_link")
            } else {
                class.to_string()
            }
        }
        "minor" => match sub {
            "living_street" | "unclassified" | "road" | "residential" => sub.to_string(),
            _ => "residential".to_string(),
        },
        "service" => "service".to_string(),
        "track" => "track".to_string(),
        "path" => match sub {
            "steps" => "steps".to_string(),
            "pedestrian" => "pedestrian".to_string(),
            "cycleway" => "cycleway".to_string(),
            "footway" | "platform" | "corridor" => "footway".to_string(),
            "bridleway" => return None,
            _ => "path".to_string(),
        },
        _ => return None,
    };
    let steps = h == "steps";
    Some((h, steps))
}

fn tags_of(f: &Feature, highway: String, steps: bool) -> Tags {
    let oneway = match f.num("oneway") {
        Some(o) if o > 0.0 => 1,
        Some(o) if o < 0.0 => -1,
        _ => {
            if highway == "motorway" {
                1
            } else {
                0
            }
        }
    };
    Tags { highway, name: String::new(), oneway, access: f.str("access").to_string(), surface: f.str("surface").to_string(), steps, ..Tags::default() }
}

/// A lookup of segments by grid cell, for "what is near this point".
struct Index {
    cells: HashMap<(i64, i64), Vec<u32>>,
    pad: f64,
}

impl Index {
    fn new(tol: f64) -> Index {
        Index { cells: HashMap::new(), pad: tol }
    }
    fn add(&mut self, a: [f64; 2], b: [f64; 2], id: u32) {
        let (x0, x1) = ((a[0].min(b[0]) - self.pad) / CELL, (a[0].max(b[0]) + self.pad) / CELL);
        let (y0, y1) = ((a[1].min(b[1]) - self.pad) / CELL, (a[1].max(b[1]) + self.pad) / CELL);
        for cx in x0.floor() as i64..=x1.floor() as i64 {
            for cy in y0.floor() as i64..=y1.floor() as i64 {
                self.cells.entry((cx, cy)).or_default().push(id);
            }
        }
    }
    fn near(&self, p: [f64; 2]) -> &[u32] {
        self.cells.get(&((p[0] / CELL).floor() as i64, (p[1] / CELL).floor() as i64)).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

/// The distance from `p` to segment `a-b` and where along it (0..1).
fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    ((a[0] + dx * t - p[0]).hypot(a[1] + dy * t - p[1]), t)
}

/// The roads of one vector tile `k` (zoom 14), named in `lang`. Ids of ways are made from the tile and the feature, so
/// the same way read twice is the same way.
pub fn ways_from(t: &VTile, k: vector::Key, lang: &str) -> Vec<Way> {
    let Some(layer) = t.layer("transportation") else { return Vec::new() };
    let extent = layer.extent as f64;
    let (ox, oy) = (k.1 as i64 * extent as i64, k.2 as i64 * extent as i64);
    let mut ways = Vec::new();
    for (fi, f) in layer.features.iter().enumerate() {
        let Geom::Lines(lines) = &f.geom else { continue };
        let Some((h, steps)) = highway(f) else { continue };
        if matches!(f.str("brunnel"), "ferry") {
            continue;
        }
        let tags = tags_of(f, h, steps);
        for (li, line) in lines.iter().enumerate() {
            let mut nodes: Vec<i64> = Vec::with_capacity(line.len());
            let mut pts = Vec::with_capacity(line.len());
            for p in line {
                let (gx, gy) = (ox + p[0].round() as i64, oy + p[1].round() as i64);
                let id = node_id(gx, gy);
                if nodes.last() == Some(&id) {
                    continue;
                }
                nodes.push(id);
                pts.push(lonlat([gx as f64, gy as f64], extent, k.0));
            }
            if nodes.len() < 2 {
                continue;
            }
            let id = ((k.1 as u64) << 44) | ((k.2 as u64) << 24) | ((fi as u64 & 0xfffff) << 4) | (li as u64 & 15);
            ways.push(Way { id, nodes, pts, tags: tags.clone() });
        }
    }
    name_them(t, extent, (ox, oy), lang, &mut ways);
    ways
}

/// Gives each road the name of the named line lying along it (a few samples vote).
fn name_them(t: &VTile, extent: f64, (ox, oy): (i64, i64), lang: &str, ways: &mut [Way]) {
    let Some(names) = t.layer("transportation_name") else { return };
    let mut segs: Vec<([f64; 2], [f64; 2], &str)> = Vec::new();
    let mut idx = Index::new(SNAP);
    for f in &names.features {
        let Geom::Lines(lines) = &f.geom else { continue };
        let name = vector::name_in(f, lang);
        if name.is_empty() {
            continue;
        }
        for line in lines {
            for w in line.windows(2) {
                let g = |p: [f32; 2]| [ox as f64 + p[0] as f64 * extent / names.extent as f64, oy as f64 + p[1] as f64 * extent / names.extent as f64];
                let (a, b) = (g(w[0]), g(w[1]));
                idx.add(a, b, segs.len() as u32);
                segs.push((a, b, name));
            }
        }
    }
    for w in ways.iter_mut() {
        let n = w.nodes.len();
        let mut votes: HashMap<&str, u32> = HashMap::new();
        for i in [0, n / 4, n / 2, n * 3 / 4, n - 1] {
            let p = grid_of(w.nodes[i]);
            let best = idx.near(p).iter().map(|&s| (to_segment(p, segs[s as usize].0, segs[s as usize].1).0, segs[s as usize].2)).filter(|(d, _)| *d <= SNAP).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, name)) = best {
                *votes.entry(name).or_default() += 1;
            }
        }
        if let Some((name, _)) = votes.into_iter().max_by_key(|(n, v)| (*v, std::cmp::Reverse(n.len()))) {
            w.tags.name = name.to_string();
        }
    }
}

/// Fastens loose ends in two passes. First, the end of a road that no other road touches is joined to a road passing
/// within `SNAP` (a vertex the simplified tile dropped, or the cut of a neighbouring tile). Then the loose ends of the
/// pieces that are still cut off from the main network are looked at again with the wider `REACH`, towards roads of other
/// pieces only: a flight of steps or a path that stops a few metres short of the street.
pub fn join(ways: Vec<Way>) -> Vec<Way> {
    let ways = fasten(ways, SNAP, None);
    let (root, size) = pieces(&ways);
    let main = size.values().copied().max().unwrap_or(0);
    // (only pieces much smaller than the main one are helped; big pieces are really apart, as islands or tunnels)
    let small: std::collections::HashSet<i64> = size.iter().filter(|(_, s)| (**s as f64) < main as f64 * 0.5).map(|(r, _)| *r).collect();
    let ways = if small.is_empty() { ways } else { fasten(ways, REACH, Some((&root, &small))) };
    drop_islands(ways)
}

/// The piece (root vertex) of each vertex, and the size of each piece.
fn pieces(ways: &[Way]) -> (HashMap<i64, i64>, HashMap<i64, usize>) {
    fn find(p: &mut HashMap<i64, i64>, x: i64) -> i64 {
        let q = *p.entry(x).or_insert(x);
        if q == x {
            return x;
        }
        let r = find(p, q);
        p.insert(x, r);
        r
    }
    let mut parent: HashMap<i64, i64> = HashMap::new();
    for w in ways {
        for n in &w.nodes[1..] {
            let (a, b) = (find(&mut parent, w.nodes[0]), find(&mut parent, *n));
            if a != b {
                parent.insert(b, a);
            }
        }
    }
    let nodes: Vec<i64> = parent.keys().copied().collect();
    let mut root = HashMap::new();
    let mut size: HashMap<i64, usize> = HashMap::new();
    for n in nodes {
        let r = find(&mut parent, n);
        root.insert(n, r);
        *size.entry(r).or_default() += 1;
    }
    (root, size)
}

/// One pass of fastening, reach `tol`. With `only`, just the loose ends of the listed pieces, and only to other pieces.
fn fasten(mut ways: Vec<Way>, tol: f64, only: Option<(&HashMap<i64, i64>, &std::collections::HashSet<i64>)>) -> Vec<Way> {
    let mut uses: HashMap<i64, u32> = HashMap::new();
    for w in &ways {
        for n in &w.nodes {
            *uses.entry(*n).or_default() += 1;
        }
    }
    let mut segs: Vec<(u32, u32)> = Vec::new(); // (way, segment's first vertex)
    let mut idx = Index::new(tol);
    for (wi, w) in ways.iter().enumerate() {
        for i in 0..w.nodes.len() - 1 {
            idx.add(grid_of(w.nodes[i]), grid_of(w.nodes[i + 1]), segs.len() as u32);
            segs.push((wi as u32, i as u32));
        }
    }
    // (way, segment, t, node, point) to put in, and (way, end, node, point) to re-point
    let mut inserts: Vec<(usize, usize, f64, i64, [f64; 2])> = Vec::new();
    let mut moves: Vec<(usize, bool, i64, [f64; 2])> = Vec::new();
    for (wi, w) in ways.iter().enumerate() {
        for first in [true, false] {
            let (node, pt) = if first { (w.nodes[0], w.pts[0]) } else { (*w.nodes.last().unwrap(), *w.pts.last().unwrap()) };
            if uses[&node] > 1 {
                continue;
            }
            let mine = only.map(|(root, _)| root[&node]);
            if let Some((_, small)) = only {
                if !small.contains(&mine.unwrap()) {
                    continue;
                }
            }
            let p = grid_of(node);
            let mut best: Option<(f64, f64, u32)> = None;
            let mut seen = std::collections::HashSet::new();
            for &s in idx.near(p) {
                if !seen.insert(s) {
                    continue;
                }
                let (sw, si) = segs[s as usize];
                if sw as usize == wi {
                    continue;
                }
                let o = &ways[sw as usize];
                if let Some((root, _)) = only {
                    if Some(root[&o.nodes[si as usize]]) == mine {
                        continue;
                    }
                }
                let (d, t) = to_segment(p, grid_of(o.nodes[si as usize]), grid_of(o.nodes[si as usize + 1]));
                if d <= tol && best.is_none_or(|b| d < b.0) {
                    best = Some((d, t, s));
                }
            }
            let Some((_, t, s)) = best else { continue };
            let (sw, si) = (segs[s as usize].0 as usize, segs[s as usize].1 as usize);
            let o = &ways[sw];
            let (na, nb) = (o.nodes[si], o.nodes[si + 1]);
            let (pa, pb) = (grid_of(na), grid_of(nb));
            let len = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
            // near a vertex of the other road: that vertex is the junction
            if t * len <= SNAP {
                moves.push((wi, first, na, o.pts[si]));
            } else if (1.0 - t) * len <= SNAP {
                moves.push((wi, first, nb, o.pts[si + 1]));
            } else {
                // the end becomes a vertex of the other road too (its own place is kept)
                inserts.push((sw, si, t, node, pt));
            }
        }
    }
    // later segments first, so that earlier indices stay right
    inserts.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.2.total_cmp(&a.2)).reverse());
    for (wi, si, _, node, pt) in inserts {
        let w = &mut ways[wi];
        if !w.nodes.contains(&node) {
            w.nodes.insert(si + 1, node);
            w.pts.insert(si + 1, pt);
        }
    }
    for (wi, first, node, pt) in moves {
        let w = &mut ways[wi];
        let i = if first { 0 } else { w.nodes.len() - 1 };
        w.nodes[i] = node;
        w.pts[i] = pt;
    }
    ways
}

/// Roads that form a small piece cut off from the rest (a courtyard path, a parking aisle) would catch a start or an end
/// point and leave it nowhere to go: they are left out. Only pieces of fewer than `ISLAND` vertices, and only when
/// there is a big piece at all.
const ISLAND: usize = 40;

fn drop_islands(ways: Vec<Way>) -> Vec<Way> {
    fn find(p: &mut HashMap<i64, i64>, x: i64) -> i64 {
        let q = *p.entry(x).or_insert(x);
        if q == x {
            return x;
        }
        let r = find(p, q);
        p.insert(x, r);
        r
    }
    let mut parent: HashMap<i64, i64> = HashMap::new();
    for w in &ways {
        for n in &w.nodes[1..] {
            let (a, b) = (find(&mut parent, w.nodes[0]), find(&mut parent, *n));
            if a != b {
                parent.insert(b, a);
            }
        }
    }
    let nodes: Vec<i64> = parent.keys().copied().collect();
    let mut size: HashMap<i64, usize> = HashMap::new();
    for n in nodes {
        *size.entry(find(&mut parent, n)).or_default() += 1;
    }
    if size.values().all(|s| *s < ISLAND * 4) {
        return ways;
    }
    ways.into_iter().filter(|w| size[&find(&mut parent, w.nodes[0])] >= ISLAND).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{Layer, Val};
    use std::sync::Arc;

    fn feature(class: &str, sub: &str, line: Vec<[f32; 2]>) -> Feature {
        let p = |k: &str, v: &str| (Arc::from(k), Val::Str(v.into()));
        Feature { id: 0, props: vec![p("class", class), p("subclass", sub)], geom: Geom::Lines(vec![line]) }
    }

    fn tile(features: Vec<Feature>, names: Vec<Feature>) -> VTile {
        VTile { layers: vec![Layer { name: "transportation".into(), extent: 4096.0, features }, Layer { name: "transportation_name".into(), extent: 4096.0, features: names }] }
    }

    #[test]
    fn classes_become_the_routers_words() {
        let t = tile(vec![feature("minor", "residential", vec![[0.0, 0.0], [10.0, 0.0]]), feature("path", "steps", vec![[0.0, 5.0], [10.0, 5.0]]), feature("rail", "", vec![[0.0, 9.0], [9.0, 9.0]]), feature("service", "", vec![[0.0, 7.0], [9.0, 7.0]])], vec![]);
        let w = ways_from(&t, (14, 9000, 5000), "en");
        assert_eq!(w.iter().map(|w| w.tags.highway.as_str()).collect::<Vec<_>>(), ["residential", "steps", "service"]);
        assert!(w[1].tags.steps);
    }

    #[test]
    fn a_road_takes_the_name_of_the_line_along_it() {
        let name = |n: &str, line: Vec<[f32; 2]>| {
            let mut f = feature("minor", "", line);
            f.props.push((Arc::from("name"), Val::Str(n.into())));
            f
        };
        let t = tile(vec![feature("minor", "", vec![[0.0, 0.0], [100.0, 0.0]])], vec![name("Хрещатик", vec![[0.0, 1.0], [100.0, 1.0]])]);
        assert_eq!(ways_from(&t, (14, 9000, 5000), "uk")[0].tags.name, "Хрещатик");
    }

    #[test]
    fn a_side_road_ending_beside_a_through_road_is_joined_to_it() {
        // the through road has no vertex where the side road ends, and the end is 2 units off the line
        let t = tile(vec![feature("minor", "", vec![[0.0, 100.0], [200.0, 100.0]]), feature("minor", "", vec![[100.0, 0.0], [100.0, 98.0]])], vec![]);
        let ways = join(ways_from(&t, (14, 9000, 5000), "en"));
        let (through, side) = (&ways[0], &ways[1]);
        let end = *side.nodes.last().unwrap();
        assert!(through.nodes.contains(&end), "the end of the side road is a vertex of the through road");
        assert_eq!(through.nodes.len(), 3);
    }

    #[test]
    fn a_dead_end_far_from_roads_stays_loose() {
        let t = tile(vec![feature("minor", "", vec![[0.0, 100.0], [200.0, 100.0]]), feature("minor", "", vec![[100.0, 0.0], [100.0, 60.0]])], vec![]);
        let ways = join(ways_from(&t, (14, 9000, 5000), "en"));
        assert_eq!(ways[0].nodes.len(), 2);
    }

    #[test]
    fn the_same_vertex_in_two_tiles_is_one_node() {
        let a = ways_from(&tile(vec![feature("minor", "", vec![[4000.0, 10.0], [4096.0, 10.0]])], vec![]), (14, 9000, 5000), "en");
        let b = ways_from(&tile(vec![feature("minor", "", vec![[0.0, 10.0], [100.0, 10.0]])], vec![]), (14, 9001, 5000), "en");
        assert_eq!(a[0].nodes[1], b[0].nodes[0]);
    }
}

#[cfg(test)]
mod real {
    use super::*;

    /// What the real Kyiv tile gives: ways, shared vertices, loose ends before and after `join`, connected pieces.
    #[test]
    #[ignore]
    fn kyiv_roads_are_connected() {
        let (x, y) = crate::geo::tile_of(crate::geo::to_merc(30.5234, 50.4501), 14);
        let k = (14u8, x, y);
        eprintln!("tile {k:?}");
        let mut ways = Vec::new();
        for dx in 0..2 {
            for dy in 0..2 {
                let kk = (14u8, k.1 + dx, k.2 + dy);
                ways.extend(ways_from(&vector::load(kk, true).unwrap(), kk, "en"));
            }
        }
        let report = |what: &str, ways: &[Way]| {
            let mut uses: HashMap<i64, u32> = HashMap::new();
            for w in ways {
                for n in &w.nodes {
                    *uses.entry(*n).or_default() += 1;
                }
            }
            let ends = ways.iter().flat_map(|w| [w.nodes[0], *w.nodes.last().unwrap()]).filter(|n| uses[n] == 1).count();
            let mut parent: HashMap<i64, i64> = HashMap::new();
            fn find(p: &mut HashMap<i64, i64>, x: i64) -> i64 {
                let q = *p.entry(x).or_insert(x);
                if q == x {
                    return x;
                }
                let r = find(p, q);
                p.insert(x, r);
                r
            }
            for w in ways {
                for n in w.nodes.windows(2) {
                    let (a, b) = (find(&mut parent, n[0]), find(&mut parent, n[1]));
                    parent.insert(a, b);
                }
            }
            let nodes: Vec<i64> = parent.keys().copied().collect();
            let mut sizes: HashMap<i64, u32> = HashMap::new();
            for n in nodes {
                *sizes.entry(find(&mut parent, n)).or_default() += 1;
            }
            let mut s: Vec<u32> = sizes.into_values().collect();
            s.sort_unstable_by(|a, b| b.cmp(a));
            eprintln!("{what}: {} ways, {} nodes, {} loose ends, {} pieces, biggest {:?}", ways.len(), uses.len(), ends, s.len(), &s[..s.len().min(6)]);
        };
        report("before", &ways);
        report("after join", &join(ways));
    }
}
