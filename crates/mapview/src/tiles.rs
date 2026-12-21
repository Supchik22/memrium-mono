//! Raster tiles: a memory cache of decoded tiles (least recently used go first), the disk cache under
//! `~/.cache/memrium/maps/tiles/z/x/y.png`, and the workers that fill them.
//!
//! The OSM tile usage policy is kept: an identifying User-Agent (`net::USER_AGENT`), the disk cache is used for 7
//! days before a tile is asked for again, at most two downloads run at a time, and only the tiles the screen shows
//! right now are asked for (what is no longer wanted when a worker gets to it is dropped, nothing is prefetched).

use crate::net;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub type Key = (u8, u32, u32);
pub const SIDE: usize = 256;
/// how long a tile on disk is good for
pub const FRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// decoded tiles kept in memory (256 KB each)
pub const MEM_CAP: usize = 300;
const NET_WORKERS: usize = 2;
const DISK_WORKERS: usize = 2;
const TILE_URL: &str = "https://tile.openstreetmap.org";

/// A decoded tile: `side` x `side` opaque pixels (256 for a picture from OSM, more for one drawn here), `0xAARRGGBB`
/// (BGRA bytes in memory).
pub struct Tile {
    pub px: Vec<u32>,
    pub side: usize,
    /// drawn in the dark look (our own tiles are drawn in the look that was asked; a picture from OSM is turned over later)
    pub night: bool,
}

impl Tile {
    /// A 256-pixel tile.
    pub fn plain(px: Vec<u32>) -> Tile {
        Tile { px, side: SIDE, night: false }
    }
}

/// The look our own tiles are being drawn in just now (the workers read it).
pub static NIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where tiles come from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    /// tile.openstreetmap.org through the disk cache
    Osm,
    /// drawn here (tests and demos without network)
    Fake,
    /// our own map: vector tiles (`vector.rs`) drawn in our style (`style.rs`)
    Vector,
}

/// The tiles one frame may use, at hand without locking.
pub type Snapshot = HashMap<Key, Arc<Tile>>;

struct Entry {
    light: Arc<Tile>,
    dark: Option<Arc<Tile>>,
    used: u64,
}

#[derive(Default)]
struct Queue {
    /// waiting for a disk worker, most wanted first
    disk: VecDeque<Key>,
    /// not (freshly) on disk: waiting for a download
    net: VecDeque<Key>,
    /// taken by a worker and not answered yet
    busy: HashSet<Key>,
    /// what the last frame wanted (a download nobody wants any more is skipped)
    wanted: HashSet<Key>,
    quit: bool,
}

struct Shared {
    q: Mutex<Queue>,
    cv: Condvar,
}

enum Done {
    Tile(Key, Tile),
    Failed(Key, String),
    /// a download was dropped because nobody wanted it any more
    Dropped,
}

pub struct Tiles {
    mem: HashMap<Key, Entry>,
    clock: u64,
    failed: HashMap<Key, Instant>,
    shared: Arc<Shared>,
    rx: Receiver<Done>,
    tx: Sender<Done>,
    waker: Arc<Mutex<Option<chebrium::app::Waker>>>,
    pub source: Source,
    /// load on the calling thread (tests: the frame shows everything at once)
    pub sync: bool,
    started: bool,
    /// bumped whenever a tile arrives (the frame is drawn again)
    pub version: u64,
    pub last_error: Option<String>,
}

impl Tiles {
    pub fn new(source: Source) -> Tiles {
        let (tx, rx) = channel();
        Tiles {
            mem: HashMap::new(),
            clock: 0,
            failed: HashMap::new(),
            shared: Arc::new(Shared { q: Mutex::new(Queue::default()), cv: Condvar::new() }),
            rx,
            tx,
            waker: Arc::new(Mutex::new(None)),
            source,
            sync: false,
            started: false,
            version: 0,
            last_error: None,
        }
    }

    pub fn set_waker(&mut self, w: chebrium::app::Waker) {
        *self.waker.lock().unwrap() = Some(w);
    }

