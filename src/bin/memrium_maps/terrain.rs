//! The height of the ground: Terrarium elevation tiles (Mapzen's open data on AWS: 256 x 256 PNG, height in metres
//! = R * 256 + G + B / 256 - 32768), read up to zoom 12 (about 25 m between samples in Kyiv), kept on disk for 90 days
//! (`~/.cache/memrium/maps/terrain/z/x/y.png`) and fetched by one worker, only for what the screen shows.
//!
//! `Heights` answers "how high is the ground here" for any Mercator point, from the deepest tile at hand (a coarser one
//! while the fine one loads), bilinear across tile borders so neighbouring tiles meet.

use crate::{geo, net};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The deepest elevation tiles asked for.
pub const DEM_ZOOM: u8 = 12;
const SIDE: usize = 256;
const FRESH: Duration = Duration::from_secs(90 * 24 * 3600);
const URL: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";
/// at most this many tiles stay in memory
const KEEP: usize = 160;

pub type Key = (u8, u32, u32);

/// One elevation tile: metres, row after row.
pub struct Dem {
    pub h: Vec<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Terrarium,
    /// made-up hills (tests and demos without network)
    Fake,
}

#[derive(Default)]
struct Queue {
    wanted: VecDeque<Key>,
    busy: Vec<Key>,
    quit: bool,
}

struct Shared {
    q: Mutex<Queue>,
    cv: Condvar,
}

pub struct Terrain {
    pub source: Source,
    tiles: HashMap<Key, (Arc<Dem>, u64)>,
    clock: u64,
    failed: HashMap<Key, Instant>,
    shared: Arc<Shared>,
    tx: Sender<(Key, Result<Dem, String>)>,
    rx: Receiver<(Key, Result<Dem, String>)>,
    waker: Arc<Mutex<Option<chebrium::app::Waker>>>,
    started: bool,
    /// load on the calling thread (tests)
    pub sync: bool,
    /// bumped when a tile arrives or goes
    pub version: u64,
    pub last_error: Option<String>,
}

impl Terrain {
    pub fn new(source: Source) -> Terrain {
        let (tx, rx) = channel();
        Terrain {
            source,
            tiles: HashMap::new(),
            clock: 0,
            failed: HashMap::new(),
            shared: Arc::new(Shared { q: Mutex::new(Queue::default()), cv: Condvar::new() }),
            tx,
            rx,
            waker: Arc::new(Mutex::new(None)),
            started: false,
            sync: false,
            version: 0,
            last_error: None,
        }
    }

    pub fn set_waker(&mut self, w: chebrium::app::Waker) {
        *self.waker.lock().unwrap() = Some(w);
    }

    pub fn loading(&self) -> bool {
        let q = self.shared.q.lock().unwrap();
        !q.busy.is_empty() || !q.wanted.is_empty()
    }

