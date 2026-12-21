//! `MapView`: the map as a piece of a window. It holds the camera and everything that glides it (zoom, tilt, turn,
//! flights, the throw after a drag), the layers that are on, the data workers (tiles, terrain, buildings), what was made
//! from them for the graphics card or drawn on the processor, and the pointer's handling on the map. A program puts it
//! in a rectangle of its window, gives it the frame's input, and gets back what the person did on the map as
//! `MapEvent`s; it decides itself what a click means (Maps adds a place there or sets a point of a route).
//!
//! Embedding it, the short way: `MapView::new(..)` with the builders (`centre`, `zoom`, `markers`, `route`, `look`),
//! `start` with the window's waker, then each frame `frame(ui, host, rect, over_ui)`; `raw_pointer` and `key` for the
//! wheel, the right button and the arrow keys. Maps uses the same steps one by one (`collect`, `input`, `step`, `show`,
//! `fetch_buildings`, `draw_names`), with its own controls between them.

use crate::camera::{self, Camera, View};
use crate::{buildings, directions, geo, gpu, ground, labels, mesh, pick, render, terrain, tiles, vmesh};
use chebrium::app::{Host, Modifiers, PointerEvt, PointerKind, Waker};
use chebrium::draw::Align;
use chebrium::input::{Key, KeyMods};
use chebrium::picture::{Pic, PictureLayer};
use chebrium::ui::{Cursor, Ui};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// the 3D view tilts to this when switched on
pub const PITCH_3D: f64 = 55.0;
/// the view must rest this long before buildings are asked for
pub const DEBOUNCE: Duration = Duration::from_millis(700);
/// the largest picture drawn (physical pixels)
const MAX_PIXELS: f64 = 4.4e6;
/// ... and while it moves
const MOVING_PIXELS: f64 = 1.0e6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DragMode {
    Pan,
    Turn,
}

pub struct Drag {
    pub mode: DragMode,
    pub last: [f32; 2],
    pub moved: f32,
    /// recent ground speed (Mercator units a second), for the glide after letting go
    pub speed: [f64; 2],
}

/// A flight to a place: the centre and the zoom glide there, zooming out on the way when it is far.
pub struct Fly {
    pub from: Camera,
    pub to_center: [f64; 2],
    pub to_zoom: f64,
    pub t: f64,
    pub dip: f64,
}

/// Wakes the program once after a while (the view rested long enough to ask for buildings).
#[derive(Default)]
pub struct Alarm(Arc<AtomicBool>);

impl Alarm {
    pub fn after(&self, d: Duration, waker: &Option<Waker>) {
        let Some(w) = waker.clone() else { return };
        if self.0.swap(true, Ordering::SeqCst) {
            return;
        }
        let flag = self.0.clone();
        std::thread::spawn(move || {
            std::thread::sleep(d);
            flag.store(false, Ordering::SeqCst);
            w.wake();
        });
    }
}

/// Everything the ground of a frame depends on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GroundKey {
    cam: Camera,
    w: usize,
    h: usize,
    tiles: u64,
    look: render::Look,
    /// tiles on, dark map
    layers: (bool, bool),
}

/// Everything a drawn frame depends on: when it is the same, the last picture is shown again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FrameKey {
    ground: GroundKey,
    buildings: u64,
    hover: u64,
    selected: u64,
    show_buildings: bool,
    rise: f32,
}

/// A pin of the program's own on the map (`MapView::markers`), drawn by `draw_markers`.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub lon: f64,
    pub lat: f64,
    /// shown beside the pin (empty: none)
    pub label: String,
    /// the pin's colour (None: the accent)
    pub colour: Option<[f32; 3]>,
}

impl Marker {
    pub fn new(lon: f64, lat: f64) -> Marker {
        Marker { lon, lat, label: String::new(), colour: None }
    }

    pub fn label(mut self, text: &str) -> Marker {
        self.label = text.to_string();
        self
    }

    pub fn colour(mut self, c: [f32; 3]) -> Marker {
        self.colour = Some(c);
        self
    }
}

/// What the person did on the map in a frame, for the program to answer.
#[derive(Clone, Debug, PartialEq)]
pub enum MapEvent {
    /// a click on the map while `point_mode` is on (it does not move the map then): the point, in Mercator and (lon, lat)
    Point { merc: [f64; 2], lon: f64, lat: f64 },
    /// a click picked this building in 3D (0: the picked one was let go)
    Building(u64),
    /// a click on marker `i` of `markers`
    Marker(usize),
}