    fn start(&mut self) {
        if self.started || self.sync {
            return;
        }
        self.started = true;
        // (vector tiles come from a server that has no limit of two: more of them at once)
        let nets = if self.source == Source::Vector { 6 } else { NET_WORKERS };
        for i in 0..DISK_WORKERS + nets {
            let (shared, tx, waker, source) = (self.shared.clone(), self.tx.clone(), self.waker.clone(), self.source);
            let net = i >= DISK_WORKERS;
            std::thread::Builder::new()
                .name(if net { "maps-tile-net".into() } else { "maps-tile-disk".into() })
                .spawn(move || worker(shared, tx, waker, source, net))
                .ok();
        }
    }

    /// Take what the workers finished. Returns true when something new arrived.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok(done) = self.rx.try_recv() {
            match done {
                Done::Tile(k, t) => {
                    self.clock += 1;
                    self.mem.insert(k, Entry { light: Arc::new(t), dark: None, used: self.clock });
                    self.failed.remove(&k);
                    any = true;
                }
                Done::Failed(k, e) => {
                    self.failed.insert(k, Instant::now());
                    self.last_error = Some(e);
                }
                Done::Dropped => {}
            }
        }
        if any {
            self.version += 1;
            self.last_error = None;
            self.evict();
        }
        any
    }

    fn evict(&mut self) {
        if self.mem.len() <= MEM_CAP {
            return;
        }
        let mut by_age: Vec<(u64, Key)> = self.mem.iter().map(|(k, e)| (e.used, *k)).collect();
        by_age.sort_unstable();
        for (_, k) in by_age.into_iter().take(self.mem.len() - MEM_CAP) {
            self.mem.remove(&k);
        }
    }

    pub fn len(&self) -> usize {
        self.mem.len()
    }

    /// Tiles being loaded or downloaded right now.
    pub fn loading(&self) -> usize {
        let q = self.shared.q.lock().unwrap();
        q.busy.len() + q.disk.len()
    }

    /// What a frame can draw from, in the dark or light look.
    pub fn snapshot(&mut self, dark: bool) -> Snapshot {
        if self.source == Source::Vector {
            // our tiles are drawn in the look that is on: when it changes they are drawn again (from the disk, quickly)
            NIGHT.store(dark, std::sync::atomic::Ordering::Relaxed);
            let before = self.mem.len();
            self.mem.retain(|_, e| e.light.night == dark);
            if self.mem.len() != before {
                self.version += 1;
            }
        }
        let mut s = HashMap::with_capacity(self.mem.len());
        for (k, e) in self.mem.iter_mut() {
            let t = if dark && self.source != Source::Vector { e.dark.get_or_insert_with(|| Arc::new(darken(&e.light))).clone() } else { e.light.clone() };
            s.insert(*k, t);
        }
        s
    }

    /// The tiles a frame drew from: they stay in memory longest.
    pub fn touch(&mut self, used: &[Key]) {
        self.clock += 1;
        for k in used {
            if let Some(e) = self.mem.get_mut(k) {
                e.used = self.clock;
            }
        }
    }

    /// The tiles the screen needs and has not got, most wanted first. Replaces what was asked before.
    pub fn want(&mut self, keys: &[Key]) {
        let now = Instant::now();
        self.failed.retain(|_, t| now.duration_since(*t) < Duration::from_secs(30));
        let missing: Vec<Key> = keys.iter().copied().filter(|k| !self.mem.contains_key(k) && !self.failed.contains_key(k)).collect();
        if self.sync {
            for k in missing {
                match load(self.source, k, false) {
                    Ok(t) => {
                        self.clock += 1;
                        self.mem.insert(k, Entry { light: Arc::new(t), dark: None, used: self.clock });
                        self.version += 1;
                    }
                    Err(_) => {
                        self.failed.insert(k, now);
                    }
                }
            }
            self.evict();
            return;
        }
        self.start();
        let mut q = self.shared.q.lock().unwrap();
        q.wanted = keys.iter().copied().collect();
        let busy = q.busy.clone();
        q.disk = missing.into_iter().filter(|k| !busy.contains(k)).collect();
        // a download queued for a tile no longer on the screen is skipped now
        let wanted = q.wanted.clone();
        q.net.retain(|k| wanted.contains(k));
        drop(q);
        self.shared.cv.notify_all();
    }
}

impl Drop for Tiles {
    fn drop(&mut self) {
        self.shared.q.lock().unwrap().quit = true;
        self.shared.cv.notify_all();
    }
}

/// Tiles one download takes at once (over one connection), and how many of them go in parallel on it. (The tile servers
/// ask for no more than two connections: two downloaders, each with one.)
const BATCH: usize = 16;
const PARALLEL: usize = 8;

