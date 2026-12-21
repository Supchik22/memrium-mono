//! Our own map begins here: vector tiles (Mapbox Vector Tile, the OpenMapTiles layers) read from OpenFreeMap, kept on the
//! disk, decoded to plain geometry in the tile's own 0..extent square. What is drawn from them (and in which colours) is
//! `style.rs`'s business, the names are `labels.rs`'s: here are only the bytes and the shapes.

use crate::net;
use prost::Message;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where the tiles of the planet are told (a TileJSON that names the current version of the data).
const TILEJSON: &str = "https://tiles.openfreemap.org/planet";
/// The server has tiles up to this zoom; beyond it the same tile is drawn larger.
pub const MAX_ZOOM: u8 = 14;
const FRESH: Duration = Duration::from_secs(30 * 24 * 3600);

pub type Key = (u8, u32, u32);

// ------------------------------------------------------------------------------------------------- the wire format

mod pb {
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Tile {
        #[prost(message, repeated, tag = "3")]
        pub layers: Vec<Layer>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Layer {
        #[prost(string, required, tag = "1")]
        pub name: String,
        #[prost(message, repeated, tag = "2")]
        pub features: Vec<Feature>,
        #[prost(string, repeated, tag = "3")]
        pub keys: Vec<String>,
        #[prost(message, repeated, tag = "4")]
        pub values: Vec<Value>,
        #[prost(uint32, optional, tag = "5")]
        pub extent: Option<u32>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Feature {
        #[prost(uint64, optional, tag = "1")]
        pub id: Option<u64>,
        #[prost(uint32, repeated, packed = "true", tag = "2")]
        pub tags: Vec<u32>,
        #[prost(int32, optional, tag = "3")]
        pub kind: Option<i32>,
        #[prost(uint32, repeated, packed = "true", tag = "4")]
        pub geometry: Vec<u32>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Value {
        #[prost(string, optional, tag = "1")]
        pub string: Option<String>,
        #[prost(float, optional, tag = "2")]
        pub float: Option<f32>,
        #[prost(double, optional, tag = "3")]
        pub double: Option<f64>,
        #[prost(int64, optional, tag = "4")]
        pub int: Option<i64>,
        #[prost(uint64, optional, tag = "5")]
        pub uint: Option<u64>,
        #[prost(sint64, optional, tag = "6")]
        pub sint: Option<i64>,
        #[prost(bool, optional, tag = "7")]
        pub boolean: Option<bool>,
    }
}

// ------------------------------------------------------------------------------------------------- the decoded tile

/// A value of a feature's property.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Str(String),
    Num(f64),
    Bool(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    Points(Vec<[f32; 2]>),
    /// one or more lines
    Lines(Vec<Vec<[f32; 2]>>),
    /// the rings of the polygons together: an outer ring is followed by its holes (drawn with the even-odd rule)
    Polys(Vec<Vec<[f32; 2]>>),
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub id: u64,
    pub props: Vec<(Arc<str>, Val)>,
    pub geom: Geom,
}

impl Feature {
    pub fn get(&self, key: &str) -> Option<&Val> {
        self.props.iter().find(|(k, _)| &**k == key).map(|(_, v)| v)
    }
    pub fn str(&self, key: &str) -> &str {
        match self.get(key) {
            Some(Val::Str(s)) => s,
            _ => "",
        }
    }
    pub fn num(&self, key: &str) -> Option<f64> {
        match self.get(key) {
            Some(Val::Num(n)) => Some(*n),
            Some(Val::Bool(b)) => Some(*b as u8 as f64),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub extent: f32,
    pub features: Vec<Feature>,
}

#[derive(Clone, Debug, Default)]
pub struct VTile {
    pub layers: Vec<Layer>,
}

impl VTile {
    pub fn layer(&self, name: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.name == name)
    }
    /// How many features there are in all.
    pub fn count(&self) -> usize {
        self.layers.iter().map(|l| l.features.len()).sum()
    }
}

/// A tile's bytes (gzip or not) as geometry.
pub fn decode(bytes: &[u8]) -> Result<VTile, String> {
    let raw;
    let data: &[u8] = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes).take(64 << 20).read_to_end(&mut out).map_err(|e| format!("gzip: {e}"))?;
        raw = out;
        &raw
    } else {
        bytes
    };
    let tile = pb::Tile::decode(data).map_err(|e| format!("not a vector tile: {e}"))?;
    let mut layers = Vec::new();
    for l in tile.layers {
        let extent = l.extent.unwrap_or(4096).max(1) as f32;
        let keys: Vec<Arc<str>> = l.keys.iter().map(|k| Arc::from(k.as_str())).collect();
        let values: Vec<Val> = l
            .values
            .iter()
            .map(|v| {
                if let Some(s) = &v.string {
                    Val::Str(s.clone())
                } else if let Some(b) = v.boolean {
                    Val::Bool(b)
                } else {
                    Val::Num(v.double.or(v.float.map(|f| f as f64)).or(v.int.map(|i| i as f64)).or(v.uint.map(|u| u as f64)).or(v.sint.map(|i| i as f64)).unwrap_or(0.0))
                }
            })
            .collect();
        let mut features = Vec::with_capacity(l.features.len());
        for f in &l.features {
            let props = f.tags.chunks_exact(2).filter_map(|t| Some((keys.get(t[0] as usize)?.clone(), values.get(t[1] as usize)?.clone()))).collect();
            let Some(geom) = geometry(f.kind.unwrap_or(0), &f.geometry) else { continue };
            features.push(Feature { id: f.id.unwrap_or(0), props, geom });
        }
        layers.push(Layer { name: l.name, extent, features });
    }
    Ok(VTile { layers })
}

/// The commands of a geometry (MoveTo 1, LineTo 2, ClosePath 7; the steps are zigzag-coded and relative).
fn geometry(kind: i32, cmds: &[u32]) -> Option<Geom> {
    let (mut x, mut y) = (0i32, 0i32);
    let mut parts: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut i = 0;
    let unzig = |v: u32| ((v >> 1) as i32) ^ -((v & 1) as i32);
    while i < cmds.len() {
        let (cmd, count) = (cmds[i] & 7, (cmds[i] >> 3) as usize);
        i += 1;
        match cmd {
            1 | 2 => {
                for _ in 0..count {
                    let (dx, dy) = (unzig(*cmds.get(i)?), unzig(*cmds.get(i + 1)?));
                    i += 2;
                    x += dx;
                    y += dy;
                    if cmd == 1 {
                        parts.push(vec![[x as f32, y as f32]]);
                    } else {
                        parts.last_mut()?.push([x as f32, y as f32]);
                    }
                }
            }
            7 => {
                if let Some(p) = parts.last_mut() {
                    if let Some(first) = p.first().copied() {
                        p.push(first);
                    }
                }
            }
            _ => return None,
        }
    }
    match kind {
        1 => Some(Geom::Points(parts.into_iter().flatten().collect())),
        2 => Some(Geom::Lines(parts.into_iter().filter(|p| p.len() >= 2).collect())),
        3 => Some(Geom::Polys(parts.into_iter().filter(|p| p.len() >= 4).collect())),
        _ => None,
    }
}

/// The signed area of a ring (positive for an outer ring, which the format winds one way and the holes the other).
pub fn ring_area(r: &[[f32; 2]]) -> f32 {
    r.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]).sum::<f32>() / 2.0
}