pub struct MapView {
    pub cam: Camera,
    pub zoom_goal: f64,
    pub zoom_at: [f64; 2],
    pub pitch_goal: Option<f64>,
    pub bearing_goal: Option<f64>,
    pub fly: Option<Fly>,
    pub glide: [f64; 2],
    pub drag: Option<Drag>,
    /// right/middle button turning: where it began and the camera then
    pub turn: Option<([f32; 2], f64, f64)>,
    pub three_d: bool,
    /// the buildings' height as they grow out of the ground (0..1)
    pub rise: f32,
    pub tiles_on: bool,
    pub buildings_on: bool,
    /// the map's look: 0 follows the theme, 1 always light, 2 always dark
    pub map_mode: u8,
    pub terrain_on: bool,
    pub power_on: bool,
    pub bridges_on: bool,
    pub tiles: tiles::Tiles,
    pub terrain: terrain::Terrain,
    /// the 3D map on the card, and what it was last given
    pub scene: Arc<Mutex<gpu::MapScene>>,
    pub scene_version: u64,
    pub scene_hash: u64,
    /// the frame went to the card (picking then asks the meshes, not the processor's picture)
    pub on_card: bool,
    pub grounds: HashMap<ground::Cell, (u64, Arc<mesh::GroundMesh>)>,
    /// the light and shade of the hills per vector tile, with what they were made from
    pub shade: HashMap<tiles::Key, (u64, Arc<vmesh::VMesh>)>,
    /// when each vector tile was first drawn (they fade in), and whether one still is
    pub tile_seen: HashMap<tiles::Key, Instant>,
    pub fading: bool,
    pub chunks: HashMap<buildings::TileKey, (u64, Arc<mesh::Mesh>)>,
    pub extras: Option<(u64, Arc<mesh::Mesh>)>,
    /// the ground each building stands on (metres), by pid
    pub placed: HashMap<u32, f32>,
    /// the height of the ground at the view's centre (metres), gliding as the view moves over hills
    pub elev: f64,
    pub elev_known: bool,
    /// device px per logical px of the window
    pub card_scale: f32,
    /// the names over the map
    pub labels: labels::Labels,
    pub store: buildings::Store,
    /// the route's line over the flat map (Maps sets it from its directions; `set_route` from points)
    pub route: Option<directions::Line>,
    /// the program's own pins (`draw_markers`)
    pub markers: Vec<Marker>,
    /// a click on the map is a point asked for (`MapEvent::Point`), not the start of a drag
    pub point_mode: bool,
    pub frame: Option<render::Frame>,
    pub pic: Option<Arc<Pic>>,
    pub frame_key: Option<FrameKey>,
    pub ground_cache: Option<(GroundKey, Vec<u32>)>,
    /// render pixels per logical pixel of the frame shown
    pub frame_scale: f32,
    pub hover: u64,
    pub selected: u64,
    pub waker: Option<Waker>,
    pub alarm: Alarm,
    pub moved_at: Instant,
    pub last_cam: Camera,
    /// wheel notches, smooth scroll (x, y), and where the pointer was, since the last frame
    pub wheel: f32,
    pub smooth: [f32; 2],
    pub axis_at: [f32; 2],
    pub debounce: Duration,
    pub perf: bool,
    pub stats: render::Stats,
    /// the map's size, and where its top left corner is in the window
    pub size: [f32; 2],
    pub ox: f32,
    pub oy: f32,
    /// a strip this high at the top of the map is not the map's to take presses in (Maps: the bar that moves the window)
    pub top: f32,
}

impl MapView {
    /// A map from these sources, looking at the whole world, flat, with the tiles and the buildings on.
    pub fn new(tile_source: tiles::Source, building_source: buildings::Source) -> MapView {
        let cam = Camera::new(0.0, 20.0, 2.0).clamped();
        MapView {
            cam,
            zoom_goal: cam.zoom,
            zoom_at: [0.0; 2],
            pitch_goal: None,
            bearing_goal: None,
            fly: None,
            glide: [0.0; 2],
            drag: None,
            turn: None,
            three_d: false,
            rise: 0.0,
            tiles_on: true,
            buildings_on: true,
            map_mode: 0,
            terrain_on: true,
            power_on: true,
            bridges_on: true,
            tiles: tiles::Tiles::new(tile_source),
            terrain: terrain::Terrain::new(if tile_source == tiles::Source::Fake { terrain::Source::Fake } else { terrain::Source::Terrarium }),
            scene: Arc::new(Mutex::new(gpu::MapScene::default())),
            scene_version: 0,
            scene_hash: 0,
            on_card: false,
            grounds: HashMap::new(),
            shade: HashMap::new(),
            tile_seen: HashMap::new(),
            fading: false,
            chunks: HashMap::new(),
            extras: None,
            placed: HashMap::new(),
            elev: 0.0,
            elev_known: false,
            card_scale: 1.0,
            labels: labels::Labels::default(),
            store: buildings::Store::new(building_source),
            route: None,
            markers: Vec::new(),
            point_mode: false,
            frame: None,
            pic: None,
            frame_key: None,
            ground_cache: None,
            frame_scale: 1.0,
            hover: 0,
            selected: 0,
            waker: None,
            alarm: Alarm::default(),
            moved_at: Instant::now(),
            last_cam: cam,
            wheel: 0.0,
            smooth: [0.0; 2],
            axis_at: [0.0; 2],
            debounce: DEBOUNCE,
            perf: std::env::var_os("MEMRIUM_MAPS_PERF").is_some(),
            stats: render::Stats::default(),
            size: [1200.0, 800.0],
            ox: 0.0,
            oy: 0.0,
            top: 0.0,
        }
    }

    // ------------------------------------------------------------------------------------------- set up

    /// Looking at (lon, lat), at once.
    pub fn centre(mut self, lon: f64, lat: f64) -> MapView {
        self.set_centre(lon, lat);
        self
    }

    /// At this zoom (0 the world, 19 a house), at once.
    pub fn zoom(mut self, z: f64) -> MapView {
        self.set_zoom(z);
        self
    }

    /// The program's own pins.
    pub fn markers(mut self, m: Vec<Marker>) -> MapView {
        self.markers = m;
        self
    }

    /// A line along these (lon, lat) points, drawn as a route.
    pub fn route(mut self, points: &[[f64; 2]]) -> MapView {
        self.set_route(points);
        self
    }

    /// The map's look: 0 follows the theme, 1 always light, 2 always dark.
    pub fn look(mut self, mode: u8) -> MapView {
        self.map_mode = mode % 3;
        self
    }

