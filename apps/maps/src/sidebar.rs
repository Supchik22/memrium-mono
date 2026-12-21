//! The sidebar: a floating panel at the left (plain by default, glass when the setting asks) that holds the search, and
//! four sections like the ones of a web map - Explore (search and what is near), Directions (a start, a destination,
//! the way), Saved (the person's own places) and Layers (what the map shows, and the app's own settings).

use crate::directions::{self, Point, Status};
use crate::overlay::{kind_name, panel, spinner, ROW_H};
use crate::route::Profile;
use crate::{geo, places, search, Maps};
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::layout::{self, column, custom, label, row, toggle, Node};
use chebrium::theme::Decor;
use chebrium::ui::{inside, Cursor, Ui};
use chebrium::widgets::{self, round_button, Round};

pub const SIDE_W: f32 = 340.0;
const K_NAV: u64 = 0x4d41_5200;
const K_RES: u64 = 0x4d41_5300;
const K_STEP: u64 = 0x4d41_5400;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Explore,
    Directions,
    Saved,
    Layers,
}

impl Section {
    const ALL: [Section; 4] = [Section::Explore, Section::Directions, Section::Saved, Section::Layers];

    fn icon(self) -> &'static str {
        match self {
            Section::Explore => "search",
            Section::Directions => "spline",
            Section::Saved => "star",
            Section::Layers => "layers",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Section::Explore => "Explore",
            Section::Directions => "Directions",
            Section::Saved => "Saved",
            Section::Layers => "Layers & settings",
        }
    }
}

/// The panel's rectangle when it is open (a narrow window keeps it closed).
pub fn rect(m: &Maps, size: [f32; 2]) -> Option<[f32; 4]> {
    (m.sidebar && size[0] >= 560.0).then(|| [8.0, 8.0, SIDE_W - 16.0, size[1] - 16.0])
}

/// The paper of the plain sidebar.
fn paper(ui: &Ui<'_>) -> [f32; 3] {
    if ui.dark {
        [0.105, 0.115, 0.135]
    } else {
        [0.975, 0.975, 0.98]
    }
}

fn background(ui: &mut Ui<'_>, m: &Maps, r: [f32; 4]) {
    if m.glass_side {
        crate::overlay::glass_panel(ui, r, 18.0);
    } else {
        let p = paper(ui);
        let ink = ui.ink;
        ui.fill(r, 18.0, p, 0.98);
        ui.ring(r, 18.0, 1.0, ink, if ui.dark { 0.10 } else { 0.08 });
    }
}

/// Where the search field is, and the top of what lies under the window buttons.
fn head(host: &Host, r: [f32; 4]) -> f32 {
    if host.appearance.decor == Decor::Mac {
        r[1] + 52.0
    } else {
        r[1] + 12.0
    }
}

/// The room under the search field and the four rows, where the section's own page is.
pub fn body_of(host: &Host, r: [f32; 4]) -> [f32; 4] {
    let nav_top = head(host, r);
    let body_top = nav_top + Section::ALL.len() as f32 * 38.0 + 6.0;
    [r[0] + 8.0, body_top + 8.0, r[2] - 16.0, r[1] + r[3] - body_top - 16.0]
}