fn worker(shared: Arc<Shared>, tx: Sender<Done>, waker: Arc<Mutex<Option<chebrium::app::Waker>>>, source: Source, net: bool) {
    let wake = || {
        if let Some(w) = waker.lock().unwrap().as_ref() {
            w.wake();
        }
    };
    loop {
        // a disk worker takes one tile, a downloader up to a batch of the wanted ones
        let keys: Vec<Key> = {
            let mut q = shared.q.lock().unwrap();
            loop {
                if q.quit {
                    return;
                }
                let mut keys = Vec::new();
                while keys.len() < if net && source != Source::Vector { BATCH } else { 1 } {
                    let next = if net { q.net.pop_front() } else { q.disk.pop_front() };
                    let Some(k) = next else { break };
                    if net && !q.wanted.contains(&k) {
                        q.busy.remove(&k);
                        let _ = tx.send(Done::Dropped);
                        continue;
                    }
                    q.busy.insert(k);
                    keys.push(k);
                }
                if !keys.is_empty() {
                    break keys;
                }
                q = shared.cv.wait(q).unwrap();
            }
        };
        if net {
            // each tile goes to the map as soon as it is there, not when the last of its batch is
            download(source, &keys, |k, r| {
                shared.q.lock().unwrap().busy.remove(&k);
                let _ = tx.send(match r {
                    Ok(t) => Done::Tile(k, t),
                    Err(e) => Done::Failed(k, e),
                });
                wake();
            });
            continue;
        }
        let key = keys[0];
        let done = match load(source, key, false) {
            Ok(t) => Done::Tile(key, t),
            // not on disk, or old: hand it to a downloader (it stays busy meanwhile)
            Err(_) if source == Source::Osm || source == Source::Vector => {
                let mut q = shared.q.lock().unwrap();
                q.net.push_back(key);
                drop(q);
                shared.cv.notify_all();
                continue;
            }
            Err(e) => Done::Failed(key, e),
        };
        shared.q.lock().unwrap().busy.remove(&key);
        let _ = tx.send(done);
        wake();
    }
}

/// Download several tiles together (one connection), keep them on disk; an old copy stands in for a failed one. `done` is
/// called for each tile when it has come.
fn download(source: Source, keys: &[Key], mut done: impl FnMut(Key, Result<Tile, String>)) {
    if source == Source::Fake {
        keys.iter().for_each(|&k| done(k, Ok(fake_tile(k))));
        return;
    }
    if source == Source::Vector {
        keys.iter().for_each(|&k| done(k, load(source, k, true)));
        return;
    }
    let urls: Vec<String> = keys.iter().map(|k| format!("{TILE_URL}/{}/{}/{}.png", k.0, k.1, k.2)).collect();
    net::fetch_stream(&urls, Duration::from_secs(30), PARALLEL, |i, r| {
        let k = keys[i];
        let path = cache_path(k);
        let t = match r {
            Ok(bytes) => decode(&bytes).inspect(|_| {
                let _ = net::write_atomic(&path, &bytes);
            }),
            Err(e) => match std::fs::read(&path) {
                Ok(bytes) => decode(&bytes),
                Err(_) => Err(e.msg),
            },
        };
        done(k, t);
    });
}

#[doc(hidden)]
pub fn load_for_test(source: Source, k: Key) -> Result<Tile, String> {
    load(source, k, false)
}

pub fn cache_path(k: Key) -> PathBuf {
    net::cache_root().join("tiles").join(k.0.to_string()).join(k.1.to_string()).join(format!("{}.png", k.2))
}

/// One tile: from the disk cache when it is fresh (or, with `download`, from the server, falling back to a stale copy).
fn load(source: Source, k: Key, download: bool) -> Result<Tile, String> {
    if source == Source::Fake {
        return Ok(fake_tile(k));
    }
    if source == Source::Vector {
        // the data of the deepest tile the server has that covers this one, drawn into its part of it
        let (pk, win) = crate::vector::parent_of(k);
        let v = crate::vector::load(pk, download).map_err(|e| e.msg)?;
        return Ok(crate::style::tile(k, &v, win, NIGHT.load(std::sync::atomic::Ordering::Relaxed)));
    }
    let path = cache_path(k);
    let age = net::age(&path);
    if !download {
        return match age {
            Some(a) if a < FRESH => decode(&std::fs::read(&path).map_err(|e| e.to_string())?),
            _ => Err("not cached".into()),
        };
    }
    let url = format!("{TILE_URL}/{}/{}/{}.png", k.0, k.1, k.2);
    match net::fetch(&url, None, Duration::from_secs(20)) {
        Ok(bytes) => {
            let t = decode(&bytes)?;
            let _ = net::write_atomic(&path, &bytes);
            Ok(t)
        }
        // an old copy is better than none
        Err(e) => match std::fs::read(&path) {
            Ok(bytes) if age.is_some() => decode(&bytes),
            _ => Err(e.msg),
        },
    }
}

