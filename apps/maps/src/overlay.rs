//! The glass that floats over the map: the search pill and its results, the 2D/3D switch and the layers card at
//! the top, zoom / compass / turn buttons at the right, the scale and the attribution at the bottom, and the card
//! of the building under the pointer (or picked).

use crate::camera::View;
use crate::{geo, places, search, Maps, BAR_H};
use chebrium::app::Host;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::layout::{self, column, custom, label, row, toggle, Node};
use chebrium::picture::Pic;
use chebrium::theme::Decor;
use chebrium::ui::{inside, Cursor, Ui};
use chebrium::widgets::{self, round_button, Round};
use std::sync::Arc;

const K_MODE: u64 = 0x4d41_5000;
const K_ROW: u64 = 0x4d41_5100;
pub const PAD: f32 = 14.0;
const ROW_H: f32 = 46.0;

/// Where the controls are this frame.
pub struct Layout {
    pub lights: Option<[f32; 4]>,
    pub search: [f32; 4],
    pub results: Option<[f32; 4]>,
    pub mode: [f32; 4],
    pub layers_btn: [f32; 4],
    pub layers_card: [f32; 4],
    pub places_btn: [f32; 4],
    /// the list of saved places, and the card of the chosen one
    pub list: Option<[f32; 4]>,
    pub spot: Option<[f32; 4]>,
    /// the markers of saved places on the map, and the save button of the pin
    pub markers: Vec<(u64, [f32; 4])>,
    pub pin_btn: Option<[f32; 4]>,
    pub zoom: [f32; 4],
    pub compass: [f32; 4],
    pub turn: Option<[f32; 4]>,
    pub scale: [f32; 4],
    pub attrib: [f32; 4],
    pub info: Option<[f32; 4]>,
}

fn results_len(m: &Maps) -> usize {
    match &m.search.state {
        search::State::Done(p) if !p.is_empty() => p.len(),
        search::State::Idle => 0,
        _ => 1,
    }
}

/// How many switches the layers card holds (see `Layers`).
const LAYER_ROWS: usize = 6;

/// The switches of the layers card, as the page edits them.
struct Layers {
    tiles: bool,
    buildings: bool,
    dark: bool,
    terrain: bool,
    power: bool,
    bridges: bool,
}

/// One line of the layers card: its picture, its name, its switch.
fn layer_row<'a>(icon: &'a str, text: &'a str, at: impl Fn(&mut Layers) -> &mut bool + 'a, accent: [f32; 3]) -> Node<'a, Layers> {
    row(vec![custom(22.0, 22.0, move |ui, r, _: &mut Layers| ui.glyph(r[0] + 11.0, r[1] + 11.0, 16.0, icon, accent, 0.9)).width(22.0), label(text).fill(), toggle(at)]).gap(10.0).height(40.0)
}