    /// Tilted with the buildings standing (true), or flat from above.
    pub fn tilted(mut self, on: bool) -> MapView {
        self.three_d = on;
        self.rise = if on { 1.0 } else { 0.0 };
        self.cam.pitch = if on { PITCH_3D } else { 0.0 };
        self.pitch_goal = None;
        self
    }

    pub fn set_centre(&mut self, lon: f64, lat: f64) {
        self.fly = None;
        self.glide = [0.0; 2];
        self.cam.center = geo::to_merc(lon, lat);
        self.cam = self.cam.clamped();
    }

    pub fn set_zoom(&mut self, z: f64) {
        self.fly = None;
        self.cam.zoom = z.clamp(camera::MIN_ZOOM, camera::MAX_ZOOM);
        self.cam = self.cam.clamped();
        self.zoom_goal = self.cam.zoom;
    }

    pub fn set_markers(&mut self, m: Vec<Marker>) {
        self.markers = m;
    }

    /// A route through these (lon, lat) points; fewer than two take it away.
    pub fn set_route(&mut self, points: &[[f64; 2]]) {
        // (a line's id tells the card that it changed: made from the points themselves)
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in points {
            std::hash::Hash::hash(&(p[0].to_bits(), p[1].to_bits()), &mut h);
        }
        self.route = (points.len() >= 2).then(|| directions::line_through(points, std::hash::Hasher::finish(&h)));
    }

    pub fn set_look(&mut self, mode: u8) {
        self.map_mode = mode % 3;
    }

    /// The window's waker: the workers wake it when what they fetch has come.
    pub fn start(&mut self, waker: Waker) {
        self.tiles.set_waker(waker.clone());
        vmesh::set_waker(waker.clone());
        self.terrain.set_waker(waker.clone());
        self.store.set_waker(waker.clone());
        self.waker = Some(waker);
    }

    pub fn tile_source(&self) -> tiles::Source {
        self.tiles.source
    }

    /// (lon, lat) of the middle of the view.
    pub fn lonlat(&self) -> (f64, f64) {
        self.cam.lonlat()
    }

    // ------------------------------------------------------------------------------------------- camera moves

    pub fn zoom_by(&mut self, dz: f64, at: Option<[f64; 2]>) {
        self.fly = None;
        let [w, h] = self.size;
        self.zoom_at = at.unwrap_or([w as f64 / 2.0, h as f64 / 2.0]);
        self.zoom_goal = (self.zoom_goal + dz).clamp(camera::MIN_ZOOM, camera::MAX_ZOOM);
    }

    pub fn set_3d(&mut self, on: bool) {
        self.three_d = on;
        self.pitch_goal = Some(if on { if self.cam.pitch > 5.0 { self.cam.pitch } else { PITCH_3D } } else { 0.0 });
        if !on {
            self.hover = 0;
        }
    }

    pub fn north(&mut self) {
        self.bearing_goal = Some(0.0);
    }

    pub fn turn_by(&mut self, d_bearing: f64, d_pitch: f64) {
        self.bearing_goal = None;
        self.cam.bearing = (self.cam.bearing + d_bearing).rem_euclid(360.0);
        if self.three_d && d_pitch != 0.0 {
            self.pitch_goal = None;
            self.cam.pitch = (self.cam.pitch + d_pitch).clamp(0.0, camera::max_pitch());
        }
    }

    pub fn fly_to(&mut self, lon: f64, lat: f64, zoom: f64) {
        let to = geo::to_merc(lon, lat);
        let [w, _] = self.size;
        let dist_px = ((to[0] - self.cam.center[0]).hypot(to[1] - self.cam.center[1])) * geo::world_size(self.cam.zoom.min(zoom));
        let dip = (dist_px / w as f64).max(1.0).log2().min(8.0);
        self.fly = Some(Fly { from: self.cam, to_center: to, to_zoom: zoom.clamp(camera::MIN_ZOOM, camera::MAX_ZOOM), t: 0.0, dip });
        self.glide = [0.0; 2];
    }

    /// Glide everything that is on its way: zoom, tilt, turn, flights and the throw after a drag.
    pub fn animate(&mut self, dt: f64) -> bool {
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let mut moving = false;
        let k = |speed: f64| 1.0 - (-dt * speed).exp();
        if let Some(f) = self.fly.as_mut() {
            f.t = (f.t + dt / (0.9 + 0.12 * f.dip)).min(1.0);
            let e = f.t * f.t * (3.0 - 2.0 * f.t);
            let mut dx = f.to_center[0] - f.from.center[0];
            dx -= dx.round();
            self.cam.center = geo::normalise([f.from.center[0] + dx * e, f.from.center[1] + (f.to_center[1] - f.from.center[1]) * e]);
            self.cam.zoom = f.from.zoom + (f.to_zoom - f.from.zoom) * e - f.dip * (std::f64::consts::PI * e).sin();
            self.cam = self.cam.clamped();
            self.zoom_goal = self.cam.zoom;
            moving = true;
            if f.t >= 1.0 {
                self.cam.zoom = f.to_zoom;
                self.zoom_goal = f.to_zoom;
                self.fly = None;
            }
        }
        if (self.zoom_goal - self.cam.zoom).abs() > 1e-4 {
            let z = self.cam.zoom + (self.zoom_goal - self.cam.zoom) * k(13.0);
            let z = if (self.zoom_goal - z).abs() < 2e-3 { self.zoom_goal } else { z };
            self.cam = camera::zoom_about(self.cam, z, self.zoom_at, w, h);
            moving = true;
        }
        if let Some(p) = self.pitch_goal {
            self.cam.pitch += (p - self.cam.pitch) * k(9.0);
            if (p - self.cam.pitch).abs() < 0.05 {
                self.cam.pitch = p;
                self.pitch_goal = None;
            }
            moving = true;
        }
        if let Some(b) = self.bearing_goal {
            // within half a turn of where it glides to, so it takes the short way
            self.cam.bearing = b + (self.cam.bearing - b + 180.0).rem_euclid(360.0) - 180.0;
            self.cam.bearing += (b - self.cam.bearing) * k(9.0);
            if (b - self.cam.bearing).abs() < 0.05 {
                self.cam.bearing = b;
                self.bearing_goal = None;
            }
            moving = true;
        }
        let rise = if self.three_d { 1.0 } else { 0.0 };
        if (self.rise - rise).abs() > 1e-3 {
            self.rise += (rise - self.rise) * k(6.0) as f32;
            if (self.rise - rise).abs() < 0.004 {
                self.rise = rise;
            }
            moving = true;
        }
        if self.drag.is_none() && (self.glide[0] != 0.0 || self.glide[1] != 0.0) {
            self.cam.center = geo::normalise([self.cam.center[0] + self.glide[0] * dt, self.cam.center[1] + self.glide[1] * dt]);
            let decay = (-dt * 4.5).exp();
            self.glide = [self.glide[0] * decay, self.glide[1] * decay];
            let px_s = self.glide[0].hypot(self.glide[1]) * geo::world_size(self.cam.zoom);
            if px_s < 8.0 {
                self.glide = [0.0; 2];
            }
            moving = true;
        }
        if self.bearing_goal.is_none() {
            self.cam.bearing = self.cam.bearing.rem_euclid(360.0);
        }
        moving
    }

