//! The program drawn without a window (the `Rig` of chebrium/docs/DEVELOPING.md section 8), on made-up tiles and
//! buildings so nothing goes to the network. `TMP_SHOT_DIR=<dir>` saves `maps-2d.png` / `maps-3d.png` there.

use super::*;
use camera::View;
use chebrium::canvas::Canvas;
use std::time::{Duration, Instant};
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::theme::Decor;
use chebrium::ui::State;

const W: usize = 1280;
const H: usize = 800;
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Rig {
    _one: std::sync::MutexGuard<'static, ()>,
    app: Maps,
    state: State,
    gfx: Gfx,
    host: Host,
    dark: bool,
    buf: Vec<u8>,
    /// device pixels per logical one (`TMP_SCALE=2.5` for pictures of real HiDPI quality)
    scale: f32,
}

impl Rig {
    fn new(dark: bool) -> Rig {
        let one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        // nothing is written to the real cache or settings
        let dir = std::env::temp_dir().join(format!("memrium-maps-test-{}", std::process::id()));
        std::env::set_var("XDG_CACHE_HOME", dir.join("cache"));
        std::env::set_var("XDG_CONFIG_HOME", dir.join("config"));
        let saved = settings::Saved { zoom: 16.3, ..settings::Saved::default() };
        let mut app = Maps::new(tiles::Source::Fake, buildings::Source::Fake, saved);
        app.tiles.sync = true;
        app.store.sync = true;
        app.terrain.sync = true;
        app.persist = false;
        // (the sidebar is shut unless a test opens it: the map then starts at the window's edge)
        app.sidebar = false;
        app.debounce = Duration::ZERO;
        let mut host = Host::default();
        host.appearance.decor = Decor::Mac;
        let scale = std::env::var("TMP_SCALE").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0);
        host.scale = scale;
        let mut r = Rig { _one: one, app, state: State::default(), gfx: Gfx::new(), host, dark, buf: Vec::new(), scale };
        r.frame();
        r
    }

    fn frame(&mut self) {
        let (pw, ph) = ((W as f32 * self.scale) as usize, (H as f32 * self.scale) as usize);
        let mut buf = vec![0u8; pw * ph * 4];
        {
            let mut canvas = Canvas::new(&mut buf, pw, ph);
            let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx).scaled(self.scale);
            let dt = self.state.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(self.dark, [0.23, 0.55, 1.0]), dt);
            self.app.draw(&mut ui, [W as f32, H as f32], &mut self.host);
            let seen = ui.edit_seen;
            self.state.end_frame(seen);
        }
        self.buf = buf;
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn click(&mut self, p: [f32; 2]) {
        self.state.pointer_move(p);
        self.frame();
        self.state.pointer_down(p);
        self.frame();
        self.state.pointer_up();
        self.frame();
    }

    /// The window as RGBA (the canvas is premultiplied BGRA; everything here is opaque).
    fn rgba(&self) -> Vec<u8> {
        let mut rgba = self.buf.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        rgba
    }

    fn shot(&self, name: &str) {
        let dir = std::env::var("TMP_SHOT_DIR").ok().or_else(|| std::env::var("TMP_SHOT").ok().map(|p| std::path::Path::new(&p).parent().map(|d| d.display().to_string()).unwrap_or_default()));
        if let Some(dir) = dir {
            let path = std::path::Path::new(&dir).join(name);
            image::save_buffer(&path, &self.rgba(), (W as f32 * self.scale) as u32, (H as f32 * self.scale) as u32, image::ColorType::Rgba8).unwrap();
            eprintln!("saved {}", path.display());
        }
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let pw = (W as f32 * self.scale) as usize;
        let i = ((y as f32 * self.scale) as usize * pw + (x as f32 * self.scale) as usize) * 4;
        [self.buf[i + 2], self.buf[i + 1], self.buf[i]]
    }
}