// ------------------------------------------------------------------------------------------------- getting tiles

pub fn cache_path(k: Key) -> PathBuf {
    net::cache_root().join("vector").join(k.0.to_string()).join(k.1.to_string()).join(format!("{}.pbf", k.2))
}

fn tilejson_path() -> PathBuf {
    net::cache_root().join("vector").join("tilejson.json")
}

/// The URL pattern of the tiles, `{z}/{x}/{y}` in it: from the disk when it is a day old at most, else from the server (an
/// old copy, when the server cannot be reached, is better than none: the data of an old version is still there for a while).
fn template() -> Result<String, net::NetError> {
    static KEPT: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);
    if let Some((t, s)) = KEPT.lock().unwrap().as_ref() {
        if t.elapsed() < Duration::from_secs(3600) {
            return Ok(s.clone());
        }
    }
    let path = tilejson_path();
    let read = |p: &PathBuf| std::fs::read_to_string(p).ok().and_then(|t| template_of(&t));
    let fresh = net::age(&path).filter(|a| *a < Duration::from_secs(24 * 3600)).and_then(|_| read(&path));
    let url = match fresh {
        Some(u) => u,
        None => match net::fetch(TILEJSON, None, Duration::from_secs(20)) {
            Ok(body) => {
                let text = String::from_utf8_lossy(&body).to_string();
                let u = template_of(&text).ok_or(net::NetError { msg: "no tile address in the TileJSON".into(), busy: false })?;
                let _ = net::write_atomic(&path, text.as_bytes());
                u
            }
            Err(e) => read(&path).ok_or(e)?,
        },
    };
    *KEPT.lock().unwrap() = Some((std::time::Instant::now(), url.clone()));
    Ok(url)
}

fn template_of(tilejson: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(tilejson).ok()?;
    let t = v.get("tiles")?.as_array()?.first()?.as_str()?;
    (t.contains("{z}") && t.contains("{x}") && t.contains("{y}")).then(|| t.to_string())
}