    /// `animate`, and whether the view moves this frame (a drag or a turn by the pointer counts); the moment it last
    /// moved is kept (the buildings wait for the view to rest).
    pub fn step(&mut self, dt: f64) -> bool {
        let mut moving = self.animate(dt);
        moving |= self.drag.is_some() || self.turn.is_some();
        if self.cam != self.last_cam {
            self.last_cam = self.cam;
            self.moved_at = Instant::now();
        }
        moving
    }

    // ------------------------------------------------------------------------------------------- input

    /// The map's own handling of the pointer: drag to move (Ctrl: turn and tilt), double click to zoom in, a click
    /// to pick a building (or, in `point_mode`, a point), the wheel and the touchpad. `over_ui`: the pointer is on the
    /// program's controls over the map.
    pub fn input(&mut self, ui: &mut Ui<'_>, over_ui: bool, resizing: bool) -> Vec<MapEvent> {
        let mut events = Vec::new();
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let m = [ui.mouse[0] - self.ox, ui.mouse[1] - self.oy];
        let on_map = !over_ui && m[1] >= self.top && m[0] >= 0.0 && m[1] >= 0.0 && m[0] < self.size[0] && m[1] < self.size[1];
        // the wheel: whole notches zoom by half a level; smooth (touchpad) scrolling zooms, or turns and tilts in 3D
        if self.wheel != 0.0 || self.smooth != [0.0; 2] {
            let at = [(self.axis_at[0] - self.ox) as f64, (self.axis_at[1] - self.oy) as f64];
            if self.wheel != 0.0 {
                self.zoom_by(-self.wheel as f64 * 0.5, Some(at));
            }
            let [sx, sy] = self.smooth;
            if ui.mods.shift && self.three_d {
                self.turn_by(0.0, -sy as f64 * 0.25);
            } else if sy != 0.0 {
                self.zoom_by(-sy as f64 * 0.012, Some(at));
            }
            if sx != 0.0 && self.three_d {
                self.turn_by(sx as f64 * 0.25, 0.0);
            }
            self.wheel = 0.0;
            self.smooth = [0.0; 2];
        }
        if ui.click && on_map && !resizing && self.point_mode {
            if let Some(at) = View::new(self.cam, w, h, 1.0).screen_to_merc(m[0] as f64, m[1] as f64) {
                let (lon, lat) = geo::to_lonlat(geo::normalise(at));
                events.push(MapEvent::Point { merc: at, lon, lat });
            }
        } else if ui.click && on_map && !resizing {
            if ui.double {
                self.zoom_by(1.0, Some([m[0] as f64, m[1] as f64]));
            }
            let mode = if ui.mods.ctrl || (ui.mods.shift && self.three_d) { DragMode::Turn } else { DragMode::Pan };
            self.drag = Some(Drag { mode, last: m, moved: 0.0, speed: [0.0; 2] });
            self.glide = [0.0; 2];
            self.fly = None;
        }
        if let Some(mut d) = self.drag.take() {
            if ui.held {
                let (dx, dy) = (m[0] - d.last[0], m[1] - d.last[1]);
                d.moved += dx.abs() + dy.abs();
                if dx != 0.0 || dy != 0.0 {
                    match d.mode {
                        DragMode::Pan => {
                            let before = self.cam.center;
                            self.cam = camera::pan(self.cam, [d.last[0] as f64, d.last[1] as f64], [m[0] as f64, m[1] as f64], w, h);
                            // the zoom glide keeps its anchor point under the pointer, so the anchor moves along
                            self.zoom_at = [m[0] as f64, m[1] as f64];
                            let dt = ui.dt().max(1e-3) as f64;
                            let mut ddx = self.cam.center[0] - before[0];
                            ddx -= ddx.round();
                            let v = [ddx / dt, (self.cam.center[1] - before[1]) / dt];
                            d.speed = [d.speed[0] * 0.5 + v[0] * 0.5, d.speed[1] * 0.5 + v[1] * 0.5];
                        }
                        DragMode::Turn => self.turn_by(-dx as f64 * 0.35, -dy as f64 * 0.3),
                    }
                } else {
                    // holding still: no throw when letting go
                    d.speed = [d.speed[0] * 0.6, d.speed[1] * 0.6];
                }
                d.last = m;
                ui.want_cursor(if d.mode == DragMode::Pan { Cursor::Grabbing } else { Cursor::Move });
                self.drag = Some(d);
            } else {
                // let go: a throw glides on; a click without a move picks the building under it
                if d.mode == DragMode::Pan && d.moved > 4.0 {
                    let px_s = d.speed[0].hypot(d.speed[1]) * geo::world_size(self.cam.zoom);
                    if px_s > 60.0 {
                        let cap = 4000.0 / px_s;
                        self.glide = [d.speed[0] * cap.min(1.0), d.speed[1] * cap.min(1.0)];
                    }
                }
                if d.moved <= 4.0 && !ui.double && self.three_d {
                    let under = self.pick(m);
                    self.selected = if under != 0 && self.selected != under { under } else { 0 };
                    events.push(MapEvent::Building(self.selected));
                }
            }
        }
        // what is under the pointer (3D only: the flat map shows buildings on its tiles)
        let hover = if self.three_d && on_map && self.drag.is_none() && self.turn.is_none() { self.pick(m) } else { 0 };
        self.hover = hover;
        if on_map && self.drag.is_none() {
            ui.want_cursor(if hover != 0 { Cursor::Pointer } else { Cursor::Grab });
        }
        events
    }

