//! Which map tiles the 3D ground is made of: a quadtree walked from the whole world down, keeping what the camera sees
//! and splitting tiles until their texels are about a screen pixel where they are nearest the eye. Near tiles end up
//! fine, far ones coarse, and nothing behind the camera or beyond the haze is drawn.

use crate::camera::View;
use crate::geo;

/// A tile of the ground: zoom, column (may run past the world's edge: a copy of the world beside it) and row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    pub z: u8,
    pub ix: i64,
    pub iy: u32,
}

impl Cell {
    /// The tile key with the column wrapped round the world.
    pub fn key(&self) -> (u8, u32, u32) {
        let n = 1i64 << self.z;
        (self.z, self.ix.rem_euclid(n) as u32, self.iy)
    }
}

/// The deepest tiles drawn
const MAX_Z: u8 = 19;
/// at most this many tiles in a frame
const MAX_CELLS: usize = 420;

/// The cells to draw for a view (world pixels of the view are logical pixels), nearest first, and how far the ground
/// is drawn (world pixels from the eye).
pub fn select(v: &View, far: f64) -> Vec<Cell> {
    let eye = v.eye();
    let mut out: Vec<(f64, Cell)> = Vec::new();
    let mut stack: Vec<Cell> = (-1..=1).map(|ix| Cell { z: 0, ix, iy: 0 }).collect();
    while let Some(c) = stack.pop() {
        let n = (1u64 << c.z) as f64;
        // the tile's corners in world pixels from the view's centre
        let x0 = (c.ix as f64 / n - v.cam.center[0]) * v.ws;
        let x1 = ((c.ix + 1) as f64 / n - v.cam.center[0]) * v.ws;
        let y0 = (c.iy as f64 / n - v.cam.center[1]) * v.ws;
        let y1 = ((c.iy + 1) as f64 / n - v.cam.center[1]) * v.ws;
        // nearest point of the tile to the eye (on the ground)
        let (nx, ny) = (eye[0].clamp(x0, x1), eye[1].clamp(y0, y1));
        let dist = ((nx - eye[0]).powi(2) + (ny - eye[1]).powi(2) + eye[2] * eye[2]).sqrt();
        if dist > far {
            continue;
        }
        if !visible(v, [x0, y0, x1, y1]) {
            continue;
        }
        // split while a texel here would be larger than about a pixel
        let want = v.cam.zoom - (dist / v.d).max(1.0).log2();
        let split = c.z < MAX_Z && (c.z as f64) < want.round() && out.len() + stack.len() < MAX_CELLS;
        if split {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                stack.push(Cell { z: c.z + 1, ix: c.ix * 2 + dx, iy: c.iy * 2 + dy });
            }
        } else {
            out.push((dist, c));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, c)| c).collect()
}

/// Could any of the ground rectangle (world pixels, a little above it too for hills) be on the screen?
fn visible(v: &View, r: [f64; 4]) -> bool {
    let (mut sx0, mut sy0, mut sx1, mut sy1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut behind = 0;
    let near = v.d * 0.002;
    // hills stand up a little: the corners are looked at at the ground and some way above it
    let lift = (v.ws / geo::metres_per_unit(geo::to_lonlat(v.cam.center).1)) * 400.0;
    for (x, y) in [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])] {
        for z in [0.0, lift.min(v.d * 2.0)] {
            let c = v.to_camera(x, y, z);
            if c[2] < near {
                behind += 1;
                continue;
            }
            let k = v.d / c[2];
            let (px, py) = (v.w / 2.0 + c[0] * k, v.h / 2.0 + c[1] * k);
            sx0 = sx0.min(px);
            sy0 = sy0.min(py);
            sx1 = sx1.max(px);
            sy1 = sy1.max(py);
        }
    }
    if behind == 8 {
        return false;
    }
    if behind > 0 {
        // partly behind the camera: the part in front reaches out to the screen's edge; keep it unless it is all to
        // one side of the screen where the front part is
        return true;
    }
    let m = 0.05 * v.w.max(v.h);
    !(sx1 < -m || sx0 > v.w + m || sy1 < -m || sy0 > v.h + m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn a_flat_view_takes_tiles_of_its_zoom() {
        let cam = Camera { center: geo::to_merc(30.52, 50.45), zoom: 16.0, bearing: 0.0, pitch: 0.0 };
        let v = View::new(cam, 1280.0, 800.0, 1.0);
        let cells = select(&v, v.d * 6.0);
        assert!(!cells.is_empty());
        assert!(cells.iter().all(|c| c.z == 16), "{:?}", cells.iter().map(|c| c.z).collect::<Vec<_>>());
        // 1280 x 800 at 256 px a tile: 6 x 5 or so
        assert!(cells.len() >= 20 && cells.len() <= 40, "{}", cells.len());
    }

    #[test]
    fn a_tilted_view_is_fine_near_and_coarse_far() {
        let cam = Camera { center: geo::to_merc(30.52, 50.45), zoom: 16.0, bearing: 30.0, pitch: 70.0 };
        let v = View::new(cam, 1280.0, 800.0, 1.0);
        let cells = select(&v, v.d * 8.0);
        let zs: Vec<u8> = cells.iter().map(|c| c.z).collect();
        assert!(zs.iter().max().unwrap() >= &16);
        assert!(zs.iter().min().unwrap() <= &14, "{zs:?}");
        assert!(cells.len() < MAX_CELLS);
    }
}
