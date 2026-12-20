//! The tabs: what is known of each, and their strip in the window's top row, as Chromium draws it.

use crate::icons::Icons;
use crate::look::{spinner, Colors, Flares};
use chebrium::draw::Align;
use chebrium::picture::Pic;
use chebrium::ui::Ui;
use chebrium::widgets::{self, fit, round_button, Round};
use std::sync::Arc;

/// Height of the top row.
pub const STRIP: f32 = 40.0;
const GAP: f32 = 6.0;
/// Room after the tabs of the panel: "new tab" and somewhere to take hold of the window.
const PLUS: f32 = 72.0;
const TOP: f32 = 6.0;
const WIDEST: f32 = 240.0;
const CURVE: f32 = 10.0;
/// Room kept after the last tab for "new tab" and for taking hold of the window.
const AFTER: f32 = 76.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Own {
    NewTab,
    Settings,
}

#[derive(Clone, Default)]
pub struct Tab {
    /// the engine's number of the page
    pub id: u32,
    /// brought back from last time and not loaded until it is shown
    pub asleep: bool,
    /// not a page of the engine's but one of the browser's own
    pub own: Option<Own>,
    /// the address last put into the history
    pub visited: String,
    pub uri: String,
    pub title: String,
    pub status: String,
    pub over: String,
    pub progress: f32,
    pub loading: bool,
    pub back: bool,
    pub forward: bool,
    /// the page believes it has the whole screen
    pub full: bool,
    /// the desktop it belongs to (kept while it waits in `Tabs::away`)
    pub desk: u8,
    /// what its process takes, megabytes (0: not known)
    pub memory: u32,
    /// put to sleep for taking too much: it is loaded again only when asked
    pub heavy: bool,
    /// since when the tab has not been the one in front (None: it is, or it has not been noticed yet)
    pub idle_since: Option<std::time::Instant>,
    /// the page makes sound now: it is not put to sleep for being left alone
    pub audible: bool,
    /// the zoom the engine was told, percent (0: none yet)
    pub zoom: u32,
    /// the last picture of the page: shown at once when the tab is come back to
    pub frame: Option<Arc<Pic>>,
    /// or, when the engine shares its buffers: the one that holds it, and the picture's number
    pub shared: Option<(u32, u64)>,
    /// the colour the page asks its surroundings to be
    pub theme: Option<[u8; 3]>,
}

#[derive(Default)]
pub struct Tabs {
    /// the header is liquid glass
    pub glass: bool,
    pub list: Vec<Tab>,
    /// the tabs of other desktops
    pub away: Vec<Tab>,
    pub at: usize,
    last_id: u32,
    /// the tabs as last drawn
    rects: Vec<(u32, [f32; 4])>,
    flares: Flares,
    /// revolutions of the loading ring
    turn: f32,
    drag: Option<Drag>,
    /// the tabs as they stand on the screen, those on their way out too
    seats: Vec<Seat>,
    /// closed since the last frame: number, address and name
    gone: Vec<(u32, String, String)>,
    /// the room of the row at the last frame
    room: [f32; 2],
    /// no moving
    pub still: bool,
    /// the tabs behind the front one are painted in the colours their pages asked for
    pub page_colours: bool,
    pub panel: Panel,
}

/// How the single panel is set up.
#[derive(Clone, Copy, PartialEq)]
pub struct Panel {
    pub height: f32,
    /// the part of the tabs' room the front one takes
    pub share: f32,
    /// the others are their icons alone
    pub icons_only: bool,
}

impl Default for Panel {
    fn default() -> Panel {
        Panel { height: 46.0, share: 0.42, icons_only: false }
    }
}

impl Panel {
    /// The room above and below what is in the panel.
    fn inset(&self) -> f32 {
        ((self.height - 32.0) / 2.0).round().clamp(4.0, 8.0)
    }
}

/// A tab's place in the row: it grows when it comes, shrinks when it goes and glides when it changes places.
struct Seat {
    id: u32,
    width: f32,
    /// how far left of this the tab still stands (right: less than nothing)
    shift: f32,
    /// where it was drawn
    x: f32,
    /// what is shown of a tab that was closed
    left: Option<(String, String)>,
    /// a tab that came just now springs open (and a little over) until it has reached its width; its speed
    born: bool,
    speed: f32,
}

