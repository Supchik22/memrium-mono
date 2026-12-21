//! The glass that floats over the map: the search pill and its results, the 2D/3D switch and the layers card at
//! the top, zoom / compass / turn buttons at the right, the scale and the attribution at the bottom, and the card
//! of the building under the pointer (or picked).

use crate::camera::View;
use crate::{geo, places, Maps, BAR_H};
use chebrium::app::Host;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::picture::Pic;
use chebrium::theme::Decor;
use chebrium::ui::{inside, Cursor, Ui};
use chebrium::widgets::{self, round_button, Round};
use std::sync::Arc;

const K_MODE: u64 = 0x4d41_5000;
pub const PAD: f32 = 14.0;
pub(crate) const ROW_H: f32 = 46.0;

/// Where the controls are this frame.
pub struct Layout {
    pub lights: Option<[f32; 4]>,
    /// the sidebar when it is open, and the button that closes or opens it
    pub side: Option<[f32; 4]>,
    pub side_btn: [f32; 4],
    /// where the free part of the window starts (right of the sidebar)
    pub left: f32,
    pub mode: [f32; 4],
    /// the toolbar: the pill with the menu and the title, and the search pill
    pub title: [f32; 4],
    pub search: [f32; 4],
    /// the card of the chosen place
    pub spot: Option<[f32; 4]>,
    /// the markers of saved places on the map, and the save button of the pin
    pub markers: Vec<(u64, [f32; 4])>,
    pub pin_btn: Option<[f32; 4]>,
    pub zoom: [f32; 4],
    pub compass: [f32; 4],
    /// "where am I": shown only while the location switch is on and the service answers
    pub locate: Option<[f32; 4]>,
    pub turn: Option<[f32; 4]>,
    pub scale: [f32; 4],
    pub attrib: [f32; 4],
    pub info: Option<[f32; 4]>,
}

impl Layout {
    pub fn new(size: [f32; 2], host: &Host, m: &Maps) -> Layout {
        let [w, h] = size;
        let room = chrome::button_room(host);
        let mac = host.appearance.decor == Decor::Mac;
        let side = crate::sidebar::rect(m, size);
        let lights = if mac { Some([8.0, 10.0, 78.0, 32.0]) } else if room[1] > 0.0 { Some([w - room[1] + 2.0, 8.0, room[1] - 10.0, 36.0]) } else { None };
        // the top right: the 2D / 3D switch, clear of window buttons on that side
        let right = w - PAD - room[1];
        let mode = [right - 92.0, 10.0, 92.0, 32.0];
        // the sidebar's button: inside the panel at its right when open, else beside the window buttons
        let side_btn = match side {
            Some(s) => [s[0] + s[2] - 42.0, s[1] + 4.0, 32.0, 32.0],
            None => [if mac { 96.0 } else { PAD }, 10.0, 32.0, 32.0],
        };
        let left = side.map(|s| s[0] + s[2] + PAD).unwrap_or(PAD);
        let title_x = if side.is_some() { left - 4.0 } else { side_btn[0] + side_btn[2] + 8.0 };
        let title = [title_x, 10.0, 210.0, 32.0];
        let sw = (mode[0] - 10.0 - (title[0] + title[2] + 10.0)).clamp(120.0, 260.0);
        let search = [mode[0] - 10.0 - sw, 10.0, sw, 32.0];
        let spot = places::rect(m, left);
        let markers: Vec<(u64, [f32; 4])> = places::markers(m, size).into_iter().filter(|(_, r)| !side.is_some_and(|s| inside([r[0] + r[2] / 2.0, r[1] + r[3] / 2.0], s))).collect();
        let pin_btn = m.pin.as_ref().and_then(|(pm, _)| {
            let p = View::new(m.cam, m.size[0] as f64, m.size[1] as f64, 1.0).at(m.ox as f64).merc_to_screen(*pm, 0.0)?;
            Some([p.x as f32 + 18.0, p.y as f32 - 37.0, 28.0, 24.0])
        });
        // the right column, bottom up: attribution, zoom, compass, turn (3D)
        let attrib_w = 196.0;
        let attrib = [w - PAD - attrib_w, h - PAD - 24.0, attrib_w, 24.0];
        let cx = w - PAD - 18.0;
        let zoom = [cx - 18.0, attrib[1] - 12.0 - 76.0, 36.0, 76.0];
        let compass = [cx - 18.0, zoom[1] - 10.0 - 36.0, 36.0, 36.0];
        let locate = (m.show_me && !matches!(m.loc.status(), crate::location::Status::Unavailable(_))).then(|| [cx - 18.0, compass[1] - 10.0 - 36.0, 36.0, 36.0]);
        let turn_top = locate.map(|r| r[1]).unwrap_or(compass[1]);
        let turn = m.three_d.then(|| [cx - 18.0, turn_top - 10.0 - 136.0, 36.0, 136.0]);
        let scale = [left, h - PAD - 24.0, (w - attrib_w - 2.0 * PAD - left - 150.0).clamp(150.0, 460.0), 24.0];
        let info = m.building(m.selected).or_else(|| m.building(m.hover)).map(|_| {
            let (cw, ch) = (264.0, 150.0);
            if m.selected != 0 {
                [left, BAR_H + 6.0, cw, ch]
            } else {
                let p = [m.last_mouse[0] + 20.0, m.last_mouse[1] + 20.0];
                [p[0].min(w - cw - PAD - 44.0).max(left), p[1].min(h - ch - PAD - 30.0).max(BAR_H), cw, ch]
            }
        });
        Layout { lights, side, side_btn, left, mode, title, search, spot, markers, pin_btn, zoom, compass, locate, turn, scale, attrib, info }
    }

