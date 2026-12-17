//! Memrium Mixer: what plays and listens on the left, the devices on the right, and the wires between them. Drag a
//! program's knob to a device and its sound goes there; with Ctrl it goes there too. A wire is cut by its cross.

mod blocks;
mod duck;
mod fx;
mod icons;
mod meters;
mod patch;
mod playing;
mod who;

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
use chebrium::input::{Key, KeyMods};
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
/// a row of the open card that is a control, not a line of text
const EXTRA: f32 = 30.0;

/// How many such rows a card has: a name of its own (a program), its limit, a test (an output), the balance (two
/// channels), the channels apart and two rows of effects (a playing program).
fn extras(n: &Node) -> usize {
    usize::from(n.kind.is_stream() && !n.web) + 1 + usize::from(n.kind == Kind::Sink) + usize::from(n.levels.len() == 2) + usize::from(n.kind == Kind::Playing && n.levels.len() == 2) + 2 * usize::from(n.kind == Kind::Playing)
}

/// -1 (left only) .. 1 (right only).
fn balance(levels: &[f32]) -> f32 {
    match levels {
        [l, r] if l.max(*r) > 0.001 => (r - l) / l.max(*r),
        _ => 0.0,
    }
}

/// The two channels of a volume `v` leaning by `b`.
fn leaning(v: f32, b: f32) -> [f32; 2] {
    [v * (1.0 - b).min(1.0), v * (1.0 + b).min(1.0)]
}

/// The two channels of a program that can go their own ways.
const SIDES: [(&str, &str, f32); 2] = [("FL", "L", -13.0), ("FR", "R", 13.0)];

/// What is asked of PipeWire, done by a thread of its own so that the window never waits.
enum Deed {
    Volume(u32, f32),
    Mute(u32, bool),
    Default(u32),
    Move(u32, u32),
    Connect(u32, u32),
    Disconnect(u32, u32),
    Test(u32),
    Channels(u32, f32, f32),
    /// one channel of a program to a device; true: there too
    MoveChannel(u32, &'static str, u32, bool),
    CutChannel(u32, &'static str, u32),
    Join(u32, u32),
    /// the program, the effect to play it through, the device it plays on
    Effect(u32, Option<fx::Effect>, String),
    Denoise(bool),
    /// a block onto the patch board, and one off it
    Add(blocks::Template),
    Remove(String),
    /// a wire between two sockets, each a node or one channel of it
    Link(u32, Option<&'static str>, u32, Option<&'static str>),
    Unlink(u32, Option<&'static str>, u32, Option<&'static str>),
    /// a number of a block: its node, name, title, steps and which
    Tune(u32, String, String, Vec<(blocks::Step, f32)>, usize),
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
                Deed::Channels(n, l, r) => sound::set_channels(n, l, r),
                Deed::MoveChannel(n, ch, d, also) => {
                    sound::move_channel(&g(), n, ch, d, also);
                    tidy(&board);
                }
                Deed::CutChannel(n, ch, d) => sound::cut_channel(&g(), n, ch, d),
                Deed::Join(n, d) => sound::join(&g(), n, d),
                Deed::Effect(stream, effect, device) => set_effect(&board, stream, effect, &device),
                Deed::Denoise(on) => set_denoise(&board, on),
                Deed::Add(t) => {
                    let g = g();
                    blocks::add(&t, |name| g.nodes.values().any(|n| n.key == name));
                }
                Deed::Remove(name) => fx::stop(&name),
                Deed::Link(a, ac, b, bc) => sound::link(&g(), a, ac, b, bc),
                Deed::Unlink(a, ac, b, bc) => {
                    sound::unlink(&g(), a, ac, b, bc);
                    tidy(&board);
                }
                Deed::Tune(n, name, title, steps, i) => blocks::tune(n, &name, &title, &steps, i),
                Deed::Test(d) => {
                    let g = g();
                    std::thread::spawn(move || sound::test_tone(&g, d));
                }
            }
        }
    }
}

