//! The map drawn on the processor, in bands of rows on all cores.
//!
//! - The ground: every screen row of a tilted view lies at one depth, so along a row the map is an affine strip of the
//!   tiles (like "mode 7"): one ground point and one step per row, a tile level per row by how much ground a pixel
//!   covers there, bilinear sampling, parents (scaled up) where a tile is still missing, haze far away.
//! - Shadows: each prism's shadow (its base swept away from the sun) darkens the ground.
//! - Buildings: prisms (walls + roof) as triangles, clipped at the near plane, filled with a depth buffer, lit by the
//!   sun per wall, a little darker towards the ground, an id per face for picking and for the light rim along edges.
//!
//! Output: premultiplied BGRA (opaque) pixels for a `Pic`, and the id of what is under every pixel.

use crate::buildings::{Building, SUN};
use crate::camera::View;
use crate::geo;
use crate::tiles::{Key, Snapshot, Tile, SIDE};
use std::collections::HashMap;

/// Colours of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    /// where there is no tile (yet)
    pub ground: [f32; 3],
    pub sky_top: [f32; 3],
    pub haze: [f32; 3],
    pub wall: [f32; 3],
    pub roof: [f32; 3],
    pub accent: [f32; 3],
    pub rim: [f32; 3],
    pub rim_a: f32,
    /// what the ground is multiplied by in shadow
    pub shadow: f32,
}

impl Look {
    pub fn new(dark: bool, accent: [f32; 3]) -> Look {
        if dark {
            Look {
                dark,
                ground: [0.13, 0.14, 0.16],
                sky_top: [0.05, 0.07, 0.12],
                haze: [0.12, 0.14, 0.19],
                wall: [0.33, 0.36, 0.43],
                roof: [0.50, 0.54, 0.62],
                accent,
                rim: [0.78, 0.86, 1.0],
                rim_a: 0.38,
                shadow: 0.62,
            }
        } else {
            Look {
                dark,
                ground: [0.93, 0.92, 0.89],
                sky_top: [0.62, 0.76, 0.93],
                haze: [0.86, 0.90, 0.95],
                wall: [0.87, 0.86, 0.84],
                roof: [0.985, 0.98, 0.97],
                accent,
                rim: [1.0, 1.0, 1.0],
                rim_a: 0.62,
                shadow: 0.80,
            }
        }
    }
}

pub struct Scene<'a> {
    pub view: View,
    /// None: the tile layer is off (plain ground)
    pub tiles: Option<&'a Snapshot>,
    pub buildings: Vec<&'a Building>,
    /// building ids to light up
    pub hover: u64,
    pub selected: u64,
    pub look: Look,
    /// how far the buildings have risen out of the ground (0..1: they grow when the 3D view is switched on)
    pub rise: f32,
    /// the last frame, whose buffers are used again when the size is the same
    pub recycle: Option<Frame>,
    /// the ground of an earlier frame of exactly this view (only the buildings are drawn again)
    pub ground: Option<&'a [u32]>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub ms: f32,
    pub tris: usize,
    pub buildings: usize,
}

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// per pixel: 0 = ground, else (index into `owners` + 1) << 8 | face
    pub ids: Vec<u32>,
    pub owners: Vec<u64>,
    /// tiles that were missing, most wanted first
    pub wanted: Vec<Key>,
    pub used: Vec<Key>,
    pub stats: Stats,
    /// the ground before shadows and buildings (only when it was drawn this time and something went over it)
    pub ground: Option<Vec<u32>>,
}

impl Frame {
    /// The building under a pixel.
    pub fn pick(&self, x: usize, y: usize) -> Option<u64> {
        if x >= self.w || y >= self.h {
            return None;
        }
        let id = self.ids[y * self.w + x] >> 8;
        (id > 0).then(|| self.owners[id as usize - 1])
    }

    /// The pixels as the bytes a `Pic` takes (BGRA).
    pub fn bytes(&self) -> Vec<u8> {
        // (little-endian: 0xAARRGGBB is B, G, R, A in memory)
        bytemuck::cast_slice::<u32, u8>(&self.px).to_vec()
    }
}

#[inline]
fn pack(c: [f32; 3]) -> u32 {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    0xFF00_0000 | q(c[0]) << 16 | q(c[1]) << 8 | q(c[2])
}