    /// Is the pointer on a control (then a press is not for the map)?
    pub fn hit(&self, p: [f32; 2], m: &Maps) -> bool {
        self.over_panel(p, m) || self.markers.iter().any(|(_, r)| inside(p, *r))
    }

    /// The same without the markers of places: what a marker under a panel must not answer to.
    pub fn over_panel(&self, p: [f32; 2], m: &Maps) -> bool {
        let mut rects = vec![self.side_btn, self.mode, self.title, self.search, self.zoom, self.compass, self.attrib];
        rects.extend(self.locate);
        rects.extend(self.lights);
        rects.extend(self.side);
        rects.extend(self.turn);
        rects.extend(self.spot);
        rects.extend(self.pin_btn);
        if m.selected != 0 {
            rects.extend(self.info);
        }
        rects.iter().any(|r| inside(p, *r))
    }
}

/// A flat backing for a control on the map: paper at a high opacity with a hairline rim, no glass, no shadow (so the
/// controls read at once over any map and do not compete with it).
pub fn panel(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
    let ink = ui.ink;
    let paper = if ui.dark { [0.10, 0.11, 0.13] } else { [1.0, 1.0, 1.0] };
    ui.fill(r, radius, paper, if ui.dark { 0.88 } else { 0.92 });
    ui.ring(r, radius, 1.0, ink, if ui.dark { 0.12 } else { 0.08 });
}