pub fn draw(ui: &mut Ui<'_>, host: &mut Host, m: &mut Maps, l: &crate::overlay::Layout) {
    let (ink, accent) = (ui.ink, ui.accent);
    // the button that closes it, or opens it again
    let b = l.side_btn;
    if l.side.is_none() {
        panel(ui, b, 11.0);
    }
    if round_button(ui, b[0] + b[2] / 2.0, b[1] + b[3] / 2.0, "panel-left", Round::ink(30.0).glyph(16.0).on(l.side.is_some())) {
        m.sidebar = !m.sidebar;
    }
    let Some(r) = l.side else { return };
    background(ui, m, r);

    // ---- the sections
    let nav_top = head(host, r);
    let body = body_of(host, r);
    for (i, sec) in Section::ALL.iter().enumerate() {
        let row_r = [r[0] + 8.0, nav_top + i as f32 * 38.0, r[2] - 16.0, 36.0];
        let on = m.section == *sec;
        let hot = ui.hit(row_r);
        widgets::list_row(ui, row_r, 10.0, K_NAV + i as u64, hot, on);
        ui.glyph(row_r[0] + 22.0, row_r[1] + 18.0, 16.0, sec.icon(), accent, if on { 1.0 } else { 0.85 });
        ui.text(row_r[0] + 42.0, row_r[1] + 23.0, sec.name(), 13.5, on, ink, if on { 0.97 } else { 0.8 }, Align::Left);
        if *sec == Section::Saved && !m.mine.places().is_empty() {
            ui.text_raw(row_r[0] + row_r[2] - 14.0, row_r[1] + 23.0, &m.mine.places().len().to_string(), 11.5, false, ink, 0.45, Align::Right);
        }
        if hot {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                m.section = *sec;
                if *sec == Section::Saved {
                    m.places_scroll = 0.0;
                }
            }
        }
    }
    ui.fill([r[0] + 16.0, body[1] - 8.0, r[2] - 32.0, 1.0], 0.5, ink, 0.10);
    match m.section {
        Section::Explore => explore(ui, m, body),
        Section::Directions => directions(ui, m, body),
        Section::Saved => places::draw_list_in(ui, m, body),
        Section::Layers => layers(ui, m, body),
    }
}

/// A line of results: a picture, the name, what it is and where; a button that makes it the destination.
fn result_row(ui: &mut Ui<'_>, row_r: [f32; 4], i: usize, p: &search::Place, with_route: bool) -> (bool, bool) {
    let (ink, accent) = (ui.ink, ui.accent);
    let hot = ui.hit(row_r);
    widgets::list_row(ui, row_r, 11.0, K_RES + i as u64, hot, false);
    ui.fill([row_r[0] + 8.0, row_r[1] + 9.0, 28.0, 28.0], 14.0, accent, 0.16);
    ui.glyph(row_r[0] + 22.0, row_r[1] + 23.0, 15.0, "map-pin", accent, 0.95);
    let room = row_r[2] - 60.0 - if with_route { 30.0 } else { 0.0 };
    let name = widgets::fit(ui, &p.name, 13.0, true, room);
    ui.text_raw(row_r[0] + 46.0, row_r[1] + 20.0, &name, 13.0, true, ink, 0.95, Align::Left);
    let detail = if p.kind.is_empty() { p.detail.clone() } else { format!("{} · {}", kind_name(&p.kind), p.detail) };
    let detail = widgets::fit(ui, &detail, 11.0, false, room);
    ui.text_raw(row_r[0] + 46.0, row_r[1] + 36.0, &detail, 11.0, false, ink, 0.55, Align::Left);
    let mut route = false;
    if with_route && round_button(ui, row_r[0] + row_r[2] - 22.0, row_r[1] + row_r[3] / 2.0, "spline", Round::ink(26.0).glyph(14.0)) {
        route = true;
    }
    let pick = hot && ui.click && !route && !(with_route && inside(ui.mouse, [row_r[0] + row_r[2] - 38.0, row_r[1], 38.0, row_r[3]]));
    if hot {
        ui.want_cursor(Cursor::Pointer);
    }
    (pick, route)
}

fn list_of(ui: &mut Ui<'_>, state: &search::State, body: [f32; 4], first: f32) -> Option<Vec<search::Place>> {
    let (ink, _) = (ui.ink, ui.accent);
    match state {
        search::State::Busy(q) => {
            spinner(ui, body[0] + 24.0, first + ROW_H / 2.0, 7.0, 0.8);
            let line = widgets::fit(ui, &chebrium::i18n::trf("Searching for “{}”…", &[q.clone()]), 13.0, false, body[2] - 60.0);
            ui.text_raw(body[0] + 42.0, first + ROW_H / 2.0 + 4.5, &line, 13.0, false, ink, 0.7, Align::Left);
            None
        }
        search::State::Failed(e) => {
            let e = widgets::fit(ui, e, 12.0, false, body[2] - 50.0);
            ui.glyph(body[0] + 24.0, first + ROW_H / 2.0, 15.0, "triangle-alert", ink, 0.6);
            ui.text_raw(body[0] + 42.0, first + ROW_H / 2.0 + 4.5, &e, 12.0, false, ink, 0.75, Align::Left);
            None
        }
        search::State::Done(places) if places.is_empty() => {
            ui.text(body[0] + 14.0, first + ROW_H / 2.0 + 4.5, "No places found", 13.0, false, ink, 0.7, Align::Left);
            None
        }
        search::State::Done(places) => Some(places.clone()),
        search::State::Idle => None,
    }
}