    /// Take what the worker finished. True when something new arrived.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok((k, r)) = self.rx.try_recv() {
            match r {
                Ok(d) => {
                    self.clock += 1;
                    self.tiles.insert(k, (Arc::new(d), self.clock));
                    any = true;
                }
                Err(e) => {
                    self.failed.insert(k, Instant::now());
                    self.last_error = Some(e);
                }
            }
        }
        if any {
            self.version += 1;
            self.evict();
        }
        any
    }

    fn evict(&mut self) {
        if self.tiles.len() <= KEEP {
            return;
        }
        let mut by_age: Vec<(u64, Key)> = self.tiles.iter().map(|(k, v)| (v.1, *k)).collect();
        by_age.sort_unstable();
        for (_, k) in by_age.into_iter().take(self.tiles.len() - KEEP) {
            // the coarse ones are tiny and cover everything: keep them
            if k.0 > 4 {
                self.tiles.remove(&k);
            }
        }
        self.version += 1;
    }

    /// The tiles the screen needs, most wanted first. Replaces what was asked before. Their parents up to zoom 4 are
    /// asked too (cheap, and they stand in while the fine ones load).
    pub fn want(&mut self, keys: &[Key]) {
        self.clock += 1;
        let mut list: Vec<Key> = Vec::new();
        let mut seen = HashSet::new();
        for &k in keys {
            let mut chain = vec![k];
            let mut p = k;
            while p.0 > 4.min(k.0) {
                p = (p.0 - 1, p.1 >> 1, p.2 >> 1);
                chain.push(p);
            }
            // coarse first: the whole view gets some shape quickly
            for c in chain.into_iter().rev() {
                if let Some(t) = self.tiles.get_mut(&c) {
                    t.1 = self.clock;
                } else if seen.insert(c) && !self.failed.get(&c).is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
                    list.push(c);
                }
            }
        }
        list.sort_by_key(|k| k.0);
        if self.sync {
            for k in list {
                match load(self.source, k) {
                    Ok(d) => {
                        self.clock += 1;
                        self.tiles.insert(k, (Arc::new(d), self.clock));
                        self.version += 1;
                    }
                    Err(_) => {
                        self.failed.insert(k, Instant::now());
                    }
                }
            }
            return;
        }
        self.start();
        let mut q = self.shared.q.lock().unwrap();
        let busy = q.busy.clone();
        q.wanted = list.into_iter().filter(|k| !busy.contains(k)).collect();
        drop(q);
        self.shared.cv.notify_all();
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let (shared, tx, waker, source) = (self.shared.clone(), self.tx.clone(), self.waker.clone(), self.source);
        std::thread::Builder::new()
            .name("maps-terrain".into())
            .spawn(move || loop {
                // up to a batch at a time: the downloads share one connection
                let keys: Vec<Key> = {
                    let mut q = shared.q.lock().unwrap();
                    loop {
                        if q.quit {
                            return;
                        }
                        if !q.wanted.is_empty() {
                            let n = q.wanted.len().min(6);
                            let keys: Vec<Key> = q.wanted.drain(..n).collect();
                            q.busy = keys.clone();
                            break keys;
                        }
                        q = shared.cv.wait(q).unwrap();
                    }
                };
                let done = load_many(source, &keys);
                shared.q.lock().unwrap().busy.clear();
                for r in done {
                    let _ = tx.send(r);
                }
                if let Some(w) = waker.lock().unwrap().as_ref() {
                    w.wake();
                }
            })
            .ok();
    }

    /// What a frame (or a mesh builder on another thread) reads heights from.
    pub fn heights(&self) -> Heights {
        Heights { tiles: self.tiles.iter().map(|(k, v)| (*k, v.0.clone())).collect(), scale: 1.0 }
    }
}

impl Drop for Terrain {
    fn drop(&mut self) {
        self.shared.q.lock().unwrap().quit = true;
        self.shared.cv.notify_all();
    }
}

/// Elevation tiles at hand, without locking.
#[derive(Clone, Default)]
pub struct Heights {
    tiles: HashMap<Key, Arc<Dem>>,
    /// how much the heights are stretched (1 = true; 0 = a flat world)
    pub scale: f32,
}

impl Heights {
    /// No ground shape at all.
    pub fn flat() -> Heights {
        Heights { tiles: HashMap::new(), scale: 0.0 }
    }

    pub fn is_flat(&self) -> bool {
        self.scale == 0.0 || self.tiles.is_empty()
    }

    /// The deepest zoom (up to `max`) that has the tile holding `m`.
    pub fn zoom_at(&self, m: [f64; 2], max: u8) -> Option<u8> {
        (0..=max.min(DEM_ZOOM)).rev().find(|&z| {
            let (x, y) = geo::tile_of(m, z);
            self.tiles.contains_key(&(z, x, y))
        })
    }

    /// The ground's height in metres at a Mercator point (0 where nothing is known).
    pub fn at(&self, m: [f64; 2]) -> f32 {
        self.at_zoom(m, DEM_ZOOM)
    }

