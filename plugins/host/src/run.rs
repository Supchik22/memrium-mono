//! Calling into an extension. A fresh instance for each call: nothing of one note is left for the next, and a crash
//! leaves nothing behind. Every call has a limit of memory and of time.

use crate::manifest::Manifest;
use crate::net;
use crate::store::Store;
use memrium_core::plugins as p;
use std::sync::Once;
use std::time::{Duration, Instant};
use wasmtime::component::{Component, HasSelf, Linker};
use wasmtime::{Config, Engine, Result, Store as Wasm, StoreLimits, StoreLimitsBuilder, UpdateDeadline};

wasmtime::component::bindgen!({ path: "../wit", world: "notes-extension" });

/// The second world shares the first one's interfaces: one `Reach` serves both.
mod launch {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "launcher-extension",
        with: { "memrium:plugin/host": super::memrium::plugin::host, "memrium:plugin/types": super::memrium::plugin::types },
    });
}

mod browse {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "browser-extension",
        with: { "memrium:plugin/host": super::memrium::plugin::host, "memrium:plugin/types": super::memrium::plugin::types },
    });
}

mod look {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "preview-extension",
        with: { "memrium:plugin/host": super::memrium::plugin::host, "memrium:plugin/types": super::memrium::plugin::types },
    });
}

use browse::exports::memrium::plugin::browser as b;
use exports::memrium::plugin::notes::Shown;
use memrium::plugin::types as w;

const MEMORY: usize = 64 * 1024 * 1024;
const TICK: Duration = Duration::from_millis(10);
const TICKS: u64 = 200;
const MAX_HITS: usize = 8;
/// How much of a file a Quick Look extension is handed, and the most it may answer with.
pub const HEAD: usize = 8 * 1024 * 1024;
const PICTURE: usize = 8 * 1024 * 1024;
const LINES: usize = 300;
const MARKDOWN: usize = 256 * 1024;
const FACTS: usize = 12;
/// Requests one call may make.
const FETCHES: u8 = 4;

/// Whether `url` is an https address on a host the extension named in a `net:` permission.
fn reachable(granted: &[String], url: &str) -> bool {
    net::host_of(url).is_some_and(|host| granted.iter().any(|g| g.strip_prefix("net:") == Some(host)))
}

/// What an instance may reach.
pub struct Reach {
    plugin: String,
    store: Store,
    fetches: u8,
    /// time spent waiting for the network: it is not the extension's
    waited: Duration,
    granted: Vec<String>,
    /// a press in the extension's own element is being handled
    pressing: bool,
    copied: Option<String>,
    limits: StoreLimits,
}

impl w::Host for Reach {}

impl memrium::plugin::host::Host for Reach {
    fn log(&mut self, message: String) {
        eprintln!("extension: {}", message.chars().take(500).collect::<String>());
    }
    fn storage_get(&mut self, key: String) -> Option<Vec<u8>> {
        self.store.get(&key)
    }
    fn storage_set(&mut self, key: String, value: Vec<u8>) -> Result<(), w::Failure> {
        self.store.set(&key, &value).then_some(()).ok_or(w::Failure::TooLarge)
    }
    fn storage_remove(&mut self, key: String) {
        self.store.remove(&key);
    }
    fn storage_keys(&mut self, prefix: String) -> Vec<String> {
        self.store.keys(&prefix)
    }
    // Not built yet: another's data, addresses the person adds, models and notifications.
    fn shared_get(&mut self, _: String, _: String) -> Result<Option<Vec<u8>>, w::Failure> {
        Err(w::Failure::Unavailable)
    }
    fn shared_set(&mut self, _: String, _: String, _: Vec<u8>) -> Result<(), w::Failure> {
        Err(w::Failure::Unavailable)
    }
    fn fetch(&mut self, request: memrium::plugin::host::Request) -> Result<memrium::plugin::host::Response, w::Failure> {
        if !reachable(&self.granted, &request.url) {
            return Err(w::Failure::Denied);
        }
        if self.fetches == FETCHES {
            return Err(w::Failure::OverLimit);
        }
        self.fetches += 1;
        let asked = Instant::now();
        let got = net::fetch(&self.plugin, &request.url, request.post.as_deref(), request.content_type.as_deref());
        self.waited += asked.elapsed();
        match got {
            Ok((status, body)) => Ok(memrium::plugin::host::Response { status, body }),
            Err(net::Refused::Denied) => Err(w::Failure::Denied),
            Err(net::Refused::OverLimit) => Err(w::Failure::OverLimit),
            Err(net::Refused::TooLarge) => Err(w::Failure::TooLarge),
            Err(net::Refused::Unavailable) => Err(w::Failure::Unavailable),
        }
    }
    fn allow_typed_address(&mut self, _: u32) -> Result<(), w::Failure> {
        Err(w::Failure::Unavailable)
    }
    fn copy(&mut self, text: String) -> Result<(), w::Failure> {
        if !self.pressing {
            return Err(w::Failure::Denied);
        }
        self.copied = Some(text);
        Ok(())
    }
    fn notify(&mut self, _: String, _: String) -> Result<(), w::Failure> {
        Err(if self.granted.iter().any(|g| g == "notify") { w::Failure::Unavailable } else { w::Failure::Denied })
    }
    fn parse_sentence(&mut self, _: String) -> Result<Vec<memrium::plugin::host::Token>, w::Failure> {
        Err(if self.granted.iter().any(|g| g == "models.syntax") { w::Failure::Unavailable } else { w::Failure::Denied })
    }
}

