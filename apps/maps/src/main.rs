//! Memrium Maps: OpenStreetMap on Chebrium. A flat slippy map and a 3D view where buildings stand up from the ground
//! by their height, with a camera that tilts and turns.
//!
//! The map itself is `memrium_mapview::MapView` (the camera, the data workers, the frame on the graphics card or the
//! processor); `Maps` is the interface round it: the sidebar, search, the person's own places, directions and the
//! location. `Maps` derefs to its `MapView`, so `self.cam` is the map's camera. An idle window draws nothing.

mod guard;
mod location;
mod mydata;
mod overlay;
mod places;
mod settings;
mod sidebar;
pub use memrium_mapview::{buildings, camera, directions, earcut, geo, gpu, ground, labels, mesh, net, osm, pick, render, roads, roads_vec, route, search, style, terrain, tiles, vector, vmesh};
pub use memrium_mapview::{MapEvent, MapView};
#[cfg(test)]
mod tests;

use camera::Camera;
use chebrium::app::{self, App, Config, Decorations, Host, KeyEvent, Keysym, Modifiers, PointerEvt, Waker};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::input::{Key, KeyMods};
use chebrium::picture::Pic;
use chebrium::spring::Spring;
use chebrium::theme::Appearance;
use chebrium::ui::Ui;
use std::sync::Arc;

/// the bare top strip that moves the window (and holds the window buttons)
pub const BAR_H: f32 = 52.0;
pub struct Maps {
    /// the map (`Maps` derefs to it)
    pub view: MapView,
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
    /// "show my location" switch and the locator behind it
    pub(crate) show_me: bool,
    pub(crate) loc: location::Locator,
    pub(crate) dir: directions::State,
    pub(crate) places_scroll: f32,
    /// the saved place whose card is open (0: none)
    pub(crate) picked: u64,
    /// the card just opened for a new place: its name is typed at once
    pub(crate) focus_name: bool,
    layers_pop: Spring,
    saved: settings::Saved,
    /// the settings are written (off in tests)
    pub persist: bool,
    compass: Option<(i32, bool, Arc<Pic>)>,
    /// the pointer last frame (the hover card follows it)
    last_mouse: [f32; 2],
}

impl std::ops::Deref for Maps {
    type Target = MapView;
    fn deref(&self) -> &MapView {
        &self.view
    }
}

impl std::ops::DerefMut for Maps {
    fn deref_mut(&mut self) -> &mut MapView {
        &mut self.view
    }
}

impl Maps {
    pub fn new(tile_source: tiles::Source, building_source: buildings::Source, saved: settings::Saved) -> Maps {
        let mut cam = Camera::new(saved.lon, saved.lat, saved.zoom);
        cam.bearing = saved.bearing;
        cam.pitch = if saved.three_d { saved.pitch.max(10.0) } else { 0.0 };
        let cam = cam.clamped();
        let mut view = MapView::new(tile_source, building_source);
        view.cam = cam;
        view.zoom_goal = cam.zoom;
        view.last_cam = cam;
        view.three_d = saved.three_d;
        view.rise = if saved.three_d { 1.0 } else { 0.0 };
        view.tiles_on = saved.tiles;
        view.buildings_on = saved.buildings;
        view.map_mode = saved.look_mode();
        view.terrain_on = saved.terrain;
        view.power_on = saved.power;
        view.bridges_on = saved.bridges;
        // (the bare strip at the top moves the window)
        view.top = BAR_H;
        Maps {
            view,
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
            show_me: saved.show_location,
            loc: location::Locator::default(),
            dir: directions::State::new(),
            places_scroll: 0.0,
            picked: 0,
            focus_name: false,
            layers_pop: Spring::new(0.0, 1100.0, 0.85),
            saved,
            persist: true,
            compass: None,
            last_mouse: [0.0; 2],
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
            dark_map: self.map_mode != 1,
            map_look: Some(self.map_mode),
            terrain: self.terrain_on,
            power: self.power_on,
            bridges: self.bridges_on,
            glass_sidebar: self.glass_side,
            show_location: self.show_me,
        }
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

    /// The map's handling of the pointer, and Maps' answers to what was done on it: a click sets a point of the route
    /// being asked for, or adds a place; a building picked closes the card of a place.
    fn map_input(&mut self, ui: &mut Ui<'_>, over_ui: bool, resizing: bool) {
        self.view.point_mode = self.dir.picking.is_some() || self.adding;
        for e in self.view.input(ui, over_ui, resizing) {
            match e {
                MapEvent::Point { merc, .. } => {
                    if let Some(which) = self.dir.picking {
                        let (lon, lat) = geo::to_lonlat(merc);
                        self.dir.set(which, directions::Point { lon, lat, name: geo::format_coords(lon, lat) });
                    } else if self.adding {
                        self.add_place(merc, "");
                    }
                }
                MapEvent::Building(id) if id != 0 => self.picked = 0,
                _ => {}
            }
        }
    }
}

impl App for Maps {
    fn start(&mut self, waker: Waker) {
        self.search.set_waker(waker.clone());
        self.dir.set_waker(waker.clone());
        self.loc.set_waker(waker.clone());
        self.view.start(waker);
    }

