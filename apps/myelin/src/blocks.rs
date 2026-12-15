//! Blocks of extensions (see ../../../PLUGINS.md): a fence whose language is an installed extension is shown as what
//! the extension draws; with the caret inside it is its text again. The host is asked off the drawing thread.

use chebrium::app::Waker;
use chebrium::draw::Align;
use chebrium::ui::Ui;
use memrium_core::plugins::{self, Action, Answer, Ask, Content, Event, Line, Tint, View};
use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Slot {
    view: Option<View>,
    failed: bool,
    asked: bool,
    /// something of the extension's changed since this was drawn
    stale: bool,
}

/// What came back that the note must take.
pub enum Took {
    /// a new block for the selection that ended on `line`
    Insert { plugin: String, line: usize, block: String },
    /// the block that began on `line` and read `old` now reads `new`
    Replace { plugin: String, line: usize, old: String, new: String },
    Said(String),
}

/// What a request was about.
struct Sent {
    ask: Ask,
    line: usize,
}

pub struct Blocks {
    pub actions: Vec<Action>,
    plugins: BTreeSet<String>,
    views: HashMap<(String, String), Slot>,
    jobs: Sender<Sent>,
    done: Receiver<(Sent, Result<Answer, String>)>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Blocks {
    pub fn new() -> Blocks {
        Blocks::with(|a| plugins::ask(a))
    }

    pub fn with(host: impl Fn(&Ask) -> Result<Answer, String> + Send + 'static) -> Blocks {
        let (jobs, todo) = channel::<Sent>();
        let (say, done) = channel();
        let waker: Arc<Mutex<Option<Waker>>> = Arc::default();
        let wake = waker.clone();
        std::thread::spawn(move || {
            for job in todo {
                let answer = host(&job.ask);
                if say.send((job, answer)).is_err() {
                    break;
                }
                if let Some(w) = wake.lock().unwrap().as_ref() {
                    w.wake();
                }
            }
        });
        Blocks { actions: Vec::new(), plugins: BTreeSet::new(), views: HashMap::new(), jobs, done, waker }
    }

    /// Asks what is installed. Without extensions the host is never started.
    pub fn start(&mut self, waker: Waker) {
        *self.waker.lock().unwrap() = Some(waker);
        let home = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
        if home.is_some_and(|h| std::fs::read_dir(h.join("memrium/plugins")).is_ok_and(|mut d| d.next().is_some())) {
            self.discover();
        }
    }

    pub fn discover(&mut self) {
        self.send(Ask::Actions, 0);
    }

    fn send(&mut self, ask: Ask, line: usize) {
        let _ = self.jobs.send(Sent { ask, line });
    }

    pub fn has(&self, plugin: &str) -> bool {
        self.plugins.contains(plugin)
    }

    /// The fences of the note that are extensions' blocks: first and last line, the extension, the text between.
    pub fn find(&self, lines: &[String]) -> Vec<(usize, usize, String, String)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let Some(lang) = lines[i].trim_start().strip_prefix("```") else {
                i += 1;
                continue;
            };
            // (a fence that is never closed is left as it is)
            let Some(end) = (i + 1..lines.len()).find(|j| lines[*j].trim_start().starts_with("```")) else { break };
            if self.has(lang.trim()) {
                out.push((i, end, lang.trim().to_string(), lines[i + 1..end].join("\n")));
            }
            i = end + 1;
        }
        out
    }

    /// What to draw for a block; asks for it when it is not known yet. None: show the text.
    pub fn view(&mut self, plugin: &str, block: &str) -> Option<&View> {
        let key = (plugin.to_string(), block.to_string());
        let slot = self.views.entry(key.clone()).or_default();
        if !slot.asked && !slot.failed && (slot.view.is_none() || slot.stale) {
            slot.asked = true;
            let _ = self.jobs.send(Sent { ask: Ask::Show { plugin: key.0.clone(), block: key.1.clone() }, line: 0 });
        }
        self.views[&key].view.as_ref()
    }

    pub fn run(&mut self, plugin: &str, action: &str, selection: &str, line: usize) {
        self.send(Ask::Run { plugin: plugin.into(), action: action.into(), selection: selection.into() }, line);
    }

    pub fn press(&mut self, plugin: &str, block: &str, event: Event, line: usize) {
        self.send(Ask::Handle { plugin: plugin.into(), block: block.into(), event }, line);
    }

    pub fn poll(&mut self) -> Vec<Took> {
        let mut out = Vec::new();
        while let Ok((sent, answer)) = self.done.try_recv() {
            match (sent.ask, answer) {
                (Ask::Actions, Ok(Answer::Actions(actions))) => {
                    self.plugins = actions.iter().map(|a| a.plugin.clone()).collect();
                    self.actions = actions;
                }
                (Ask::Run { plugin, .. }, Ok(Answer::Block(block))) => out.push(Took::Insert { plugin, line: sent.line, block }),
                (Ask::Show { plugin, block }, answer) => {
                    let slot = self.views.entry((plugin, block)).or_default();
                    (slot.asked, slot.stale) = (false, false);
                    match answer {
                        Ok(Answer::Shown { view, .. }) => slot.view = Some(view),
                        _ => (slot.failed, slot.view) = (true, None),
                    }
                }
                (Ask::Handle { plugin, block: old, .. }, Ok(Answer::Shown { block, view, .. })) => {
                    // a choice made in one block may show in the others
                    self.views.iter_mut().filter(|(k, _)| k.0 == plugin).for_each(|(_, s)| s.stale = true);
                    let now = block.clone().unwrap_or_else(|| old.clone());
                    self.views.insert((plugin.clone(), now), Slot { view: Some(view), ..Default::default() });
                    if let Some(new) = block {
                        out.push(Took::Replace { plugin, line: sent.line, old, new });
                    }
                }
                (_, Ok(Answer::Failed(why) | Answer::Absent(why))) | (_, Err(why)) => out.push(Took::Said(why)),
                _ => {}
            }
        }
        // (old views of texts long changed)
        if self.views.len() > 400 {
            self.views.clear();
        }
        out
    }
}

