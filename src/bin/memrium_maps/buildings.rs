//! Buildings for the 3D view: OpenStreetMap ways (and multipolygon relations) tagged `building` / `building:part`,
//! read from the Overpass API one map tile (zoom 15) at a time, kept on disk, turned into prisms with a height.
//!
//! Overpass is used gently: one request at a time, only for the few tiles around the middle of a close view, only
//! once the view has rested, with a back-off when the server says it is busy, and every answer cached on disk for 30
//! days (`~/.cache/memrium/maps/buildings/15/x/y.json`).

use crate::{geo, net};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// the zoom of the tiles buildings are asked for by
pub const DATA_ZOOM: u8 = 15;
/// buildings are asked for from this zoom on
pub const FETCH_ZOOM: f64 = 15.0;
/// at most this many data tiles around the middle of the view
pub const MAX_TILES: usize = 6;
const KEEP_TILES: usize = 36;
const FRESH: Duration = Duration::from_secs(30 * 24 * 3600);
const OVERPASS: &str = "https://overpass-api.de/api/interpreter";
pub const LEVEL_M: f32 = 3.2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub name: String,
    pub address: String,
    /// the value of `building` (house, apartments, yes ...)
    pub kind: String,
    pub levels: Option<f32>,
    /// the height as tagged (None: guessed)
    pub height_tag: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub id: u64,
    /// the outline in the Mercator square, without the repeated first point, clockwise on the screen (y down)
    pub ring: Vec<[f64; 2]>,
    /// the roof (and floor) as triangles of `ring` indices
    pub tris: Vec<[u32; 3]>,
    /// metres above the ground: top and bottom
    pub height: f32,
    pub min: f32,
    pub part: bool,
    pub info: Info,
    /// [x0, y0, x1, y1] in the Mercator square
    pub bbox: [f64; 4],
    /// how much each wall faces the sun, 0..1 (edge i goes from point i to i + 1)
    pub light: Vec<f32>,
    /// a small per-building tone variation, -1..1
    pub tone: f32,
    /// roof shape and colours as tagged
    pub looks: crate::osm::Looks,
    /// a small number of its own for the card (hover and pick colours on the GPU), unique in the program
    pub pid: u32,
}

/// What one data tile brings: buildings whose middle is in it, and the power lines and bridges that cross it (whole:
/// the same line comes with every tile it crosses, so they are told apart by `id`).
#[derive(Default)]
pub struct TileData {
    pub buildings: Vec<Building>,
    pub lines: Vec<crate::osm::PowerLine>,
    pub bridges: Vec<crate::osm::Bridge>,
}

static NEXT_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// Direction towards the sun on the ground (x east, y south): from the south-west, as on an afternoon.
pub const SUN: [f64; 2] = [-0.6, 0.8];