#[test]
fn flat_map_shows_tiles_and_the_controls() {
    let mut r = Rig::new(false);
    r.app.pin = Some((r.app.cam.center, "Maidan Nezalezhnosti".into()));
    r.frames(3);
    assert!(!r.app.three_d);
    assert!(r.app.tiles.len() > 10, "{} tiles", r.app.tiles.len());
    // the map is there: a pixel in an empty corner of the map is one of the made-up tile colours, not the paper
    let p = r.pixel(300, 300);
    assert_ne!(p, [237, 235, 227]);
    r.shot("maps-2d.png");
    // zoom in with the + button (it glides there)
    let z = r.app.zoom_goal;
    let zr = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).zoom;
    r.click([zr[0] + 18.0, zr[1] + 19.0]);
    assert!((r.app.zoom_goal - (z + 1.0)).abs() < 1e-9);
}

#[test]
fn three_d_view_stands_buildings_up_and_picks_one() {
    let mut r = Rig::new(false);
    // the switch at the top right
    let mode = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).mode;
    r.click([mode[0] + mode[2] * 0.75, mode[1] + mode[3] / 2.0]);
    assert!(r.app.three_d);
    // settle the camera where the picture is taken
    r.app.pitch_goal = None;
    r.app.cam.pitch = 56.0;
    r.app.cam.bearing = 332.0;
    r.app.cam.zoom = 16.9;
    r.app.zoom_goal = 16.9;
    r.app.rise = 1.0;
    r.frames(12);
    assert!(r.app.store.count() > 100, "{} buildings", r.app.store.count());
    assert!(r.app.stats.buildings > 50 && r.app.stats.tris > 500, "{:?}", r.app.stats);
    eprintln!("3D frame {W}x{H}: {:?}", r.app.stats);
    // a building near the middle of the screen is picked by a click
    let f = r.app.frame.as_ref().unwrap();
    let at = (0..200)
        .flat_map(|d| [(640 + d * 2, 520), (640 - d * 2, 520), (640, 520 + d)])
        .find(|&(x, y)| f.pick(x, y).is_some())
        .map(|(x, y)| [x as f32, y as f32])
        .expect("a building near the middle");
    r.state.pointer_move(at);
    r.frame();
    let hovered = r.app.hover;
    assert_ne!(hovered, 0, "a building under the pointer");
    r.click(at);
    assert_eq!(r.app.selected, hovered);
    r.state.pointer_move([900.0, 620.0]);
    r.frames(2);
    r.shot("maps-3d.png");
}

#[test]
fn dark_three_d_view() {
    let mut r = Rig::new(true);
    r.app.set_3d(true);
    r.app.pitch_goal = None;
    r.app.cam.pitch = 48.0;
    r.app.cam.bearing = 20.0;
    r.app.rise = 1.0;
    r.frames(10);
    assert!(r.app.stats.buildings > 20);
    r.shot("maps-3d-dark.png");
}

