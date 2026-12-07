//! What the 3D view reads from OpenStreetMap besides building outlines: roof and wall colours and roof shapes of a
//! building, power lines (`power=line` / `minor_line`, every node a tower or a pole) and bridges (`bridge=*` on roads and
//! railways).

use crate::geo;
use serde_json::{Map, Value};

// ------------------------------------------------------------------------------------------------- colours

/// A colour tag: `#rgb`, `#rrggbb` or a name (CSS names and the ones mappers use). Straight sRGB 0..1.
pub fn parse_colour(s: &str) -> Option<[f32; 3]> {
    let s = s.trim().to_ascii_lowercase();
    let s = s.split(';').next()?.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let v = |h: &str| u8::from_str_radix(h, 16).ok().map(|b| b as f32 / 255.0);
        return match hex.len() {
            3 => {
                let d: Vec<f32> = hex.chars().filter_map(|c| c.to_digit(16)).map(|d| (d * 17) as f32 / 255.0).collect();
                (d.len() == 3).then(|| [d[0], d[1], d[2]])
            }
            6 => Some([v(&hex[0..2])?, v(&hex[2..4])?, v(&hex[4..6])?]),
            _ => None,
        };
    }
    let name = s.replace([' ', '_', '-'], "");
    let rgb: u32 = match name.as_str() {
        "white" => 0xf4f4f0,
        "black" => 0x2a2a2a,
        "grey" | "gray" => 0x8c8c8c,
        "lightgrey" | "lightgray" | "silver" => 0xbdbdbd,
        "darkgrey" | "darkgray" => 0x5c5c5c,
        "dimgray" | "dimgrey" => 0x696969,
        "red" => 0xb03a2e,
        "darkred" | "maroon" => 0x7b2d26,
        "brown" => 0x7a4a2a,
        "sienna" => 0xa0522d,
        "saddlebrown" => 0x8b4513,
        "chocolate" => 0xd2691e,
        "tan" => 0xd2b48c,
        "beige" => 0xe8dcc0,
        "wheat" => 0xf0dfb8,
        "cream" | "ivory" => 0xf4ecd8,
        "linen" => 0xf2e8dc,
        "orange" => 0xd9822b,
        "terracotta" => 0xc0603e,
        "yellow" => 0xe8cf5a,
        "lightyellow" => 0xf6eeb4,
        "khaki" => 0xd8c98a,
        "gold" => 0xd4a72c,
        "goldenrod" => 0xc9a03a,
        "green" => 0x4c7a4c,
        "darkgreen" => 0x2f5232,
        "lightgreen" => 0x9ccc9c,
        "olive" => 0x7a7a3a,
        "teal" => 0x2f7a7a,
        "blue" => 0x3a5f9a,
        "navy" | "darkblue" => 0x24365c,
        "lightblue" | "skyblue" => 0x9cc4e4,
        "turquoise" | "cyan" | "aqua" => 0x4cb4b4,
        "purple" | "violet" => 0x7a4a8a,
        "pink" => 0xe8b4c0,
        "salmon" => 0xe0907a,
        "copper" => 0x7aa898, // weathered copper: verdigris
        "bronze" => 0x8c6a3a,
        "glass" => 0x8fb0c4,
        _ => return None,
    };
    Some([(rgb >> 16 & 255) as f32 / 255.0, (rgb >> 8 & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0])
}

// ------------------------------------------------------------------------------------------------- roofs

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RoofShape {
    #[default]
    Flat,
    Gabled,
    Hipped,
    Pyramidal,
    Skillion,
    Dome,
    Onion,
    /// a barrel vault
    Round,
}

impl RoofShape {
    pub fn parse(s: &str) -> Option<RoofShape> {
        Some(match s.trim() {
            "flat" => RoofShape::Flat,
            "gabled" | "saltbox" | "gambrel" | "double_saltbox" | "quadruple_saltbox" | "crosspitched" => RoofShape::Gabled,
            "hipped" | "half-hipped" | "half_hipped" | "side_hipped" | "mansard" | "hipped-and-gabled" | "gabled_hipped" => RoofShape::Hipped,
            "pyramidal" | "cone" | "conical" | "tented" => RoofShape::Pyramidal,
            "skillion" | "lean_to" | "shed" | "sawtooth" => RoofShape::Skillion,
            "dome" | "spherical" => RoofShape::Dome,
            "onion" => RoofShape::Onion,
            "round" | "arched" | "barrel" => RoofShape::Round,
            _ => return None,
        })
    }