#[inline]
fn mix_px(c: u32, to: [f32; 3], t: f32) -> u32 {
    mix_packed(c, pack(to), (t.clamp(0.0, 1.0) * 256.0) as u32)
}

/// `c` towards `to` by `w`/256, two channels at a time.
#[inline]
fn mix_packed(c: u32, to: u32, w: u32) -> u32 {
    let rb = ((c & 0x00FF_00FF) * (256 - w) + (to & 0x00FF_00FF) * w) >> 8 & 0x00FF_00FF;
    let g = ((c & 0x0000_FF00) * (256 - w) + (to & 0x0000_FF00) * w) >> 8 & 0x0000_FF00;
    0xFF00_0000 | rb | g
}

/// floor() without the library call (the baseline x86-64 target has no rounding instruction).
#[inline]
fn floor64(x: f64) -> i64 {
    let i = x as i64;
    if (i as f64) > x {
        i - 1
    } else {
        i
    }
}

#[inline]
fn floor32(x: f32) -> i32 {
    let i = x as i32;
    if (i as f32) > x {
        i - 1
    } else {
        i
    }
}

#[inline]
fn scale_px(c: u32, k: f32) -> u32 {
    let w = (k.clamp(0.0, 1.0) * 256.0) as u32;
    let rb = ((c & 0x00FF_00FF) * w >> 8) & 0x00FF_00FF;
    let g = ((c & 0x0000_FF00) * w >> 8) & 0x0000_FF00;
    0xFF00_0000 | rb | g
}

/// Bilinear sample of a tile at texel coordinates (0..256, texel centres at +0.5), clamped at the edges.
#[inline]
fn bilinear(t: &Tile, x: f32, y: f32) -> u32 {
    // (a sharper tile has more texels in the same 0..256)
    let up = t.side as f32 / SIDE as f32;
    let (x, y) = (x * up - 0.5, y * up - 0.5);
    let (fx, fy) = (floor32(x), floor32(y));
    let (wx, wy) = (((x - fx as f32) * 256.0) as u32, ((y - fy as f32) * 256.0) as u32);
    let side = t.side;
    let max = side as i32 - 1;
    let (x0, y0) = (fx.clamp(0, max) as usize, fy.clamp(0, max) as usize);
    let (x1, y1) = ((fx + 1).clamp(0, max) as usize, (fy + 1).clamp(0, max) as usize);
    let p = &t.px;
    let (a, b, c, d) = (p[y0 * side + x0], p[y0 * side + x1], p[y1 * side + x0], p[y1 * side + x1]);
    let lerp = |a: u32, b: u32, w: u32| -> u32 {
        // two channels at a time (R and B, then G)
        let rb = ((a & 0x00FF_00FF) * (256 - w) + (b & 0x00FF_00FF) * w) >> 8 & 0x00FF_00FF;
        let g = ((a & 0x0000_FF00) * (256 - w) + (b & 0x0000_FF00) * w) >> 8 & 0x0000_FF00;
        rb | g
    };
    0xFF00_0000 | lerp(lerp(a, b, wx), lerp(c, d, wx), wy)
}

#[inline]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a band of rows learnt about tiles.
#[derive(Default)]
struct TileNotes {
    wanted: HashMap<Key, f32>,
    used: HashMap<Key, ()>,
}

