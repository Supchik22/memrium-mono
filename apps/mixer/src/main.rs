//! Memrium Mixer: what plays and listens on the left, the devices on the right, and the wires between them. Drag a
//! program's knob to a device and its sound goes there; with Ctrl it goes there too. A wire is cut by its cross.

mod icons;

/// How long a program that fell silent and left stays on the board, greyed.
const LINGER: Duration = Duration::from_secs(20);

/// A stream that has gone: what its card showed, and when it went.
struct Ghost {
    node: Node,
    tab: Option<WebTab>,
    since: Instant,
}

/// What the thread that listens to PipeWire keeps: it sees every change, also those that come and go between two frames.
#[derive(Default)]
struct Board {
    g: Graph,
    gone: Vec<Ghost>,
}

impl Board {
    /// True when a program has just left (the window is to be woken once more when its card expires).
    fn take(&mut self, g: Graph, tabs: &[WebTab], now: Instant) -> bool {
        let matched = sound::match_web(&self.g, tabs);
        let same = |a: &Node, b: &Node| a.kind == b.kind && a.name == b.name && a.hints == b.hints;
        let left: Vec<Ghost> = self.g.nodes.values().filter(|n| n.kind.is_stream() && !g.nodes.contains_key(&n.id)).map(|n| Ghost { node: n.clone(), tab: matched.get(&n.id).cloned(), since: now }).collect();
        let any = !left.is_empty();
        for ghost in left {
            self.gone.retain(|o| !same(&o.node, &ghost.node));
            self.gone.push(ghost);
        }
        // one that came back takes the place of its grey card
        self.gone.retain(|o| now.duration_since(o.since) < LINGER && !g.nodes.values().any(|n| same(n, &o.node)));
        self.g = g;
        any
    }
}

use chebrium::app::{self, App, Config, Decorations, Host, Waker};
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::i18n::tr;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, fit, round_button, Round};
use memrium_core::sound::{self, Graph, Kind, Node, WebTab};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CARD: f32 = 92.0;
const GAP: f32 = 10.0;
const HEAD: f32 = 30.0;
const ROW: f32 = 18.0;

/// What is asked of PipeWire, done by a thread of its own so that the window never waits.
enum Deed {
    Volume(u32, f32),
    Mute(u32, bool),
    Default(u32),
    Move(u32, u32),
    Connect(u32, u32),
    Disconnect(u32, u32),
}

fn worker(deeds: Receiver<Deed>, board: Arc<Mutex<Board>>) {
    while let Ok(first) = deeds.recv() {
        let mut all = vec![first];
        all.extend(deeds.try_iter());
        // (a slider sends many: only the last of each counts)
        let last: HashMap<u32, usize> = all.iter().enumerate().filter_map(|(i, d)| if let Deed::Volume(n, _) = d { Some((*n, i)) } else { None }).collect();
        for (i, deed) in all.into_iter().enumerate() {
            let g = || board.lock().unwrap_or_else(|e| e.into_inner()).g.clone();
            match deed {
                Deed::Volume(n, v) if last.get(&n) == Some(&i) => sound::set_volume(n, v),
                Deed::Volume(..) => {}
                Deed::Mute(n, on) => sound::set_mute(n, on),
                Deed::Default(n) => sound::set_default(n),
                Deed::Move(stream, device) => sound::move_stream(&g(), stream, device),
                Deed::Connect(a, b) => sound::connect(&g(), a, b),
                Deed::Disconnect(a, b) => sound::disconnect(&g(), a, b),
            }
        }
    }
}

struct Mixer {
    shared: Arc<Mutex<Board>>,
    g: Graph,
    /// the grey cards' numbers
    gone: Vec<u32>,
    /// cards showing everything known
    open: HashSet<u32>,
    /// outputs with nothing plugged in are shown too
    all: bool,
    web: BTreeMap<u32, WebTab>,
    icons: icons::Icons,
    deeds: Sender<Deed>,
    waiting: Option<Receiver<Deed>>,
    /// where each card stood at the last frame
    cards: Vec<(u32, [f32; 4])>,
    /// the card a wire is being drawn from
    pulling: Option<u32>,
    /// a volume held by the pointer: what PipeWire says meanwhile is older
    held: Option<(u32, f32)>,
    scroll: f32,
    /// how far along the wires the sound has run
    flow: f32,
}

