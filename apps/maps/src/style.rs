//! Our map's look: what is drawn from a vector tile (`vector.rs`) and in which colours. A tile is drawn at `side` pixels
//! (512 for a 256-pixel tile: sharp on a sharp screen), in a light or a dark palette of its own. The dark one is not the
//! light one turned over: its colours are chosen, so lettering and outlines keep their edges.
//!
//! The names are not here: they are drawn on the screen by `labels.rs`, upright whatever the map is turned to.

use crate::tiles::Tile;
use crate::vector::{self, Feature, Geom, Key, Layer, VTile};
use resvg::tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

pub(crate) type Rgb = [u8; 3];

/// Every colour of the map, in one look.
pub struct Palette {
    pub(crate) land: Rgb,
    pub(crate) wood: Rgb,
    pub(crate) grass: Rgb,
    pub(crate) farm: Rgb,
    pub(crate) sand: Rgb,
    pub(crate) ice: Rgb,
    pub(crate) wet: Rgb,
    pub(crate) rock: Rgb,
    pub(crate) residential: Rgb,
    pub(crate) commercial: Rgb,
    pub(crate) industrial: Rgb,
    pub(crate) civic: Rgb,
    pub(crate) cemetery: Rgb,
    pub(crate) park: Rgb,
    pub(crate) water: Rgb,
    pub(crate) building: Rgb,
    pub(crate) building_edge: Rgb,
    pub(crate) runway: Rgb,
    /// (fill, casing) of the road classes
    pub(crate) motorway: [Rgb; 2],
    pub(crate) trunk: [Rgb; 2],
    pub(crate) primary: [Rgb; 2],
    pub(crate) secondary: [Rgb; 2],
    pub(crate) tertiary: [Rgb; 2],
    pub(crate) minor: [Rgb; 2],
    pub(crate) path: Rgb,
    pub(crate) rail: Rgb,
    pub(crate) boundary: Rgb,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            land: [28, 30, 34],
            wood: [30, 44, 36],
            grass: [33, 48, 38],
            farm: [35, 40, 36],
            sand: [48, 45, 38],
            ice: [44, 52, 58],
            wet: [31, 46, 44],
            rock: [40, 40, 42],
            residential: [32, 34, 38],
            commercial: [35, 33, 37],
            industrial: [36, 34, 42],
            civic: [42, 38, 36],
            cemetery: [30, 42, 36],
            park: [31, 50, 38],
            water: [22, 42, 66],
            building: [47, 50, 57],
            building_edge: [64, 68, 77],
            runway: [48, 49, 54],
            motorway: [[196, 120, 56], [112, 66, 30]],
            trunk: [[186, 134, 70], [104, 74, 38]],
            primary: [[170, 140, 84], [96, 78, 44]],
            secondary: [[150, 140, 100], [86, 80, 54]],
            tertiary: [[124, 129, 142], [58, 61, 68]],
            minor: [[104, 109, 122], [52, 55, 62]],
            path: [96, 92, 86],
            rail: [96, 98, 108],
            boundary: [120, 100, 140],
        }
    } else {
        Palette {
            land: [243, 241, 236],
            wood: [201, 224, 187],
            grass: [215, 233, 199],
            farm: [236, 238, 222],
            sand: [244, 236, 206],
            ice: [236, 245, 249],
            wet: [208, 228, 211],
            rock: [226, 223, 219],
            residential: [237, 234, 228],
            commercial: [246, 236, 232],
            industrial: [236, 231, 240],
            civic: [248, 238, 224],
            cemetery: [206, 226, 206],
            park: [200, 230, 186],
            water: [166, 206, 240],
            building: [226, 221, 214],
            building_edge: [208, 202, 194],
            runway: [226, 226, 230],
            motorway: [[250, 172, 88], [216, 128, 48]],
            trunk: [[251, 196, 104], [216, 156, 64]],
            primary: [[253, 214, 122], [220, 178, 84]],
            secondary: [[255, 236, 156], [222, 202, 112]],
            tertiary: [[255, 255, 255], [208, 202, 190]],
            minor: [[255, 255, 255], [214, 209, 200]],
            path: [186, 175, 163],
            rail: [150, 150, 162],
            boundary: [150, 120, 170],
        }
    }
}

fn paint(c: Rgb, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(c[0], c[1], c[2], a));
    p.anti_alias = true;
    p
}

/// Where the geometry of a parent tile lands in the pixels of the tile being drawn.
#[derive(Clone, Copy)]
struct Frame {
    /// pixels per tile unit, and where the window starts (in units)
    k: f32,
    ox: f32,
    oy: f32,
    side: f32,
}