const CHIPS: [(&str, &str, &str); 6] = [
    ("Cafes", "cafe", "palette"),
    ("Pharmacies", "pharmacy", "plus"),
    ("Parks", "park", "leaf"),
    ("Shops", "supermarket", "package"),
    ("Hotels", "hotel", "house"),
    ("Fuel", "fuel", "zap"),
];

fn explore(ui: &mut Ui<'_>, m: &mut Maps, body: [f32; 4]) {
    let (ink, accent) = (ui.ink, ui.accent);
    let first = body[1] + 4.0;
    if matches!(m.search.state, search::State::Idle) {
        ui.text(body[0] + 12.0, body[1] + 18.0, "Search near the middle of the map", 12.5, true, ink, 0.55, Align::Left);
        // quick searches, limited to what the screen shows
        let mut x = body[0] + 8.0;
        let mut y = body[1] + 32.0;
        for (label, query, icon) in CHIPS {
            let text = chebrium::i18n::tr(label).into_owned();
            let w = ui.measure_raw(&text, 12.5, false) + 40.0;
            if x + w > body[0] + body[2] - 4.0 {
                x = body[0] + 8.0;
                y += 38.0;
            }
            let c = [x, y, w, 30.0];
            let hot = ui.hit(c);
            ui.fill(c, 10.0, ink, if hot { 0.11 } else { 0.065 });
            ui.glyph(c[0] + 16.0, c[1] + 15.0, 14.0, icon, accent, 0.95);
            ui.text_raw(c[0] + 30.0, c[1] + 19.5, &text, 12.5, false, ink, 0.88, Align::Left);
            if hot {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    m.query = text.clone();
                    let v = crate::camera::View::new(m.cam, m.size[0] as f64, m.size[1] as f64, 1.0);
                    let area = [(0.0, 0.0), (m.size[0] as f64, m.size[1] as f64)].map(|(sx, sy)| v.screen_to_merc(sx, sy).map(|p| geo::to_lonlat(p)));
                    let area = match (area[0], area[1]) {
                        (Some(a), Some(b)) => Some([a.0.min(b.0), a.1.max(b.1), a.0.max(b.0), a.1.min(b.1)]),
                        _ => None,
                    };
                    m.search.ask_in(query, area);
                    m.results_open = true;
                }
            }
            x += w + 8.0;
        }
        return;
    }
    let state = std::mem::replace(&mut m.search.state, search::State::Idle);
    let list = list_of(ui, &state, body, first);
    let mut pick = None;
    let mut route_to = None;
    if let Some(places) = &list {
        for (i, p) in places.iter().enumerate() {
            let row_r = [body[0] + 2.0, first + i as f32 * ROW_H, body[2] - 4.0, ROW_H];
            if row_r[1] + row_r[3] > body[1] + body[3] {
                break;
            }
            let (pk, rt) = result_row(ui, row_r, i, p, true);
            if pk {
                pick = Some(p.clone());
            }
            if rt {
                route_to = Some(p.clone());
            }
        }
    }
    m.search.state = state;
    if let Some(p) = pick {
        m.choose_place(&p);
    }
    if let Some(p) = route_to {
        m.dir.set(1, Point { lon: p.lon, lat: p.lat, name: p.name.clone() });
        m.section = Section::Directions;
    }
}