impl Mixer {
    fn new() -> Mixer {
        let (deeds, waiting) = channel();
        Mixer { shared: Default::default(), g: Graph::default(), gone: Vec::new(), open: HashSet::new(), all: false, web: BTreeMap::new(), icons: Default::default(), deeds, waiting: Some(waiting), cards: Vec::new(), pulling: None, held: None, scroll: 0.0, flow: 0.0 }
    }

    fn ask(&self, d: Deed) {
        let _ = self.deeds.send(d);
    }

    fn take(&mut self) {
        let board = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut g = board.g.clone();
        self.web = sound::match_web(&g, &sound::web_tabs());
        self.gone.clear();
        for ghost in board.gone.iter().filter(|o| o.since.elapsed() < LINGER) {
            self.gone.push(ghost.node.id);
            self.web.extend(ghost.tab.clone().map(|t| (ghost.node.id, t)));
            g.nodes.insert(ghost.node.id, Node { running: false, ..ghost.node.clone() });
        }
        self.g = g;
    }

    /// The cards of one side, in groups with a heading each.
    fn side(&self, left: bool) -> [(&'static str, Vec<Node>); 2] {
        // by name, so that a card keeps its place when its program leaves and comes back
        let of = |k: Kind| {
            let wires = self.g.wires();
            let shown = |n: &Node| self.all || !self.g.unplugged(n) || self.g.is_default(n) || wires.iter().any(|w| w.1 == n.id);
            let mut all: Vec<Node> = self.g.nodes.values().filter(|n| n.kind == k && shown(n)).cloned().collect();
            all.sort_by_key(|n| (n.name.to_lowercase(), n.serial));
            all
        };
        if left {
            [("Playing", of(Kind::Playing)), ("Microphones", of(Kind::Source))]
        } else {
            [("Devices", of(Kind::Sink)), ("Recording", of(Kind::Recording))]
        }
    }

    fn height(&self, n: &Node) -> f32 {
        if self.open.contains(&n.id) && !self.gone.contains(&n.id) {
            CARD + details(&self.g, n).len() as f32 * ROW + 8.0
        } else {
            CARD
        }
    }

    fn card(&mut self, ui: &mut Ui<'_>, r: [f32; 4], n: &Node) {
        let (ink, accent) = (ui.ink, ui.accent);
        let gone = self.gone.contains(&n.id);
        let chosen = self.g.is_default(n);
        // while a wire is drawn, the cards that would take it stand out
        let takes = self.pulling.and_then(|p| self.g.nodes.get(&p)).is_some_and(|p| p.kind.gives() != n.kind.gives() && p.kind.is_stream() != n.kind.is_stream());
        ui.plate(r, 14.0, false, takes && ui.hit(r));
        if takes {
            ui.fill(r, 14.0, accent, if ui.hit(r) { 0.22 } else { 0.08 });
        }
        let glyph = match n.kind {
            Kind::Playing => if n.web { "globe" } else { "music" },
            Kind::Source => "mic",
            Kind::Sink => "volume-2",
            Kind::Recording => "circle-dot",
        };
        let tab = self.web.get(&n.id);
        // a program's own icon (a tab's site's); a device has a drawn one
        let icon = n.kind.is_stream().then(|| self.icons.get(&wanted(n, tab))).flatten();
        match icon {
            Some(p) => ui.picture([r[0] + 10.0, r[1] + 10.0, 34.0, 34.0], &p, [0.0, 0.0, p.w as f32, p.h as f32], 1.0),
            None => {
                ui.fill([r[0] + 12.0, r[1] + 12.0, 30.0, 30.0], 10.0, tint(n), 0.9);
                ui.glyph(r[0] + 27.0, r[1] + 27.0, 16.0, glyph, [1.0; 3], 1.0);
            }
        }
        let name = tab.map_or(n.name.clone(), |t| t.title.clone());
        let detail = if gone { tr("Stopped").into_owned() } else if tab.is_some() { joined(&["Memrium Web".into(), summary(&self.g, n)]) } else if chosen { joined(&[tr("Default device").into_owned(), summary(&self.g, n)]) } else { summary(&self.g, n) };
        let buttons = if n.kind.is_stream() { 72.0 } else { 104.0 };
        let room = r[2] - 52.0 - buttons;
        let name = fit(ui, &name, 13.5, true, room);
        ui.text_raw(r[0] + 52.0, r[1] + 25.0, &name, 13.5, true, ink, 0.95, Align::Left);
        let detail = fit(ui, &detail, 11.5, false, room);
        ui.text_raw(r[0] + 52.0, r[1] + 42.0, &detail, 11.5, false, ink, 0.55, Align::Left);
        if gone {
            // greyed out, with nothing to press: there is no stream to tell anything
            ui.text_raw(r[0] + 52.0, r[1] + 25.0, &name, 13.5, true, ink, 0.95, Align::Left);
            ui.fill(r, 14.0, if ui.dark { [0.16; 3] } else { [0.86; 3] }, 0.62);
            ui.text_raw(r[0] + 52.0, r[1] + 42.0, &detail, 11.5, false, ink, 0.55, Align::Left);
            return;
        }
        let mute = [r[0] + r[2] - 24.0, r[1] + 26.0];
        let silent = match (n.kind, n.muted) {
            (_, true) => "volume-x",
            (Kind::Source | Kind::Recording, false) => "mic",
            (_, false) => "volume-2",
        };
        if round_button(ui, mute[0], mute[1], silent, Round::ink(28.0).glyph(14.0)) {
            self.ask(Deed::Mute(n.id, !n.muted));
        }
        if !n.kind.is_stream() {
            let star = [mute[0] - 32.0, mute[1]];
            if round_button(ui, star[0], star[1], "star", Round::ink(28.0).glyph(14.0)) && !chosen {
                self.ask(Deed::Default(n.id));
            }
            if chosen {
                ui.fill([star[0] - 5.0, star[1] + 11.0, 10.0, 2.0], 1.0, accent, 1.0);
            }
        }
        let info = [mute[0] - if n.kind.is_stream() { 32.0 } else { 64.0 }, mute[1]];
        let open = self.open.contains(&n.id);
        if round_button(ui, info[0], info[1], "info", Round::ink(28.0).glyph(14.0)) && !self.open.remove(&n.id) {
            self.open.insert(n.id);
        }
        if open {
            ui.fill([info[0] - 5.0, info[1] + 11.0, 10.0, 2.0], 1.0, accent, 1.0);
            ui.fill([r[0] + 14.0, r[1] + CARD - 4.0, r[2] - 28.0, 1.0], 0.0, ink, 0.12);
            for (i, (what, value)) in details(&self.g, n).into_iter().enumerate() {
                let y = r[1] + CARD + 12.0 + i as f32 * ROW;
                ui.text(r[0] + 14.0, y, what, 11.5, false, ink, 0.5, Align::Left);
                let value = widgets::fit_start(ui, &value, 11.5, false, r[2] - 130.0);
                ui.text_raw(r[0] + r[2] - 14.0, y, &value, 11.5, false, ink, 0.85, Align::Right);
            }
        }
        let mut v = self.held.filter(|h| h.0 == n.id).map_or(n.volume, |h| h.1).clamp(0.0, 1.0) * 100.0;
        let track = [r[0] + 14.0, r[1] + 58.0, r[2] - 70.0, 24.0];
        if ui.slider_bare(track, &mut v, 0.0, 100.0) {
            self.held = Some((n.id, v / 100.0));
            self.ask(Deed::Volume(n.id, v / 100.0));
        }
        ui.text_raw(r[0] + r[2] - 12.0, r[1] + 74.0, &format!("{:.0}%", v), 12.0, false, ink, if n.muted { 0.4 } else { 0.8 }, Align::Right);
    }

    /// The knob a wire starts or ends at.
    fn knob(r: [f32; 4], gives: bool) -> [f32; 2] {
        [if gives { r[0] + r[2] } else { r[0] }, r[1] + CARD / 2.0]
    }

    fn at(&self, id: u32) -> Option<[f32; 4]> {
        self.cards.iter().find(|c| c.0 == id).map(|c| c.1)
    }
}

fn wanted(n: &Node, tab: Option<&WebTab>) -> icons::Wanted {
    icons::Wanted { site: tab.map_or_else(String::new, |t| t.icon.clone()), names: n.hints.clone() }
}

/// Samples as people say them.
fn bits(format: &str) -> &str {
    match format.get(..3) {
        Some("S16") => "16-bit",
        Some("S24") => "24-bit",
        Some("S32") => "32-bit",
        Some("F32") => "32-bit float",
        _ => format,
    }
}

fn channels(n: u32) -> String {
    match n {
        1 => tr("mono").into_owned(),
        2 => tr("stereo").into_owned(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        0 => String::new(),
        n => chebrium::i18n::trf("{} channels", &[n.to_string()]),
    }
}

fn khz(rate: u32) -> String {
    match rate {
        0 => String::new(),
        r if r % 1000 == 0 => format!("{} kHz", r / 1000),
        r => format!("{:.1} kHz", r as f32 / 1000.0),
    }
}

fn joined(parts: &[String]) -> String {
    parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
}

/// The one line under a card's name: how it is plugged and how it sounds.
fn summary(g: &Graph, n: &Node) -> String {
    let t = &n.tech;
    let how = if n.kind.is_stream() { String::new() } else { g.route(n).map_or_else(|| t.card.and_then(|c| g.cards.get(&c)).map_or_else(String::new, |c| c.bus.to_uppercase()), |r| tr(r).into_owned()) };
    joined(&[how, khz(t.rate), bits(&t.format).to_string(), channels(t.channels)])
}

/// Everything known, a row each.
fn details(g: &Graph, n: &Node) -> Vec<(&'static str, String)> {
    let t = &n.tech;
    let card = t.card.and_then(|c| g.cards.get(&c));
    let mut rows = vec![
        ("Now", tr(if n.running { "playing" } else { "idle" }).into_owned()),
        ("Maker", card.map_or_else(String::new, |c| c.vendor.clone())),
        ("Model", card.map_or_else(String::new, |c| c.product.clone())),
        ("Connection", card.map_or_else(String::new, |c| joined(&[c.bus.to_uppercase(), c.codec.clone()]))),
        ("Socket", g.route(n).map_or_else(String::new, |r| tr(r).into_owned())),
        ("Format", joined(&[bits(&t.format).to_string(), khz(t.rate), channels(t.channels)])),
        ("Delay", t.latency.map_or_else(String::new, |ms| format!("{ms:.1} ms"))),
        ("Stream", t.media.clone()),
        ("Executable", t.binary.clone()),
        ("Protocol", match t.api.as_str() { "pipewire-pulse" => "PulseAudio".into(), other => other.to_string() }),
        ("System name", if n.kind.is_stream() { String::new() } else { n.key.clone() }),
        ("Number", n.id.to_string()),
    ];
    rows.retain(|r| !r.1.is_empty());
    rows
}

/// A colour of its own for each program and device, so that wires can be told apart.
fn tint(n: &Node) -> [f32; 3] {
    const COLOURS: [u32; 8] = [0x3a82f7, 0xe8605a, 0x2fae7a, 0xd9902f, 0x9b6ef3, 0x1fa9bd, 0xd4579b, 0x6f8f3a];
    let hash = n.name.bytes().chain(n.detail.bytes().filter(|_| n.web)).fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let c = COLOURS[hash as usize % COLOURS.len()];
    [16, 8, 0].map(|s| ((c >> s) & 255) as f32 / 255.0)
}

fn curve(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    let pull = ((b[0] - a[0]).abs() * 0.5).max(40.0);
    let (c, d) = ([a[0] + pull, a[1]], [b[0] - pull, b[1]]);
    let u = 1.0 - t;
    [0, 1].map(|i| u * u * u * a[i] + 3.0 * u * u * t * c[i] + 3.0 * u * t * t * d[i] + t * t * t * b[i])
}

/// A wire of dots set close; while sound runs through it, bright ones travel along.
fn wire(ui: &mut Ui<'_>, a: [f32; 2], b: [f32; 2], colour: [f32; 3], flow: Option<f32>) {
    let long = ((b[0] - a[0]).abs() + (b[1] - a[1]).abs()).max(1.0);
    let steps = (long / 2.0).clamp(20.0, 320.0) as usize;
    for i in 0..=steps {
        let p = curve(a, b, i as f32 / steps as f32);
        ui.fill([p[0] - 1.5, p[1] - 1.5, 3.0, 3.0], 1.5, colour, 0.8);
    }
    if let Some(flow) = flow {
        for k in 0..3 {
            let p = curve(a, b, (flow + k as f32 / 3.0).fract());
            ui.fill([p[0] - 3.5, p[1] - 3.5, 7.0, 7.0], 3.5, colour, 1.0);
        }
    }
}

impl App for Mixer {
    fn start(&mut self, waker: Waker) {
        self.icons.start(waker.clone());
        let shared = self.shared.clone();
        if let Some(waiting) = self.waiting.take() {
            let board = shared.clone();
            std::thread::spawn(move || worker(waiting, board));
        }
        std::thread::spawn(move || {
            let seen = sound::watch(|g| {
                let left = shared.lock().unwrap_or_else(|e| e.into_inner()).take(g.clone(), &sound::web_tabs(), Instant::now());
                if left {
                    let later = waker.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(LINGER);
                        later.wake();
                    });
                }
                waker.wake();
                true
            });
            if let Err(e) = seen {
                eprintln!("memrium_mixer: pw-dump: {e}");
            }
        });
    }

