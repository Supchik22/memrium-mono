//! Directions: a start and a destination (found by name, picked on the map, or taken from a search result), how the
//! person travels, and the route our own router (`route.rs`) finds on the roads of the tiles between them. The route is
//! worked out on a thread (the roads may have to come from the network) and drawn on the map by the card as a line
//! (`vmesh.rs`), with its steps in the sidebar.

use crate::route::{self, Fail, Profile, Route, Turn};
use crate::{geo, roads, search, vmesh};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// A place on the way.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub lon: f64,
    pub lat: f64,
    pub name: String,
}

pub enum Status {
    /// there is nothing to work out yet
    Idle,
    Busy,
    Done(Arc<Route>),
    Failed(String),
}

/// The line of the route made into meshes in its own small coordinates (see `vmesh`), kept while the route stays.
#[derive(Clone)]
pub struct Line {
    pub id: u64,
    pub mesh: Arc<vmesh::VMesh>,
    /// the Mercator corner and side of the square the mesh's 0..1 covers
    pub origin: [f64; 2],
    pub size: f64,
}

pub struct State {
    pub from: Option<Point>,
    pub to: Option<Point>,
    pub profile: Profile,
    pub status: Status,
    /// the texts of the two fields
    pub texts: [String; 2],
    /// which field the next map click fills (0 = start, 1 = destination)
    pub picking: Option<u8>,
    /// which field the search answers belong to
    pub asked: Option<u8>,
    pub search: search::Search,
    pub scroll: f32,
    /// a route has just come: the map should fit it
    pub fresh: bool,
    pub line: Option<Line>,
    /// roads come from here
    pub source: roads::Source,
    job: u64,
    tx: Sender<(u64, Result<Route, String>)>,
    rx: Receiver<(u64, Result<Route, String>)>,
    waker: Arc<Mutex<Option<chebrium::app::Waker>>>,
}

