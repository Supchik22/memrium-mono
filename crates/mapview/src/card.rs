//! The map view's side of the 3D map on the card: which ground tiles and which meshes a frame shows, the light and the
//! camera, made into a `gpu::Frame3d` for the scene. Meshes are made here on the processor and kept until what they
//! were made from changes (a data tile's buildings, the terrain under them).

use crate::camera::View;
use crate::ground::{self, Cell};
use crate::gpu::{self, ChunkItem, Frame3d, Globals, GroundItem, VecItem};
use crate::terrain::Heights;
use crate::widget::MapView;
use crate::{buildings, geo, mesh};
use chebrium::scene::SceneLayer;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// The card's view tilts this far: to the horizon, with the sky above it.
pub const MAX_PITCH: f64 = 74.0;
/// how high the sun stands (degrees)
const SUN_UP: f64 = 40.0;
/// at most this many data tiles get their meshes made in one frame (the rest in the next ones)
const BUILDS_PER_FRAME: usize = 2;
/// at most this many ground grids are made in one frame
const GROUNDS_PER_FRAME: usize = 48;

fn hash_of(v: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

impl MapView {
    /// Work out the frame for the card and hand it to the scene. `busy` is set when more frames are wanted (the ground
    /// height still glides, meshes are still being made); the view itself is not moving for that.
    pub fn prepare_card(&mut self, dark: bool, accent: [f32; 3], dt: f64, busy: &mut bool) -> SceneLayer {
        let moving = busy;
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let v = View::new(self.cam, w, h, 1.0);
        let (_, lat) = self.cam.lonlat();
        let ppm = v.ws / geo::metres_per_unit(lat);
        let night = self.night(dark);
        let shaped = self.terrain_on && (self.three_d || self.rise > 0.01);
        let heights = if shaped { self.terrain.heights() } else { Heights::flat() };

        // the centre's ground glides to where the view is now
        let want = heights.at(self.cam.center) as f64;
        // (before the elevation tile under the centre has come the height is 0: it is not taken as known, or the view
        // would rise slowly from the sea once the tile came; it jumps to the real ground then)
        let covered = !shaped || heights.zoom_at(self.cam.center, crate::terrain::DEM_ZOOM).is_some();
        if !self.elev_known || (want - self.elev).abs() > 2000.0 {
            self.elev = want;
            self.elev_known = covered;
        } else if (want - self.elev).abs() > 0.02 {
            self.elev += (want - self.elev) * (1.0 - (-dt * 7.0).exp());
            *moving = true;
        } else {
            self.elev = want;
        }

        let t_ground = std::time::Instant::now();
        // ---- the ground
        let far = v.d * if self.cam.pitch > 1.0 { 7.0 } else { 3.0 };
        // the flat view of our own map is drawn from the vector data itself, at any zoom without stretching
        let vector_tiles = if self.flat_vector() { self.vector_tiles(&v, ppm) } else { None };
        let cells = if vector_tiles.is_some() { Vec::new() } else { ground::select(&v, far) };
        let snap = (self.tiles_on && vector_tiles.is_none()).then(|| self.tiles.snapshot(night));
        let mut wanted: Vec<crate::tiles::Key> = Vec::new();
        let mut used: Vec<crate::tiles::Key> = Vec::new();
        let mut dem_keys: Vec<crate::terrain::Key> = Vec::new();
        let mut dem_seen = HashSet::new();
        let mut items = Vec::with_capacity(cells.len());
        let mut built = 0;
        for c in &cells {
            let key = c.key();
            // the terrain under it, from the elevation tile of its zoom (or the deepest above it)
            if shaped {
                let dz = c.z.min(crate::terrain::DEM_ZOOM);
                let up = c.z - dz;
                let dk = (dz, key.1 >> up, key.2 >> up);
                if dem_seen.insert(dk) {
                    dem_keys.push(dk);
                }
            }
            let stamp = if shaped { heights.stamp(c.z, key.1, key.2) } else { 0 };
            let mesh = match self.grounds.get(c) {
                Some((s, m)) if *s == stamp => m.clone(),
                old => {
                    if built >= GROUNDS_PER_FRAME {
                        // made next frame; the old grid (or a flat one) meanwhile
                        *moving = true;
                        match old {
                            Some((_, m)) => m.clone(),
                            None => Arc::new(mesh::ground(c.z, c.ix, c.iy, &Heights::flat())),
                        }
                    } else {
                        built += 1;
                        let m = Arc::new(mesh::ground(c.z, c.ix, c.iy, &heights));
                        self.grounds.insert(*c, (stamp, m.clone()));
                        m
                    }
                }
            };
            let stamp = if self.grounds.get(c).is_some_and(|(s, m)| *s == stamp && Arc::ptr_eq(m, &mesh)) { stamp } else { hash_of(Arc::as_ptr(&mesh) as usize) };
            // its picture: the tile, or the nearest coarser one that is here, scaled up
            let mut tex = None;
            let mut uv = [0.0, 0.0, 1.0, 0.0];
            if let Some(snap) = &snap {
                for up in 0..=key.0.min(12) {
                    let k = (key.0 - up, key.1 >> up, key.2 >> up);
                    if let Some(t) = snap.get(&k) {
                        used.push(k);
                        tex = Some(((k.0, k.1, k.2, night), t.clone()));
                        let n = (1u32 << up) as f32;
                        let mask = (1u32 << up) - 1;
                        uv = [(key.1 & mask) as f32 / n, (key.2 & mask) as f32 / n, 1.0 / n, 0.0];
                        break;
                    }
                }
                if tex.as_ref().is_none_or(|(k, _)| k.0 != key.0) {
                    wanted.push(key);
                }
            }
            let model = gpu::to_gpu(&gpu::model_cell(&v, mesh.origin, mesh.mpu, ppm, self.elev));
            items.push(GroundItem { cell: *c, stamp, mesh, tex, uv, model });
        }
        if self.tiles_on && vector_tiles.is_none() {
            self.tiles.touch(&used);
            self.tiles.want(&wanted);
        }
        let ms_ground = t_ground.elapsed().as_secs_f32() * 1000.0;
        let t_dem = std::time::Instant::now();
        if shaped {
            self.terrain.want(&dem_keys);
        }
        let ms_dem = t_dem.elapsed().as_secs_f32() * 1000.0;
        let t_mesh = std::time::Instant::now();
        // grids far from the view go
        if self.grounds.len() > 3 * cells.len() + 200 {
            let keep: HashSet<Cell> = cells.iter().copied().collect();
            self.grounds.retain(|c, _| keep.contains(c));
        }

        // ---- what stands on it
        let show_buildings = (self.three_d || self.rise > 0.01) && self.buildings_on && self.cam.zoom >= 13.0;
        let mut chunks = Vec::new();
        if show_buildings {
            let mut builds = 0;
            let keys: Vec<buildings::TileKey> = self.store.tiles_keyed().map(|(k, _)| *k).collect();
            for k in keys {
                let Some(data) = self.store.tiles_keyed().find(|(kk, _)| **kk == k).map(|(_, d)| d.clone()) else { continue };
                let stamp = hash_of((Arc::as_ptr(&data) as usize, if shaped { heights.stamp(buildings::DATA_ZOOM, k.0, k.1) } else { 0 }));
                let fresh = self.chunks.get(&k).is_some_and(|(s, _)| *s == stamp);
                if !fresh && builds < BUILDS_PER_FRAME {
                    builds += 1;
                    let r = geo::tile_rect(buildings::DATA_ZOOM, k.0, k.1);
                    let (m, placed) = mesh::buildings(&data.buildings, &heights, [r[0], r[1]]);
                    for (pid, p) in placed {
                        self.placed.insert(pid, p.ground);
                    }
                    self.chunks.insert(k, (stamp, Arc::new(m)));
                } else if !fresh {
                    *moving = true;
                }
                if let Some((s, m)) = self.chunks.get(&k) {
                    let model = gpu::to_gpu(&gpu::model(&v, m.origin, m.mpu, ppm, self.elev));
                    chunks.push(ChunkItem { id: hash_of(("b", k)), stamp: *s, mesh: m.clone(), model });
                }
            }
            let live: HashSet<buildings::TileKey> = self.store.tiles_keyed().map(|(k, _)| *k).collect();
            self.chunks.retain(|k, _| live.contains(k));
            if self.placed.len() > 400_000 {
                let pids: HashSet<u32> = self.store.buildings().map(|b| b.pid).collect();
                self.placed.retain(|p, _| pids.contains(p));
            }
        }
        // bridges and power lines, made whole from every loaded tile
        if (self.three_d || self.rise > 0.01) && (self.power_on || self.bridges_on) && self.cam.zoom >= 13.0 {
            let stamp = hash_of((self.store.version, if shaped { self.terrain.version } else { 0 }, self.power_on, self.bridges_on, self.store.count()));
            if self.extras.as_ref().is_none_or(|(s, _)| *s != stamp) {
                let mut lines: HashMap<u64, &crate::osm::PowerLine> = HashMap::new();
                let mut bridges: HashMap<u64, &crate::osm::Bridge> = HashMap::new();
                let mut area = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                for (k, d) in self.store.tiles_keyed() {
                    let r = geo::tile_rect(buildings::DATA_ZOOM, k.0, k.1);
                    area = [area[0].min(r[0]), area[1].min(r[1]), area[2].max(r[2]), area[3].max(r[3])];
                    if self.power_on {
                        for l in &d.lines {
                            lines.insert(l.id, l);
                        }
                    }
                    if self.bridges_on {
                        for b in &d.bridges {
                            bridges.insert(b.id, b);
                        }
                    }
                }
                let mut m = mesh::Mesh::new(self.cam.center);
                if area[0] < area[2] {
                    let pad = 0.5 / (1u64 << buildings::DATA_ZOOM) as f64;
                    let area = [area[0] - pad, area[1] - pad, area[2] + pad, area[3] + pad];
                    let mut ls: Vec<&crate::osm::PowerLine> = lines.into_values().collect();
                    ls.sort_by_key(|l| l.id);
                    let mut bs: Vec<&crate::osm::Bridge> = bridges.into_values().collect();
                    bs.sort_by_key(|b| b.id);
                    mesh::bridges(&mut m, &bs, &heights);
                    mesh::power(&mut m, &ls, &heights, area);
                }
                self.extras = Some((stamp, Arc::new(m)));
            }
            if let Some((s, m)) = &self.extras {
                if !m.is_empty() {
                    let model = gpu::to_gpu(&gpu::model(&v, m.origin, m.mpu, ppm, self.elev));
                    chunks.push(ChunkItem { id: hash_of("extras"), stamp: *s, mesh: m.clone(), model });
                }
            }
        }

        if self.perf {
            eprintln!("memrium_maps: card: ground {ms_ground:.1} ms ({built} grids made), terrain asks {ms_dem:.1} ms, meshes {:.1} ms", t_mesh.elapsed().as_secs_f32() * 1000.0);
        }
        // ---- light, sky, camera
        let (sb, cb) = (crate::buildings::SUN[0], crate::buildings::SUN[1]);
        let sl = (sb * sb + cb * cb).sqrt();
        let (su, cu) = SUN_UP.to_radians().sin_cos();
        let sun = [sb / sl * cu, cb / sl * cu, su];
        let radius = (v.d * 1.5).max(400.0);
        let depth = radius * 2.0 + 1200.0 * ppm;
        let light = gpu::light_proj(sun, [0.0, 0.0, 0.0], radius, depth);
        let eye = v.eye();
        let (sp, cp) = self.cam.pitch.to_radians().sin_cos();
        let horizon = if sp > 1e-3 { 1.0 - 2.0 * (h / 2.0 - v.d * cp / sp) / h } else { -10.0 };
        let shadows = show_buildings && self.rise > 0.05 && !chunks.is_empty();
        let pid_of = |id: u64| self.building(id).map(|b| b.pid).unwrap_or(0);
        let tilted = self.cam.pitch > 1.0;
        let wire_a = if night { 0.55 } else { 0.85 };
        let globals = Globals {
            vp: gpu::to_gpu(&gpu::view_proj(&v)),
            light_vp: gpu::to_gpu(&light),
            eye: [eye[0] as f32, eye[1] as f32, eye[2] as f32, v.d as f32],
            sun: [sun[0] as f32, sun[1] as f32, sun[2] as f32, if night { 0.16 } else { 0.4 }],
            sky_top: if night { [0.03, 0.04, 0.09, 1.0] } else { [0.36, 0.57, 0.86, 1.0] },
            haze: if night { [0.09, 0.11, 0.16, 1.0] } else { [0.80, 0.86, 0.92, 1.0] },
            fog: [if tilted { (v.d * 1.9) as f32 } else { 1e9 }, if tilted { (v.d * 6.0) as f32 } else { 2e9 }, self.rise, if night { 1.0 } else { 0.0 }],
            view: [0.0, 0.0, self.frame_scale_card(), horizon as f32],
            ids: [pid_of(self.hover), pid_of(self.selected), 0, 0],
            look: [if night { 0.84 } else { 0.72 }, wire_a, self.elev as f32, if night { 0.35 } else { 0.7 }],
            shadow_at: [0.0, 0.0, radius as f32, if shadows { 1.0 } else { 0.0 }],
            ambient: if night { [0.62, 0.68, 0.85, 0.5] } else { [1.0, 0.99, 0.97, 0.8] },
            accent: [accent[0], accent[1], accent[2], 1.0],
            wire: if night { [0.62, 0.66, 0.74, 1.0] } else { [0.16, 0.17, 0.19, 1.0] },
            pal: crate::vmesh::table(night, accent),
        };
        let plain = if vector_tiles.is_some() {
            let l = crate::style::palette(night).land;
            [l[0] as f32 / 255.0, l[1] as f32 / 255.0, l[2] as f32 / 255.0]
        } else {
            MapView::paper(night)
        };
        let vector = vector_tiles.unwrap_or_default();
        // a new version when anything drawn differs
        let mut hs = std::collections::hash_map::DefaultHasher::new();
        bytemuck::bytes_of(&globals).hash(&mut hs);
        for g in &items {
            (g.cell, g.stamp, g.tex.as_ref().map(|t| t.0)).hash(&mut hs);
        }
        for c in &chunks {
            (c.id, c.stamp).hash(&mut hs);
        }
        for t in &vector {
            (t.key, Arc::as_ptr(&t.mesh) as usize, t.alpha.to_bits()).hash(&mut hs);
        }
        (w.to_bits(), h.to_bits()).hash(&mut hs);
        let hash = hs.finish();
        if hash != self.scene_hash {
            self.scene_hash = hash;
            self.scene_version += 1;
        }
        self.stats.tris = chunks.iter().map(|c| c.mesh.idx.len() / 3).sum();
        self.stats.buildings = self.store.count();
        if let Ok(mut s) = self.scene.lock() {
            s.frame = Some(Frame3d { vector, globals, ground: items, chunks, plain, shadows });
        }
        let scene: Arc<std::sync::Mutex<dyn chebrium::scene::Scene>> = self.scene.clone();
        SceneLayer { scene, version: self.scene_version, dest: [self.ox, self.oy, w as f32, h as f32], ground: plain }
    }

    /// Is the view one the vector map draws itself: our own map, seen from above, not on its way to 3D?
    fn flat_vector(&self) -> bool {
        self.tiles.source == crate::tiles::Source::Vector && self.tiles_on && self.rise < 0.01 && self.cam.pitch < 0.5 && !self.three_d
    }

    /// The vector tiles this view shows, the coarse ones first. A tile that has not come yet is stood in for by the
    /// coarser tile that has (and by finer ones when zooming out), so the map is never bare and nothing blinks.
    fn vector_tiles(&mut self, v: &View, ppm: f64) -> Option<Vec<VecItem>> {
        let n_of = |z: u8| (1u64 << z) as f64;
        let zt = ((self.cam.zoom + 0.3).floor().max(0.0) as u8).min(crate::vector::MAX_ZOOM);
        let n = n_of(zt);
        // the area on the screen, in tiles
        let (w, h) = (v.w, v.h);
        let mut x = (f64::MAX, f64::MIN);
        let mut y = (f64::MAX, f64::MIN);
        for (sx, sy) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] {
            let m = v.screen_to_merc(sx, sy)?;
            x = (x.0.min(m[0]), x.1.max(m[0]));
            y = (y.0.min(m[1]), y.1.max(m[1]));
        }
        let (tx0, tx1) = ((x.0 * n).floor() as i64, (x.1 * n).floor() as i64);
        let (ty0, ty1) = (((y.0 * n).floor() as i64).max(0), ((y.1 * n).floor() as i64).min(n as i64 - 1));
        if (tx1 - tx0 + 1) * (ty1 - ty0 + 1) > 400 {
            return None;
        }
        let ctr = [self.cam.center[0] * n, self.cam.center[1] * n];
        // (key with the unwrapped column, for where it stands; the key proper wraps)
        let mut need: Vec<(f64, i64, i64)> = Vec::new();
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                need.push((((tx as f64 + 0.5 - ctr[0]).powi(2) + (ty as f64 + 0.5 - ctr[1]).powi(2)), tx, ty));
            }
        }
        need.sort_by(|a, b| a.0.total_cmp(&b.0));
        let wrap = |tx: i64, z: u8| tx.rem_euclid(1i64 << z) as u32;
        // ask for them, then for the coarser ones above them (for the next zoom out)
        let mut ask: Vec<crate::tiles::Key> = need.iter().map(|&(_, tx, ty)| (zt, wrap(tx, zt), ty as u32)).collect();
        if zt > 0 {
            let mut up: Vec<crate::tiles::Key> = Vec::new();
            for &(_, tx, ty) in &need {
                let k = (zt - 1, wrap(tx >> 1, zt - 1), (ty >> 1) as u32);
                if !up.contains(&k) {
                    up.push(k);
                }
            }
            ask.extend(up);
        }
        crate::vmesh::want(&ask);

        // what is drawn: per needed tile its own mesh, else the nearest coarser one, else finer ones
        let mut drawn: Vec<(u8, i64, i64)> = Vec::new();
        let mut seen: HashSet<(u8, i64, i64)> = HashSet::new();
        let mut push = |z: u8, tx: i64, ty: i64, drawn: &mut Vec<(u8, i64, i64)>| {
            if seen.insert((z, tx, ty)) {
                drawn.push((z, tx, ty));
            }
        };
        for &(_, tx, ty) in &need {
            if crate::vmesh::get((zt, wrap(tx, zt), ty as u32)).is_some() {
                push(zt, tx, ty, &mut drawn);
                continue;
            }
            let mut found = false;
            for up in 1..=zt.min(10) {
                let (z, ax, ay) = (zt - up, tx >> up, ty >> up);
                if crate::vmesh::get((z, wrap(ax, z), ay as u32)).is_some() {
                    push(z, ax, ay, &mut drawn);
                    found = true;
                    break;
                }
            }
            if !found && zt < crate::vector::MAX_ZOOM {
                for down in 1..=2u8.min(crate::vector::MAX_ZOOM - zt) {
                    let z = zt + down;
                    let k = 1i64 << down;
                    for j in 0..k {
                        for i in 0..k {
                            let (cx, cy) = (tx * k + i, ty * k + j);
                            if crate::vmesh::get((z, wrap(cx, z), cy as u32)).is_some() {
                                push(z, cx, cy, &mut drawn);
                            }
                        }
                    }
                }
            }
        }
        // the coarse first, the fine over them
        drawn.sort_by_key(|d| d.0);
        // the hills: light and shade over each tile, from the elevation tiles (fetched for what is on the screen)
        let hills = self.terrain_on && self.cam.zoom >= 6.0;
        let heights = if hills { self.terrain.heights() } else { crate::terrain::Heights::flat() };
        if hills {
            let mut dem: Vec<crate::terrain::Key> = Vec::new();
            for &(z, tx, ty) in &drawn {
                let dz = z.min(crate::terrain::DEM_ZOOM);
                let up = z - dz;
                let k = (dz, wrap(tx, z) >> up, (ty as u32) >> up);
                if !dem.contains(&k) {
                    dem.push(k);
                }
            }
            self.terrain.want(&dem);
        }
        let mut out = Vec::with_capacity(drawn.len() * 2);
        let mut fading = false;
        for (z, tx, ty) in drawn {
            let Some(mesh) = crate::vmesh::get((z, wrap(tx, z), ty as u32)) else { continue };
            let size = 1.0 / n_of(z);
            let s = size * v.ws;
            let ox = (tx as f64 * size - self.cam.center[0]) * v.ws;
            let oy = (ty as f64 * size - self.cam.center[1]) * v.ws;
            let model = gpu::to_gpu(&[[s, 0.0, 0.0, ox], [0.0, s, 0.0, oy], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);
            let alpha = self.fade_of((z, wrap(tx, z), ty as u32), &mut fading);
            out.push(VecItem { key: (z, wrap(tx, z), ty as u32), mesh, model, ppm: ppm as f32, alpha });
            if hills && !heights.is_flat() {
                let key = (z, wrap(tx, z), ty as u32);
                let stamp = heights.stamp(z, key.1, key.2);
                let shade = match self.shade.get(&key) {
                    Some((s, m)) if *s == stamp => m.clone(),
                    _ => {
                        let m = Arc::new(crate::vmesh::shade(key, &heights));
                        self.shade.insert(key, (stamp, m.clone()));
                        m
                    }
                };
                if !shade.is_empty() {
                    // (its own key on the card: the tile's number plus a hundred in the zoom)
                    out.push(VecItem { key: (100 + z, key.1, key.2), mesh: shade, model, ppm: ppm as f32, alpha });
                }
            }
        }
        if self.shade.len() > 600 {
            self.shade.clear();
        }
        // (the frames go on while a tile is fading in)
        self.fading = fading;
        // the route, as a line over the map: its own little square of the world
        if let Some(line) = &self.route {
            let s = line.size * v.ws;
            let (ox, oy) = ((line.origin[0] - self.cam.center[0]) * v.ws, (line.origin[1] - self.cam.center[1]) * v.ws);
            let model = gpu::to_gpu(&[[s, 0.0, 0.0, ox], [0.0, s, 0.0, oy], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);
            out.push(VecItem { key: (200, (line.id & 0xffff_ffff) as u32, 0), mesh: line.mesh.clone(), model, ppm: ppm as f32, alpha: 1.0 });
        }
        Some(out)
    }

    /// How much of a vector tile shows: it fades in over a quarter of a second after it was first drawn.
    fn fade_of(&mut self, k: crate::tiles::Key, fading: &mut bool) -> f32 {
        const SECS: f32 = 0.25;
        let t = self.tile_seen.entry(k).or_insert_with(std::time::Instant::now);
        let a = (t.elapsed().as_secs_f32() / SECS).min(1.0);
        if a < 1.0 {
            *fading = true;
        }
        if self.tile_seen.len() > 2000 {
            self.tile_seen.clear();
        }
        // (a smooth ease)
        a * a * (3.0 - 2.0 * a)
    }

    /// Device pixels per logical pixel of the card's frame (wires keep their width on sharp screens).
    fn frame_scale_card(&self) -> f32 {
        self.card_scale.max(1.0)
    }
}