/// The spring a new tab opens on: how stiff, and how damped (below 1: it goes past).
const SPRING_K: f32 = 380.0;
const SPRING_DAMPING: f32 = 0.6;

/// How fast a tab gets where it is going, per second.
const PACE: f32 = 18.0;

/// A file that names itself nothing is called by its name; a page, by its address.
fn name_of(t: &Tab) -> String {
    if !t.title.is_empty() {
        return t.title.clone();
    }
    let uri = crate::toolbar::readable(&t.uri);
    match uri.strip_prefix("file://").and_then(|p| p.trim_end_matches('/').rsplit('/').next()) {
        Some(file) => file.to_string(),
        None if !t.uri.is_empty() => t.uri.clone(),
        None => chebrium::i18n::tr("New Tab").into_owned(),
    }
}

/// The widths (gaps included) of the tab in front and of each other one, in `room` for `n` tabs of the single panel.
fn compact_widths(room: f32, n: usize, panel: Panel) -> [f32; 2] {
    if n <= 1 {
        return [room.clamp(0.0, 720.0), 0.0];
    }
    let others = (n - 1) as f32;
    if panel.icons_only {
        return [(room - 40.0 * others).clamp(160.0, 720.0), 40.0];
    }
    let front = (room * panel.share).max(260.0).min(room);
    let small = ((room - front) / others).clamp(36.0, 200.0);
    [(room - small * others).min(front).max(160.0), small]
}

/// A tab held by the pointer.
struct Drag {
    id: u32,
    /// where in the tab it was taken, and where the press was
    grab: f32,
    from: f32,
    moved: bool,
}

pub enum Click {
    Show(usize),
    Close(u32),
    New,
}

#[derive(Default)]
pub struct Drawn {
    pub clicked: Option<Click>,
    /// the press was on a tab or a button, not on the bare frame
    pub used: bool,
    /// something turns: another frame is wanted
    pub moving: bool,
}

impl Tabs {
    /// The tab in front (one is made when there is none yet).
    pub fn current(&mut self) -> &mut Tab {
        if self.list.is_empty() {
            self.list.push(Tab::default());
        }
        self.at = self.at.min(self.list.len() - 1);
        &mut self.list[self.at]
    }

    /// Where the last tab drawn ends (0 before any is).
    pub fn row_end(&self) -> f32 {
        self.rects.iter().map(|(_, r)| r[0] + r[2]).fold(0.0, f32::max)
    }

    pub fn peek(&self) -> Option<&Tab> {
        self.list.get(self.at)
    }

    pub fn get(&mut self, id: u32) -> Option<&mut Tab> {
        self.list.iter_mut().chain(&mut self.away).find(|t| t.id == id)
    }

    /// Every desktop's tabs.
    pub fn all(&self) -> impl Iterator<Item = &Tab> {
        self.list.iter().chain(&self.away)
    }

    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut Tab> {
        self.list.iter_mut().chain(&mut self.away)
    }

    /// The row was changed wholesale: it is drawn afresh, nothing moving from where it stood.
    pub fn settle(&mut self) {
        self.seats.clear();
        self.gone.clear();
        self.drag = None;
    }

    /// A new tab at the end, in front; its number.
    pub fn add(&mut self) -> u32 {
        // (the placeholder of before the engine started is not a tab)
        self.list.retain(|t| t.id != 0);
        self.last_id += 1;
        self.list.push(Tab { id: self.last_id, ..Default::default() });
        self.at = self.list.len() - 1;
        self.last_id
    }

    /// A tab of last time, asleep, at the end.
    pub fn restore(&mut self, url: &str, title: &str) {
        self.list.retain(|t| t.id != 0);
        self.last_id += 1;
        self.list.push(Tab { id: self.last_id, uri: url.into(), title: title.into(), asleep: true, visited: url.into(), ..Default::default() });
    }

    /// A tab the engine opened: next to the current one, in front unless `behind`.
    pub fn insert(&mut self, id: u32, behind: bool) {
        let at = (self.at + 1).min(self.list.len());
        self.list.insert(at, Tab { id, ..Default::default() });
        if !behind {
            self.at = at;
        }
    }

