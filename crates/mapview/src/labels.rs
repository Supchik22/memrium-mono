//! The names on the map: places, rivers, streets, the notable shops and stations. They are drawn on the screen, not in the
//! tiles, so they stay upright when the map is turned, sharp on a sharp screen, and in the colours of the look that is
//! on. A street's name runs along the street; names never lie over one another (the more important one stays).
//!
//! Each name is a small picture (the text, an outline of the map's own colour round it, turned to the street) kept for as
//! long as it is on the screen.

use crate::camera::View;
use crate::vector::{self, Feature, Geom, VTile};
use crate::geo;
use crate::widget::MapView;
use chebrium::picture::Pic;
use chebrium::text::TextFonts;
use chebrium::ui::Ui;
use std::collections::HashMap;
use std::sync::Arc;

/// What a name is of: this sets its look and what it gives way to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Place,
    Water,
    Street,
    Poi,
    Peak,
}

struct Cand {
    text: String,
    kind: Kind,
    /// the more, the more important
    prio: i32,
    size: f32,
    bold: bool,
    /// the middle of the name on the screen, and the turn of it (radians, 0 = upright)
    at: [f32; 2],
    angle: f32,
    /// a dot before the name (a notable place), its colour
    dot: Option<[f32; 3]>,
    /// the picture in the badge of a notable place (see `badge`)
    icon: u8,
}

/// A name's picture: what it is made from.
#[derive(Hash, PartialEq, Eq, Clone)]
struct Spec {
    text: String,
    size: u32,
    bold: bool,
    kind: u8,
    /// the turn in steps of two degrees
    turn: i16,
    dark: bool,
    scale: u32,
    dot: Option<[u8; 3]>,
    icon: u8,
}

struct Made {
    pic: Arc<Pic>,
    /// its size on the screen, logical pixels
    size: [f32; 2],
}

#[derive(Default)]
pub struct Labels {
    fonts: Option<TextFonts>,
    made: HashMap<Spec, Made>,
}

// ------------------------------------------------------------------------------------------------- the rules

/// How a place of `class` looks at `zoom`: (size, bold, priority), or None when it is not shown yet or any more.
fn place_rule(class: &str, rank: f64, zoom: f64) -> Option<(f32, bool, i32)> {
    let r = rank.clamp(0.0, 20.0) as i32;
    let (min, max, size, bold, prio) = match class {
        "continent" => (0.0, 3.0, 15.0, true, 100),
        "country" => (2.0, 7.0, 15.0, true, 98),
        "state" | "province" => (4.0, 9.0, 13.0, true, 90),
        "city" => (3.0, 15.2, if zoom > 10.0 { 19.0 } else { 15.5 }, true, 96 - r.min(10)),
        "town" => (7.0, 15.5, 14.0, true, 80),
        "village" => (9.5, 16.0, 12.5, false, 70),
        "hamlet" | "isolated_dwelling" => (12.0, 17.5, 11.5, false, 60),
        "suburb" => (11.0, 16.5, 12.5, true, 66),
        "quarter" | "neighbourhood" => (13.0, 18.0, 11.5, false, 55),
        "island" => (8.0, 16.0, 12.0, false, 50),
        _ => return None,
    };
    (zoom >= min && zoom < max).then_some((size, bold, prio))
}

/// A street's size and priority by its class, None below the zoom where it is named.
fn street_rule(class: &str, zoom: f64) -> Option<(f32, i32)> {
    let (min, size, prio) = match class {
        "motorway" | "trunk" => (10.5, 12.0, 45),
        "primary" => (12.0, 12.0, 42),
        "secondary" => (13.0, 11.5, 40),
        "tertiary" => (14.0, 11.5, 38),
        "minor" | "service" | "track" | "busway" => (15.0, 11.0, 34),
        "path" | "pier" => (16.5, 10.5, 30),
        "rail" | "transit" | "ferry" => return None,
        _ => (15.5, 10.5, 30),
    };
    (zoom >= min).then_some((size, prio))
}

/// A notable place's dot colour by what it is.
fn poi_colour(class: &str) -> [f32; 3] {
    match class {
        "restaurant" | "cafe" | "fast_food" | "bar" | "pub" | "bakery" | "ice_cream" | "food_court" => [0.95, 0.55, 0.15],
        "hospital" | "pharmacy" | "doctors" | "dentist" | "clinic" => [0.9, 0.25, 0.3],
        "park" | "garden" | "playground" | "dog_park" | "camp_site" | "zoo" => [0.25, 0.65, 0.35],
        "railway" | "bus" | "subway" | "tram_stop" | "aerialway" | "ferry_terminal" | "station" => [0.2, 0.5, 0.9],
        "museum" | "theatre" | "cinema" | "library" | "attraction" | "art_gallery" | "monument" | "place_of_worship" | "castle" => [0.6, 0.35, 0.8],
        "school" | "college" | "university" | "kindergarten" => [0.8, 0.6, 0.15],
        "shop" | "grocery" | "clothing_store" | "supermarket" | "convenience" | "mall" | "marketplace" | "department_store" => [0.15, 0.6, 0.66],
        "lodging" | "hotel" | "hostel" | "guest_house" => [0.4, 0.45, 0.85],
        _ => [0.45, 0.5, 0.6],
    }
}

