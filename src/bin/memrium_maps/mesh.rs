//! Geometry for the card, made on the processor: buildings with their roofs, bridges, power line towers and wires,
//! and the ground of a map tile as a grid that follows the terrain.
//!
//! Every mesh has an origin in the Mercator square and keeps its points in metres from it: `x` east, `y` south (from
//! the Mercator units times the metres per unit at the origin's latitude, so the card can turn them back exactly), `z`
//! metres above the sea. The card places a mesh with one matrix (see `gpu.rs`).

use crate::buildings::{Building, LEVEL_M};
use crate::geo;
use crate::osm::{Bridge, BridgeKind, PowerKind, PowerLine, RoofShape};
use crate::terrain::Heights;
use bytemuck::{Pod, Zeroable};
use std::collections::{HashMap, HashSet};

/// A corner of something solid.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Vert {
    pub pos: [f32; 3],
    /// the ground under it: the 3D view grows things out of the ground from here (`rise`)
    pub base: f32,
    pub nrm: [f32; 3],
    pub pid: u32,
    /// walls: metres along the outline and above the ground (windows); towers: across the face and up (lattice)
    pub uv: [f32; 2],
    /// sRGB colour; alpha carries the storey height in decimetres for walls with windows
    pub color: [u8; 4],
    pub flags: u32,
}

/// What a surface is made of (`Vert::flags`, low byte).
pub mod mat {
    pub const PLAIN: u32 = 0;
    pub const WINDOWS: u32 = 1;
    pub const ROOF: u32 = 2;
    pub const METAL: u32 = 3;
    pub const GLASS: u32 = 4;
    pub const LATTICE: u32 = 5;
    pub const DECK: u32 = 6;
}

/// One piece of a wire: the shader makes it a band of a fixed width on the screen.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct LineVert {
    pub a: [f32; 3],
    /// 0: this corner is at `a`, 1: at `b`
    pub t: f32,
    pub b: [f32; 3],
    /// -1 or 1: which side of the band
    pub side: f32,
}

#[derive(Default)]
pub struct Mesh {
    pub origin: [f64; 2],
    /// metres per Mercator unit at the origin
    pub mpu: f64,
    pub verts: Vec<Vert>,
    pub idx: Vec<u32>,
    pub lines: Vec<LineVert>,
}

impl Mesh {
    pub fn new(origin: [f64; 2]) -> Mesh {
        let (_, lat) = geo::to_lonlat(origin);
        Mesh { origin, mpu: geo::metres_per_unit(lat), ..Mesh::default() }
    }

    /// A Mercator point in this mesh's metres (x, y).
    #[inline]
    pub fn local(&self, m: [f64; 2]) -> [f32; 2] {
        let mut dx = m[0] - self.origin[0];
        dx -= dx.round();
        [(dx * self.mpu) as f32, ((m[1] - self.origin[1]) * self.mpu) as f32]
    }

    /// Back to the Mercator square.
    #[inline]
    pub fn merc(&self, p: [f32; 2]) -> [f64; 2] {
        [self.origin[0] + p[0] as f64 / self.mpu, self.origin[1] + p[1] as f64 / self.mpu]
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty() && self.lines.is_empty()
    }