/// What a Quick Look extension made of a file, kept to sane sizes.
#[derive(Debug, Default)]
pub struct Made {
    pub picture: Option<Vec<u8>>,
    pub text: Option<Vec<String>>,
    pub markdown: Option<String>,
    pub facts: Vec<(String, String)>,
}

impl Made {
    pub fn is_empty(&self) -> bool {
        self.picture.is_none() && self.text.is_none() && self.markdown.is_none()
    }
}

/// A PNG, a JPEG or a WebP (what the first bytes say; the program that draws it decodes it with limits of its own).
fn is_picture(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG\r\n\x1a\n") || b.starts_with(&[0xFF, 0xD8, 0xFF]) || (b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP")
}

pub struct Runner {
    engine: Engine,
}

/// A compiled extension.
pub struct Loaded {
    plugin: String,
    component: Component,
    store: Store,
    granted: Vec<String>,
}

fn line(l: w::LineStyle) -> p::Line {
    match l {
        w::LineStyle::Plain => p::Line::Plain,
        w::LineStyle::Single => p::Line::Single,
        w::LineStyle::Double => p::Line::Double,
        w::LineStyle::Dashed => p::Line::Dashed,
        w::LineStyle::Wavy => p::Line::Wavy,
        w::LineStyle::DashDot => p::Line::DashDot,
    }
}

fn content(c: w::Content) -> p::Content {
    match c {
        w::Content::Column => p::Content::Column,
        w::Content::Row => p::Content::Row,
        w::Content::Card => p::Content::Card,
        w::Content::Heading(s) => p::Content::Heading(s),
        w::Content::Text(s) => p::Content::Text(s),
        w::Content::Annotated(pieces) => p::Content::Annotated(
            pieces
                .into_iter()
                .map(|x| p::Piece { id: x.id, text: x.text, line: line(x.line), above: x.above, tint: match x.tint { w::Tint::Ink => p::Tint::Ink, w::Tint::Muted => p::Tint::Muted, w::Tint::Accent => p::Tint::Accent }, joined: x.joined, clickable: x.clickable })
                .collect(),
        ),
        w::Content::Table(rows) => p::Content::Table(rows),
        w::Content::Button(b) => p::Content::Button { label: b.label, enabled: b.enabled, chosen: b.chosen },
        w::Content::Choice(c) => p::Content::Choice { label: c.label, items: c.items.into_iter().map(|i| (i.id, i.label)).collect(), chosen: c.chosen },
        w::Content::Field(f) => p::Content::Field { label: f.label, value: f.value },
        w::Content::Toggle(t) => p::Content::Toggle { label: t.label, on: t.on },
    }
}

