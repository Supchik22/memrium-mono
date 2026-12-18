//! The sound of single tabs: which tabs sound is written down for the mixer (`memrium_core::sound`), and the front one
//! can be sent to a device of its own from the menu.

use crate::{cmd, Web};
use chebrium::appmenu::Item;
use memrium_core::sound::{self, Graph, Kind, Node, WebTab};
use std::process::{Command, Stdio};

#[derive(Default)]
pub struct Sound {
    /// the tabs that have sounded, in the order they began
    tabs: Vec<u32>,
    told: Vec<WebTab>,
    /// PipeWire as it was when the menu was opened
    seen: Graph,
}

/// The file the site's icon is kept in (see `icons`), if there is one.
fn site_icon(url: &str) -> String {
    let file = crate::icons::site(url).map(|host| crate::engine::data_dir().join("icons").join(host));
    file.filter(|f| f.is_file()).map_or_else(String::new, |f| f.display().to_string())
}

impl Web {
    pub(crate) fn tab_sounds(&mut self, tab: u32, on: bool) {
        if let Some(t) = self.tabs.get(tab) {
            t.audible = on;
        }
        if on && !self.sound.tabs.contains(&tab) {
            self.sound.tabs.push(tab);
        }
    }

    /// Keeps the mixer's list of sounding tabs true to their names, and to which are still open.
    pub(crate) fn tell_sound(&mut self) {
        let tabs = &self.tabs;
        self.sound.tabs.retain(|id| tabs.all().any(|t| t.id == *id));
        let now: Vec<WebTab> = self.sound.tabs.iter().filter_map(|id| tabs.all().find(|t| t.id == *id)).map(|t| WebTab { tab: t.id, title: if t.title.is_empty() { t.uri.clone() } else { t.title.clone() }, icon: site_icon(&t.uri) }).collect();
        if now != self.sound.told {
            sound::tell_web_tabs(&now);
            self.sound.told = now;
        }
    }

    pub(crate) fn look_at_sound(&mut self) {
        self.sound.seen = sound::snapshot();
    }

    /// The front tab's streams.
    fn streams(&self) -> Vec<u32> {
        let Some(front) = self.tabs.peek().filter(|t| t.own.is_none()).map(|t| t.id) else { return Vec::new() };
        sound::match_web(&self.sound.seen, &self.sound.told).into_iter().filter(|(_, t)| t.tab == front).map(|(node, _)| node).collect()
    }

    fn sinks(&self) -> Vec<&Node> {
        self.sound.seen.nodes.values().filter(|n| n.kind == Kind::Sink).collect()
    }

    pub(crate) fn sound_menu(&self) -> Vec<Item> {
        let mut out = Vec::new();
        match self.streams().first() {
            Some(&stream) => {
                let wires = self.sound.seen.wires();
                out.extend(self.sinks().iter().enumerate().map(|(i, n)| Item::new(cmd::OUTPUT + i as u32, n.name.clone()).checked(wires.contains(&(stream, n.id)))));
            }
            None => out.push(Item::new(cmd::MIXER, "This tab makes no sound").enabled(false)),
        }
        out.push(Item::sep());
        out.push(Item::new(cmd::MIXER, "Open Mixer"));
        out
    }

    /// A command of this menu; false: it is none of them.
    pub(crate) fn sound_command(&mut self, id: u32) -> bool {
        if id == cmd::MIXER {
            let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("memrium_mixer"))).filter(|p| p.is_file());
            match Command::new(beside.unwrap_or_else(|| "memrium_mixer".into())).stdin(Stdio::null()).stdout(Stdio::null()).spawn() {
                Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
                Err(e) => self.notice = Some((e.to_string(), std::time::Instant::now())),
            }
        } else if (cmd::OUTPUT..cmd::OUTPUT + 100).contains(&id) {
            let device = self.sinks().get((id - cmd::OUTPUT) as usize).map(|n| n.id);
            if let Some(device) = device {
                for stream in self.streams() {
                    sound::move_stream(&self.sound.seen, stream, device);
                }
            }
        } else {
            return false;
        }
        true
    }
}
