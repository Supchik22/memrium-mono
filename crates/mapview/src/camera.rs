//! The camera over the map and its projection.
//!
//! The model is the one of web map libraries: the camera looks at `center` on the ground from a distance of
//! `D = 1.5 * height` pixels, tilted by `pitch` from straight down and turned by `bearing` (the compass direction the
//! top of the screen points to). Its focal length equals `D`, so at the screen's middle one pixel of the ground at zoom
//! `z` is one pixel on the screen whatever the tilt, and with no tilt the map is the flat slippy map.
//!
//! World coordinates used here are pixels at the current zoom, relative to `center`: `x` east, `y` south, `z` up.

use crate::geo;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// the point looked at, in the normalised Mercator square
    pub center: [f64; 2],
    /// fractional zoom: 256 * 2^zoom logical pixels around the world
    pub zoom: f64,
    /// degrees, clockwise from north: what the top of the screen faces
    pub bearing: f64,
    /// degrees from looking straight down
    pub pitch: f64,
}

pub const MIN_ZOOM: f64 = 1.0;
pub const MAX_ZOOM: f64 = 19.5;
/// the steepest tilt of the flat (processor) view; the card's view goes further, to the horizon (`set_max_pitch`)
pub const MAX_PITCH: f64 = 60.0;
static MAX_PITCH_NOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The steepest tilt allowed now.
pub fn max_pitch() -> f64 {
    let v = f64::from_bits(MAX_PITCH_NOW.load(std::sync::atomic::Ordering::Relaxed));
    if v > 0.0 { v } else { MAX_PITCH }
}