/// The step's words and its length, one row.
fn step_row(ui: &mut Ui<'_>, row_r: [f32; 4], i: usize, icon: &str, text: &str, dist: &str) -> bool {
    let (ink, accent) = (ui.ink, ui.accent);
    let hot = ui.hit(row_r);
    widgets::list_row(ui, row_r, 10.0, K_STEP + i as u64, hot, false);
    ui.fill([row_r[0] + 6.0, row_r[1] + 7.0, 26.0, 26.0], 13.0, accent, 0.15);
    ui.glyph(row_r[0] + 19.0, row_r[1] + 20.0, 14.0, icon, accent, 1.0);
    let t = widgets::fit(ui, text, 12.5, false, row_r[2] - 92.0);
    ui.text_raw(row_r[0] + 42.0, row_r[1] + 24.5, &t, 12.5, false, ink, 0.9, Align::Left);
    ui.text_raw(row_r[0] + row_r[2] - 10.0, row_r[1] + 24.5, dist, 11.5, false, ink, 0.5, Align::Right);
    if hot {
        ui.want_cursor(Cursor::Pointer);
    }
    hot && ui.click
}

fn directions(ui: &mut Ui<'_>, m: &mut Maps, body: [f32; 4]) {
    let (ink, accent) = (ui.ink, ui.accent);
    // ---- the two fields
    for which in 0..2u8 {
        let y = body[1] + 2.0 + which as f32 * 42.0;
        let badge = [body[0] + 8.0, y + 4.0, 26.0, 26.0];
        ui.fill(badge, 13.0, if which == 0 { accent } else { [0.9, 0.3, 0.28] }, 1.0);
        ui.text(badge[0] + 13.0, badge[1] + 18.0, if which == 0 { "A" } else { "B" }, 12.5, true, [1.0; 3], 1.0, Align::Center);
        let pill = [body[0] + 42.0, y, body[2] - 42.0 - 40.0, 34.0];
        ui.fill(pill, 11.0, ink, 0.07);
        let key = if which == 0 { "dir-from" } else { "dir-to" };
        let mut text = m.dir.texts[which as usize].clone();
        let f = [pill[0] + 6.0, pill[1] + 3.0, pill[2] - 12.0, pill[3] - 6.0];
        let before = text.clone();
        ui.text_field_bare(f, key, &mut text);
        if text != before {
            // (what was typed is not a place yet)
            if which == 0 {
                m.dir.from = None;
            } else {
                m.dir.to = None;
            }
            m.dir.texts[which as usize] = text.clone();
        }
        if text.is_empty() && ui.edit_text(key).is_none() {
            ui.text(f[0] + 9.0, f[1] + f[3] / 2.0 + 4.5, if which == 0 { "Start" } else { "Destination" }, 12.5, false, ink, 0.45, Align::Left);
            // "my location" as the start, only when the person turned the switch on and there is a position
            if which == 0 && m.show_me {
                if let Some(fix) = m.loc.fix() {
                    let chip = [pill[0] + pill[2] - 104.0, pill[1] + 5.0, 98.0, 24.0];
                    ui.fill(chip, 8.0, accent, 0.14);
                    ui.glyph(chip[0] + 13.0, chip[1] + 12.0, 12.0, "locate-fixed", accent, 1.0);
                    ui.text(chip[0] + 24.0, chip[1] + 16.5, "My location", 11.5, true, accent, 1.0, Align::Left);
                    if ui.hit(chip) {
                        ui.want_cursor(Cursor::Pointer);
                        if ui.click {
                            m.dir.set(0, directions::Point { lon: fix.lon, lat: fix.lat, name: "My location".into() });
                        }
                    }
                }
            }
        }
        let on_map = m.dir.picking == Some(which);
        if round_button(ui, body[0] + body[2] - 20.0, y + 17.0, "crosshair", Round::ink(30.0).glyph(15.0).on(on_map)) {
            m.dir.picking = if on_map { None } else { Some(which) };
        }
    }
    // ---- the way of travelling, swap, clear
    let y = body[1] + 92.0;
    let mut sel = match m.dir.profile {
        Profile::Foot => 0,
        Profile::Bike => 1,
        Profile::Car => 2,
    };
    if ui.segmented([body[0] + 8.0, y, body[2] - 8.0 - 76.0, 30.0], &["Walk", "Bike", "Car"], &mut sel) {
        m.dir.set_profile([Profile::Foot, Profile::Bike, Profile::Car][sel]);
    }
    if round_button(ui, body[0] + body[2] - 54.0, y + 15.0, "arrow-up-down", Round::ink(30.0).glyph(15.0).enabled(m.dir.from.is_some() || m.dir.to.is_some())) {
        m.dir.swap();
    }
    if round_button(ui, body[0] + body[2] - 20.0, y + 15.0, "x", Round::ink(30.0).glyph(14.0)) {
        m.dir.clear();
        ui.end_edit();
    }
    let below = [body[0], y + 42.0, body[2], body[1] + body[3] - y - 42.0];
    ui.fill([below[0] + 8.0, below[1] - 4.0, below[2] - 16.0, 1.0], 0.5, ink, 0.08);

    // ---- what the search of a field found
    if let Some(which) = m.dir.asked {
        let state = std::mem::replace(&mut m.dir.search.state, search::State::Idle);
        if !matches!(state, search::State::Idle) {
            let first = below[1] + 4.0;
            let list = list_of(ui, &state, below, first);
            let mut pick = None;
            if let Some(places) = &list {
                for (i, p) in places.iter().enumerate() {
                    let row_r = [below[0] + 2.0, first + i as f32 * ROW_H, below[2] - 4.0, ROW_H];
                    if row_r[1] + row_r[3] > below[1] + below[3] {
                        break;
                    }
                    if result_row(ui, row_r, i, p, false).0 {
                        pick = Some(p.clone());
                    }
                }
            }
            m.dir.search.state = state;
            if let Some(p) = pick {
                m.dir.set(which, Point { lon: p.lon, lat: p.lat, name: p.name });
            }
            return;
        }
        m.dir.search.state = state;
    }

    // ---- the route
    match &m.dir.status {
        Status::Idle => {
            let hint = if m.dir.picking.is_some() { "Click the map to choose the place" } else { "Type a start and a destination and press Enter, or choose them on the map with the crosshair" };
            let t = chebrium::i18n::tr(hint).into_owned();
            let lines = wrap(ui, &t, 12.5, below[2] - 24.0);
            for (i, line) in lines.iter().enumerate() {
                ui.text_raw(below[0] + 12.0, below[1] + 22.0 + i as f32 * 18.0, line, 12.5, false, ink, 0.55, Align::Left);
            }
        }
        Status::Busy => {
            spinner(ui, below[0] + 24.0, below[1] + 28.0, 7.0, 0.8);
            ui.text(below[0] + 42.0, below[1] + 33.0, "Finding the way…", 13.0, false, ink, 0.7, Align::Left);
        }
        Status::Failed(e) => {
            let lines = wrap(ui, e, 12.5, below[2] - 56.0);
            ui.glyph(below[0] + 24.0, below[1] + 26.0, 16.0, "triangle-alert", ink, 0.6);
            for (i, line) in lines.iter().enumerate() {
                ui.text_raw(below[0] + 44.0, below[1] + 30.0 + i as f32 * 17.0, line, 12.5, false, ink, 0.75, Align::Left);
            }
        }
        Status::Done(route) => {
            let route = route.clone();
            ui.text_raw(below[0] + 12.0, below[1] + 32.0, &directions::duration(route.secs), 22.0, true, accent, 1.0, Align::Left);
            let tw = ui.measure_raw(&directions::duration(route.secs), 22.0, true);
            ui.text_raw(below[0] + 22.0 + tw, below[1] + 32.0, &directions::distance(route.dist_m), 13.0, false, ink, 0.6, Align::Left);
            let mut top = below[1] + 46.0;
            if route.off_start_m > 150.0 || route.off_end_m > 150.0 {
                let t = chebrium::i18n::tr("Some of the way is off the roads: a straight line").into_owned();
                let t = widgets::fit(ui, &t, 11.0, false, below[2] - 24.0);
                ui.text_raw(below[0] + 12.0, top + 8.0, &t, 11.0, false, ink, 0.5, Align::Left);
                top += 20.0;
            }
            let list = [below[0], top, below[2], below[1] + below[3] - top];
            let step_h = 40.0;
            let content = route.steps.len() as f32 * step_h;
            let area = widgets::scroll_area(ui, list, content, &mut m.dir.scroll);
            let mut fly = None;
            for (i, s) in route.steps.iter().enumerate() {
                let (icon, text) = directions::words(s.turn, &s.name);
                let y = area.y(i as f32 * step_h);
                if y + step_h < list[1] || y > list[1] + list[3] {
                    continue;
                }
                let dist = if s.turn == crate::route::Turn::Arrive { String::new() } else { directions::distance(s.dist_m) };
                if step_row(ui, [list[0] + 2.0, y, list[2] - 4.0 - widgets::BAR_ZONE, step_h], i, icon, &text, &dist) {
                    fly = Some(s.at);
                }
            }
            area.end(ui);
            if let Some(at) = fly {
                m.view.fly_to(at[0], at[1], m.cam.zoom.max(16.5));
            }
        }
    }
}

