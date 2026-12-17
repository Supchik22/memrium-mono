//! What browser extensions add (see PLUGINS.md): their commands in the menu, an area of the page for one that asks,
//! their card in the page's corner, and what they have the browser do. An extension runs in the sandbox of
//! `memrium_plugins` and sees nothing by itself; every call is made off the drawing thread.

use crate::capture::Kind;
use crate::Web;
use chebrium::app::{Host, Waker};
use chebrium::draw::Align;
use chebrium::i18n::tr;
use chebrium::ui::Ui;
use chebrium::widgets::{round_button, Round};
use memrium_core::plugins::{self, Answer, Ask, Command, Content, Effect, Event, Input, Question, Turn, View};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

/// Lines of a text the card shows.
const LINES: usize = 12;

enum Reply {
    Commands(Vec<Command>),
    Turn(String, Result<Turn, String>),
    Said(u32, String, Result<String, String>),
}

/// The card of the extension in use.
pub struct Panel {
    pub plugin: String,
    view: View,
    /// what stands in the field, and what the extension last put there
    draft: String,
    given: String,
    pub focus: bool,
    pub typing: bool,
    pub rect: [f32; 4],
}

pub struct Extensions {
    pub commands: Vec<Command>,
    pub panel: Option<Panel>,
    pub waker: Option<Waker>,
    /// the last area taken, in the page picture's pixels
    pub last_area: Option<[f32; 4]>,
    /// whose area is being taken
    wanted_by: Option<String>,
    /// what each keeps between calls
    states: HashMap<String, String>,
    queue: VecDeque<(String, Input)>,
    busy: bool,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    /// the files of the area and of the page's text, in the runtime folder
    picture: Option<PathBuf>,
    text: Option<PathBuf>,
    /// a question waiting for the page's text
    waiting: Option<(String, Question)>,
    /// an answer to an earlier question than this is not wanted
    asked: u32,
}

impl Default for Extensions {
    fn default() -> Extensions {
        let (tx, rx) = channel();
        Extensions { commands: Vec::new(), panel: None, waker: None, last_area: None, wanted_by: None, states: HashMap::new(), queue: VecDeque::new(), busy: false, tx, rx, picture: None, text: None, waiting: None, asked: 0 }
    }
}

