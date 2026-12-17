//! The patch board, after Blender's node editor: a canvas that is dragged about and zoomed, nodes with a coloured head,
//! named sockets and their numbers on them. A wire is drawn from either end and picked up again at its input; Ctrl-drag
//! over the canvas cuts wires; right click or Shift+A adds a block.

use super::*;
use crate::blocks::{self, Step, Template};

/// sizes on the canvas, before the zoom
const WIDE: f32 = 196.0;
const TITLE: f32 = 28.0;
const LINE: f32 = 24.0;
const FOOT: f32 = 8.0;
const SOCKET: f32 = 6.0;

type Channel = Option<&'static str>;

/// A socket: the box, whether it gives, which channel (none: all of them).
type Socket = (usize, bool, Channel);

enum Holding {
    Nothing,
    /// the canvas, at where the pointer took it
    View([f32; 2]),
    /// a node, by where on it the pointer is
    Node(u32, [f32; 2]),
    /// a wire with one end on a socket: node number, gives, channel
    Wire(u32, bool, Channel),
    /// a value being dragged: the node, which of its rows, the pointer and the value at the start
    Value(u32, usize, f32, f32),
    /// the way the knife went
    Knife(Vec<[f32; 2]>),
}

pub struct Patch {
    /// where the user put each node, by [`place_key`]
    places: HashMap<String, [f32; 2]>,
    /// where the canvas is, and how large it is shown
    view: [f32; 2],
    zoom: f32,
    holding: Holding,
    chosen: Option<u32>,
    /// the add menu, where it was asked for
    menu: Option<[f32; 2]>,
    /// where the next new block is to stand
    place_next: Option<[f32; 2]>,
    /// nodes showing left and right by themselves
    apart: HashSet<u32>,
    /// each block's steps, by its node name
    steps: HashMap<String, Vec<(Step, f32)>>,
    own: Vec<Template>,
    /// a block being made
    making: Option<Template>,
    loaded: bool,
}

impl Default for Patch {
    fn default() -> Patch {
        Patch { places: HashMap::new(), view: [0.0; 2], zoom: 1.0, holding: Holding::Nothing, chosen: None, menu: None, place_next: None, apart: HashSet::new(), steps: HashMap::new(), own: Vec::new(), making: None, loaded: false }
    }
}

/// A node on the canvas: a program or device, or a block's input and output together.
struct Item {
    node: Node,
    key: String,
    /// where wires arrive and leave (node numbers)
    takes: Option<u32>,
    gives: Option<u32>,
    block: bool,
}

/// A number on a node that is dragged.
struct Row {
    label: &'static str,
    value: f32,
    least: f32,
    most: f32,
    unit: &'static str,
}

fn places_file() -> Option<std::path::PathBuf> {
    duck_setting().map(|f| f.with_file_name("mixer-patch.tsv"))
}

fn place_key(n: &Node) -> String {
    format!("{:?}:{}", n.kind, who::Who::id(n))
}

/// Whether the segments a-b and c-d cross.
fn crosses(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let side = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn head_colour(item: &Item) -> [f32; 3] {
    let c: u32 = if item.block {
        0x6b4a9e
    } else {
        match item.node.kind {
            Kind::Playing => 0x9a4a30,
            Kind::Source => 0x8c3552,
            Kind::Recording => 0x8a6a28,
            Kind::Sink => 0x2f6a55,
        }
    };
    [16, 8, 0].map(|s| ((c >> s) & 255) as f32 / 255.0)
}

impl Patch {
    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.own = blocks::own();
        let text = places_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        for line in text.lines() {
            let mut p = line.split('\t');
            if let (Some(k), Some(x), Some(y)) = (p.next(), p.next().and_then(|v| v.parse().ok()), p.next().and_then(|v| v.parse().ok())) {
                match k {
                    "@view" => self.view = [x, y],
                    "@zoom" => self.zoom = f32::clamp(x, 0.4, 2.0),
                    _ => {
                        self.places.insert(k.to_string(), [x, y]);
                    }
                }
            }
        }
    }

    fn save(&self) {
        let Some(f) = places_file() else { return };
        let mut rows: Vec<_> = self.places.iter().collect();
        rows.sort_by(|a, b| a.0.cmp(b.0));
        let mut text: String = rows.iter().map(|(k, p)| format!("{k}\t{}\t{}\n", p[0], p[1])).collect();
        text += &format!("@view\t{}\t{}\n@zoom\t{}\t0\n", self.view[0], self.view[1], self.zoom);
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, text);
    }
}