    /// The same, from tiles no deeper than `max` (a coarse mesh reads coarse tiles, so it does not alias).
    pub fn at_zoom(&self, m: [f64; 2], max: u8) -> f32 {
        if self.scale == 0.0 {
            return 0.0;
        }
        let Some(z) = self.zoom_at(m, max) else { return 0.0 };
        let n = 1u64 << z;
        let size = (n as usize * SIDE) as f64;
        // texel centres at +0.5
        let (gx, gy) = (m[0].rem_euclid(1.0) * size - 0.5, m[1].clamp(0.0, 1.0) * size - 0.5);
        let (fx, fy) = (gx.floor(), gy.floor());
        let (wx, wy) = ((gx - fx) as f32, (gy - fy) as f32);
        let (cx, cy) = geo::tile_of(m, z);
        let home = self.tiles.get(&(z, cx, cy));
        let total = n as i64 * SIDE as i64;
        let sample = |ix: i64, iy: i64| -> f32 {
            let ix = ix.rem_euclid(total);
            let iy = iy.clamp(0, total - 1);
            let (tx, ty) = ((ix / SIDE as i64) as u32, (iy / SIDE as i64) as u32);
            let (lx, ly) = ((ix % SIDE as i64) as usize, (iy % SIDE as i64) as usize);
            if let Some(d) = self.tiles.get(&(z, tx, ty)) {
                return d.h[ly * SIDE + lx];
            }
            // the neighbour is not here: the nearest texel of this tile
            match home {
                Some(d) => {
                    let ox = (ix - cx as i64 * SIDE as i64).clamp(0, SIDE as i64 - 1) as usize;
                    let oy = (iy - cy as i64 * SIDE as i64).clamp(0, SIDE as i64 - 1) as usize;
                    d.h[oy * SIDE + ox]
                }
                None => 0.0,
            }
        };
        let (x0, y0) = (fx as i64, fy as i64);
        let a = sample(x0, y0) * (1.0 - wx) + sample(x0 + 1, y0) * wx;
        let b = sample(x0, y0 + 1) * (1.0 - wx) + sample(x0 + 1, y0 + 1) * wx;
        (a * (1.0 - wy) + b * wy) * self.scale
    }

    /// A number that changes when the tiles a region of zoom `z` tile `(x, y)` reads from change: which deepest
    /// tile covers it (meshes made from heights are made again when it changes).
    pub fn stamp(&self, z: u8, x: u32, y: u32) -> u64 {
        if self.scale == 0.0 {
            return 0;
        }
        let (mut zz, mut xx, mut yy) = (z, x, y);
        while zz > DEM_ZOOM {
            zz -= 1;
            xx >>= 1;
            yy >>= 1;
        }
        // the tile itself, or the first parent at hand; plus whether its neighbours (read at the borders) are here
        loop {
            if self.tiles.contains_key(&(zz, xx, yy)) {
                let n = 1u32 << zz;
                let mut s = (zz as u64 + 1) * 1_000_003 + xx as u64 * 7919 + yy as u64;
                for (i, (dx, dy)) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (1, 1), (-1, -1), (1, -1), (-1, 1)].iter().enumerate() {
                    let (nx, ny) = ((xx as i64 + *dx as i64).rem_euclid(n as i64) as u32, yy as i64 + *dy as i64);
                    if ny >= 0 && ny < n as i64 && self.tiles.contains_key(&(zz, nx, ny as u32)) {
                        s ^= 1 << (40 + i);
                    }
                }
                return s;
            }
            if zz == 0 {
                return 1;
            }
            zz -= 1;
            xx >>= 1;
            yy >>= 1;
        }
    }
}

pub fn cache_path(k: Key) -> PathBuf {
    net::cache_root().join("terrain").join(k.0.to_string()).join(k.1.to_string()).join(format!("{}.png", k.2))
}

/// Tiles from the disk cache, the rest downloaded together.
fn load_many(source: Source, keys: &[Key]) -> Vec<(Key, Result<Dem, String>)> {
    let mut out = Vec::with_capacity(keys.len());
    let mut missing = Vec::new();
    for &k in keys {
        if source == Source::Fake {
            out.push((k, Ok(fake_dem(k))));
            continue;
        }
        let path = cache_path(k);
        let cached = net::age(&path).filter(|a| *a < FRESH).and_then(|_| std::fs::read(&path).ok()).and_then(|b| decode(&b).ok());
        match cached {
            Some(d) => out.push((k, Ok(d))),
            None => missing.push(k),
        }
    }
    let urls: Vec<String> = missing.iter().map(|k| format!("{URL}/{}/{}/{}.png", k.0, k.1, k.2)).collect();
    for (k, r) in missing.iter().zip(net::fetch_many(&urls, Duration::from_secs(40))) {
        let path = cache_path(*k);
        let d = match r {
            Ok(bytes) => decode(&bytes).inspect(|_| {
                let _ = net::write_atomic(&path, &bytes);
            }),
            Err(e) => std::fs::read(&path).map_err(|_| e.msg).and_then(|b| decode(&b)),
        };
        out.push((*k, d));
    }
    out
}

