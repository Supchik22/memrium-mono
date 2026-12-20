//! The places the person saved: their markers on the map, the list of them, and the card of one (name, note, picture,
//! colour). Cards are described with `chebrium::layout`, so no row is placed by hand.

use crate::camera::View;
use crate::mydata::{self, Spot};
use crate::overlay::{panel, Layout, PAD};
use crate::{geo, Maps, BAR_H};
use chebrium::draw::Align;
use chebrium::layout::{self, column, custom, danger_button, field, hint, label, name, row, section, tap, Node};
use chebrium::ui::{inside, Cursor, Ui};
use chebrium::widgets::{self, round_button, Round};

const MARKER_W: f32 = 30.0;
const ROW_H: f32 = 40.0;
pub const SPOT_W: f32 = 300.0;
pub const SPOT_H: f32 = 230.0;
pub const LIST_W: f32 = 290.0;
/// above the header and the add button
const LIST_HEAD: f32 = 46.0;

/// A place's label on the map and in lists.
pub fn title(s: &Spot) -> String {
    if s.name.trim().is_empty() {
        chebrium::i18n::tr("Untitled place").into_owned()
    } else {
        s.name.clone()
    }
}

/// Where the markers are this frame: (id, the rectangle that takes a press).
pub fn markers(m: &Maps, size: [f32; 2]) -> Vec<(u64, [f32; 4])> {
    let v = View::new(m.cam, size[0] as f64, size[1] as f64, 1.0);
    m.mine
        .places()
        .iter()
        .filter_map(|s| {
            let p = v.merc_to_screen(geo::to_merc(s.lon, s.lat), 0.0)?;
            let (x, y) = (p.x as f32, p.y as f32);
            (x > -40.0 && x < size[0] + 40.0 && y > -50.0 && y < size[1] + 40.0).then(|| (s.id, [x - MARKER_W / 2.0, y - 44.0, MARKER_W, 46.0]))
        })
        .collect()
}

/// The height of the list card for `n` places, at most `room`.
pub fn list_height(n: usize, room: f32) -> f32 {
    (LIST_HEAD + n.max(1) as f32 * ROW_H + 14.0).min(room.max(120.0))
}

fn badge(ui: &mut Ui<'_>, r: [f32; 4], icon: &str, colour: [f32; 3]) {
    let d = r[2].min(r[3]);
    let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    ui.fill([cx - d / 2.0, cy - d / 2.0, d, d], d / 2.0, colour, 1.0);
    ui.glyph(cx, cy, d * 0.52, icon, [1.0; 3], 1.0);
}

/// The markers (under the panels), with a label beside the one under the pointer, the chosen one, or all when close.
pub fn draw_markers(ui: &mut Ui<'_>, m: &mut Maps, l: &Layout) {
    let (ink, accent) = (ui.ink, ui.accent);
    let near = m.cam.zoom >= 13.5;
    for &(id, r) in &l.markers {
        let Some(s) = m.mine.get(id).cloned() else { continue };
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] - 2.0);
        let chosen = m.picked == id;
        let hot = inside(ui.mouse, r) && !l.over_panel(ui.mouse, m);
        let lift = ui.ease(0x4d50_0000 + (id & 0xffff), if hot || chosen { 1.0 } else { 0.0 }, 18.0);
        let colour = mydata::colour_of(&s.colour);
        ui.fill([x - 5.0, y - 2.5, 10.0, 5.0], 2.5, [0.0; 3], 0.25);
        ui.fill([x - 1.5, y - 14.0, 3.0, 12.0], 1.5, [1.0; 3], 0.95);
        let d = 30.0 + 4.0 * lift;
        ui.fill([x - d / 2.0, y - 16.0 - d, d, d], d / 2.0, if chosen { accent } else { [1.0; 3] }, 0.96);
        badge(ui, [x - d / 2.0 + 3.0, y - 16.0 - d + 3.0, d - 6.0, d - 6.0], &s.icon, colour);
        if near || hot || chosen {
            let text = widgets::fit(ui, &title(&s), 12.0, true, 200.0);
            let tw = ui.measure_raw(&text, 12.0, true);
            let at = [x + d / 2.0 + 4.0, y - 16.0 - d / 2.0 - 12.0, tw + 20.0, 24.0];
            panel(ui, at, 12.0);
            ui.text_raw(at[0] + 10.0, at[1] + 16.0, &text, 12.0, true, ink, 0.92, Align::Left);
        }
        if hot {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                m.picked = id;
                m.places_open = false;
                m.focus_name = false;
            }
        }
    }
}