/// Which picture a notable place has in its badge (see `badge`).
fn poi_icon(class: &str) -> u8 {
    match class {
        "restaurant" | "cafe" | "fast_food" | "bar" | "pub" | "bakery" | "ice_cream" | "food_court" => 1,
        "hospital" | "pharmacy" | "doctors" | "dentist" | "clinic" => 2,
        "park" | "garden" | "playground" | "dog_park" | "camp_site" | "zoo" => 3,
        "railway" | "bus" | "subway" | "tram_stop" | "aerialway" | "ferry_terminal" | "station" => 4,
        "museum" | "theatre" | "cinema" | "library" | "attraction" | "art_gallery" | "monument" | "place_of_worship" | "castle" => 5,
        "school" | "college" | "university" | "kindergarten" => 6,
        "shop" | "grocery" | "clothing_store" | "supermarket" | "convenience" | "mall" | "marketplace" | "department_store" => 7,
        "lodging" | "hotel" | "hostel" | "guest_house" => 8,
        _ => 0,
    }
}

/// The least importance (the server's rank: low is big) that a notable place has to be shown at `zoom`.
fn poi_limit(zoom: f64) -> Option<f64> {
    match zoom {
        z if z < 15.5 => None,
        z if z < 16.5 => Some(6.0),
        z if z < 17.3 => Some(22.0),
        z if z < 18.0 => Some(90.0),
        _ => Some(100_000.0),
    }
}

/// The classes of notable places the map names (a bus stop is a dot at best: leave it out).
fn poi_named(class: &str) -> bool {
    !matches!(class, "bus" | "parking" | "post" | "atm" | "toilets" | "bench" | "waste_basket" | "bicycle_parking" | "telephone" | "entrance" | "")
}

// ------------------------------------------------------------------------------------------------- finding them

fn merc_of(k: vector::Key, extent: f32, p: [f32; 2]) -> [f64; 2] {
    let n = (1u64 << k.0) as f64;
    [(k.1 as f64 + p[0] as f64 / extent as f64) / n, (k.2 as f64 + p[1] as f64 / extent as f64) / n]
}

/// The tiles (the data of the zoom the map is at, the deepest the server has) that the screen is over.
fn tiles_in_view(v: &View, zoom: f64) -> Vec<(vector::Key, Arc<VTile>)> {
    let lz = (zoom.round() as i64).clamp(0, vector::MAX_ZOOM as i64) as u8;
    let corners = [(v.ox, 0.0), (v.ox + v.w, 0.0), (v.ox, v.h), (v.ox + v.w, v.h)];
    let ms: Vec<[f64; 2]> = corners.iter().filter_map(|c| v.screen_to_merc(c.0, c.1)).collect();
    if ms.len() < 4 {
        return Vec::new();
    }
    let (x0, x1) = (ms.iter().map(|m| m[0]).fold(f64::MAX, f64::min), ms.iter().map(|m| m[0]).fold(f64::MIN, f64::max));
    let (y0, y1) = (ms.iter().map(|m| m[1]).fold(f64::MAX, f64::min), ms.iter().map(|m| m[1]).fold(f64::MIN, f64::max));
    let n = (1u64 << lz) as f64;
    let (tx0, tx1) = ((x0 * n).floor().max(0.0) as i64, (x1 * n).floor().min(n - 1.0) as i64);
    let (ty0, ty1) = ((y0 * n).floor().max(0.0) as i64, (y1 * n).floor().min(n - 1.0) as i64);
    if (tx1 - tx0 + 1) * (ty1 - ty0 + 1) > 80 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for tx in tx0..=tx1 {
        for ty in ty0..=ty1 {
            // the tile at the zoom itself, or the nearest coarser one that has been read
            for up in 0..4u8.min(lz) {
                let k = (lz - up, (tx >> up) as u32, (ty >> up) as u32);
                if let Some(t) = vector::peek(k) {
                    out.push((k, t));
                    break;
                }
            }
        }
    }
    out
}

fn lang() -> &'static str {
    chebrium::i18n::language()
}