struct Settings {
    tiles: bool,
    buildings: bool,
    mode: usize,
    terrain: bool,
    power: bool,
    bridges: bool,
    glass: bool,
    me: bool,
    erase: bool,
}

fn setting<'a>(icon: &'a str, text: &'a str, at: impl Fn(&mut Settings) -> &mut bool + 'a, accent: [f32; 3]) -> Node<'a, Settings> {
    row(vec![custom(22.0, 22.0, move |ui, r, _: &mut Settings| ui.glyph(r[0] + 11.0, r[1] + 11.0, 16.0, icon, accent, 0.9)).width(22.0), label(text).fill(), toggle(at)]).gap(10.0).height(40.0)
}

fn layers(ui: &mut Ui<'_>, m: &mut Maps, body: [f32; 4]) {
    let accent = ui.accent;
    let me_note = if m.show_me { crate::location::describe(&m.loc.status(), m.loc.fix().as_ref(), m.loc.alarm(), m.loc.held()) } else { "Off. Nothing is asked of the system.".to_string() };
    let mut st = Settings { tiles: m.tiles_on, buildings: m.buildings_on, mode: m.map_mode as usize, terrain: m.terrain_on, power: m.power_on, bridges: m.bridges_on, glass: m.glass_side, me: m.show_me, erase: false };
    let mut page = column(vec![
        layout::section("Map layers").height(30.0),
        setting("image", "Map tiles", |s: &mut Settings| &mut s.tiles, accent),
        setting("cuboid", "3D buildings", |s: &mut Settings| &mut s.buildings, accent),
        setting("mountain", "Terrain and hills", |s: &mut Settings| &mut s.terrain, accent),
        setting("zap", "Power lines", |s: &mut Settings| &mut s.power, accent),
        setting("spline", "Bridges", |s: &mut Settings| &mut s.bridges, accent),
        row(vec![custom(22.0, 22.0, move |ui, r, _: &mut Settings| ui.glyph(r[0] + 11.0, r[1] + 11.0, 16.0, "moon", accent, 0.9)).width(22.0), label("Map look").fill(), custom(170.0, 30.0, |ui, r, s: &mut Settings| {
            ui.segmented(r, &["Auto", "Light", "Dark"], &mut s.mode);
        })
        .width(170.0)])
        .gap(10.0)
        .height(40.0),
        layout::section("Location").height(34.0),
        setting("locate-fixed", "Show my location", |s: &mut Settings| &mut s.me, accent),
        layout::note(me_note),
        layout::button("Erase last position", |s: &mut Settings| s.erase = true),
        layout::section("Look of the app").height(34.0),
        setting("sparkles", "Glass sidebar", |s: &mut Settings| &mut s.glass, accent),
    ])
    .gap(0.0)
    .pad(0.0);
    page.show(ui, body[0] + 10.0, body[1], body[2] - 20.0, &mut st);
    (m.tiles_on, m.buildings_on, m.map_mode, m.terrain_on, m.power_on, m.bridges_on, m.glass_side, m.show_me) = (st.tiles, st.buildings, st.mode as u8, st.terrain, st.power, st.bridges, st.glass, st.me);
    if st.erase {
        m.loc.erase();
    }
}