impl Mixer {
    fn items(&self) -> Vec<Item> {
        let wires = self.g.wires();
        let mut nodes: Vec<&Node> = self.g.nodes.values().collect();
        nodes.sort_by_key(|n| (n.name.to_lowercase(), n.serial));
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut out = Vec::new();
        for n in nodes {
            let block = n.key.starts_with(blocks::PREFIX);
            if fx::parse(&n.key).is_some() || (block && n.key.ends_with(".out")) || (self.g.unplugged(n) && !wires.iter().any(|w| w.1 == n.id)) {
                continue;
            }
            let (takes, gives) = if block {
                let end = format!("{}.out", n.key);
                (Some(n.id), self.g.nodes.values().find(|o| o.key == end).map(|o| o.id))
            } else if n.kind.gives() {
                (None, Some(n.id))
            } else {
                (Some(n.id), None)
            };
            // (two streams of one program have a place each)
            let key = place_key(n);
            let times = seen.entry(key.clone()).or_insert(0);
            let key = if *times == 0 { key } else { format!("{key}#{times}") };
            *times += 1;
            out.push(Item { node: n.clone(), key, takes, gives, block });
        }
        out
    }

    fn rows(&mut self, item: &Item) -> Vec<Row> {
        let n = &item.node;
        if item.block {
            let steps = self.patch.steps.entry(n.key.clone()).or_insert_with(|| blocks::steps(&n.key));
            return steps.iter().map(|&(s, value)| Row { label: s.label(), value, least: s.range().0, most: s.range().1, unit: s.range().3 }).collect();
        }
        if self.gone.contains(&n.id) {
            return Vec::new();
        }
        let most = self.who.limit(n);
        let value = self.held.filter(|h| h.0 == n.id).map_or(n.volume, |h| h.1).clamp(0.0, most) * 100.0;
        vec![Row { label: "Volume", value, least: 0.0, most: most * 100.0, unit: "%" }]
    }

    fn set_row(&mut self, item: &Item, row: usize, value: f32) {
        let n = &item.node;
        if item.block {
            let Some(steps) = self.patch.steps.get_mut(&n.key) else { return };
            let Some(s) = steps.get_mut(row) else { return };
            if (s.1 - value).abs() < 0.5 {
                return;
            }
            s.1 = value;
            let steps = steps.clone();
            self.ask(Deed::Tune(n.id, n.key.clone(), n.name.clone(), steps, row));
        } else {
            let v = value / 100.0;
            self.held = Some((n.id, v));
            let b = balance(&n.levels);
            if b.abs() < 0.02 {
                self.ask(Deed::Volume(n.id, v));
            } else {
                let [l, r] = leaning(v, b);
                self.ask(Deed::Channels(n.id, l, r));
            }
        }
    }

    pub(super) fn patch_key(&mut self, key: Key, mods: KeyMods) {
        if !self.patching {
            return;
        }
        match key {
            Key::Delete | Key::Backspace | Key::Char('x') => {
                let block = self.patch.chosen.and_then(|id| self.g.nodes.get(&id)).filter(|n| n.key.starts_with(blocks::PREFIX));
                if let Some(n) = block {
                    self.ask(Deed::Remove(n.key.clone()));
                }
            }
            Key::Char('A') => self.patch.menu = Some([f32::NAN, 0.0]),
            Key::Char('a') if mods.shift => self.patch.menu = Some([f32::NAN, 0.0]),
            // back to where everything started, at its own size
            Key::Home => (self.patch.view, self.patch.zoom) = ([0.0; 2], 1.0),
            Key::Esc => (self.patch.menu, self.patch.making) = (None, None),
            _ => {}
        }
    }