#[test]
fn a_few_thousand_buildings_render_fast_enough() {
    // 7 x 7 data tiles of made-up blocks, the camera low over them
    let cam = Camera { pitch: 55.0, bearing: 30.0, ..Camera::new(30.5234, 50.4501, 16.2) };
    let c = geo::tile_of(cam.center, buildings::DATA_ZOOM);
    let mut all = Vec::new();
    for dy in -3i64..=3 {
        for dx in -3i64..=3 {
            all.extend(buildings::fake_buildings(((c.0 as i64 + dx) as u32, (c.1 as i64 + dy) as u32)));
        }
    }
    let mut snap = tiles::Snapshot::new();
    for z in [13u8, 14, 15, 16] {
        let (tx, ty) = geo::tile_of(cam.center, z);
        for dy in -4i64..=4 {
            for dx in -5i64..=5 {
                let k = (z, (tx as i64 + dx) as u32, (ty as i64 + dy) as u32);
                snap.insert(k, Arc::new(tiles::fake_tile(k)));
            }
        }
    }
    let look = render::Look::new(false, [0.2, 0.5, 1.0]);
    let mut best = f32::MAX;
    let mut stats = render::Stats::default();
    for _ in 0..4 {
        let mut scene = render::Scene { view: View::new(cam, W as f64, H as f64, 1.0), tiles: Some(&snap), buildings: all.iter().collect(), hover: 0, selected: 0, look, rise: 1.0, recycle: None, ground: None };
        let f = render::render(&mut scene);
        best = best.min(f.stats.ms);
        stats = f.stats;
    }
    eprintln!("{} buildings in the data, {} drawn, {} triangles: {best:.1} ms at {W}x{H}", all.len(), stats.buildings, stats.tris);
    let mut ground = f32::MAX;
    for _ in 0..4 {
        let mut scene = render::Scene { view: View::new(cam, W as f64, H as f64, 1.0), tiles: Some(&snap), buildings: vec![], hover: 0, selected: 0, look, rise: 1.0, recycle: None, ground: None };
        ground = ground.min(render::render(&mut scene).stats.ms);
    }
    eprintln!("ground alone: {ground:.1} ms");
    assert!(all.len() > 2000);
    // a debug build is far slower; the goal (30 fps) is for the release build
    if !cfg!(debug_assertions) {
        assert!(best < 33.0, "{best} ms");
    }
}

#[test]
fn the_view_is_remembered() {
    let r = Rig::new(false);
    let s = r.app.current_saved();
    settings::save(&s);
    assert_eq!(settings::load(), s);
    assert!(settings::path().starts_with(std::env::temp_dir()));
}

/// One small check against the real services (run by hand: `cargo test --release --bin memrium_maps -- --ignored`):
/// four tiles through the downloaders and one Overpass request for the data tile at the default place, both into a
/// throw-away cache, then a second ask that must come from that cache.
#[test]
#[ignore]
fn network_smoke() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("memrium-maps-net-{}", std::process::id()));
    std::env::set_var("XDG_CACHE_HOME", &dir);
    let m = geo::to_merc(30.5234, 50.4501);
    let c = geo::tile_of(m, 16);
    let keys = [(16, c.0, c.1), (16, c.0 + 1, c.1), (16, c.0, c.1 + 1), (16, c.0 + 1, c.1 + 1)];
    let mut t = tiles::Tiles::new(tiles::Source::Osm);
    let started = Instant::now();
    t.want(&keys);
    while t.len() < keys.len() && started.elapsed() < Duration::from_secs(40) {
        std::thread::sleep(Duration::from_millis(100));
        t.collect();
    }
    eprintln!("tiles: {} in {:.1} s, error {:?}", t.len(), started.elapsed().as_secs_f32(), t.last_error);
    assert_eq!(t.len(), keys.len());
    assert!(keys.iter().all(|k| tiles::cache_path(*k).exists()));

    let k = geo::tile_of(m, buildings::DATA_ZOOM);
    let mut s = buildings::Store::new(buildings::Source::Overpass);
    let started = Instant::now();
    s.want(&[k], k);
    while s.busy() && started.elapsed() < Duration::from_secs(90) {
        std::thread::sleep(Duration::from_millis(200));
        s.collect();
    }
    let n = s.count();
    eprintln!("buildings: {n} in {:.1} s, error {:?}", started.elapsed().as_secs_f32(), s.last_error);
    assert!(n > 50, "{n} buildings");
    let tall = s.buildings().filter(|b| b.info.levels.is_some() || b.info.height_tag.is_some()).count();
    let named = s.buildings().filter(|b| !b.info.name.is_empty()).count();
    eprintln!("  with levels/height: {tall}, named: {named}");
    // the second time it comes from the disk
    let mut again = buildings::Store::new(buildings::Source::Overpass);
    again.sync = true;
    let started = Instant::now();
    again.want(&[k], k);
    assert_eq!(again.count(), n);
    eprintln!("  from the cache in {:.0} ms", started.elapsed().as_secs_f32() * 1000.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn search_results_and_the_layers_card() {
    let mut r = Rig::new(true);
    r.app.query = "Maidan".into();
    let place = |name: &str, detail: &str, kind: &str, lon: f64, lat: f64| search::Place { name: name.into(), detail: detail.into(), lon, lat, bbox: None, kind: kind.into() };
    r.app.search.state = search::State::Done(vec![
        place("Maidan Nezalezhnosti", "Khreshchatyk, Kyiv, Ukraine", "square", 30.5234, 50.4501),
        place("Maidan", "Kalush Raion, Ivano-Frankivsk Oblast, Ukraine", "village", 24.37, 49.02),
        place("Maidan Station", "Kyiv Metro, Kyiv, Ukraine", "station", 30.5245, 50.4505),
    ]);
    r.app.results_open = true;
    r.app.sidebar = true;
    r.app.section = sidebar::Section::Explore;
    r.frames(3);
    r.shot("maps-ui-dark.png");
    // a click on a result flies there and drops a pin
    let side = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).side.expect("the sidebar is open");
    let body = sidebar::body_of(&r.host, side);
    r.click([body[0] + 100.0, body[1] + 4.0 + 46.0 * 2.0 + 20.0]);
    assert!(!r.app.results_open);
    assert_eq!(r.app.pin.as_ref().map(|p| p.1.as_str()), Some("Maidan Station"));
    assert!(r.app.fly.is_some());
}