impl Extensions {
    pub fn typing(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.typing || p.focus)
    }

    /// Calls the host from a thread; what it says comes back as `Reply`.
    fn send(&self, ask: Ask, reply: impl FnOnce(Result<Answer, String>) -> Option<Reply> + Send + 'static) {
        let (tx, waker) = (self.tx.clone(), self.waker.clone());
        std::thread::spawn(move || {
            if let Some(r) = reply(plugins::ask(&ask)) {
                let _ = tx.send(r);
                if let Some(w) = waker {
                    w.wake();
                }
            }
        });
    }

    /// Asks what there is, when anything is installed: the host is not started for nothing.
    pub fn load(&self) {
        let share = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
        if std::fs::read_dir(share.join("memrium/plugins")).is_ok_and(|mut d| d.next().is_some()) {
            self.send(Ask::Commands, |a| match a {
                Ok(Answer::Commands(c)) => Some(Reply::Commands(c)),
                _ => None,
            });
        }
    }

    fn pump(&mut self) {
        if self.busy {
            return;
        }
        let Some((plugin, input)) = self.queue.pop_front() else { return };
        self.busy = true;
        let state = self.states.get(&plugin).cloned().unwrap_or_default();
        self.send(Ask::Browser { plugin: plugin.clone(), state, input }, |a| {
            let turn = match a {
                Ok(Answer::Turn(t)) => Ok(t),
                Ok(Answer::Failed(e) | Answer::Absent(e)) | Err(e) => Err(e),
                Ok(_) => Err("the extension host said something else".into()),
            };
            Some(Reply::Turn(plugin, turn))
        });
    }

    fn put(&mut self, plugin: &str, input: Input) {
        self.queue.push_back((plugin.to_string(), input));
        self.pump();
    }

    fn drop_files(&mut self) {
        for f in [self.picture.take(), self.text.take()].into_iter().flatten() {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The folder of the areas: private to the user, gone with the session.
pub fn folder() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("memrium-areas")
}

/// Whether the pressed key is `key` (`Ctrl+Shift+A`), by the key's place whatever the layout (`code`: evdev).
pub fn key_is(key: &str, ctrl: bool, shift: bool, alt: bool, code: u32, enter: bool) -> bool {
    const ROWS: [(&str, u32); 3] = [("QWERTYUIOP", 16), ("ASDFGHJKL", 30), ("ZXCVBNM", 44)];
    let parts: Vec<&str> = key.split('+').collect();
    let Some((last, mods)) = parts.split_last() else { return false };
    // (a plain letter is never an extension's)
    if ctrl != mods.contains(&"Ctrl") || shift != mods.contains(&"Shift") || alt != mods.contains(&"Alt") || !(ctrl || alt) {
        return false;
    }
    if *last == "Enter" {
        return enter;
    }
    ROWS.iter().any(|(row, first)| row.find(last).is_some_and(|i| last.len() == 1 && first + i as u32 == code))
}

/// The text in lines no wider than `w`.
fn wrap(ui: &mut Ui<'_>, text: &str, size: f32, w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && ui.measure(&next, size, false) > w {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

enum Block {
    Field(u32),
    Lines(Vec<String>, f32, bool),
    /// buttons beside each other: (node, label, usable, picked)
    Buttons(Vec<(u32, String, bool, bool)>),
}

fn blocks(ui: &mut Ui<'_>, view: &View, at: u32, w: f32, out: &mut Vec<Block>) {
    let Some(node) = view.nodes.get(at as usize) else { return };
    let lines = |ui: &mut Ui<'_>, t: &str| {
        let mut l = wrap(ui, &tr(t), 13.0, w);
        if l.len() > LINES {
            l.truncate(LINES);
            l.push("…".into());
        }
        l
    };
    match &node.content {
        Content::Field { .. } => out.push(Block::Field(at)),
        Content::Heading(t) => out.push(Block::Lines(lines(ui, t), 1.0, true)),
        Content::Text(t) => out.push(Block::Lines(lines(ui, t), 0.95, false)),
        Content::Annotated(pieces) => {
            let t = pieces.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
            out.push(Block::Lines(lines(ui, &t), 0.55, false));
        }
        Content::Table(rows) => out.push(Block::Lines(rows.iter().take(LINES).map(|r| r.join("  ")).collect(), 0.95, false)),
        Content::Button { label, enabled, chosen } => match out.last_mut() {
            Some(Block::Buttons(b)) => b.push((node.id, label.clone(), *enabled, *chosen)),
            _ => out.push(Block::Buttons(vec![(node.id, label.clone(), *enabled, *chosen)])),
        },
        // (choices and toggles come with the first extension that draws one here)
        _ => {}
    }
    for &c in &node.children {
        blocks(ui, view, c, w, out);
    }
}

impl Web {
    /// The menu's entries of the extensions.
    pub(crate) fn extension_items(&self) -> Vec<chebrium::appmenu::Item> {
        let open = self.extensions.panel.as_ref().map(|p| p.plugin.as_str());
        self.extensions
            .commands
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let enabled = if c.needs_card { open == Some(c.plugin.as_str()) } else { self.site_here().is_some() };
                let item = chebrium::appmenu::Item::new(crate::cmd::EXTENSION + i as u32, c.label.clone()).enabled(enabled);
                match &c.key {
                    Some(k) => item.key(k),
                    None => item,
                }
            })
            .collect()
    }

    pub(crate) fn extension_command(&mut self, n: usize) {
        let Some(c) = self.extensions.commands.get(n).cloned() else { return };
        self.extensions.put(&c.plugin, Input::Command(c.id));
    }

    /// The area was taken: its picture is in `area`.
    pub(crate) fn extension_area(&mut self, area: PathBuf) {
        let Some(plugin) = self.extensions.wanted_by.take() else {
            let _ = std::fs::remove_file(area);
            return;
        };
        self.extensions.drop_files();
        self.extensions.picture = Some(area);
        let (title, url) = self.tabs.peek().map(|t| (t.title.clone(), t.uri.clone())).unwrap_or_default();
        self.extensions.put(&plugin, Input::Area { title, url });
    }

    pub(crate) fn extension_area_failed(&mut self, why: &str) {
        if let Some(plugin) = self.extensions.wanted_by.take() {
            self.extensions.put(&plugin, Input::AreaFailed(why.to_string()));
        }
    }

    fn extension_assist(&mut self, plugin: String, question: Question, page: Option<PathBuf>) {
        let Some(picture) = self.extensions.picture.clone() else { return };
        let serial = self.extensions.asked;
        self.extensions.send(Ask::Assist { plugin: plugin.clone(), question, picture, page }, move |a| {
            let said = match a {
                Ok(Answer::Said(s)) => s,
                Ok(Answer::Failed(e) | Answer::Absent(e)) | Err(e) => Err(e),
                Ok(_) => Err("the extension host said something else".into()),
            };
            Some(Reply::Said(serial, plugin, said))
        });
    }

    /// The page's text came: it goes beside the picture with the question that waits for it.
    pub(crate) fn extension_page_text(&mut self, text: String) {
        let Some((plugin, question)) = self.extensions.waiting.take() else { return };
        let file = (!text.trim().is_empty()).then(|| {
            let file = folder().join(format!("page-{}.txt", std::process::id()));
            std::fs::write(&file, text).ok().map(|()| file)
        });
        self.extensions.text = file.flatten();
        let page = self.extensions.text.clone();
        self.extension_assist(plugin, question, page);
    }

    /// In how many places the marks were painted.
    pub(crate) fn extension_marked(&mut self, n: u32) {
        if let Some(plugin) = self.extensions.panel.as_ref().map(|p| p.plugin.clone()) {
            self.extensions.put(&plugin, Input::Marked(n));
        }
    }

    pub(crate) fn extension_close(&mut self) {
        let Some(p) = self.extensions.panel.take() else { return };
        self.extensions.asked += 1;
        self.extensions.waiting = None;
        self.extensions.drop_files();
        self.extensions.put(&p.plugin, Input::Closed);
    }

    /// Enter in the card's field.
    pub(crate) fn extension_submit(&mut self) {
        let Some(p) = self.extensions.panel.as_ref() else { return };
        let Some(node) = p.view.nodes.iter().find(|n| matches!(n.content, Content::Field { .. })) else { return };
        let (plugin, event) = (p.plugin.clone(), Event::Typed { node: node.id, value: p.draft.clone() });
        self.extensions.put(&plugin, Input::Event(event));
    }

    fn extension_turned(&mut self, plugin: String, turn: Turn, host: &mut Host) {
        self.extensions.states.insert(plugin.clone(), turn.state);
        if let Some(text) = turn.copied {
            host.copy = Some(text);
        }
        if let Some(view) = turn.view {
            let value = view.nodes.iter().find_map(|n| match &n.content {
                Content::Field { value, .. } => Some(value.clone()),
                _ => None,
            });
            let new = self.extensions.panel.as_ref().is_none_or(|p| p.plugin != plugin);
            if new {
                self.extensions.panel = Some(Panel { plugin: plugin.clone(), view: View::default(), draft: String::new(), given: String::new(), focus: value.as_deref() == Some(""), typing: false, rect: [0.0; 4] });
            }
            let p = self.extensions.panel.as_mut().unwrap();
            p.view = view;
            // (what is being typed is not overwritten by what was there before)
            if let Some(v) = value.filter(|v| *v != p.given) {
                p.draft = v.clone();
                p.given = v;
            }
        }
        for effect in turn.effects {
            match effect {
                Effect::TakeArea => {
                    self.extensions.wanted_by = Some(plugin.clone());
                    self.aim(Kind::Area);
                }
                Effect::RetakeArea => {
                    self.extensions.wanted_by = Some(plugin.clone());
                    match self.extensions.last_area {
                        Some(r) => self.retake(r),
                        None => self.extension_area_failed("there is no area to take again"),
                    }
                }
                Effect::Ask(question) => {
                    self.extensions.asked += 1;
                    if question.with_page && self.engine.is_some() {
                        self.extensions.waiting = Some((plugin.clone(), question));
                        self.tell(format_args!("pagetext"));
                    } else {
                        self.extension_assist(plugin.clone(), question, None);
                    }
                }
                Effect::Mark(marks) => {
                    if let Ok(json) = serde_json::to_string(&marks) {
                        self.tell(format_args!("mark {json}"));
                    }
                }
                Effect::ClearMarks => self.tell(format_args!("unmark")),
                Effect::Close => {
                    if self.extensions.panel.as_ref().is_some_and(|p| p.plugin == plugin) {
                        self.extensions.panel = None;
                        self.extensions.drop_files();
                    }
                }
            }
        }
    }

    /// What the host said since the last frame.
    pub(crate) fn extension_replies(&mut self, host: &mut Host) {
        while let Ok(reply) = self.extensions.rx.try_recv() {
            match reply {
                Reply::Commands(c) => self.extensions.commands = c,
                Reply::Turn(plugin, turn) => {
                    self.extensions.busy = false;
                    match turn {
                        Ok(t) => self.extension_turned(plugin, t, host),
                        Err(e) => self.notice = Some((e, std::time::Instant::now())),
                    }
                    self.extensions.pump();
                }
                Reply::Said(serial, plugin, said) => {
                    if serial == self.extensions.asked {
                        self.extensions.put(&plugin, Input::Answer(said));
                    }
                }
            }
            host.redraw = true;
        }
    }

    /// The card, in the page's bottom right corner.
    pub(crate) fn extension_panel(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        self.extension_replies(host);
        let Some(mut p) = self.extensions.panel.take() else { return };
        let of = self.extensions.commands.iter().find(|c| c.plugin == p.plugin).cloned();
        let ink = ui.ink;
        let w = 440.0f32.min(size[0] - 28.0);
        let mut body = Vec::new();
        blocks(ui, &p.view, 0, w - 28.0, &mut body);
        let tall = |b: &Block| match b {
            Block::Field(_) => 42.0,
            Block::Lines(l, ..) => l.len() as f32 * 18.0 + 8.0,
            Block::Buttons(_) => 36.0,
        };
        let h = 40.0 + body.iter().map(tall).sum::<f32>() + 8.0;
        let r = [size[0] - w - 14.0, size[1] - h - 14.0, w, h];
        p.rect = r;
        ui.sheet(r, 14.0);
        // the head: the extension's name, the person's switch for commands, the cross
        let name = of.as_ref().map_or(p.plugin.clone(), |c| c.name.clone());
        ui.text(r[0] + 14.0, r[1] + 22.0, &name, 12.0, true, ink, 0.7, Align::Left);
        if let Some(c) = of.filter(|c| c.may_command) {
            let on = c.commands_on;
            let label = if on { tr("Commands: on") } else { tr("Commands: off") };
            let lw = ui.measure(&label, 11.5, false);
            let switch = [r[0] + r[2] - 40.0 - lw, r[1] + 9.0, lw + 14.0, 22.0];
            let over = ui.hit(switch);
            ui.fill(switch, 8.0, if on { [0.86, 0.35, 0.30] } else { ink }, if on { 0.9 } else if over { 0.14 } else { 0.07 });
            ui.text(switch[0] + 7.0, switch[1] + 15.0, &label, 11.5, false, if on { [1.0; 3] } else { ink }, 0.85, Align::Left);
            if over && ui.click {
                ui.click = false;
                for c in self.extensions.commands.iter_mut().filter(|c| c.plugin == p.plugin) {
                    c.commands_on = !on;
                }
                self.extensions.send(Ask::AllowCommands { plugin: p.plugin.clone(), on: !on }, |_| None);
                host.redraw = true;
            }
        }
        if round_button(ui, r[0] + r[2] - 20.0, r[1] + 20.0, "x", Round::ink(26.0).glyph(13.0)) {
            ui.end_edit();
            self.extensions.panel = Some(p);
            self.extension_close();
            host.redraw = true;
            return;
        }
        let mut y = r[1] + 38.0;
        let mut pressed = None;
        for b in &body {
            match b {
                Block::Field(at) => {
                    let field = [r[0] + 10.0, y, r[2] - 20.0, 32.0];
                    if std::mem::take(&mut p.focus) {
                        ui.begin_edit("extension", &p.draft);
                    }
                    if ui.edit_text("extension").is_none() && ui.click && ui.hit(field) {
                        ui.begin_edit("extension", &p.draft);
                        ui.click = false;
                    }
                    ui.fill(field, 10.0, ink, 0.07);
                    let mut typed = p.draft.clone();
                    if ui.edit_text("extension").is_some() {
                        ui.push_clip(field);
                        ui.text_field_bare_sized(field, "extension", &mut typed, 14.0);
                        ui.pop_clip();
                    } else if typed.is_empty() {
                        let hint = match &p.view.nodes[*at as usize].content {
                            Content::Field { label, .. } => tr(label).into_owned(),
                            _ => String::new(),
                        };
                        ui.text_raw(field[0] + 9.0, field[1] + 21.0, &hint, 14.0, false, ink, 0.4, Align::Left);
                    } else {
                        ui.text_raw(field[0] + 9.0, field[1] + 21.0, &typed, 14.0, false, ink, 0.95, Align::Left);
                    }
                    if let Some(t) = ui.edit_text("extension") {
                        typed = t.to_string();
                    }
                    p.typing = ui.edit_text("extension").is_some();
                    p.draft = typed;
                }
                Block::Lines(lines, alpha, bold) => {
                    let mut ly = y + 12.0;
                    for line in lines {
                        ui.text(r[0] + 14.0, ly, line, 13.0, *bold, ink, *alpha, Align::Left);
                        ly += 18.0;
                    }
                }
                Block::Buttons(buttons) => {
                    let mut x = r[0] + 14.0;
                    for (node, label, enabled, chosen) in buttons {
                        let label = tr(label);
                        let bw = (ui.measure(&label, 12.0, true) + 28.0).max(80.0);
                        let at = [x, y + 2.0, bw, 26.0];
                        let hot = *enabled && ui.hit(at);
                        ui.fill(at, 9.0, ui.accent, if !enabled { 0.35 } else if hot || *chosen { 1.0 } else { 0.85 });
                        ui.text(at[0] + bw / 2.0, at[1] + 17.0, &label, 12.0, true, [1.0; 3], 1.0, Align::Center);
                        if hot && ui.click {
                            ui.click = false;
                            pressed = Some(*node);
                        }
                        x += bw + 8.0;
                    }
                }
            }
            y += tall(b);
        }
        // a click inside the card is the card's
        if ui.click && ui.hit(r) {
            ui.click = false;
        }
        let plugin = p.plugin.clone();
        self.extensions.panel = Some(p);
        if let Some(node) = pressed {
            self.extensions.put(&plugin, Input::Event(Event::Pressed(node)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::key_is;

    #[test]
    fn a_shortcut_is_the_keys_place_with_the_very_modifiers() {
        assert!(key_is("Ctrl+Shift+A", true, true, false, 30, false));
        assert!(key_is("Ctrl+Shift+Enter", true, true, false, 28, true));
        assert!(!key_is("Ctrl+Shift+A", true, false, false, 30, false));
        assert!(!key_is("Ctrl+Shift+A", true, true, false, 31, false));
        assert!(!key_is("A", false, false, false, 30, false));
    }
}