/// What a press on a card asked for.
#[derive(Default)]
struct Edit {
    name: String,
    note: String,
    icon: String,
    colour: String,
    delete: bool,
    close: bool,
}

/// The card of the chosen place.
pub fn draw_spot(ui: &mut Ui<'_>, m: &mut Maps, l: &Layout) {
    let Some(r) = l.spot else { return };
    let Some(spot) = m.mine.get(m.picked).cloned() else {
        m.picked = 0;
        return;
    };
    panel(ui, r, 18.0);
    let (key_name, key_note) = (format!("place-name-{}", spot.id), format!("place-note-{}", spot.id));
    if std::mem::take(&mut m.focus_name) {
        ui.begin_edit(&key_name, &spot.name);
    }
    let mut st = Edit { name: spot.name.clone(), note: spot.note.clone(), icon: spot.icon.clone(), colour: spot.colour.clone(), delete: false, close: false };
    let colour = mydata::colour_of(&spot.colour);
    let (icon_now, colour_now) = (spot.icon.clone(), spot.colour.clone());
    let coords = geo::format_coords(spot.lon, spot.lat);
    let locked = m.mine.read_only || m.mine.unreadable;
    let mut page = column(vec![
        row(vec![
            custom(36.0, 36.0, {
                let icon = spot.icon.clone();
                move |ui, r, _: &mut Edit| badge(ui, r, &icon, colour)
            })
            .width(36.0),
            field(key_name.as_str(), None, "Name", |s: &mut Edit| &mut s.name).fill(),
            custom(26.0, 26.0, |ui, r, s: &mut Edit| s.close |= round_button(ui, r[0] + 13.0, r[1] + 13.0, "x", Round::ink(24.0).glyph(13.0))).width(26.0),
        ])
        .gap(10.0)
        .height(36.0),
        field(key_note.as_str(), Some("pencil"), "Note", |s: &mut Edit| &mut s.note).height(32.0),
        custom(0.0, 34.0, move |ui, r, s: &mut Edit| {
            let cell = (r[2] - 9.0 * 4.0) / mydata::ICONS.len() as f32;
            for (i, icon) in mydata::ICONS.iter().enumerate() {
                let c = [r[0] + i as f32 * (cell + 4.0), r[1] + (r[3] - cell) / 2.0, cell, cell];
                let on = icon_now == *icon;
                let hot = ui.hit(c);
                let (ink, accent) = (ui.ink, ui.accent);
                if on || hot {
                    ui.fill(c, cell / 2.0, if on { accent } else { ink }, if on { 0.2 } else { 0.08 });
                }
                ui.glyph(c[0] + cell / 2.0, c[1] + cell / 2.0, cell * 0.58, icon, if on { accent } else { ink }, if on { 1.0 } else { 0.7 });
                if hot {
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        s.icon = icon.to_string();
                    }
                }
            }
        }),
        custom(0.0, 30.0, move |ui, r, s: &mut Edit| {
            let cell = 22.0;
            let gap = ((r[2] - cell * mydata::COLOURS.len() as f32) / (mydata::COLOURS.len() - 1) as f32).max(2.0);
            for (i, (cname, rgb)) in mydata::COLOURS.iter().enumerate() {
                let c = [r[0] + i as f32 * (cell + gap), r[1] + (r[3] - cell) / 2.0, cell, cell];
                let on = colour_now == *cname;
                if on {
                    ui.fill([c[0] - 3.0, c[1] - 3.0, cell + 6.0, cell + 6.0], (cell + 6.0) / 2.0, *rgb, 0.3);
                }
                ui.fill(c, cell / 2.0, *rgb, 1.0);
                if on {
                    ui.glyph(c[0] + cell / 2.0, c[1] + cell / 2.0, 13.0, "check", [1.0; 3], 1.0);
                }
                if ui.hit(c) {
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        s.colour = cname.to_string();
                    }
                }
            }
        }),
        row(vec![hint(coords).fill(), danger_button("Delete", |s: &mut Edit| s.delete = true)]).height(34.0),
    ])
    .gap(10.0)
    .pad(0.0);
    page.show(ui, r[0] + 16.0, r[1] + 16.0, r[2] - 32.0, &mut st);
    drop(page);
    if st.close {
        m.picked = 0;
    }
    if st.delete {
        m.mine.remove(spot.id);
        m.picked = 0;
    } else if !locked {
        m.mine.edit(spot.id, |p| {
            p.name = st.name.clone();
            p.note = st.note.clone();
            p.icon = st.icon.clone();
            p.colour = st.colour.clone();
        });
    }
}