    fn tick(&mut self, _: &mut Host) {
        self.take();
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        chrome::resize_borders(ui, host, size);
        let top = chrome::titlebar(ui, host, w, "Mixer");
        let ink = ui.ink;
        if !ui.held {
            self.held = None;
        }
        let side = ((w - 48.0) * 0.38).clamp(220.0, 380.0);
        let area = [0.0, top, w, (h - top - 30.0).max(1.0)];
        let sides = [self.side(true), self.side(false)];
        let tall = |me: &Self, s: &[(&str, Vec<Node>); 2]| s.iter().filter(|g| !g.1.is_empty()).map(|g| HEAD + g.1.iter().map(|n| me.height(n) + GAP).sum::<f32>()).sum::<f32>() + 16.0;
        let empty = self.g.nodes.values().filter(|n| self.g.unplugged(n)).count();
        let more = if empty > 0 { 34.0 } else { 0.0 };
        let content = tall(self, &sides[0]).max(tall(self, &sides[1]) + more);
        let s = widgets::scroll_area(ui, area, content, &mut self.scroll).fence(ui);
        // the cards are placed first: wires go under them, and need to know where they are
        let mut places: Vec<(Node, [f32; 4])> = Vec::new();
        for (at, groups) in sides.iter().enumerate() {
            let x = if at == 0 { 16.0 } else { w - side - 16.0 };
            let mut y = s.y(8.0);
            for (title, nodes) in groups.iter().filter(|g| !g.1.is_empty()) {
                ui.text(x + 4.0, y + 19.0, title, 12.0, true, ink, 0.55, Align::Left);
                y += HEAD;
                for n in nodes {
                    let high = self.height(n);
                    places.push((n.clone(), [x, y, side, high]));
                    y += high + GAP;
                }
            }
        }
        if empty > 0 {
            // under the devices: what was left out
            let y = s.y(8.0) + tall(self, &sides[1]) - 16.0;
            let said = if self.all { tr("Hide empty outputs").into_owned() } else { chebrium::i18n::trf("Show empty outputs ({})", &[empty.to_string()]) };
            let r = [w - side - 16.0, y, side, 28.0];
            let over = ui.hit(r);
            ui.text_raw(r[0] + 4.0, r[1] + 19.0, &said, 12.0, false, ink, if over { 0.95 } else { 0.55 }, Align::Left);
            if over {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    self.all = !self.all;
                    ui.click = false;
                }
            }
        }
        self.cards = places.iter().map(|(n, r)| (n.id, *r)).collect();
        self.flow = (self.flow + ui.dt().min(0.05) * 0.45).fract();
        let mut moving = false;
        let mut cut = None;
        for (from, to) in self.g.wires() {
            let (Some(a), Some(b), Some(n)) = (self.at(from), self.at(to), self.g.nodes.get(&from)) else { continue };
            let running = n.running && !n.muted && self.g.nodes.get(&to).is_some_and(|t| t.running);
            moving |= running;
            let (a, b) = (Mixer::knob(a, true), Mixer::knob(b, false));
            wire(ui, a, b, tint(n), running.then_some(self.flow));
            let middle = curve(a, b, 0.5);
            if self.pulling.is_none() && ui.hit([middle[0] - 16.0, middle[1] - 16.0, 32.0, 32.0]) {
                ui.fill([middle[0] - 12.0, middle[1] - 12.0, 24.0, 24.0], 12.0, [0.85, 0.25, 0.22], 1.0);
                ui.glyph(middle[0], middle[1], 13.0, "x", [1.0; 3], 1.0);
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    cut = Some((from, to));
                    ui.click = false;
                }
            }
        }
        if let Some((a, b)) = cut {
            self.ask(Deed::Disconnect(a, b));
        }
        for (n, r) in &places {
            self.card(ui, *r, n);
            let k = Mixer::knob(*r, n.kind.gives());
            let grab = [k[0] - 14.0, k[1] - 14.0, 28.0, 28.0];
            let over = ui.hit(grab);
            let big = if over { 8.0 } else { 6.0 };
            let colour = if self.gone.contains(&n.id) { [0.45; 3] } else { tint(n) };
            ui.fill([k[0] - big, k[1] - big, big * 2.0, big * 2.0], big, colour, 1.0);
            // only programs can be moved about: a device stays, the wire is drawn from the program's end
            if n.kind.is_stream() && !self.gone.contains(&n.id) {
                if over {
                    ui.want_cursor(Cursor::Pointer);
                }
                if ui.click && (over || ui.hit([r[0], r[1], r[2] - 44.0, 48.0])) {
                    self.pulling = Some(n.id);
                    ui.click = false;
                }
            }
        }
        if let Some(from) = self.pulling {
            let start = self.g.nodes.get(&from).zip(self.at(from));
            match start {
                Some((n, r)) if ui.held => {
                    let k = Mixer::knob(r, n.kind.gives());
                    let (a, b) = if n.kind.gives() { (k, ui.mouse) } else { (ui.mouse, k) };
                    wire(ui, a, b, tint(n), None);
                    moving = true;
                }
                Some((n, _)) => {
                    let onto = self.cards.iter().find(|c| ui.hit(c.1)).and_then(|c| self.g.nodes.get(&c.0));
                    if let Some(to) = onto.filter(|t| !t.kind.is_stream() && t.kind.gives() != n.kind.gives()) {
                        let (a, b) = if n.kind.gives() { (from, to.id) } else { (to.id, from) };
                        self.ask(if ui.mods.ctrl { Deed::Connect(a, b) } else { Deed::Move(from, to.id) });
                    }
                    self.pulling = None;
                }
                None => self.pulling = None,
            }
        }
        s.end(ui);
        if places.is_empty() {
            ui.text(w / 2.0, h / 2.0, "No sound devices found (is PipeWire running?)", 13.0, false, ink, 0.5, Align::Center);
        }
        let hint = tr("Drag a program to a device to play it there. With Ctrl it plays there too. A cross on a wire cuts it.");
        let hint = fit(ui, &hint, 11.5, false, w - 24.0);
        ui.text_raw(w / 2.0, h - 11.0, &hint, 11.5, false, ink, 0.5, Align::Center);
        host.redraw |= moving;
    }
}