    pub(super) fn draw_patch(&mut self, ui: &mut Ui<'_>, area: [f32; 4], host: &mut Host) {
        self.patch.load();
        let (ink, accent, mouse) = (ui.ink, ui.accent, ui.mouse);
        let over = |r: [f32; 4]| mouse[0] >= r[0] && mouse[0] < r[0] + r[2] && mouse[1] >= r[1] && mouse[1] < r[1] + r[3];
        // what floats over the canvas takes the pointer first
        let floating = self.floating(ui, area);
        let here = over(area) && !floating;

        if here && ui.scroll != 0.0 {
            let z = (self.patch.zoom * (-ui.scroll * 0.0025).exp()).clamp(0.4, 2.0);
            let k = z / self.patch.zoom;
            // the point under the pointer stays
            self.patch.view = [0, 1].map(|i| mouse[i] - area[i] - (mouse[i] - area[i] - self.patch.view[i]) * k);
            self.patch.zoom = z;
            ui.scroll = 0.0;
            self.patch.save();
        }
        let (z, view) = (self.patch.zoom, self.patch.view);
        let screen = move |p: [f32; 2]| [area[0] + view[0] + p[0] * z, area[1] + view[1] + p[1] * z];
        let world = move |p: [f32; 2]| [(p[0] - area[0] - view[0]) / z, (p[1] - area[1] - view[1]) / z];

        ui.push_clip(area);
        ui.fill(area, 0.0, if ui.dark { [0.09; 3] } else { [0.82; 3] }, 0.92);
        let gap = 24.0 * z;
        let mut x = area[0] + view[0].rem_euclid(gap);
        while x < area[0] + area[2] {
            let mut y = area[1] + view[1].rem_euclid(gap);
            while y < area[1] + area[3] {
                ui.fill([x, y, 2.0, 2.0], 1.0, ink, 0.12);
                y += gap;
            }
            x += gap;
        }

        let items = self.items();
        let rows: Vec<Vec<Row>> = items.iter().map(|i| self.rows(i)).collect();
        // left and right: a program that plays two, a device that has two
        let stereo: Vec<bool> = items.iter().map(|i| i.node.levels.len() == 2 || i.block).collect();
        let port_wires = self.g.port_wires();
        let sockets = |me: &Self, i: usize, gives: bool| -> Vec<Channel> {
            let there = if gives { items[i].gives } else { items[i].takes };
            match there {
                None => Vec::new(),
                Some(_) if stereo[i] && me.patch.apart.contains(&items[i].node.id) => vec![Some("FL"), Some("FR")],
                Some(_) => vec![None],
            }
        };
        let socket_lists: Vec<[Vec<Channel>; 2]> = (0..items.len()).map(|i| [sockets(self, i, false), sockets(self, i, true)]).collect();
        let high = |i: usize| TITLE + (socket_lists[i][0].len() + socket_lists[i][1].len() + rows[i].len()) as f32 * LINE + FOOT;

        // a node seen for the first time takes a free place in its column, and keeps it
        let mut fresh = false;
        for (i, item) in items.iter().enumerate() {
            if self.patch.places.contains_key(&item.key) {
                continue;
            }
            let p = match self.patch.place_next.filter(|_| item.block) {
                Some(p) => {
                    self.patch.place_next = None;
                    p
                }
                None => {
                    let x = if item.block { 300.0 } else if item.gives.is_some() { 24.0 } else { 576.0 };
                    let taken = |y: f32| items.iter().enumerate().any(|(j, o)| self.patch.places.get(&o.key).is_some_and(|p| (p[0] - x).abs() < WIDE && y < p[1] + high(j) + LINE && p[1] < y + high(i) + LINE));
                    let mut y = 50.0;
                    while taken(y) {
                        y += 12.0;
                    }
                    [x, y]
                }
            };
            self.patch.places.insert(item.key.clone(), p);
            fresh = true;
        }
        if fresh {
            self.patch.save();
        }

        let rects: Vec<[f32; 4]> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let p = screen(self.patch.places.get(&item.key).copied().unwrap_or_default());
                [p[0], p[1], WIDE * z, high(i) * z]
            })
            .collect();
        // where each socket is: outputs above, inputs under them, as Blender has it
        let spot = |i: usize, gives: bool, ch: Channel| -> Option<[f32; 2]> {
            let [takes, outs] = &socket_lists[i];
            let list = if gives { outs } else { takes };
            let at = list.iter().position(|c| *c == ch).or_else(|| (!list.is_empty()).then_some(0))?;
            let line = if gives { at } else { outs.len() + at };
            let r = rects[i];
            Some([if gives { r[0] + r[2] } else { r[0] }, r[1] + (TITLE + (line as f32 + 0.5) * LINE) * z])
        };
        let from_of = |id: u32| items.iter().position(|i| i.gives == Some(id));
        let to_of = |id: u32| items.iter().position(|i| i.takes == Some(id));
        let side = |ch: &str| -> Channel { if ch == "FL" { Some("FL") } else if ch == "FR" { Some("FR") } else { None } };

        // the wires, one for each pair of sockets
        let mut wires: Vec<((u32, Channel), (u32, Channel), [f32; 2], [f32; 2])> = Vec::new();
        for (from, from_ch, to, to_ch) in &port_wires {
            let (Some(a), Some(b)) = (from_of(*from), to_of(self.shown(*to))) else { continue };
            let fc = if socket_lists[a][1].len() > 1 { side(from_ch) } else { None };
            let tc = if socket_lists[b][0].len() > 1 { side(to_ch) } else { None };
            if wires.iter().any(|w| w.0 == (*from, fc) && w.1 == (*to, tc)) {
                continue;
            }
            if let (Some(pa), Some(pb)) = (spot(a, true, fc), spot(b, false, tc)) {
                wires.push(((*from, fc), (*to, tc), pa, pb));
            }
        }
        // a channel wired where the other is not is shown by itself
        let wired = self.g.channel_wires();
        for (i, item) in items.iter().enumerate() {
            if let Some(id) = item.gives.filter(|_| stereo[i] && !item.block) {
                let to = |ch: &str| wired.iter().filter(|w| w.0 == id && w.2 == ch).map(|w| w.1).collect::<Vec<_>>();
                let (l, r) = (to("FL"), to("FR"));
                if !l.is_empty() && !r.is_empty() && l != r {
                    self.patch.apart.insert(item.node.id);
                }
            }
        }

        let mut moving = false;
        for &((from, _), _, a, b) in &wires {
            let n = self.g.nodes.get(&from);
            let running = n.is_some_and(|n| n.running && !n.muted);
            moving |= running;
            let colour = from_of(from).map_or(ink, |i| tint(&items[i].node));
            link_line(ui, a, b, colour, z, running.then_some(self.flow));
        }

        // the nodes, the chosen one last so that it lies on top
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_key(|&i| Some(items[i].node.id) == self.patch.chosen);
        let top_node = order.iter().rev().copied().find(|&i| here && over(rects[i]));
        let socket_at: Option<Socket> = (0..items.len())
            .flat_map(|i| socket_lists[i][1].iter().map(move |c| (i, true, *c)).chain(socket_lists[i][0].iter().map(move |c| (i, false, *c))))
            .find(|&(i, gives, ch)| here && spot(i, gives, ch).is_some_and(|p| (p[0] - mouse[0]).hypot(p[1] - mouse[1]) <= (SOCKET + 5.0) * z));
        let mut button: Option<(usize, &'static str)> = None;
        let mut value_at: Option<(usize, usize)> = None;
        for &i in &order {
            let (item, r) = (&items[i], rects[i]);
            let n = &item.node;
            let gone = self.gone.contains(&n.id);
            let chosen = self.patch.chosen == Some(n.id);
            if chosen {
                ui.fill([r[0] - 2.0, r[1] - 2.0, r[2] + 4.0, r[3] + 4.0], 10.0 * z, accent, 1.0);
            }
            ui.fill([r[0], r[1] + 3.0, r[2], r[3]], 9.0 * z, [0.0; 3], 0.25);
            ui.fill(r, 8.0 * z, if ui.dark { [0.19; 3] } else { [0.93; 3] }, if gone { 0.6 } else { 0.98 });
            ui.fill([r[0], r[1], r[2], TITLE * z], 8.0 * z, head_colour(item), if gone { 0.4 } else { 1.0 });
            ui.fill([r[0], r[1] + (TITLE - 8.0) * z, r[2], 8.0 * z], 0.0, head_colour(item), if gone { 0.4 } else { 1.0 });
            let mut tools = 0.0;
            // the head's buttons: take off (a block), mute, left and right
            let mut tool = |ui: &mut Ui<'_>, what: &'static str, glyph: &str, lit: bool| {
                let at = [r[0] + r[2] - (tools + 14.0) * z - 4.0 * z, r[1] + TITLE * z / 2.0];
                let zone = [at[0] - 10.0 * z, at[1] - 10.0 * z, 20.0 * z, 20.0 * z];
                let hot = top_node == Some(i) && over(zone);
                if hot || lit {
                    ui.fill(zone, 5.0 * z, [1.0; 3], if hot { 0.28 } else { 0.16 });
                }
                ui.glyph(at[0], at[1], 12.0 * z, glyph, [1.0; 3], 0.95);
                if hot {
                    button = Some((i, what));
                }
                tools += 22.0;
            };
            if item.block {
                tool(ui, "remove", "x", false);
            }
            if !gone {
                tool(ui, "mute", if n.muted { "volume-x" } else { "volume-2" }, n.muted);
            }
            if stereo[i] {
                tool(ui, "apart", "cable", self.patch.apart.contains(&n.id));
            }
            let title = self.web.get(&n.id).map_or_else(|| n.name.clone(), |t| t.title.clone());
            let title = fit(ui, &title, 12.0, true, (r[2] / z - tools - 24.0) * z / z);
            ui.text_raw(r[0] + 9.0 * z, r[1] + 18.5 * z, &title, 12.0 * z, true, [1.0; 3], 0.96, Align::Left);
            let [takes, outs] = &socket_lists[i];
            let named = |ch: Channel, gives: bool| match ch {
                Some("FL") => tr("Left"),
                Some(_) => tr("Right"),
                None if gives => tr("Output"),
                None => tr("Input"),
            };
            for (gives, list) in [(true, outs), (false, takes)] {
                for &ch in list {
                    let Some(p) = spot(i, gives, ch) else { continue };
                    let said = named(ch, gives);
                    let (tx, align) = if gives { (p[0] - 13.0 * z, Align::Right) } else { (p[0] + 13.0 * z, Align::Left) };
                    ui.text_raw(tx, p[1] + 4.0 * z, &said, 11.5 * z, false, ink, 0.85, align);
                }
            }
            for (k, row) in rows[i].iter().enumerate() {
                let y = r[1] + (TITLE + (outs.len() + takes.len() + k) as f32 * LINE) * z;
                let bar = [r[0] + 9.0 * z, y + 2.0 * z, r[2] - 18.0 * z, (LINE - 4.0) * z];
                let held = matches!(self.patch.holding, Holding::Value(id, at, ..) if id == n.id && at == k);
                let hot = top_node == Some(i) && over(bar) && socket_at.is_none();
                ui.fill(bar, 5.0 * z, ink, if hot || held { 0.18 } else { 0.11 });
                let part = ((row.value - row.least) / (row.most - row.least).max(0.001)).clamp(0.0, 1.0);
                if part > 0.0 {
                    ui.fill([bar[0], bar[1], (bar[2] * part).max(6.0 * z), bar[3]], 5.0 * z, accent, 0.55);
                }
                ui.text_raw(bar[0] + 8.0 * z, bar[1] + 14.0 * z, &tr(row.label), 11.0 * z, false, ink, 0.95, Align::Left);
                ui.text_raw(bar[0] + bar[2] - 8.0 * z, bar[1] + 14.0 * z, &format!("{:.0} {}", row.value, row.unit), 11.0 * z, false, ink, 0.95, Align::Right);
                if hot {
                    value_at = Some((i, k));
                    ui.want_cursor(Cursor::Pointer);
                }
            }
            if let Some(level) = self.meters.level(n.id).filter(|l| *l > 0.0) {
                ui.fill([r[0] + 8.0 * z, r[1] + r[3] - 4.0 * z, (r[2] - 16.0 * z) * level, 2.0 * z], 1.0, tint(n), 0.95);
            }
        }
        for i in 0..items.len() {
            for (gives, list) in [(true, &socket_lists[i][1]), (false, &socket_lists[i][0])] {
                for &ch in list {
                    let Some(p) = spot(i, gives, ch) else { continue };
                    let big = if socket_at == Some((i, gives, ch)) { SOCKET + 2.0 } else { SOCKET } * z;
                    ui.fill([p[0] - big - 1.5, p[1] - big - 1.5, (big + 1.5) * 2.0, (big + 1.5) * 2.0], big + 1.5, [0.05; 3], 0.9);
                    ui.fill([p[0] - big, p[1] - big, big * 2.0, big * 2.0], big, tint(&items[i].node), 1.0);
                }
            }
        }

        // ---- the pointer ----
        if here && ui.right_click && top_node.is_none() {
            self.patch.menu = Some(mouse);
        }
        if here && ui.click {
            ui.click = false;
            self.patch.menu = None;
            if let Some((i, gives, ch)) = socket_at {
                let node = if gives { items[i].gives } else { items[i].takes };
                // a wired input is picked up: the wire comes off and follows the pointer from its other end
                let there = (!gives).then(|| wires.iter().find(|w| Some(w.1 .0) == node && w.1 .1 == ch)).flatten();
                match there {
                    Some(&(from, to, ..)) => {
                        self.ask(Deed::Unlink(from.0, from.1, to.0, to.1));
                        self.patch.holding = Holding::Wire(from.0, true, from.1);
                    }
                    None => self.patch.holding = node.map_or(Holding::Nothing, |n| Holding::Wire(n, gives, ch)),
                }
            } else if let Some((i, what)) = button {
                let n = &items[i].node;
                match what {
                    "remove" => self.ask(Deed::Remove(n.key.clone())),
                    "mute" => self.ask(Deed::Mute(n.id, !n.muted)),
                    _ => {
                        if !self.patch.apart.remove(&n.id) {
                            self.patch.apart.insert(n.id);
                        } else if let Some(id) = items[i].gives {
                            // joined again: both go where the first went
                            if let Some((_, to, _)) = self.g.channel_wires().into_iter().find(|w| w.0 == id) {
                                self.ask(Deed::Join(id, to));
                            }
                        }
                    }
                }
            } else if let Some((i, k)) = value_at {
                self.patch.chosen = Some(items[i].node.id);
                self.patch.holding = Holding::Value(items[i].node.id, k, mouse[0], rows[i][k].value);
            } else if let Some(i) = top_node {
                self.patch.chosen = Some(items[i].node.id);
                let p = world(mouse);
                let at = self.patch.places.get(&items[i].key).copied().unwrap_or_default();
                self.patch.holding = Holding::Node(items[i].node.id, [p[0] - at[0], p[1] - at[1]]);
            } else if ui.mods.ctrl {
                self.patch.holding = Holding::Knife(vec![mouse]);
            } else {
                self.patch.chosen = None;
                self.patch.holding = Holding::View([mouse[0] - view[0], mouse[1] - view[1]]);
            }
        }

        match std::mem::replace(&mut self.patch.holding, Holding::Nothing) {
            Holding::Nothing => {}
            Holding::View(at) if ui.held => {
                self.patch.view = [mouse[0] - at[0], mouse[1] - at[1]];
                self.patch.holding = Holding::View(at);
                moving = true;
            }
            Holding::Node(id, at) if ui.held => {
                if let Some(item) = items.iter().find(|i| i.node.id == id) {
                    let p = world(mouse);
                    self.patch.places.insert(item.key.clone(), [(p[0] - at[0]).round(), (p[1] - at[1]).round()]);
                    self.patch.holding = Holding::Node(id, at);
                    moving = true;
                }
            }
            Holding::Value(id, k, x, start) if ui.held => {
                if let Some(i) = items.iter().position(|i| i.node.id == id) {
                    if let Some(row) = rows[i].get(k) {
                        // the whole range over the bar's width; with Shift a tenth as fast
                        let speed = if ui.mods.shift { 0.1 } else { 1.0 };
                        let v = start + (mouse[0] - x) / ((WIDE - 18.0) * z) * (row.most - row.least) * speed;
                        self.set_row(&items[i], k, v.clamp(row.least, row.most).round());
                        self.patch.holding = Holding::Value(id, k, x, start);
                        ui.want_cursor(Cursor::Pointer);
                    }
                }
            }
            Holding::Knife(mut way) if ui.held => {
                if way.last().is_none_or(|p| (p[0] - mouse[0]).hypot(p[1] - mouse[1]) > 6.0) {
                    way.push(mouse);
                }
                for w in way.windows(2) {
                    stroke(ui, w[0], w[1], 2.0, [0.95, 0.35, 0.3], 1.0);
                }
                self.patch.holding = Holding::Knife(way);
                moving = true;
            }
            Holding::Knife(way) => {
                for &(from, to, a, b) in &wires {
                    let along: Vec<[f32; 2]> = (0..=40).map(|i| curve(a, b, i as f32 / 40.0)).collect();
                    if way.windows(2).any(|k| along.windows(2).any(|s| crosses(k[0], k[1], s[0], s[1]))) {
                        self.ask(Deed::Unlink(from.0, from.1, to.0, to.1));
                    }
                }
            }
            Holding::Wire(id, gives, ch) => {
                let start = (if gives { from_of(id) } else { to_of(id) }).and_then(|i| spot(i, gives, ch).map(|p| (i, p)));
                if let Some((i, p)) = start {
                    if ui.held {
                        let (a, b) = if gives { (p, mouse) } else { (mouse, p) };
                        link_line(ui, a, b, tint(&items[i].node), z, None);
                        self.patch.holding = Holding::Wire(id, gives, ch);
                        moving = true;
                    } else {
                        // onto a socket of the other sort, or anywhere on a node that has one
                        let onto = socket_at.filter(|s| s.1 != gives).or_else(|| {
                            let j = top_node?;
                            let list = &socket_lists[j][usize::from(!gives)];
                            list.first().map(|c| (j, !gives, *c))
                        });
                        if let Some((j, _, other)) = onto.filter(|o| o.0 != i) {
                            if let Some(there) = if gives { items[j].takes } else { items[j].gives } {
                                let (from, to) = if gives { ((id, ch), (there, other)) } else { ((there, other), (id, ch)) };
                                self.ask(Deed::Link(from.0, from.1, to.0, to.1));
                            }
                        }
                    }
                }
            }
            // let go of the canvas or a node: where they are is kept
            Holding::View(_) | Holding::Node(..) => self.patch.save(),
            Holding::Value(..) => {}
        }
        ui.pop_clip();
        self.floating_draw(ui, area);

        let listen: Vec<meters::Target> = items.iter().filter(|i| !i.block && matches!(i.node.kind, Kind::Playing | Kind::Sink) && i.node.running && !self.gone.contains(&i.node.id)).map(|i| (i.node.id, i.node.serial, i.node.kind == Kind::Sink)).collect();
        self.meters.sync(&listen);
        host.redraw |= moving || self.duck.quiet();
    }

    /// The add menu's and the block maker's frames: whether the pointer is over one.
    fn floating(&self, ui: &Ui<'_>, area: [f32; 4]) -> bool {
        ui.hit(add_button(area)) || self.menu_frame(ui, area).is_some_and(|r| ui.hit(r)) || self.patch.making.is_some() && ui.hit(maker_frame(area))
    }

    fn menu_frame(&self, ui: &Ui<'_>, area: [f32; 4]) -> Option<[f32; 4]> {
        let mut at = self.patch.menu?;
        if at[0].is_nan() {
            at = ui.mouse;
        }
        let lines = blocks::built_in().len() + self.patch.own.len() + 2;
        let (w, h) = (210.0, lines as f32 * 28.0 + 16.0);
        Some([at[0].min(area[0] + area[2] - w - 4.0).max(area[0]), at[1].min(area[1] + area[3] - h - 4.0).max(area[1]), w, h])
    }

    fn floating_draw(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let ink = ui.ink;
        if let Some(r) = self.menu_frame(ui, area) {
            // (asked for by a key: it stays where the pointer was then)
            if self.patch.menu.is_some_and(|m| m[0].is_nan()) {
                self.patch.menu = Some([r[0], r[1]]);
            }
            let world = [(r[0] - area[0] - self.patch.view[0]) / self.patch.zoom, (r[1] - area[1] - self.patch.view[1]) / self.patch.zoom];
            ui.fill(r, 10.0, if ui.dark { [0.14; 3] } else { [0.97; 3] }, 0.99);
            ui.text(r[0] + 14.0, r[1] + 24.0, "Add", 12.0, true, ink, 0.55, Align::Left);
            let mut y = r[1] + 36.0;
            let mut chose = None;
            let mut forget = None;
            let all = blocks::built_in().into_iter().map(|t| (t, false)).chain(self.patch.own.iter().cloned().map(|t| (t, true)));
            for (at, (t, own)) in all.enumerate() {
                let line = [r[0] + 6.0, y, r[2] - 12.0, 26.0];
                let cross = [line[0] + line[2] - 24.0, y + 2.0, 22.0, 22.0];
                if ui.hit(line) {
                    ui.fill(line, 6.0, ui.accent, 0.35);
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        if own && ui.hit(cross) {
                            forget = Some(at - blocks::built_in().len());
                        } else {
                            chose = Some(t.clone());
                        }
                        ui.click = false;
                    }
                }
                let name = if own { t.name.clone() } else { tr(&t.name).into_owned() };
                ui.text_raw(line[0] + 10.0, y + 17.0, &name, 12.5, false, ink, 0.95, Align::Left);
                if own {
                    ui.glyph(cross[0] + 11.0, cross[1] + 11.0, 11.0, "x", ink, 0.6);
                }
                y += 28.0;
            }
            let line = [r[0] + 6.0, y, r[2] - 12.0, 26.0];
            if ui.hit(line) {
                ui.fill(line, 6.0, ui.accent, 0.35);
                ui.want_cursor(Cursor::Pointer);
            }
            ui.text(line[0] + 10.0, y + 17.0, "Make your own…", 12.5, true, ink, 0.95, Align::Left);
            if ui.click && ui.hit(line) {
                self.patch.making = Some(Template { name: "My block".into(), steps: Vec::new() });
                self.patch.menu = None;
                ui.click = false;
            }
            if let Some(i) = forget {
                self.patch.own.remove(i);
                blocks::save(&self.patch.own);
            }
            if let Some(t) = chose {
                self.patch.place_next = Some([world[0].round(), world[1].round()]);
                self.ask(Deed::Add(t));
                self.patch.menu = None;
            }
        }
        if let Some(t) = self.patch.making.take() {
            self.maker(ui, maker_frame(area), t);
        }
        // the way in for one who does not know the right click
        let add = add_button(area);
        ui.fill(add, 7.0, if ui.dark { [0.2; 3] } else { [0.97; 3] }, 0.96);
        if ui.hit(add) {
            ui.fill(add, 7.0, ui.accent, 0.3);
            ui.want_cursor(Cursor::Pointer);
        }
        ui.glyph(add[0] + 18.0, add[1] + 14.0, 14.0, "plus", ink, 0.9);
        ui.text(add[0] + 32.0, add[1] + 18.0, "Add", 12.5, true, ink, 0.95, Align::Left);
        if ui.click && ui.hit(add) {
            self.patch.menu = Some([add[0], add[1] + 32.0]);
            ui.click = false;
        }
    }

    /// The window for making a block of one's own.
    fn maker(&mut self, ui: &mut Ui<'_>, r: [f32; 4], mut t: Template) {
        let ink = ui.ink;
        ui.fill(r, 12.0, if ui.dark { [0.14; 3] } else { [0.97; 3] }, 0.99);
        let (x, w) = (r[0] + 12.0, r[2] - 24.0);
        let mut y = r[1] + 8.0;
        ui.text(x, y + 16.0, "New block", 12.0, true, ink, 0.55, Align::Left);
        y += 26.0;
        ui.text_field([x, y, w, 26.0], "block-name", &mut t.name);
        y += 34.0;
        let mut remove = None;
        for (i, (step, value)) in t.steps.iter_mut().enumerate() {
            let (least, most, _, unit) = step.range();
            ui.text(x, y + 17.0, step.label(), 11.5, false, ink, 0.8, Align::Left);
            ui.number_field([x + 84.0, y, w - 112.0, 26.0], &format!("step{i}"), value, least, most, unit);
            if round_button(ui, x + w - 11.0, y + 13.0, "x", Round::ink(22.0).glyph(11.0)) {
                remove = Some(i);
            }
            y += 30.0;
        }
        if let Some(i) = remove {
            t.steps.remove(i);
        }
        ui.text(x, y + 14.0, "Add a step", 11.0, false, ink, 0.5, Align::Left);
        y += 22.0;
        let half = (w - 6.0) / 2.0;
        let mut at = 0;
        for step in Step::ALL {
            if step == Step::Denoise && !self.noise {
                continue;
            }
            if ui.button([x + (at % 2) as f32 * (half + 6.0), y + (at / 2) as f32 * 30.0, half, 26.0], &tr(step.label()), false) && t.steps.len() < 6 {
                t.steps.push((step, step.range().2));
            }
            at += 1;
        }
        y += ((at + 1) / 2) as f32 * 30.0 + 10.0;
        if ui.button([x, y, half, 28.0], &tr("Save"), true) && !t.name.trim().is_empty() {
            t.name = t.name.trim().to_string();
            self.patch.own.retain(|o| o.name != t.name);
            self.patch.own.push(t);
            blocks::save(&self.patch.own);
        } else if !ui.button([x + half + 6.0, y, half, 28.0], &tr("Cancel"), false) {
            self.patch.making = Some(t);
        }
    }
}