/// The URL of a tile.
pub fn url(template: &str, k: Key) -> String {
    template.replace("{z}", &k.0.to_string()).replace("{x}", &k.1.to_string()).replace("{y}", &k.2.to_string())
}

/// The bytes of a tile: from the disk when they are there, else from the server (and kept). A tile of a place with
/// nothing in it comes as an empty answer, which is a tile too.
pub fn load_bytes(k: Key, allow_net: bool) -> Result<Vec<u8>, net::NetError> {
    let path = cache_path(k);
    if let Ok(b) = std::fs::read(&path) {
        // (an old tile still serves when there is no network)
        if net::age(&path).is_some_and(|a| a < FRESH) || !allow_net {
            return Ok(b);
        }
    } else if !allow_net {
        return Err(net::NetError { msg: "not cached".into(), busy: false });
    }
    let old = std::fs::read(&path).ok();
    let got = template().and_then(|t| net::fetch(&url(&t, k), None, Duration::from_secs(30)));
    match got {
        Ok(b) => {
            decode(&b).map_err(|e| net::NetError { msg: e, busy: false })?;
            let _ = net::write_atomic(&path, &b);
            Ok(b)
        }
        Err(e) => old.ok_or(e),
    }
}

/// The tiles decoded lately, for what is drawn from them on the screen (the names): the most recent ones.
static RECENT: Mutex<Vec<(Key, Arc<VTile>)>> = Mutex::new(Vec::new());
const RECENT_CAP: usize = 200;

/// A tile, decoded (and kept among the recent ones: `peek`).
pub fn load(k: Key, allow_net: bool) -> Result<Arc<VTile>, net::NetError> {
    if let Some(t) = peek(k) {
        return Ok(t);
    }
    let t = Arc::new(decode(&load_bytes(k, allow_net)?).map_err(|e| net::NetError { msg: e, busy: false })?);
    let mut r = RECENT.lock().unwrap();
    r.retain(|(key, _)| *key != k);
    r.push((k, t.clone()));
    if r.len() > RECENT_CAP {
        r.remove(0);
    }
    Ok(t)
}

/// A tile that was decoded lately, if it still is among the recent ones.
pub fn peek(k: Key) -> Option<Arc<VTile>> {
    let mut r = RECENT.lock().unwrap();
    let i = r.iter().position(|(key, _)| *key == k)?;
    // (the one used moves to the back: it goes last)
    let item = r.remove(i);
    let t = item.1.clone();
    r.push(item);
    Some(t)
}

/// The tile of zoom `z` that covers what tile `k` covers when the server has no tiles that deep, and where in it
/// (x0, y0, size, all in the parent's 0..1): drawing it is the same as drawing it larger.
pub fn parent_of(k: Key) -> (Key, [f64; 3]) {
    if k.0 <= MAX_ZOOM {
        return (k, [0.0, 0.0, 1.0]);
    }
    let d = k.0 - MAX_ZOOM;
    let n = 1u32 << d;
    ((MAX_ZOOM, k.1 >> d, k.2 >> d), [(k.1 & (n - 1)) as f64 / n as f64, (k.2 & (n - 1)) as f64 / n as f64, 1.0 / n as f64])
}

/// Names a feature has, for a person who reads `lang`: `name:lang`, else the local name.
pub fn name_in<'a>(f: &'a Feature, lang: &str) -> &'a str {
    let key = format!("name:{lang}");
    match f.str(&key) {
        "" => match f.str("name") {
            "" => f.str("name:latin"),
            n => n,
        },
        n => n,
    }
}