/// A number at the start of a tag value: "12", "12.5 m", "3;4" (the first), "40'" (feet).
pub fn parse_number(s: &str) -> Option<f32> {
    let s = s.trim().split(';').next()?.trim().replace(',', ".");
    let end = s.char_indices().find(|(_, c)| !(c.is_ascii_digit() || *c == '.' || *c == '-')).map(|(i, _)| i).unwrap_or(s.len());
    let v: f32 = s[..end].parse().ok()?;
    let rest = s[end..].trim();
    let v = if rest.starts_with('\'') || rest.starts_with("ft") { v * 0.3048 } else { v };
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// (top, bottom, levels, tagged height) from a way's tags.
pub fn heights(tags: &serde_json::Map<String, Value>) -> (f32, f32, Option<f32>, Option<f32>) {
    let get = |k: &str| tags.get(k).and_then(|v| v.as_str()).and_then(parse_number);
    let levels = get("building:levels");
    let tagged = get("height");
    let roof_levels = get("roof:levels").unwrap_or(0.0);
    let kind = tags.get("building").or_else(|| tags.get("building:part")).and_then(|v| v.as_str()).unwrap_or("yes");
    let guess = match kind {
        "garage" | "garages" | "shed" | "hut" | "kiosk" | "carport" | "roof" | "service" | "toilets" => 3.0,
        "house" | "detached" | "bungalow" | "semidetached_house" | "farm_auxiliary" | "cabin" => 6.5,
        "church" | "cathedral" => 18.0,
        _ => 9.0,
    };
    let top = tagged.or(levels.map(|l| (l + roof_levels * 0.5) * LEVEL_M)).unwrap_or(guess).clamp(1.0, 900.0);
    let min = get("min_height").or(get("building:min_level").map(|l| l * LEVEL_M)).unwrap_or(0.0).clamp(0.0, top - 0.5);
    (top, min, levels, tagged)
}

fn info_of(tags: &serde_json::Map<String, Value>, levels: Option<f32>, height_tag: Option<f32>) -> Info {
    let s = |k: &str| tags.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let name = [s("name:en"), s("name"), s("addr:housename")].into_iter().find(|v| !v.is_empty()).unwrap_or_default();
    let street = s("addr:street");
    let num = s("addr:housenumber");
    let address = match (street.is_empty(), num.is_empty()) {
        (false, false) => format!("{street} {num}"),
        (false, true) => street,
        (true, false) => num,
        _ => String::new(),
    };
    let kind = tags.get("building").or_else(|| tags.get("building:part")).and_then(|v| v.as_str()).unwrap_or("yes").to_string();
    Info { name, address, kind, levels, height_tag }
}

/// Signed area of a ring (positive = clockwise on a y-down screen).
pub fn area(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    (0..n).map(|i| {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        a[0] * b[1] - b[0] * a[1]
    })
    .sum::<f64>()
        / 2.0
}

/// Ear clipping for a simple polygon (either orientation). Falls back to a fan for rings it cannot cut.
pub fn triangulate(ring: &[[f64; 2]]) -> Vec<[u32; 3]> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let sign = if area(ring) >= 0.0 { 1.0 } else { -1.0 };
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * sign;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut cut = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (ring[ia], ring[ib], ring[ic]);
            if cross(a, b, c) <= 0.0 {
                continue; // a reflex corner
            }
            // no other corner inside the ear, nor on its edges (a reflex corner touching the cut)
            let inside = idx.iter().any(|&j| {
                let p = ring[j];
                if j == ia || j == ib || j == ic || p == a || p == b || p == c {
                    return false;
                }
                cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
            });
            if inside {
                continue;
            }
            out.push([ia as u32, ib as u32, ic as u32]);
            idx.remove(i);
            cut = true;
            break;
        }
        if !cut {
            break;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0] as u32, idx[1] as u32, idx[2] as u32]);
    } else if idx.len() > 3 {
        // a self-touching ring: fan what is left so the roof is at least closed
        for i in 1..idx.len() - 1 {
            out.push([idx[0] as u32, idx[i] as u32, idx[i + 1] as u32]);
        }
    }
    out
}

/// Is `p` inside the ring (even-odd)?
pub fn contains(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    let n = ring.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A building from an outline in degrees (lon, lat), closed or not.
pub fn make(id: u64, lonlat: &[(f64, f64)], tags: &serde_json::Map<String, Value>) -> Option<Building> {
    let mut ring: Vec<[f64; 2]> = lonlat.iter().map(|&(lon, lat)| geo::to_merc(lon, lat)).collect();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring.dedup();
    if ring.len() < 3 {
        return None;
    }
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    if area(&ring).abs() < 1e-18 {
        return None;
    }
    let (height, min, levels, tagged) = heights(tags);
    let part = tags.contains_key("building:part") && !tags.contains_key("building");
    let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in &ring {
        bbox = [bbox[0].min(p[0]), bbox[1].min(p[1]), bbox[2].max(p[0]), bbox[3].max(p[1])];
    }
    let n = ring.len();
    let light = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dy * dy).sqrt().max(1e-30);
            // outward normal of a clockwise (y-down) ring
            let (nx, ny) = (dy / l, -dx / l);
            (nx * SUN[0] + ny * SUN[1]).max(0.0) as f32
        })
        .collect();
    let tris = triangulate(&ring);
    let tone = ((crate::tiles::hash(id as i64, 7) % 1000) as f32 / 500.0) - 1.0;
    let pid = NEXT_PID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Some(Building { id, ring, tris, height, min, part, info: info_of(tags, levels, tagged), bbox, light, tone, looks: crate::osm::looks_of(tags), pid })
}