/// Draw one row of ground into `out`.
fn ground_row(s: &Scene, j: usize, out: &mut [u32], notes: &mut TileNotes) {
    let v = &s.view;
    let look = &s.look;
    let w = out.len();
    let (sp, cp) = v.cam.pitch.to_radians().sin_cos();
    let (sb, cb) = v.cam.bearing.to_radians().sin_cos();
    let b = j as f64 + 0.5 - v.h / 2.0;
    let den = v.d * cp + b * sp;
    let plain = pack(look.ground);
    if den <= v.d * 0.02 {
        // over the horizon: the sky
        let t = (j as f32 / ((v.h / 2.0 - v.d * cp / sp.max(1e-6)) as f32).max(1.0)).clamp(0.0, 1.0);
        let c = [0, 1, 2].map(|i| look.sky_top[i] + (look.haze[i] - look.sky_top[i]) * t);
        out.fill(pack(c));
        return;
    }
    let vv = b * v.d / den;
    let k = (v.d - vv * sp) / v.d;
    let fog = if v.cam.pitch > 0.5 { smoothstep(1.7, 4.6, k as f32) * 0.92 } else { 0.0 };
    let Some(tiles) = s.tiles else {
        out.fill(if fog > 0.0 { mix_px(plain, look.haze, fog) } else { plain });
        return;
    };
    let deep = v.d * v.d * cp / (den * den);
    let fp = (k * deep).sqrt().max(1e-9);
    let tz = (v.cam.zoom - fp.log2()).round().clamp(0.0, geo::MAX_TILE_ZOOM as f64) as u8;
    let n = 1i64 << tz;
    let size = geo::TILE * n as f64;
    let q = size / v.ws;
    let (tcx, tcy) = (v.cam.center[0] * size, v.cam.center[1] * size);
    let a0 = 0.5 - v.w / 2.0;
    let (tx0, ty0) = (tcx + (a0 * k * cb - vv * sb) * q, tcy + (a0 * k * sb + vv * cb) * q);
    let (dtx, dty) = (k * cb * q, k * sb * q);
    // exactly one texel per pixel with no turn: copy texels, no blur
    let crisp = v.cam.pitch == 0.0 && v.cam.bearing == 0.0 && (dtx - 1.0).abs() < 1e-6;
    let (haze, fog_w) = (pack(look.haze), (fog.clamp(0.0, 1.0) * 256.0) as u32);
    // the row goes tile by tile: one lookup per tile, then a run of pixels in plain f32 steps inside it
    let mut i = 0usize;
    while i < w {
        let (tx, ty) = (tx0 + i as f64 * dtx, ty0 + i as f64 * dty);
        let (ix, iy) = (floor64(tx * (1.0 / geo::TILE)), floor64(ty * (1.0 / geo::TILE)));
        // texel position inside this tile (level tz) and how many pixels stay in it
        let (fx, fy) = (tx - ix as f64 * geo::TILE, ty - iy as f64 * geo::TILE);
        let left = |f: f64, d: f64| if d > 1e-12 { (geo::TILE - f) / d } else if d < -1e-12 { f / -d } else { f64::MAX };
        let run = (left(fx, dtx).min(left(fy, dty)).ceil().max(1.0) as usize).min(w - i);
        let mut hit: Option<(&Tile, f32, f32, f32)> = None;
        if (0..n).contains(&iy) {
            let wx = ix.rem_euclid(n) as u32;
            let iy = iy as u32;
            for up in 0..=tz.min(10) {
                let key = (tz - up, wx >> up, iy >> up);
                if let Some(t) = tiles.get(&key) {
                    notes.used.insert(key, ());
                    // where this tile of level tz sits inside the found one, in texels of level tz
                    let mask = (1u32 << up) - 1;
                    let (ox, oy) = (((wx & mask) as f64 * geo::TILE) as f32, ((iy & mask) as f64 * geo::TILE) as f32);
                    hit = Some((t.as_ref(), 1.0 / (1u32 << up) as f32, ox, oy));
                    break;
                }
            }
            if hit.as_ref().map_or(true, |h| h.1 < 1.0) {
                // nearest to the middle of the view (on the ground) first
                let (dx, dy) = (ix as f64 + 0.5 - tcx / geo::TILE, iy as f64 + 0.5 - tcy / geo::TILE);
                let dist = ((dx * dx + dy * dy).sqrt() / n as f64) as f32;
                let e = notes.wanted.entry((tz, wx, iy)).or_insert(f32::MAX);
                *e = e.min(dist);
            }
        }
        let span = &mut out[i..i + run];
        match hit {
            Some((t, k, ox, oy)) => {
                let (mut lx, mut ly) = ((ox + fx as f32) * k, (oy + fy as f32) * k);
                let (sx, sy) = ((dtx as f32) * k, (dty as f32) * k);
                if crisp && k == 1.0 && t.side == SIDE {
                    for o in span.iter_mut() {
                        *o = t.px[(ly as usize).min(SIDE - 1) * SIDE + (lx as usize).min(SIDE - 1)];
                        lx += sx;
                    }
                } else {
                    for o in span.iter_mut() {
                        *o = bilinear(t, lx, ly);
                        lx += sx;
                        ly += sy;
                    }
                }
            }
            None => span.fill(plain),
        }
        if fog_w > 0 {
            for o in span.iter_mut() {
                *o = mix_packed(*o, haze, fog_w);
            }
        }
        i += run;
    }
}