/// What a press in the list asked for.
#[derive(Default)]
struct Listed {
    fly: Option<u64>,
    add: bool,
}

/// The list of places, with the button that starts adding one.
pub fn draw_list(ui: &mut Ui<'_>, m: &mut Maps, l: &Layout) {
    let Some(r) = l.list else { return };
    panel(ui, r, 18.0);
    let spots: Vec<Spot> = m.mine.places().to_vec();
    let mut st = Listed::default();
    let mut head: Vec<Node<Listed>> = vec![section("My places").fill()];
    if !(m.mine.read_only || m.mine.unreadable) {
        head.push(layout::button("Add place", |s: &mut Listed| s.add = true));
    }
    let rows: Vec<Node<Listed>> = if spots.is_empty() {
        vec![layout::note(if m.mine.read_only { "This map was saved by a newer version: it is shown, not changed." } else if m.mine.unreadable { "The file of your places cannot be read; it is left as it is." } else { "No places yet. Press Add place, then click the map." })]
    } else {
        spots
            .iter()
            .map(|s| {
                let (id, icon, colour) = (s.id, s.icon.clone(), mydata::colour_of(&s.colour));
                let note: String = s.note.chars().take(18).collect();
                let line = if s.name.trim().is_empty() { label("Untitled place") } else { name(s.name.clone()) };
                tap(row(vec![custom(26.0, 26.0, move |ui, r, _: &mut Listed| badge(ui, r, &icon, colour)).width(26.0), line.fill(), hint(note)]).gap(10.0).height(ROW_H - 4.0), move |s: &mut Listed| s.fly = Some(id)).height(ROW_H)
            })
            .collect()
    };
    let mut top = row(head).height(34.0);
    top.show(ui, r[0] + 16.0, r[1] + 8.0, r[2] - 32.0, &mut st);
    let body = [r[0] + 8.0, r[1] + LIST_HEAD, r[2] - 16.0, r[3] - LIST_HEAD - 8.0];
    let mut page = column(rows).gap(0.0).pad(0.0);
    let content = page.measure(body[2] - widgets::BAR_ZONE, ui);
    let area = widgets::scroll_area(ui, body, content, &mut m.places_scroll);
    page.show(ui, body[0], area.y(0.0), body[2] - widgets::BAR_ZONE, &mut st);
    area.end(ui);
    if st.add {
        m.adding = true;
        m.places_open = false;
        m.picked = 0;
    }
    if let Some(id) = st.fly {
        if let Some(s) = m.mine.get(id).cloned() {
            m.fly_to(s.lon, s.lat, m.cam.zoom.max(15.0));
            m.picked = id;
            m.places_open = false;
        }
    }
}

/// The hint while a place is being added.
pub fn draw_adding(ui: &mut Ui<'_>, m: &mut Maps, size: [f32; 2]) {
    if !m.adding {
        return;
    }
    let ink = ui.ink;
    let text = chebrium::i18n::tr("Click the map to add a place · Esc to cancel");
    let tw = ui.measure_raw(&text, 12.5, true);
    let r = [(size[0] - tw - 36.0) / 2.0, BAR_H + 52.0, tw + 36.0, 32.0];
    panel(ui, r, 16.0);
    ui.glyph(r[0] + 17.0, r[1] + 16.0, 14.0, "map-pin", ui.accent, 1.0);
    ui.text_raw(r[0] + 32.0, r[1] + 21.0, &text, 12.5, true, ink, 0.9, Align::Left);
    ui.want_cursor(Cursor::Pointer);
}

/// The rectangle of the card of the chosen place, and of the list.
pub fn rects(m: &Maps, size: [f32; 2]) -> (Option<[f32; 4]>, Option<[f32; 4]>, f32) {
    let spot = (m.picked != 0).then(|| [PAD, BAR_H + 6.0, SPOT_W, SPOT_H]);
    let room = size[1] - 160.0;
    let h = list_height(m.mine.places().len(), room);
    (spot, m.places_open.then_some([0.0, 0.0, LIST_W, h]), h)
}