impl Layout {
    pub fn new(size: [f32; 2], host: &Host, m: &Maps) -> Layout {
        let [w, h] = size;
        let room = chrome::button_room(host);
        let mac = host.appearance.decor == Decor::Mac;
        let lights = if mac { Some([8.0, 10.0, 78.0, 32.0]) } else if room[1] > 0.0 { Some([w - room[1] + 2.0, 8.0, room[1] - 10.0, 36.0]) } else { None };
        // the top right: layers button and the 2D / 3D switch, clear of window buttons on that side
        let right = w - PAD - room[1];
        let mode = [right - 92.0, 10.0, 92.0, 32.0];
        let layers_btn = [mode[0] - 10.0 - 32.0, 10.0, 32.0, 32.0];
        let places_btn = [layers_btn[0] - 10.0 - 32.0, 10.0, 32.0, 32.0];
        let left = if mac { 96.0 } else { PAD };
        let side = (w - places_btn[0]).max(left) + 12.0;
        let sw = (w - 2.0 * side).clamp(160.0, 440.0);
        let search = [(w - sw) / 2.0, 10.0, sw, 32.0];
        let n = results_len(m);
        let results = (m.results_open && n > 0).then(|| [search[0], search[1] + search[3] + 8.0, sw, 12.0 + n as f32 * ROW_H]);
        let layers_card = [right - 240.0, mode[1] + mode[3] + 10.0, 240.0, LAYER_ROWS as f32 * 40.0 + 50.0];
        let (spot, list, list_h) = places::rects(m, size);
        let list = list.map(|_| [right - places::LIST_W, mode[1] + mode[3] + 10.0, places::LIST_W, list_h]);
        let markers = places::markers(m, size);
        let pin_btn = m.pin.as_ref().and_then(|(pm, _)| {
            let p = View::new(m.cam, w as f64, h as f64, 1.0).merc_to_screen(*pm, 0.0)?;
            Some([p.x as f32 + 18.0, p.y as f32 - 37.0, 28.0, 24.0])
        });
        // the right column, bottom up: attribution, zoom, compass, turn (3D)
        let attrib_w = 196.0;
        let attrib = [w - PAD - attrib_w, h - PAD - 24.0, attrib_w, 24.0];
        let cx = w - PAD - 18.0;
        let zoom = [cx - 18.0, attrib[1] - 12.0 - 76.0, 36.0, 76.0];
        let compass = [cx - 18.0, zoom[1] - 10.0 - 36.0, 36.0, 36.0];
        let turn = m.three_d.then(|| [cx - 18.0, compass[1] - 10.0 - 136.0, 36.0, 136.0]);
        let scale = [PAD, h - PAD - 24.0, (w - attrib_w - 3.0 * PAD - 150.0).clamp(150.0, 460.0), 24.0];
        let info = m.building(m.selected).or_else(|| m.building(m.hover)).map(|_| {
            let (cw, ch) = (264.0, 150.0);
            if m.selected != 0 {
                [PAD, BAR_H + 6.0, cw, ch]
            } else {
                let p = [m.last_mouse[0] + 20.0, m.last_mouse[1] + 20.0];
                [p[0].min(w - cw - PAD - 44.0).max(PAD), p[1].min(h - ch - PAD - 30.0).max(BAR_H), cw, ch]
            }
        });
        Layout { lights, search, results, mode, layers_btn, layers_card, places_btn, list, spot, markers, pin_btn, zoom, compass, turn, scale, attrib, info }
    }

    /// Is the pointer on a control (then a press is not for the map)?
    pub fn hit(&self, p: [f32; 2], m: &Maps) -> bool {
        self.over_panel(p, m) || self.markers.iter().any(|(_, r)| inside(p, *r))
    }

    /// The same without the markers of places: what a marker under a panel must not answer to.
    pub fn over_panel(&self, p: [f32; 2], m: &Maps) -> bool {
        let mut rects = vec![self.search, self.mode, self.layers_btn, self.places_btn, self.zoom, self.compass, self.attrib];
        rects.extend(self.lights);
        rects.extend(self.results);
        rects.extend(self.turn);
        rects.extend(self.list);
        rects.extend(self.spot);
        rects.extend(self.pin_btn);
        if m.layers_open {
            rects.push(self.layers_card);
        }
        if m.selected != 0 {
            rects.extend(self.info);
        }
        rects.iter().any(|r| inside(p, *r))
    }
}

/// A glass panel over the map with a faint wash of paper, so text on it reads over any map. No shadow round it: the
/// map is the ground and the glass lies on it (a painter without glass gets the plain one).
pub fn panel(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    let paper = if ui.dark { [0.08, 0.09, 0.11] } else { [1.0, 1.0, 1.0] };
    if ui.bare_glass(r, radius, 1.0) {
        ui.fill(r, radius, paper, if ui.dark { 0.12 } else { 0.18 });
    } else {
        ui.glass(r, radius, 1.25);
        ui.fill(r, radius, paper, if ui.dark { 0.30 } else { 0.42 });
    }
}

/// Eight dots going round.
pub fn spinner(ui: &mut Ui<'_>, cx: f32, cy: f32, r: f32, alpha: f32) {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
    let ink = ui.ink;
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        let phase = (t * 1.25 - i as f32 / 8.0).rem_euclid(1.0);
        let (x, y) = (cx + a.sin() * r, cy - a.cos() * r);
        let d = r * 0.42;
        ui.fill([x - d / 2.0, y - d / 2.0, d, d], d / 2.0, ink, alpha * (0.15 + 0.75 * (1.0 - phase)));
    }
}

