//! Memrium Maps: OpenStreetMap on Chebrium. A flat slippy map and a 3D view where buildings stand up from the ground
//! by their height, with a camera that tilts and turns.
//!
//! The map is drawn on the processor (`render.rs`, all cores) into one picture that goes to the graphics card through
//! the picture layer (or is painted by the toolkit when there is no card); the controls float over it in glass.
//! Tiles, buildings and place search come from worker threads (`tiles.rs`, `buildings.rs`, `search.rs`) that keep
//! to the usage policies of the OSM services. An idle window draws nothing.

mod buildings;
mod camera;
mod geo;
mod labels;
mod gpu;
mod ground;
mod mesh;
mod mydata;
mod net;
mod osm;
mod overlay;
mod pick;
mod places;
mod render;
mod roads;
mod route;
mod search;
mod settings;
mod terrain;
mod style;
mod tiles;
mod vector;
mod vmesh;
mod directions;
mod sidebar;
mod earcut;
mod card;
#[cfg(test)]
mod tests;

use camera::{Camera, View};
use chebrium::app::{self, App, Config, Decorations, Host, KeyEvent, Keysym, Modifiers, PointerEvt, PointerKind, Waker};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::input::{Key, KeyMods};
use chebrium::picture::{Pic, PictureLayer};
use chebrium::spring::Spring;
use chebrium::theme::Appearance;
use chebrium::ui::{Cursor, Ui};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// the bare top strip that moves the window (and holds the window buttons)
pub const BAR_H: f32 = 52.0;
/// the 3D view tilts to this when switched on
const PITCH_3D: f64 = 55.0;
/// the view must rest this long before buildings are asked for
const DEBOUNCE: Duration = Duration::from_millis(700);
/// the largest picture drawn (physical pixels)
const MAX_PIXELS: f64 = 4.4e6;
/// ... and while it moves
const MOVING_PIXELS: f64 = 1.0e6;

#[derive(Clone, Copy, PartialEq, Debug)]
enum DragMode {
    Pan,
    Turn,
}

struct Drag {
    mode: DragMode,
    last: [f32; 2],
    moved: f32,
    /// recent ground speed (Mercator units a second), for the glide after letting go
    speed: [f64; 2],
}

/// A flight to a place: the centre and the zoom glide there, zooming out on the way when it is far.
struct Fly {
    from: Camera,
    to_center: [f64; 2],
    to_zoom: f64,
    t: f64,
    dip: f64,
}

/// Wakes the program once after a while (the view rested long enough to ask for buildings).
#[derive(Default)]
struct Alarm(Arc<AtomicBool>);