/// What of a drawn view can be pressed, and where (from the view's top-left).
pub type Hits = Vec<([f32; 4], Option<Event>)>;

const PAD: f32 = 14.0;
const GAP: f32 = 10.0;

fn under(ui: &mut Ui<'_>, line: Line, x: f32, y: f32, w: f32, c: [f32; 3]) {
    let mut strip = |ui: &mut Ui<'_>, y: f32, on: &[f32]| {
        // lengths of ink and of nothing, in turns
        let (mut at, mut i) = (0.0, 0);
        while at < w {
            let len = on[i % on.len()].min(w - at);
            if i % 2 == 0 {
                ui.fill([x + at, y, len, 1.6], 0.0, c, 0.9);
            }
            at += on[i % on.len()];
            i += 1;
        }
    };
    match line {
        Line::Plain => {}
        Line::Single => strip(ui, y, &[w, 0.0]),
        Line::Double => {
            strip(ui, y, &[w, 0.0]);
            strip(ui, y + 3.5, &[w, 0.0]);
        }
        Line::Dashed => strip(ui, y, &[6.0, 4.0]),
        Line::DashDot => strip(ui, y, &[7.0, 3.0, 2.0, 3.0]),
        Line::Wavy => {
            let mut at = 0.0;
            while at < w {
                ui.fill([x + at, y + 1.0 + (at * std::f32::consts::TAU / 8.0).sin() * 2.0, 1.4, 1.6], 0.0, c, 0.9);
                at += 1.0;
            }
        }
    }
}

struct Painter<'v> {
    view: &'v View,
    at: [f32; 2],
    paint: bool,
    hits: Hits,
}