fn load(source: Source, k: Key) -> Result<Dem, String> {
    if source == Source::Fake {
        return Ok(fake_dem(k));
    }
    let path = cache_path(k);
    if net::age(&path).is_some_and(|a| a < FRESH) {
        if let Ok(b) = std::fs::read(&path) {
            if let Ok(d) = decode(&b) {
                return Ok(d);
            }
        }
    }
    let url = format!("{URL}/{}/{}/{}.png", k.0, k.1, k.2);
    match net::fetch(&url, None, Duration::from_secs(30)) {
        Ok(bytes) => {
            let d = decode(&bytes)?;
            let _ = net::write_atomic(&path, &bytes);
            Ok(d)
        }
        Err(e) => match std::fs::read(&path) {
            Ok(b) => decode(&b),
            Err(_) => Err(e.msg),
        },
    }
}

pub fn decode(bytes: &[u8]) -> Result<Dem, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgb8();
    if img.width() as usize != SIDE || img.height() as usize != SIDE {
        return Err(format!("an elevation tile of {}x{}", img.width(), img.height()));
    }
    let h = img.pixels().map(|p| p[0] as f32 * 256.0 + p[1] as f32 + p[2] as f32 / 256.0 - 32768.0).collect();
    Ok(Dem { h })
}

/// The made-up land's height: a low valley along the made-up river, rolling hills, one ridge.
pub fn fake_height(m: [f64; 2]) -> f32 {
    use crate::tiles::FAKE_BLOCK;
    let (bx, by) = (m[0] / FAKE_BLOCK, m[1] / FAKE_BLOCK);
    let hills = (bx * 0.31).sin() * (by * 0.23).cos() * 18.0 + (bx * 0.07 + by * 0.11).sin() * 40.0;
    // the river's valley (the river runs east-west, one every twelve blocks)
    let band = 12.0;
    let yc = ((by / band).floor() + 0.5) * band + 1.6 * (bx * 0.45).sin();
    let d = (by - yc).abs();
    let valley = (1.0 - (d / 3.0).min(1.0)).powi(2) * 35.0;
    (120.0 + hills - valley) as f32
}

fn fake_dem(k: Key) -> Dem {
    let (z, x, y) = k;
    let n = (1u64 << z) as f64;
    let mut h = Vec::with_capacity(SIDE * SIDE);
    for j in 0..SIDE {
        for i in 0..SIDE {
            let m = [(x as f64 + (i as f64 + 0.5) / SIDE as f64) / n, (y as f64 + (j as f64 + 0.5) / SIDE as f64) / n];
            h.push(fake_height(m));
        }
    }
    Dem { h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrarium_pixels_decode_to_metres() {
        // 100.5 m = 32868.5 -> R 128, G 100, B 128
        let mut img = image::RgbImage::new(256, 256);
        for p in img.pixels_mut() {
            *p = image::Rgb([128, 100, 128]);
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let d = decode(&png).unwrap();
        assert!((d.h[0] - 100.5).abs() < 1e-4);
    }

    #[test]
    fn heights_come_from_the_deepest_tile_and_meet_across_borders() {
        let mut t = Terrain::new(Source::Fake);
        t.sync = true;
        let m = crate::geo::to_merc(30.52, 50.45);
        let (x, y) = crate::geo::tile_of(m, 12);
        t.want(&[(12, x, y), (12, x + 1, y)]);
        let h = t.heights();
        assert_eq!(h.zoom_at(m, 12), Some(12));
        let want = fake_height(m);
        assert!((h.at(m) - want).abs() < 1.0, "{} vs {want}", h.at(m));
        // on the border of two tiles both sides agree
        let r = crate::geo::tile_rect(12, x, y);
        let a = h.at([r[2] - 1e-12, (r[1] + r[3]) / 2.0]);
        let b = h.at([r[2] + 1e-12, (r[1] + r[3]) / 2.0]);
        assert!((a - b).abs() < 0.05, "{a} vs {b}");
        // the flat world is flat
        assert_eq!(Heights::flat().at(m), 0.0);
    }
}