fn add_button(area: [f32; 4]) -> [f32; 4] {
    [area[0] + 10.0, area[1] + 10.0, 78.0, 28.0]
}

fn maker_frame(area: [f32; 4]) -> [f32; 4] {
    [area[0] + area[2] - 252.0, area[1] + 10.0, 240.0, (area[3] - 20.0).min(440.0)]
}

/// A straight piece of a wire: dots set closer than they are wide.
fn stroke(ui: &mut Ui<'_>, a: [f32; 2], b: [f32; 2], wide: f32, c: [f32; 3], alpha: f32) {
    let half = (wide / 2.0).max(0.8);
    let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / half.max(1.0)).ceil().max(1.0);
    for i in 0..=n as usize {
        let t = i as f32 / n;
        ui.fill([a[0] + (b[0] - a[0]) * t - half, a[1] + (b[1] - a[1]) * t - half, half * 2.0, half * 2.0], half, c, alpha);
    }
}

/// A wire as the node editors draw them: one smooth line with a dark edge, a bright dot running while sound does.
fn link_line(ui: &mut Ui<'_>, a: [f32; 2], b: [f32; 2], colour: [f32; 3], zoom: f32, flow: Option<f32>) {
    let long = ((b[0] - a[0]).abs() + (b[1] - a[1]).abs()).max(1.0);
    let steps = (long / 8.0).clamp(16.0, 64.0) as usize;
    let points: Vec<[f32; 2]> = (0..=steps).map(|i| curve(a, b, i as f32 / steps as f32)).collect();
    for (width, c, alpha) in [(5.0, [0.06; 3], 1.0), (2.6, colour, 1.0)] {
        for p in points.windows(2) {
            stroke(ui, p[0], p[1], width * zoom, c, alpha);
        }
    }
    if let Some(flow) = flow {
        for k in 0..3 {
            let p = curve(a, b, (flow + k as f32 / 3.0).fract());
            let s = 3.0 * zoom;
            ui.fill([p[0] - s, p[1] - s, s * 2.0, s * 2.0], s, [1.0; 3], 0.85);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::crosses;

    #[test]
    fn a_knife_cuts_what_it_crosses() {
        assert!(crosses([0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0]));
        assert!(!crosses([0.0, 0.0], [10.0, 0.0], [0.0, 5.0], [10.0, 5.0]));
    }
}