/// The compass needle (north red), turned with the map; drawn with tiny-skia and kept until the bearing changes.
fn compass_pic(bearing: f64, dark: bool, px: u32) -> Pic {
    use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
    let mut pm = Pixmap::new(px, px).expect("compass size");
    let s = px as f32;
    let c = s / 2.0;
    let tf = Transform::from_rotate_at(-bearing as f32, c, c);
    let tri = |a: (f32, f32), b: (f32, f32), d: (f32, f32)| {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        pb.line_to(d.0, d.1);
        pb.close();
        pb.finish()
    };
    let (len, half) = (s * 0.36, s * 0.12);
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(235, 72, 64, 255);
    if let Some(p) = tri((c, c - len), (c + half, c), (c - half, c)) {
        pm.fill_path(&p, &paint, FillRule::Winding, tf, None);
    }
    let g = if dark { (205, 210, 220) } else { (120, 126, 136) };
    paint.set_color_rgba8(g.0, g.1, g.2, 255);
    if let Some(p) = tri((c, c + len), (c - half, c), (c + half, c)) {
        pm.fill_path(&p, &paint, FillRule::Winding, tf, None);
    }
    let mut data = pm.take();
    for p in data.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Pic::from_bgra(px, px, data, false, true)
}

/// Draws the controls and acts on them. Returns true when a press landed on one.
pub fn draw(ui: &mut Ui<'_>, host: &mut Host, m: &mut Maps, l: &Layout) -> bool {
    let [w, h] = m.size;
    let ink = ui.ink;
    let accent = ui.accent;
    let pressed_on_ui = ui.click && l.hit(ui.mouse, m);
    m.last_mouse = ui.mouse;

    // ---- the names on the map, then the places saved on it, then the one just found
    let mut names = std::mem::take(&mut m.labels);
    names.draw(ui, m, host.scale);
    m.labels = names;
    places::draw_markers(ui, m, l);
    if let Some((pm, name)) = m.pin.clone() {
        let v = View::new(m.cam, w as f64, h as f64, 1.0);
        if let Some(p) = v.merc_to_screen(pm, 0.0) {
            let (x, y) = (p.x as f32, p.y as f32);
            if x > -40.0 && x < w + 40.0 && y > -40.0 && y < h + 40.0 {
                ui.fill([x - 5.0, y - 2.5, 10.0, 5.0], 2.5, [0.0; 3], 0.25);
                ui.fill([x - 15.0, y - 40.0, 30.0, 30.0], 15.0, [1.0; 3], 0.95);
                ui.fill([x - 12.0, y - 37.0, 24.0, 24.0], 12.0, accent, 1.0);
                ui.glyph(x, y - 25.0, 14.0, "map-pin", [1.0; 3], 1.0);
                ui.fill([x - 1.5, y - 11.0, 3.0, 9.0], 1.5, [1.0; 3], 0.95);
                let label = widgets::fit(ui, &name, 12.0, true, 220.0);
                let tw = ui.measure_raw(&label, 12.0, true);
                panel(ui, [x + 18.0, y - 37.0, tw + 48.0, 24.0], 12.0);
                // (the button that keeps the place among the person's own)
                if round_button(ui, x + 32.0, y - 25.0, "tag", Round::ink(22.0).glyph(12.0)) {
                    m.save_pin();
                }
                ui.text_raw(x + 52.0, y - 21.0, &label, 12.0, true, ink, 0.92, Align::Left);
            }
        }
    }

    // ---- behind the window buttons
    if let Some(r) = l.lights {
        panel(ui, r, r[3] / 2.0);
    }

    // ---- search
    let s = l.search;
    panel(ui, s, s[3] / 2.0);
    ui.glyph(s[0] + 18.0, s[1] + s[3] / 2.0, 15.0, "search", ink, 0.6);
    let field = [s[0] + 32.0, s[1] + 3.0, s[2] - 32.0 - if m.query.is_empty() { 8.0 } else { 34.0 }, s[3] - 6.0];
    if m.focus_search {
        m.focus_search = false;
        ui.begin_edit("search", &m.query.clone());
    }
    let mut q = m.query.clone();
    ui.text_field(field, "search", &mut q);
    m.query = q;
    let editing = ui.edit_text("search").is_some();
    m.search_editing = editing;
    if m.query.is_empty() && !editing {
        ui.text(field[0] + 9.0, field[1] + field[3] / 2.0 + 4.5, "Search places", 12.5, false, ink, 0.45, Align::Left);
    }
    if m.enter_pressed {
        m.search.ask(&m.query);
        m.results_open = true;
    }
    if !m.query.is_empty() && round_button(ui, s[0] + s[2] - 18.0, s[1] + s[3] / 2.0, "x", Round::ink(24.0).glyph(13.0)) {
        m.query.clear();
        m.results_open = false;
        m.search.state = search::State::Idle;
        ui.end_edit();
    }
    if let Some(r) = l.results {
        panel(ui, r, 16.0);
        let mut pick = None;
        match &m.search.state {
            search::State::Busy(q) => {
                spinner(ui, r[0] + 24.0, r[1] + 6.0 + ROW_H / 2.0, 7.0, 0.8);
                let line = widgets::fit(ui, &chebrium::i18n::trf("Searching for “{}”…", &[q.clone()]), 13.0, false, r[2] - 60.0);
                ui.text_raw(r[0] + 42.0, r[1] + 6.0 + ROW_H / 2.0 + 4.5, &line, 13.0, false, ink, 0.7, Align::Left);
            }
            search::State::Failed(e) => {
                let e = widgets::fit(ui, e, 12.0, false, r[2] - 50.0);
                ui.glyph(r[0] + 24.0, r[1] + 6.0 + ROW_H / 2.0, 15.0, "triangle-alert", ink, 0.6);
                ui.text_raw(r[0] + 42.0, r[1] + 6.0 + ROW_H / 2.0 + 4.5, &e, 12.0, false, ink, 0.75, Align::Left);
            }
            search::State::Done(places) if places.is_empty() => {
                ui.text(r[0] + 18.0, r[1] + 6.0 + ROW_H / 2.0 + 4.5, "No places found", 13.0, false, ink, 0.7, Align::Left);
            }
            search::State::Done(places) => {
                for (i, p) in places.iter().enumerate() {
                    let row = [r[0] + 6.0, r[1] + 6.0 + i as f32 * ROW_H, r[2] - 12.0, ROW_H];
                    let hot = ui.hit(row);
                    widgets::list_row(ui, row, 11.0, K_ROW + i as u64, hot, false);
                    if hot {
                        ui.want_cursor(Cursor::Pointer);
                        if ui.click {
                            pick = Some(p.clone());
                        }
                    }
                    ui.fill([row[0] + 8.0, row[1] + 9.0, 28.0, 28.0], 14.0, accent, 0.16);
                    ui.glyph(row[0] + 22.0, row[1] + 23.0, 15.0, "map-pin", accent, 0.95);
                    let name = widgets::fit(ui, &p.name, 13.0, true, row[2] - 60.0);
                    ui.text_raw(row[0] + 46.0, row[1] + 20.0, &name, 13.0, true, ink, 0.95, Align::Left);
                    let detail = if p.kind.is_empty() { p.detail.clone() } else { format!("{} · {}", kind_name(&p.kind), p.detail) };
                    let detail = widgets::fit(ui, &detail, 11.0, false, row[2] - 60.0);
                    ui.text_raw(row[0] + 46.0, row[1] + 36.0, &detail, 11.0, false, ink, 0.55, Align::Left);
                }
            }
            search::State::Idle => {}
        }
        if let Some(p) = pick {
            m.choose_place(&p);
        }
        // a press elsewhere closes the list
        if ui.click && !inside(ui.mouse, r) && !inside(ui.mouse, s) {
            m.results_open = false;
        }
    }

    // ---- 2D / 3D
    let r = l.mode;
    panel(ui, r, r[3] / 2.0);
    let t = ui.ease(K_MODE, if m.three_d { 1.0 } else { 0.0 }, 16.0);
    let half = (r[2] - 4.0) / 2.0;
    ui.fill([r[0] + 2.0 + t * half, r[1] + 2.0, half, r[3] - 4.0], (r[3] - 4.0) / 2.0, accent, 0.92);
    for (i, label) in ["2D", "3D"].iter().enumerate() {
        let seg = [r[0] + 2.0 + i as f32 * half, r[1], half, r[3]];
        let on = (i == 1) == m.three_d;
        let mix = if i == 1 { t } else { 1.0 - t };
        let c = [0, 1, 2].map(|k| ink[k] + ([1.0; 3][k] - ink[k]) * mix);
        ui.text(seg[0] + half / 2.0, seg[1] + seg[3] / 2.0 + 4.5, label, 12.5, true, c, if on { 1.0 } else { 0.75 }, Align::Center);
        if ui.hit(seg) {
            ui.want_cursor(Cursor::Pointer);
            if ui.click && !on {
                m.set_3d(i == 1);
            }
        }
    }

    // ---- layers
    let b = l.layers_btn;
    panel(ui, b, b[3] / 2.0);
    if round_button(ui, b[0] + 16.0, b[1] + 16.0, "layers", Round::ink(32.0).glyph(16.0).on(m.layers_open)) {
        m.layers_open = !m.layers_open;
        if m.layers_open {
            m.places_open = false;
        }
    }
    // ---- my places
    let pb = l.places_btn;
    panel(ui, pb, pb[3] / 2.0);
    if round_button(ui, pb[0] + 16.0, pb[1] + 16.0, "list", Round::ink(32.0).glyph(16.0).on(m.places_open)) {
        m.places_open = !m.places_open;
        if m.places_open {
            m.layers_open = false;
            m.places_scroll = 0.0;
        }
    }
    m.layers_pop.target = if m.layers_open { 1.0 } else { 0.0 };
    m.layers_pop.update(ui.dt());
    let pop = m.layers_pop.x.clamp(0.0, 1.06);
    if pop > 0.02 {
        let c = l.layers_card;
        let k = 0.92 + 0.08 * pop;
        let r = [c[0] + c[2] * (1.0 - k), c[1], c[2] * k, c[3] * k];
        panel(ui, r, 18.0);
        if pop > 0.55 && m.layers_open {
            let mut st = Layers { tiles: m.tiles_on, buildings: m.buildings_on, dark: m.dark_map, terrain: m.terrain_on, power: m.power_on, bridges: m.bridges_on };
            let mut page = column(vec![
                layout::section("Map layers").height(30.0),
                layer_row("image", "Map tiles", |s: &mut Layers| &mut s.tiles, accent),
                layer_row("cuboid", "3D buildings", |s: &mut Layers| &mut s.buildings, accent),
                layer_row("mountain", "Terrain", |s: &mut Layers| &mut s.terrain, accent),
                layer_row("zap", "Power lines", |s: &mut Layers| &mut s.power, accent),
                layer_row("spline", "Bridges", |s: &mut Layers| &mut s.bridges, accent),
                layer_row("moon", "Dark map", |s: &mut Layers| &mut s.dark, accent),
            ])
            .gap(0.0)
            .pad(0.0);
            page.show(ui, c[0] + 18.0, c[1] + 10.0, c[2] - 36.0, &mut st);
            (m.tiles_on, m.buildings_on, m.dark_map, m.terrain_on, m.power_on, m.bridges_on) = (st.tiles, st.buildings, st.dark, st.terrain, st.power, st.bridges);
        }
        if ui.click && m.layers_open && !inside(ui.mouse, c) && !inside(ui.mouse, b) {
            m.layers_open = false;
        }
    }
    places::draw_list(ui, m, l);
    if ui.click && m.places_open && !l.list.is_some_and(|r| inside(ui.mouse, r)) && !inside(ui.mouse, pb) {
        m.places_open = false;
    }

    // ---- right column
    if let Some(r) = l.turn {
        panel(ui, r, 18.0);
        let cx = r[0] + 18.0;
        let look = Round::ink(30.0).glyph(15.0);
        if round_button(ui, cx, r[1] + 20.0, "chevron-up", look.enabled(m.cam.pitch < crate::camera::max_pitch() - 0.5)) {
            m.pitch_goal = Some((m.pitch_goal.unwrap_or(m.cam.pitch) + 10.0).min(crate::camera::max_pitch()));
        }
        if round_button(ui, cx, r[1] + 52.0, "chevron-down", look.enabled(m.cam.pitch > 0.5)) {
            m.pitch_goal = Some((m.pitch_goal.unwrap_or(m.cam.pitch) - 10.0).max(0.0));
        }
        ui.fill([r[0] + 9.0, r[1] + 68.0, 18.0, 1.0], 0.5, ink, 0.15);
        if round_button(ui, cx, r[1] + 84.0, "rotate-ccw", look) {
            let b = m.bearing_goal.unwrap_or(m.cam.bearing);
            m.bearing_goal = Some(b + 22.5);
        }
        if round_button(ui, cx, r[1] + 116.0, "rotate-cw", look) {
            let b = m.bearing_goal.unwrap_or(m.cam.bearing);
            m.bearing_goal = Some(b - 22.5);
        }
    }
    let c = l.compass;
    panel(ui, c, 18.0);
    let px = (36.0 * host.scale.max(1.0)).round() as u32;
    let key = (m.cam.bearing.rem_euclid(360.0) * 2.0).round() as i32;
    if m.compass.as_ref().is_none_or(|(k, d, p)| *k != key || *d != ui.dark || p.w != px) {
        m.compass = Some((key, ui.dark, Arc::new(compass_pic(m.cam.bearing, ui.dark, px))));
    }
    if let Some((_, _, pic)) = &m.compass {
        let pic = pic.clone();
        ui.picture(c, &pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
    }
    if ui.hit(c) {
        ui.want_cursor(Cursor::Pointer);
        ui.fill(c, 18.0, ink, 0.06);
        if ui.click {
            m.north();
            if !m.three_d {
                m.pitch_goal = Some(0.0);
            }
        }
    }
    let z = l.zoom;
    panel(ui, z, 18.0);
    if round_button(ui, z[0] + 18.0, z[1] + 19.0, "plus", Round::ink(32.0).glyph(17.0).enabled(m.zoom_goal < crate::camera::MAX_ZOOM)) {
        m.zoom_by(1.0, None);
    }
    ui.fill([z[0] + 9.0, z[1] + 37.5, 18.0, 1.0], 0.5, ink, 0.15);
    if round_button(ui, z[0] + 18.0, z[1] + 57.0, "minus", Round::ink(32.0).glyph(17.0).enabled(m.zoom_goal > crate::camera::MIN_ZOOM)) {
        m.zoom_by(-1.0, None);
    }

    // ---- scale and place
    let (lon, lat) = m.cam.lonlat();
    let mpp = geo::metres_per_pixel(lat, m.cam.zoom);
    let (len, label) = geo::nice_length(100.0 * mpp);
    let bar = (len / mpp) as f32;
    let coords = format!("{}  ·  z{:.1}", geo::format_coords(lon, lat), m.cam.zoom);
    let lw = ui.measure_raw(&label, 11.0, true);
    let cw = ui.measure_raw(&coords, 11.0, false);
    let sr = l.scale;
    let full = 12.0 + bar + 8.0 + lw + 14.0 + cw + 12.0;
    let show_coords = full <= sr[2];
    let chip_w = if show_coords { full } else { 12.0 + bar + 8.0 + lw + 12.0 };
    let chip = [sr[0], sr[1], chip_w, sr[3]];
    panel(ui, chip, 12.0);
    let (x0, ym) = (chip[0] + 12.0, chip[1] + chip[3] / 2.0);
    ui.fill([x0, ym + 3.0, bar, 2.0], 1.0, ink, 0.8);
    ui.fill([x0, ym - 3.0, 2.0, 8.0], 1.0, ink, 0.8);
    ui.fill([x0 + bar - 2.0, ym - 3.0, 2.0, 8.0], 1.0, ink, 0.8);
    ui.text_raw(x0 + bar + 8.0, ym + 4.0, &label, 11.0, true, ink, 0.85, Align::Left);
    if show_coords {
        ui.text_raw(x0 + bar + 8.0 + lw + 14.0, ym + 4.0, &coords, 11.0, false, ink, 0.55, Align::Left);
    }

    // ---- attribution (the licence asks for it to be visible) and the loading dots
    let a = l.attrib;
    panel(ui, a, 12.0);
    ui.text_raw(a[0] + a[2] - 12.0, a[1] + 16.0, "© OpenStreetMap contributors", 11.0, false, ink, 0.75, Align::Right);
    let loading_tiles = m.tiles_on && m.tiles.loading() > 0;
    let loading_buildings = m.three_d && m.store.busy();
    if loading_tiles || loading_buildings {
        let note = if loading_buildings { "Loading buildings…" } else { "Loading map…" };
        let tw = ui.measure(note, 11.0, false);
        let r = [a[0] - 8.0 - (tw + 38.0), a[1], tw + 38.0, a[3]];
        panel(ui, r, 12.0);
        spinner(ui, r[0] + 16.0, r[1] + 12.0, 5.0, 0.85);
        ui.text(r[0] + 28.0, r[1] + 16.0, note, 11.0, false, ink, 0.7, Align::Left);
    } else if let Some(e) = m.store.last_error.clone().filter(|_| m.three_d && m.buildings_on) {
        let e = widgets::fit(ui, &format!("Buildings: {e}"), 11.0, false, 260.0);
        let tw = ui.measure_raw(&e, 11.0, false);
        let r = [a[0] - 8.0 - (tw + 24.0), a[1], tw + 24.0, a[3]];
        panel(ui, r, 12.0);
        ui.text_raw(r[0] + 12.0, r[1] + 16.0, &e, 11.0, false, ink, 0.7, Align::Left);
    }

    // ---- the building card
    if let Some(r) = l.info {
        let id = if m.selected != 0 { m.selected } else { m.hover };
        if let Some(b) = m.building(id).cloned() {
            panel(ui, r, 18.0);
            let title = if !b.info.name.is_empty() { b.info.name.clone() } else { kind_name(&b.info.kind) };
            ui.fill([r[0] + 14.0, r[1] + 14.0, 34.0, 34.0], 11.0, accent, 0.18);
            ui.glyph(r[0] + 31.0, r[1] + 31.0, 18.0, if b.part { "boxes" } else { "cuboid" }, accent, 0.95);
            let tt = widgets::fit(ui, &title, 14.0, true, r[2] - 90.0);
            ui.text_raw(r[0] + 58.0, r[1] + 28.0, &tt, 14.0, true, ink, 0.95, Align::Left);
            let sub = if b.info.address.is_empty() { if b.info.name.is_empty() { "No address".to_string() } else { kind_name(&b.info.kind) } } else { b.info.address.clone() };
            let sub = widgets::fit(ui, &sub, 11.5, false, r[2] - 90.0);
            ui.text_raw(r[0] + 58.0, r[1] + 44.0, &sub, 11.5, false, ink, 0.6, Align::Left);
            if m.selected != 0 && round_button(ui, r[0] + r[2] - 22.0, r[1] + 22.0, "x", Round::ink(24.0).glyph(13.0)) {
                m.selected = 0;
            }
            ui.fill([r[0] + 14.0, r[1] + 60.0, r[2] - 28.0, 1.0], 0.5, ink, 0.12);
            let levels = b.info.levels.map(|l| format!("{}", l.round() as i64)).unwrap_or_else(|| "—".into());
            let height = match b.info.height_tag {
                Some(t) => format!("{t:.1} m"),
                None => format!("≈ {:.0} m", b.height),
            };
            let mut facts = vec![("Levels", levels), ("Height", height), ("Type", kind_name(&b.info.kind))];
            if b.min > 0.0 {
                facts.push(("Starts at", format!("{:.1} m", b.min)));
            }
            for (i, (k, v)) in facts.iter().take(3).enumerate() {
                let y = r[1] + 82.0 + i as f32 * 21.0;
                ui.text(r[0] + 18.0, y, k, 12.0, false, ink, 0.5, Align::Left);
                ui.text_raw(r[0] + 100.0, y, v, 12.0, true, ink, 0.9, Align::Left);
            }
        }
    }
    places::draw_spot(ui, m, l);
    places::draw_adding(ui, m, m.size);
    pressed_on_ui
}

/// "apartments" -> "Apartments", "yes" -> "Building".
fn kind_name(kind: &str) -> String {
    if kind.is_empty() || kind == "yes" {
        return "Building".into();
    }
    let k = kind.replace('_', " ");
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