pub fn set_max_pitch(p: f64) {
    MAX_PITCH_NOW.store(p.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

impl Camera {
    pub fn new(lon: f64, lat: f64, zoom: f64) -> Camera {
        Camera { center: geo::to_merc(lon, lat), zoom, bearing: 0.0, pitch: 0.0 }
    }

    pub fn lonlat(&self) -> (f64, f64) {
        geo::to_lonlat(self.center)
    }

    /// Keep the values in their ranges.
    pub fn clamped(mut self) -> Camera {
        self.zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.pitch = self.pitch.clamp(0.0, max_pitch());
        self.bearing = self.bearing.rem_euclid(360.0);
        self.center = geo::normalise(self.center);
        self
    }
}

/// A camera on a screen of `w` x `h` pixels, with everything the projection needs worked out once.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub cam: Camera,
    pub w: f64,
    pub h: f64,
    /// where the map's left edge is in the window (the sidebar is to its left)
    pub ox: f64,
    /// and its top edge (a map embedded in a panel of another program)
    pub oy: f64,
    /// the world's width in these pixels
    pub ws: f64,
    /// camera distance and focal length
    pub d: f64,
    sb: f64,
    cb: f64,
    sp: f64,
    cp: f64,
}

/// A point in front of the camera: screen position and depth (distance along the view direction).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

impl View {
    /// `scale` = screen pixels per logical pixel (the projection itself does not change with it, only its size).
    pub fn new(cam: Camera, w: f64, h: f64, scale: f64) -> View {
        let (sb, cb) = cam.bearing.to_radians().sin_cos();
        let (sp, cp) = cam.pitch.to_radians().sin_cos();
        View { cam, w, h, ox: 0.0, oy: 0.0, ws: geo::world_size(cam.zoom) * scale, d: 1.5 * h.max(1.0), sb, cb, sp, cp }
    }

    /// The same view on a map whose left edge is `ox` pixels from the window's.
    pub fn at(mut self, ox: f64) -> View {
        self.ox = ox;
        self
    }

    /// The same view on a map whose top left corner is at (`ox`, `oy`) in the window.
    pub fn at_xy(mut self, ox: f64, oy: f64) -> View {
        self.ox = ox;
        self.oy = oy;
        self
    }

    /// World offsets (pixels, from the centre) turned into the screen's frame before the tilt: `u` right, `v` down.
    #[inline]
    pub fn turn(&self, x: f64, y: f64) -> (f64, f64) {
        (x * self.cb + y * self.sb, -x * self.sb + y * self.cb)
    }

    /// The inverse of `turn`.
    #[inline]
    pub fn unturn(&self, u: f64, v: f64) -> (f64, f64) {
        (u * self.cb - v * self.sb, u * self.sb + v * self.cb)
    }

    /// Camera space: (right, down, depth).
    #[inline]
    pub fn to_camera(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let (u, v) = self.turn(x, y);
        [u, v * self.cp - z * self.sp, self.d - v * self.sp - z * self.cp]
    }

    /// A camera-space point on the screen (None when it is behind the camera).
    #[inline]
    pub fn camera_to_screen(&self, c: [f64; 3]) -> Option<Projected> {
        if c[2] <= 1e-6 {
            return None;
        }
        let k = self.d / c[2];
        Some(Projected { x: self.ox + self.w / 2.0 + c[0] * k, y: self.oy + self.h / 2.0 + c[1] * k, depth: c[2] })
    }

    pub fn project(&self, x: f64, y: f64, z: f64) -> Option<Projected> {
        self.camera_to_screen(self.to_camera(x, y, z))
    }

    /// Where on the ground (world offsets) the screen point is; None above the horizon.
    pub fn ground_at(&self, sx: f64, sy: f64) -> Option<[f64; 2]> {
        let (a, b) = (sx - self.ox - self.w / 2.0, sy - self.oy - self.h / 2.0);
        let den = self.d * self.cp + b * self.sp;
        if den <= self.d * 1e-3 {
            return None;
        }
        let v = b * self.d / den;
        let u = a * (self.d - v * self.sp) / self.d;
        let (x, y) = self.unturn(u, v);
        Some([x, y])
    }

    /// The Mercator point under a screen point.
    pub fn screen_to_merc(&self, sx: f64, sy: f64) -> Option<[f64; 2]> {
        let g = self.ground_at(sx, sy)?;
        Some([self.cam.center[0] + g[0] / self.ws, self.cam.center[1] + g[1] / self.ws])
    }

    /// World offsets of a Mercator point (the shortest way round the world in x).
    #[inline]
    pub fn offset(&self, m: [f64; 2]) -> [f64; 2] {
        let mut dx = m[0] - self.cam.center[0];
        dx -= dx.round();
        [dx * self.ws, (m[1] - self.cam.center[1]) * self.ws]
    }

    /// A Mercator point `z` pixels above the ground on the screen.
    pub fn merc_to_screen(&self, m: [f64; 2], z: f64) -> Option<Projected> {
        let o = self.offset(m);
        self.project(o[0], o[1], z)
    }

    /// The camera's place over the ground, in world offsets, and its height.
    pub fn eye(&self) -> [f64; 3] {
        let (x, y) = self.unturn(0.0, self.d * self.sp);
        [x, y, self.d * self.cp]
    }

    /// How many world pixels one screen pixel covers on the ground along screen row `sy` (1 at the middle).
    /// (`render::ground_row` works the same out inline for every row.)
    #[doc(hidden)]
    pub fn footprint(&self, sy: f64) -> Option<f64> {
        let b = sy - self.h / 2.0;
        let den = self.d * self.cp + b * self.sp;
        if den <= self.d * 1e-3 {
            return None;
        }
        let v = b * self.d / den;
        let along = (self.d - v * self.sp) / self.d;
        let deep = self.d * self.d * self.cp / (den * den);
        Some((along * deep).sqrt())
    }
}

/// The camera after zooming to `zoom` with the ground point under screen point `at` staying there.
pub fn zoom_about(cam: Camera, zoom: f64, at: [f64; 2], w: f64, h: f64) -> Camera {
    let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    let before = View::new(cam, w, h, 1.0);
    let mut next = Camera { zoom, ..cam };
    if let (Some(m0), Some(m1)) = (before.screen_to_merc(at[0], at[1]), View::new(next, w, h, 1.0).screen_to_merc(at[0], at[1])) {
        next.center = [next.center[0] + m0[0] - m1[0], next.center[1] + m0[1] - m1[1]];
    }
    next.clamped()
}

/// The camera after the ground under screen point `from` was dragged to `to`.
pub fn pan(cam: Camera, from: [f64; 2], to: [f64; 2], w: f64, h: f64) -> Camera {
    let v = View::new(cam, w, h, 1.0);
    // a drag that reaches over the horizon moves as if the ground there were near
    let (from, to) = (clamp_below_horizon(&v, from), clamp_below_horizon(&v, to));
    match (v.screen_to_merc(from[0], from[1]), v.screen_to_merc(to[0], to[1])) {
        (Some(a), Some(b)) => {
            // far away, a pixel is a long way: keep one drag from flinging the map across the world
            let lim = 4.0 * w.max(h) / v.ws;
            let dx = (a[0] - b[0]).clamp(-lim, lim);
            let dy = (a[1] - b[1]).clamp(-lim, lim);
            Camera { center: [cam.center[0] + dx, cam.center[1] + dy], ..cam }.clamped()
        }
        _ => cam,
    }
}

fn clamp_below_horizon(v: &View, p: [f64; 2]) -> [f64; 2] {
    // rows above about a third of the screen are far away; treat them as that row
    let top = v.h * 0.18;
    [p[0], p[1].max(top)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(pitch: f64, bearing: f64) -> Camera {
        Camera { center: crate::geo::to_merc(30.52, 50.45), zoom: 16.0, bearing, pitch }
    }

    #[test]
    fn flat_view_is_the_slippy_map() {
        let v = View::new(cam(0.0, 0.0), 1280.0, 800.0, 1.0);
        let p = v.project(100.0, -50.0, 0.0).unwrap();
        assert!((p.x - 740.0).abs() < 1e-9 && (p.y - 350.0).abs() < 1e-9);
        let g = v.ground_at(740.0, 350.0).unwrap();
        assert!((g[0] - 100.0).abs() < 1e-9 && (g[1] + 50.0).abs() < 1e-9);
        assert!((v.footprint(400.0).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn ground_picking_inverts_the_projection_when_tilted_and_turned() {
        let v = View::new(cam(55.0, 37.0), 1280.0, 800.0, 2.0);
        for &(x, y) in &[(0.0, 0.0), (300.0, -900.0), (-450.0, 120.0)] {
            let p = v.project(x, y, 0.0).unwrap();
            let g = v.ground_at(p.x, p.y).unwrap();
            assert!((g[0] - x).abs() < 1e-6 && (g[1] - y).abs() < 1e-6, "{x},{y} -> {g:?}");
        }
        // the middle is the centre, things up high are drawn higher on the screen, far things are smaller
        let c = v.project(0.0, 0.0, 0.0).unwrap();
        assert!((c.x - 640.0).abs() < 1e-9 && (c.y - 400.0).abs() < 1e-9);
        assert!(v.project(0.0, 0.0, 50.0).unwrap().y < c.y);
        assert!(v.footprint(100.0).unwrap() > v.footprint(700.0).unwrap());
        // the camera stands south of the centre when looking north
        let e = View::new(cam(45.0, 0.0), 1280.0, 800.0, 1.0).eye();
        assert!(e[0].abs() < 1e-9 && e[1] > 0.0 && e[2] > 0.0);
    }

    #[test]
    fn bearing_turns_the_map() {
        // looking east, a point to the east is above the middle
        let v = View::new(cam(0.0, 90.0), 1000.0, 1000.0, 1.0);
        let p = v.project(100.0, 0.0, 0.0).unwrap();
        assert!((p.x - 500.0).abs() < 1e-9 && (p.y - 400.0).abs() < 1e-9);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        for &(pitch, bearing) in &[(0.0, 0.0), (50.0, -30.0)] {
            let c = cam(pitch, bearing);
            let at = [900.0, 520.0];
            let before = View::new(c, 1280.0, 800.0, 1.0).screen_to_merc(at[0], at[1]).unwrap();
            let z = zoom_about(c, 17.3, at, 1280.0, 800.0);
            assert!((z.zoom - 17.3).abs() < 1e-12);
            let after = View::new(z, 1280.0, 800.0, 1.0).screen_to_merc(at[0], at[1]).unwrap();
            assert!((before[0] - after[0]).abs() < 1e-12 && (before[1] - after[1]).abs() < 1e-12);
        }
        // panning moves the ground with the pointer
        let c = cam(0.0, 0.0);
        let p = pan(c, [600.0, 400.0], [700.0, 400.0], 1280.0, 800.0);
        let v = View::new(p, 1280.0, 800.0, 1.0);
        let m0 = View::new(c, 1280.0, 800.0, 1.0).screen_to_merc(600.0, 400.0).unwrap();
        let m1 = v.screen_to_merc(700.0, 400.0).unwrap();
        assert!((m0[0] - m1[0]).abs() < 1e-12);
    }
}