    /// The wheel and the touchpad (gathered for the next frame), and the right (or middle) button that turns and tilts.
    /// True when the event was the map's.
    pub fn raw_pointer(&mut self, event: &PointerEvt, mods: &Modifiers, host: &mut Host) -> bool {
        match event.kind {
            PointerKind::Axis { dx, dy, discrete_y, .. } => {
                if discrete_y != 0 && !mods.ctrl {
                    self.wheel += discrete_y as f32;
                } else {
                    self.smooth[0] += dx;
                    self.smooth[1] += dy;
                }
                self.axis_at = event.pos;
                host.redraw = true;
                true
            }
            PointerKind::Press { button: 0x111 | 0x112, .. } => {
                self.turn = Some((event.pos, self.cam.bearing, self.cam.pitch));
                self.bearing_goal = None;
                self.pitch_goal = None;
                self.glide = [0.0; 2];
                host.redraw = true;
                true
            }
            PointerKind::Release { button: 0x111 | 0x112 } => {
                self.turn = None;
                host.redraw = true;
                true
            }
            PointerKind::Motion => {
                if let Some((from, b0, p0)) = self.turn {
                    self.cam.bearing = (b0 - (event.pos[0] - from[0]) as f64 * 0.35).rem_euclid(360.0);
                    if self.three_d {
                        self.cam.pitch = (p0 - (event.pos[1] - from[1]) as f64 * 0.3).clamp(0.0, camera::max_pitch());
                    }
                    host.redraw = true;
                }
                false
            }
            _ => false,
        }
    }

    /// The map's keys: + and - zoom, 3 and 2 tilt and flatten, N faces north, the arrows move (with Shift or Ctrl they
    /// turn and tilt). True when the key was one of them.
    pub fn key(&mut self, key: Key, mods: KeyMods) -> bool {
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let step = 120.0;
        let pan = |s: &mut MapView, dx: f64, dy: f64| {
            s.fly = None;
            s.cam = camera::pan(s.cam, [w / 2.0, h / 2.0], [w / 2.0 - dx, h / 2.0 - dy], w, h);
        };
        match key {
            Key::Char('+') | Key::Char('=') => self.zoom_by(1.0, None),
            Key::Char('-') | Key::Char('_') => self.zoom_by(-1.0, None),
            Key::Char('3') => self.set_3d(!self.three_d),
            Key::Char('2') => self.set_3d(false),
            Key::Char('n') | Key::Char('N') => self.north(),
            Key::Left if mods.shift || mods.ctrl => self.turn_by(-15.0, 0.0),
            Key::Right if mods.shift || mods.ctrl => self.turn_by(15.0, 0.0),
            Key::Up if mods.shift || mods.ctrl => self.turn_by(0.0, 10.0),
            Key::Down if mods.shift || mods.ctrl => self.turn_by(0.0, -10.0),
            Key::Left => pan(self, step, 0.0),
            Key::Right => pan(self, -step, 0.0),
            Key::Up => pan(self, 0.0, step),
            Key::Down => pan(self, 0.0, -step),
            _ => return false,
        }
        true
    }

    /// The building drawn under a point of the map (its own pixels, from its top left corner; 0: none).
    pub fn pick(&self, m: [f32; 2]) -> u64 {
        if m[0] < 0.0 || m[1] < 0.0 {
            return 0;
        }
        if self.on_card {
            let [w, h] = self.size;
            let v = View::new(self.cam, w as f64, h as f64, 1.0);
            let (_, lat) = self.cam.lonlat();
            let ppm = v.ws / geo::metres_per_unit(lat);
            let ground = |b: &buildings::Building| self.placed.get(&b.pid).copied().unwrap_or(self.elev as f32);
            return pick::pick(&v, m[0] as f64, m[1] as f64, self.store.buildings(), ground, ppm, self.elev, self.rise as f64).unwrap_or(0);
        }
        self.frame.as_ref().and_then(|f| f.pick((m[0] * self.frame_scale) as usize, (m[1] * self.frame_scale) as usize)).unwrap_or(0)
    }