impl Frame {
    fn at(&self, p: [f32; 2]) -> (f32, f32) {
        ((p[0] - self.ox) * self.k, (p[1] - self.oy) * self.k)
    }
    /// Is any of the points near enough to the tile for the shape to matter?
    fn near(&self, pts: &[[f32; 2]], pad: f32) -> bool {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            let (x, y) = self.at(*p);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        x1 >= -pad && y1 >= -pad && x0 <= self.side + pad && y0 <= self.side + pad
    }
}

fn poly_path(f: &Frame, rings: &[Vec<[f32; 2]>]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for r in rings {
        for (i, p) in r.iter().enumerate() {
            let (x, y) = f.at(*p);
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.close();
    }
    pb.finish()
}

fn line_path(f: &Frame, lines: &[Vec<[f32; 2]>]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for l in lines {
        for (i, p) in l.iter().enumerate() {
            let (x, y) = f.at(*p);
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
    }
    pb.finish()
}

/// Metres on the ground one pixel of a 256-pixel tile of zoom `z` covers at the latitude of tile row `y`.
fn metres_per_pixel(z: u8, y: u32) -> f64 {
    let n = (1u64 << z) as f64;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * (y as f64 + 0.5) / n)).sinh().atan();
    156_543.033_92 * lat.cos() / n
}

/// The width in tile pixels of a road of `metres` across: never thinner than `min` (the map must be readable far out).
fn px_width(metres: f64, mpp: f64, min: f32, side: f32) -> f32 {
    (((metres / mpp) as f32).max(min)) * side / 256.0
}