/// The glass kind (the glass sidebar uses it): the map shows through, blurred, with a faint wash of paper. No shadow.
pub fn glass_panel(ui: &mut Ui<'_>, r: [f32; 4], radius: f32) {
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
    let blockers: Vec<[f32; 4]> = l.side.into_iter().chain(l.spot).chain(l.info).collect();
    names.draw(ui, m, host.scale, &blockers);
    m.labels = names;
    draw_me(ui, m);
    places::draw_markers(ui, m, l);
    if let Some((pm, name)) = m.pin.clone() {
        let v = View::new(m.cam, w as f64, h as f64, 1.0).at(m.ox as f64);
        if let Some(p) = v.merc_to_screen(pm, 0.0) {
            let (x, y) = (p.x as f32, p.y as f32);
            if x > m.ox - 40.0 && x < m.ox + w + 40.0 && y > -40.0 && y < h + 40.0 && !l.side.is_some_and(|s| inside([x, y], s)) {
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
    if let Some(r) = l.lights.filter(|_| l.side.is_none()) {
        panel(ui, r, 11.0);
    }
    crate::sidebar::markers(ui, m, l.side);
    crate::sidebar::draw(ui, host, m, l);
    // ---- the toolbar: the menus (folded into one button) and the title, the search
    let t = l.title;
    panel(ui, t, 11.0);
    let menus = chebrium::app::App::menus(m);
    let used = chrome::header_menus(ui, host, &menus, t[0] + 6.0, t[1] + t[3] / 2.0, 0.0);
    let tx = t[0] + 6.0 + used.max(30.0) + 6.0;
    let title = m.pin.as_ref().map(|p| p.1.clone()).unwrap_or_else(|| chebrium::i18n::tr("Map").into_owned());
    let title = widgets::fit(ui, &title, 14.0, true, t[0] + t[2] - tx - 12.0);
    ui.text_raw(tx, t[1] + 21.0, &title, 14.0, true, ink, 0.95, Align::Left);
    crate::sidebar::search_field(ui, host, m, l.search);

    // ---- 2D / 3D
    let r = l.mode;
    panel(ui, r, 11.0);
    let t = ui.ease(K_MODE, if m.three_d { 1.0 } else { 0.0 }, 16.0);
    let half = (r[2] - 4.0) / 2.0;
    ui.fill([r[0] + 2.0 + t * half, r[1] + 2.0, half, r[3] - 4.0], 9.0, accent, 0.92);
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
    if let Some(b) = l.locate {
        // the satellites jammed or faked: said beside the button, in amber
        if let Some(w) = crate::location::warning(m.loc.alarm()) {
            let amber = [1.0, 0.62, 0.04];
            let tw = ui.measure_raw(w, 12.0, true);
            let r = [b[0] - 10.0 - (tw + 40.0), b[1] + 2.0, tw + 40.0, 32.0];
            panel(ui, r, 12.0);
            ui.glyph(r[0] + 18.0, r[1] + 16.0, 15.0, "triangle-alert", amber, 1.0);
            ui.text(r[0] + 32.0, r[1] + 20.5, w, 12.0, true, ink, 0.9, Align::Left);
        }
        panel(ui, b, 12.0);
        let live = m.loc.live();
        let col = if live { accent } else { ink };
        ui.glyph(b[0] + 18.0, b[1] + 18.0, 18.0, "locate-fixed", col, if live { 1.0 } else { 0.5 });
        if ui.hit(b) {
            ui.want_cursor(Cursor::Pointer);
            ui.fill(b, 18.0, ink, 0.06);
            if ui.click {
                if let Some(f) = m.loc.fix() {
                    m.fly_to(f.lon, f.lat, if f.acc > 2000.0 { 12.5 } else { 16.5 });
                }
            }
        }
    }
    let c = l.compass;
    panel(ui, c, 12.0);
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
    panel(ui, z, 14.0);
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
pub(crate) fn kind_name(kind: &str) -> String {
    if kind.is_empty() || kind == "yes" {
        return "Building".into();
    }
    let k = kind.replace('_', " ");
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The blue dot of "you are here" with the circle of doubt around it, under the markers.
fn draw_me(ui: &mut Ui<'_>, m: &mut Maps) {
    m.loc.set_enabled(m.show_me);
    if !m.show_me {
        return;
    }
    let Some(f) = m.loc.fix() else { return };
    let v = View::new(m.cam, m.size[0] as f64, m.size[1] as f64, 1.0).at(m.ox as f64);
    let Some(p) = v.merc_to_screen(crate::geo::to_merc(f.lon, f.lat), 0.0) else { return };
    let (x, y) = (p.x as f32, p.y as f32);
    if x < m.ox - 400.0 || x > m.ox + m.size[0] + 400.0 || y < -400.0 || y > m.size[1] + 400.0 {
        return;
    }
    // blue for a position from now; grey for the last sure one held while the satellites are jammed or faked
    let blue = if m.loc.held() { [0.52, 0.55, 0.6] } else { [0.04, 0.52, 1.0] };
    // the doubt, in screen pixels at this latitude
    let mpp = crate::geo::metres_per_pixel(f.lat, m.cam.zoom);
    let r = (f.acc / mpp).clamp(0.0, 600.0) as f32;
    let a = if m.loc.live() { 1.0 } else { 0.5 };
    if r > 11.0 {
        ui.fill([x - r, y - r, 2.0 * r, 2.0 * r], r, blue, 0.14 * a);
    }
    ui.fill([x - 9.5, y - 9.5, 19.0, 19.0], 9.5, [1.0; 3], 0.98 * a);
    ui.fill([x - 7.0, y - 7.0, 14.0, 14.0], 7.0, blue, a);
}