    pub fn remove(&mut self, id: u32) {
        let Some(i) = self.list.iter().position(|t| t.id == id) else { return self.away.retain(|t| t.id != id) };
        let t = self.list.remove(i);
        let name = if t.title.is_empty() { t.uri.clone() } else { t.title };
        self.gone.push((t.id, t.uri, name));
        if i < self.at || self.at >= self.list.len() {
            self.at = self.at.saturating_sub(1);
        }
    }

    /// Puts the tab `id` at place `to`; the tab in front stays in front.
    pub fn move_to(&mut self, id: u32, to: usize) {
        let Some(i) = self.list.iter().position(|t| t.id == id) else { return };
        let to = to.min(self.list.len() - 1);
        if i == to {
            return;
        }
        let front = self.list.get(self.at).map(|t| t.id);
        let stood: Vec<(u32, f32)> = self.seats.iter().map(|s| (s.id, s.x + s.shift)).collect();
        let tab = self.list.remove(i);
        self.list.insert(to, tab);
        // those that changed places set out from where they stood
        let from = self.room[0];
        let mut x = from;
        for t in &self.list {
            if let (Some(s), Some(was)) = (self.seats.iter_mut().find(|s| s.id == t.id && s.left.is_none()), stood.iter().find(|w| w.0 == t.id)) {
                s.x = x;
                s.shift = was.1 - x;
                x += s.width;
            }
        }
        self.at = self.list.iter().position(|t| Some(t.id) == front).unwrap_or(0);
    }

    pub fn step(&mut self, forward: bool) {
        let n = self.list.len().max(1);
        self.at = (self.at + if forward { 1 } else { n - 1 }) % n;
    }