fn main() {
    app::run(Config::new("Memrium Mixer", "memrium-mixer").size(900, 600).min_size(620, 360).decorations(Decorations::Client), Mixer::new());
}

/// The window drawn without PipeWire, for looking at (MIXER_SHOT=file.png).
#[cfg(test)]
mod tests {
    use super::*;
    use chebrium::canvas::Canvas;
    use chebrium::soft::{Gfx, SoftDraw};
    use chebrium::style::Style;
    use chebrium::stylesheet::Sheet;
    use chebrium::ui::State;
    use std::fmt::Write;

    #[test]
    fn a_graph_is_drawn() {
        let mut list = String::from("[");
        for (id, class, name, state) in [(1, "Stream/Output/Audio", "Telegram Desktop", "running"), (2, "Stream/Output/Audio", "WebKit", "running"), (3, "Audio/Sink", "Laptop speakers", "running"), (4, "Audio/Sink", "Headphones", "idle"), (5, "Audio/Source", "Microphone", "idle")] {
            let binary = if name == "WebKit" { "WPEWebProcess" } else { name };
            write!(list, r#"{{"id":{id},"type":"PipeWire:Interface:Node","info":{{"state":"{state}","props":{{"media.class":"{class}","node.name":"{name}","application.name":"{name}","application.process.binary":"{binary}","node.description":"{name}","media.name":"Playback Stream"}},"params":{{"Props":[{{"channelVolumes":[0.3,0.3]}}]}}}}}},"#).unwrap();
        }
        list.push_str(r#"{"id":20,"type":"PipeWire:Interface:Link","info":{"output-node-id":1,"input-node-id":3}},{"id":21,"type":"PipeWire:Interface:Link","info":{"output-node-id":2,"input-node-id":4}}]"#);
        let mut app = Mixer::new();
        let mut g = Graph::default();
        g.apply(&serde_json::from_str(&list).unwrap());
        // (the thread is not started here: what it would find is found at once)
        let finder = icons::Finder::new();
        for n in g.nodes.values().filter(|n| n.kind.is_stream()) {
            app.icons.put(wanted(n, None), finder.find(&wanted(n, None)).map(Arc::new));
        }
        // Telegram leaves and stays grey, then comes back and is itself again
        // every kind of card, muted too: an icon that does not exist is a crash only when it is drawn
        let muted = |id: u32, class: &str| format!(r#"{{"id":{id},"type":"PipeWire:Interface:Node","info":{{"props":{{"media.class":"{class}","node.name":"m{id}","node.description":"Muted {id}","application.name":"Muted {id}"}},"params":{{"Props":[{{"mute":true}}]}}}}}}"#);
        let list = format!("[{},{},{}]", muted(6, "Stream/Input/Audio"), muted(7, "Audio/Source"), muted(8, "Audio/Sink"));
        g.apply(&serde_json::from_str(&list).unwrap());
        let t0 = Instant::now();
        let mut board = Board::default();
        board.take(g.clone(), &[], t0);
        let mut without = g.clone();
        without.nodes.remove(&1);
        assert!(board.take(without.clone(), &[], t0) && board.gone.len() == 1);
        board.take(g.clone(), &[], t0 + Duration::from_secs(1));
        assert!(board.gone.is_empty());
        board.take(without.clone(), &[], t0);
        board.take(without.clone(), &[], t0 + LINGER);
        assert!(board.gone.is_empty());
        board.take(g.clone(), &[], Instant::now());
        board.take(without, &[], Instant::now());
        *app.shared.lock().unwrap() = board;
        app.take();
        app.open.insert(3);
        let (w, h) = (900usize, 600usize);
        let (mut state, mut gfx, mut host) = (State::default(), Gfx::new(), Host { scale: 1.0, ..Host::default() });
        host.appearance.dark = true;
        let mut buf = [30u8, 28, 27, 255].repeat(w * h);
        let mut canvas = Canvas::new(&mut buf, w, h);
        let mut draw = SoftDraw::new(&mut canvas, &mut gfx);
        let dt = state.begin_frame();
        let style = Style::new(true, [0.23, 0.55, 1.0]).with_controls(Sheet::memrium().apply(Default::default()));
        let mut ui = Ui::new(&mut draw, &mut state, style, dt);
        app.draw(&mut ui, [w as f32, h as f32], &mut host);
        state.end_frame(false);
        assert_eq!(app.cards.len(), 8);
        if let Ok(path) = std::env::var("MIXER_SHOT") {
            buf.chunks_exact_mut(4).for_each(|px| px.swap(0, 2));
            image::save_buffer(path, &buf, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
        }
    }
}
