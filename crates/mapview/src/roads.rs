//! The roads and paths the router walks on: ways of OpenStreetMap read from the Overpass API one map tile (zoom 14) at a
//! time, kept on disk like the buildings, with only the tags the router looks at. Nothing here knows about routes: see
//! `route.rs`, which turns these ways into a graph.

use crate::{geo, net};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

/// Roads change slowly: a tile on the disk is good for a month.
const FRESH: Duration = Duration::from_secs(30 * 24 * 3600);
/// The data tile: a map tile of this zoom (about 1.2 km across at 50 degrees). Small requests suit the public servers:
/// a whole city centre in one is a megabyte and a minute.
pub const ZOOM: u8 = 15;
/// The most tiles one route may read (8 x 8: about ten kilometres).
pub const MAX_TILES: usize = 64;

pub type TileKey = (u32, u32);

/// Where the roads come from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Overpass,
    /// Our own vector tiles (the ones the map is drawn from): no second server, and they work from the disk.
    Vector,
    /// A made-up city of square blocks (the same blocks as the fake tiles), for tests and headless shots.
    Fake,
}

/// The tags a way is judged by. Anything else is dropped when the way is read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub highway: String,
    pub name: String,
    /// `oneway`: 1 forward, -1 against the way, 0 both ways (a roundabout and a motorway are one way without saying so)
    pub oneway: i8,
    /// `access`, `foot`, `bicycle`, `motor_vehicle`: yes / no / empty (not said)
    pub access: String,
    pub foot: String,
    pub bicycle: String,
    pub motor: String,
    pub surface: String,
    /// a flight of steps, or a ford, a tunnel...: only steps matter
    pub steps: bool,
    pub maxspeed: Option<f32>,
}

/// One way: the OSM ids of its nodes (shared with the ways it crosses) and where they are, as (lon, lat).
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub id: u64,
    pub nodes: Vec<i64>,
    pub pts: Vec<[f64; 2]>,
    pub tags: Tags,
}

/// The Overpass query for one tile: every way that can be travelled on, with its geometry.
pub fn query(z: u8, x: u32, y: u32) -> String {
    let (s, w, n, e) = geo::tile_bbox(z, x, y);
    let bb = format!("{s:.6},{w:.6},{n:.6},{e:.6}");
    format!(
        "[out:json][timeout:90];way[\"highway\"][\"highway\"!~\"^(proposed|construction|raceway|bus_guideway|platform|corridor|elevator|services|rest_area|escape)$\"][\"area\"!=\"yes\"]({bb});out geom qt;"
    )
}

/// The ways of an Overpass answer (`out geom`).
pub fn parse(json: &str) -> Result<Vec<Way>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("bad Overpass answer: {e}"))?;
    let elements = v.get("elements").and_then(|e| e.as_array()).ok_or("no elements in the Overpass answer")?;
    let mut out = Vec::new();
    for e in elements {
        if e.get("type").and_then(|t| t.as_str()) != Some("way") {
            continue;
        }
        let (Some(id), Some(nodes), Some(geom)) = (e.get("id").and_then(|i| i.as_u64()), e.get("nodes").and_then(|n| n.as_array()), e.get("geometry").and_then(|g| g.as_array())) else {
            continue;
        };
        let nodes: Vec<i64> = nodes.iter().filter_map(|n| n.as_i64()).collect();
        let pts: Vec<[f64; 2]> = geom.iter().filter_map(|p| Some([p.get("lon")?.as_f64()?, p.get("lat")?.as_f64()?])).collect();
        if nodes.len() < 2 || nodes.len() != pts.len() {
            continue;
        }
        let tags = e.get("tags").map(tags_of).unwrap_or_default();
        if tags.highway.is_empty() {
            continue;
        }
        out.push(Way { id, nodes, pts, tags });
    }
    Ok(out)
}

fn tags_of(t: &Value) -> Tags {
    let s = |k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let highway = s("highway");
    let junction = s("junction");
    let oneway = match s("oneway").as_str() {
        "yes" | "true" | "1" => 1,
        "-1" | "reverse" => -1,
        "no" | "false" | "0" => 0,
        // not said: these are one way by what they are
        _ if junction == "roundabout" || junction == "circular" || highway == "motorway" => 1,
        _ => 0,
    };
    let maxspeed = {
        let m = s("maxspeed");
        let digits: String = m.chars().take_while(|c| c.is_ascii_digit()).collect();
        let n: f32 = digits.parse().unwrap_or(0.0);
        // (in miles per hour when it says so)
        (n > 0.0).then(|| if m.contains("mph") { n * 1.609 } else { n })
    };
    Tags { steps: highway == "steps", highway, name: s("name"), oneway, access: s("access"), foot: s("foot"), bicycle: s("bicycle"), motor: s("motor_vehicle"), surface: s("surface"), maxspeed }
}

