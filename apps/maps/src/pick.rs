//! What is under the pointer in the 3D view drawn by the card: a ray from the eye through the pixel, tried against
//! every loaded building as a prism standing on its ground (roofs counted as flat at the top).

use crate::buildings::Building;
use crate::camera::View;

/// The ray through screen point (`sx`, `sy`) in world px: (origin, direction).
pub fn ray(v: &View, sx: f64, sy: f64) -> ([f64; 3], [f64; 3]) {
    let (sb, cb) = v.cam.bearing.to_radians().sin_cos();
    let (sp, cp) = v.cam.pitch.to_radians().sin_cos();
    // camera space: right, down, depth -> world (the inverse of `View::to_camera` without its shift)
    let to_world = |c: [f64; 3]| -> [f64; 3] {
        let vv = c[1] * cp - c[2] * sp;
        let z = -c[1] * sp - c[2] * cp;
        let u = c[0];
        [u * cb - vv * sb, u * sb + vv * cb, z]
    };
    let dir = to_world([sx - v.w / 2.0, sy - v.h / 2.0, v.d]);
    let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    (v.eye(), [dir[0] / l, dir[1] / l, dir[2] / l])
}

/// The nearest building the ray meets. `ground(b)` is the height (metres) a building stands on, `ppm` world px a
/// metre, `elev` the centre's ground, `rise` how far the buildings have grown.
pub fn pick<'a>(v: &View, sx: f64, sy: f64, list: impl Iterator<Item = &'a Building>, ground: impl Fn(&Building) -> f32, ppm: f64, elev: f64, rise: f64) -> Option<u64> {
    let (o, d) = ray(v, sx, sy);
    let mut best: Option<(f64, u64)> = None;
    let mut pts: Vec<[f64; 2]> = Vec::new();
    for b in list {
        let g = ground(b) as f64;
        let base = elev + (g - elev) * rise;
        let z0 = (base + b.min as f64 * rise - elev) * ppm;
        let z1 = (base + b.height as f64 * rise - elev) * ppm;
        // the box first
        let a = v.offset([b.bbox[0], b.bbox[1]]);
        let c = v.offset([b.bbox[2], b.bbox[3]]);
        let Some((tn, tf)) = slab(o, d, [a[0], a[1], z0], [c[0], c[1], z1]) else { continue };
        if best.is_some_and(|(t, _)| tn > t) {
            continue;
        }
        pts.clear();
        pts.extend(b.ring.iter().map(|m| v.offset(*m)));
        let mut hit: Option<f64> = None;
        // the roof
        if d[2].abs() > 1e-12 {
            let t = (z1 - o[2]) / d[2];
            if t > 0.0 && t >= tn - 1e-6 && t <= tf + 1e-6 {
                let p = [o[0] + d[0] * t, o[1] + d[1] * t];
                if inside(&pts, p) {
                    hit = Some(t);
                }
            }
        }
        // the walls
        let n = pts.len();
        for i in 0..n {
            let (p, q) = (pts[i], pts[(i + 1) % n]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let den = d[0] * e[1] - d[1] * e[0];
            if den.abs() < 1e-12 {
                continue;
            }
            let w = [p[0] - o[0], p[1] - o[1]];
            let t = (w[0] * e[1] - w[1] * e[0]) / den;
            let s = (w[0] * d[1] - w[1] * d[0]) / den;
            if t > 0.0 && (0.0..=1.0).contains(&s) {
                let z = o[2] + d[2] * t;
                if z >= z0 && z <= z1 && hit.is_none_or(|h| t < h) {
                    hit = Some(t);
                }
            }
        }
        if let Some(t) = hit {
            if best.is_none_or(|(bt, _)| t < bt) {
                best = Some((t, b.id));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Where the ray is inside a box: (enter, leave), None when it misses.
fn slab(o: [f64; 3], d: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0.0f64, f64::MAX);
    for i in 0..3 {
        if d[i].abs() < 1e-12 {
            if o[i] < lo[i].min(hi[i]) || o[i] > lo[i].max(hi[i]) {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, t1))
}

fn inside(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut c = false;
    let n = ring.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn the_ray_goes_through_its_pixel() {
        let cam = Camera { center: crate::geo::to_merc(30.5, 50.4), zoom: 16.0, bearing: 20.0, pitch: 45.0 };
        let v = View::new(cam, 1000.0, 700.0, 1.0);
        let p = v.project(80.0, -60.0, 25.0).unwrap();
        let (o, d) = ray(&v, p.x, p.y);
        // the ray passes the point
        let w = [80.0 - o[0], -60.0 - o[1], 25.0 - o[2]];
        let t = w[0] * d[0] + w[1] * d[1] + w[2] * d[2];
        let miss = ((o[0] + d[0] * t - 80.0).powi(2) + (o[1] + d[1] * t + 60.0).powi(2) + (o[2] + d[2] * t - 25.0).powi(2)).sqrt();
        assert!(miss < 1e-6, "{miss}");
    }

    #[test]
    fn a_tall_building_is_picked_by_its_wall() {
        let cam = Camera { center: crate::geo::to_merc(30.5, 50.4), zoom: 17.0, bearing: 0.0, pitch: 50.0 };
        let v = View::new(cam, 1000.0, 700.0, 1.0);
        let mut tags = serde_json::Map::new();
        tags.insert("building".into(), "yes".into());
        tags.insert("height".into(), "60".into());
        let (lon, lat) = (30.5, 50.4);
        let b = crate::buildings::make(7, &[(lon, lat), (lon + 0.0003, lat), (lon + 0.0003, lat + 0.0002), (lon, lat + 0.0002)], &tags).unwrap();
        let ppm = v.ws / crate::geo::metres_per_unit(lat);
        // a point high on its south wall
        let m = crate::geo::to_merc(lon + 0.00015, lat);
        let o = v.offset(m);
        let p = v.project(o[0], o[1], 50.0 * ppm).unwrap();
        assert_eq!(pick(&v, p.x, p.y, std::iter::once(&b), |_| 0.0, ppm, 0.0, 1.0), Some(7));
        // flat (not risen) it is only where its footprint is
        assert_eq!(pick(&v, p.x, p.y, std::iter::once(&b), |_| 0.0, ppm, 0.0, 0.0), None);
    }
}