/// A triangle on the screen: x, y, 1/depth per corner, an attribute (height along the wall), its colour and id.
#[derive(Clone, Copy)]
struct Tri {
    p: [[f32; 3]; 3],
    t: [f32; 3],
    rgb: [f32; 3],
    id: u32,
}

const NEAR: f64 = 2.0;

/// Clip a camera-space triangle (with an attribute per corner) at the near plane and put it on the screen.
fn emit(v: &View, c: [[f64; 3]; 3], t: [f32; 3], rgb: [f32; 3], id: u32, out: &mut Vec<Tri>) {
    let to_screen = |p: [f64; 3]| -> [f32; 3] {
        let k = v.d / p[2];
        [(v.w / 2.0 + p[0] * k) as f32, (v.h / 2.0 + p[1] * k) as f32, (1.0 / p[2]) as f32]
    };
    if c.iter().all(|p| p[2] >= NEAR) {
        out.push(Tri { p: [to_screen(c[0]), to_screen(c[1]), to_screen(c[2])], t, rgb, id });
        return;
    }
    if c.iter().all(|p| p[2] < NEAR) {
        return;
    }
    // Sutherland-Hodgman against depth >= NEAR
    let mut poly: Vec<([f64; 3], f32)> = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b) = ((c[i], t[i]), (c[(i + 1) % 3], t[(i + 1) % 3]));
        let (ina, inb) = (a.0[2] >= NEAR, b.0[2] >= NEAR);
        if ina {
            poly.push(a);
        }
        if ina != inb {
            let s = (NEAR - a.0[2]) / (b.0[2] - a.0[2]);
            let p = [a.0[0] + (b.0[0] - a.0[0]) * s, a.0[1] + (b.0[1] - a.0[1]) * s, NEAR];
            poly.push((p, a.1 + (b.1 - a.1) * s as f32));
        }
    }
    for i in 1..poly.len().saturating_sub(1) {
        let (a, b, d) = (poly[0], poly[i], poly[i + 1]);
        out.push(Tri { p: [to_screen(a.0), to_screen(b.0), to_screen(d.0)], t: [a.1, b.1, d.1], rgb, id });
    }
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The buildings and their shadows as screen triangles.
fn prisms(s: &Scene, owners: &mut Vec<u64>) -> (Vec<Tri>, Vec<Tri>) {
    let v = &s.view;
    let look = &s.look;
    let (_, lat) = geo::to_lonlat(v.cam.center);
    let ppm = v.ws / geo::metres_per_unit(lat);
    let eye = v.eye();
    // the sun stands 48 degrees high: shadows run away from it, about 0.9 of a building's height long
    let sun_len = (SUN[0] * SUN[0] + SUN[1] * SUN[1]).sqrt();
    let reach = 1.0 / 48f64.to_radians().tan();
    let away = [-SUN[0] / sun_len * reach, -SUN[1] / sun_len * reach];
    let (mut tris, mut shadows) = (Vec::new(), Vec::new());
    let margin = 0.25 * v.w.max(v.h);
    let mut cam_b: Vec<[f64; 3]> = Vec::new();
    let mut cam_t: Vec<[f64; 3]> = Vec::new();
    let mut flat: Vec<[f64; 2]> = Vec::new();
    for b in &s.buildings {
        let (top, bottom) = (b.height as f64 * ppm * s.rise as f64, b.min as f64 * ppm * s.rise as f64);
        // a quick look at the box first
        let o0 = v.offset([b.bbox[0], b.bbox[1]]);
        let o1 = v.offset([b.bbox[2], b.bbox[3]]);
        let corners = [[o0[0], o0[1]], [o1[0], o0[1]], [o1[0], o1[1]], [o0[0], o1[1]]];
        let mut any_front = false;
        let mut sb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut all_front = true;
        for c in corners {
            for z in [0.0, top] {
                let p = v.to_camera(c[0], c[1], z);
                if p[2] < NEAR {
                    all_front = false;
                    continue;
                }
                any_front = true;
                let k = v.d / p[2];
                let (x, y) = (v.w / 2.0 + p[0] * k, v.h / 2.0 + p[1] * k);
                sb = [sb[0].min(x), sb[1].min(y), sb[2].max(x), sb[3].max(y)];
            }
        }
        if !any_front {
            continue;
        }
        // shadows reach out of the box: allow for them
        let pad = top * 1.2;
        if all_front && (sb[2] < -margin - pad || sb[0] > v.w + margin + pad || sb[3] < -margin || sb[1] > v.h + margin + pad) {
            continue;
        }
        if all_front && (sb[2] - sb[0]).max(sb[3] - sb[1]) < 0.6 {
            continue; // smaller than a pixel
        }
        owners.push(b.id);
        let bi = owners.len() as u32;
        let base = mix3(look.wall, look.wall.map(|c| c * 0.9), (b.tone * 0.5 + 0.5) * 0.5);
        let roof = mix3(look.roof, look.roof.map(|c| c * 0.95), (b.tone * 0.5 + 0.5) * 0.6);
        let lit = if b.id == s.selected { 0.6 } else if b.id == s.hover { 0.38 } else { 0.0 };
        let (base, roof) = if lit > 0.0 { (mix3(base, look.accent, lit), mix3(roof, look.accent, lit)) } else { (base, roof) };
        let n = b.ring.len();
        cam_b.clear();
        cam_t.clear();
        flat.clear();
        for m in &b.ring {
            let o = v.offset(*m);
            flat.push(o);
            cam_b.push(v.to_camera(o[0], o[1], bottom));
            cam_t.push(v.to_camera(o[0], o[1], top));
        }
        // walls that face the camera
        for i in 0..n {
            let j = (i + 1) % n;
            let (p, q) = (flat[i], flat[j]);
            let (nx, ny) = (q[1] - p[1], -(q[0] - p[0]));
            let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            if nx * (eye[0] - mid[0]) + ny * (eye[1] - mid[1]) <= 0.0 {
                continue;
            }
            let shade = 0.62 + 0.38 * b.light[i];
            let rgb = base.map(|c| c * shade);
            let id = bi << 8 | (i as u32 % 255 + 1);
            emit(v, [cam_b[i], cam_b[j], cam_t[j]], [0.0, 0.0, 1.0], rgb, id, &mut tris);
            emit(v, [cam_b[i], cam_t[j], cam_t[i]], [0.0, 1.0, 1.0], rgb, id, &mut tris);
        }
        // the roof, when the camera is above it
        if eye[2] > top {
            for t in &b.tris {
                let c = [cam_t[t[0] as usize], cam_t[t[1] as usize], cam_t[t[2] as usize]];
                emit(v, c, [1.0; 3], roof, bi << 8, &mut tris);
            }
        }
        // the shadow on the ground: the base swept away from the sun by the height
        if bottom < 0.5 * ppm + 0.5 {
            let sv = [away[0] * top, away[1] * top];
            let ground = |p: [f64; 2]| v.to_camera(p[0], p[1], 0.0);
            for i in 0..n {
                let j = (i + 1) % n;
                let (p, q) = (flat[i], flat[j]);
                let (nx, ny) = (q[1] - p[1], -(q[0] - p[0]));
                if nx * sv[0] + ny * sv[1] <= 0.0 {
                    continue;
                }
                let (ps, qs) = ([p[0] + sv[0], p[1] + sv[1]], [q[0] + sv[0], q[1] + sv[1]]);
                emit(v, [ground(p), ground(q), ground(qs)], [0.0; 3], [0.0; 3], 0, &mut shadows);
                emit(v, [ground(p), ground(qs), ground(ps)], [0.0; 3], [0.0; 3], 0, &mut shadows);
            }
            for t in &b.tris {
                let c = [t[0], t[1], t[2]].map(|k| {
                    let p = flat[k as usize];
                    ground([p[0] + sv[0], p[1] + sv[1]])
                });
                emit(v, c, [0.0; 3], [0.0; 3], 0, &mut shadows);
            }
        }
    }
    (tris, shadows)
}