fn collect(v: &View, zoom: f64) -> Vec<Cand> {
    let lang = lang();
    let mut out: Vec<Cand> = Vec::new();
    let mut seen: std::collections::HashSet<(String, i32, i32)> = std::collections::HashSet::new();
    let on_screen = |p: [f32; 2], pad: f32| p[0] > v.ox as f32 - pad && p[0] < (v.ox + v.w) as f32 + pad && p[1] > -pad && p[1] < v.h as f32 + pad;
    let project = |k: vector::Key, ext: f32, p: [f32; 2]| v.merc_to_screen(merc_of(k, ext, p), 0.0).map(|q| [q.x as f32, q.y as f32]);
    for (k, t) in tiles_in_view(v, zoom) {
        // ---- places, notable places, peaks, water: single points
        for (layer, kind) in [("place", Kind::Place), ("water_name", Kind::Water), ("poi", Kind::Poi), ("mountain_peak", Kind::Peak), ("aerodrome_label", Kind::Poi)] {
            let Some(l) = t.layer(layer) else { continue };
            for f in &l.features {
                let name = vector::name_in(f, lang);
                if name.is_empty() {
                    continue;
                }
                let points: Vec<[f32; 2]> = match &f.geom {
                    Geom::Points(p) => p.clone(),
                    Geom::Lines(lines) if kind == Kind::Water => lines.iter().filter_map(|l| l.get(l.len() / 2).copied()).collect(),
                    _ => continue,
                };
                let (size, bold, prio, dot) = match kind {
                    Kind::Place => match place_rule(f.str("class"), f.num("rank").unwrap_or(10.0), zoom) {
                        Some((s, b, p)) => (s, b, p, None),
                        None => continue,
                    },
                    Kind::Water => {
                        if zoom < 5.0 {
                            continue;
                        }
                        (11.5, false, 48, None)
                    }
                    Kind::Peak => {
                        if zoom < 11.0 {
                            continue;
                        }
                        (11.0, false, 35, None)
                    }
                    _ => {
                        let class = f.str("class");
                        if layer == "poi" {
                            let (Some(limit), true) = (poi_limit(zoom), poi_named(class)) else { continue };
                            if f.num("rank").unwrap_or(1000.0) > limit {
                                continue;
                            }
                        }
                        (11.0, false, 20 - (f.num("rank").unwrap_or(50.0).min(19.0) as i32), Some(poi_colour(class)))
                    }
                };
                for p in points {
                    let Some(at) = project(k, l.extent, p) else { continue };
                    if !on_screen(at, 60.0) {
                        continue;
                    }
                    // (a name that two neighbouring tiles both carry is one name)
                    if !seen.insert((name.to_string(), (at[0] / 6.0) as i32, (at[1] / 6.0) as i32)) {
                        continue;
                    }
                    let text = if kind == Kind::Place && matches!(f.str("class"), "suburb" | "quarter" | "neighbourhood") { name.to_uppercase() } else { name.to_string() };
                    let icon = if dot.is_some() { poi_icon(f.str("class")) } else { 0 };
                    out.push(Cand { text, kind, prio, size, bold, at, angle: 0.0, dot, icon });
                }
            }
        }
        // ---- the streets and rivers, along their lines
        for layer in ["transportation_name", "waterway"] {
            let Some(l) = t.layer(layer) else { continue };
            for f in &l.features {
                let name = vector::name_in(f, lang);
                let Geom::Lines(lines) = &f.geom else { continue };
                if name.is_empty() {
                    continue;
                }
                let (size, prio, kind) = if layer == "waterway" {
                    if zoom < 11.0 || !matches!(f.str("class"), "river" | "canal") {
                        continue;
                    }
                    (11.5, 47, Kind::Water)
                } else {
                    match street_rule(f.str("class"), zoom) {
                        Some((s, p)) => (s, p, Kind::Street),
                        None => continue,
                    }
                };
                for line in lines {
                    let pts: Vec<[f32; 2]> = line.iter().filter_map(|p| project(k, l.extent, *p)).collect();
                    if pts.len() != line.len() {
                        continue;
                    }
                    out.extend(along(&pts, name, size, prio, kind, v, &mut seen));
                }
            }
        }
    }
    out
}