impl Alarm {
    fn after(&self, d: Duration, waker: &Option<Waker>) {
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
struct GroundKey {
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
struct FrameKey {
    ground: GroundKey,
    buildings: u64,
    hover: u64,
    selected: u64,
    show_buildings: bool,
    rise: f32,
}

pub struct Maps {
    pub cam: Camera,
    zoom_goal: f64,
    zoom_at: [f64; 2],
    pitch_goal: Option<f64>,
    bearing_goal: Option<f64>,
    fly: Option<Fly>,
    glide: [f64; 2],
    drag: Option<Drag>,
    /// right/middle button turning: where it began and the camera then
    turn: Option<([f32; 2], f64, f64)>,
    pub three_d: bool,
    /// the buildings' height as they grow out of the ground (0..1)
    pub rise: f32,
    pub tiles_on: bool,
    pub buildings_on: bool,
    pub dark_map: bool,
    pub terrain_on: bool,
    pub power_on: bool,
    pub bridges_on: bool,
    pub tiles: tiles::Tiles,
    pub terrain: terrain::Terrain,
    /// the 3D map on the card, and what it was last given
    pub scene: Arc<Mutex<gpu::MapScene>>,
    scene_version: u64,
    scene_hash: u64,
    /// the frame went to the card (picking then asks the meshes, not the processor's picture)
    pub on_card: bool,
    grounds: HashMap<ground::Cell, (u64, Arc<mesh::GroundMesh>)>,
    /// the light and shade of the hills per vector tile, with what they were made from
    shade: HashMap<tiles::Key, (u64, Arc<vmesh::VMesh>)>,
    /// when each vector tile was first drawn (they fade in), and whether one still is
    tile_seen: HashMap<tiles::Key, Instant>,
    fading: bool,
    chunks: HashMap<buildings::TileKey, (u64, Arc<mesh::Mesh>)>,
    extras: Option<(u64, Arc<mesh::Mesh>)>,
    /// the ground each building stands on (metres), by pid
    placed: HashMap<u32, f32>,
    /// the height of the ground at the view's centre (metres), gliding as the view moves over hills
    pub elev: f64,
    elev_known: bool,
    /// device px per logical px of the window
    card_scale: f32,
    pub labels: labels::Labels,
    pub store: buildings::Store,
    search: search::Search,
    query: String,
    results_open: bool,
    enter_pressed: bool,
    search_editing: bool,
    focus_search: bool,
    /// a chosen place, marked with a pin
    pin: Option<([f64; 2], String)>,
    /// the person's own places (and, later, routes)
    pub(crate) mine: mydata::Mine,
    /// the next click on the map adds a place
    pub(crate) adding: bool,
    pub(crate) sidebar: bool,
    pub(crate) section: sidebar::Section,
    pub(crate) glass_side: bool,
    pub(crate) dir: directions::State,
    pub(crate) places_scroll: f32,
    /// the saved place whose card is open (0: none)
    pub(crate) picked: u64,
    /// the card just opened for a new place: its name is typed at once
    pub(crate) focus_name: bool,
    frame: Option<render::Frame>,
    pic: Option<Arc<Pic>>,
    frame_key: Option<FrameKey>,
    ground_cache: Option<(GroundKey, Vec<u32>)>,
    /// render pixels per logical pixel of the frame shown
    frame_scale: f32,
    pub hover: u64,
    pub selected: u64,
    layers_pop: Spring,
    waker: Option<Waker>,
    alarm: Alarm,
    moved_at: Instant,
    last_cam: Camera,
    /// wheel notches, smooth scroll (x, y), and Shift / Ctrl held, since the last frame
    wheel: f32,
    smooth: [f32; 2],
    axis_at: [f32; 2],
    saved: settings::Saved,
    /// the settings are written (off in tests)
    pub persist: bool,
    pub debounce: Duration,
    compass: Option<(i32, bool, Arc<Pic>)>,
    /// the pointer last frame (the hover card follows it)
    last_mouse: [f32; 2],
    pub(crate) perf: bool,
    pub stats: render::Stats,
    /// the map's size (the window less the sidebar), and where its left edge is in the window
    size: [f32; 2],
    ox: f32,
}

impl Maps {
    pub fn tile_source(&self) -> tiles::Source {
        self.tiles.source
    }

    pub fn new(tile_source: tiles::Source, building_source: buildings::Source, saved: settings::Saved) -> Maps {
        let mut cam = Camera::new(saved.lon, saved.lat, saved.zoom);
        cam.bearing = saved.bearing;
        cam.pitch = if saved.three_d { saved.pitch.max(10.0) } else { 0.0 };
        let cam = cam.clamped();
        Maps {
            cam,
            zoom_goal: cam.zoom,
            zoom_at: [0.0; 2],
            pitch_goal: None,
            bearing_goal: None,
            fly: None,
            glide: [0.0; 2],
            drag: None,
            turn: None,
            three_d: saved.three_d,
            rise: if saved.three_d { 1.0 } else { 0.0 },
            tiles_on: saved.tiles,
            buildings_on: saved.buildings,
            dark_map: saved.dark_map,
            terrain_on: saved.terrain,
            power_on: saved.power,
            bridges_on: saved.bridges,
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
            search: search::Search::new(),
            query: String::new(),
            results_open: false,
            enter_pressed: false,
            search_editing: false,
            focus_search: false,
            pin: None,
            mine: mydata::Mine::default(),
            adding: false,
            sidebar: true,
            section: sidebar::Section::Explore,
            glass_side: saved.glass_sidebar,
            dir: directions::State::new(),
            places_scroll: 0.0,
            picked: 0,
            focus_name: false,
            frame: None,
            pic: None,
            frame_key: None,
            ground_cache: None,
            frame_scale: 1.0,
            hover: 0,
            selected: 0,
            layers_pop: Spring::new(0.0, 1100.0, 0.85),
            waker: None,
            alarm: Alarm::default(),
            moved_at: Instant::now(),
            last_cam: cam,
            wheel: 0.0,
            smooth: [0.0; 2],
            axis_at: [0.0; 2],
            saved,
            persist: true,
            debounce: DEBOUNCE,
            compass: None,
            last_mouse: [0.0; 2],
            perf: std::env::var_os("MEMRIUM_MAPS_PERF").is_some(),
            stats: render::Stats::default(),
            size: [1200.0, 800.0],
            ox: 0.0,
        }
    }

    fn current_saved(&self) -> settings::Saved {
        let (lon, lat) = self.cam.lonlat();
        let r = |v: f64, k: f64| (v * k).round() / k;
        settings::Saved {
            lat: r(lat, 1e6),
            lon: r(lon, 1e6),
            zoom: r(self.zoom_goal, 1e3),
            bearing: r(self.cam.bearing, 1e2),
            pitch: r(self.pitch_goal.unwrap_or(self.cam.pitch), 1e2),
            three_d: self.three_d,
            tiles: self.tiles_on,
            buildings: self.buildings_on,
            dark_map: self.dark_map,
            terrain: self.terrain_on,
            power: self.power_on,
            bridges: self.bridges_on,
            glass_sidebar: self.glass_side,
        }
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

    fn turn_by(&mut self, d_bearing: f64, d_pitch: f64) {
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

    /// A place of the person's own at `at` (Mercator), its card open with the name ready to be typed.
    fn add_place(&mut self, at: [f64; 2], name: &str) {
        let (lon, lat) = geo::to_lonlat(geo::normalise(at));
        self.adding = false;
        if let Some(id) = self.mine.add(lon, lat, name) {
            self.picked = id;
            self.selected = 0;
            self.focus_name = name.is_empty();
        }
    }

    /// The place just found, kept among the person's own.
    fn save_pin(&mut self) {
        if let Some((at, name)) = self.pin.take() {
            self.add_place(at, &name);
        }
    }

    fn choose_place(&mut self, p: &search::Place) {
        let [w, h] = self.size;
        let zoom = match p.bbox {
            Some([s, n, west, e]) => {
                let a = geo::to_merc(west, n);
                let b = geo::to_merc(e, s);
                let span = ((b[0] - a[0]).abs() / (w as f64 * 0.7)).max((b[1] - a[1]).abs() / (h as f64 * 0.6)).max(1e-12);
                (1.0 / (span * geo::TILE)).log2().clamp(3.0, 18.0)
            }
            None => 16.0,
        };
        self.fly_to(p.lon, p.lat, zoom);
        self.pin = Some((geo::to_merc(p.lon, p.lat), p.name.clone()));
        self.results_open = false;
    }

    /// Fly so that the route fills what the sidebar leaves free.
    fn fit_route(&mut self) {
        let directions::Status::Done(r) = &self.dir.status else { return };
        let pts: Vec<[f64; 2]> = r.line.iter().map(|p| geo::to_merc(p[0], p[1])).collect();
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &pts {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let [w, h] = self.size;
        let left = if self.sidebar { sidebar::SIDE_W as f64 } else { 0.0 };
        let (free_w, free_h) = ((w as f64 - left - 120.0).max(200.0), (h as f64 - 160.0).max(200.0));
        let span = ((hi[0] - lo[0]) / free_w).max((hi[1] - lo[1]) / free_h).max(1e-12);
        let zoom = (1.0 / (span * geo::TILE)).log2().clamp(3.0, 18.0);
        // (the middle of the free part is right of the middle of the window)
        let mut c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        c[0] -= left / 2.0 / (geo::TILE * 2f64.powf(zoom));
        let (lon, lat) = geo::to_lonlat(c);
        self.fly_to(lon, lat, zoom);
    }

    /// Show a section of the sidebar, or close the sidebar when that section is what it shows.
    pub(crate) fn toggle_section(&mut self, s: sidebar::Section) {
        if self.sidebar && self.section == s {
            self.sidebar = false;
        } else {
            self.sidebar = true;
            self.section = s;
        }
    }

    /// Glide everything that is on its way: zoom, tilt, turn, flights and the throw after a drag.
    fn animate(&mut self, dt: f64) -> bool {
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

    // ------------------------------------------------------------------------------------------- input

    /// The map's own handling of the pointer: drag to move (Ctrl: turn and tilt), double click to zoom in, a click
    /// to pick a building, the wheel and the touchpad.
    fn map_input(&mut self, ui: &mut Ui<'_>, over_ui: bool, resizing: bool) {
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let m = [ui.mouse[0] - self.ox, ui.mouse[1]];
        let on_map = !over_ui && m[1] >= BAR_H && m[0] >= 0.0 && m[1] >= 0.0 && m[0] < self.size[0] && m[1] < self.size[1];
        // the wheel: whole notches zoom by half a level; smooth (touchpad) scrolling zooms, or turns and tilts in 3D
        if self.wheel != 0.0 || self.smooth != [0.0; 2] {
            let at = [(self.axis_at[0] - self.ox) as f64, self.axis_at[1] as f64];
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
        if ui.click && on_map && !resizing && self.dir.picking.is_some() {
            if let (Some(at), Some(which)) = (View::new(self.cam, w, h, 1.0).screen_to_merc(m[0] as f64, m[1] as f64), self.dir.picking) {
                let (lon, lat) = geo::to_lonlat(at);
                self.dir.set(which, directions::Point { lon, lat, name: geo::format_coords(lon, lat) });
            }
        } else if ui.click && on_map && !resizing && self.adding {
            if let Some(at) = View::new(self.cam, w, h, 1.0).screen_to_merc(m[0] as f64, m[1] as f64) {
                self.add_place(at, "");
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
                    if self.selected != 0 {
                        self.picked = 0;
                    }
                }
            }
        }
        // what is under the pointer (3D only: the flat map shows buildings on its tiles)
        let hover = if self.three_d && on_map && self.drag.is_none() && self.turn.is_none() { self.pick(m) } else { 0 };
        self.hover = hover;
        if on_map && self.drag.is_none() {
            ui.want_cursor(if hover != 0 { Cursor::Pointer } else { Cursor::Grab });
        }
    }

    /// The building drawn under a window point (0: none).
    fn pick(&self, m: [f32; 2]) -> u64 {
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

    /// The data tiles of buildings around the middle of a close 3D view, nearest first.
    fn building_tiles(&self) -> Vec<buildings::TileKey> {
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
    fn render_if_needed(&mut self, host: &Host, look: render::Look, dark: bool, moving: bool) {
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
        let ground_key = GroundKey { cam: self.cam, w: pw, h: ph, tiles: self.tiles.version, look, layers: (self.tiles_on, dark && self.dark_map) };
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
        let snap = (self.tiles_on && cached.is_none()).then(|| self.tiles.snapshot(dark && self.dark_map));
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

    fn paper(dark: bool) -> [f32; 3] {
        if dark {
            [0.10, 0.11, 0.13]
        } else {
            [0.945, 0.948, 0.955]
        }
    }
}

impl App for Maps {
    fn start(&mut self, waker: Waker) {
        self.tiles.set_waker(waker.clone());
        vmesh::set_waker(waker.clone());
        self.terrain.set_waker(waker.clone());
        self.store.set_waker(waker.clone());
        self.search.set_waker(waker.clone());
        self.dir.set_waker(waker.clone());
        self.waker = Some(waker);
    }

    fn background(&self, look: &Appearance) -> ([f32; 3], f32) {
        (Maps::paper(look.style().dark), 1.0)
    }

    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(
            "View",
            vec![
                Item::new(1, "Zoom In").key("+"),
                Item::new(2, "Zoom Out").key("-"),
                Item::sep(),
                Item::new(3, "3D View").key("3").checked(self.three_d),
                Item::new(4, "Face North").key("N"),
                Item::sep(),
                Item::new(5, "Map Tiles").checked(self.tiles_on),
                Item::new(6, "3D Buildings").checked(self.buildings_on),
                Item::new(7, "Dark Map").checked(self.dark_map),
                Item::sep(),
                Item::new(8, "Search").key("Ctrl+F"),
                Item::sep(),
                Item::new(9, "Add Place").key("P").checked(self.adding),
                Item::new(10, "My Places").key("B").checked(self.sidebar && self.section == sidebar::Section::Saved),
            ],
        )]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        match id {
            1 => self.zoom_by(1.0, None),
            2 => self.zoom_by(-1.0, None),
            3 => self.set_3d(!self.three_d),
            4 => self.north(),
            5 => self.tiles_on = !self.tiles_on,
            6 => self.buildings_on = !self.buildings_on,
            7 => self.dark_map = !self.dark_map,
            8 => self.focus_search = true,
            9 => self.adding = !self.adding,
            10 => self.toggle_section(sidebar::Section::Saved),
            _ => {}
        }
        host.redraw = true;
    }

    fn raw_key(&mut self, event: &KeyEvent, _mods: &Modifiers, _serial: u32, _host: &mut Host) -> bool {
        // Enter in the search field: the field takes the text, then the search is asked (see `draw`)
        if self.search_editing && matches!(event.keysym, Keysym::Return | Keysym::KP_Enter) {
            self.enter_pressed = true;
        }
        false
    }

    fn raw_pointer(&mut self, event: &PointerEvt, mods: &Modifiers, host: &mut Host) -> bool {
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
            // the right (or middle) button turns and tilts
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

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        host.redraw = true;
        let [w, h] = [self.size[0] as f64, self.size[1] as f64];
        let step = 120.0;
        let pan = |s: &mut Maps, dx: f64, dy: f64| {
            s.fly = None;
            s.cam = camera::pan(s.cam, [w / 2.0, h / 2.0], [w / 2.0 - dx, h / 2.0 - dy], w, h);
        };
        match key {
            Key::Char('+') | Key::Char('=') => self.zoom_by(1.0, None),
            Key::Char('-') | Key::Char('_') => self.zoom_by(-1.0, None),
            Key::Char('3') => self.set_3d(!self.three_d),
            Key::Char('2') => self.set_3d(false),
            Key::Char('n') | Key::Char('N') => self.north(),
            Key::Char('f') if mods.ctrl => self.focus_search = true,
            Key::Char('/') => self.focus_search = true,
            Key::Char('l') => self.toggle_section(sidebar::Section::Layers),
            Key::Char('p') => self.adding = !self.adding,
            Key::Char('b') => self.toggle_section(sidebar::Section::Saved),
            Key::Char('d') => self.toggle_section(sidebar::Section::Directions),
            Key::Char('q') if mods.ctrl => host.quit = true,
            Key::Left if mods.shift || mods.ctrl => self.turn_by(-15.0, 0.0),
            Key::Right if mods.shift || mods.ctrl => self.turn_by(15.0, 0.0),
            Key::Up if mods.shift || mods.ctrl => self.turn_by(0.0, 10.0),
            Key::Down if mods.shift || mods.ctrl => self.turn_by(0.0, -10.0),
            Key::Left => pan(self, step, 0.0),
            Key::Right => pan(self, -step, 0.0),
            Key::Up => pan(self, 0.0, step),
            Key::Down => pan(self, 0.0, -step),
            Key::Esc => {
                if self.adding {
                    self.adding = false;
                } else if self.dir.picking.is_some() {
                    self.dir.picking = None;
                } else if self.picked != 0 {
                    self.picked = 0;
                } else if self.results_open {
                    self.results_open = false;
                } else {
                    self.selected = 0;
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        // the backings are squircles: corners smoothed (the theme's own setting, when it asks for less, is raised)
        if chebrium::canvas::corner_smoothing() < 0.8 {
            chebrium::canvas::set_corner_smoothing(0.85);
        }
        // the map is the sheet right of the sidebar
        self.ox = if sidebar::rect(self, size).is_some() { sidebar::SIDE_W } else { 0.0 };
        self.size = [size[0] - self.ox, size[1]];
        let resizing = chrome::resize_borders(ui, host, size);
        let dt = ui.dt().clamp(0.0, 0.1) as f64;
        // what the workers brought
        self.tiles.collect();
        self.terrain.collect();
        self.store.collect();
        self.dir.collect();
        if std::mem::take(&mut self.dir.fresh) {
            self.fit_route();
        }
        if self.search.collect() {
            self.results_open = true;
        }

        // the controls first (their rectangles decide whether a press is for the map)
        let layout = overlay::Layout::new(size, host, self);
        let over_ui = layout.hit(ui.mouse, self);
        self.map_input(ui, over_ui, resizing);
        let mut moving = self.animate(dt);
        moving |= self.drag.is_some() || self.turn.is_some();
        if self.cam != self.last_cam {
            self.last_cam = self.cam;
            self.moved_at = Instant::now();
        }

        // the map: on the card when there is one, else on the processor
        let look = render::Look::new(ui.dark, ui.accent);
        self.on_card = host.gpu_layer && std::env::var_os("MEMRIUM_MAPS_CPU").is_none();
        camera::set_max_pitch(if self.on_card { card::MAX_PITCH } else { camera::MAX_PITCH });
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
            if host.gpu_layer {
                host.layer = Some(PictureLayer { pic: pic.clone(), dest: [self.ox, 0.0, self.size[0], self.size[1]], src, alpha: 1.0, ground: Maps::paper(ui.dark) });
            } else {
                ui.picture([self.ox, 0.0, self.size[0], self.size[1]], pic, src, 1.0);
            }
        }

        // buildings, once the close 3D view has rested a moment
        // (made-up buildings cost nothing, so they come from a little further out)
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

        // the floating controls
        let used = overlay::draw(ui, host, self, &layout);
        if self.enter_pressed {
            self.enter_pressed = false;
        }
        let used = used || over_ui;
        chrome::integrated(ui, host, size, BAR_H, used);

        // keep going while something moves or loads
        let loading = self.tiles.loading() > 0 || self.store.busy() || (self.on_card && self.terrain.loading()) || matches!(self.search.state, search::State::Busy(_));
        // (a press on a control may have switched a layer: one more frame shows it)
        if moving || ui.click || !self.layers_pop.at_rest() || loading {
            host.redraw = true;
        }
        self.mine.flush();
        // remember the view once it rests
        if self.persist && !moving {
            let now = self.current_saved();
            if now != self.saved {
                settings::save(&now);
                self.saved = now;
            }
        }
    }
}

impl Maps {
    /// A loaded building by its id.
    pub(crate) fn building(&self, id: u64) -> Option<&buildings::Building> {
        if id == 0 {
            return None;
        }
        self.store.buildings().find(|b| b.id == id)
    }
}

fn main() {
    let saved = settings::load();
    let tile_source = if std::env::var_os("MEMRIUM_MAPS_FAKE").is_some() { tiles::Source::Fake } else if std::env::var_os("MEMRIUM_MAPS_RASTER").is_some() { tiles::Source::Osm } else { tiles::Source::Vector };
    let building_source = if tile_source == tiles::Source::Fake { buildings::Source::Fake } else { buildings::Source::Overpass };
    let mut maps = Maps::new(tile_source, building_source, saved);
    maps.mine = mydata::Mine::load(mydata::path());
    app::run(Config::new("Memrium Maps", "memrium-maps").size(1200, 800).min_size(560, 420).decorations(Decorations::Client), maps);
}