/// The pixel spans of a triangle's rows inside rows `y0..y1`: calls `f(row, x_first, x_last)` for each.
#[inline]
fn spans(t: &Tri, y0: usize, y1: usize, w: usize, mut f: impl FnMut(usize, usize, usize)) {
    let [a, b, c] = t.p;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if area.abs() < 1e-4 {
        return;
    }
    let (b, c) = if area < 0.0 { (c, b) } else { (b, c) };
    let miny = a[1].min(b[1]).min(c[1]);
    let maxy = a[1].max(b[1]).max(c[1]);
    let minx = a[0].min(b[0]).min(c[0]);
    let maxx = a[0].max(b[0]).max(c[0]);
    if maxx < 0.0 || minx > w as f32 {
        return;
    }
    let r0 = ((miny - 0.5).ceil().max(y0 as f32)) as usize;
    let r1 = ((maxy - 0.5).floor().min(y1 as f32 - 1.0)) as isize;
    if r1 < r0 as isize {
        return;
    }
    let edges = [(a, b), (b, c), (c, a)];
    for row in r0..=r1 as usize {
        let py = row as f32 + 0.5;
        let (mut xl, mut xr) = (minx, maxx);
        let mut empty = false;
        for (p, q) in edges {
            // inside when (q.x - p.x)(py - p.y) - (q.y - p.y)(x - p.x) >= 0
            let a = q[1] - p[1];
            let cst = (q[0] - p[0]) * (py - p[1]) + a * p[0];
            if a > 0.0 {
                xr = xr.min(cst / a);
            } else if a < 0.0 {
                xl = xl.max(cst / a);
            } else if cst < 0.0 {
                empty = true;
            }
        }
        if empty || xr < xl {
            continue;
        }
        let i0 = (xl - 0.5).ceil().max(0.0) as usize;
        let i1 = (xr - 0.5).floor().min(w as f32 - 1.0);
        if i1 < i0 as f32 {
            continue;
        }
        f(row, i0, i1 as usize);
    }
}

