//! Web Mercator maths: longitude/latitude, the normalised Mercator square (0..1 both ways, y down, the whole world),
//! slippy-map tiles (`z/x/y`, 256 px each) and ground distances.

use std::f64::consts::PI;

/// Pixels along a tile's side.
pub const TILE: f64 = 256.0;
/// The equator's length in metres (the WGS84 sphere Web Mercator uses).
pub const EARTH: f64 = 40_075_016.686;
/// The Mercator square ends here (north and south).
pub const MAX_LAT: f64 = 85.051_128_779_806_59;
/// The deepest zoom the tile server has.
pub const MAX_TILE_ZOOM: u8 = 19;

/// Longitude/latitude (degrees) to the normalised Mercator square.
pub fn to_merc(lon: f64, lat: f64) -> [f64; 2] {
    let lat = lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    let x = (lon + 180.0) / 360.0;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0;
    [x, y]
}

/// The normalised Mercator square back to (longitude, latitude) in degrees.
pub fn to_lonlat(m: [f64; 2]) -> (f64, f64) {
    let lon = m[0] * 360.0 - 180.0;
    let n = PI * (1.0 - 2.0 * m[1]);
    let lat = n.sinh().atan().to_degrees();
    (lon, lat)
}

/// The world's width in (logical) pixels at zoom `z`.
pub fn world_size(z: f64) -> f64 {
    TILE * z.exp2()
}

/// The tile at zoom `z` that holds Mercator point `m` (x wrapped round the world, y clamped).
pub fn tile_of(m: [f64; 2], z: u8) -> (u32, u32) {
    let n = 1u64 << z;
    let x = ((m[0] * n as f64).floor() as i64).rem_euclid(n as i64) as u32;
    let y = ((m[1] * n as f64).floor() as i64).clamp(0, n as i64 - 1) as u32;
    (x, y)
}

/// A tile's corners in the Mercator square: [x0, y0, x1, y1].
pub fn tile_rect(z: u8, x: u32, y: u32) -> [f64; 4] {
    let n = (1u64 << z) as f64;
    [x as f64 / n, y as f64 / n, (x + 1) as f64 / n, (y + 1) as f64 / n]
}

/// A tile as a bounding box in degrees: (south, west, north, east), the order Overpass wants.
pub fn tile_bbox(z: u8, x: u32, y: u32) -> (f64, f64, f64, f64) {
    let r = tile_rect(z, x, y);
    let (w, n) = to_lonlat([r[0], r[1]]);
    let (e, s) = to_lonlat([r[2], r[3]]);
    (s, w, n, e)
}

/// Metres per unit of the Mercator square at latitude `lat` (the scale grows towards the poles).
pub fn metres_per_unit(lat: f64) -> f64 {
    EARTH * lat.to_radians().cos()
}

/// Ground metres per logical pixel at latitude `lat` and zoom `z`.
pub fn metres_per_pixel(lat: f64, z: f64) -> f64 {
    metres_per_unit(lat) / world_size(z)
}

/// The longest round length (1, 2 or 5 times a power of ten) not over `max_m` metres, with its label.
pub fn nice_length(max_m: f64) -> (f64, String) {
    if !(max_m > 0.0) {
        return (0.0, String::new());
    }
    let p = 10f64.powf(max_m.log10().floor());
    let m = [5.0, 2.0, 1.0].iter().map(|k| k * p).find(|v| *v <= max_m).unwrap_or(p);
    let label = if m >= 1000.0 { format!("{} km", trim(m / 1000.0)) } else if m >= 1.0 { format!("{} m", trim(m)) } else { format!("{} cm", trim(m * 100.0)) };
    (m, label)
}

fn trim(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

/// "50.4501° N, 30.5234° E".
pub fn format_coords(lon: f64, lat: f64) -> String {
    format!("{:.4}° {}, {:.4}° {}", lat.abs(), if lat >= 0.0 { "N" } else { "S" }, lon.abs(), if lon >= 0.0 { "E" } else { "W" })
}

/// Wrap a Mercator x into 0..1 and keep y inside the square.
pub fn normalise(m: [f64; 2]) -> [f64; 2] {
    [m[0].rem_euclid(1.0), m[1].clamp(0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercator_round_trips_and_knows_the_corners() {
        for &(lon, lat) in &[(30.5234, 50.4501), (-122.4, 37.77), (0.0, 0.0), (179.9, -60.0)] {
            let m = to_merc(lon, lat);
            let (lo, la) = to_lonlat(m);
            assert!((lo - lon).abs() < 1e-9 && (la - lat).abs() < 1e-9, "{lon},{lat} -> {lo},{la}");
        }
        assert_eq!(to_merc(0.0, 0.0), [0.5, 0.5]);
        let top = to_merc(-180.0, MAX_LAT);
        assert!(top[0].abs() < 1e-12 && top[1].abs() < 1e-9);
    }

    #[test]
    fn tiles_match_the_slippy_map_scheme() {
        // Kyiv at zoom 16 (checked against the formula on the OSM wiki)
        let m = to_merc(30.5234, 50.4501);
        assert_eq!(tile_of(m, 16), (38324, 22098));
        assert_eq!(tile_of(m, 0), (0, 0));
        // the tile's box holds the point
        let (s, w, n, e) = tile_bbox(16, 38324, 22098);
        assert!(s < 50.4501 && 50.4501 < n && w < 30.5234 && 30.5234 < e);
        // x wraps, y clamps
        assert_eq!(tile_of([1.25, 0.5], 2), (1, 2));
        assert_eq!(tile_of([0.5, 1.5], 2), (2, 3));
    }

    #[test]
    fn ground_scale_and_round_lengths() {
        // the well-known 156 543 m per pixel at zoom 0 on the equator
        assert!((metres_per_pixel(0.0, 0.0) - 156_543.03).abs() < 0.1);
        assert!((metres_per_pixel(60.0, 1.0) - 156_543.03 / 4.0).abs() < 0.1);
        assert_eq!(nice_length(730.0), (500.0, "500 m".into()));
        assert_eq!(nice_length(2400.0), (2000.0, "2 km".into()));
        assert_eq!(nice_length(1.5), (1.0, "1 m".into()));
    }
}

/// The latitude (radians) of the middle of a tile.
pub fn tile_lat(k: (u8, u32, u32)) -> f64 {
    let n = (1u64 << k.0) as f64;
    (std::f64::consts::PI * (1.0 - 2.0 * (k.2 as f64 + 0.5) / n)).sinh().atan()
}