/// Waits for a node a chain was to make.
fn appears(board: &Mutex<Board>, name: &str) -> Option<u32> {
    for _ in 0..60 {
        if let Some(n) = board.lock().unwrap_or_else(|e| e.into_inner()).g.nodes.values().find(|n| n.key == name && !n.kind.is_stream()) {
            return Some(n.id);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn set_effect(board: &Mutex<Board>, stream: u32, effect: Option<fx::Effect>, device: &str) {
    let to = match effect {
        Some(e) if fx::start_effect(e, device) => appears(board, &fx::name(e, device)),
        Some(_) => None,
        None => board.lock().unwrap_or_else(|e| e.into_inner()).g.nodes.values().find(|n| n.kind == Kind::Sink && n.key == device).map(|n| n.id),
    };
    let Some(to) = to else { return };
    let g = board.lock().unwrap_or_else(|e| e.into_inner()).g.clone();
    // the chains this program leaves; one nobody else plays through is stopped
    let left: Vec<(u32, String)> = g.wires().into_iter().filter(|w| w.0 == stream && w.1 != to).filter_map(|w| g.nodes.get(&w.1)).filter(|n| fx::parse(&n.key).is_some()).map(|n| (n.id, n.key.clone())).collect();
    sound::move_stream(&g, stream, to);
    for (id, name) in left {
        if !g.wires().iter().any(|w| w.1 == id && w.0 != stream) {
            std::thread::sleep(Duration::from_millis(300));
            fx::stop(&name);
        }
    }
}

/// Stops the effect chains nothing plays through any more.
fn tidy(board: &Mutex<Board>) {
    std::thread::sleep(Duration::from_millis(300));
    let g = board.lock().unwrap_or_else(|e| e.into_inner()).g.clone();
    let wires = g.wires();
    for n in g.nodes.values().filter(|n| fx::parse(&n.key).is_some() && !wires.iter().any(|w| w.1 == n.id)) {
        fx::stop(&n.key);
    }
}

fn set_denoise(board: &Mutex<Board>, on: bool) {
    let g = board.lock().unwrap_or_else(|e| e.into_inner()).g.clone();
    if on {
        let mic = g.nodes.values().find(|n| n.kind == Kind::Source && g.is_default(n) && n.key != fx::DENOISE).or_else(|| g.nodes.values().find(|n| n.kind == Kind::Source && !n.tech.virt));
        let (Some(mic), Some(plugin)) = (mic, fx::noise_plugin()) else { return };
        if fx::start_denoise(&plugin, &mic.key) {
            // programs that take "the microphone" get the clean one
            if let Some(clean) = appears(board, fx::DENOISE) {
                sound::set_default(clean);
            }
        }
    } else if let Some(was) = fx::stop_denoise() {
        if let Some(mic) = g.nodes.values().find(|n| n.key == was) {
            sound::set_default(mic.id);
        }
    }
}

struct Mixer {
    /// the patch board is shown, not the cards
    patching: bool,
    patch: patch::Patch,
    /// programs whose two channels are shown apart
    split: HashSet<u32>,
    /// quiet the rest during calls
    ducking: bool,
    duck: duck::Duck,
    /// the outputs chains play on: the chain's node, the device's
    through: HashMap<u32, u32>,
    /// the noise filter is here
    noise: bool,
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
    pulling: Option<(u32, Option<&'static str>)>,
    /// a volume held by the pointer: what PipeWire says meanwhile is older
    held: Option<(u32, f32)>,
    scroll: f32,
    /// how far along the wires the sound has run
    flow: f32,
    who: who::Who,
    players: Option<playing::Players>,
    meters: meters::Meters,
}

impl Mixer {
    fn new() -> Mixer {
        let (deeds, waiting) = channel();
        Mixer { patching: false, patch: Default::default(), split: HashSet::new(), ducking: duck_setting().is_some_and(|f| f.exists()), duck: Default::default(), through: HashMap::new(), noise: fx::noise_plugin().is_some(), shared: Default::default(), g: Graph::default(), gone: Vec::new(), open: HashSet::new(), all: false, web: BTreeMap::new(), icons: Default::default(), deeds, waiting: Some(waiting), cards: Vec::new(), pulling: None, held: None, scroll: 0.0, flow: 0.0, who: who::Who::new(), players: None, meters: Default::default() }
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
        self.who.apply(&mut g.nodes);
        // a program or device louder than its limit is turned down (while the Mixer is open)
        for n in g.nodes.values().filter(|n| !self.gone.contains(&n.id)) {
            let limit = self.who.limit(n);
            if n.volume > limit + 0.01 && self.held.is_none_or(|h| h.0 != n.id) {
                let _ = self.deeds.send(Deed::Volume(n.id, limit));
            }
        }
        self.through = g.nodes.values().filter_map(|n| Some((n.id, fx::parse(&n.key)?.1))).filter_map(|(id, device)| Some((id, g.nodes.values().find(|d| d.kind == Kind::Sink && d.key == device)?.id))).collect();
        // channels wired to different places are shown apart
        let wired = g.channel_wires();
        for n in g.nodes.values().filter(|n| n.kind == Kind::Playing && n.levels.len() == 2) {
            let to = |ch: &str| wired.iter().filter(|w| w.0 == n.id && w.2 == ch).map(|w| w.1).collect::<Vec<_>>();
            let (l, r) = (to("FL"), to("FR"));
            if !l.is_empty() && !r.is_empty() && l != r {
                self.split.insert(n.id);
            }
        }
        self.g = g;
        drop(board);
        self.ducked();
    }

    /// Turns the rest down while a call speaks.
    fn ducked(&mut self) {
        let sets = if self.ducking {
            let calls = self.calls();
            let speaking = calls.iter().any(|id| self.meters.level(*id).is_some_and(|l| l > duck::SPEAKS));
            let others: Vec<(u32, Vec<f32>)> = self.g.nodes.values().filter(|n| n.kind == Kind::Playing && !calls.contains(&n.id) && !self.gone.contains(&n.id)).map(|n| (n.id, n.levels.clone())).collect();
            self.duck.step(speaking, Instant::now(), &others)
        } else {
            self.duck.release()
        };
        if !sets.is_empty() {
            self.duck.keep();
            for (id, levels) in sets {
                self.set_levels(id, &levels);
            }
        }
    }

    /// The playing programs that also record: calls.
    fn calls(&self) -> Vec<u32> {
        let listens: HashSet<&str> = self.g.nodes.values().filter(|n| n.kind == Kind::Recording && !self.gone.contains(&n.id)).map(|n| n.tech.binary.as_str()).filter(|b| !b.is_empty()).collect();
        self.g.nodes.values().filter(|n| n.kind == Kind::Playing && listens.contains(n.tech.binary.as_str())).map(|n| n.id).collect()
    }

    fn set_levels(&self, id: u32, levels: &[f32]) {
        match levels {
            [l, r] => self.ask(Deed::Channels(id, *l, *r)),
            [v, ..] => self.ask(Deed::Volume(id, *v)),
            [] => {}
        }
    }

    /// The effect a program plays through and the device behind it.
    fn effect_of(&self, id: u32) -> (Option<fx::Effect>, Option<String>) {
        for (_, to) in self.g.wires().into_iter().filter(|w| w.0 == id) {
            let Some(n) = self.g.nodes.get(&to) else { continue };
            return match fx::parse(&n.key) {
                Some((e, device)) => (Some(e), Some(device.to_string())),
                None => (None, Some(n.key.clone())),
            };
        }
        (None, None)
    }

    /// Where a wire to `device` is drawn to: a chain's wires go to the device behind it.
    fn shown(&self, device: u32) -> u32 {
        self.through.get(&device).copied().unwrap_or(device)
    }

    /// The cards of one side, in groups with a heading each.
    fn side(&self, left: bool) -> [(&'static str, Vec<Node>); 2] {
        // by name, so that a card keeps its place when its program leaves and comes back
        let of = |k: Kind| {
            let wires = self.g.wires();
            let shown = |n: &Node| fx::parse(&n.key).is_none() && !(n.key.starts_with(blocks::PREFIX) && n.kind.is_stream()) && (self.all || !self.g.unplugged(n) || self.g.is_default(n) || wires.iter().any(|w| w.1 == n.id));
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
            CARD + details(&self.g, n).len() as f32 * ROW + 8.0 + extras(n) as f32 * EXTRA
        } else {
            CARD
        }
    }

    fn card(&mut self, ui: &mut Ui<'_>, r: [f32; 4], n: &Node) {
        let (ink, accent) = (ui.ink, ui.accent);
        let gone = self.gone.contains(&n.id);
        let chosen = self.g.is_default(n);
        // while a wire is drawn, the cards that would take it stand out
        let takes = self.pulling.and_then(|p| self.g.nodes.get(&p.0)).is_some_and(|p| p.kind.gives() != n.kind.gives() && p.kind.is_stream() != n.kind.is_stream());
        ui.plate(r, 14.0, false, takes && ui.hit(r));
        if takes {
            ui.fill(r, 14.0, accent, if ui.hit(r) { 0.22 } else { 0.08 });
        }
        let glyph = match n.kind {
            Kind::Playing => if n.web { "globe" } else { "music" },
            Kind::Recording => "circle-dot",
            Kind::Source | Kind::Sink => device_glyph(&self.g, n),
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
        let playing = self.players.as_ref().filter(|_| n.kind == Kind::Playing && !n.web).and_then(|p| playing::of(&p.lock().unwrap_or_else(|e| e.into_inner()), n));
        let detail = if gone { tr("Stopped").into_owned() } else if let Some(line) = playing { line } else if tab.is_some() { joined(&["Memrium Web".into(), summary(&self.g, n)]) } else if chosen { joined(&[tr("Default device").into_owned(), summary(&self.g, n)]) } else { summary(&self.g, n) };
        let buttons = if n.kind.is_stream() { 72.0 } else { 104.0 };
        let room = r[2] - 52.0 - buttons;
        // a long name takes two lines, and the line under it makes room
        let (name, more) = lines(ui, &name, 13.5, room);
        let name_y = if more.is_some() { r[1] + 21.0 } else { r[1] + 25.0 };
        let detail = if more.is_some() { String::new() } else { fit(ui, &detail, 11.5, false, room) };
        let draw_text = |ui: &mut Ui<'_>| {
            ui.text_raw(r[0] + 52.0, name_y, &name, 13.5, true, ink, 0.95, Align::Left);
            if let Some(more) = &more {
                ui.text_raw(r[0] + 52.0, name_y + 16.0, more, 13.5, true, ink, 0.95, Align::Left);
            }
            ui.text_raw(r[0] + 52.0, r[1] + 42.0, &detail, 11.5, false, ink, 0.55, Align::Left);
        };
        draw_text(ui);
        if gone {
            // greyed out, with nothing to press: there is no stream to tell anything
            ui.fill(r, 14.0, if ui.dark { [0.16; 3] } else { [0.86; 3] }, 0.62);
            draw_text(ui);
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
            let mut y = r[1] + CARD + 12.0 + details(&self.g, n).len() as f32 * ROW;
            if n.kind.is_stream() && !n.web {
                // a program that tells nothing of itself ("java") can be named by hand
                ui.text(r[0] + 14.0, y + 6.0, "Called", 11.5, false, ink, 0.5, Align::Left);
                let mut called = self.who.label(n).map_or_else(|| n.name.clone(), str::to_string);
                if ui.text_field([r[0] + 80.0, y - 4.0, r[2] - 94.0, 26.0], &format!("called{}", n.id), &mut called) {
                    self.who.set_label(n, &called);
                    self.take();
                }
                y += EXTRA;
            }
            if n.levels.len() == 2 {
                let b = balance(&n.levels);
                let said = if b.abs() < 0.02 { "Centre".to_string() } else { format!("{} {:.0}", if b < 0.0 { "L" } else { "R" }, b.abs() * 100.0) };
                ui.text(r[0] + 14.0, y + 6.0, "Balance", 11.5, false, ink, 0.5, Align::Left);
                let mut at = (b + 1.0) * 50.0;
                if ui.slider_bare([r[0] + 80.0, y - 3.0, r[2] - 148.0, 24.0], &mut at, 0.0, 100.0) {
                    let mut b = at / 50.0 - 1.0;
                    if b.abs() < 0.06 {
                        b = 0.0;
                    }
                    let [l, right] = leaning(n.volume, b);
                    self.ask(Deed::Channels(n.id, l, right));
                }
                ui.text_raw(r[0] + r[2] - 14.0, y + 14.0, &said, 11.5, false, ink, 0.8, Align::Right);
                y += EXTRA;
            }
            if n.kind == Kind::Playing && n.levels.len() == 2 {
                ui.text(r[0] + 14.0, y + 6.0, "Channels", 11.5, false, ink, 0.5, Align::Left);
                let apart = self.split.contains(&n.id);
                if ui.button([r[0] + 80.0, y - 4.0, 150.0, 26.0], &tr(if apart { "Join left and right" } else { "Left and right apart" }), false) {
                    if apart {
                        self.split.remove(&n.id);
                        let first = self.g.channel_wires().into_iter().find(|w| w.0 == n.id);
                        if let Some((_, to, _)) = first {
                            self.ask(Deed::Join(n.id, to));
                        }
                    } else {
                        self.split.insert(n.id);
                    }
                }
                y += EXTRA;
            }
            if n.kind == Kind::Playing {
                let (on, device) = self.effect_of(n.id);
                ui.text(r[0] + 14.0, y + 6.0, "Effect", 11.5, false, ink, 0.5, Align::Left);
                let wide = (r[2] - 94.0 - 8.0) / 3.0;
                for (i, effect) in std::iter::once(None).chain(fx::Effect::ALL.map(Some)).enumerate() {
                    let at = [r[0] + 80.0 + (i % 3) as f32 * (wide + 4.0), y - 4.0 + (i / 3) as f32 * EXTRA, wide, 26.0];
                    let label = tr(effect.map_or("None", fx::Effect::label));
                    if ui.button(at, &label, effect == on) && effect != on {
                        // (with no wire of its own yet: the usual output)
                        let device = device.clone().unwrap_or_else(|| self.g.default_sink.clone());
                        self.ask(Deed::Effect(n.id, effect, device));
                    }
                }
                y += 2.0 * EXTRA;
            }
            // the loudest it may be: less keeps ears safe, more boosts a quiet one
            ui.text(r[0] + 14.0, y + 6.0, "Loudest", 11.5, false, ink, 0.5, Align::Left);
            let mut limit = self.who.limit(n) * 100.0;
            if ui.number_field([r[0] + 80.0, y - 4.0, 90.0, 26.0], &format!("limit{}", n.id), &mut limit, 10.0, 150.0, "%") {
                self.who.set_limit(n, limit / 100.0);
                self.take();
            }
            y += EXTRA;
            if n.kind == Kind::Sink {
                ui.text(r[0] + 14.0, y + 6.0, "Test", 11.5, false, ink, 0.5, Align::Left);
                if ui.button([r[0] + 80.0, y - 4.0, 150.0, 26.0], &tr("Play a sound here"), false) {
                    self.ask(Deed::Test(n.id));
                }
            }
        }
        // how loud it is this moment, along the card's foot
        if let Some(level) = self.meters.level(n.id) {
            let foot = [r[0] + 14.0, r[1] + CARD - 8.0, r[2] - 28.0, 3.0];
            ui.fill(foot, 1.5, ink, 0.10);
            if level > 0.0 && !n.muted {
                let colour = if level > 0.95 { [0.85, 0.25, 0.22] } else { tint(n) };
                ui.fill([foot[0], foot[1], (foot[2] * level).max(3.0), foot[3]], 1.5, colour, 0.95);
            }
        }
        let limit = self.who.limit(n);
        let mut v = self.held.filter(|h| h.0 == n.id).map_or(n.volume, |h| h.1).clamp(0.0, limit) * 100.0;
        let track = [r[0] + 14.0, r[1] + 58.0, r[2] - 70.0, 24.0];
        if ui.slider_bare(track, &mut v, 0.0, limit * 100.0) {
            self.held = Some((n.id, v / 100.0));
            let b = balance(&n.levels);
            if b.abs() < 0.02 {
                self.ask(Deed::Volume(n.id, v / 100.0));
            } else {
                let [l, right] = leaning(v / 100.0, b);
                self.ask(Deed::Channels(n.id, l, right));
            }
        }
        ui.text_raw(r[0] + r[2] - 12.0, r[1] + 74.0, &format!("{:.0}%", v), 12.0, false, ink, if n.muted { 0.4 } else { 0.8 }, Align::Right);
    }

    /// The two switches at the foot, the hint in what is left.
    fn foot(&mut self, ui: &mut Ui<'_>, w: f32, h: f32, said: &str) {
        let ink = ui.ink;
        let mut x = 16.0;
        let mut switch = |ui: &mut Ui<'_>, x: &mut f32, label: &str, on: bool| {
            let mut v = on;
            ui.toggle(*x, h - 28.0, &mut v);
            let said = tr(label);
            ui.text_raw(*x + 52.0, h - 11.0, &said, 12.0, false, ink, 0.85, Align::Left);
            *x += 52.0 + ui.measure_raw(&said, 12.0, false) + 22.0;
            v != on
        };
        if switch(ui, &mut x, "Quiet the rest during calls", self.ducking) {
            self.ducking = !self.ducking;
            if let Some(f) = duck_setting() {
                if self.ducking {
                    let _ = f.parent().map(std::fs::create_dir_all);
                    let _ = std::fs::write(f, "");
                } else {
                    let _ = std::fs::remove_file(f);
                }
            }
            self.ducked();
        }
        let clean = self.g.nodes.values().any(|n| n.key == fx::DENOISE);
        if self.noise && switch(ui, &mut x, "Clean microphone", clean) {
            self.ask(Deed::Denoise(!clean));
        }
        let hint = tr(said);
        if w - x > 300.0 {
            let hint = fit(ui, &hint, 11.5, false, w - x - 20.0);
            ui.text_raw(w - 16.0, h - 11.0, &hint, 11.5, false, ink, 0.5, Align::Right);
        }
    }

    /// The knob a wire starts or ends at.
    fn knob(r: [f32; 4], gives: bool) -> [f32; 2] {
        [if gives { r[0] + r[2] } else { r[0] }, r[1] + CARD / 2.0]
    }

    fn at(&self, id: u32) -> Option<[f32; 4]> {
        self.cards.iter().find(|c| c.0 == id).map(|c| c.1)
    }
}

/// A name in the room it has: all of it on a line, or on two, the second one cut short with an ellipsis.
fn lines(ui: &mut Ui<'_>, text: &str, size: f32, room: f32) -> (String, Option<String>) {
    if ui.measure_raw(text, size, true) <= room {
        return (text.to_string(), None);
    }
    let words: Vec<&str> = text.split(' ').collect();
    let mut first = String::new();
    let mut used = 0;
    for w in &words {
        let next = if first.is_empty() { (*w).to_string() } else { format!("{first} {w}") };
        if ui.measure_raw(&next, size, true) > room {
            break;
        }
        first = next;
        used += 1;
    }
    if first.is_empty() {
        // one word wider than the line: cut it where it stops fitting, the rest goes on
        let mut cut = String::new();
        for c in text.chars() {
            if ui.measure_raw(&format!("{cut}{c}"), size, true) > room {
                break;
            }
            cut.push(c);
        }
        let rest: String = text.chars().skip(cut.chars().count()).collect();
        return (cut, Some(fit(ui, &rest, size, true, room)));
    }
    let rest = words[used..].join(" ");
    (first, Some(fit(ui, &rest, size, true, room)))
}

fn on_a_plug(g: &Graph, n: &Node) -> bool {
    n.tech.card.and_then(|c| g.cards.get(&c)).is_some_and(|c| c.bus == "usb" || c.bus == "bluetooth")
}

/// The picture of a device by what it is: a virtual cable is not a microphone, headphones are not speakers.
fn device_glyph(g: &Graph, n: &Node) -> &'static str {
    let source = n.kind == Kind::Source;
    let t = &n.tech;
    if t.virt {
        return if source { "audio-lines" } else { "cable" };
    }
    let words = format!("{} {} {} {}", t.form, t.icon, g.route(n).unwrap_or(""), n.name).to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| words.contains(w));
    if n.hdmi.is_some() || has(&["hdmi", "displayport", "display port"]) {
        "tv"
    } else if has(&["webcam"]) {
        "webcam"
    } else if has(&["headset", "hands-free", "handsfree"]) {
        "headset"
    } else if has(&["headphone"]) {
        "headphones"
    } else if source && has(&["microphone", " mic"]) {
        "mic"
    } else if has(&["handset", "smartphone"]) {
        "smartphone"
    } else if has(&["speaker", "lineout", "line out"]) && !source {
        "speaker"
    } else if has(&["microphone", " mic"]) {
        "mic"
    } else if on_a_plug(g, n) && g.nodes.values().any(|o| o.tech.card == t.card && o.kind == Kind::Sink) && g.nodes.values().any(|o| o.tech.card == t.card && o.kind == Kind::Source) {
        // a USB or Bluetooth card that both plays and records is a headset
        "headset"
    } else if t.card.and_then(|c| g.cards.get(&c)).is_some_and(|c| c.bus == "bluetooth") {
        "bluetooth"
    } else if t.card.and_then(|c| g.cards.get(&c)).is_some_and(|c| c.bus == "usb") {
        "usb"
    } else if source {
        "mic"
    } else {
        "volume-2"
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
        self.meters.start(waker.clone());
        // what a Mixer before this one left turned down
        for (id, levels) in duck::Duck::left_behind() {
            self.set_levels(id, &levels);
        }
        self.players = Some(playing::watch(waker.clone()));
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

    fn key(&mut self, key: Key, mods: KeyMods, _: &mut Host) {
        self.patch_key(key, mods);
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
        // which board
        for (i, (label, patching)) in [("Cards", false), ("Patch", true)].into_iter().enumerate() {
            if ui.button([w / 2.0 - 100.0 + i as f32 * 102.0, top + 2.0, 98.0, 26.0], &tr(label), self.patching == patching) {
                self.patching = patching;
            }
        }
        let top = top + 34.0;
        if self.patching {
            self.flow = (self.flow + ui.dt().min(0.05) * 0.45).fract();
            self.draw_patch(ui, [0.0, top, w, (h - top - 38.0).max(1.0)], host);
            self.foot(ui, w, h, "Drag between sockets; pull a wire off its input to cut it, or Ctrl-drag across. Right click adds a block. Wheel zooms.");
            return;
        }
        let side = ((w - 48.0) * 0.38).clamp(220.0, 380.0);
        let area = [0.0, top, w, (h - top - 38.0).max(1.0)];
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
        // the meters follow the cards in sight
        let listen: Vec<meters::Target> = places
            .iter()
            .filter(|(n, r)| matches!(n.kind, Kind::Playing | Kind::Sink) && n.running && !self.gone.contains(&n.id) && (r[1] < h && r[1] + r[3] > top || self.ducking && n.kind == Kind::Playing))
            .map(|(n, _)| (n.id, n.serial, n.kind == Kind::Sink))
            .collect();
        self.meters.sync(&listen);
        // (the silence after the last word has to be seen to end, also when nothing else wakes the window)
        host.redraw |= self.duck.quiet();
        self.flow = (self.flow + ui.dt().min(0.05) * 0.45).fract();
        let mut moving = false;
        let mut cut = None;
        let channels = self.g.channel_wires();
        // (program, device, one channel of it)
        let mut wires: Vec<(u32, u32, Option<&'static str>)> = Vec::new();
        for (from, to) in self.g.wires() {
            if !self.split.contains(&from) {
                wires.push((from, to, None));
                continue;
            }
            for (ch, ..) in SIDES {
                if channels.iter().any(|w| w.0 == from && w.1 == to && w.2 == ch) {
                    wires.push((from, to, Some(ch)));
                }
            }
        }
        for (from, to, ch) in wires {
            let (Some(a), Some(b), Some(n)) = (self.at(from), self.at(self.shown(to)), self.g.nodes.get(&from)) else { continue };
            let running = n.running && !n.muted && self.g.nodes.get(&to).is_some_and(|t| t.running);
            moving |= running;
            let mut a = Mixer::knob(a, true);
            a[1] += SIDES.iter().find(|s| Some(s.0) == ch).map_or(0.0, |s| s.2);
            let b = Mixer::knob(b, false);
            wire(ui, a, b, tint(n), running.then_some(self.flow));
            // (two wires to the same place have their crosses apart)
            let t = match ch {
                Some("FL") => 0.38,
                Some(_) => 0.62,
                None => 0.5,
            };
            let middle = curve(a, b, t);
            if self.through.contains_key(&to) && ch.is_none() {
                if let Some((e, _)) = self.g.nodes.get(&to).and_then(|c| fx::parse(&c.key)) {
                    let at = curve(a, b, 0.25);
                    ui.text(at[0], at[1] - 8.0, e.label(), 11.0, true, ink, 0.8, Align::Center);
                }
            }
            if self.pulling.is_none() && ui.hit([middle[0] - 16.0, middle[1] - 16.0, 32.0, 32.0]) {
                ui.fill([middle[0] - 12.0, middle[1] - 12.0, 24.0, 24.0], 12.0, [0.85, 0.25, 0.22], 1.0);
                ui.glyph(middle[0], middle[1], 13.0, "x", [1.0; 3], 1.0);
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    cut = Some((from, to, ch));
                    ui.click = false;
                }
            }
        }
        match cut {
            Some((a, b, Some(ch))) => self.ask(Deed::CutChannel(a, ch, b)),
            Some((a, b, None)) => self.ask(Deed::Disconnect(a, b)),
            None => {}
        }
        for (n, r) in &places {
            self.card(ui, *r, n);
            let k = Mixer::knob(*r, n.kind.gives());
            let colour = if self.gone.contains(&n.id) { [0.45; 3] } else { tint(n) };
            let apart = self.split.contains(&n.id) && !self.gone.contains(&n.id);
            let knobs: &[(Option<&'static str>, &str, f32)] = if apart { &[(Some("FL"), "L", -13.0), (Some("FR"), "R", 13.0)] } else { &[(None, "", 0.0)] };
            for &(ch, letter, dy) in knobs {
                let k = [k[0], k[1] + dy];
                let grab = [k[0] - 13.0, k[1] - 13.0, 26.0, 26.0];
                let over = ui.hit(grab);
                let big = if apart { if over { 11.0 } else { 9.0 } } else if over { 8.0 } else { 6.0 };
                ui.fill([k[0] - big, k[1] - big, big * 2.0, big * 2.0], big, colour, 1.0);
                if apart {
                    ui.text(k[0], k[1] + 4.0, letter, 11.0, true, [1.0; 3], 1.0, Align::Center);
                }
                // only programs can be moved about: a device stays, the wire is drawn from the program's end
                if n.kind.is_stream() && !self.gone.contains(&n.id) {
                    if over {
                        ui.want_cursor(Cursor::Pointer);
                    }
                    if ui.click && (over || (!apart && ui.hit([r[0], r[1], r[2] - 44.0, 48.0]))) {
                        self.pulling = Some((n.id, ch));
                        ui.click = false;
                    }
                }
            }
        }
        if let Some((from, ch)) = self.pulling {
            let start = self.g.nodes.get(&from).zip(self.at(from));
            match start {
                Some((n, r)) if ui.held => {
                    let mut k = Mixer::knob(r, n.kind.gives());
                    k[1] += SIDES.iter().find(|s| Some(s.0) == ch).map_or(0.0, |s| s.2);
                    let (a, b) = if n.kind.gives() { (k, ui.mouse) } else { (ui.mouse, k) };
                    wire(ui, a, b, tint(n), None);
                    moving = true;
                }
                Some((n, _)) => {
                    let onto = self.cards.iter().find(|c| ui.hit(c.1)).and_then(|c| self.g.nodes.get(&c.0));
                    if let Some(to) = onto.filter(|t| !t.kind.is_stream() && t.kind.gives() != n.kind.gives()) {
                        let (a, b) = if n.kind.gives() { (from, to.id) } else { (to.id, from) };
                        let effect = self.effect_of(from).0.filter(|_| n.kind == Kind::Playing);
                        self.ask(match (ch, effect) {
                            (Some(ch), _) => Deed::MoveChannel(from, ch, to.id, ui.mods.ctrl),
                            _ if ui.mods.ctrl => Deed::Connect(a, b),
                            // (a program with an effect keeps it on the new device)
                            (None, Some(e)) => Deed::Effect(from, Some(e), to.key.clone()),
                            (None, None) => Deed::Move(from, to.id),
                        });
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
        self.foot(ui, w, h, "Drag a program to a device to play it there. With Ctrl it plays there too. A cross on a wire cuts it.");
        host.redraw |= moving;
    }
}

/// The file whose being there keeps "quiet the rest during calls" on.
fn duck_setting() -> Option<std::path::PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(config.join("memrium").join("mixer-duck"))
}

impl Drop for Mixer {
    fn drop(&mut self) {
        // nothing stays turned down
        for (id, levels) in self.duck.release() {
            match levels[..] {
                [l, r] => sound::set_channels(id, l, r),
                [v, ..] => sound::set_volume(id, v),
                [] => {}
            }
        }
        self.duck.keep();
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