/// Plane through three corner values: value at (x, y) = v0 + gx * (x - x0) + gy * (y - y0).
#[inline]
fn plane(t: &Tri, val: [f32; 3]) -> (f32, f32, f32) {
    let [a, b, c] = t.p;
    let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    let gx = ((val[1] - val[0]) * (c[1] - a[1]) - (val[2] - val[0]) * (b[1] - a[1])) / det;
    let gy = ((val[2] - val[0]) * (b[0] - a[0]) - (val[1] - val[0]) * (c[0] - a[0])) / det;
    (val[0] - gx * a[0] - gy * a[1], gx, gy)
}

/// One band of rows: the ground, or the ground drawn before (`cached`).
fn ground_band(s: &Scene, y0: usize, y1: usize, w: usize, px: &mut [u32], notes: &mut TileNotes) {
    match s.ground {
        Some(g) if g.len() >= y1 * w => px.copy_from_slice(&g[y0 * w..y1 * w]),
        _ => {
            for j in y0..y1 {
                ground_row(s, j, &mut px[(j - y0) * w..(j - y0 + 1) * w], notes);
            }
        }
    }
}

/// One band of rows: shadows, then buildings.
#[allow(clippy::too_many_arguments)]
fn objects_band(s: &Scene, y0: usize, y1: usize, w: usize, px: &mut [u32], ids: &mut [u32], tris: &[Tri], shadows: &[Tri]) {
    ids.fill(0);
    if !shadows.is_empty() {
        let mut mask = vec![false; (y1 - y0) * w];
        for t in shadows {
            spans(t, y0, y1, w, |row, i0, i1| mask[(row - y0) * w + i0..=(row - y0) * w + i1].fill(true));
        }
        let k = s.look.shadow;
        for (p, m) in px.iter_mut().zip(&mask) {
            if *m {
                *p = scale_px(*p, k);
            }
        }
    }
    if tris.is_empty() {
        return;
    }
    let mut z = vec![0f32; (y1 - y0) * w];
    for t in tris {
        let (z0, zx, zy) = plane(t, [t.p[0][2], t.p[1][2], t.p[2][2]]);
        let (a0, ax, ay) = plane(t, t.t);
        let rgb = t.rgb;
        spans(t, y0, y1, w, |row, i0, i1| {
            let py = row as f32 + 0.5;
            let base = (row - y0) * w;
            for i in i0..=i1 {
                let pxf = i as f32 + 0.5;
                let d = z0 + zx * pxf + zy * py;
                let k = base + i;
                if d > z[k] {
                    z[k] = d;
                    let a = (a0 + ax * pxf + ay * py).clamp(0.0, 1.0);
                    // a little darker towards the ground
                    let ao = 0.80 + 0.20 * a;
                    px[k] = pack([rgb[0] * ao, rgb[1] * ao, rgb[2] * ao]);
                    ids[k] = t.id;
                }
            }
        });
    }
}