#[test]
fn turning_back_north_takes_the_short_way() {
    let mut r = Rig::new(false);
    r.app.cam.bearing = 350.0;
    r.app.north();
    let mut seen = Vec::new();
    for _ in 0..40 {
        r.app.animate(0.016);
        seen.push(r.app.cam.bearing);
    }
    // it goes up through 351, 352 ... to 360 = 0, never down through 180
    assert!(seen.iter().all(|b| b.rem_euclid(360.0) > 349.0 || b.rem_euclid(360.0) < 0.5), "{seen:?}");
    for _ in 0..200 {
        r.app.animate(0.016);
    }
    assert_eq!(r.app.cam.bearing, 0.0);
    // a step of the turn buttons over north
    r.app.cam.bearing = 10.0;
    r.app.bearing_goal = Some(10.0 - 22.5);
    for _ in 0..200 {
        r.app.animate(0.016);
    }
    assert!((r.app.cam.bearing - 347.5).abs() < 1e-6, "{}", r.app.cam.bearing);
}

/// The frame the card would show under the controls, drawn on a card of the test's own, with the controls over it.
/// None when there is no card here.
fn card_frame(r: &mut Rig) -> Option<Vec<u8>> {
    let off = match chebrium::scene::Offscreen::new(false) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("no graphics card for the test ({e}): skipped");
            return None;
        }
    };
    eprintln!("card: {}", off.name);
    let layer = r.host.scene.clone().expect("the map went to the card");
    let t = std::time::Instant::now();
    // the map is the sheet right of the sidebar: rendered at its own size, then put in its place
    let sc = r.scale;
    let (pw, ph) = ((W as f32 * sc) as usize, (H as f32 * sc) as usize);
    let d = [layer.dest[0], layer.dest[1], layer.dest[2], layer.dest[3]].map(|v| (v * sc).round() as usize);
    let bgra = off.render(&mut *layer.scene.lock().unwrap(), [d[2] as u32, d[3] as u32]).unwrap();
    eprintln!("card frame in {:.1} ms (with set-up)", t.elapsed().as_secs_f32() * 1000.0);
    // the controls (premultiplied) over the map
    let mut out = vec![0u8; pw * ph * 4];
    for i in 0..pw * ph {
        let (x, y) = (i % pw, i / pw);
        let ui = &r.buf[i * 4..i * 4 + 4];
        let a = ui[3] as f32 / 255.0;
        let inside = x >= d[0] && x < d[0] + d[2] && y >= d[1] && y < d[1] + d[3];
        for c in 0..3 {
            // BGRA -> RGBA
            let under = if inside { bgra[((y - d[1]) * d[2] + (x - d[0])) * 4 + (2 - c)] as f32 } else { layer.ground[c] * 255.0 };
            out[i * 4 + c] = (ui[2 - c] as f32 + under * (1.0 - a)).round().min(255.0) as u8;
        }
        out[i * 4 + 3] = 255;
    }
    Some(out)
}