/// What the extension returned, as a program takes it; a tree that points outside itself is refused.
fn view(shown: Shown) -> std::result::Result<p::View, String> {
    tree(shown.view, shown.read_only)
}

fn tree(shown: w::View, read_only: bool) -> std::result::Result<p::View, String> {
    let n = shown.nodes.len() as u32;
    // (children come after their parent: no loops)
    if n == 0 || n > 2000 || shown.nodes.iter().enumerate().any(|(i, x)| x.children.iter().any(|c| *c <= i as u32 || *c >= n)) {
        return Err("the extension drew a broken tree".into());
    }
    Ok(p::View { nodes: shown.nodes.into_iter().map(|x| p::Node { id: x.id, content: content(x.content), children: x.children }).collect(), read_only })
}

fn event(e: &p::Event) -> w::Event {
    match e.clone() {
        p::Event::Pressed(n) => w::Event::Pressed(n),
        p::Event::PiecePressed { node, piece } => w::Event::PiecePressed(w::NodePiece { node, piece }),
        p::Event::Chosen { node, value } => w::Event::Chosen(w::NodeText { node, value }),
        p::Event::Typed { node, value } => w::Event::Typed(w::NodeText { node, value }),
        p::Event::Toggled { node, on } => w::Event::Toggled(w::NodeFlag { node, on }),
    }
}

