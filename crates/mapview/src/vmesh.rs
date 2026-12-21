//! The vector map for the card: a vector tile (`vector.rs`) made into triangles (the shapes, by `earcut.rs`) and line
//! segments (roads, rivers, outlines), once, in the tile's own 0..1 coordinates. The card draws them at any zoom and any
//! turn, so nothing is ever stretched or blurred: the width of a road is worked out from the zoom in the shader.
//!
//! Colours are not in the meshes but numbers (`Col`) into a table, so that a new look (light, dark) does not make
//! them again. Which tiles are wanted is told by the frame (`want`); a few threads fetch, decode and tessellate them.

use crate::earcut::earcut;
use crate::style::{class_of, palette, Palette};
use crate::tiles::Key;
use crate::vector::{self, Geom, Layer, VTile};
use bytemuck::{Pod, Zeroable};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The colour numbers (the order of `table`).
#[allow(dead_code)]
pub mod col {
    pub const LAND: u32 = 0;
    pub const WOOD: u32 = 1;
    pub const GRASS: u32 = 2;
    pub const FARM: u32 = 3;
    pub const SAND: u32 = 4;
    pub const ICE: u32 = 5;
    pub const WET: u32 = 6;
    pub const ROCK: u32 = 7;
    pub const RESIDENTIAL: u32 = 8;
    pub const COMMERCIAL: u32 = 9;
    pub const INDUSTRIAL: u32 = 10;
    pub const CIVIC: u32 = 11;
    pub const CEMETERY: u32 = 12;
    pub const PARK: u32 = 13;
    pub const WATER: u32 = 14;
    pub const BUILDING: u32 = 15;
    pub const BUILDING_EDGE: u32 = 16;
    pub const RUNWAY: u32 = 17;
    /// the fill and the casing of a road class are two numbers from here
    pub const ROADS: u32 = 18;
    pub const PATH: u32 = 30;
    pub const RAIL: u32 = 31;
    pub const BOUNDARY: u32 = 32;
    /// a building's shadow (black, the look's own opacity)
    pub const SHADOW: u32 = 33;
    /// the hills' light and dark sides
    pub const LIGHT_SIDE: u32 = 34;
    pub const DARK_SIDE: u32 = 35;
    /// the route's line (the accent) and its outline
    pub const ROUTE: u32 = 36;
    pub const ROUTE_CASING: u32 = 37;
    pub const COUNT: usize = 38;
}

/// How many colours the card's table holds (three blocks of sixteen).
pub const TABLE: usize = 48;

/// The colours of one look, as the card wants them.
pub fn table(dark: bool, accent: [f32; 3]) -> [[[f32; 4]; 16]; 3] {
    let p = palette(dark);
    let mut t = [[0.0f32; 4]; TABLE];
    let mut put = |i: u32, c: [u8; 3], al: f32| t[i as usize] = [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, al];
    put(col::LAND, p.land, 1.0);
    put(col::WOOD, p.wood, 1.0);
    put(col::GRASS, p.grass, 1.0);
    put(col::FARM, p.farm, 1.0);
    put(col::SAND, p.sand, 1.0);
    put(col::ICE, p.ice, 1.0);
    put(col::WET, p.wet, 1.0);
    put(col::ROCK, p.rock, 1.0);
    put(col::RESIDENTIAL, p.residential, 1.0);
    put(col::COMMERCIAL, p.commercial, 1.0);
    put(col::INDUSTRIAL, p.industrial, 1.0);
    put(col::CIVIC, p.civic, 1.0);
    put(col::CEMETERY, p.cemetery, 1.0);
    put(col::PARK, p.park, 1.0);
    put(col::WATER, p.water, 1.0);
    put(col::BUILDING, p.building, 1.0);
    put(col::BUILDING_EDGE, p.building_edge, 1.0);
    put(col::RUNWAY, p.runway, 1.0);
    for (i, c) in [p.motorway, p.trunk, p.primary, p.secondary, p.tertiary, p.minor].iter().enumerate() {
        put(col::ROADS + 2 * i as u32, c[0], 1.0);
        put(col::ROADS + 2 * i as u32 + 1, c[1], 1.0);
    }
    put(col::PATH, p.path, 1.0);
    put(col::RAIL, p.rail, 1.0);
    put(col::BOUNDARY, p.boundary, 1.0);
    put(col::SHADOW, [0, 0, 8], if dark { 0.34 } else { 0.13 });
    put(col::ROUTE, accent.map(|c| (c * 255.0) as u8), 1.0);
    put(col::ROUTE_CASING, if dark { [12, 15, 20] } else { [255, 255, 255] }, 0.92);
    put(col::LIGHT_SIDE, [255, 255, 255], if dark { 0.12 } else { 0.42 });
    put(col::DARK_SIDE, [20, 24, 60], if dark { 0.50 } else { 0.32 });
    let mut out = [[[0.0f32; 4]; 16]; 3];
    for (i, c) in t.iter().enumerate() {
        out[i / 16][i % 16] = *c;
    }
    out
}