pub fn cache_path(k: TileKey) -> PathBuf {
    net::cache_root().join("roads").join(ZOOM.to_string()).join(k.0.to_string()).join(format!("{}.json", k.1))
}

/// The data tiles a route between `a` and `b` (lon, lat) may need: the box round both, a margin of a quarter of its
/// size (and at least a tile's worth of 600 m) added, as tile keys. `None` when that is more than `MAX_TILES`.
pub fn tiles_between(a: [f64; 2], b: [f64; 2]) -> Option<Vec<TileKey>> {
    let (ma, mb) = (geo::to_merc(a[0], a[1]), geo::to_merc(b[0], b[1]));
    let mpu = geo::metres_per_unit(a[1]);
    let pad = |span: f64| (span * 0.25).max(600.0 / mpu);
    let (dx, dy) = ((ma[0] - mb[0]).abs(), (ma[1] - mb[1]).abs());
    let (px, py) = (pad(dx), pad(dy));
    let (x0, x1) = (ma[0].min(mb[0]) - px, ma[0].max(mb[0]) + px);
    let (y0, y1) = (ma[1].min(mb[1]) - py, ma[1].max(mb[1]) + py);
    let (tx0, ty0) = geo::tile_of([x0, y0], ZOOM);
    let (tx1, ty1) = geo::tile_of([x1, y1], ZOOM);
    let n = ((tx1 - tx0 + 1) as usize) * ((ty1 - ty0 + 1) as usize);
    if n > MAX_TILES {
        return None;
    }
    // (the middle ones first: the route is most likely there)
    let mut keys: Vec<TileKey> = (tx0..=tx1).flat_map(|x| (ty0..=ty1).map(move |y| (x, y))).collect();
    let mid = geo::tile_of([(ma[0] + mb[0]) / 2.0, (ma[1] + mb[1]) / 2.0], ZOOM);
    keys.sort_by_key(|k| (k.0 as i64 - mid.0 as i64).abs() + (k.1 as i64 - mid.1 as i64).abs());
    Some(keys)
}

/// The ways of one tile: from the disk cache, or from Overpass (one request, politely: the caller makes them one by
/// one). Ways that cross tile borders come with every tile they touch; `merge` drops the doubles.
pub fn load_tile(source: Source, k: TileKey) -> Result<Vec<Way>, net::NetError> {
    match source {
        Source::Fake => Ok(fake_tile(k)),
        Source::Vector => {
            // the data tile is of zoom 15 and the vector one of zoom 14: the roads of the parent that touch this tile
            let parent = (crate::vector::MAX_ZOOM, k.0 >> (ZOOM - crate::vector::MAX_ZOOM), k.1 >> (ZOOM - crate::vector::MAX_ZOOM));
            let t = crate::vector::load(parent, true)?;
            let (s, w, n, e) = geo::tile_bbox(ZOOM, k.0, k.1);
            let ways = crate::roads_vec::ways_from(&t, parent, chebrium::i18n::language());
            Ok(ways.into_iter().filter(|r| r.pts.iter().any(|p| p[0] >= w - 0.0005 && p[0] <= e + 0.0005 && p[1] >= s - 0.0003 && p[1] <= n + 0.0003) || crosses(&r.pts, (s, w, n, e))).collect())
        }
        Source::Overpass => {
            let path = cache_path(k);
            let cached = net::age(&path).filter(|a| *a < FRESH).and_then(|_| std::fs::read_to_string(&path).ok());
            let text = match cached {
                Some(t) => t,
                None => {
                    // (only an answer that reads as ways is taken: the servers sometimes send an error page with 200)
                    let body = net::overpass(&query(ZOOM, k.0, k.1), Duration::from_secs(90), |b| parse(&String::from_utf8_lossy(b)).is_ok())?;
                    let _ = net::write_atomic(&path, &body);
                    String::from_utf8_lossy(&body).to_string()
                }
            };
            parse(&text).map_err(|e| net::NetError { msg: e, busy: false })
        }
    }
}

/// Does a line pass through the box with no vertex inside it (a long straight road over a small tile)?
fn crosses(pts: &[[f64; 2]], (s, w, n, e): (f64, f64, f64, f64)) -> bool {
    let (lo_x, hi_x) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    let (lo_y, hi_y) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
    lo_x <= e && hi_x >= w && lo_y <= n && hi_y >= s
}

/// Is this tile on the disk (so that reading it costs nothing)?
pub fn is_cached(k: TileKey) -> bool {
    net::age(&cache_path(k)).is_some_and(|a| a < FRESH)
}