/// One tile drawn: `k` the tile asked for, `win` the part of the vector tile it is (x, y, size in 0..1, see
/// `vector::parent_of`).
pub fn render(v: &VTile, k: Key, win: [f64; 3], dark: bool, side: usize) -> Tile {
    let pal = palette(dark);
    let s = side as f32;
    let mut pm = Pixmap::new(side as u32, side as u32).expect("tile size");
    pm.fill(Color::from_rgba8(pal.land[0], pal.land[1], pal.land[2], 255));
    let mpp = metres_per_pixel(k.0, k.2);
    let frame_of = |extent: f32| Frame { k: s / (extent * win[2] as f32), ox: win[0] as f32 * extent, oy: win[1] as f32 * extent, side: s };

    // the ground, the water and what stands on it
    for (name, order) in [("landcover", 0), ("landuse", 1), ("park", 2), ("water", 3)] {
        let Some(l) = v.layer(name) else { continue };
        let f = frame_of(l.extent);
        for feat in &l.features {
            let Geom::Polys(rings) = &feat.geom else { continue };
            if !f.near(&rings.concat(), 4.0) {
                continue;
            }
            let c = match order {
                0 => match feat.str("class") {
                    "wood" => pal.wood,
                    "grass" => pal.grass,
                    "farmland" => pal.farm,
                    "sand" => pal.sand,
                    "ice" => pal.ice,
                    "wetland" => pal.wet,
                    "rock" => pal.rock,
                    _ => pal.grass,
                },
                1 => match feat.str("class") {
                    "residential" | "suburb" | "neighbourhood" | "quarter" => pal.residential,
                    "commercial" | "retail" => pal.commercial,
                    "industrial" | "railway" | "garages" => pal.industrial,
                    "school" | "university" | "college" | "kindergarten" | "hospital" | "stadium" | "pitch" | "playground" => pal.civic,
                    "cemetery" => pal.cemetery,
                    "park" | "garden" | "recreation_ground" | "dog_park" | "grass" | "village_green" => pal.park,
                    _ => pal.residential,
                },
                2 => pal.park,
                _ => pal.water,
            };
            // (a wide faint land use should not shout: residential is almost the land itself)
            if let Some(p) = poly_path(&f, rings) {
                pm.fill_path(&p, &paint(c, 255), FillRule::EvenOdd, Transform::identity(), None);
            }
        }
    }
    if let Some(l) = v.layer("waterway") {
        let f = frame_of(l.extent);
        for feat in &l.features {
            let Geom::Lines(lines) = &feat.geom else { continue };
            let m = match feat.str("class") {
                "river" => 14.0,
                "canal" => 8.0,
                "stream" => 2.5,
                _ => 2.0,
            };
            if let Some(p) = line_path(&f, lines) {
                let st = Stroke { width: px_width(m, mpp, 0.8, s), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                pm.stroke_path(&p, &paint(pal.water, 255), &st, Transform::identity(), None);
            }
        }
    }
    if let Some(l) = v.layer("aeroway") {
        draw_aeroway(&mut pm, l, &frame_of(l.extent), &pal, mpp, s);
    }
    if let Some(l) = v.layer("building") {
        let f = frame_of(l.extent);
        let edge = Stroke { width: 0.6 * s / 256.0 * 1.4, line_join: LineJoin::Round, ..Stroke::default() };
        for feat in &l.features {
            let Geom::Polys(rings) = &feat.geom else { continue };
            if !f.near(&rings.concat(), 2.0) {
                continue;
            }
            if let Some(p) = poly_path(&f, rings) {
                pm.fill_path(&p, &paint(pal.building, 255), FillRule::EvenOdd, Transform::identity(), None);
                pm.stroke_path(&p, &paint(pal.building_edge, 255), &edge, Transform::identity(), None);
            }
        }
    }
    if let Some(l) = v.layer("transportation") {
        draw_roads(&mut pm, l, &frame_of(l.extent), &pal, mpp, s, k.0);
    }
    if let Some(l) = v.layer("boundary") {
        let f = frame_of(l.extent);
        for feat in &l.features {
            let Geom::Lines(lines) = &feat.geom else { continue };
            if feat.num("admin_level").unwrap_or(9.0) > 4.0 || feat.num("maritime") == Some(1.0) {
                continue;
            }
            if let Some(p) = line_path(&f, lines) {
                let w = 1.1 * s / 256.0;
                let st = Stroke { width: w, dash: StrokeDash::new(vec![5.0 * w, 3.0 * w], 0.0), ..Stroke::default() };
                pm.stroke_path(&p, &paint(pal.boundary, 150), &st, Transform::identity(), None);
            }
        }
    }
    let px = pm.data().chunks_exact(4).map(|p| crate::tiles::pack(p[0], p[1], p[2])).collect();
    Tile { px, side, night: dark }
}

fn draw_aeroway(pm: &mut Pixmap, l: &Layer, f: &Frame, pal: &Palette, mpp: f64, s: f32) {
    for feat in &l.features {
        match &feat.geom {
            Geom::Polys(rings) if f.near(&rings.concat(), 4.0) => {
                if let Some(p) = poly_path(f, rings) {
                    pm.fill_path(&p, &paint(pal.runway, 255), FillRule::EvenOdd, Transform::identity(), None);
                }
            }
            Geom::Lines(lines) => {
                let m = if feat.str("class") == "runway" { 45.0 } else { 18.0 };
                if let Some(p) = line_path(f, lines) {
                    let st = Stroke { width: px_width(m, mpp, 1.0, s), ..Stroke::default() };
                    pm.stroke_path(&p, &paint(pal.runway, 255), &st, Transform::identity(), None);
                }
            }
            _ => {}
        }
    }
}

/// A road class: how wide it is (metres), the least it is drawn (pixels), the colours, and where it stands in the order
/// (the biggest are on top).
pub(crate) struct Class {
    pub rank: u8,
    pub metres: f64,
    pub min: f32,
    pub colours: Option<[Rgb; 2]>,
}

pub(crate) fn class_of(feat: &Feature, pal: &Palette) -> Option<Class> {
    let c = |rank, metres, min, colours| Some(Class { rank, metres, min, colours });
    match feat.str("class") {
        "motorway" => c(9, 16.0, 1.6, Some(pal.motorway)),
        "trunk" => c(8, 14.0, 1.5, Some(pal.trunk)),
        "primary" => c(7, 12.0, 1.4, Some(pal.primary)),
        "secondary" => c(6, 10.0, 1.3, Some(pal.secondary)),
        "tertiary" => c(5, 8.5, 1.2, Some(pal.tertiary)),
        "minor" | "busway" | "raceway" => c(4, 6.5, 1.0, Some(pal.minor)),
        "service" | "track" => c(3, 3.5, 0.8, Some(pal.minor)),
        "path" | "pier" => c(2, 1.6, 0.7, None),
        "rail" | "transit" => c(1, 2.6, 0.8, None),
        "ferry" => c(0, 1.5, 0.8, None),
        _ => None,
    }
}

fn draw_roads(pm: &mut Pixmap, l: &Layer, f: &Frame, pal: &Palette, mpp: f64, s: f32, zoom: u8) {
    // (tunnels, then the ground, then bridges; the small under the big)
    let mut roads: Vec<(u8, u8, Class, &Vec<Vec<[f32; 2]>>)> = Vec::new();
    for feat in &l.features {
        let Geom::Lines(lines) = &feat.geom else { continue };
        let Some(class) = class_of(feat, pal) else { continue };
        if !f.near(&lines.concat(), 12.0) {
            continue;
        }
        let level = match feat.str("brunnel") {
            "tunnel" => 0,
            "bridge" => 2,
            _ => 1,
        };
        // (a metro under the street, a footway under a road: nothing to see from above)
        if level == 0 && class.colours.is_none() {
            continue;
        }
        roads.push((level, class.rank, class, lines));
    }
    roads.sort_by_key(|r| (r.0, r.1));
    for level in 0..3u8 {
        let group: Vec<&(u8, u8, Class, &Vec<Vec<[f32; 2]>>)> = roads.iter().filter(|r| r.0 == level).collect();
        let tunnel = level == 0;
        // the outlines first, so that crossings read as joined
        for pass in 0..2 {
            for (_, _, class, lines) in &group {
                let Some(path) = line_path(f, lines) else { continue };
                let w = px_width(class.metres, mpp, class.min, s);
                let st_round = |width: f32| Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                match class.colours {
                    Some(c) => {
                        if pass == 0 {
                            // (a thin road has no room for an outline)
                            let casing = if level == 2 { 2.2 } else { 1.4 } * s / 256.0 * 1.4;
                            if w > 2.0 * s / 256.0 || level == 2 {
                                pm.stroke_path(&path, &paint(c[1], if tunnel { 110 } else { 255 }), &st_round(w + casing), Transform::identity(), None);
                            }
                        } else {
                            pm.stroke_path(&path, &paint(c[0], if tunnel { 150 } else { 255 }), &st_round(w), Transform::identity(), None);
                        }
                    }
                    None if pass == 1 => {
                        let u = s / 256.0;
                        let (colour, dash): (Rgb, Option<Vec<f32>>) = match class.rank {
                            2 => (pal.path, Some(vec![2.5 * u, 2.0 * u])),
                            1 => (pal.rail, Some(vec![5.0 * u, 4.0 * u])),
                            _ => (pal.water, Some(vec![4.0 * u, 3.0 * u])),
                        };
                        let st = Stroke { width: w.max(0.8 * u), dash: dash.and_then(|d| StrokeDash::new(d, 0.0)), ..Stroke::default() };
                        // a railway has a solid thin line under its dashes
                        if class.rank == 1 && zoom >= 13 {
                            pm.stroke_path(&path, &paint(colour, 180), &Stroke { width: w * 0.5, ..Stroke::default() }, Transform::identity(), None);
                        }
                        pm.stroke_path(&path, &paint(colour, if class.rank == 2 { 170 } else { 255 }), &st, Transform::identity(), None);
                    }
                    None => {}
                }
            }
        }
    }
}

/// A tile with nothing in it but the land: what is shown where the data has not come.
pub fn blank(dark: bool, side: usize) -> Tile {
    let c = palette(dark).land;
    Tile { px: vec![crate::tiles::pack(c[0], c[1], c[2]); side * side], side, night: dark }
}

/// How sharp the vector tiles are drawn: pixels per logical pixel of the tile.
pub const DETAIL: usize = 2;

pub fn side() -> usize {
    crate::tiles::SIDE * DETAIL
}

/// The way from a tile key to its picture, for the workers.
pub fn tile(k: Key, v: &VTile, win: [f64; 3], dark: bool) -> Tile {
    render(v, k, win, dark, side())
}

#[allow(unused)]
fn _uses(_: &vector::Val) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixel of a tile as (r, g, b).
    fn at(t: &Tile, x: usize, y: usize) -> [u8; 3] {
        let p = t.px[y * t.side + x];
        [(p >> 16) as u8, (p >> 8) as u8, p as u8]
    }

    fn feat(props: &[(&str, vector::Val)], geom: Geom) -> Feature {
        Feature { id: 0, props: props.iter().map(|(k, v)| (std::sync::Arc::from(*k), v.clone())).collect(), geom }
    }
    fn s(v: &str) -> vector::Val {
        vector::Val::Str(v.into())
    }
    fn layer(name: &str, features: Vec<Feature>) -> Layer {
        Layer { name: name.into(), extent: 4096.0, features }
    }

    #[test]
    fn water_and_roads_are_drawn_in_the_palette_and_the_dark_one_is_its_own() {
        let water = feat(&[], Geom::Polys(vec![vec![[0.0, 0.0], [2048.0, 0.0], [2048.0, 4096.0], [0.0, 4096.0], [0.0, 0.0]]]));
        let road = feat(&[("class", s("primary"))], Geom::Lines(vec![vec![[0.0, 3000.0], [4096.0, 3000.0]]]));
        let v = VTile { layers: vec![layer("water", vec![water]), layer("transportation", vec![road])] };
        let key = (16, 38320, 22100);
        for dark in [false, true] {
            let t = render(&v, key, [0.0, 0.0, 1.0], dark, 256);
            let p = palette(dark);
            assert_eq!(t.px.len(), 256 * 256);
            assert_eq!(at(&t, 50, 50), p.water, "the west half is water (dark {dark})");
            assert_eq!(at(&t, 200, 50), p.land, "the east half is land");
            assert_eq!(at(&t, 200, 187), p.primary[0], "the road runs along y = 3000/4096 (dark {dark})");
        }
        assert_ne!(palette(true).land, palette(false).land);
    }

    #[test]
    fn a_deep_tile_shows_the_part_of_its_parent_it_is_larger() {
        // a 400-unit-wide road across the parent's middle, seen from the tile that is the parent's top-left quarter
        let road = feat(&[("class", s("motorway"))], Geom::Lines(vec![vec![[0.0, 2048.0], [4096.0, 2048.0]]]));
        let v = VTile { layers: vec![layer("transportation", vec![road])] };
        let whole = render(&v, (14, 1, 1), [0.0, 0.0, 1.0], false, 256);
        let top_left = render(&v, (15, 2, 2), [0.0, 0.0, 0.5], false, 256);
        // in the whole tile the road is at y = 128; in the quarter it is at the very bottom edge (y = 256)
        assert_eq!(at(&whole, 100, 128), palette(false).motorway[0]);
        assert_eq!(at(&top_left, 100, 100), palette(false).land);
        let bottom_right = render(&v, (15, 3, 3), [0.5, 0.5, 0.5], false, 256);
        assert_eq!(at(&bottom_right, 100, 100), palette(false).land);
        let bottom_left = render(&v, (15, 2, 3), [0.0, 0.5, 0.5], false, 256);
        assert!(bottom_left.px.iter().any(|p| (*p & 0xFFFFFF) == ((palette(false).motorway[0][0] as u32) << 16 | (palette(false).motorway[0][1] as u32) << 8 | palette(false).motorway[0][2] as u32)), "the road is in the lower quarter");
    }

    #[test]
    fn bridges_are_over_the_ground_roads_and_a_road_gets_wider_as_the_map_comes_closer() {
        assert!(px_width(10.0, metres_per_pixel(17, 40000), 1.0, 256.0) > 3.0 * px_width(10.0, metres_per_pixel(15, 10000), 1.0, 256.0) * 0.9);
        assert_eq!(px_width(10.0, metres_per_pixel(8, 100), 1.3, 256.0), 1.3, "far out a road keeps its least width");
        assert_eq!(px_width(10.0, metres_per_pixel(8, 100), 1.3, 512.0), 2.6, "and a sharper tile has more pixels of it");
    }

    /// A look at the real thing (network the first time): 3 x 3 tiles of the middle of Kyiv at zoom 16, in both looks.
    #[test]
    #[ignore]
    fn kyiv_in_both_looks() {
        let dir = std::env::var("TMP_SHOT_DIR").unwrap_or_else(|_| "/tmp".into());
        let (cx, cy) = crate::geo::tile_of(crate::geo::to_merc(30.5234, 50.4501), 16);
        for dark in [false, true] {
            let side = side();
            let mut img = image::RgbaImage::new((3 * side) as u32, (3 * side) as u32);
            let t0 = std::time::Instant::now();
            for (ix, dx) in (-1i32..=1).enumerate() {
                for (iy, dy) in (-1i32..=1).enumerate() {
                    let k = (16u8, (cx as i32 + dx) as u32, (cy as i32 + dy) as u32);
                    let (pk, win) = vector::parent_of(k);
                    let v = vector::load(pk, true).unwrap_or_else(|e| panic!("{}", e.msg));
                    let t = render(&v, k, win, dark, side);
                    for y in 0..side {
                        for x in 0..side {
                            let p = t.px[y * side + x];
                            img.put_pixel((ix * side + x) as u32, (iy * side + y) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                        }
                    }
                }
            }
            eprintln!("9 tiles in {:.2} s", t0.elapsed().as_secs_f32());
            img.save(format!("{dir}/vector-kyiv-{}.png", if dark { "dark" } else { "light" })).unwrap();
        }
    }
}