impl Runner {
    pub fn new() -> Result<Runner> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config)?;
        static CLOCK: Once = Once::new();
        let ticking = engine.weak();
        CLOCK.call_once(|| {
            std::thread::spawn(move || {
                while let Some(e) = ticking.upgrade() {
                    e.increment_epoch();
                    std::thread::sleep(TICK);
                }
            });
        });
        Ok(Runner { engine })
    }

    pub fn load(&self, wasm: &[u8], manifest: &Manifest, store: Store) -> Result<Loaded> {
        Ok(Loaded { plugin: manifest.id.clone(), component: Component::new(&self.engine, wasm)?, store, granted: manifest.permissions.iter().map(|p| p.name.clone()).collect() })
    }

    fn wasm(&self, x: &Loaded, pressing: bool) -> Wasm<Reach> {
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).instances(16).tables(16).build();
        let mut store = Wasm::new(&self.engine, Reach { plugin: x.plugin.clone(), store: x.store.clone(), fetches: 0, waited: Duration::ZERO, granted: x.granted.clone(), pressing, copied: None, limits });
        store.limiter(|r| &mut r.limits);
        store.set_epoch_deadline(TICKS);
        store.epoch_deadline_callback(|mut c| {
            let waited = std::mem::take(&mut c.data_mut().waited);
            let ticks = (waited.as_millis() / TICK.as_millis()) as u64;
            if ticks == 0 {
                return Err(wasmtime::Error::msg("the extension ran too long"));
            }
            Ok(UpdateDeadline::Continue(ticks))
        });
        store
    }

    fn start(&self, x: &Loaded, pressing: bool) -> Result<(Wasm<Reach>, NotesExtension)> {
        let mut store = self.wasm(x, pressing);
        let mut linker = Linker::new(&self.engine);
        NotesExtension::add_to_linker::<_, HasSelf<Reach>>(&mut linker, |r| r)?;
        let guest = NotesExtension::instantiate(&mut store, &x.component, &linker)?;
        Ok((store, guest))
    }

    fn start_launcher(&self, x: &Loaded) -> Result<(Wasm<Reach>, launch::LauncherExtension)> {
        let mut store = self.wasm(x, false);
        let mut linker = Linker::new(&self.engine);
        launch::LauncherExtension::add_to_linker::<_, HasSelf<Reach>>(&mut linker, |r| r)?;
        let guest = launch::LauncherExtension::instantiate(&mut store, &x.component, &linker)?;
        Ok((store, guest))
    }

    /// What a launcher source offers for `query`: at most a few lines, each of a sane size.
    pub fn search(&self, x: &Loaded, plugin: &str, query: &str) -> Result<Vec<p::Hit>> {
        let (mut s, g) = self.start_launcher(x)?;
        let cut = |t: String, n: usize| t.chars().take(n).collect::<String>();
        Ok(g.memrium_plugin_launcher()
            .call_search(&mut s, query)?
            .into_iter()
            .take(MAX_HITS)
            .map(|h| p::Hit { plugin: plugin.to_string(), id: cut(h.id, 200), title: cut(h.title, 200), subtitle: h.subtitle.map(|t| cut(t, 200)), icon: h.icon.map(|t| cut(t, 60)) })
            .collect())
    }

    fn start_preview(&self, x: &Loaded) -> Result<(Wasm<Reach>, look::PreviewExtension)> {
        let mut store = self.wasm(x, false);
        let mut linker = Linker::new(&self.engine);
        look::PreviewExtension::add_to_linker::<_, HasSelf<Reach>>(&mut linker, |r| r)?;
        let guest = look::PreviewExtension::instantiate(&mut store, &x.component, &linker)?;
        Ok((store, guest))
    }

    /// What a Quick Look extension shows of a file: `head` is the start of it. A picture that is not one, and sizes past
    /// the limits, are left out.
    pub fn preview(&self, x: &Loaded, name: &str, mime: &str, size: u64, head: Vec<u8>) -> Result<std::result::Result<Made, String>> {
        use look::exports::memrium::plugin::preview as v;
        let (mut s, g) = self.start_preview(x)?;
        let shown = g.memrium_plugin_preview().call_show(&mut s, &v::File { name: name.to_string(), mime: mime.to_string(), size, head })?;
        let cut = |t: String, n: usize| t.chars().take(n).collect::<String>();
        Ok(shown.map(|sh| Made {
            picture: sh.picture.filter(|p| p.len() <= PICTURE && is_picture(p)),
            text: sh.text.map(|lines| lines.into_iter().take(LINES).map(|l| cut(l, 400)).collect()),
            markdown: sh.markdown.map(|m| cut(m, MARKDOWN)),
            facts: sh.facts.into_iter().take(FACTS).map(|f| (cut(f.name, 40), cut(f.value, 200))).collect(),
        }))
    }

    fn start_browser(&self, x: &Loaded, pressing: bool) -> Result<(Wasm<Reach>, browse::BrowserExtension)> {
        let mut store = self.wasm(x, pressing);
        let mut linker = Linker::new(&self.engine);
        browse::BrowserExtension::add_to_linker::<_, HasSelf<Reach>>(&mut linker, |r| r)?;
        let guest = browse::BrowserExtension::instantiate(&mut store, &x.component, &linker)?;
        Ok((store, guest))
    }

    /// The commands of a browser extension: (id, label, key, only with its card).
    pub fn commands(&self, x: &Loaded) -> Result<Vec<(String, String, Option<String>, bool)>> {
        let (mut s, g) = self.start_browser(x, false)?;
        let cut = |t: String| t.chars().take(80).collect::<String>();
        Ok(g.memrium_plugin_browser().call_commands(&mut s)?.into_iter().take(MAX_HITS).map(|c| (cut(c.id), cut(c.label), c.key.map(cut), c.needs_card)).collect())
    }

    /// One turn of a browser extension. Effects it has no permission for are dropped.
    pub fn turn(&self, x: &Loaded, state: &str, input: &p::Input) -> Result<std::result::Result<p::Turn, String>> {
        let has = |name: &str| x.granted.iter().any(|g| g == name);
        let pressing = matches!(input, p::Input::Event(p::Event::Pressed(_)));
        let input = match input.clone() {
            p::Input::Command(c) => b::Input::Command(c),
            p::Input::Area { title, url } => b::Input::Area(b::Page { title, url }),
            p::Input::AreaFailed(e) => b::Input::AreaFailed(e),
            p::Input::Answer(a) => b::Input::Answer(a),
            p::Input::Marked(n) => b::Input::Marked(n),
            p::Input::Event(e) => b::Input::Event(event(&e)),
            p::Input::Closed => b::Input::Closed,
        };
        let (mut s, g) = self.start_browser(x, pressing)?;
        let t = g.memrium_plugin_browser().call_handle(&mut s, state, &input)?;
        let copied = s.data_mut().copied.take();
        let cut = |t: String, n: usize| t.chars().take(n).collect::<String>();
        let effects = t
            .effects
            .into_iter()
            .take(8)
            .filter_map(|e| match e {
                b::Effect::TakeArea => Some(p::Effect::TakeArea),
                b::Effect::RetakeArea => Some(p::Effect::RetakeArea),
                b::Effect::Ask(q) => has("assistant").then(|| p::Effect::Ask(p::Question { instructions: cut(q.instructions, 4000), message: cut(q.message, 4000), with_page: q.with_page && has("page.text") })),
                b::Effect::Mark(m) => has("page.mark").then(|| p::Effect::Mark(m.into_iter().take(60).map(|m| p::Mark { colour: cut(m.colour, 20), text: cut(m.text, 300) }).collect())),
                b::Effect::ClearMarks => has("page.mark").then_some(p::Effect::ClearMarks),
                b::Effect::Close => Some(p::Effect::Close),
            })
            .collect();
        Ok(match t.view.map(|v| tree(v, false)).transpose() {
            Ok(view) if t.state.len() <= 256 * 1024 => Ok(p::Turn { state: t.state, view, effects, copied }),
            Ok(_) => Err("the extension keeps too much".into()),
            Err(e) => Err(e),
        })
    }

    /// An `open` of an address the extension has no right to reach becomes nothing.
    pub fn activate(&self, x: &Loaded, id: &str) -> Result<p::Outcome> {
        use launch::exports::memrium::plugin::launcher::Outcome;
        let (mut s, g) = self.start_launcher(x)?;
        Ok(match g.memrium_plugin_launcher().call_activate(&mut s, id)? {
            Outcome::Nothing => p::Outcome::Nothing,
            Outcome::Copy(t) if t.len() <= 64 * 1024 => p::Outcome::Copy(t),
            Outcome::Open(url) if reachable(&x.granted, &url) => p::Outcome::Open(url),
            _ => p::Outcome::Nothing,
        })
    }

    pub fn actions(&self, x: &Loaded) -> Result<Vec<(String, String)>> {
        let (mut s, g) = self.start(x, false)?;
        Ok(g.memrium_plugin_notes().call_actions(&mut s)?.into_iter().map(|a| (a.id, a.label)).collect())
    }

    /// The outer error: it crashed or ran too long. The inner: what it says itself.
    pub fn run(&self, x: &Loaded, action: &str, selection: &str) -> Result<std::result::Result<String, String>> {
        let (mut s, g) = self.start(x, false)?;
        g.memrium_plugin_notes().call_run(&mut s, action, selection)
    }

    pub fn show(&self, x: &Loaded, block: &str) -> Result<std::result::Result<p::View, String>> {
        let (mut s, g) = self.start(x, false)?;
        Ok(g.memrium_plugin_notes().call_show(&mut s, block)?.and_then(view))
    }

    #[allow(clippy::type_complexity)]
    pub fn handle(&self, x: &Loaded, block: &str, e: &p::Event) -> Result<std::result::Result<(Option<String>, p::View, Option<String>), String>> {
        let pressed = matches!(e, p::Event::Pressed(_) | p::Event::PiecePressed { .. });
        let (mut s, g) = self.start(x, pressed)?;
        let handled = g.memrium_plugin_notes().call_handle(&mut s, block, &event(e))?;
        let copied = s.data_mut().copied.take();
        Ok(handled.and_then(|h| {
            let v = view(h.shown)?;
            // a block it cannot read or that is newer than it stays as it is
            Ok((h.block.filter(|_| !v.read_only), v, copied))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::reachable;

    #[test]
    fn only_named_https_hosts_open() {
        let g = vec!["net:example.org".to_string(), "notify".to_string()];
        assert!(reachable(&g, "https://example.org/a?b#c"));
        for no in ["http://example.org", "https://example.org.evil.com/", "https://example.org@evil.com/", "https://example.org:8080/", "https://evil.com/", "notify", "https://"] {
            assert!(!reachable(&g, no), "{no}");
        }
    }
}