/// A name along a line: where the line is straight enough and long enough for it, near its middle.
fn along(pts: &[[f32; 2]], name: &str, size: f32, prio: i32, kind: Kind, v: &View, seen: &mut std::collections::HashSet<(String, i32, i32)>) -> Option<Cand> {
    // (the width is told by the picture's maker later; a letter is about 0.55 of the size here, to see if it fits)
    let tw = name.chars().count() as f32 * size * 0.56;
    let mut cum = vec![0.0f32];
    for w in pts.windows(2) {
        cum.push(cum.last().unwrap() + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
    }
    let total = *cum.last().unwrap();
    if total < tw * 1.2 {
        return None;
    }
    let at_len = |s: f32| -> [f32; 2] {
        let i = cum.partition_point(|c| *c <= s).clamp(1, cum.len() - 1);
        let (a, b) = (pts[i - 1], pts[i]);
        let t = ((s - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    for frac in [0.5f32, 0.3, 0.7, 0.15, 0.85] {
        let mid = total * frac;
        if mid - tw / 2.0 < 0.0 || mid + tw / 2.0 > total {
            continue;
        }
        let (a, b) = (at_len(mid - tw / 2.0), at_len(mid + tw / 2.0));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let chord = dx.hypot(dy).max(1e-3);
        // straight enough: every sample along it within a few pixels of the chord
        let bent = (0..=6).map(|i| at_len(mid - tw / 2.0 + tw * i as f32 / 6.0)).map(|p| ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / chord).fold(0.0f32, f32::max);
        if bent > size * 0.55 {
            continue;
        }
        let c = at_len(mid);
        if c[0] < v.ox as f32 || c[0] > (v.ox + v.w) as f32 || c[1] < 0.0 || c[1] > v.h as f32 {
            continue;
        }
        let mut angle = dy.atan2(dx);
        if angle > std::f32::consts::FRAC_PI_2 {
            angle -= std::f32::consts::PI;
        } else if angle < -std::f32::consts::FRAC_PI_2 {
            angle += std::f32::consts::PI;
        }
        // (the same street in two tiles, in the same place: once)
        if !seen.insert((name.to_string(), (c[0] / 40.0) as i32, (c[1] / 40.0) as i32)) {
            return None;
        }
        return Some(Cand { text: name.to_string(), kind, prio, size, bold: false, at: c, angle, dot: None, icon: 0 });
    }
    None
}

// ------------------------------------------------------------------------------------------------- making a picture

fn ink_of(kind: Kind, dark: bool) -> ([f32; 3], [f32; 3]) {
    // (text, outline)
    match (kind, dark) {
        (Kind::Place, false) => ([0.16, 0.17, 0.2], [0.97, 0.96, 0.94]),
        (Kind::Place, true) => ([0.93, 0.93, 0.95], [0.09, 0.1, 0.12]),
        (Kind::Water, false) => ([0.2, 0.42, 0.68], [0.93, 0.96, 0.99]),
        (Kind::Water, true) => ([0.5, 0.7, 0.95], [0.07, 0.12, 0.2]),
        (Kind::Street, false) => ([0.32, 0.31, 0.3], [1.0, 1.0, 1.0]),
        (Kind::Street, true) => ([0.82, 0.83, 0.86], [0.1, 0.11, 0.13]),
        (Kind::Poi, false) => ([0.3, 0.3, 0.34], [0.98, 0.97, 0.95]),
        (Kind::Poi, true) => ([0.78, 0.8, 0.85], [0.1, 0.11, 0.13]),
        (Kind::Peak, false) => ([0.45, 0.33, 0.25], [0.97, 0.96, 0.94]),
        (Kind::Peak, true) => ([0.85, 0.74, 0.66], [0.1, 0.1, 0.12]),
    }
}

/// The picture of a name: text over an outline, a dot before it when it has one, turned by `angle`. `scale` is device
/// pixels per logical pixel.
fn make(fonts: &TextFonts, c: &Cand, dark: bool, scale: f32) -> Made {
    let px = c.size * scale;
    let r = fonts.rasterize(&c.text, px, c.bold);
    let hr = (1.6 * scale).ceil().max(1.0) as i32;
    let pad = hr + 2;
    let ring_w = (1.5 * scale).ceil();
    let badge_d = (c.size * 1.5 * scale).round() + 2.0 * ring_w;
    let dot_w = if c.dot.is_some() { badge_d as i32 + (2.0 * scale) as i32 } else { 0 };
    let (w, h) = (r.w as i32 + 2 * pad + dot_w, (r.h as i32 + 2 * pad).max(if c.dot.is_some() { badge_d as i32 + 2 } else { 0 }));
    let ty = (h - r.h as i32) / 2;
    let (text, halo) = ink_of(c.kind, dark);
    // coverage of the text and of its outline
    let mut cov = vec![0.0f32; (w * h) as usize];
    for y in 0..r.h {
        for x in 0..r.w {
            cov[((y as i32 + ty) * w + x as i32 + pad + dot_w) as usize] = r.bitmap[y * r.w + x] as f32 / 255.0;
        }
    }
    let mut ring = vec![0.0f32; cov.len()];
    for y in 0..h {
        for x in 0..w {
            let mut m = 0.0f32;
            for dy in -hr..=hr {
                let span = (((hr * hr - dy * dy) as f32).sqrt()) as i32;
                let yy = y + dy;
                if yy < 0 || yy >= h {
                    continue;
                }
                for dx in -span..=span {
                    let xx = x + dx;
                    if xx >= 0 && xx < w {
                        m = m.max(cov[(yy * w + xx) as usize]);
                    }
                }
            }
            ring[(y * w + x) as usize] = m;
        }
    }
    // premultiplied colour of each pixel: the text over its outline, then the dot
    let mut px4 = vec![[0.0f32; 4]; cov.len()];
    for i in 0..cov.len() {
        let (t, o) = (cov[i], ring[i]);
        let a = t + o * (1.0 - t);
        for k in 0..3 {
            px4[i][k] = text[k] * t + halo[k] * o * (1.0 - t);
        }
        px4[i][3] = a;
    }
    if let Some(col) = c.dot {
        let bd = badge(badge_d as u32, ring_w, col, c.icon, halo);
        let (ox, oy) = (pad, (h - bd.height() as i32) / 2);
        for y in 0..bd.height() as i32 {
            for x in 0..bd.width() as i32 {
                let (xx, yy) = (x + ox, y + oy);
                if xx < 0 || yy < 0 || xx >= w || yy >= h {
                    continue;
                }
                let p = bd.pixel(x as u32, y as u32).unwrap();
                let a = p.alpha() as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let src = [p.red() as f32 / 255.0, p.green() as f32 / 255.0, p.blue() as f32 / 255.0, a];
                let d = &mut px4[(yy * w + xx) as usize];
                for k in 0..3 {
                    d[k] = src[k] + d[k] * (1.0 - a);
                }
                d[3] = a + d[3] * (1.0 - a);
            }
        }
    }
    // turned: each pixel of the new picture looks back into the old one
    let (ow, oh, data, nw, nh) = if c.angle.abs() < 0.01 {
        let mut d = Vec::with_capacity(px4.len() * 4);
        for p in &px4 {
            d.extend_from_slice(&[to8(p[2]), to8(p[1]), to8(p[0]), to8(p[3])]);
        }
        (w, h, d, w, h)
    } else {
        let (s, co) = (c.angle.sin(), c.angle.cos());
        let (fw, fh) = (w as f32, h as f32);
        let nw = (fw * co.abs() + fh * s.abs()).ceil() as i32 + 2;
        let nh = (fw * s.abs() + fh * co.abs()).ceil() as i32 + 2;
        let mut d = vec![0u8; (nw * nh * 4) as usize];
        let sample = |x: f32, y: f32| -> [f32; 4] {
            let (x, y) = (x - 0.5, y - 0.5);
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = (x - x0, y - y0);
            let at = |xx: f32, yy: f32| -> [f32; 4] {
                if xx < 0.0 || yy < 0.0 || xx >= fw || yy >= fh {
                    [0.0; 4]
                } else {
                    px4[(yy as i32 * w + xx as i32) as usize]
                }
            };
            let (a, b, cc, dd) = (at(x0, y0), at(x0 + 1.0, y0), at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
            let mut o = [0.0; 4];
            for k in 0..4 {
                o[k] = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (cc[k] * (1.0 - fx) + dd[k] * fx) * fy;
            }
            o
        };
        for y in 0..nh {
            for x in 0..nw {
                // from the new picture's middle, turned back by the angle, to the old one's
                let (dx, dy) = (x as f32 + 0.5 - nw as f32 / 2.0, y as f32 + 0.5 - nh as f32 / 2.0);
                let (sx, sy) = (dx * co + dy * s + fw / 2.0, -dx * s + dy * co + fh / 2.0);
                let p = sample(sx, sy);
                let i = ((y * nw + x) * 4) as usize;
                d[i..i + 4].copy_from_slice(&[to8(p[2]), to8(p[1]), to8(p[0]), to8(p[3])]);
            }
        }
        (nw, nh, d, nw, nh)
    };
    let _ = (ow, oh);
    let pic = Pic::from_bgra(nw as u32, nh as u32, data, false, false);
    Made { pic: Arc::new(pic), size: [nw as f32 / scale, nh as f32 / scale] }
}

/// The badge of a notable place: a coloured disc with a simple white picture on it, in a ring of the map's colour.
fn badge(d: u32, ring: f32, col: [f32; 3], icon: u8, halo: [f32; 3]) -> resvg::tiny_skia::Pixmap {
    // drawn four times larger and shrunk: the thin strokes of a picture stay soft (the rasteriser's own handling of
    // shapes under a pixel wide is not to be trusted)
    const K: u32 = 4;
    let big = badge_hi(d.max(4) * K, ring * K as f32, col, icon, halo);
    let mut out = resvg::tiny_skia::Pixmap::new(d.max(4), d.max(4)).unwrap();
    let (bw, ow) = (big.width() as usize, out.width() as usize);
    let src = big.data();
    let dst = out.data_mut();
    for y in 0..ow {
        for x in 0..ow {
            let mut sum = [0u32; 4];
            for j in 0..K as usize {
                for i in 0..K as usize {
                    let o = ((y * K as usize + j) * bw + x * K as usize + i) * 4;
                    for c in 0..4 {
                        sum[c] += src[o + c] as u32;
                    }
                }
            }
            for c in 0..4 {
                dst[(y * ow + x) * 4 + c] = (sum[c] / (K * K)) as u8;
            }
        }
    }
    out
}

fn badge_hi(d: u32, ring: f32, col: [f32; 3], icon: u8, halo: [f32; 3]) -> resvg::tiny_skia::Pixmap {
    use resvg::tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};
    let mut pm = Pixmap::new(d.max(4), d.max(4)).unwrap();
    let c = d.max(4) as f32 / 2.0;
    let r = c - ring;
    let paint = |rgb: [f32; 3], a: f32| {
        let mut p = Paint::default();
        p.set_color(Color::from_rgba(rgb[0], rgb[1], rgb[2], a).unwrap());
        p.anti_alias = true;
        p
    };
    let disc = |pm: &mut Pixmap, rad: f32, p: &Paint| {
        if let Some(path) = PathBuilder::from_circle(c, c, rad) {
            pm.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
        }
    };
    disc(&mut pm, c, &paint(halo, 0.9));
    disc(&mut pm, r, &paint(col, 1.0));
    // the picture lies in a square of side 1.1 r, in units where it runs from -1 to 1
    let u = r * 0.52;
    let at = |x: f32, y: f32| (c + x * u, c + y * u);
    let white = paint([1.0; 3], 1.0);
    let cut = paint(col, 1.0);
    let rect = |pm: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, p: &Paint| {
        let (a, b) = (at(x0, y0), at(x1, y1));
        if let Some(r) = resvg::tiny_skia::Rect::from_ltrb(a.0, a.1, b.0, b.1) {
            pm.fill_rect(r, p, Transform::identity(), None);
        }
    };
    let poly = |pm: &mut Pixmap, pts: &[(f32, f32)], p: &Paint| {
        let mut pb = PathBuilder::new();
        for (i, q) in pts.iter().enumerate() {
            let (x, y) = at(q.0, q.1);
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.close();
        if let Some(path) = pb.finish() {
            pm.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
        }
    };
    // (a ring is filled between two circles: a thin stroke trips the rasteriser's hairline path)
    let ring_at = |pm: &mut Pixmap, x: f32, y: f32, rad: f32, w: f32, p: &Paint| {
        let (cx, cy) = at(x, y);
        let mut pb = PathBuilder::new();
        pb.push_circle(cx, cy, (rad + w / 2.0) * u);
        pb.push_circle(cx, cy, ((rad - w / 2.0) * u).max(0.1));
        if let Some(path) = pb.finish() {
            pm.fill_path(&path, p, FillRule::EvenOdd, Transform::identity(), None);
        }
    };
    let dot_at = |pm: &mut Pixmap, x: f32, y: f32, rad: f32, p: &Paint| {
        let (cx, cy) = at(x, y);
        if let Some(path) = PathBuilder::from_circle(cx, cy, rad * u) {
            pm.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
        }
    };
    match icon {
        // a cup on a saucer
        1 => {
            poly(&mut pm, &[(-0.7, -0.5), (0.5, -0.5), (0.4, 0.55), (-0.6, 0.55)], &white);
            ring_at(&mut pm, 0.55, -0.05, 0.32, 0.2, &white);
            rect(&mut pm, -0.95, 0.68, 0.8, 0.86, &white);
        }
        // a cross
        2 => {
            rect(&mut pm, -0.26, -0.85, 0.26, 0.85, &white);
            rect(&mut pm, -0.85, -0.26, 0.85, 0.26, &white);
        }
        // a tree
        3 => {
            dot_at(&mut pm, 0.0, -0.2, 0.7, &white);
            rect(&mut pm, -0.12, 0.3, 0.12, 0.92, &white);
        }
        // a bus
        4 => {
            poly(&mut pm, &[(-0.8, -0.8), (0.8, -0.8), (0.8, 0.55), (-0.8, 0.55)], &white);
            rect(&mut pm, -0.6, -0.55, 0.6, -0.02, &cut);
            dot_at(&mut pm, -0.45, 0.72, 0.22, &white);
            dot_at(&mut pm, 0.45, 0.72, 0.22, &white);
        }
        // a building with columns
        5 => {
            poly(&mut pm, &[(-0.95, -0.35), (0.0, -0.92), (0.95, -0.35)], &white);
            for x in [-0.62, -0.1, 0.42] {
                rect(&mut pm, x, -0.2, x + 0.2, 0.6, &white);
            }
            rect(&mut pm, -0.95, 0.72, 0.95, 0.92, &white);
        }
        // a mortarboard
        6 => {
            poly(&mut pm, &[(0.0, -0.75), (1.0, -0.25), (0.0, 0.25), (-1.0, -0.25)], &white);
            poly(&mut pm, &[(-0.55, 0.05), (0.0, 0.32), (0.55, 0.05), (0.55, 0.6), (0.0, 0.85), (-0.55, 0.6)], &white);
        }
        // a bag
        7 => {
            poly(&mut pm, &[(-0.65, -0.25), (0.65, -0.25), (0.82, 0.88), (-0.82, 0.88)], &white);
            ring_at(&mut pm, 0.0, -0.3, 0.36, 0.17, &white);
        }
        // a bed
        8 => {
            rect(&mut pm, -0.95, -0.65, -0.72, 0.62, &white);
            rect(&mut pm, -0.95, 0.12, 0.95, 0.38, &white);
            rect(&mut pm, -0.6, -0.25, -0.12, 0.0, &white);
            rect(&mut pm, -0.0, -0.25, 0.95, 0.12, &white);
            rect(&mut pm, 0.72, 0.12, 0.95, 0.62, &white);
        }
        _ => dot_at(&mut pm, 0.0, 0.0, 0.36, &white),
    }
    pm
}

fn to8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

// ------------------------------------------------------------------------------------------------- the frame

impl Labels {
    /// The names of what the screen shows, drawn over the map. `scale`: device pixels per logical pixel.
    pub fn draw(&mut self, ui: &mut Ui<'_>, m: &MapView, scale: f32, blockers: &[[f32; 4]]) {
        // (in the tilted view the names lie on the ground: not drawn, there is no good place for upright text)
        if !m.tiles_on || m.cam.pitch > 0.05 || m.size[0] < 50.0 || !matches!(m.tile_source(), crate::tiles::Source::Vector) {
            return;
        }
        let v = View::new(m.cam, m.size[0] as f64, m.size[1] as f64, 1.0).at_xy(m.ox as f64, m.oy as f64);
        let mut cands = collect(&v, m.cam.zoom);
        if cands.is_empty() {
            return;
        }
        let fonts = self.fonts.get_or_insert_with(TextFonts::load);
        // the important first; a name keeps its place against all the less important ones
        cands.sort_by(|a, b| b.prio.cmp(&a.prio).then(a.text.cmp(&b.text)));
        let dark = m.night(ui.dark);
        // (what is drawn under a panel would show through its glass: the panels count as taken places)
        let mut taken: Vec<[f32; 4]> = blockers.to_vec();
        let mut shown: Vec<(Arc<Pic>, [f32; 4])> = Vec::new();
        let scale_key = (scale * 100.0) as u32;
        if self.made.len() > 900 {
            self.made.clear();
        }
        for c in cands.iter().take(700) {
            let spec = Spec {
                text: c.text.clone(),
                size: (c.size * 10.0) as u32,
                bold: c.bold,
                kind: c.kind as u8,
                turn: (c.angle.to_degrees() / 2.0).round() as i16,
                dark,
                scale: scale_key,
                dot: c.dot.map(|d| [(d[0] * 255.0) as u8, (d[1] * 255.0) as u8, (d[2] * 255.0) as u8]),
                icon: c.icon,
            };
            let made = self.made.entry(spec).or_insert_with(|| make(fonts, c, dark, scale));
            let (w, h) = (made.size[0], made.size[1]);
            // (a name with a dot is centred on its text, so the dot sits to the left)
            let r = [c.at[0] - w / 2.0, c.at[1] - h / 2.0, w, h];
            // the room it needs: the picture without its outline, a little more round it
            let pad = if c.kind == Kind::Street { 2.0 } else { 4.0 };
            let room = [r[0] + 3.0 - pad, r[1] + 3.0 - pad, r[2] - 6.0 + 2.0 * pad, r[3] - 6.0 + 2.0 * pad];
            if room[0] < m.ox - 4.0 || room[1] < m.oy - 4.0 || room[0] + room[2] > m.ox + m.size[0] + 4.0 || room[1] + room[3] > m.oy + m.size[1] + 4.0 {
                continue;
            }
            if taken.iter().any(|t| room[0] < t[0] + t[2] && t[0] < room[0] + room[2] && room[1] < t[1] + t[3] && t[1] < room[1] + room[3]) {
                continue;
            }
            taken.push(room);
            shown.push((made.pic.clone(), r));
        }
        for (pic, r) in shown {
            ui.picture(r, &pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
        }
    }
}

#[allow(unused)]
fn _link(_: &Feature, _: f64) -> f64 {
    geo::TILE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn places_appear_at_their_zoom_and_big_ones_win() {
        assert!(place_rule("city", 3.0, 6.0).is_some());
        assert!(place_rule("village", 0.0, 8.0).is_none(), "a village is not named from far away");
        assert!(place_rule("village", 0.0, 12.0).is_some());
        assert!(place_rule("neighbourhood", 0.0, 18.5).is_none(), "and a neighbourhood not from too close");
        assert!(place_rule("city", 1.0, 12.0).unwrap().2 > place_rule("town", 0.0, 12.0).unwrap().2);
        assert!(street_rule("residential", 14.0).is_none() && street_rule("primary", 14.0).is_some());
        assert_eq!(poi_limit(14.0), None);
        assert!(poi_limit(17.0).unwrap() > poi_limit(16.0).unwrap());
        assert!(place_rule("city", 1.0, 16.3).is_none(), "no name of the whole city over its own streets");
    }

    #[test]
    fn a_name_runs_along_a_straight_street_upright_and_not_along_a_short_or_crooked_one() {
        let cam = Camera::new(30.52, 50.45, 16.0);
        let v = View::new(cam, 800.0, 600.0, 1.0);
        let mut seen = std::collections::HashSet::new();
        // a street from the left to the right and a little uphill: the name follows it
        let c = along(&[[50.0, 320.0], [750.0, 260.0]], "Хрещатик", 11.0, 40, Kind::Street, &v, &mut seen).unwrap();
        assert!(c.angle < 0.0 && c.angle > -0.2, "turned a little uphill: {}", c.angle);
        assert!((c.at[0] - 400.0).abs() < 5.0);
        // a street that goes to the left: the name is not upside down
        let mut seen = std::collections::HashSet::new();
        let c = along(&[[750.0, 260.0], [50.0, 320.0]], "Хрещатик", 11.0, 40, Kind::Street, &v, &mut seen).unwrap();
        assert!(c.angle.abs() < std::f32::consts::FRAC_PI_2);
        // too short for the name
        assert!(along(&[[100.0, 100.0], [130.0, 100.0]], "Володимирська", 11.0, 40, Kind::Street, &v, &mut std::collections::HashSet::new()).is_none());
        // a zigzag: bent too much to carry a name
        assert!(along(&[[100.0, 100.0], [125.0, 100.0], [125.0, 125.0], [150.0, 125.0], [150.0, 100.0], [175.0, 100.0], [175.0, 125.0], [200.0, 125.0]], "Володимирська", 11.0, 40, Kind::Street, &v, &mut std::collections::HashSet::new()).is_none());
        // the same street in two tiles is named once
        let mut seen = std::collections::HashSet::new();
        assert!(along(&[[50.0, 320.0], [750.0, 320.0]], "Хрещатик", 11.0, 40, Kind::Street, &v, &mut seen).is_some());
        assert!(along(&[[50.0, 322.0], [750.0, 322.0]], "Хрещатик", 11.0, 40, Kind::Street, &v, &mut seen).is_none());
    }

    #[test]
    fn a_name_picture_has_its_text_an_outline_and_turns_with_the_street() {
        let fonts = TextFonts::load();
        let mut c = Cand { text: "Київ".into(), kind: Kind::Place, prio: 90, size: 16.0, bold: true, at: [0.0, 0.0], angle: 0.0, dot: None, icon: 0 };
        let flat = make(&fonts, &c, false, 2.0);
        assert!(flat.size[0] > 20.0 && flat.size[1] > 10.0 && flat.size[1] < 40.0, "{:?}", flat.size);
        let (px, w, h) = flat.pic.pixels();
        assert_eq!((w as f32 / 2.0, h as f32 / 2.0), (flat.size[0], flat.size[1]));
        // there are opaque dark pixels (the letters) and opaque light ones (the outline round them)
        let dark = px.chunks_exact(4).filter(|p| p[3] > 250 && p[0] < 90).count();
        let light = px.chunks_exact(4).filter(|p| p[3] > 250 && p[0] > 200).count();
        assert!(dark > 30 && light > 30, "letters {dark}, outline {light}");
        // a dot before it widens it
        c.dot = Some([0.9, 0.3, 0.3]);
        assert!(make(&fonts, &c, false, 2.0).size[0] > flat.size[0]);
        // turned by 30 degrees it takes more height
        c.dot = None;
        c.angle = 0.52;
        let turned = make(&fonts, &c, true, 2.0);
        assert!(turned.size[1] > flat.size[1] * 1.5, "{:?} vs {:?}", turned.size, flat.size);
    }
}