impl State {
    pub fn new() -> State {
        let (tx, rx) = channel();
        State {
            from: None,
            to: None,
            profile: Profile::Foot,
            status: Status::Idle,
            texts: [String::new(), String::new()],
            picking: None,
            asked: None,
            search: search::Search::new(),
            scroll: 0.0,
            fresh: false,
            line: None,
            source: roads::Source::Vector,
            job: 0,
            tx,
            rx,
            waker: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_waker(&mut self, w: chebrium::app::Waker) {
        self.search.set_waker(w.clone());
        *self.waker.lock().unwrap() = Some(w);
    }

    pub fn set(&mut self, which: u8, p: Point) {
        self.texts[which as usize] = p.name.clone();
        if which == 0 {
            self.from = Some(p);
        } else {
            self.to = Some(p);
        }
        self.picking = None;
        self.asked = None;
        self.search.state = search::State::Idle;
        self.go();
    }

    pub fn swap(&mut self) {
        std::mem::swap(&mut self.from, &mut self.to);
        self.texts.swap(0, 1);
        self.go();
    }

    pub fn clear(&mut self) {
        self.from = None;
        self.to = None;
        self.status = Status::Idle;
        self.texts = [String::new(), String::new()];
        self.picking = None;
        self.asked = None;
        self.search.state = search::State::Idle;
        self.line = None;
        // (an answer that is still coming is not wanted)
        self.job += 1;
    }

    pub fn set_profile(&mut self, p: Profile) {
        if self.profile != p {
            self.profile = p;
            self.go();
        }
    }

    /// Work the route out (when both ends are known), on a thread.
    pub fn go(&mut self) {
        self.job += 1;
        self.line = None;
        let (Some(a), Some(b)) = (self.from.clone(), self.to.clone()) else {
            self.status = Status::Idle;
            return;
        };
        self.status = Status::Busy;
        let (id, profile, source, tx, waker) = (self.job, self.profile, self.source, self.tx.clone(), self.waker.clone());
        std::thread::Builder::new()
            .name("maps-route".into())
            .spawn(move || {
                let r = find(source, profile, [a.lon, a.lat], [b.lon, b.lat]);
                let _ = tx.send((id, r));
                if let Some(w) = waker.lock().unwrap().as_ref() {
                    w.wake();
                }
            })
            .ok();
    }

    /// Take what the threads brought. True when something changed.
    pub fn collect(&mut self) -> bool {
        let mut any = self.search.collect();
        while let Ok((id, r)) = self.rx.try_recv() {
            if id != self.job {
                continue;
            }
            any = true;
            self.status = match r {
                Ok(route) => {
                    self.line = Some(line_of(&route, id));
                    self.fresh = true;
                    Status::Done(Arc::new(route))
                }
                Err(e) => Status::Failed(e),
            };
        }
        any
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Busy)
    }
}

/// The route between two (lon, lat) points: the roads of the tiles between them, a graph, the way.
pub fn find(source: roads::Source, profile: Profile, a: [f64; 2], b: [f64; 2]) -> Result<Route, String> {
    let keys = roads::tiles_between(a, b).ok_or_else(|| chebrium::i18n::tr("Too far for now: the route may be about ten kilometres long").into_owned())?;
    // Walking wants the footpaths, which our vector tiles leave out; where the full OpenStreetMap roads are on the disk
    // already (kept from an earlier route), those are used. Nothing is fetched from Overpass for that.
    let source = if source == roads::Source::Vector && profile == Profile::Foot && keys.iter().all(|k| roads::is_cached(*k)) { roads::Source::Overpass } else { source };
    let mut tiles = Vec::new();
    for k in &keys {
        tiles.push(roads::load_tile(source, *k).map_err(|e| e.msg)?);
    }
    let mut ways = roads::merge(tiles);
    if source == roads::Source::Vector {
        ways = crate::roads_vec::join(ways);
    }
    let graph = route::Graph::build(&ways, profile);
    graph.route(a, b).map_err(|f| match f {
        Fail::NoRoadNear => chebrium::i18n::tr("No road for this way of travelling near one of the points").into_owned(),
        Fail::NotConnected => chebrium::i18n::tr("The two points are not connected by roads").into_owned(),
    })
}

/// The meshes of the line: an outline under the colour, as wide on the screen whatever the zoom.
fn line_of(r: &Route, id: u64) -> Line {
    line_through(&r.line, id)
}

/// A route's line through `points` ((lon, lat)), as the map draws it; `id` tells one line from another on the card.
pub fn line_through(points: &[[f64; 2]], id: u64) -> Line {
    let pts: Vec<[f64; 2]> = points.iter().map(|p| geo::to_merc(p[0], p[1])).collect();
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
    // (room round it: the clip of a tile is the square's edge, and the ends are round)
    let size = span * 1.2;
    let origin = [lo[0] - span * 0.1, lo[1] - span * 0.1];
    let local: Vec<[f32; 2]> = pts.iter().map(|p| [((p[0] - origin[0]) / size) as f32, ((p[1] - origin[1]) / size) as f32]).collect();
    let mut m = vmesh::VMesh::default();
    vmesh::lines(&mut m, std::slice::from_ref(&local), 1.0, vmesh::col::ROUTE_CASING, 0.0, 9.0, 0.0, [0.0, 0.0], 1.0);
    vmesh::lines(&mut m, std::slice::from_ref(&local), 1.0, vmesh::col::ROUTE, 0.0, 5.0, 0.0, [0.0, 0.0], 1.0);
    Line { id, mesh: Arc::new(m), origin, size }
}

/// "1.2 km", "340 m".
pub fn distance(m: f64) -> String {
    if m >= 1000.0 {
        format!("{:.1} km", m / 1000.0)
    } else {
        format!("{} m", (m / 10.0).round() as i64 * 10)
    }
}

/// "43 min", "1 h 05 min".
pub fn duration(secs: f64) -> String {
    let mins = (secs / 60.0).round().max(1.0) as i64;
    if mins >= 60 {
        format!("{} h {:02} min", mins / 60, mins % 60)
    } else {
        format!("{mins} min")
    }
}

/// The words of a step, and the picture that goes with it.
pub fn words(turn: Turn, name: &str) -> (&'static str, String) {
    let on = if name.is_empty() { chebrium::i18n::tr("the road").into_owned() } else { name.to_string() };
    let t = |s: &str| chebrium::i18n::trf(s, &[on.clone()]);
    match turn {
        Turn::Depart => ("circle-dot", t("Head along {}")),
        Turn::Straight => ("arrow-up", t("Continue on {}")),
        Turn::SlightLeft => ("arrow-left", t("Bear left onto {}")),
        Turn::Left => ("arrow-left", t("Turn left onto {}")),
        Turn::SharpLeft => ("arrow-left", t("Turn sharp left onto {}")),
        Turn::SlightRight => ("arrow-right", t("Bear right onto {}")),
        Turn::Right => ("arrow-right", t("Turn right onto {}")),
        Turn::SharpRight => ("arrow-right", t("Turn sharp right onto {}")),
        Turn::UTurn => ("undo-2", t("Make a U-turn onto {}")),
        Turn::Arrive => ("map-pin", chebrium::i18n::tr("Arrive").into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_on_the_made_up_city_has_a_line_and_the_threads_bring_it() {
        let mut s = State::new();
        s.source = roads::Source::Fake;
        s.set(0, Point { lon: 30.5234, lat: 50.4501, name: "A".into() });
        assert!(matches!(s.status, Status::Idle));
        s.set(1, Point { lon: 30.5334, lat: 50.4551, name: "B".into() });
        assert!(s.busy());
        for _ in 0..200 {
            s.collect();
            if !s.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let Status::Done(r) = &s.status else { panic!("no route: {}", matches!(s.status, Status::Failed(_))) };
        assert!(r.dist_m > 500.0 && !r.steps.is_empty());
        let line = s.line.as_ref().expect("the line is made");
        assert!(line.mesh.segs.len() >= 2 * (r.line.len() - 1) / 2);
        // another way of travelling works the route again
        s.set_profile(Profile::Car);
        assert!(s.busy());
        s.swap();
        assert_eq!(s.from.as_ref().unwrap().name, "B");
    }

    #[test]
    fn distances_and_times_read_well() {
        assert_eq!(distance(340.0), "340 m");
        assert_eq!(distance(3560.0), "3.6 km");
        assert_eq!(duration(43.0 * 60.0), "43 min");
        assert_eq!(duration(65.0 * 60.0), "1 h 05 min");
    }
}