/// `text` cut into lines no wider than `width`, at the spaces.
fn wrap(ui: &mut Ui<'_>, text: &str, size: f32, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && ui.measure_raw(&trial, size, false) > width {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = trial;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The start and the destination on the map: lettered round markers.
pub fn markers(ui: &mut Ui<'_>, m: &Maps, side: Option<[f32; 4]>) {
    let v = crate::camera::View::new(m.cam, m.size[0] as f64, m.size[1] as f64, 1.0).at(m.ox as f64);
    for (p, letter, colour) in [(&m.dir.from, "A", ui.accent), (&m.dir.to, "B", [0.9, 0.3, 0.28])] {
        let Some(p) = p else { continue };
        let Some(s) = v.merc_to_screen(geo::to_merc(p.lon, p.lat), 0.0) else { continue };
        let (x, y) = (s.x as f32, s.y as f32);
        if side.is_some_and(|r| inside([x, y], r)) {
            continue;
        }
        ui.fill([x - 5.0, y - 2.5, 10.0, 5.0], 2.5, [0.0; 3], 0.25);
        ui.fill([x - 14.0, y - 38.0, 28.0, 28.0], 14.0, [1.0; 3], 0.96);
        ui.fill([x - 11.5, y - 35.5, 23.0, 23.0], 11.5, colour, 1.0);
        ui.text(x, y - 18.5, letter, 12.5, true, [1.0; 3], 1.0, Align::Center);
        ui.fill([x - 1.5, y - 10.0, 3.0, 9.0], 1.5, [1.0; 3], 0.95);
    }
}

/// The search pill of the toolbar: the field, its button that clears it. A search shows its results in the sidebar.
pub fn search_field(ui: &mut Ui<'_>, host: &mut Host, m: &mut Maps, s: [f32; 4]) {
    let _ = host;
    let ink = ui.ink;
    crate::overlay::panel(ui, s, 11.0);
    ui.glyph(s[0] + 18.0, s[1] + s[3] / 2.0, 15.0, "search", ink, 0.6);
    let field = [s[0] + 32.0, s[1] + 3.0, s[2] - 32.0 - if m.query.is_empty() { 8.0 } else { 34.0 }, s[3] - 6.0];
    if m.focus_search {
        m.focus_search = false;
        m.section = Section::Explore;
        m.sidebar = true;
        ui.begin_edit("search", &m.query.clone());
    }
    let mut q = m.query.clone();
    ui.text_field_bare(field, "search", &mut q);
    m.query = q;
    let editing = ui.edit_text("search").is_some();
    let dir_editing = [ui.edit_text("dir-from").is_some(), ui.edit_text("dir-to").is_some()];
    m.search_editing = editing || dir_editing[0] || dir_editing[1];
    if m.query.is_empty() && !editing {
        ui.text(field[0] + 9.0, field[1] + field[3] / 2.0 + 4.5, "Search places", 12.5, false, ink, 0.45, Align::Left);
    }
    if m.enter_pressed {
        if editing {
            m.search.ask(&m.query);
            m.results_open = true;
            m.section = Section::Explore;
            m.sidebar = true;
        } else if let Some(i) = dir_editing.iter().position(|e| *e) {
            let text = m.dir.texts[i].clone();
            m.dir.asked = Some(i as u8);
            m.dir.search.ask(&text);
        }
    }
    if !m.query.is_empty() && round_button(ui, s[0] + s[2] - 18.0, s[1] + s[3] / 2.0, "x", Round::ink(24.0).glyph(13.0)) {
        m.query.clear();
        m.results_open = false;
        m.search.state = search::State::Idle;
        ui.end_edit();
    }
}