    fn background(&self, look: &Appearance) -> ([f32; 3], f32) {
        (MapView::paper(look.style().dark), 1.0)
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
                Item::new(7, ["Map Look: Follow Theme", "Map Look: Light", "Map Look: Dark"][self.map_mode as usize % 3]),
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
            3 => self.view.set_3d(!self.three_d),
            4 => self.north(),
            5 => self.tiles_on = !self.tiles_on,
            6 => self.buildings_on = !self.buildings_on,
            7 => self.map_mode = (self.map_mode + 1) % 3,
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
        self.view.raw_pointer(event, mods, host)
    }

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        host.redraw = true;
        match key {
            Key::Char('f') if mods.ctrl => self.focus_search = true,
            Key::Char('/') => self.focus_search = true,
            Key::Char('l') => self.toggle_section(sidebar::Section::Layers),
            Key::Char('p') => self.adding = !self.adding,
            Key::Char('b') => self.toggle_section(sidebar::Section::Saved),
            Key::Char('d') => self.toggle_section(sidebar::Section::Directions),
            Key::Char('q') if mods.ctrl => host.quit = true,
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
            // + - 3 2 N and the arrows: the map's own
            _ => {
                self.view.key(key, mods);
            }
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
        self.view.collect();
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
        let moving = self.view.step(dt);

        // the map: on the card when there is one, else on the processor (the route's line goes with it)
        self.view.route = self.dir.line.clone();
        self.view.show(ui, host, moving);

        // buildings, once the close 3D view has rested a moment
        self.view.fetch_buildings(moving);

        // the floating controls
        let used = overlay::draw(ui, host, self, &layout);
        if self.enter_pressed {
            self.enter_pressed = false;
        }
        let used = used || over_ui;
        chrome::integrated(ui, host, size, BAR_H, used);

        // keep going while something moves or loads
        let loading = self.view.loading() || matches!(self.search.state, search::State::Busy(_));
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

fn main() {
    let saved = settings::load();
    let tile_source = if std::env::var_os("MEMRIUM_MAPS_FAKE").is_some() { tiles::Source::Fake } else if std::env::var_os("MEMRIUM_MAPS_RASTER").is_some() { tiles::Source::Osm } else { tiles::Source::Vector };
    let building_source = if tile_source == tiles::Source::Fake { buildings::Source::Fake } else { buildings::Source::Overpass };
    let mut maps = Maps::new(tile_source, building_source, saved);
    maps.mine = mydata::Mine::load(mydata::path());
    app::run(Config::new("Memrium Maps", "memrium-maps").size(1200, 800).min_size(560, 420).decorations(Decorations::Client), maps);
}