/// The ways of several tiles as one list, each way once.
pub fn merge(tiles: Vec<Vec<Way>>) -> Vec<Way> {
    let mut seen = std::collections::HashSet::new();
    tiles.into_iter().flatten().filter(|w| seen.insert(w.id)).collect()
}

/// The made-up city's streets in a data tile: one way for each block side that starts inside the tile (so no two
/// tiles have the same one), nodes with ids from the crossing they are at, the same as in the next tile.
pub fn fake_tile(k: TileKey) -> Vec<Way> {
    use crate::tiles::FAKE_BLOCK;
    let r = geo::tile_rect(ZOOM, k.0, k.1);
    let (bx0, bx1) = ((r[0] / FAKE_BLOCK).ceil() as i64, ((r[2] / FAKE_BLOCK).ceil() as i64) - 1);
    let (by0, by1) = ((r[1] / FAKE_BLOCK).ceil() as i64, ((r[3] / FAKE_BLOCK).ceil() as i64) - 1);
    let node = |bx: i64, by: i64| -> (i64, [f64; 2]) {
        let (lon, lat) = geo::to_lonlat([bx as f64 * FAKE_BLOCK, by as f64 * FAKE_BLOCK]);
        (1_000_000_000 + bx * 262_144 + by, [lon, lat])
    };
    let mut out = Vec::new();
    for bx in bx0..=bx1 {
        for by in by0..=by1 {
            for (dx, dy) in [(1, 0), (0, 1)] {
                let (ia, pa) = node(bx, by);
                let (ib, pb) = node(bx + dx, by + dy);
                let tags = Tags {
                    highway: if dx == 1 { "residential".into() } else { "secondary".into() },
                    name: if dx == 1 { format!("Row {by}") } else { format!("Column {bx}") },
                    ..Tags::default()
                };
                out.push(Way { id: 2_000_000_000 + (ia as u64) * 2 + dx as u64, nodes: vec![ia, ib], pts: vec![pa, pb], tags });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"elements":[
      {"type":"way","id":10,"nodes":[1,2,3],"geometry":[{"lat":50.45,"lon":30.52},{"lat":50.451,"lon":30.52},{"lat":50.452,"lon":30.52}],
       "tags":{"highway":"residential","name":"Хрещатик","oneway":"yes","maxspeed":"30"}},
      {"type":"way","id":11,"nodes":[3,4],"geometry":[{"lat":50.452,"lon":30.52},{"lat":50.452,"lon":30.521}],
       "tags":{"highway":"primary","junction":"roundabout","maxspeed":"20 mph"}},
      {"type":"way","id":12,"nodes":[5,6],"geometry":[{"lat":50.4,"lon":30.5},{"lat":50.4,"lon":30.501}],"tags":{"building":"yes"}},
      {"type":"node","id":1,"lat":50.45,"lon":30.52}]}"#;

    #[test]
    fn ways_are_read_with_the_tags_the_router_needs() {
        let ways = parse(SAMPLE).unwrap();
        assert_eq!(ways.len(), 2, "the building and the lone node are not roads");
        assert_eq!((ways[0].id, ways[0].nodes.clone(), ways[0].tags.oneway, ways[0].tags.maxspeed), (10, vec![1, 2, 3], 1, Some(30.0)));
        assert_eq!(ways[0].tags.name, "Хрещатик");
        // a roundabout is one way without saying so, and miles are turned into kilometres
        assert_eq!(ways[1].tags.oneway, 1);
        assert!((ways[1].tags.maxspeed.unwrap() - 32.2).abs() < 0.1);
        assert!(parse("<html>busy</html>").is_err());
    }

    #[test]
    fn tiles_for_a_route_start_at_its_middle_and_a_far_one_is_refused() {
        let k = tiles_between([30.52, 50.45], [30.53, 50.455]).unwrap();
        assert!(!k.is_empty() && k.len() <= 24);
        assert!(tiles_between([30.5, 50.4], [36.2, 49.99]).is_none(), "Kyiv - Kharkiv is too much for this");
    }

    #[test]
    fn the_made_up_city_has_every_street_once_and_streets_meet_across_tiles() {
        let a = fake_tile((9200, 5300));
        let b = fake_tile((9201, 5300));
        assert!(a.len() > 20);
        let ids: std::collections::HashSet<u64> = a.iter().chain(&b).map(|w| w.id).collect();
        assert_eq!(ids.len(), a.len() + b.len(), "no way is in two tiles");
        let nodes: std::collections::HashSet<i64> = a.iter().flat_map(|w| w.nodes.clone()).collect();
        assert!(b.iter().flat_map(|w| w.nodes.clone()).any(|n| nodes.contains(&n)), "the tiles join");
    }
}