/// A light line along the edges of faces and buildings (the glass rim).
fn rims(look: &Look, w: usize, y0: usize, y1: usize, ids: &[u32], px: &mut [u32]) {
    let h = ids.len() / w.max(1);
    for y in y0..y1 {
        for x in 0..w {
            let k = y * w + x;
            let id = ids[k];
            if id == 0 {
                continue;
            }
            let left = if x > 0 { ids[k - 1] } else { id };
            let up = if y > 0 { ids[k - w] } else { id };
            let right = if x + 1 < w { ids[k + 1] } else { id };
            let down = if y + 1 < h { ids[k + w] } else { id };
            let edge = left != id || up != id || right == 0 || down == 0;
            if edge {
                let o = (y - y0) * w + x;
                px[o] = mix_px(px[o], look.rim, look.rim_a);
            }
        }
    }
}

fn threads() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let env = std::env::var("MEMRIUM_MAPS_THREADS").ok().and_then(|v| v.parse().ok());
        env.unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)).clamp(1, 16)
    })
}

pub fn render(s: &mut Scene) -> Frame {
    let started = std::time::Instant::now();
    let (w, h) = (s.view.w.max(1.0) as usize, s.view.h.max(1.0) as usize);
    let (mut px, mut ids) = match s.recycle.take() {
        Some(f) if f.px.len() == w * h => (f.px, f.ids),
        _ => (vec![0u32; w * h], vec![0u32; w * h]),
    };
    let s: &Scene = s;
    let n = threads().min(h);
    let rows = h.div_ceil(n);
    let mut notes: Vec<TileNotes> = (0..n).map(|_| TileNotes::default()).collect();
    // the ground on all cores, the buildings made into triangles meanwhile on one more
    let (tris, shadows, owners) = std::thread::scope(|scope| {
        let objects = scope.spawn(move || {
            let mut owners = Vec::new();
            let (t, sh) = if s.buildings.is_empty() { (Vec::new(), Vec::new()) } else { prisms(s, &mut owners) };
            (t, sh, owners)
        });
        for ((i, pxb), note) in px.chunks_mut(rows * w).enumerate().zip(notes.iter_mut()) {
            scope.spawn(move || {
                let y0 = i * rows;
                ground_band(s, y0, (y0 + rows).min(h), w, pxb, note);
            });
        }
        objects.join().unwrap_or_default()
    });
    // the bare ground is kept when buildings go over it: a frame that only lights another building starts from it
    let ground = (s.ground.is_none() && (!tris.is_empty() || !shadows.is_empty())).then(|| px.clone());
    if tris.is_empty() && shadows.is_empty() {
        ids.fill(0);
    } else {
        std::thread::scope(|scope| {
            for (i, (pxb, idb)) in px.chunks_mut(rows * w).zip(ids.chunks_mut(rows * w)).enumerate() {
                let (tris, shadows) = (&tris, &shadows);
                scope.spawn(move || {
                    let y0 = i * rows;
                    objects_band(s, y0, (y0 + rows).min(h), w, pxb, idb, tris, shadows);
                });
            }
        });
    }
    if !tris.is_empty() {
        let ids = &ids;
        std::thread::scope(|scope| {
            for (i, pxb) in px.chunks_mut(rows * w).enumerate() {
                let look = &s.look;
                scope.spawn(move || {
                    let y0 = i * rows;
                    rims(look, w, y0, (y0 + rows).min(h), ids, pxb);
                });
            }
        });
    }
    let mut wanted: HashMap<Key, f32> = HashMap::new();
    let mut used = Vec::new();
    for note in notes {
        for (k, d) in note.wanted {
            let e = wanted.entry(k).or_insert(f32::MAX);
            *e = e.min(d);
        }
        used.extend(note.used.into_keys());
    }
    let mut wanted: Vec<(f32, Key)> = wanted.into_iter().map(|(k, d)| (d, k)).collect();
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let stats = Stats { ms: started.elapsed().as_secs_f32() * 1000.0, tris: tris.len(), buildings: owners.len() };
    Frame { w, h, px, ids, owners, wanted: wanted.into_iter().map(|(_, k)| k).take(64).collect(), used, stats, ground }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::tiles;
    use std::sync::Arc;

    fn snapshot_around(cam: &Camera, z: u8) -> Snapshot {
        let (cx, cy) = geo::tile_of(cam.center, z);
        let mut s = Snapshot::new();
        for dy in -3i64..=3 {
            for dx in -4i64..=4 {
                let k = (z, (cx as i64 + dx) as u32, (cy as i64 + dy) as u32);
                s.insert(k, Arc::new(tiles::fake_tile(k)));
            }
        }
        s
    }

    #[test]
    fn a_flat_view_copies_the_tiles_one_to_one() {
        // the centre on a texel corner: screen pixel (0, 0) is texel (cx*256 - w/2, cy*256 - h/2)
        let n = 65536.0 * 256.0;
        let cam = Camera { center: [38324.0 * 256.0 / n + 0.0, 22098.0 * 256.0 / n], zoom: 16.0, bearing: 0.0, pitch: 0.0 };
        let snap = snapshot_around(&cam, 16);
        let view = View::new(cam, 512.0, 256.0, 1.0);
        let f = render(&mut Scene { view, tiles: Some(&snap), buildings: vec![], hover: 0, selected: 0, look: Look::new(false, [0.2, 0.5, 1.0]), rise: 1.0, recycle: None, ground: None });
        // the pixel right of the middle is the first texel of tile (38324, 22098)
        let t = &snap[&(16, 38324, 22098)];
        assert_eq!(f.px[128 * 512 + 256], t.px[0]);
        assert_eq!(f.px[128 * 512 + 256 + 10], t.px[10]);
        let left = &snap[&(16, 38323, 22097)];
        assert_eq!(f.px[0], left.px[128 * 256 + 0]);
        assert!(f.wanted.is_empty());
    }

    #[test]
    fn missing_tiles_are_wanted_and_drawn_from_their_parent() {
        let cam = Camera::new(30.52, 50.45, 16.4);
        let parents = snapshot_around(&Camera { zoom: 15.0, ..cam }, 15);
        let view = View::new(cam, 400.0, 300.0, 1.0);
        let f = render(&mut Scene { view, tiles: Some(&parents), buildings: vec![], hover: 0, selected: 0, look: Look::new(false, [0.2, 0.5, 1.0]), rise: 1.0, recycle: None, ground: None });
        assert!(!f.wanted.is_empty() && f.wanted.iter().all(|k| k.0 == 16));
        // the parent was used: no plain ground anywhere
        let plain = pack(Look::new(false, [0.0; 3]).ground);
        assert!(f.px.iter().all(|p| *p != plain));
        // the first wanted is the one under the middle
        let mid = geo::tile_of(cam.center, 16);
        assert_eq!((f.wanted[0].1, f.wanted[0].2), mid);
    }

    #[test]
    fn buildings_stand_up_and_can_be_picked() {
        let cam = Camera { pitch: 50.0, bearing: 20.0, ..Camera::new(30.52, 50.45, 17.0) };
        let mut tags = serde_json::Map::new();
        tags.insert("building".into(), "yes".into());
        tags.insert("height".into(), "40".into());
        let (lon, lat) = cam.lonlat();
        let d = 0.0004;
        let b = crate::buildings::make(42, &[(lon - d, lat - d), (lon + d, lat - d), (lon + d, lat + d), (lon - d, lat + d)], &tags).unwrap();
        let view = View::new(cam, 640.0, 400.0, 1.0);
        let f = render(&mut Scene { view, tiles: None, buildings: vec![&b], hover: 0, selected: 0, look: Look::new(false, [0.2, 0.5, 1.0]), rise: 1.0, recycle: None, ground: None });
        assert_eq!(f.pick(320, 200), Some(42), "the middle is on the building");
        assert_eq!(f.pick(5, 395), None);
        // the roof is drawn higher on the screen than the base: the top of the building is above the middle
        let top = (0..400).find(|y| f.pick(320, *y).is_some()).unwrap();
        let base = view.project(view.offset(b.ring[0])[0], view.offset(b.ring[0])[1], 0.0).unwrap();
        assert!((top as f64) < base.y.min(200.0));
        assert!(f.stats.tris >= 4);
    }
}