/// A corner of a filled triangle: tile position (0..1), colour number, opacity.
pub type FillV = [f32; 4];

/// One stretch of a line, drawn by the card as a capsule (so that joins are round): from `a` to `b` in tile
/// coordinates. `[a.x, a.y, b.x, b.y]`, `[length so far (tile units), colour, metres across, least px across]`,
/// `[casing px (0 = none), dash px, gap px, opacity]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Seg(pub [[f32; 4]; 3]);

#[derive(Default)]
pub struct VMesh {
    pub fills: Vec<FillV>,
    pub segs: Vec<Seg>,
}

impl VMesh {
    pub fn is_empty(&self) -> bool {
        self.fills.is_empty() && self.segs.is_empty()
    }
}

fn fill_ring_set(m: &mut VMesh, rings: &[Vec<[f32; 2]>], extent: f32, colour: u32, alpha: f32) {
    fill_shifted(m, rings, extent, colour, alpha, [0.0, 0.0]);
}

fn fill_shifted(m: &mut VMesh, rings: &[Vec<[f32; 2]>], extent: f32, colour: u32, alpha: f32, shift: [f32; 2]) {
    // an outer ring (wound one way) starts a shape, the rings wound the other way are its holes
    let mut shapes: Vec<(Vec<[f32; 2]>, Vec<Vec<[f32; 2]>>)> = Vec::new();
    for r in rings {
        if r.len() < 4 {
            continue;
        }
        let pts: Vec<[f32; 2]> = r[..r.len() - 1].iter().map(|p| [p[0] / extent + shift[0], p[1] / extent + shift[1]]).collect();
        if vector::ring_area(r) >= 0.0 || shapes.is_empty() {
            shapes.push((pts, Vec::new()));
        } else if let Some(s) = shapes.last_mut() {
            s.1.push(pts);
        }
    }
    for (outer, holes) in shapes {
        let idx = earcut(&outer, &holes);
        let mut all = outer;
        for h in &holes {
            all.extend_from_slice(h);
        }
        for i in idx {
            let p = all[i as usize];
            m.fills.push([p[0], p[1], colour as f32, alpha]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn lines(m: &mut VMesh, ls: &[Vec<[f32; 2]>], extent: f32, colour: u32, metres: f32, min_px: f32, casing: f32, dash: [f32; 2], alpha: f32) {
    for l in ls {
        let mut run = 0.0f32;
        for w in l.windows(2) {
            let (a, b) = ([w[0][0] / extent, w[0][1] / extent], [w[1][0] / extent, w[1][1] / extent]);
            let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            if len <= 0.0 {
                continue;
            }
            m.segs.push(Seg([[a[0], a[1], b[0], b[1]], [run, colour as f32, metres, min_px], [casing, dash[0], dash[1], alpha]]));
            run += len;
        }
    }
}

fn ground_colour(layer: &str, class: &str) -> u32 {
    match layer {
        "landcover" => match class {
            "wood" => col::WOOD,
            "grass" => col::GRASS,
            "farmland" => col::FARM,
            "sand" => col::SAND,
            "ice" => col::ICE,
            "wetland" => col::WET,
            "rock" => col::ROCK,
            _ => col::GRASS,
        },
        "landuse" => match class {
            "residential" | "suburb" | "neighbourhood" | "quarter" => col::RESIDENTIAL,
            "commercial" | "retail" => col::COMMERCIAL,
            "industrial" | "railway" | "garages" => col::INDUSTRIAL,
            "school" | "university" | "college" | "kindergarten" | "hospital" | "stadium" | "pitch" | "playground" => col::CIVIC,
            "cemetery" => col::CEMETERY,
            "park" | "garden" | "recreation_ground" | "dog_park" | "grass" | "village_green" => col::PARK,
            _ => col::RESIDENTIAL,
        },
        "park" => col::PARK,
        _ => col::WATER,
    }
}

/// A tile's meshes, in drawing order: the land under everything, the shapes, then the lines.
pub fn build(v: &VTile, key: Key) -> VMesh {
    let mut m = VMesh::default();
    let pal = palette(false);
    // the land: the whole tile, so that a finer tile hides the coarser one it stands on
    for p in [[-0.01f32, -0.01], [1.01, -0.01], [-0.01, 1.01], [-0.01, 1.01], [1.01, -0.01], [1.01, 1.01]] {
        m.fills.push([p[0], p[1], col::LAND as f32, 1.0]);
    }
    for name in ["landcover", "landuse", "park", "water"] {
        let Some(l) = v.layer(name) else { continue };
        for f in &l.features {
            let Geom::Polys(rings) = &f.geom else { continue };
            fill_ring_set(&mut m, rings, l.extent, ground_colour(name, f.str("class")), 1.0);
        }
    }
    if let Some(l) = v.layer("waterway") {
        for f in &l.features {
            let Geom::Lines(ls) = &f.geom else { continue };
            let metres = match f.str("class") {
                "river" => 14.0,
                "canal" => 8.0,
                "stream" => 2.5,
                _ => 2.0,
            };
            lines(&mut m, ls, l.extent, col::WATER, metres, 0.8, 0.0, [0.0, 0.0], 1.0);
        }
    }
    if let Some(l) = v.layer("aeroway") {
        for f in &l.features {
            match &f.geom {
                Geom::Polys(rings) => fill_ring_set(&mut m, rings, l.extent, col::RUNWAY, 1.0),
                Geom::Lines(ls) => lines(&mut m, ls, l.extent, col::RUNWAY, if f.str("class") == "runway" { 45.0 } else { 18.0 }, 1.0, 0.0, [0.0, 0.0], 1.0),
                _ => {}
            }
        }
    }
    if let Some(l) = v.layer("building") {
        // a shadow falls to the south-east, as long as the building is tall (the sun is in the north-west)
        let width_m = 40_075_016.0 * crate::geo::tile_lat(key).cos() / (1u64 << key.0) as f64;
        for f in &l.features {
            let Geom::Polys(rings) = &f.geom else { continue };
            let h = f.num("render_height").unwrap_or(8.0).clamp(3.0, 60.0);
            let d = (h * 0.28 / width_m) as f32;
            fill_shifted(&mut m, rings, l.extent, col::SHADOW, 1.0, [d * 0.8, d * 0.6]);
        }
        for f in &l.features {
            let Geom::Polys(rings) = &f.geom else { continue };
            fill_ring_set(&mut m, rings, l.extent, col::BUILDING, 1.0);
        }
        for f in &l.features {
            let Geom::Polys(rings) = &f.geom else { continue };
            lines(&mut m, rings, l.extent, col::BUILDING_EDGE, 0.0, 0.7, 0.0, [0.0, 0.0], 1.0);
        }
    }
    if let Some(l) = v.layer("transportation") {
        roads(&mut m, l, &pal);
    }
    if let Some(l) = v.layer("boundary") {
        for f in &l.features {
            let Geom::Lines(ls) = &f.geom else { continue };
            if f.num("admin_level").unwrap_or(9.0) > 4.0 || f.num("maritime") == Some(1.0) {
                continue;
            }
            lines(&mut m, ls, l.extent, col::BOUNDARY, 0.0, 1.1, 0.0, [5.5, 3.3], 0.59);
        }
    }
    m
}

fn colour_index(class: &str) -> Option<u32> {
    Some(match class {
        "motorway" => 0,
        "trunk" => 1,
        "primary" => 2,
        "secondary" => 3,
        "tertiary" => 4,
        "minor" | "busway" | "raceway" | "service" | "track" => 5,
        _ => return None,
    })
}

fn roads(m: &mut VMesh, l: &Layer, pal: &Palette) {
    let mut list: Vec<(u8, u8, &vector::Feature, crate::style::Class)> = Vec::new();
    for f in &l.features {
        if !matches!(f.geom, Geom::Lines(_)) {
            continue;
        }
        let Some(class) = class_of(f, pal) else { continue };
        let level = match f.str("brunnel") {
            "tunnel" => 0,
            "bridge" => 2,
            _ => 1,
        };
        if level == 0 && class.colours.is_none() {
            continue;
        }
        list.push((level, class.rank, f, class));
    }
    list.sort_by_key(|r| (r.0, r.1));
    for level in 0..3u8 {
        let group: Vec<_> = list.iter().filter(|r| r.0 == level).collect();
        let tunnel = level == 0;
        for pass in 0..2 {
            for (_, _, f, class) in &group {
                let Geom::Lines(ls) = &f.geom else { continue };
                let (metres, min) = (class.metres as f32, class.min);
                match (class.colours, colour_index(f.str("class"))) {
                    (Some(_), Some(ci)) => {
                        let fill = col::ROADS + 2 * ci;
                        if pass == 0 {
                            // a narrow road has no outline: the card leaves it out when it is under 2 px
                            let casing = if level == 2 { 3.0 } else { 1.9 };
                            lines(m, ls, l.extent, fill + 1, metres, min, casing, [0.0, 0.0], if tunnel { 0.43 } else { 1.0 });
                        } else {
                            lines(m, ls, l.extent, fill, metres, min, 0.0, [0.0, 0.0], if tunnel { 0.59 } else { 1.0 });
                        }
                    }
                    _ if pass == 1 => match class.rank {
                        2 => lines(m, ls, l.extent, col::PATH, metres, min, 0.0, [2.5, 2.0], 0.67),
                        1 => {
                            lines(m, ls, l.extent, col::RAIL, metres * 0.5, min * 0.5, 0.0, [0.0, 0.0], 0.7);
                            lines(m, ls, l.extent, col::RAIL, metres, min, 0.0, [5.0, 4.0], 1.0);
                        }
                        _ => lines(m, ls, l.extent, col::WATER, metres, min, 0.0, [4.0, 3.0], 1.0),
                    },
                    _ => {}
                }
            }
        }
    }
}

/// The hills of a tile as light and shade: a grid of corners, each lit or shaded as the ground slopes towards the sun
/// (the north-west, as the shadows of the buildings), drawn over the map with the strength of the look. Nothing where the
/// ground is flat.
pub fn shade(key: Key, heights: &crate::terrain::Heights) -> VMesh {
    const N: usize = 24;
    let n = (1u64 << key.0) as f64;
    let width_m = 40_075_016.0 * crate::geo::tile_lat(key).cos() / n;
    let cell_m = (width_m / N as f64) as f32;
    // heights from tiles of about this detail (a coarse view reads coarse tiles: no noise)
    let max_z = key.0.min(crate::terrain::DEM_ZOOM);
    let h_at = |i: i32, j: i32| -> f32 {
        let m = [(key.1 as f64 + i as f64 / N as f64) / n, (key.2 as f64 + j as f64 / N as f64) / n];
        heights.at_zoom(m, max_z)
    };
    let l = [-0.5f32, -0.5, 0.72];
    let ll = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    let l = [l[0] / ll, l[1] / ll, l[2] / ll];
    // the gain: a slope of 1 in 5 is already a clear light and shade
    let mut s = [[0.0f32; N + 1]; N + 1];
    let mut any = false;
    for j in 0..=N {
        for i in 0..=N {
            let (ii, jj) = (i as i32, j as i32);
            let dzdx = (h_at(ii + 1, jj) - h_at(ii - 1, jj)) / (2.0 * cell_m);
            let dzdy = (h_at(ii, jj + 1) - h_at(ii, jj - 1)) / (2.0 * cell_m);
            let nl = (-dzdx * l[0] - dzdy * l[1] + l[2]) / (dzdx * dzdx + dzdy * dzdy + 1.0).sqrt();
            let v = ((nl - l[2]) * 5.5).clamp(-1.0, 1.0);
            s[j][i] = v;
            any |= v.abs() > 0.02;
        }
    }
    let mut m = VMesh::default();
    if !any {
        return m;
    }
    let corner = |i: usize, j: usize| -> FillV {
        let v = s[j][i];
        [i as f32 / N as f32, j as f32 / N as f32, if v >= 0.0 { col::LIGHT_SIDE } else { col::DARK_SIDE } as f32, v.abs()]
    };
    for j in 0..N {
        for i in 0..N {
            let (a, b, c, d) = (corner(i, j), corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1));
            if [a, b, c, d].iter().all(|p| p[3] < 0.01) {
                continue;
            }
            m.fills.extend_from_slice(&[a, b, c, c, b, d]);
        }
    }
    m
}

// ------------------------------------------------------------------------------------------------ the tiles at hand

struct Entry {
    mesh: Arc<VMesh>,
    used: u64,
}

#[derive(Default)]
struct State {
    meshes: HashMap<Key, Entry>,
    queue: VecDeque<Key>,
    wanted: HashSet<Key>,
    busy: HashSet<Key>,
    failed: HashMap<Key, Instant>,
    clock: u64,
    started: bool,
    quit: bool,
    waker: Option<chebrium::app::Waker>,
}

struct Shared {
    s: Mutex<State>,
    cv: Condvar,
}

static SHARED: std::sync::OnceLock<Arc<Shared>> = std::sync::OnceLock::new();
/// bumped whenever a tile arrives
static VERSION: AtomicU64 = AtomicU64::new(0);
const CAP: usize = 320;
const WORKERS: usize = 6;

fn shared() -> &'static Arc<Shared> {
    SHARED.get_or_init(|| Arc::new(Shared { s: Mutex::new(State::default()), cv: Condvar::new() }))
}

pub fn version() -> u64 {
    VERSION.load(Ordering::Relaxed)
}

pub fn set_waker(w: chebrium::app::Waker) {
    shared().s.lock().unwrap().waker = Some(w);
}

/// A tile's mesh, if it is here.
pub fn get(k: Key) -> Option<Arc<VMesh>> {
    let mut s = shared().s.lock().unwrap();
    s.clock += 1;
    let c = s.clock;
    s.meshes.get_mut(&k).map(|e| {
        e.used = c;
        e.mesh.clone()
    })
}

/// The tiles the screen needs, nearest the middle first: what is not here is fetched (what was asked before and not
/// started is forgotten).
pub fn want(keys: &[Key]) {
    let sh = shared().clone();
    let mut s = sh.s.lock().unwrap();
    let now = Instant::now();
    s.failed.retain(|_, t| now.duration_since(*t) < Duration::from_secs(30));
    s.wanted = keys.iter().copied().collect();
    let missing: VecDeque<Key> = keys.iter().copied().filter(|k| !s.meshes.contains_key(k) && !s.busy.contains(k) && !s.failed.contains_key(k)).collect();
    s.queue = missing;
    let start = !s.started;
    s.started = true;
    drop(s);
    if start {
        for i in 0..WORKERS {
            let sh = sh.clone();
            let _ = std::thread::Builder::new().name(format!("maps-vector-{i}")).spawn(move || worker(sh));
        }
    }
    sh.cv.notify_all();
}

fn worker(sh: Arc<Shared>) {
    loop {
        let k = {
            let mut s = sh.s.lock().unwrap();
            loop {
                if s.quit {
                    return;
                }
                if let Some(k) = s.queue.pop_front() {
                    if s.wanted.contains(&k) && !s.meshes.contains_key(&k) {
                        s.busy.insert(k);
                        break k;
                    }
                    continue;
                }
                s = sh.cv.wait(s).unwrap();
            }
        };
        let made = vector::load(k, true).map(|v| Arc::new(build(&v, k)));
        let mut s = sh.s.lock().unwrap();
        s.busy.remove(&k);
        match made {
            Ok(mesh) => {
                s.clock += 1;
                let c = s.clock;
                s.meshes.insert(k, Entry { mesh, used: c });
                if s.meshes.len() > CAP {
                    let mut by_age: Vec<(u64, Key)> = s.meshes.iter().map(|(k, e)| (e.used, *k)).collect();
                    by_age.sort_unstable();
                    let extra = s.meshes.len() - CAP;
                    for (_, k) in by_age.into_iter().take(extra) {
                        s.meshes.remove(&k);
                    }
                }
                VERSION.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                s.failed.insert(k, Instant::now());
            }
        }
        let w = s.waker.clone();
        drop(s);
        if let Some(w) = w {
            w.wake();
        }
    }
}

#[doc(hidden)]
pub fn insert_for_test(k: Key, m: VMesh) {
    let mut s = shared().s.lock().unwrap();
    s.meshes.insert(k, Entry { mesh: Arc::new(m), used: 0 });
    VERSION.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{Feature, Val};

    fn feat(props: &[(&str, &str)], geom: Geom) -> Feature {
        Feature { id: 0, props: props.iter().map(|(k, v)| (Arc::from(*k), Val::Str((*v).into()))).collect(), geom }
    }

    #[test]
    fn a_park_with_a_pond_and_a_road_become_triangles_and_segments() {
        let outer = vec![[0.0, 0.0], [2000.0, 0.0], [2000.0, 2000.0], [0.0, 2000.0], [0.0, 0.0]];
        // wound the other way: a hole
        let pond = vec![[500.0, 500.0], [500.0, 1000.0], [1000.0, 1000.0], [1000.0, 500.0], [500.0, 500.0]];
        assert!(vector::ring_area(&outer) > 0.0 && vector::ring_area(&pond) < 0.0, "{} {}", vector::ring_area(&outer), vector::ring_area(&pond));
        let v = VTile {
            layers: vec![
                Layer { name: "park".into(), extent: 4096.0, features: vec![feat(&[], Geom::Polys(vec![outer, pond]))] },
                Layer {
                    name: "transportation".into(),
                    extent: 4096.0,
                    features: vec![feat(&[("class", "primary")], Geom::Lines(vec![vec![[0.0, 100.0], [1000.0, 100.0], [2000.0, 600.0]]]))],
                },
            ],
        };
        let m = build(&v, (14, 9000, 5000));
        // the land (2 triangles) + the park with a hole (a ring of triangles)
        assert!(m.fills.len() > 6 + 3 * 6, "{}", m.fills.len());
        assert_eq!(m.fills.len() % 3, 0);
        // a road of two stretches: its casing and its fill
        assert_eq!(m.segs.len(), 4);
        assert!(m.segs.iter().all(|s| s.0[0].iter().all(|c| c.is_finite())));
        // the area filled is the land + the park minus the pond (in tile units)
        let area: f32 = m.fills[6..].chunks(3).map(|t| ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() / 2.0).sum();
        let want = (2000.0f32 * 2000.0 - 500.0 * 500.0) / (4096.0 * 4096.0);
        assert!((area - want).abs() < want * 0.01, "{area} vs {want}");
    }

    #[test]
    fn the_colour_table_holds_every_colour_number() {
        let t = table(true, [0.2, 0.5, 0.9]);
        assert!(t[0][0][3] > 0.0 && t[2][0][3] > 0.0);
        assert_ne!(table(false, [0.2, 0.5, 0.9])[0][col::WATER as usize], t[0][col::WATER as usize]);
        assert!(col::COUNT <= TABLE);
    }
}