pub fn decode(bytes: &[u8]) -> Result<Tile, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8();
    let img = if img.width() as usize != SIDE || img.height() as usize != SIDE { image::imageops::resize(&img, SIDE as u32, SIDE as u32, image::imageops::FilterType::Triangle) } else { img };
    let px = img.pixels().map(|p| pack(p[0], p[1], p[2])).collect();
    Ok(Tile::plain(px))
}

#[inline]
pub fn pack(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// The tile in a dark look: lightness turned over (white streets become dark ones), colours kept but quieter.
pub fn darken(t: &Tile) -> Tile {
    let px = t
        .px
        .iter()
        .map(|&c| {
            let (r, g, b) = (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32);
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            // lightness turned over on a curve that keeps the pale colours of the map apart (land, streets,
            // buildings, water all lie between 200 and 255) and makes dark lettering light
            let ny = 20.0 + (255.0 - y).max(0.0).powf(0.7) * 3.7;
            let f = |v: f32| ((v - y) * 0.55 + ny).clamp(0.0, 255.0) as u8;
            // a little blue in the shadows, like a night map
            pack(f(r), f(g), f(b).saturating_add(6))
        })
        .collect();
    Tile { px, side: t.side, night: t.night }
}

/// The made-up city's street grid: one street every 2^-17 of the world (about 300 m at the equator).
pub const FAKE_BLOCK: f64 = 1.0 / 131072.0;

/// Is the made-up river at this Mercator point? It winds east-west, one every twelve blocks.
pub fn fake_river(mx: f64, my: f64) -> bool {
    let band = 12.0 * FAKE_BLOCK;
    let yc = ((my / band).floor() + 0.5) * band + 1.6 * FAKE_BLOCK * (mx / FAKE_BLOCK * 0.45).sin();
    (my - yc).abs() < 0.42 * FAKE_BLOCK
}

/// The houses of the made-up city: in block `(bx, by)`, the house cells and their rectangles in block units
/// (x0, y0, x1, y1) with an L cut-out flag. None for a park or a square.
pub fn fake_houses(bx: i64, by: i64) -> Option<Vec<(u64, [f64; 4], bool)>> {
    let h = hash(bx, by);
    if h % 7 == 0 || h % 11 == 3 {
        return None;
    }
    let cols = 2 + (h % 2) as i64;
    let pad = 0.12;
    let (cw, ch) = ((1.0 - 2.0 * pad) / cols as f64, (1.0 - 2.0 * pad) / 2.0);
    let mut out = Vec::new();
    for j in 0..2i64 {
        for i in 0..cols {
            let hh = hash(bx * 8 + i, by * 8 + j);
            let inset = cw.min(ch) * (0.06 + (hh % 5) as f64 * 0.03);
            let r = [pad + i as f64 * cw + inset, pad + j as f64 * ch + inset, pad + (i + 1) as f64 * cw - inset, pad + (j + 1) as f64 * ch - inset];
            // none on the river
            let (cx, cy) = ((bx as f64 + (r[0] + r[2]) / 2.0) * FAKE_BLOCK, (by as f64 + (r[1] + r[3]) / 2.0) * FAKE_BLOCK);
            let corners = [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])];
            if fake_river(cx, cy) || corners.iter().any(|(x, y)| fake_river((bx as f64 + x) * FAKE_BLOCK, (by as f64 + y) * FAKE_BLOCK)) {
                continue;
            }
            out.push((hh, r, hh % 4 == 0));
        }
    }
    Some(out)
}