fn save_rgba(name: &str, px: &[u8]) {
    if let Ok(dir) = std::env::var("TMP_SHOT_DIR") {
        let path = std::path::Path::new(&dir).join(name);
        let k = (px.len() / 4) as f32 / (W * H) as f32;
        let (w, h) = ((W as f32 * k.sqrt()).round() as u32, (H as f32 * k.sqrt()).round() as u32);
        image::save_buffer(&path, px, w, h, image::ColorType::Rgba8).unwrap();
        eprintln!("saved {}", path.display());
    }
}

fn card_rig(dark: bool) -> Rig {
    let mut r = Rig::new(dark);
    r.host.gpu_layer = true;
    r.app.set_3d(true);
    r.app.pitch_goal = None;
    r.app.cam.pitch = 62.0;
    r.app.cam.bearing = 340.0;
    r.app.cam.zoom = 16.2;
    r.app.zoom_goal = 16.2;
    r.app.rise = 1.0;
    // buildings come one data tile at a time; meshes two a frame
    r.frames(40);
    r
}

#[test]
fn the_card_draws_terrain_buildings_bridges_and_power_lines() {
    let mut r = card_rig(false);
    assert!(r.app.on_card);
    let lines: usize = r.app.store.tiles().map(|t| t.lines.len()).sum();
    let bridges: usize = r.app.store.tiles().map(|t| t.bridges.len()).sum();
    assert!(lines > 0 && bridges > 0, "{lines} lines, {bridges} bridges");
    assert!(r.app.stats.tris > 1000, "{:?}", r.app.stats);
    // the ground has a shape under the view
    assert!(r.app.elev > 50.0, "centre ground {}", r.app.elev);
    // a building in the middle is picked by the ray
    let picked = (0..300).flat_map(|d| [(640.0 + d as f32 * 2.0, 470.0), (640.0 - d as f32 * 2.0, 470.0), (640.0, 470.0 + d as f32)]).find(|&(x, y)| r.app.pick([x, y]) != 0);
    assert!(picked.is_some(), "a building under the middle");
    let Some(px) = card_frame(&mut r) else { return };
    save_rgba("maps-card-day.png", &px);
    // close by, and far over the hills to the horizon
    r.app.cam.zoom = 17.8;
    r.app.zoom_goal = 17.8;
    r.app.cam.pitch = 66.0;
    r.frames(8);
    if let Some(px) = card_frame(&mut r) {
        save_rgba("maps-card-day-close.png", &px);
    }
    r.app.cam.zoom = 14.6;
    r.app.zoom_goal = 14.6;
    r.app.cam.pitch = 74.0;
    r.frames(30);
    if let Some(px) = card_frame(&mut r) {
        save_rgba("maps-card-horizon.png", &px);
    }
    // something other than sky and paper: buildings and tiles
    let distinct: std::collections::HashSet<[u8; 3]> = px.chunks_exact(4).step_by(97).map(|p| [p[0] / 8, p[1] / 8, p[2] / 8]).collect();
    assert!(distinct.len() > 40, "{} colours", distinct.len());
}

#[test]
fn the_card_draws_the_night() {
    let mut r = card_rig(true);
    let Some(px) = card_frame(&mut r) else { return };
    save_rgba("maps-card-night.png", &px);
    // close and low: towers and wires
    r.app.cam.zoom = 17.6;
    r.app.zoom_goal = 17.6;
    r.app.cam.pitch = 70.0;
    r.frames(6);
    if let Some(px) = card_frame(&mut r) {
        save_rgba("maps-card-night-close.png", &px);
    }
}