    /// A loaded building by its id.
    pub fn building(&self, id: u64) -> Option<&buildings::Building> {
        if id == 0 {
            return None;
        }
        self.store.buildings().find(|b| b.id == id)
    }

    // ------------------------------------------------------------------------------------------- the frame

    /// Take what the workers brought.
    pub fn collect(&mut self) {
        self.tiles.collect();
        self.terrain.collect();
        self.store.collect();
    }

    /// Something is still on its way (more frames are wanted).
    pub fn loading(&self) -> bool {
        self.tiles.loading() > 0 || self.store.busy() || (self.on_card && self.terrain.loading())
    }

    /// Draw the map into its rectangle: on the card when the window has one (`host.scene`), else on the processor into a
    /// picture (the window's picture layer, or painted by the toolkit). `moving`: as `step` said.
    pub fn show(&mut self, ui: &mut Ui<'_>, host: &mut Host, moving: bool) {
        let dt = ui.dt().clamp(0.0, 0.1) as f64;
        let look = render::Look::new(self.night(ui.dark), ui.accent);
        self.on_card = host.gpu_layer && std::env::var_os("MEMRIUM_MAPS_CPU").is_none();
        camera::set_max_pitch(if self.on_card { crate::card::MAX_PITCH } else { camera::MAX_PITCH });
        if self.on_card {
            self.card_scale = host.scale;
            let mut busy = false;
            let t0 = Instant::now();
            let layer = self.prepare_card(ui.dark, ui.accent, dt, &mut busy);
            busy |= self.fading;
            if self.perf {
                let card_ms = self.scene.lock().map(|s| s.last_ms).unwrap_or(0.0);
                eprintln!("memrium_maps: card frame prepared in {:.1} ms (last draw {:.1} ms), {} triangles, version {}", t0.elapsed().as_secs_f32() * 1000.0, card_ms, self.stats.tris, self.scene_version);
            }
            host.scene = Some(layer);
            if busy {
                host.redraw = true;
            }
        } else {
            self.render_if_needed(host, look, ui.dark, moving);
        }
        if let (false, Some(pic)) = (self.on_card, &self.pic) {
            let src = [0.0, 0.0, pic.w as f32, pic.h as f32];
            let dest = [self.ox, self.oy, self.size[0], self.size[1]];
            if host.gpu_layer {
                host.layer = Some(PictureLayer { pic: pic.clone(), dest, src, alpha: 1.0, ground: MapView::paper(self.night(ui.dark)) });
            } else {
                ui.picture(dest, pic, src, 1.0);
            }
        }
    }

    /// Ask for the buildings once the close 3D view has rested a moment (made-up buildings cost nothing, so they come
    /// from a little further out); until then an alarm wakes the window when it will have.
    pub fn fetch_buildings(&mut self, moving: bool) {
        let from = if self.store.source == buildings::Source::Fake { 14.0 } else { buildings::FETCH_ZOOM };
        if self.three_d && self.buildings_on && self.cam.zoom >= from {
            if self.moved_at.elapsed() >= self.debounce && !moving {
                let keys = self.building_tiles();
                let near = geo::tile_of(self.cam.center, buildings::DATA_ZOOM);
                self.store.want(&keys, near);
            } else if !moving {
                self.alarm.after(self.debounce.saturating_sub(self.moved_at.elapsed()) + Duration::from_millis(30), &self.waker);
            }
        }
    }

    /// The names over the map, kept out of the `blockers` (the program's panels). `scale`: device px per logical px.
    pub fn draw_names(&mut self, ui: &mut Ui<'_>, scale: f32, blockers: &[[f32; 4]]) {
        let mut names = std::mem::take(&mut self.labels);
        names.draw(ui, self, scale, blockers);
        self.labels = names;
    }