/// A made-up but map-like tile, the same wherever it is drawn from: land, streets and avenues, parks, squares, a
/// river and the footprints of the houses `buildings::fake_buildings` stands up. Laid out in the Mercator square, so
/// tiles of different zooms agree.
pub fn fake_tile(k: Key) -> Tile {
    let (z, tx, ty) = k;
    let n = (1u64 << z) as f64;
    let mut px = vec![0u32; SIDE * SIDE];
    let block = FAKE_BLOCK;
    let texel = 1.0 / (n * SIDE as f64) / block; // one texel in block units
    let road_w = (6.0 * texel).max(0.06);
    let mut houses: Option<((i64, i64), Option<Vec<(u64, [f64; 4], bool)>>)> = None;
    for j in 0..SIDE {
        for i in 0..SIDE {
            let mx = (tx as f64 + (i as f64 + 0.5) / SIDE as f64) / n;
            let my = (ty as f64 + (j as f64 + 0.5) / SIDE as f64) / n;
            let (bx, by) = ((mx / block).floor() as i64, (my / block).floor() as i64);
            let (fx, fy) = (mx / block - bx as f64, my / block - by as f64);
            let near = |f: f64, w: f64| f < w / 2.0 || f > 1.0 - w / 2.0;
            let avenue = (bx.rem_euclid(4) == 0 && near(fx, road_w * 1.8)) || (by.rem_euclid(4) == 0 && near(fy, road_w * 1.8));
            let road = near(fx, road_w) || near(fy, road_w);
            let kerb = near(fx, road_w * 1.35) || near(fy, road_w * 1.35);
            if houses.as_ref().is_none_or(|(b, _)| *b != (bx, by)) {
                houses = Some(((bx, by), fake_houses(bx, by)));
            }
            let in_block = houses.as_ref().and_then(|(_, h)| h.as_ref());
            let house = in_block.and_then(|list| {
                list.iter().find_map(|(_, r, l)| {
                    let inside = fx >= r[0] && fx <= r[2] && fy >= r[1] && fy <= r[3];
                    let cut = *l && fx > (r[0] + r[2]) / 2.0 && fy > (r[1] + r[3]) / 2.0;
                    if !inside || cut {
                        return None;
                    }
                    let e = 1.2 * texel;
                    let rim = fx - r[0] < e || r[2] - fx < e || fy - r[1] < e || r[3] - fy < e || (*l && ((fx - (r[0] + r[2]) / 2.0).abs() < e && fy > (r[1] + r[3]) / 2.0 || (fy - (r[1] + r[3]) / 2.0).abs() < e && fx > (r[0] + r[2]) / 2.0));
                    Some(rim)
                })
            });
            let c = if fake_river(mx, my) {
                [170, 211, 223]
            } else if avenue {
                [252, 214, 164]
            } else if road {
                [255, 255, 255]
            } else if kerb {
                [214, 208, 200]
            } else if let Some(rim) = house {
                if rim {
                    [196, 182, 171]
                } else {
                    [217, 208, 201]
                }
            } else {
                match houses.as_ref().map(|(_, h)| h.is_none()) {
                    Some(true) if hash(bx, by) % 7 == 0 => [200, 230, 180],
                    Some(true) => [224, 223, 223],
                    _ => [242, 239, 233],
                }
            };
            px[j * SIDE + i] = pack(c[0], c[1], c[2]);
        }
    }
    Tile::plain(px)
}

pub fn hash(a: i64, b: i64) -> u64 {
    let mut x = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoded_tiles_are_packed_bgra_and_resized_to_256() {
        let img = image::RgbaImage::from_pixel(512, 512, image::Rgba([10, 20, 30, 255]));
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let t = decode(&png).unwrap();
        assert_eq!(t.px.len(), SIDE * SIDE);
        assert_eq!(t.px[0], 0xFF0A141E);
        assert_eq!(t.px[0].to_le_bytes(), [30, 20, 10, 255], "B, G, R, A in memory");
    }

    #[test]
    fn the_memory_cache_keeps_the_most_recently_used() {
        let mut t = Tiles::new(Source::Fake);
        t.sync = true;
        let keys: Vec<Key> = (0..MEM_CAP as u32 + 5).map(|i| (19, i, 7)).collect();
        t.want(&keys[..10]);
        t.touch(&keys[..1]);
        t.want(&keys[10..]);
        assert_eq!(t.len(), MEM_CAP);
        assert!(t.mem.contains_key(&keys[0]), "touched one stays");
        assert!(!t.mem.contains_key(&keys[1]), "oldest goes");
    }
}