    pub fn at_point(&self, p: [f32; 2]) -> Option<u32> {
        self.rects.iter().find(|(_, r)| p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]).map(|(id, _)| *id)
    }

    /// Brings the places up to the list: new tabs begin with no width, closed ones keep theirs while they shrink.
    fn seat(&mut self, wide: &dyn Fn(u32) -> f32, dt: f32, snap: bool) {
        let first = self.seats.is_empty();
        let mut before = std::mem::take(&mut self.seats);
        for t in &self.list {
            let seat = match before.iter().position(|s| s.id == t.id && s.left.is_none()) {
                Some(i) => before.remove(i),
                None => Seat { id: t.id, width: if first { wide(t.id) } else { 0.0 }, shift: 0.0, x: f32::NAN, left: None, born: !first, speed: 0.0 },
            };
            self.seats.push(seat);
        }
        // what is left over was closed: it stays where it was
        for mut gone in before {
            if gone.left.is_none() {
                gone.left = Some(std::mem::take(&mut self.gone).into_iter().find(|g| g.0 == gone.id).map_or_else(Default::default, |g| (g.1, g.2)));
            }
            let at = self.seats.iter().position(|s| s.x > gone.x).unwrap_or(self.seats.len());
            self.seats.insert(at, gone);
        }
        let part = 1.0 - (-PACE * dt).exp();
        for s in &mut self.seats {
            let to = if s.left.is_some() { 0.0 } else { wide(s.id) };
            if snap {
                (s.width, s.speed, s.born) = (to, 0.0, false);
            } else if s.born {
                // a spring that is a little loose: the tab opens past its width and settles, and the ones beside it give way
                let (k, c) = (SPRING_K, 2.0 * SPRING_DAMPING * SPRING_K.sqrt());
                let mut left = dt;
                while left > 0.0 {
                    let h = left.min(1.0 / 240.0);
                    s.speed += (-k * (s.width - to) - c * s.speed) * h;
                    s.width = (s.width + s.speed * h).max(0.0);
                    left -= h;
                }
                if (to - s.width).abs() < 0.6 && s.speed.abs() < 12.0 {
                    (s.width, s.speed, s.born) = (to, 0.0, false);
                }
            } else {
                s.width += (to - s.width) * part;
                if (to - s.width).abs() < 0.6 {
                    s.width = to;
                }
            }
        }
        self.seats.retain(|s| s.left.is_none() || s.width > 0.0);
    }

    /// Where each seat is now (a tab that changed places starts from where it was); true while any of them moves.
    fn stand(&mut self, from: f32, wide: &dyn Fn(u32) -> f32, dt: f32, snap: bool) -> bool {
        let mut x = from;
        let mut moving = false;
        let ease = (-PACE * dt).exp();
        for s in &mut self.seats {
            if s.x.is_finite() && !snap {
                s.shift = if (s.shift * ease).abs() < 0.6 { 0.0 } else { s.shift * ease };
            } else {
                s.shift = 0.0;
            }
            s.x = x;
            x += s.width;
            moving |= s.shift != 0.0 || s.width != if s.left.is_some() { 0.0 } else { wide(s.id) };
        }
        moving
    }

    /// The tabs of the single panel, between `from` and `to`: the one in front is wide and left empty, for the address
    /// field to be drawn in (its place is the second value); the rest are small.
    pub fn draw_compact(&mut self, ui: &mut Ui<'_>, [from, to]: [f32; 2], icons: &Icons) -> (Drawn, [f32; 4]) {
        self.rects.clear();
        let mut out = Drawn::default();
        let ink = ui.ink;
        self.turn = (self.turn + ui.dt().min(0.05) * 1.1).fract();
        let front = self.current().id;
        let panel = self.panel;
        let inset = panel.inset();
        let [wide, small] = compact_widths(to - from - PLUS, self.list.len().max(1), panel);
        let width = move |id: u32| if id == front { wide } else { small };
        let snap = self.still || std::mem::replace(&mut self.room, [from, to]) != [from, to];
        let dt = ui.dt().min(1.0 / 30.0);
        if !ui.held {
            self.drag = None;
        }
        let mut held = None;
        if let Some(d) = &mut self.drag {
            d.moved |= (ui.mouse[0] - d.from).abs() > 6.0;
            if d.moved {
                held = Some((d.id, (ui.mouse[0] - d.grab).clamp(from, (to - PLUS - small).max(from))));
            }
        }
        if let Some((id, x)) = held {
            // it stands after those whose middle it has passed
            let middle = x + width(id) / 2.0;
            let place = self.seats.iter().filter(|s| s.id != id && s.left.is_none() && s.x + s.width / 2.0 < middle).count();
            self.move_to(id, place);
            out.moving = true;
        }
        self.seat(&width, dt, snap);
        out.moving |= self.stand(from, &width, dt, snap);
        let height = panel.height - 2.0 * inset;
        for s in self.seats.iter().filter(|s| s.left.is_some()) {
            let r = [s.x, inset, (s.width - GAP).max(0.0), height];
            let faded = (s.width / small.max(1.0)).clamp(0.0, 1.0);
            if r[2] > 8.0 {
                ui.fill(r, ui.corner(height / 2.0), ink, 0.07 * faded);
            }
        }
        let places: Vec<[f32; 4]> = self.list.iter().map(|t| self.seats.iter().find(|s| s.id == t.id && s.left.is_none()).map_or([from, inset, 0.0, height], |s| [s.x + s.shift, inset, (s.width - GAP).max(0.0), height])).collect();
        let over = (0..self.list.len()).find(|&i| ui.hit(places[i]));
        let mut front_place = [from, inset, 0.0, height];
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_by_key(|&i| held.is_some_and(|(id, _)| id == self.list[i].id));
        for i in order {
            let t = &self.list[i];
            let r = match held {
                Some((id, x)) if id == t.id => [x, inset, (width(id) - GAP).max(0.0), height],
                _ => places[i],
            };
            if r[2] < 1.0 {
                continue;
            }
            if held.is_some_and(|(id, _)| id == t.id) {
                if let Some(s) = self.seats.iter_mut().find(|s| s.id == t.id && s.left.is_none()) {
                    s.shift = r[0] - s.x;
                }
            }
            self.rects.push((t.id, r));
            if t.id == front {
                front_place = r;
                continue;
            }
            let hov = over == Some(i);
            if self.glass {
                ui.glass(r, height / 2.0, 0.7);
                if hov {
                    ui.fill(r, height / 2.0, ink, 0.1);
                }
            } else {
                ui.plate(r, height / 2.0, false, hov);
            }
            ui.push_clip(r);
            let mid = r[1] + r[3] / 2.0;
            let narrow = r[2] < 62.0;
            let closable = hov && !narrow;
            let x = if narrow { r[0] + r[2] / 2.0 } else { r[0] + 17.0 };
            if t.loading {
                let accent = ui.accent;
                spinner(ui, [x, mid], self.turn, accent);
                out.moving = true;
            } else {
                icons.draw(ui, &t.uri, [x, mid], 16.0, if t.own == Some(Own::Settings) { "settings" } else { "globe" }, 0.65);
            }
            if !narrow {
                let room = r[2] - if closable { 58.0 } else { 40.0 };
                if room > 8.0 {
                    let name = fit(ui, name_of(t).as_str(), 12.5, false, room);
                    ui.text_raw(r[0] + 30.0, mid + 4.4, &name, 12.5, false, ink, 0.78, Align::Left);
                }
            }
            if closable {
                if round_button(ui, r[0] + r[2] - 17.0, mid, "x", Round::ink(18.0).glyph(12.0)) {
                    out.clicked = Some(Click::Close(t.id));
                    ui.pop_clip();
                    continue;
                }
            }
            ui.pop_clip();
            if hov && ui.click {
                self.drag = Some(Drag { id: t.id, grab: ui.mouse[0] - r[0], from: ui.mouse[0], moved: false });
                out.clicked = Some(Click::Show(i));
            }
        }
        let end = self.seats.iter().map(|s| s.width).sum::<f32>() + from;
        let plus = [end.min(to - PLUS + 4.0) + 2.0, panel.height / 2.0 - 14.0, 28.0, 28.0];
        let on_plus = ui.hit(plus);
        if round_button(ui, plus[0] + 14.0, plus[1] + 14.0, "plus", Round::ink(28.0).glyph(16.0)) {
            out.clicked = Some(Click::New);
        }
        out.used = over.is_some() || on_plus;
        (out, front_place)
    }

    /// The top row; the tabs stay between `from` and `to` (the window's buttons are outside).
    pub fn draw(&mut self, ui: &mut Ui<'_>, [from, to]: [f32; 2], scale: f32, c: Colors, icons: &Icons) -> Drawn {
        self.rects.clear();
        let mut out = Drawn::default();
        let ink = ui.ink;
        self.turn = (self.turn + ui.dt().min(0.05) * 1.1).fract();
        let each = ((to - from - AFTER) / self.list.len().max(1) as f32).clamp(28.0, WIDEST);
        // a window that changes size is not a reason to glide
        let snap = self.still || std::mem::replace(&mut self.room, [from, to]) != [from, to];
        let dt = ui.dt().min(1.0 / 30.0);
        let height = STRIP - TOP;
        // a held tab follows the pointer and the others make room
        if !ui.held {
            self.drag = None;
        }
        let end = from + (self.list.len().max(1) - 1) as f32 * each;
        let mut held = None;
        if let Some(d) = &mut self.drag {
            d.moved |= (ui.mouse[0] - d.from).abs() > 6.0;
            if d.moved {
                let x = (ui.mouse[0] - d.grab).clamp(from, end.max(from));
                held = Some((d.id, x));
            }
        }
        if let Some((id, x)) = held {
            self.move_to(id, ((x - from) / each).round() as usize);
            out.moving = true;
        }
        self.seat(&|_| each, dt, snap);
        out.moving |= self.stand(from, &|_| each, dt, snap);
        let end_of_row = self.seats.iter().map(|s| s.width).sum::<f32>() + from;
        // closed tabs, fading as they shrink
        for s in self.seats.iter().filter(|s| s.left.is_some()) {
            let r = [s.x, TOP, s.width, height];
            let faded = (s.width / each).clamp(0.0, 1.0);
            let Some((uri, name)) = &s.left else { continue };
            if r[2] > 34.0 {
                ui.push_clip(r);
                ui.fill([r[0] + 3.0, r[1] + 1.0, r[2] - 6.0, r[3] - 6.0], ui.corner(8.0), ink, 0.07 * faded);
                icons.draw(ui, uri, [r[0] + 19.0, r[1] + r[3] / 2.0 - 1.0], 16.0, "globe", 0.5 * faded);
                if r[2] > 56.0 {
                    let name = fit(ui, name, 13.0, false, r[2] - 40.0);
                    ui.text_raw(r[0] + 32.0, r[1] + r[3] / 2.0 + 3.6, &name, 13.0, false, ink, 0.7 * faded, Align::Left);
                }
                ui.pop_clip();
            }
        }
        let places: Vec<[f32; 4]> = self.list.iter().map(|t| self.seats.iter().find(|s| s.id == t.id && s.left.is_none()).map_or([from, TOP, 0.0, height], |s| [s.x + s.shift, TOP, s.width, height])).collect();
        let over = (0..self.list.len()).find(|&i| ui.hit(places[i]));
        // (the held one last, over its neighbours)
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_by_key(|&i| held.is_some_and(|(id, _)| id == self.list[i].id));
        let usual_ink = ink;
        for i in order {
            ui.ink = usual_ink;
            let t = &self.list[i];
            let r = match held {
                Some((id, x)) if id == t.id => [x, TOP, each, height],
                _ => places[i],
            };
            if r[2] < 1.0 {
                continue;
            }
            // let go, it glides from the pointer to its place
            if held.is_some_and(|(id, _)| id == t.id) {
                if let Some(s) = self.seats.iter_mut().find(|s| s.id == t.id && s.left.is_none()) {
                    s.shift = r[0] - s.x;
                }
            }
            self.rects.push((t.id, r));
            let front = i == self.at;
            let hov = over == Some(i);
            // (a tab behind may be in the colour its page asked for, and is written on to read on that)
            let page_tint = t.theme.filter(|_| self.page_colours && !front).map(|p| p.map(|v| v as f32 / 255.0));
            let page_tint = page_tint.map(|base| crate::look::apart(base, &[c.frame, c.bar], 0.1));
            let ink = page_tint.map_or(usual_ink, |base| crate::look::tinted(base).1);
            // (icons and buttons take the ink of the ui: for this tab it is the one that reads on its colour)
            ui.ink = ink;
            if front && c.glass.is_some() {
                // a piece of glass of its own, standing free over the toolbar
                let pane = [r[0] + 2.0, r[1], (r[2] - 4.0).max(0.0), r[3] - 4.0];
                ui.glass(pane, ui.corner(11.0), 1.0);
                ui.fill(pane, ui.corner(11.0), c.bar, 0.35);
            } else if front {
                // rounded above, running into the toolbar below
                let curve = ui.corner(CURVE);
                ui.push_clip([r[0], r[1], r[2], r[3]]);
                ui.fill([r[0], r[1], r[2], r[3] + curve], curve, c.bar, 1.0);
                ui.pop_clip();
                self.flares.draw(ui, [r[0], r[2]], STRIP, curve, scale, c.bar);
            } else if let Some(base) = page_tint {
                // a tab behind, in the colour its page asked for (a little lighter under the pointer)
                let base = crate::look::apart(base, &[c.frame, c.bar], 0.1);
                let ground = if hov { [0, 1, 2].map(|k| base[k] + (if crate::look::light(base) { -0.06 } else { 0.08 })) } else { base };
                ui.fill([r[0] + 3.0, r[1] + 1.0, r[2] - 6.0, r[3] - 6.0], ui.corner(8.0), ground, 1.0);
            } else {
                widgets::list_row(ui, [r[0] + 3.0, r[1] + 1.0, r[2] - 6.0, r[3] - 6.0], ui.corner(8.0), 0x7ab0_0000 + t.id as u64, hov, false);
                // a line between two tabs that have no shape of their own
                let next = i + 1;
                if !hov && next != self.at && over != Some(next) && !(self.page_colours && t.theme.is_some()) {
                    ui.fill([r[0] + r[2] - 0.5, r[1] + 8.0, 1.0, r[3] - 18.0], 0.5, ink, 0.22);
                }
            }
            // what is in a tab that is still growing stays inside it, and shows as it grows
            let appear = (r[2] / each).clamp(0.0, 1.0).powi(2);
            ui.push_clip([r[0], r[1], r[2], r[3]]);
            let mid = r[1] + r[3] / 2.0 - 1.0;
            let narrow = r[2] < 62.0;
            let closable = if narrow { front } else { front || hov || r[2] > 96.0 };
            let close = if narrow { [r[0] + r[2] / 2.0 - 9.0, mid - 9.0, 18.0, 18.0] } else { [r[0] + r[2] - 28.0, mid - 9.0, 18.0, 18.0] };
            if !(narrow && closable) {
                let x = if narrow { r[0] + r[2] / 2.0 } else { r[0] + 19.0 };
                if t.loading {
                    let accent = ui.accent;
                    spinner(ui, [x, mid], self.turn, accent);
                    out.moving = true;
                } else {
                    icons.draw(ui, &t.uri, [x, mid], 16.0, if t.own == Some(Own::Settings) { "settings" } else { "globe" }, (if front { 0.7 } else { 0.5 }) * appear);
                }
            }
            if !narrow {
                let name = name_of(t);
                let room = r[2] - if closable { 62.0 } else { 40.0 };
                if room > 8.0 {
                    let name = fit(ui, &name, 13.0, false, room);
                    ui.text_raw(r[0] + 32.0, mid + 4.6, &name, 13.0, false, ink, (if front { 0.95 } else { 0.72 }) * appear, Align::Left);
                }
            }
            if closable {
                if round_button(ui, close[0] + 9.0, mid, "x", Round::ink(18.0).glyph(12.0)) {
                    out.clicked = Some(Click::Close(t.id));
                    ui.pop_clip();
                    continue;
                }
            }
            ui.pop_clip();
            if hov && ui.click {
                self.drag = Some(Drag { id: t.id, grab: ui.mouse[0] - r[0], from: ui.mouse[0], moved: false });
                if !front {
                    out.clicked = Some(Click::Show(i));
                }
            }
        }
        ui.ink = usual_ink;
        let plus = [end_of_row + 8.0, TOP + 2.0, 28.0, 28.0];
        let on_plus = ui.hit(plus);
        if round_button(ui, plus[0] + 14.0, plus[1] + 14.0, "plus", Round::ink(28.0).glyph(16.0)) {
            out.clicked = Some(Click::New);
        }
        out.used = over.is_some() || on_plus;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_tab_springs_open_a_little_past_its_width_and_settles() {
        let mut t = Tabs::default();
        t.add();
        let wide = |_: u32| 200.0;
        let dt = 1.0 / 60.0;
        t.seat(&wide, dt, false);
        t.add();
        let (mut most, mut frames) = (0.0f32, 0);
        loop {
            t.seat(&wide, dt, false);
            t.stand(0.0, &wide, dt, false);
            let w = t.seats.last().unwrap().width;
            most = most.max(w);
            frames += 1;
            if w == 200.0 || frames > 300 {
                break;
            }
        }
        assert!(most > 205.0 && most < 240.0, "it goes a little past: {most}");
        assert!(frames > 8 && frames < 120, "it takes a moment and no more: {frames} frames");
        assert_eq!(t.seats.last().unwrap().width, 200.0);
        assert!(!t.seats.last().unwrap().born);
    }

    #[test]
    fn a_dragged_tab_keeps_the_front() {
        let mut t = Tabs::default();
        (t.add(), t.add(), t.add());
        t.at = 1;
        t.move_to(1, 2);
        assert_eq!(t.list.iter().map(|t| t.id).collect::<Vec<_>>(), [2, 3, 1]);
        assert_eq!(t.current().id, 2);
    }

    #[test]
    fn the_panel_shares_its_room() {
        let usual = Panel::default();
        assert_eq!(compact_widths(1000.0, 1, usual), [720.0, 0.0]);
        let [front, small] = compact_widths(1000.0, 4, usual);
        assert!(front >= 260.0 && small <= 200.0 && front + 3.0 * small <= 1000.5);
        let [front, small] = compact_widths(700.0, 20, usual);
        assert!(front >= 160.0 && small == 36.0);
        assert_eq!(compact_widths(1000.0, 4, Panel { icons_only: true, ..usual }), [720.0, 40.0]);
    }

    #[test]
    fn tabs_come_and_go() {
        let mut t = Tabs::default();
        t.current();
        assert_eq!((t.add(), t.add()), (1, 2));
        assert_eq!((t.list.len(), t.at), (2, 1));
        t.step(true);
        assert_eq!(t.at, 0);
        t.insert(1000000, true);
        assert_eq!((t.list[1].id, t.at), (1000000, 0));
        t.insert(1000001, false);
        assert_eq!(t.current().id, 1000001);
        t.remove(1);
        assert_eq!(t.current().id, 1000001);
        t.remove(1000001);
        assert_eq!(t.current().id, 1000000);
        t.remove(2);
        assert_eq!(t.current().id, 1000000);
    }
}