    /// The program's pins (`markers`), each with its label beside it. Returns the one clicked.
    pub fn draw_markers(&self, ui: &mut Ui<'_>) -> Option<usize> {
        let (ink, accent) = (ui.ink, ui.accent);
        let [w, h] = self.size;
        let v = View::new(self.cam, w as f64, h as f64, 1.0).at_xy(self.ox as f64, self.oy as f64);
        let mut clicked = None;
        for (i, mk) in self.markers.iter().enumerate() {
            let Some(p) = v.merc_to_screen(geo::to_merc(mk.lon, mk.lat), 0.0) else { continue };
            let (x, y) = (p.x as f32, p.y as f32);
            if x < self.ox - 40.0 || x > self.ox + w + 40.0 || y < self.oy - 40.0 || y > self.oy + h + 40.0 {
                continue;
            }
            let colour = mk.colour.unwrap_or(accent);
            ui.fill([x - 5.0, y - 2.5, 10.0, 5.0], 2.5, [0.0; 3], 0.25);
            ui.fill([x - 15.0, y - 40.0, 30.0, 30.0], 15.0, [1.0; 3], 0.95);
            ui.fill([x - 12.0, y - 37.0, 24.0, 24.0], 12.0, colour, 1.0);
            ui.glyph(x, y - 25.0, 14.0, "map-pin", [1.0; 3], 1.0);
            ui.fill([x - 1.5, y - 11.0, 3.0, 9.0], 1.5, [1.0; 3], 0.95);
            if !mk.label.is_empty() {
                let label = chebrium::widgets::fit(ui, &mk.label, 12.0, true, 220.0);
                let tw = ui.measure_raw(&label, 12.0, true);
                let r = [x + 18.0, y - 37.0, tw + 20.0, 24.0];
                ui.fill(r, 12.0, if ui.dark { [0.16; 3] } else { [1.0; 3] }, 0.92);
                ui.text_raw(r[0] + 10.0, y - 21.0, &label, 12.0, true, ink, 0.92, Align::Left);
            }
            let hit = [x - 15.0, y - 40.0, 30.0, 40.0];
            if ui.hit(hit) {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    clicked = Some(i);
                }
            }
        }
        clicked
    }

    /// The whole frame of a map put in a program's window, in `rect` (x, y, width, height of the window): what the
    /// workers brought, the pointer, the glides, the map itself, the names and the pins. `over_ui`: the pointer is on
    /// the program's own controls over the map. Asks for the next frame while something moves or loads.
    pub fn frame(&mut self, ui: &mut Ui<'_>, host: &mut Host, rect: [f32; 4], over_ui: bool) -> Vec<MapEvent> {
        self.ox = rect[0];
        self.oy = rect[1];
        self.size = [rect[2].max(1.0), rect[3].max(1.0)];
        self.collect();
        // (the pins first: a press on one is not the start of a drag)
        let on_marker = self.marker_under(ui.mouse).is_some();
        let mut events = self.input(ui, over_ui || on_marker, false);
        let moving = self.step(ui.dt().clamp(0.0, 0.1) as f64);
        self.show(ui, host, moving);
        self.fetch_buildings(moving);
        self.draw_names(ui, host.scale, &[]);
        if let Some(i) = self.draw_markers(ui) {
            events.push(MapEvent::Marker(i));
        }
        if moving || self.loading() || self.fading {
            host.redraw = true;
        }
        events
    }

    /// The pin under a window point.
    fn marker_under(&self, p: [f32; 2]) -> Option<usize> {
        let [w, h] = self.size;
        let v = View::new(self.cam, w as f64, h as f64, 1.0).at_xy(self.ox as f64, self.oy as f64);
        self.markers.iter().position(|mk| {
            v.merc_to_screen(geo::to_merc(mk.lon, mk.lat), 0.0).is_some_and(|s| {
                let (x, y) = (s.x as f32, s.y as f32);
                p[0] >= x - 15.0 && p[0] <= x + 15.0 && p[1] >= y - 40.0 && p[1] <= y
            })
        })
    }

    /// The data tiles of buildings around the middle of a close 3D view, nearest first.
    pub fn building_tiles(&self) -> Vec<buildings::TileKey> {
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let v = View::new(self.cam, w, h, 1.0);
        let z = buildings::DATA_ZOOM;
        let c = geo::tile_of(self.cam.center, z);
        let mut keys: Vec<(f64, buildings::TileKey)> = Vec::new();
        for j in 0..6 {
            for i in 0..7 {
                let (sx, sy) = (w * (i as f64 + 0.5) / 7.0, h * (0.25 + 0.75 * (j as f64 + 0.5) / 6.0));
                let Some(m) = v.screen_to_merc(sx, sy) else { continue };
                let k = geo::tile_of(m, z);
                let d = ((k.0 as f64 - c.0 as f64).powi(2) + (k.1 as f64 - c.1 as f64).powi(2)).sqrt();
                if d <= 2.5 && !keys.iter().any(|(_, x)| *x == k) {
                    keys.push((d, k));
                }
            }
        }
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        keys.into_iter().map(|(_, k)| k).take(buildings::MAX_TILES).collect()
    }

    /// Draw the map picture when something it shows changed.
    pub fn render_if_needed(&mut self, host: &Host, look: render::Look, dark: bool, moving: bool) {
        let [w, h] = self.size;
        let mut s = host.scale.clamp(1.0, 2.0) as f64;
        // while the view moves, fewer pixels keep it smooth; the sharp picture follows when it rests
        let budget = if moving { MOVING_PIXELS } else { MAX_PIXELS };
        let area = w as f64 * h as f64 * s * s;
        if area > budget {
            s *= (budget / area).sqrt();
        }
        let (pw, ph) = ((w as f64 * s).round().max(1.0) as usize, (h as f64 * s).round().max(1.0) as usize);
        let show_buildings = (self.three_d || self.rise > 0.01) && self.buildings_on && self.cam.zoom >= 14.0;
        let night = self.night(dark);
        let ground_key = GroundKey { cam: self.cam, w: pw, h: ph, tiles: self.tiles.version, look, layers: (self.tiles_on, night) };
        let key = FrameKey {
            ground: ground_key,
            buildings: if show_buildings { self.store.version } else { u64::MAX },
            hover: self.hover,
            selected: self.selected,
            show_buildings,
            rise: self.rise,
        };
        if self.frame_key == Some(key) && self.pic.is_some() {
            return;
        }
        // the ground of this very view drawn before: only what stands on it is drawn again
        let cached = self.ground_cache.as_ref().filter(|(k, _)| *k == ground_key).map(|(_, g)| g.as_slice());
        let snap = (self.tiles_on && cached.is_none()).then(|| self.tiles.snapshot(night));
        let view = View::new(self.cam, pw as f64, ph as f64, pw as f64 / w as f64);
        let list: Vec<&buildings::Building> = if show_buildings { self.store.buildings().collect() } else { Vec::new() };
        let recycle = self.frame.take();
        let reused = cached.is_some();
        let mut scene = render::Scene { view, tiles: snap.as_ref(), buildings: list, hover: self.hover, selected: self.selected, look, rise: self.rise, recycle, ground: cached };
        let mut frame = render::render(&mut scene);
        drop(scene);
        if !reused {
            if self.tiles_on {
                self.tiles.touch(&frame.used);
                self.tiles.want(&frame.wanted);
            }
            self.ground_cache = frame.ground.take().map(|g| (ground_key, g));
        }
        self.stats = frame.stats;
        if self.perf {
            eprintln!("memrium_maps: {}x{} in {:.1} ms{}, {} buildings, {} triangles, {} tiles wanted", pw, ph, frame.stats.ms, if reused { " (ground kept)" } else { "" }, frame.stats.buildings, frame.stats.tris, frame.wanted.len());
        }
        self.pic = Some(Arc::new(Pic::from_bgra(pw as u32, ph as u32, frame.bytes(), true, false)));
        self.frame_scale = pw as f32 / w;
        self.frame = Some(frame);
        self.frame_key = Some(key);
    }

    /// Is the map drawn dark now? It follows the theme, or has a look of its own.
    pub fn night(&self, ui_dark: bool) -> bool {
        match self.map_mode {
            1 => false,
            2 => true,
            _ => ui_dark,
        }
    }

    /// The colour under the map (seen before the first tiles come).
    pub fn paper(dark: bool) -> [f32; 3] {
        if dark {
            [0.10, 0.11, 0.13]
        } else {
            [0.945, 0.948, 0.955]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chebrium::canvas::Canvas;
    use chebrium::soft::{Gfx, SoftDraw};
    use chebrium::style::Style;
    use chebrium::ui::State;

    /// A window of 800 x 600 with the map in a panel of it (not at the corner: an embedded map), drawn without a screen.
    struct Window {
        map: MapView,
        state: State,
        gfx: Gfx,
        host: Host,
        events: Vec<MapEvent>,
    }

    const RECT: [f32; 4] = [120.0, 80.0, 500.0, 400.0];

    impl Window {
        fn new(map: MapView) -> Window {
            let mut map = map;
            map.tiles.sync = true;
            map.store.sync = true;
            map.terrain.sync = true;
            let mut w = Window { map, state: State::default(), gfx: Gfx::new(), host: Host::default(), events: Vec::new() };
            w.frame();
            w
        }

        fn frame(&mut self) {
            let (pw, ph) = (800, 600);
            let mut buf = vec![0u8; pw * ph * 4];
            let mut canvas = Canvas::new(&mut buf, pw, ph);
            let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx);
            let dt = self.state.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(false, [0.23, 0.55, 1.0]), dt);
            self.events.extend(self.map.frame(&mut ui, &mut self.host, RECT, false));
            let seen = ui.edit_seen;
            self.state.end_frame(seen);
        }

        fn click(&mut self, p: [f32; 2]) {
            self.state.pointer_move(p);
            self.frame();
            self.state.pointer_down(p);
            self.frame();
            self.state.pointer_up();
            self.frame();
        }
    }

    fn map() -> MapView {
        MapView::new(tiles::Source::Fake, buildings::Source::Fake).centre(30.5234, 50.4501).zoom(15.0)
    }

    #[test]
    fn a_click_in_point_mode_tells_the_place_and_does_not_move_the_map() {
        let mut w = Window::new(map());
        w.map.point_mode = true;
        let before = w.map.cam;
        // the middle of the map's own rectangle is the centre of the view
        w.click([RECT[0] + RECT[2] / 2.0, RECT[1] + RECT[3] / 2.0]);
        let points: Vec<&MapEvent> = w.events.iter().filter(|e| matches!(e, MapEvent::Point { .. })).collect();
        assert_eq!(points.len(), 1, "{:?}", w.events);
        let MapEvent::Point { lon, lat, .. } = points[0] else { unreachable!() };
        assert!((lon - 30.5234).abs() < 1e-4 && (lat - 50.4501).abs() < 1e-4, "{lon} {lat}");
        assert!(w.map.drag.is_none() && w.map.cam == before);
        // without the mode the same click is the start of a drag, and tells nothing
        w.map.point_mode = false;
        w.events.clear();
        w.click([RECT[0] + 30.0, RECT[1] + 30.0]);
        assert!(w.events.is_empty(), "{:?}", w.events);
    }

    #[test]
    fn a_click_outside_the_maps_rectangle_is_not_the_maps() {
        let mut w = Window::new(map());
        w.map.point_mode = true;
        w.click([RECT[0] - 10.0, RECT[1] + 10.0]);
        w.click([RECT[0] + 10.0, RECT[1] + RECT[3] + 10.0]);
        assert!(w.events.is_empty(), "{:?}", w.events);
    }

    #[test]
    fn a_marker_is_drawn_where_it_is_and_tells_when_clicked() {
        let mut w = Window::new(map().markers(vec![Marker::new(30.5234, 50.4501).label("Here"), Marker::new(30.60, 50.40)]));
        let before = w.map.cam;
        // the first marker stands at the middle; its pin is just above the point
        w.click([RECT[0] + RECT[2] / 2.0, RECT[1] + RECT[3] / 2.0 - 25.0]);
        assert_eq!(w.events, vec![MapEvent::Marker(0)]);
        assert!(w.map.cam == before, "a press on a pin does not drag the map");
    }

    #[test]
    fn the_route_and_the_look_reach_the_map() {
        let mut m = map().route(&[[30.50, 50.44], [30.52, 50.45], [30.53, 50.46]]).look(2);
        let line = m.route.clone().expect("a line from three points");
        assert!(line.size > 0.0 && !line.mesh.is_empty());
        assert!(m.night(false), "the dark look is dark in a light theme");
        // another line has another id (the card makes its meshes again), one point is no line
        m.set_route(&[[30.50, 50.44], [30.55, 50.47]]);
        assert_ne!(m.route.as_ref().unwrap().id, line.id);
        m.set_route(&[[30.50, 50.44]]);
        assert!(m.route.is_none());
        m.set_look(1);
        assert!(!m.night(true));
    }
}