/// The buildings of an Overpass answer (`out geom`), with outlines that have parts drawn by their parts only.
#[cfg(test)]
pub fn parse_overpass(json: &str) -> Result<Vec<Building>, String> {
    parse_tile(json).map(|d| d.buildings)
}

/// Everything in an Overpass answer: buildings, power lines, bridges.
pub fn parse_tile(json: &str) -> Result<TileData, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("bad Overpass answer: {e}"))?;
    let elements = v.get("elements").and_then(|e| e.as_array()).ok_or("no elements in the Overpass answer")?;
    let empty = serde_json::Map::new();
    let mut out = Vec::new();
    let (mut lines, mut bridges) = (Vec::new(), Vec::new());
    let points = |g: &Value| -> Vec<(f64, f64)> { g.as_array().map(|a| a.iter().filter_map(|p| Some((p.get("lon")?.as_f64()?, p.get("lat")?.as_f64()?))).collect()).unwrap_or_default() };
    for el in elements {
        let tags = el.get("tags").and_then(|t| t.as_object()).unwrap_or(&empty);
        let id = el.get("id").and_then(|i| i.as_u64()).unwrap_or(0);
        match el.get("type").and_then(|t| t.as_str()) {
            Some("way") if tags.contains_key("building") || tags.contains_key("building:part") => {
                if let Some(b) = el.get("geometry").map(points).and_then(|p| make(id, &p, tags)) {
                    out.push(b);
                }
            }
            Some("way") => match el.get("geometry").map(points).and_then(|p| crate::osm::extra_of(id, &p, tags)) {
                Some(crate::osm::Extra::Power(l)) => lines.push(l),
                Some(crate::osm::Extra::Bridge(b)) => bridges.push(b),
                None => {}
            },
            Some("relation") => {
                // each closed outer ring on its own (holes are left out: the roof covers the courtyard)
                for (i, m) in el.get("members").and_then(|m| m.as_array()).into_iter().flatten().enumerate() {
                    if m.get("role").and_then(|r| r.as_str()) != Some("outer") {
                        continue;
                    }
                    let p = m.get("geometry").map(points).unwrap_or_default();
                    if p.len() > 3 && p.first() == p.last() {
                        if let Some(b) = make((1 << 60) | (id << 8) | i as u64 & 255, &p, tags) {
                            out.push(b);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(TileData { buildings: drop_outlines_with_parts(out), lines, bridges })
}

/// An outline (`building`) with `building:part`s inside is shown by its parts (which carry the shape), not over them.
fn drop_outlines_with_parts(all: Vec<Building>) -> Vec<Building> {
    let parts: Vec<[f64; 2]> = all.iter().filter(|b| b.part).map(|b| centroid(&b.ring)).collect();
    if parts.is_empty() {
        return all;
    }
    all.into_iter()
        .filter(|b| {
            b.part || !parts.iter().any(|p| p[0] >= b.bbox[0] && p[0] <= b.bbox[2] && p[1] >= b.bbox[1] && p[1] <= b.bbox[3] && contains(&b.ring, *p))
        })
        .collect()
}

pub fn centroid(ring: &[[f64; 2]]) -> [f64; 2] {
    let n = ring.len().max(1) as f64;
    let s = ring.iter().fold([0.0, 0.0], |a, p| [a[0] + p[0], a[1] + p[1]]);
    [s[0] / n, s[1] / n]
}

/// The Overpass query for one tile.
pub fn query(z: u8, x: u32, y: u32) -> String {
    let (s, w, n, e) = geo::tile_bbox(z, x, y);
    let bb = format!("{s:.6},{w:.6},{n:.6},{e:.6}");
    format!(
        "[out:json][timeout:60];(way[\"building\"]({bb});way[\"building:part\"]({bb});relation[\"building\"][\"type\"=\"multipolygon\"]({bb});\
         way[\"power\"~\"^(line|minor_line)$\"]({bb});way[\"bridge\"][\"bridge\"!=\"no\"][\"highway\"]({bb});way[\"bridge\"][\"bridge\"!=\"no\"][\"railway\"]({bb}););out geom qt;"
    )
}

// ------------------------------------------------------------------------------------------------- the store

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Overpass,
    Fake,
}

pub type TileKey = (u32, u32);

enum Reply {
    Ok(TileKey, TileData),
    Err(TileKey, net::NetError),
}

pub struct Store {
    pub source: Source,
    /// buildings by data tile: each building belongs to the tile its middle is in (no doubles at the borders)
    tiles: HashMap<TileKey, Arc<TileData>>,
    asked: Option<TileKey>,
    failed: HashMap<TileKey, Instant>,
    backoff_until: Option<Instant>,
    tx: Sender<TileKey>,
    rx: Receiver<Reply>,
    reply_tx: Sender<Reply>,
    waker: Arc<Mutex<Option<chebrium::app::Waker>>>,
    started: bool,
    pub sync: bool,
    /// bumped when the set of buildings changed
    pub version: u64,
    pub last_error: Option<String>,
    worker_rx: Option<Receiver<TileKey>>,
}

impl Store {
    pub fn new(source: Source) -> Store {
        let (tx, worker_rx) = channel();
        let (reply_tx, rx) = channel();
        Store {
            source,
            tiles: HashMap::new(),
            asked: None,
            failed: HashMap::new(),
            backoff_until: None,
            tx,
            rx,
            reply_tx,
            waker: Arc::new(Mutex::new(None)),
            started: false,
            sync: false,
            version: 0,
            last_error: None,
            worker_rx: Some(worker_rx),
        }
    }

    pub fn set_waker(&mut self, w: chebrium::app::Waker) {
        *self.waker.lock().unwrap() = Some(w);
    }

    pub fn busy(&self) -> bool {
        self.asked.is_some()
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Arc<TileData>> {
        self.tiles.values()
    }

    pub fn tiles_keyed(&self) -> impl Iterator<Item = (&TileKey, &Arc<TileData>)> {
        self.tiles.iter()
    }

    /// Every loaded building.
    pub fn buildings(&self) -> impl Iterator<Item = &Building> {
        self.tiles.values().flat_map(|t| t.buildings.iter())
    }

    pub fn has(&self, k: TileKey) -> bool {
        self.tiles.contains_key(&k)
    }

    pub fn count(&self) -> usize {
        self.tiles.values().map(|t| t.buildings.len()).sum()
    }

    /// Put buildings in by hand (tests, demos).
    pub fn insert(&mut self, k: TileKey, b: Vec<Building>) {
        self.insert_data(k, TileData { buildings: b, ..TileData::default() });
    }

    pub fn insert_data(&mut self, k: TileKey, d: TileData) {
        self.tiles.insert(k, Arc::new(d));
        self.version += 1;
    }

    /// Take the worker's answers. True when buildings arrived.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok(r) = self.rx.try_recv() {
            match r {
                Reply::Ok(k, b) => {
                    self.tiles.insert(k, Arc::new(b));
                    self.last_error = None;
                    any = true;
                    if self.asked == Some(k) {
                        self.asked = None;
                    }
                }
                Reply::Err(k, e) => {
                    if e.busy {
                        self.backoff_until = Some(Instant::now() + Duration::from_secs(60));
                    }
                    self.failed.insert(k, Instant::now());
                    self.last_error = Some(e.msg);
                    if self.asked == Some(k) {
                        self.asked = None;
                    }
                }
            }
        }
        if any {
            self.version += 1;
        }
        any
    }

    /// The tiles a view at rest wants, nearest first: ask for the first missing one (one request at a time). Tiles
    /// far from `keep_near` are let go when there are too many.
    pub fn want(&mut self, keys: &[TileKey], keep_near: TileKey) {
        if self.tiles.len() > KEEP_TILES {
            let mut by_far: Vec<(i64, TileKey)> = self.tiles.keys().map(|k| (-((k.0 as i64 - keep_near.0 as i64).pow(2) + (k.1 as i64 - keep_near.1 as i64).pow(2)), *k)).collect();
            by_far.sort_unstable();
            for (_, k) in by_far.into_iter().take(self.tiles.len() - KEEP_TILES) {
                self.tiles.remove(&k);
                self.version += 1;
            }
        }
        if self.asked.is_some() || self.backoff_until.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.failed.retain(|_, t| t.elapsed() < Duration::from_secs(120));
        let Some(&k) = keys.iter().find(|k| !self.tiles.contains_key(k) && !self.failed.contains_key(k)) else { return };
        if self.sync {
            match load(self.source, k) {
                Ok(b) => self.insert_data(k, b),
                Err(e) => {
                    self.failed.insert(k, Instant::now());
                    self.last_error = Some(e.msg);
                }
            }
            return;
        }
        self.start();
        self.asked = Some(k);
        let _ = self.tx.send(k);
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let Some(rx) = self.worker_rx.take() else { return };
        let (tx, waker, source) = (self.reply_tx.clone(), self.waker.clone(), self.source);
        std::thread::Builder::new()
            .name("maps-overpass".into())
            .spawn(move || {
                for k in rx {
                    let reply = match load(source, k) {
                        Ok(b) => Reply::Ok(k, b),
                        Err(e) => Reply::Err(k, e),
                    };
                    let _ = tx.send(reply);
                    if let Some(w) = waker.lock().unwrap().as_ref() {
                        w.wake();
                    }
                }
            })
            .ok();
    }
}

pub fn cache_path(k: TileKey) -> PathBuf {
    // (`osm3d`: buildings with power lines and bridges; the older `buildings` folder had buildings only)
    net::cache_root().join("osm3d").join(DATA_ZOOM.to_string()).join(k.0.to_string()).join(format!("{}.json", k.1))
}

/// The buildings whose middle lies in tile `k`: from the disk cache, or from Overpass.
fn load(source: Source, k: TileKey) -> Result<TileData, net::NetError> {
    let all = match source {
        Source::Fake => fake_data(k),
        Source::Overpass => {
            let path = cache_path(k);
            let cached = net::age(&path).filter(|a| *a < FRESH).and_then(|_| std::fs::read_to_string(&path).ok());
            let text = match cached {
                Some(t) => t,
                None => {
                    let body = net::fetch(OVERPASS, Some(("data", &query(DATA_ZOOM, k.0, k.1))), Duration::from_secs(60))?;
                    let text = String::from_utf8_lossy(&body).to_string();
                    // only a real answer is kept
                    parse_tile(&text).map_err(|e| net::NetError { msg: e, busy: false })?;
                    let _ = net::write_atomic(&path, text.as_bytes());
                    text
                }
            };
            parse_tile(&text).map_err(|e| net::NetError { msg: e, busy: false })?
        }
    };
    let r = geo::tile_rect(DATA_ZOOM, k.0, k.1);
    let TileData { buildings, lines, bridges } = all;
    let buildings = buildings
        .into_iter()
        .filter(|b| {
            let c = centroid(&b.ring);
            c[0] >= r[0] && c[0] < r[2] && c[1] >= r[1] && c[1] < r[3]
        })
        .collect();
    Ok(TileData { buildings, lines, bridges })
}

/// The made-up city of a data tile: its houses, a power line along the tile's middle and bridges where the streets
/// cross the made-up river.
pub fn fake_data(k: TileKey) -> TileData {
    use crate::osm::{Bridge, BridgeKind, PowerKind, PowerLine};
    use crate::tiles::{fake_river, FAKE_BLOCK};
    let r = geo::tile_rect(DATA_ZOOM, k.0, k.1);
    let buildings = fake_buildings(k);
    // one line of towers along each fourth block row, crossing the whole tile (and its neighbours: same id)
    let mut lines = Vec::new();
    let row = ((r[1] / FAKE_BLOCK / 4.0).floor() * 4.0 + 2.0) * FAKE_BLOCK + 0.5 * FAKE_BLOCK;
    if row >= r[1] && row < r[3] {
        let pts: Vec<[f64; 2]> = (0..=8).map(|i| [r[0] + (r[2] - r[0]) * i as f64 / 8.0, row + (i as f64 * 1.7).sin() * 0.1 * FAKE_BLOCK]).collect();
        lines.push(PowerLine { id: 9_000_000 + (row / FAKE_BLOCK) as u64, pts, kind: PowerKind::Line, height: 34.0, cables: 6 });
    }
    // a bridge on every street (block edge) over the river
    let mut bridges = Vec::new();
    let (bx0, bx1) = ((r[0] / FAKE_BLOCK).ceil() as i64, (r[2] / FAKE_BLOCK).floor() as i64);
    for bx in bx0..=bx1 {
        let mx = bx as f64 * FAKE_BLOCK;
        // walk down the street through the tile: where the river begins and ends
        let steps = 400;
        let mut inside: Option<f64> = None;
        for j in 0..=steps {
            let my = r[1] + (r[3] - r[1]) * j as f64 / steps as f64;
            let wet = fake_river(mx, my);
            match (wet, inside) {
                (true, None) => inside = Some(my),
                (false, Some(y0)) => {
                    let pad = 0.12 * FAKE_BLOCK;
                    bridges.push(Bridge { id: 8_000_000 + (bx as u64) * 1000 + (y0 / FAKE_BLOCK) as u64, pts: vec![[mx, y0 - pad], [mx, my + pad]], kind: BridgeKind::Road, width: 14.0, layer: 1 });
                    inside = None;
                }
                _ => {}
            }
        }
    }
    TileData { buildings, lines, bridges }
}

/// Made-up houses for a data tile (tests and demos): the footprints `tiles::fake_tile` draws, stood up with a few
/// levels each (a tower now and then), some with a name.
pub fn fake_buildings(k: TileKey) -> Vec<Building> {
    use crate::tiles::{fake_houses, FAKE_BLOCK};
    let block = FAKE_BLOCK;
    let r = geo::tile_rect(DATA_ZOOM, k.0, k.1);
    let mut out = Vec::new();
    let (bx0, by0) = ((r[0] / block).floor() as i64, (r[1] / block).floor() as i64);
    let (bx1, by1) = ((r[2] / block).ceil() as i64, (r[3] / block).ceil() as i64);
    let names = ["Glass Tower", "City Hall", "Library", "Opera House", "Market Hall"];
    for by in by0..by1 {
        for bx in bx0..bx1 {
            let Some(houses) = fake_houses(bx, by) else { continue };
            for (n, (hh, c, l)) in houses.into_iter().enumerate() {
                let at = |x: f64, y: f64| geo::to_lonlat([(bx as f64 + x) * block, (by as f64 + y) * block]);
                let (mx, my) = ((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0);
                let ring = if l {
                    vec![at(c[0], c[1]), at(c[2], c[1]), at(c[2], my), at(mx, my), at(mx, c[3]), at(c[0], c[3])]
                } else {
                    vec![at(c[0], c[1]), at(c[2], c[1]), at(c[2], c[3]), at(c[0], c[3])]
                };
                let mut tags = serde_json::Map::new();
                tags.insert("building".into(), Value::from(if hh % 9 == 0 { "house" } else { "apartments" }));
                let levels = 2 + (hh % 9) as i64 + if hh % 23 == 0 { 18 } else { 0 };
                tags.insert("building:levels".into(), Value::from(levels.to_string()));
                tags.insert("addr:street".into(), Value::from(format!("Street {}", by.rem_euclid(97))));
                tags.insert("addr:housenumber".into(), Value::from(format!("{}", bx.rem_euclid(50) * 2 + n as i64 + 1)));
                if hh % 13 == 0 {
                    tags.insert("name".into(), Value::from(names[(hh / 13 % names.len() as u64) as usize]));
                }
                // a few roofs and colours, as mappers tag them
                if !l && levels < 6 {
                    let shapes = ["gabled", "hipped", "pyramidal", "dome", "onion", "skillion", "round"];
                    tags.insert("roof:shape".into(), Value::from(shapes[(hh / 5 % shapes.len() as u64) as usize]));
                    let roofs = ["#a0522d", "darkred", "#5f6b73", "gold", "green"];
                    tags.insert("roof:colour".into(), Value::from(roofs[(hh / 3 % roofs.len() as u64) as usize]));
                }
                if hh % 5 == 1 {
                    let walls = ["#f1e6c8", "#e8d8d0", "#dfe7ea", "#f4f0e6", "#e9d3a8"];
                    tags.insert("building:colour".into(), Value::from(walls[(hh / 7 % walls.len() as u64) as usize]));
                }
                let id = (hh >> 8) & 0xFFFF_FFFF_FFFF;
                if let Some(b) = make(id, &ring, &tags) {
                    out.push(b);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "version": 0.6, "elements": [
        {"type":"way","id":11,"tags":{"building":"apartments","building:levels":"9","name":"Tower","addr:street":"Khreshchatyk","addr:housenumber":"22"},
         "geometry":[{"lat":50.4500,"lon":30.5200},{"lat":50.4500,"lon":30.5210},{"lat":50.4506,"lon":30.5210},{"lat":50.4506,"lon":30.5200},{"lat":50.4500,"lon":30.5200}]},
        {"type":"way","id":12,"tags":{"building":"yes","height":"25.5 m","min_height":"4"},
         "geometry":[{"lat":50.4510,"lon":30.5200},{"lat":50.4515,"lon":30.5200},{"lat":50.4515,"lon":30.5205}]},
        {"type":"way","id":13,"tags":{"building":"garage"},
         "geometry":[{"lat":50.4520,"lon":30.5200},{"lat":50.4521,"lon":30.5200},{"lat":50.4521,"lon":30.5201},{"lat":50.4520,"lon":30.5201}]},
        {"type":"way","id":14,"tags":{"building":"church"},
         "geometry":[{"lat":50.4530,"lon":30.5200},{"lat":50.4540,"lon":30.5200},{"lat":50.4540,"lon":30.5210},{"lat":50.4530,"lon":30.5210},{"lat":50.4530,"lon":30.5200}]},
        {"type":"way","id":15,"tags":{"building:part":"yes","height":"60"},
         "geometry":[{"lat":50.4533,"lon":30.5203},{"lat":50.4536,"lon":30.5203},{"lat":50.4536,"lon":30.5206},{"lat":50.4533,"lon":30.5203}]},
        {"type":"relation","id":20,"tags":{"type":"multipolygon","building":"yes","building:levels":"3"},
         "members":[{"type":"way","ref":1,"role":"outer","geometry":[{"lat":50.46,"lon":30.53},{"lat":50.46,"lon":30.531},{"lat":50.461,"lon":30.531},{"lat":50.46,"lon":30.53}]},
                    {"type":"way","ref":2,"role":"inner","geometry":[{"lat":50.4602,"lon":30.5302},{"lat":50.4602,"lon":30.5303},{"lat":50.4603,"lon":30.5303},{"lat":50.4602,"lon":30.5302}]}]},
        {"type":"node","id":99,"lat":50.0,"lon":30.0}
      ]}"#;

    #[test]
    fn overpass_answers_become_prisms_with_heights() {
        let b = parse_overpass(SAMPLE).unwrap();
        let by = |id: u64| b.iter().find(|x| x.id == id).cloned();
        let tower = by(11).expect("way 11");
        assert_eq!(tower.ring.len(), 4, "the closing point is dropped");
        assert!((tower.height - 9.0 * LEVEL_M).abs() < 1e-4);
        assert_eq!(tower.info.name, "Tower");
        assert_eq!(tower.info.address, "Khreshchatyk 22");
        assert_eq!(tower.info.levels, Some(9.0));
        assert_eq!(tower.tris.len(), 2);
        assert!(area(&tower.ring) > 0.0, "turned clockwise on the screen");
        let tall = by(12).unwrap();
        assert!((tall.height - 25.5).abs() < 1e-4 && (tall.min - 4.0).abs() < 1e-4);
        assert_eq!(tall.tris.len(), 1);
        assert_eq!(by(13).unwrap().height, 3.0, "a garage without tags is low");
        // the church outline has a part inside: the part is drawn, the outline is not
        assert!(by(14).is_none());
        assert!(by(15).is_some_and(|p| p.part && p.height == 60.0));
        // the relation's outer ring (the inner one is not a building)
        let rel: Vec<&Building> = b.iter().filter(|x| x.id >> 60 == 1).collect();
        assert_eq!(rel.len(), 1);
        assert!((rel[0].height - 3.0 * LEVEL_M).abs() < 1e-4);
        assert!(parse_overpass("<html>busy</html>").is_err());
    }

    #[test]
    fn tag_numbers_are_read_like_people_write_them() {
        assert_eq!(parse_number("12"), Some(12.0));
        assert_eq!(parse_number("12.5 m"), Some(12.5));
        assert_eq!(parse_number("7,5"), Some(7.5));
        assert_eq!(parse_number("3;4"), Some(3.0));
        assert!((parse_number("100'").unwrap() - 30.48).abs() < 1e-3);
        assert_eq!(parse_number("tall"), None);
    }

    #[test]
    fn concave_outlines_are_cut_into_triangles_that_cover_them() {
        // an L: area 3 of unit squares
        let l = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
        for ring in [l.to_vec(), l.iter().rev().copied().collect::<Vec<_>>()] {
            let t = triangulate(&ring);
            assert_eq!(t.len(), 4);
            let sum: f64 = t.iter().map(|t| area(&[ring[t[0] as usize], ring[t[1] as usize], ring[t[2] as usize]]).abs()).sum();
            assert!((sum - 3.0).abs() < 1e-9, "{sum}");
        }
        assert!(contains(&l, [0.5, 1.5]) && !contains(&l, [1.5, 1.5]));
    }

    #[test]
    fn the_query_asks_for_the_tile_box() {
        let q = query(15, 19162, 11049);
        assert!(q.starts_with("[out:json]") && q.contains("way[\"building\"](") && q.ends_with("out geom qt;"));
    }

    #[test]
    fn fake_buildings_stay_in_their_tile() {
        let m = geo::to_merc(30.52, 50.45);
        let k = geo::tile_of(m, DATA_ZOOM);
        let d = load(Source::Fake, k).unwrap();
        let b = &d.buildings;
        assert!(b.len() > 20, "{}", b.len());
        let r = geo::tile_rect(DATA_ZOOM, k.0, k.1);
        assert!(b.iter().all(|b| {
            let c = centroid(&b.ring);
            c[0] >= r[0] && c[0] < r[2]
        }));
    }
}