impl Painter<'_> {
    /// Draws node `n` at `x`, `y` in `w`; returns its height.
    fn node(&mut self, ui: &mut Ui<'_>, n: u32, x: f32, y: f32, w: f32) -> f32 {
        let view = self.view;
        let Some(node) = view.nodes.get(n as usize) else { return 0.0 };
        let (ox, oy) = (self.at[0], self.at[1]);
        let (ink, accent) = (ui.ink, ui.accent);
        let over = |ui: &Ui<'_>, r: [f32; 4]| ui.mouse[0] >= ox + r[0] && ui.mouse[0] < ox + r[0] + r[2] && ui.mouse[1] >= oy + r[1] && ui.mouse[1] < oy + r[1] + r[3];
        match &node.content {
            Content::Column | Content::Card | Content::Row => {
                let card = matches!(node.content, Content::Card);
                let pad = if card { PAD } else { 0.0 };
                if card && self.paint {
                    let h = Painter { view, at: self.at, paint: false, hits: Vec::new() }.node(ui, n, x, y, w);
                    ui.fill([ox + x, oy + y, w, h], 12.0, ink, 0.05);
                }
                let mut down = pad;
                // (buttons of a row stand side by side and wrap)
                if matches!(node.content, Content::Row) {
                    let (mut across, mut line) = (0.0, 0.0f32);
                    for &c in &node.children {
                        let wide = match view.nodes.get(c as usize).map(|n| &n.content) {
                            Some(Content::Button { label, .. }) => ui.measure_raw(label, 12.0, false) + 22.0,
                            _ => w,
                        };
                        if across > 0.0 && across + wide > w {
                            (across, down, line) = (0.0, down + line + 6.0, 0.0);
                        }
                        line = line.max(self.node(ui, c, x + across, y + down, wide.min(w)));
                        across += wide + 6.0;
                    }
                    return down + line;
                }
                for (i, &c) in node.children.iter().enumerate() {
                    down += if i > 0 { GAP } else { 0.0 } + self.node(ui, c, x + pad, y + down + if i > 0 { GAP } else { 0.0 }, w - 2.0 * pad);
                }
                down + pad
            }
            Content::Heading(s) | Content::Text(s) => {
                let head = matches!(node.content, Content::Heading(_));
                if self.paint {
                    ui.text_raw(ox + x, oy + y + 15.0, s, if head { 15.0 } else { 13.0 }, head, ink, 0.9, Align::Left);
                }
                20.0
            }
            Content::Annotated(pieces) => {
                let above = pieces.iter().any(|p| p.above.is_some());
                let size = 17.0;
                let row = if above { 48.0 } else { 36.0 };
                let space = ui.measure_raw("а а", size, false) - 2.0 * ui.measure_raw("а", size, false);
                let (mut across, mut down) = (0.0, 0.0);
                for p in pieces {
                    let text = ui.measure_raw(&p.text, size, false);
                    let note = p.above.as_deref().map_or(0.0, |a| ui.measure_raw(a, 10.5, false));
                    let wide = text.max(note);
                    let lead = if across == 0.0 || p.joined { 0.0 } else { space.max(4.0) + 2.0 };
                    if across + lead + wide > w && across > 0.0 && !p.joined {
                        (across, down) = (0.0, down + row);
                    } else {
                        across += lead;
                    }
                    let base = y + down + if above { 30.0 } else { 20.0 };
                    let r = [x + across, y + down, wide, row - 4.0];
                    if p.clickable {
                        self.hits.push((r, Some(Event::PiecePressed { node: node.id, piece: p.id })));
                    }
                    if self.paint {
                        let colour = match p.tint {
                            Tint::Accent => accent,
                            _ => ink,
                        };
                        if p.clickable && over(ui, r) {
                            ui.fill([ox + r[0] - 3.0, oy + r[1], r[2] + 6.0, r[3]], 6.0, accent, 0.14);
                        }
                        let mid = ox + x + across + wide / 2.0;
                        ui.text_raw(mid, oy + base, &p.text, size, false, colour, if p.tint == Tint::Muted { 0.55 } else { 0.95 }, Align::Center);
                        if let Some(a) = &p.above {
                            ui.text_raw(mid, oy + base - 18.0, a, 10.5, false, accent, 0.95, Align::Center);
                        }
                        under(ui, p.line, mid - text / 2.0, oy + base + 5.0, text, ink);
                    }
                    across += wide;
                }
                down + row
            }
            Content::Table(rows) => {
                let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                if self.paint {
                    for (i, r) in rows.iter().enumerate() {
                        for (j, cell) in r.iter().enumerate() {
                            ui.text_raw(ox + x + j as f32 * w / columns as f32, oy + y + 15.0 + i as f32 * 20.0, cell, 12.5, false, ink, 0.85, Align::Left);
                        }
                    }
                }
                rows.len() as f32 * 20.0
            }
            Content::Button { label, enabled, chosen } => {
                let r = [x, y, w, 24.0];
                if *enabled {
                    self.hits.push((r, Some(Event::Pressed(node.id))));
                }
                if self.paint {
                    let hot = *enabled && over(ui, r);
                    ui.fill([ox + x, oy + y, w, 24.0], 8.0, if *chosen { accent } else { ink }, if *chosen { 0.95 } else if hot { 0.14 } else { 0.07 });
                    ui.text_raw(ox + x + w / 2.0, oy + y + 16.0, label, 12.0, *chosen, if *chosen { [1.0; 3] } else { ink }, if *enabled { 0.95 } else { 0.4 }, Align::Center);
                }
                24.0
            }
            // (shown, not yet worked: nothing uses them)
            Content::Choice { label, chosen, .. } => self.label(ui, x, y, &format!("{label}: {}", chosen.clone().unwrap_or_default())),
            Content::Field { label, value } => self.label(ui, x, y, &format!("{label}: {value}")),
            Content::Toggle { label, on } => self.label(ui, x, y, &format!("{label}: {}", if *on { "✓" } else { "—" })),
        }
    }

    fn label(&mut self, ui: &mut Ui<'_>, x: f32, y: f32, s: &str) -> f32 {
        if self.paint {
            ui.text_raw(self.at[0] + x, self.at[1] + y + 15.0, s, 13.0, false, ui.ink, 0.9, Align::Left);
        }
        20.0
    }
}

/// The height of a view `width` wide, with what can be pressed in it; drawn when `at` says where.
pub fn render(ui: &mut Ui<'_>, view: &View, width: f32, at: Option<[f32; 2]>) -> (f32, Hits) {
    let mut p = Painter { view, at: at.unwrap_or_default(), paint: at.is_some(), hits: Vec::new() };
    let h = p.node(ui, 0, 0.0, 0.0, width);
    // the pencil: to the block's text
    let pencil = [width - 26.0, 4.0, 22.0, 22.0];
    if let Some(at) = at {
        let c = [at[0] + pencil[0] + 11.0, at[1] + pencil[1] + 11.0];
        let on = (ui.mouse[0] - c[0]).hypot(ui.mouse[1] - c[1]) < 12.0;
        ui.glyph(c[0], c[1], 13.0, "pencil", ui.ink, if on { 0.95 } else { 0.35 });
    }
    p.hits.insert(0, (pencil, None));
    (h, p.hits)
}