    pub fn pitched(self) -> bool {
        self != RoofShape::Flat
    }
}

/// A building's roof and wall tags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    /// None: not tagged (the mesh guesses from the kind of building)
    pub roof: Option<RoofShape>,
    pub roof_height: Option<f32>,
    pub roof_levels: Option<f32>,
    pub roof_colour: Option<[f32; 3]>,
    /// compass degrees the slope of a skillion roof faces (downhill)
    pub roof_direction: Option<f32>,
    /// `roof:orientation=across`: the ridge runs across the long side
    pub across: bool,
    pub colour: Option<[f32; 3]>,
    /// the roof shines (metal, gold): `roof:material=metal|copper` or a gold colour
    pub metal_roof: bool,
    /// the walls are glass (`building:material=glass`)
    pub glass: bool,
}

pub fn looks_of(tags: &Map<String, Value>) -> Looks {
    let s = |k: &str| tags.get(k).and_then(|v| v.as_str());
    let num = |k: &str| s(k).and_then(crate::buildings::parse_number);
    let roof_colour = s("roof:colour").and_then(parse_colour);
    let material = s("roof:material").unwrap_or("");
    let direction = s("roof:direction").and_then(|d| {
        crate::buildings::parse_number(d).or(match d.trim().to_ascii_uppercase().as_str() {
            "N" => Some(0.0),
            "NE" => Some(45.0),
            "E" => Some(90.0),
            "SE" => Some(135.0),
            "S" => Some(180.0),
            "SW" => Some(225.0),
            "W" => Some(270.0),
            "NW" => Some(315.0),
            _ => None,
        })
    });
    Looks {
        roof: s("roof:shape").and_then(RoofShape::parse),
        roof_height: num("roof:height"),
        roof_levels: num("roof:levels"),
        metal_roof: matches!(material, "metal" | "copper" | "tin" | "zinc" | "gold") || s("roof:colour").is_some_and(|c| c.contains("gold")),
        roof_colour,
        roof_direction: direction,
        across: s("roof:orientation") == Some("across"),
        colour: s("building:colour").and_then(parse_colour),
        glass: matches!(s("building:material"), Some("glass")) || matches!(s("building:facade:material"), Some("glass")),
    }
}

// ------------------------------------------------------------------------------------------------- power lines

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerKind {
    /// steel towers
    Line,
    /// poles
    Minor,
}

#[derive(Clone, Debug)]
pub struct PowerLine {
    pub id: u64,
    /// the towers, in the Mercator square
    pub pts: Vec<[f64; 2]>,
    pub kind: PowerKind,
    /// tower height in metres
    pub height: f32,
    /// conductors (3 per circuit)
    pub cables: u32,
}

fn power_line(id: u64, pts: Vec<[f64; 2]>, tags: &Map<String, Value>) -> Option<PowerLine> {
    let s = |k: &str| tags.get(k).and_then(|v| v.as_str());
    let kind = match s("power")? {
        "line" => PowerKind::Line,
        "minor_line" => PowerKind::Minor,
        _ => return None,
    };
    if pts.len() < 2 {
        return None;
    }
    let volts = s("voltage").and_then(|v| v.split(';').filter_map(|x| x.trim().parse::<f32>().ok()).fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b)))));
    let height = s("height").and_then(crate::buildings::parse_number).unwrap_or(match (kind, volts) {
        (PowerKind::Minor, _) => 9.0,
        (_, Some(v)) if v >= 300_000.0 => 42.0,
        (_, Some(v)) if v >= 150_000.0 => 34.0,
        (_, Some(v)) if v >= 60_000.0 => 26.0,
        (_, Some(_)) => 16.0,
        _ => 26.0,
    });
    let cables = s("cables").and_then(|c| c.split(';').filter_map(|x| x.trim().parse::<u32>().ok()).max()).unwrap_or(match kind {
        PowerKind::Minor => 3,
        PowerKind::Line => {
            if s("circuits").and_then(|c| c.trim().parse::<u32>().ok()).unwrap_or(1) >= 2 {
                6
            } else {
                3
            }
        }
    });
    Some(PowerLine { id, pts, kind, height: height.clamp(4.0, 120.0), cables: cables.clamp(1, 12) })
}

// ------------------------------------------------------------------------------------------------- bridges

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeKind {
    Road,
    Rail,
    Foot,
}

#[derive(Clone, Debug)]
pub struct Bridge {
    pub id: u64,
    pub pts: Vec<[f64; 2]>,
    pub kind: BridgeKind,
    /// deck width in metres
    pub width: f32,
    pub layer: i32,
}