#[test]
fn the_card_draws_the_flat_map_like_the_processor() {
    let mut r = Rig::new(false);
    r.frames(2);
    let cpu = r.rgba();
    r.host.gpu_layer = true;
    r.frames(3);
    assert!(r.app.on_card && !r.app.three_d);
    let Some(px) = card_frame(&mut r) else { return };
    save_rgba("maps-card-2d.png", &px);
    // the same map: most pixels within a few levels (filtering differs a little)
    let close = cpu.chunks_exact(4).zip(px.chunks_exact(4)).filter(|(a, b)| (0..3).all(|c| (a[c] as i32 - b[c] as i32).abs() <= 24)).count();
    let share = close as f64 / (W * H) as f64;
    assert!(share > 0.85, "{:.2} of the pixels agree", share);
}

#[test]
fn a_place_is_added_by_a_click_named_changed_listed_and_deleted() {
    let mut r = Rig::new(false);
    let dir = std::env::temp_dir().join(format!("memrium-maps-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("my-map.json");
    r.app.mine = mydata::Mine::load(file.clone());
    r.frames(2);
    // "P" starts adding: the next click on the map is the place
    r.app.key(Key::Char('p'), KeyMods::default(), &mut r.host);
    assert!(r.app.adding);
    r.click([400.0, 400.0]);
    assert!(!r.app.adding);
    assert_eq!(r.app.mine.places().len(), 1);
    let id = r.app.picked;
    assert_ne!(id, 0);
    let spot = r.app.mine.get(id).unwrap().clone();
    // (the click was at the window's centre, so the place is near the view's centre)
    let (clon, clat) = r.app.cam.lonlat();
    assert!((spot.lon - clon).abs() < 0.01 && (spot.lat - clat).abs() < 0.01, "{spot:?} {clon} {clat}");
    r.frames(2);
    r.shot("maps-place-card.png");
    // typing the name: the field has the focus at once
    for c in "Home".chars() {
        r.state.key(Key::Char(c), KeyMods::default());
        r.frame();
    }
    r.state.key(Key::Enter, KeyMods::default());
    r.frames(2);
    assert_eq!(r.app.mine.get(id).unwrap().name, "Home");
    // a colour and a picture on the card
    let card = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).spot.expect("the card is open");
    // (the colour row is the fourth from the top: 16 pad + 36 + 10 + 32 + 10 + 34 + 10 + 15)
    r.click([card[0] + card[2] - 16.0 - 11.0, card[1] + 16.0 + 36.0 + 10.0 + 32.0 + 10.0 + 34.0 + 10.0 + 15.0]);
    assert_eq!(r.app.mine.get(id).unwrap().colour, "pink");
    // the marker is on the map and a press on it chooses the place
    r.app.picked = 0;
    r.frames(2);
    let l = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app);
    let marker = l.markers.iter().find(|m| m.0 == id).expect("a marker").1;
    r.click([marker[0] + marker[2] / 2.0, marker[1] + 10.0]);
    assert_eq!(r.app.picked, id);
    r.shot("maps-place-marker.png");
    // the list shows it, and a press on its row flies there
    r.app.picked = 0;
    r.app.sidebar = true;
    r.app.section = sidebar::Section::Saved;
    r.frames(3);
    r.shot("maps-places-list.png");
    let side = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).side.expect("the sidebar is open");
    let body = sidebar::body_of(&r.host, side);
    r.click([body[0] + 100.0, body[1] + 46.0 + 20.0]);
    assert_eq!(r.app.picked, id);
    // it is written to its file, in the format that says its version
    r.app.mine.flush();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"version\": 1") && text.contains("\"Home\"") && text.contains("\"pink\""), "{text}");
    // Delete on the card removes it
    r.frames(2);
    let card = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).spot.unwrap();
    r.click([card[0] + card[2] - 16.0 - 30.0, card[1] + card[3] - 16.0 - 17.0]);
    assert!(r.app.mine.places().is_empty(), "{:?}", r.app.mine.places());
    assert_eq!(r.app.picked, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_pin_of_a_search_result_can_be_kept_as_a_place() {
    let mut r = Rig::new(true);
    r.app.pin = Some((r.app.cam.center, "Maidan".into()));
    r.frames(2);
    let b = overlay::Layout::new([W as f32, H as f32], &r.host, &r.app).pin_btn.expect("the pin has a button");
    r.click([b[0] + 14.0, b[1] + 12.0]);
    assert!(r.app.pin.is_none());
    assert_eq!(r.app.mine.places().len(), 1);
    assert_eq!(r.app.mine.places()[0].name, "Maidan");
    // (a named place does not ask for its name again)
    assert!(!r.app.focus_name);
    r.frames(2);
    r.shot("maps-place-card-dark.png");
}

/// Our own map, from the vector tiles on the disk (read once with `style::tests::kyiv_in_both_looks`), with the names:
/// the middle of Kyiv in both looks. `TMP_SCALE=2.5` for a sharp screen.
#[test]
#[ignore]
fn the_own_vector_map_with_names_in_both_looks() {
    let real = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap().join(".cache");
    for (dark, zoom) in [(false, 16.3), (true, 16.3), (false, 14.2), (false, 17.6)] {
        let mut r = Rig::new(dark);
        std::env::set_var("XDG_CACHE_HOME", &real);
        r.app.tiles = tiles::Tiles::new(tiles::Source::Vector);
        r.app.tiles.sync = true;
        r.app.cam = camera::Camera::new(30.5234, 50.4501, zoom);
        r.app.zoom_goal = zoom;
        // (the frame the rig drew before is kept for a view that has not changed: this one has other tiles)
        r.app.tiles.version = 1000;
        r.app.map_mode = 0;
        r.frames(3);
        let (cx, cy) = geo::tile_of(geo::to_merc(30.5234, 50.4501), 16);
        eprintln!("cam {:?} zoom {} goal {}; direct load of (16,{cx},{cy}): {:?}", r.app.cam.lonlat(), r.app.cam.zoom, r.app.zoom_goal, tiles::load_for_test(tiles::Source::Vector, (16, cx, cy)).map(|t| t.side));
        eprintln!("tiles in memory: {}, last error: {:?}, cache {:?}", r.app.tiles.len(), r.app.tiles.last_error, crate::net::cache_root());
        r.shot(&format!("maps-vector-{}-z{}.png", if dark { "dark" } else { "light" }, zoom as u32));
    }
}

/// The flat map drawn from vector data by the card at several zooms and a turn (needs the card and the real cache).
#[test]
#[ignore]
fn the_card_draws_the_vector_map_sharp_at_any_zoom_and_turn() {
    let real = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap().join(".cache");
    for (dark, zoom, bearing) in [(false, 16.3, 0.0), (true, 16.3, 0.0), (false, 18.4, 25.0), (false, 12.7, 0.0), (false, 19.6, 0.0), (false, 14.6, 0.0), (true, 14.6, 0.0)] {
        let mut r = Rig::new(dark);
        std::env::set_var("XDG_CACHE_HOME", &real);
        r.host.gpu_layer = true;
        r.app.terrain_on = true;
        r.app.terrain = terrain::Terrain::new(terrain::Source::Terrarium);
        r.app.tiles = tiles::Tiles::new(tiles::Source::Vector);
        r.app.cam = camera::Camera::new(30.5234, 50.4501, zoom);
        r.app.cam.bearing = bearing;
        r.app.zoom_goal = zoom;
        r.app.map_mode = 0;
        for _ in 0..80 {
            r.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(100));
            if r.app.terrain.loading() {
                continue;
            }
            if vmesh::get((zoom.floor().min(14.0) as u8, geo::tile_of(geo::to_merc(30.5234, 50.4501), zoom.floor().min(14.0) as u8).0, geo::tile_of(geo::to_merc(30.5234, 50.4501), zoom.floor().min(14.0) as u8).1)).is_some() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        r.frames(3);
        eprintln!("hills: {} shade meshes, {} with triangles, terrain tiles {}", r.app.shade.len(), r.app.shade.values().filter(|(_, m)| !m.is_empty()).count(), r.app.terrain.heights().is_flat());
        let Some(px) = card_frame(&mut r) else { return };
        save_rgba(&format!("maps-gpuvec-{}-z{}-b{}.png", if dark { "dark" } else { "light" }, zoom, bearing as u32), &px);
    }
}

/// The sidebar with a real route on the card (needs the card and the real cache of roads and vector tiles).
#[test]
#[ignore]
fn the_sidebar_shows_a_route_in_both_looks() {
    let real = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap().join(".cache");
    for (dark, glass, section) in [(false, false, sidebar::Section::Directions), (true, false, sidebar::Section::Directions), (false, true, sidebar::Section::Explore), (true, false, sidebar::Section::Layers)] {
        let mut r = Rig::new(dark);
        std::env::set_var("XDG_CACHE_HOME", &real);
        r.host.gpu_layer = true;
        r.app.tiles = tiles::Tiles::new(tiles::Source::Vector);
        r.app.cam = camera::Camera::new(30.54, 50.4425, 14.9);
        r.app.zoom_goal = 14.9;
        r.app.map_mode = 0;
        r.app.glass_side = glass;
        r.app.sidebar = true;
        r.app.section = section;
        r.app.dir.set(0, directions::Point { lon: 30.5234, lat: 50.4501, name: "Maidan Nezalezhnosti".into() });
        r.app.dir.set(1, directions::Point { lon: 30.5586, lat: 50.4346, name: "Kyiv Pechersk Lavra".into() });
        for _ in 0..120 {
            r.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(100));
            if !r.app.dir.busy() && vmesh::get((14, 9, 5)).is_some() || (!r.app.dir.busy() && r.app.dir.line.is_some()) {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(600));
        r.frames(3);
        let Some(px) = card_frame(&mut r) else { return };
        save_rgba(&format!("maps-sidebar-{}-{}{}.png", if dark { "dark" } else { "light" }, format!("{section:?}").to_lowercase(), if glass { "-glass" } else { "" }), &px);
    }
}

/// The phone's satellites are faked (they put it in the sea) while its Wi-Fi says Kyiv: the map shows the Wi-Fi place
/// and says why beside the locate button. Light and dark; `TMP_SCALE=2.5` for a sharp picture.
#[test]
fn faked_satellites_are_refused_and_said() {
    for dark in [false, true] {
        let mut r = Rig::new(dark);
        let dir = std::env::temp_dir().join(format!("memrium-maps-spoof-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("run/memrium-link")).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", dir.join("run"));
        std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        let (lon, lat) = r.app.cam.lonlat();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let file = format!(
            r#"{{"lat":46.0,"lon":31.5,"acc":6.0,"at":{now},"received":{now},"gnss":{{"lat":46.0,"lon":31.5,"acc":6.0,"at":{now}}},"network":{{"lat":{lat},"lon":{lon},"acc":60.0,"at":{now}}},"sky":{{"seen":20,"used":10,"cn0":38.0,"spread":4.0}},"skew":0.2}}"#
        );
        std::fs::write(dir.join("run/memrium-link/location.json"), file).unwrap();
        r.app.loc = crate::location::Locator::default();
        r.app.show_me = true;
        r.frames(2);
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(100));
            r.frames(1);
            if r.app.loc.fix().is_some_and(|f| f.source == crate::location::Source::Network) {
                break;
            }
        }
        r.frames(3);
        let f = r.app.loc.fix().expect("a position");
        assert_eq!(f.source, crate::location::Source::Network);
        assert!(matches!(r.app.loc.alarm(), crate::guard::Alarm::Spoofed(crate::guard::Sign::Disagrees)));
        r.shot(&format!("maps-spoofed-{}.png", if dark { "dark" } else { "light" }));
        r.app.show_me = false;
        r.frames(1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