/// A map of feature counts by layer, for a look at what a tile has.
pub fn summary(t: &VTile) -> HashMap<&str, usize> {
    t.layers.iter().map(|l| (l.name.as_str(), l.features.len())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zig(v: i32) -> u32 {
        ((v << 1) ^ (v >> 31)) as u32
    }

    /// A small tile: a square with a hole, a road, a named point.
    fn sample() -> Vec<u8> {
        let cmd = |id: u32, count: u32| (id & 7) | (count << 3);
        // a 100 x 100 square at (10, 10), wound as an outer ring: (10,10) (110,10) (110,110) (10,110) close; and a hole (30,30) (30,50) (50,50) (50,30)
        let square = vec![cmd(1, 1), zig(10), zig(10), cmd(2, 3), zig(100), zig(0), zig(0), zig(100), zig(-100), zig(0), cmd(7, 1), cmd(1, 1), zig(20), zig(-80), cmd(2, 3), zig(0), zig(20), zig(20), zig(0), zig(0), zig(-20), cmd(7, 1)];
        let road = vec![cmd(1, 1), zig(0), zig(500), cmd(2, 2), zig(300), zig(0), zig(300), zig(100)];
        let point = vec![cmd(1, 1), zig(2048), zig(2048)];
        let v = |s: &str| pb::Value { string: Some(s.into()), ..Default::default() };
        let tile = pb::Tile {
            layers: vec![
                pb::Layer {
                    name: "landcover".into(),
                    features: vec![pb::Feature { id: Some(1), tags: vec![0, 0], kind: Some(3), geometry: square }],
                    keys: vec!["class".into()],
                    values: vec![v("wood")],
                    extent: Some(4096),
                },
                pb::Layer {
                    name: "transportation".into(),
                    features: vec![pb::Feature { id: Some(2), tags: vec![0, 0, 1, 1], kind: Some(2), geometry: road }],
                    keys: vec!["class".into(), "brunnel".into()],
                    values: vec![v("primary"), pb::Value { double: Some(2.0), ..Default::default() }],
                    extent: None,
                },
                pb::Layer {
                    name: "place".into(),
                    features: vec![pb::Feature { id: None, tags: vec![0, 0, 1, 1, 2, 2], kind: Some(1), geometry: point }],
                    keys: vec!["name".into(), "name:uk".into(), "class".into()],
                    values: vec![v("Kyiv"), v("Київ"), v("city")],
                    extent: Some(4096),
                },
            ],
        };
        tile.encode_to_vec()
    }

    #[test]
    fn a_tile_is_read_with_its_shapes_and_properties() {
        let t = decode(&sample()).unwrap();
        assert_eq!(t.layers.len(), 3);
        assert_eq!(t.count(), 3);
        let wood = &t.layer("landcover").unwrap().features[0];
        assert_eq!(wood.str("class"), "wood");
        let Geom::Polys(rings) = &wood.geom else { panic!("a polygon") };
        assert_eq!(rings.len(), 2, "the square and its hole");
        assert_eq!(rings[0].first(), rings[0].last(), "rings are closed");
        assert_eq!(rings[0][0], [10.0, 10.0]);
        assert_eq!(rings[0][2], [110.0, 110.0]);
        assert!(ring_area(&rings[0]) > 0.0 && ring_area(&rings[1]) < 0.0, "outer one way, the hole the other: {} {}", ring_area(&rings[0]), ring_area(&rings[1]));
        let road = &t.layer("transportation").unwrap().features[0];
        assert_eq!(road.num("brunnel"), Some(2.0));
        assert_eq!(t.layer("transportation").unwrap().extent, 4096.0, "no extent said: 4096");
        let Geom::Lines(l) = &road.geom else { panic!("a line") };
        assert_eq!(l[0], vec![[0.0, 500.0], [300.0, 500.0], [600.0, 600.0]]);
        let city = &t.layer("place").unwrap().features[0];
        assert_eq!(name_in(city, "uk"), "Київ");
        assert_eq!(name_in(city, "de"), "Kyiv", "no German name: the local one");
    }

    #[test]
    fn gzip_and_rubbish_are_told_apart() {
        use std::io::Write;
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&sample()).unwrap();
        assert_eq!(decode(&z.finish().unwrap()).unwrap().count(), 3);
        assert!(decode(b"<html>busy</html>").is_err());
        assert_eq!(decode(&[]).unwrap().count(), 0, "an empty tile is a tile with nothing in it");
    }

    #[test]
    fn deep_tiles_are_drawn_from_the_deepest_the_server_has_and_the_address_is_filled() {
        assert_eq!(parent_of((14, 9580, 5525)), ((14, 9580, 5525), [0.0, 0.0, 1.0]));
        let (p, part) = parent_of((16, 38323, 22101));
        assert_eq!(p, (14, 9580, 5525));
        assert_eq!(part, [0.75, 0.25, 0.25]);
        let t = template_of(r#"{"tiles":["https://t.example/v1/{z}/{x}/{y}.pbf"]}"#).unwrap();
        assert_eq!(url(&t, (3, 4, 5)), "https://t.example/v1/3/4/5.pbf");
        assert!(template_of(r#"{"tiles":["https://t.example/x"]}"#).is_none());
    }

    /// The real thing (network): the middle of Kyiv.
    #[test]
    #[ignore]
    fn kyiv_from_openfreemap() {
        let t0 = std::time::Instant::now();
        let t = load((14, 9580, 5525), true).unwrap_or_else(|e| panic!("{}", e.msg));
        let mut s: Vec<_> = summary(&t).into_iter().collect();
        s.sort();
        eprintln!("{} features in {:.2} s: {s:?}", t.count(), t0.elapsed().as_secs_f32());
        let names: Vec<&str> = t.layer("transportation_name").map(|l| l.features.iter().take(5).map(|f| name_in(f, "uk")).collect()).unwrap_or_default();
        eprintln!("street names: {names:?}");
        assert!(t.layer("building").is_some() && t.layer("transportation").is_some());
    }
}