fn bridge(id: u64, pts: Vec<[f64; 2]>, tags: &Map<String, Value>) -> Option<Bridge> {
    let s = |k: &str| tags.get(k).and_then(|v| v.as_str());
    if matches!(s("bridge"), None | Some("no")) || pts.len() < 2 {
        return None;
    }
    let (kind, default_w) = if let Some(h) = s("highway") {
        match h {
            "motorway" | "trunk" => (BridgeKind::Road, 22.0),
            "primary" | "motorway_link" | "trunk_link" => (BridgeKind::Road, 16.0),
            "secondary" | "primary_link" => (BridgeKind::Road, 12.0),
            "tertiary" | "secondary_link" | "tertiary_link" => (BridgeKind::Road, 10.0),
            "residential" | "unclassified" | "living_street" | "service" | "road" => (BridgeKind::Road, 7.0),
            "footway" | "path" | "pedestrian" | "cycleway" | "steps" | "bridleway" | "track" | "corridor" => (BridgeKind::Foot, 3.5),
            _ => return None,
        }
    } else if let Some(r) = s("railway") {
        match r {
            "rail" | "light_rail" | "subway" | "tram" | "narrow_gauge" | "monorail" | "preserved" => (BridgeKind::Rail, if r == "tram" { 7.0 } else { 6.0 }),
            _ => return None,
        }
    } else {
        return None;
    };
    // a road's lanes, when there is no width
    let lanes = s("lanes").and_then(|l| l.trim().parse::<f32>().ok());
    let width = s("width").and_then(crate::buildings::parse_number).or(lanes.map(|l| l * 3.5 + 2.0)).unwrap_or(default_w).clamp(2.0, 60.0);
    let layer = s("layer").and_then(|l| l.trim().parse::<i32>().ok()).unwrap_or(1);
    Some(Bridge { id, pts, kind, width, layer })
}

/// A power line or a bridge from an Overpass way (`out geom`).
pub enum Extra {
    Power(PowerLine),
    Bridge(Bridge),
}

pub fn extra_of(id: u64, lonlat: &[(f64, f64)], tags: &Map<String, Value>) -> Option<Extra> {
    let pts: Vec<[f64; 2]> = lonlat.iter().map(|&(lon, lat)| geo::to_merc(lon, lat)).collect();
    if tags.contains_key("power") {
        return power_line(id, pts, tags).map(Extra::Power);
    }
    if tags.contains_key("bridge") {
        return bridge(id, pts, tags).map(Extra::Bridge);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> Map<String, Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), Value::from(*v))).collect()
    }

    #[test]
    fn colours_read_hex_and_names() {
        assert_eq!(parse_colour("#fff"), Some([1.0, 1.0, 1.0]));
        let c = parse_colour("#804020").unwrap();
        assert!((c[0] - 128.0 / 255.0).abs() < 1e-6 && (c[2] - 32.0 / 255.0).abs() < 1e-6);
        assert!(parse_colour("Dark Red").is_some() && parse_colour("light_grey").is_some());
        assert_eq!(parse_colour("sparkly"), None);
    }

    #[test]
    fn roof_tags_are_read() {
        let l = looks_of(&tags(&[("roof:shape", "onion"), ("roof:colour", "gold"), ("roof:height", "6 m"), ("building:colour", "#eeeeee")]));
        assert_eq!(l.roof, Some(RoofShape::Onion));
        assert!(l.metal_roof && l.roof_height == Some(6.0) && l.colour.is_some());
        assert_eq!(looks_of(&tags(&[("roof:direction", "SW")])).roof_direction, Some(225.0));
    }

    #[test]
    fn power_lines_and_bridges_get_sizes() {
        let pts = [(30.0, 50.0), (30.01, 50.0)];
        let Some(Extra::Power(p)) = extra_of(1, &pts, &tags(&[("power", "line"), ("voltage", "330000;110000"), ("circuits", "2")])) else { panic!() };
        assert_eq!((p.height, p.cables, p.kind), (42.0, 6, PowerKind::Line));
        let Some(Extra::Bridge(b)) = extra_of(2, &pts, &tags(&[("bridge", "yes"), ("highway", "primary"), ("lanes", "4")])) else { panic!() };
        assert_eq!((b.kind, b.width, b.layer), (BridgeKind::Road, 16.0, 1));
        assert!(extra_of(3, &pts, &tags(&[("bridge", "no"), ("highway", "primary")])).is_none());
    }
}