    fn quad(&mut self, v: [Vert; 4]) {
        let i = self.verts.len() as u32;
        self.verts.extend_from_slice(&v);
        self.idx.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A flat polygon (corners in order) with one normal for all of it.
    fn face(&mut self, pts: &[[f32; 3]], base: f32, nrm: [f32; 3], uv: &[[f32; 2]], color: [u8; 4], flags: u32, pid: u32) {
        if pts.len() < 3 {
            return;
        }
        let i = self.verts.len() as u32;
        for (k, p) in pts.iter().enumerate() {
            self.verts.push(Vert { pos: *p, base, nrm, pid, uv: uv.get(k).copied().unwrap_or_default(), color, flags });
        }
        for k in 1..pts.len() as u32 - 1 {
            self.idx.extend_from_slice(&[i, i + k, i + k + 1]);
        }
    }

    /// A flat polygon whose normal is worked out from its corners, turned to face `towards` (up when zero).
    fn face_auto(&mut self, pts: &[[f32; 3]], base: f32, towards: [f32; 3], color: [u8; 4], flags: u32, pid: u32) {
        if pts.len() < 3 {
            return;
        }
        let mut n = normal(pts[0], pts[1], pts[2]);
        let t = if towards == [0.0; 3] { [0.0, 0.0, 1.0] } else { towards };
        if dot(n, t) < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        self.face(pts, base, n, &[], color, flags, pid);
    }

    /// A box between two points along its length, `w` wide and `h` high (the axis is horizontal or vertical-ish).
    #[allow(clippy::too_many_arguments)]
    fn beam(&mut self, a: [f32; 3], b: [f32; 3], w: f32, h: f32, base: f32, color: [u8; 4], flags: u32) {
        let d = sub(b, a);
        let len = length(d);
        if len < 1e-4 {
            return;
        }
        let f = scale(d, 1.0 / len);
        let up = if f[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let s = normalize(cross(f, up));
        let u = cross(s, f);
        let (hw, hh) = (w / 2.0, h / 2.0);
        let corner = |p: [f32; 3], i: f32, j: f32| add(add(p, scale(s, i * hw)), scale(u, j * hh));
        let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for k in 0..4 {
            let (i0, j0) = ring[k];
            let (i1, j1) = ring[(k + 1) % 4];
            let n = normalize(add(scale(s, (i0 + i1) / 2.0), scale(u, (j0 + j1) / 2.0)));
            let q = [corner(a, i0, j0), corner(a, i1, j1), corner(b, i1, j1), corner(b, i0, j0)];
            self.face(&q, base, n, &[], color, flags, 0);
        }
    }
}

// ------------------------------------------------------------------------------------------------- small vector maths

#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
#[inline]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
#[inline]
fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = length(a).max(1e-12);
    scale(a, 1.0 / l)
}
fn normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    normalize(cross(sub(b, a), sub(c, a)))
}
fn v2(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn srgb(c: [f32; 3]) -> [u8; 4] {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    [q(c[0]), q(c[1]), q(c[2]), 255]
}

fn hex(rgb: u32) -> [f32; 3] {
    [(rgb >> 16 & 255) as f32 / 255.0, (rgb >> 8 & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0]
}

fn pick<T: Copy>(list: &[T], tone: f32) -> T {
    let i = (((tone * 0.5 + 0.5) * 997.0) as usize) % list.len();
    list[i]
}

// ------------------------------------------------------------------------------------------------- footprints

/// The smallest rectangle around a ring (rotating over the hull's edges): centre, the unit axis of its long side, half
/// its length and half its width.
#[derive(Clone, Copy, Debug)]
pub struct Obb {
    pub c: [f32; 2],
    pub u: [f32; 2],
    pub hl: f32,
    pub hw: f32,
}

impl Obb {
    pub fn v(&self) -> [f32; 2] {
        [-self.u[1], self.u[0]]
    }
    fn at(&self, a: f32, b: f32) -> [f32; 2] {
        let v = self.v();
        [self.c[0] + self.u[0] * a + v[0] * b, self.c[1] + self.u[1] * a + v[1] * b]
    }
}

pub fn hull(pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut p: Vec<[f32; 2]> = pts.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let turn = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower: Vec<[f32; 2]> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<[f32; 2]> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

pub fn obb(pts: &[[f32; 2]]) -> Obb {
    let h = hull(pts);
    let mut best = Obb { c: [0.0; 2], u: [1.0, 0.0], hl: 0.0, hw: 0.0 };
    let mut best_area = f32::MAX;
    let n = h.len();
    for i in 0..n {
        let d = v2(h[(i + 1) % n], h[i]);
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if l < 1e-6 {
            continue;
        }
        let u = [d[0] / l, d[1] / l];
        let v = [-u[1], u[0]];
        let (mut a0, mut a1, mut b0, mut b1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &h {
            let (a, b) = (p[0] * u[0] + p[1] * u[1], p[0] * v[0] + p[1] * v[1]);
            a0 = a0.min(a);
            a1 = a1.max(a);
            b0 = b0.min(b);
            b1 = b1.max(b);
        }
        let area = (a1 - a0) * (b1 - b0);
        if area < best_area {
            best_area = area;
            let (ca, cb) = ((a0 + a1) / 2.0, (b0 + b1) / 2.0);
            best = Obb { c: [u[0] * ca + v[0] * cb, u[1] * ca + v[1] * cb], u, hl: (a1 - a0) / 2.0, hw: (b1 - b0) / 2.0 };
        }
    }
    if best.hw > best.hl {
        // the long side first
        best = Obb { c: best.c, u: best.v(), hl: best.hw, hw: best.hl };
    }
    best
}

fn area2(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    (0..n).map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * pts[i][1]).sum::<f32>() / 2.0
}

fn centroid2(pts: &[[f32; 2]]) -> [f32; 2] {
    // the area centroid (the corners' mean leans towards where the outline has many points)
    let n = pts.len();
    let (mut cx, mut cy, mut a) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let (p, q) = (pts[i], pts[(i + 1) % n]);
        let c = p[0] as f64 * q[1] as f64 - q[0] as f64 * p[1] as f64;
        cx += (p[0] + q[0]) as f64 * c;
        cy += (p[1] + q[1]) as f64 * c;
        a += c;
    }
    if a.abs() < 1e-9 {
        let s = pts.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
        return [s[0] / n as f32, s[1] / n as f32];
    }
    [(cx / (3.0 * a)) as f32, (cy / (3.0 * a)) as f32]
}

// ------------------------------------------------------------------------------------------------- buildings

fn is_house(kind: &str) -> bool {
    matches!(kind, "house" | "detached" | "semidetached_house" | "bungalow" | "cabin" | "farm" | "farm_auxiliary" | "terrace" | "villa" | "barn" | "shed" | "hut" | "garage" | "allotment_house")
}

fn has_windows(kind: &str) -> bool {
    !matches!(
        kind,
        "garage" | "garages" | "shed" | "hut" | "roof" | "carport" | "kiosk" | "service" | "transformer_tower" | "water_tower" | "silo" | "storage_tank" | "tank" | "bunker" | "ruins" | "toilets" | "container" | "greenhouse" | "parking" | "church" | "cathedral" | "chapel" | "mosque" | "synagogue" | "temple" | "bell_tower"
    )
}

/// The colour of walls that are not tagged, by kind of building.
fn wall_colour(kind: &str, tone: f32) -> [f32; 3] {
    let list: &[u32] = match kind {
        "house" | "detached" | "semidetached_house" | "bungalow" | "villa" | "terrace" | "cabin" => &[0xefe6d2, 0xe9dcc2, 0xf3efe6, 0xe6d6bb, 0xede4d8, 0xdcd3c4],
        "apartments" | "residential" | "dormitory" => &[0xe4e1da, 0xd9d6cf, 0xe9e2d4, 0xd2d3d2, 0xe3d9c9, 0xcfd6db],
        "industrial" | "warehouse" | "manufacture" | "factory" | "hangar" => &[0xc5c8ca, 0xb7bcbf, 0xcfc9bd, 0xadb3b8],
        "commercial" | "retail" | "office" | "supermarket" | "mall" => &[0xd8dadb, 0xcbd2d8, 0xe1ddd5, 0xc3cbd2],
        "church" | "cathedral" | "chapel" | "monastery" => &[0xf2efe8, 0xf5f1e4, 0xece6da],
        "garage" | "garages" | "shed" | "hut" | "kiosk" | "service" => &[0xbdb8ae, 0xb0aca5, 0xc8c2b6],
        _ => &[0xdedad2, 0xd6d4ce, 0xe5dfd3, 0xcfd1d0, 0xe2d8c8],
    };
    hex(pick(list, tone))
}

fn roof_colour(shape: RoofShape, kind: &str, tone: f32) -> [f32; 3] {
    match shape {
        RoofShape::Flat => hex(pick(&[0x9a9893, 0x8b8d8f, 0xa6a39b, 0x7f8183, 0x95928a], tone)),
        RoofShape::Dome | RoofShape::Onion if matches!(kind, "church" | "cathedral" | "chapel" | "monastery") => hex(0xd4a72c),
        RoofShape::Dome | RoofShape::Onion => hex(pick(&[0x7aa898, 0x8e9aa0, 0xd4a72c], tone)),
        _ => hex(pick(&[0x9c5236, 0x7d4433, 0x6f7880, 0x4f6b58, 0x5b5e63, 0xa86a4a, 0x8a3b2e], tone)),
    }
}

/// What the mesh needs to know about a building after it was laid on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    /// the ground under it (metres above the sea)
    pub ground: f32,
}

/// Lay a data tile's buildings on the ground and make their walls and roofs. Returns the mesh and where each building
/// stands (by `pid`), for picking.
pub fn buildings(list: &[Building], heights: &Heights, origin: [f64; 2]) -> (Mesh, HashMap<u32, Placed>) {
    let mut mesh = Mesh::new(origin);
    let mut placed = HashMap::with_capacity(list.len());
    // all of a data tile reads one level of elevation tiles (the deepest at hand for its middle)
    let dem_zoom = heights.zoom_at(origin, crate::terrain::DEM_ZOOM).unwrap_or(0);
    for b in list {
        let ring: Vec<[f32; 2]> = b.ring.iter().map(|m| mesh.local(*m)).collect();
        let ground = if heights.is_flat() { 0.0 } else { b.ring.iter().map(|m| heights.at_zoom(*m, dem_zoom)).fold(f32::MAX, f32::min) };
        let ground = if ground.is_finite() { ground } else { 0.0 };
        placed.insert(b.pid, Placed { ground });
        building(&mut mesh, b, &ring, ground);
    }
    (mesh, placed)
}

fn building(mesh: &mut Mesh, b: &Building, ring: &[[f32; 2]], ground: f32) {
    let n = ring.len();
    if n < 3 {
        return;
    }
    let kind = b.info.kind.as_str();
    let looks = &b.looks;
    let pid = b.pid;
    let bottom = ground + b.min;
    let top = ground + b.height;
    let fp = obb(ring);
    let area = area2(ring).abs();
    let rectish = area / (4.0 * fp.hl * fp.hw).max(1e-3) > 0.82;
    let hull_area = area2(&hull(ring)).abs();
    let convexish = area / hull_area.max(1e-3) > 0.92;

    // the roof
    let mut shape = looks.roof.unwrap_or(if is_house(kind) && rectish && area < 700.0 && !b.part { RoofShape::Hipped } else { RoofShape::Flat });
    if matches!(shape, RoofShape::Gabled | RoofShape::Hipped | RoofShape::Round) && !rectish {
        shape = if convexish { RoofShape::Pyramidal } else { RoofShape::Flat };
    }
    if matches!(shape, RoofShape::Dome | RoofShape::Onion | RoofShape::Pyramidal) && !convexish {
        shape = RoofShape::Flat;
    }
    let width = 2.0 * fp.hw;
    let tagged_rh = looks.roof_height.or(looks.roof_levels.map(|l| l * LEVEL_M));
    let mut rh = tagged_rh.unwrap_or(match shape {
        RoofShape::Flat => 0.0,
        RoofShape::Gabled => (width * 0.32).clamp(1.2, 7.0),
        RoofShape::Hipped => (width * 0.26).clamp(1.0, 6.0),
        RoofShape::Pyramidal => (width * 0.4).clamp(1.0, 12.0),
        RoofShape::Skillion => (width * 0.14).clamp(0.6, 3.0),
        RoofShape::Dome => fp.hw.clamp(1.0, 30.0),
        RoofShape::Onion => (width * 0.95).clamp(1.5, 25.0),
        RoofShape::Round => fp.hw.clamp(1.0, 20.0),
    });
    if shape == RoofShape::Flat {
        rh = 0.0;
    }
    // the tagged height is to the top of the roof; a guessed one is to the eaves
    let mut eave = if b.info.height_tag.is_some() || tagged_rh.is_some() { top - rh } else { top };
    if eave < bottom + 1.0 {
        eave = bottom + 1.0;
        rh = rh.min((top - eave).max(rh * 0.5));
    }
    let wall = srgb(looks.colour.unwrap_or_else(|| wall_colour(kind, b.tone)));
    let roof = srgb(looks.roof_colour.unwrap_or_else(|| roof_colour(shape, kind, b.tone)));
    let roof_flags = if looks.metal_roof || matches!(shape, RoofShape::Dome | RoofShape::Onion) && looks.roof_colour.is_none() { mat::METAL } else { mat::ROOF };
    // windows when it has storeys and is a kind that has them
    let levels = b.info.levels.unwrap_or(((eave - bottom) / LEVEL_M).round().max(1.0));
    let storey = ((eave - b.min - ground) / levels.max(1.0)).clamp(2.6, 4.5);
    let wall_flags = if looks.glass {
        mat::GLASS
    } else if has_windows(kind) && eave - bottom >= 2.4 {
        mat::WINDOWS
    } else {
        mat::PLAIN
    };
    let mut wall_c = wall;
    wall_c[3] = (storey * 10.0).round() as u8;

    // the wall tops: the same everywhere but under a skillion roof
    let mut tops = vec![eave; n];
    let mut skillion: Option<([f32; 2], f32, f32)> = None;
    if shape == RoofShape::Skillion {
        // the roof falls towards `roof:direction` (compass), or across the short side
        let d = match looks.roof_direction {
            Some(deg) => {
                let r = deg.to_radians();
                [r.sin(), -r.cos()]
            }
            None => fp.v(),
        };
        let ext = ring.iter().map(|p| ((p[0] - fp.c[0]) * d[0] + (p[1] - fp.c[1]) * d[1]).abs()).fold(0.0f32, f32::max).max(0.1);
        for (i, p) in ring.iter().enumerate() {
            let t = ((p[0] - fp.c[0]) * d[0] + (p[1] - fp.c[1]) * d[1]) / ext;
            tops[i] = eave + rh * (1.0 - (t + 1.0) / 2.0);
        }
        skillion = Some((d, ext, rh));
    }

    // walls
    let mut along = 0.0f32;
    for i in 0..n {
        let j = (i + 1) % n;
        let (p, q) = (ring[i], ring[j]);
        let d = v2(q, p);
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len < 1e-3 {
            continue;
        }
        // outward on a ring that turns clockwise on the screen (y south)
        let nrm = [d[1] / len, -d[0] / len, 0.0];
        let (u0, u1) = (along, along + len);
        along += len;
        let quad = [
            Vert { pos: [p[0], p[1], bottom], base: ground, nrm, pid, uv: [u0, bottom - ground], color: wall_c, flags: wall_flags },
            Vert { pos: [q[0], q[1], bottom], base: ground, nrm, pid, uv: [u1, bottom - ground], color: wall_c, flags: wall_flags },
            Vert { pos: [q[0], q[1], tops[j]], base: ground, nrm, pid, uv: [u1, tops[j] - ground], color: wall_c, flags: wall_flags },
            Vert { pos: [p[0], p[1], tops[i]], base: ground, nrm, pid, uv: [u0, tops[i] - ground], color: wall_c, flags: wall_flags },
        ];
        mesh.quad(quad);
    }
    // a floor under a part that floats (a bridge between towers, an overhang)
    if b.min > 0.5 {
        for t in &b.tris {
            let pts = [t[0], t[2], t[1]].map(|k| [ring[k as usize][0], ring[k as usize][1], bottom]);
            mesh.face(&pts, ground, [0.0, 0.0, -1.0], &[], wall, mat::PLAIN, pid);
        }
    }

    let flat_top = |mesh: &mut Mesh, z: &[f32]| {
        for t in &b.tris {
            let pts = t.map(|k| [ring[k as usize][0], ring[k as usize][1], z[k as usize]]);
            let nrm = normal(pts[0], pts[1], pts[2]);
            let nrm = if nrm[2] < 0.0 { scale(nrm, -1.0) } else { nrm };
            mesh.face(&pts, ground, nrm, &[], roof, roof_flags, pid);
        }
    };
    let gable = wall_c;
    let at3 = |p: [f32; 2], z: f32| [p[0], p[1], z];
    match shape {
        RoofShape::Flat => flat_top(mesh, &tops),
        RoofShape::Skillion => {
            let _ = skillion;
            flat_top(mesh, &tops)
        }
        RoofShape::Gabled | RoofShape::Hipped => {
            // on the footprint's rectangle; the ridge along the long side (or across, when tagged so)
            let (u, v, hl, hw) = if looks.across { (fp.v(), [-fp.v()[1], fp.v()[0]], fp.hw, fp.hl) } else { (fp.u, fp.v(), fp.hl, fp.hw) };
            let o = Obb { c: fp.c, u, hl, hw };
            let _ = v;
            let (a, b2, c, d) = (o.at(-hl, -hw), o.at(hl, -hw), o.at(hl, hw), o.at(-hl, hw));
            let inset = if shape == RoofShape::Hipped { hw.min(hl) } else { 0.0 };
            let (r0, r1) = (o.at(-hl + inset, 0.0), o.at(hl - inset, 0.0));
            let zt = eave + rh;
            let up = [0.0, 0.0, 1.0];
            mesh.face_auto(&[at3(a, eave), at3(b2, eave), at3(r1, zt), at3(r0, zt)], ground, up, roof, roof_flags, pid);
            mesh.face_auto(&[at3(c, eave), at3(d, eave), at3(r0, zt), at3(r1, zt)], ground, up, roof, roof_flags, pid);
            let out0 = [-o.u[0], -o.u[1], 0.0];
            let out1 = [o.u[0], o.u[1], 0.0];
            if shape == RoofShape::Hipped {
                mesh.face_auto(&[at3(d, eave), at3(a, eave), at3(r0, zt)], ground, add(out0, up), roof, roof_flags, pid);
                mesh.face_auto(&[at3(b2, eave), at3(c, eave), at3(r1, zt)], ground, add(out1, up), roof, roof_flags, pid);
            } else {
                // the gable ends are wall
                let uvz = |z: f32| z - ground;
                mesh.face(&[at3(d, eave), at3(a, eave), at3(r0, zt)], ground, out0, &[[0.0, uvz(eave)], [2.0 * hw, uvz(eave)], [hw, uvz(zt)]], gable, wall_flags, pid);
                mesh.face(&[at3(b2, eave), at3(c, eave), at3(r1, zt)], ground, out1, &[[0.0, uvz(eave)], [2.0 * hw, uvz(eave)], [hw, uvz(zt)]], gable, wall_flags, pid);
            }
            // under the eaves the footprint may stick out of the rectangle's roof: close the top
            flat_top_below(mesh, b, ring, eave - 0.05, ground, roof, pid);
        }
        RoofShape::Pyramidal => {
            let c = centroid2(ring);
            let apex = at3(c, eave + rh);
            for i in 0..n {
                let (p, q) = (ring[i], ring[(i + 1) % n]);
                let out = [q[1] - p[1], -(q[0] - p[0]), 0.0];
                mesh.face_auto(&[at3(p, eave), at3(q, eave), apex], ground, add(normalize(out), [0.0, 0.0, 1.0]), roof, roof_flags, pid);
            }
        }
        RoofShape::Dome | RoofShape::Onion => {
            let c = centroid2(ring);
            let steps = 10;
            // the profile: (how far out, how high), from the eaves to the top
            let profile = |s: usize| -> (f32, f32) {
                let t = s as f32 / steps as f32;
                if shape == RoofShape::Dome {
                    let a = t * std::f32::consts::FRAC_PI_2;
                    (a.cos(), a.sin())
                } else {
                    // an onion: bulges out, then draws in to a point
                    let r = (1.0 + 0.55 * (std::f32::consts::PI * (t * 1.25).min(1.0)).sin()) * (1.0 - t).powf(0.8);
                    (r / 1.3, t)
                }
            };
            let mut prev: Vec<[f32; 3]> = ring.iter().map(|p| at3(*p, eave)).collect();
            let rad = ring.iter().map(|p| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt()).fold(0.0f32, f32::max).max(0.1);
            for s in 1..=steps {
                let (k, h) = profile(s);
                let next: Vec<[f32; 3]> = ring.iter().map(|p| [c[0] + (p[0] - c[0]) * k, c[1] + (p[1] - c[1]) * k, eave + rh * h]).collect();
                let (k0, h0) = profile(s - 1);
                for i in 0..n {
                    let j = (i + 1) % n;
                    // a smooth normal from the profile's slope
                    let nr = |p: [f32; 2], kk: f32, hh: f32, dk: f32, dh: f32| -> [f32; 3] {
                        let r = [p[0] - c[0], p[1] - c[1]];
                        let l = (r[0] * r[0] + r[1] * r[1]).sqrt().max(1e-3);
                        // tangent of the profile (outwards per unit k, up per unit h) turned a quarter
                        let (tk, th) = (dk * rad, dh * rh);
                        let _ = (kk, hh);
                        normalize([r[0] / l * th, r[1] / l * th, -tk])
                    };
                    let (dk, dh) = (k - k0, h - h0);
                    let v = |p: [f32; 3], q: [f32; 2]| Vert { pos: p, base: ground, nrm: nr(q, k, h, dk, dh), pid, uv: [0.0; 2], color: roof, flags: roof_flags };
                    mesh.quad([v(prev[i], ring[i]), v(prev[j], ring[j]), v(next[j], ring[j]), v(next[i], ring[i])]);
                }
                prev = next;
            }
            if shape == RoofShape::Onion {
                // a small spire
                let base_z = eave + rh;
                mesh.beam([c[0], c[1], base_z - 0.2], [c[0], c[1], base_z + (rh * 0.35).clamp(0.6, 4.0)], 0.25, 0.25, ground, roof, roof_flags);
            }
            flat_top_below(mesh, b, ring, eave - 0.05, ground, roof, pid);
        }
        RoofShape::Round => {
            let (u, hl, hw) = if looks.across { (fp.v(), fp.hw, fp.hl) } else { (fp.u, fp.hl, fp.hw) };
            let v = [-u[1], u[0]];
            let o = Obb { c: fp.c, u, hl, hw };
            let steps = 10;
            let pt = |a: f32, s: usize| {
                let phi = std::f32::consts::PI * s as f32 / steps as f32;
                let p = o.at(a, hw * phi.cos());
                [p[0], p[1], eave + rh * phi.sin()]
            };
            for s in 0..steps {
                let phi = std::f32::consts::PI * (s as f32 + 0.5) / steps as f32;
                let nrm = normalize([v[0] * phi.cos() * rh, v[1] * phi.cos() * rh, phi.sin() * hw]);
                let q = [pt(-hl, s), pt(hl, s), pt(hl, s + 1), pt(-hl, s + 1)];
                mesh.face(&q, ground, nrm, &[], roof, roof_flags, pid);
            }
            for (a, out) in [(-hl, [-u[0], -u[1], 0.0]), (hl, [u[0], u[1], 0.0])] {
                let pts: Vec<[f32; 3]> = (0..=steps).map(|s| pt(a, s)).collect();
                mesh.face(&pts, ground, out, &[], gable, mat::PLAIN, pid);
            }
            flat_top_below(mesh, b, ring, eave - 0.05, ground, roof, pid);
        }
    }
}

/// A flat lid at `z` over the whole footprint (under a roof built on the footprint's rectangle, so no hole shows where
/// the outline and the rectangle differ).
fn flat_top_below(mesh: &mut Mesh, b: &Building, ring: &[[f32; 2]], z: f32, ground: f32, color: [u8; 4], pid: u32) {
    for t in &b.tris {
        let pts = t.map(|k| [ring[k as usize][0], ring[k as usize][1], z]);
        mesh.face(&pts, ground, [0.0, 0.0, 1.0], &[], color, mat::ROOF, pid);
    }
}

// ------------------------------------------------------------------------------------------------- bridges

/// Join ways that meet end to end into whole bridges.
fn chains(list: &[&Bridge]) -> Vec<(Vec<[f64; 2]>, BridgeKind, f32, i32)> {
    let mut used = vec![false; list.len()];
    let mut out = Vec::new();
    for i in 0..list.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let b = list[i];
        let mut pts = b.pts.clone();
        loop {
            let mut grew = false;
            for j in 0..list.len() {
                if used[j] || list[j].kind != b.kind {
                    continue;
                }
                let q = &list[j].pts;
                let (first, last) = (pts[0], pts[pts.len() - 1]);
                if q[0] == last {
                    pts.extend_from_slice(&q[1..]);
                } else if q[q.len() - 1] == last {
                    pts.extend(q.iter().rev().skip(1));
                } else if q[q.len() - 1] == first {
                    let mut n = q.clone();
                    n.extend_from_slice(&pts[1..]);
                    pts = n;
                } else if q[0] == first {
                    let mut n: Vec<[f64; 2]> = q.iter().rev().copied().collect();
                    n.extend_from_slice(&pts[1..]);
                    pts = n;
                } else {
                    continue;
                }
                used[j] = true;
                grew = true;
            }
            if !grew {
                break;
            }
        }
        out.push((pts, b.kind, b.width, b.layer));
    }
    out
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn bridges(mesh: &mut Mesh, list: &[&Bridge], heights: &Heights) {
    for (pts, kind, width, layer) in chains(list) {
        // in metres, every ten metres or closer
        let mut line: Vec<[f32; 2]> = Vec::new();
        for w in pts.windows(2) {
            let (a, b) = (mesh.local(w[0]), mesh.local(w[1]));
            let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let k = (len / 10.0).ceil().max(1.0) as usize;
            for s in 0..k {
                let t = s as f32 / k as f32;
                line.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        line.push(mesh.local(pts[pts.len() - 1]));
        line.dedup();
        if line.len() < 2 {
            continue;
        }
        let ground: Vec<f32> = line.iter().map(|p| heights.at(mesh.merc(*p))).collect();
        let mut s = vec![0.0f32; line.len()];
        for i in 1..line.len() {
            s[i] = s[i - 1] + ((line[i][0] - line[i - 1][0]).powi(2) + (line[i][1] - line[i - 1][1]).powi(2)).sqrt();
        }
        let total = s[s.len() - 1].max(0.1);
        let (h0, h1) = (ground[0], ground[ground.len() - 1]);
        let clear = (total * 0.025).clamp(4.5, 18.0) * if layer >= 2 { 1.6 } else { 1.0 };
        let ramp = (total / 3.0).min(40.0 + total * 0.1);
        let deck: Vec<f32> = (0..line.len())
            .map(|i| {
                let lin = h0 + (h1 - h0) * s[i] / total;
                let lift = clear * smooth(0.0, ramp, s[i].min(total - s[i]));
                (lin + lift).max(ground[i] + 0.8)
            })
            .collect();
        let (top_c, side_c) = match kind {
            BridgeKind::Road => (srgb(hex(0x5d6064)), srgb(hex(0xbab6ad))),
            BridgeKind::Rail => (srgb(hex(0x6e675e)), srgb(hex(0xa9a59c))),
            BridgeKind::Foot => (srgb(hex(0xb7ae9f)), srgb(hex(0xc9c4ba))),
        };
        let hw = width / 2.0;
        let thick = if kind == BridgeKind::Foot { 0.6 } else { 1.4 };
        // the side direction at every point (mitred)
        let side: Vec<[f32; 2]> = (0..line.len())
            .map(|i| {
                let a = line[i.saturating_sub(1)];
                let b = line[(i + 1).min(line.len() - 1)];
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
                [-d[1] / l, d[0] / l]
            })
            .collect();
        let at = |i: usize, k: f32, z: f32| [line[i][0] + side[i][0] * k, line[i][1] + side[i][1] * k, z];
        let base = |i: usize| ground[i];
        for i in 0..line.len() - 1 {
            let j = i + 1;
            let b0 = base(i).min(base(j));
            // the deck
            let up = [0.0, 0.0, 1.0];
            mesh.face(&[at(i, -hw, deck[i]), at(i, hw, deck[i]), at(j, hw, deck[j]), at(j, -hw, deck[j])], b0, up, &[], top_c, mat::DECK, 0);
            // the sides and the underside
            for k in [-hw, hw] {
                let out = [side[i][0] * k.signum(), side[i][1] * k.signum(), 0.0];
                mesh.face(&[at(i, k, deck[i] - thick), at(j, k, deck[j] - thick), at(j, k, deck[j] + 1.0), at(i, k, deck[i] + 1.0)], b0, out, &[], side_c, mat::PLAIN, 0);
                // the parapet's inner face
                let k2 = k - k.signum() * 0.3;
                mesh.face(&[at(i, k2, deck[i]), at(j, k2, deck[j]), at(j, k2, deck[j] + 1.0), at(i, k2, deck[i] + 1.0)], b0, scale(out, -1.0), &[], side_c, mat::PLAIN, 0);
                mesh.face(&[at(i, k, deck[i] + 1.0), at(j, k, deck[j] + 1.0), at(j, k2, deck[j] + 1.0), at(i, k2, deck[i] + 1.0)], b0, up, &[], side_c, mat::PLAIN, 0);
            }
            mesh.face(&[at(i, -hw, deck[i] - thick), at(j, -hw, deck[j] - thick), at(j, hw, deck[j] - thick), at(i, hw, deck[i] - thick)], b0, [0.0, 0.0, -1.0], &[], side_c, mat::PLAIN, 0);
        }
        // piers where the deck is well above the ground
        let step = (total / 8.0).clamp(28.0, 70.0);
        let mut next = step;
        for i in 1..line.len() - 1 {
            if s[i] < next || s[i] < 12.0 || total - s[i] < 12.0 {
                continue;
            }
            next = s[i] + step;
            let gap = deck[i] - thick - ground[i];
            if gap < 1.5 {
                continue;
            }
            let c = [line[i][0], line[i][1]];
            let a = [c[0], c[1], ground[i] - 2.0];
            let b = [c[0], c[1], deck[i] - thick];
            // a wall across the deck, a little narrower than it
            let d = [side[i][1], -side[i][0]];
            for (k, w) in [(-0.38f32, 1.6f32), (0.38, 1.6)] {
                let off = [c[0] + side[i][0] * k * width, c[1] + side[i][1] * k * width];
                let _ = d;
                mesh.beam([off[0], off[1], a[2]], [off[0], off[1], b[2]], w.min(width * 0.3), w, ground[i], side_c, mat::PLAIN);
            }
            // the cap beam the deck sits on
            mesh.beam(at(i, -hw * 0.9, deck[i] - thick - 0.5), at(i, hw * 0.9, deck[i] - thick - 0.5), 1.2, 1.0, ground[i], side_c, mat::PLAIN);
        }
    }
}

// ------------------------------------------------------------------------------------------------- power lines

/// Where the wires hang on a tower: (sideways from the middle, height as a part of the tower's).
fn attachments(kind: PowerKind, cables: u32, arm: f32) -> Vec<(f32, f32)> {
    match kind {
        PowerKind::Minor => vec![(-0.85, 0.94), (0.0, 1.0), (0.85, 0.94)].into_iter().take(cables.max(1) as usize).collect(),
        PowerKind::Line if cables <= 3 => vec![(-arm, 0.76), (arm, 0.76), (arm * 0.7, 0.9)],
        PowerKind::Line => vec![(-arm, 0.6), (arm, 0.6), (-arm * 1.2, 0.74), (arm * 1.2, 0.74), (-arm * 0.85, 0.88), (arm * 0.85, 0.88)],
    }
}

/// Towers and wires of the lines (each once, by id), only where they are within `area` ([x0, y0, x1, y1] Mercator).
pub fn power(mesh: &mut Mesh, lines: &[&PowerLine], heights: &Heights, area: [f64; 4]) {
    let inside = |m: [f64; 2]| m[0] >= area[0] && m[0] <= area[2] && m[1] >= area[1] && m[1] <= area[3];
    let mut towers_done: HashSet<(i64, i64)> = HashSet::new();
    for l in lines {
        let n = l.pts.len();
        let h = l.height;
        let arm = if l.kind == PowerKind::Line { (h * 0.17).clamp(3.0, 9.0) } else { 0.9 };
        let att = attachments(l.kind, l.cables, arm);
        // each tower: its place, its ground, and the direction its arms point (across the line)
        let mut towers: Vec<Option<([f32; 3], [f32; 2])>> = Vec::with_capacity(n);
        for i in 0..n {
            let near = inside(l.pts[i]) || (i > 0 && inside(l.pts[i - 1])) || (i + 1 < n && inside(l.pts[i + 1]));
            if !near {
                towers.push(None);
                continue;
            }
            let p = mesh.local(l.pts[i]);
            let a = mesh.local(l.pts[i.saturating_sub(1)]);
            let b = mesh.local(l.pts[(i + 1).min(n - 1)]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
            let across = [-d[1] / len, d[0] / len];
            let g = heights.at(l.pts[i]);
            towers.push(Some(([p[0], p[1], g], across)));
            // one tower where two lines share a node
            let key = ((l.pts[i][0] * 1e9) as i64, (l.pts[i][1] * 1e9) as i64);
            if towers_done.insert(key) {
                tower(mesh, l.kind, [p[0], p[1], g], across, h, &att);
            }
        }
        // the wires between neighbouring towers, sagging
        for i in 0..n.saturating_sub(1) {
            let (Some((p, ap)), Some((q, aq))) = (towers[i], towers[i + 1]) else { continue };
            let span = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
            if span < 1.0 || span > 1500.0 {
                continue;
            }
            let sag = span * if l.kind == PowerKind::Line { 0.028 } else { 0.02 };
            let mut wires = att.clone();
            if l.kind == PowerKind::Line {
                wires.push((0.0, 1.0));
            }
            for (side, up) in wires {
                let a = [p[0] + ap[0] * side, p[1] + ap[1] * side, p[2] + h * up];
                let b = [q[0] + aq[0] * side, q[1] + aq[1] * side, q[2] + h * up];
                let k = 12;
                let pt = |s: usize| {
                    let t = s as f32 / k as f32;
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t - 4.0 * sag * t * (1.0 - t)]
                };
                for s in 0..k {
                    let (x, y) = (pt(s), pt(s + 1));
                    for (t, side) in [(0.0, -1.0), (0.0, 1.0), (1.0, 1.0), (0.0, -1.0), (1.0, 1.0), (1.0, -1.0)] {
                        mesh.lines.push(LineVert { a: x, t, b: y, side });
                    }
                }
            }
        }
    }
}

fn tower(mesh: &mut Mesh, kind: PowerKind, p: [f32; 3], across: [f32; 2], h: f32, att: &[(f32, f32)]) {
    let along = [-across[1], across[0]];
    match kind {
        PowerKind::Minor => {
            let c = srgb(hex(0x8f8a82));
            mesh.beam([p[0], p[1], p[2] - 1.0], [p[0], p[1], p[2] + h], 0.32, 0.32, p[2], c, mat::PLAIN);
            mesh.beam([p[0] - across[0] * 1.0, p[1] - across[1] * 1.0, p[2] + h * 0.94 - 0.15], [p[0] + across[0] * 1.0, p[1] + across[1] * 1.0, p[2] + h * 0.94 - 0.15], 0.14, 0.14, p[2], c, mat::PLAIN);
        }
        PowerKind::Line => {
            let c = srgb(hex(0x6c7177));
            // a lattice frustum: wide at the foot, narrow at the top
            let b0 = (h * 0.12).clamp(1.6, 5.0);
            let b1 = 0.7;
            let corners = |r: f32, z: f32| {
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| [p[0] + (across[0] * i + along[0] * j) * r, p[1] + (across[1] * i + along[1] * j) * r, z])
            };
            let (lo, hi) = (corners(b0, p[2] - 1.0), corners(b1, p[2] + h * 0.98));
            for k in 0..4 {
                let k2 = (k + 1) % 4;
                let mid = [(lo[k][0] + lo[k2][0]) / 2.0 - p[0], (lo[k][1] + lo[k2][1]) / 2.0 - p[1], 0.0];
                let nrm = normalize(add(normalize(mid), [0.0, 0.0, 0.08]));
                let w0 = 2.0 * b0;
                let w1 = 2.0 * b1;
                let uv = [[0.0, 0.0], [w0, 0.0], [w0 / 2.0 + w1 / 2.0, h], [w0 / 2.0 - w1 / 2.0, h]];
                mesh.face(&[lo[k], lo[k2], hi[k2], hi[k]], p[2], nrm, &uv, c, mat::LATTICE, 0);
                // the corner posts
                mesh.beam(lo[k], hi[k], 0.32, 0.32, p[2], c, mat::PLAIN);
            }
            // the arms
            let mut levels: Vec<f32> = Vec::new();
            for &(_, up) in att {
                if !levels.iter().any(|l| (l - up).abs() < 1e-3) {
                    levels.push(up);
                }
            }
            for up in levels {
                let reach = att.iter().filter(|a| (a.1 - up).abs() < 1e-3).map(|a| a.0.abs()).fold(0.0f32, f32::max);
                let left = att.iter().any(|a| (a.1 - up).abs() < 1e-3 && a.0 < -1e-3);
                let right = att.iter().any(|a| (a.1 - up).abs() < 1e-3 && a.0 > 1e-3);
                let z = p[2] + h * up;
                let (l, r) = (if left { -reach } else { 0.0 }, if right { reach } else { 0.0 });
                mesh.beam([p[0] + across[0] * l, p[1] + across[1] * l, z], [p[0] + across[0] * r, p[1] + across[1] * r, z], 0.5, 0.8, p[2], c, mat::PLAIN);
            }
            // the peak for the earth wire
            mesh.beam([p[0], p[1], p[2] + h * 0.97], [p[0], p[1], p[2] + h + 0.3], 0.35, 0.35, p[2], c, mat::PLAIN);
        }
    }
}

// ------------------------------------------------------------------------------------------------- ground

/// A corner of the ground grid.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GroundVert {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
}

/// Squares along a ground tile's side.
pub const GRID: usize = 32;

pub struct GroundMesh {
    pub origin: [f64; 2],
    pub mpu: f64,
    pub verts: Vec<GroundVert>,
}

/// The triangles of every ground grid (the same for all tiles): the grid, then the skirts hanging from its edges.
pub fn ground_indices() -> Vec<u32> {
    let n = GRID + 1;
    let mut idx = Vec::with_capacity(GRID * GRID * 6 + 4 * GRID * 6);
    for j in 0..GRID {
        for i in 0..GRID {
            let a = (j * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    // the skirts: 4 edges of n points, each with a twin hanging below
    let edge0 = (n * n) as u32;
    for e in 0..4u32 {
        for i in 0..GRID as u32 {
            let top = |k: u32| -> u32 {
                let k = k as usize;
                (match e {
                    0 => k,
                    1 => k * n + GRID,
                    2 => GRID * n + GRID - k,
                    _ => (GRID - k) * n,
                }) as u32
            };
            let low = |k: u32| edge0 + e * n as u32 + k;
            let (a, b) = (top(i), top(i + 1));
            let (c, d) = (low(i), low(i + 1));
            idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    idx
}

/// The ground of tile `(z, ix, iy)` (`ix` may run past the world's edge: a copy of the world beside it) as a grid on
/// the terrain.
pub fn ground(z: u8, ix: i64, iy: u32, heights: &Heights) -> GroundMesh {
    let n = (1u64 << z) as f64;
    let origin = [ix as f64 / n, iy as f64 / n];
    let (_, lat) = geo::to_lonlat(origin);
    let mpu = geo::metres_per_unit(lat);
    let side = 1.0 / n;
    let pts = GRID + 1;
    // one level of elevation tiles for the whole tile, no finer than the tile itself
    let dem = heights.zoom_at([(ix as f64 + 0.5) / n, (iy as f64 + 0.5) / n], z.min(crate::terrain::DEM_ZOOM));
    let mut hgt = vec![0.0f32; pts * pts];
    if let Some(dz) = dem {
        for j in 0..pts {
            for i in 0..pts {
                let m = [origin[0] + side * i as f64 / GRID as f64, origin[1] + side * j as f64 / GRID as f64];
                hgt[j * pts + i] = heights.at_zoom(m, dz);
            }
        }
    }
    let step = (side / GRID as f64 * mpu) as f32;
    let mut verts = Vec::with_capacity(pts * pts + 4 * pts);
    for j in 0..pts {
        for i in 0..pts {
            let h = |a: usize, b: usize| hgt[b.min(GRID) * pts + a.min(GRID)];
            let dx = (h(i + 1, j) - h(i.saturating_sub(1), j)) / (step * if i == 0 || i == GRID { 1.0 } else { 2.0 });
            let dy = (h(i, j + 1) - h(i, j.saturating_sub(1))) / (step * if j == 0 || j == GRID { 1.0 } else { 2.0 });
            let nrm = normalize([-dx, -dy, 1.0]);
            verts.push(GroundVert { pos: [i as f32 * step, j as f32 * step, hgt[j * pts + i]], nrm, uv: [i as f32 / GRID as f32, j as f32 / GRID as f32] });
        }
    }
    let skirt = (step * GRID as f32 * 0.03).clamp(3.0, 600.0);
    for e in 0..4 {
        for k in 0..pts {
            let idx = match e {
                0 => k,
                1 => k * pts + GRID,
                2 => GRID * pts + GRID - k,
                _ => (GRID - k) * pts,
            };
            let mut v = verts[idx];
            v.pos[2] -= skirt;
            verts.push(v);
        }
    }
    GroundMesh { origin, mpu, verts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_rectangle_fits_a_turned_box() {
        let a = 0.5f32;
        let (s, c) = a.sin_cos();
        let pts: Vec<[f32; 2]> = [(-10.0, -4.0), (10.0, -4.0), (10.0, 4.0), (-10.0, 4.0)].iter().map(|&(x, y)| [x * c - y * s + 3.0, x * s + y * c - 2.0]).collect();
        let o = obb(&pts);
        assert!((o.hl - 10.0).abs() < 1e-3 && (o.hw - 4.0).abs() < 1e-3, "{o:?}");
        assert!((o.c[0] - 3.0).abs() < 1e-3 && (o.c[1] + 2.0).abs() < 1e-3);
        assert!((o.u[0].abs() - c).abs() < 1e-3);
    }

    fn house(shape: &str) -> Building {
        let mut tags = serde_json::Map::new();
        tags.insert("building".into(), "house".into());
        tags.insert("building:levels".into(), "2".into());
        tags.insert("roof:shape".into(), shape.into());
        let (lon, lat) = (30.5, 50.45);
        let d = 0.0001;
        let ring = [(lon, lat), (lon + 2.0 * d, lat), (lon + 2.0 * d, lat + d), (lon, lat + d)];
        crate::buildings::make(1, &ring, &tags).unwrap()
    }

    #[test]
    fn roofs_stand_above_the_walls_and_face_up() {
        for shape in ["flat", "gabled", "hipped", "pyramidal", "skillion", "dome", "onion", "round"] {
            let b = house(shape);
            let origin = b.ring[0];
            let (m, placed) = buildings(std::slice::from_ref(&b), &Heights::flat(), origin);
            assert_eq!(placed[&b.pid].ground, 0.0);
            assert!(!m.idx.is_empty(), "{shape}");
            let top = m.verts.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max);
            assert!(top > 2.0 * LEVEL_M - 0.01, "{shape}: {top}");
            if shape != "flat" {
                assert!(top > 2.0 * LEVEL_M + 0.5, "{shape} roof rises: {top}");
            }
            // roof surfaces point up
            // (an onion's bulge faces down underneath)
            if shape != "onion" {
                assert!(m.verts.iter().filter(|v| v.flags == mat::ROOF || v.flags == mat::METAL).all(|v| v.nrm[2] > -0.01), "{shape}");
            }
            assert!(m.idx.iter().all(|&i| (i as usize) < m.verts.len()));
        }
    }

    #[test]
    fn bridges_rise_over_the_valley_and_power_lines_hang() {
        let heights = {
            let mut t = crate::terrain::Terrain::new(crate::terrain::Source::Fake);
            t.sync = true;
            let m = geo::to_merc(30.5, 50.45);
            let (x, y) = geo::tile_of(m, 12);
            t.want(&[(12, x, y)]);
            t.heights()
        };
        let a = geo::to_merc(30.5, 50.45);
        let b = geo::to_merc(30.5, 50.452);
        let br = Bridge { id: 1, pts: vec![a, b], kind: BridgeKind::Road, width: 12.0, layer: 1 };
        let mut m = Mesh::new(a);
        bridges(&mut m, &[&br], &heights);
        let (g0, g1) = (heights.at(a), heights.at(b));
        let deck_mid = m.verts.iter().filter(|v| v.flags == mat::DECK).map(|v| v.pos[2]).fold(f32::MIN, f32::max);
        assert!(deck_mid > g0.max(g1), "the deck rises above both ends: {deck_mid} vs {g0} {g1}");
        let line = PowerLine { id: 2, pts: vec![a, geo::to_merc(30.503, 50.45), geo::to_merc(30.506, 50.45)], kind: PowerKind::Line, height: 30.0, cables: 6 };
        let mut m = Mesh::new(a);
        power(&mut m, &[&line], &heights, [0.0, 0.0, 1.0, 1.0]);
        assert!(!m.verts.is_empty());
        // 2 spans x 7 wires x 12 pieces x 6 corners
        assert_eq!(m.lines.len(), 2 * 7 * 12 * 6);
    }

    #[test]
    fn ground_grid_follows_the_terrain_with_skirts() {
        let g = ground(15, 19000, 11000, &Heights::flat());
        assert_eq!(g.verts.len(), (GRID + 1) * (GRID + 1) + 4 * (GRID + 1));
        let idx = ground_indices();
        assert!(idx.iter().all(|&i| (i as usize) < g.verts.len()));
        assert!(g.verts[..(GRID + 1) * (GRID + 1)].iter().all(|v| v.pos[2] == 0.0));
        assert!(g.verts.last().unwrap().pos[2] < 0.0);
    }
}

#[cfg(test)]
mod bench {
    #[test]
    #[ignore]
    fn ground_grid_cost() {
        let mut t = crate::terrain::Terrain::new(crate::terrain::Source::Fake);
        t.sync = true;
        let m = crate::geo::to_merc(30.52, 50.45);
        let (x, y) = crate::geo::tile_of(m, 12);
        t.want(&[(12, x, y)]);
        let h = t.heights();
        let (cx, cy) = crate::geo::tile_of(m, 16);
        let t0 = std::time::Instant::now();
        for i in 0..20 {
            let _ = super::ground(16, cx as i64 + i, cy, &h);
        }
        eprintln!("20 grids: {:.1} ms", t0.elapsed().as_secs_f32() * 1000.0);
        let t0 = std::time::Instant::now();
        let mut s = 0.0;
        for i in 0..100_000 {
            s += h.at_zoom([m[0] + i as f64 * 1e-9, m[1]], 12);
        }
        eprintln!("100k samples: {:.1} ms ({s})", t0.elapsed().as_secs_f32() * 1000.0);
        let t0 = std::time::Instant::now();
        for _ in 0..100 {
            let _ = h.stamp(16, cx, cy);
        }
        eprintln!("100 stamps: {:.3} ms", t0.elapsed().as_secs_f32() * 1000.0);
    }
}
