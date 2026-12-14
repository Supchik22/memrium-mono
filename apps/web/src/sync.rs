//! The browser's end of the sync with the phone (see `web/WEB.md`, "Sync with the phone"): the switch, taking in what
//! the Link daemon brought, the phone's tabs, and pages sent to it. The browser never talks to the phone itself.

use crate::{cmd, Web};
use chebrium::app::{Host, Waker};
use chebrium::appmenu::Item;
use memrium_web_core::desk::{Desk, Peer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// How often the daemon's folder is looked at, while sync is on.
const LOOK: Duration = Duration::from_secs(2);
/// Tabs of a phone listed in the menu.
const LISTED: usize = 20;

#[derive(Default)]
pub struct Phones {
    /// none in tests
    pub(crate) desk: Option<Desk>,
    pub on: bool,
    pub peers: Vec<Peer>,
    /// the daemon left something
    news: Arc<AtomicBool>,
    /// set to end the thread that looks
    looking: Option<Arc<AtomicBool>>,
    waker: Option<Waker>,
}

impl Phones {
    pub fn open(data: &std::path::Path) -> Phones {
        let desk = Desk::new(data);
        Phones { on: desk.on(), peers: desk.peers(), desk: Some(desk), news: Arc::new(AtomicBool::new(true)), ..Default::default() }
    }

    /// Looks for the daemon's news while sync is on, and not at all otherwise.
    fn look(&mut self) {
        if let Some(stop) = self.looking.take() {
            stop.store(true, Ordering::Relaxed);
        }
        let (true, Some(desk), Some(waker)) = (self.on, self.desk.clone(), self.waker.clone()) else { return };
        let (stop, news) = (Arc::new(AtomicBool::new(false)), self.news.clone());
        self.looking = Some(stop.clone());
        std::thread::spawn(move || {
            let mut last = None;
            while !stop.load(Ordering::Relaxed) {
                let now = desk.news_stamp();
                if last != Some(now) {
                    last = Some(now);
                    news.store(true, Ordering::Release);
                    waker.wake();
                }
                std::thread::sleep(LOOK);
            }
        });
    }

    pub fn switch(&mut self, on: bool) {
        let Some(desk) = &self.desk else { return };
        if let Err(e) = desk.set_on(on) {
            eprintln!("memrium_web: sync: {e}");
        }
        self.on = desk.on();
        self.news.store(true, Ordering::Release);
        self.look();
    }

    /// The history was cleared: nothing as old is to come back from a phone.
    pub fn cleared(&self) {
        if let Some(Err(e)) = self.desk.as_ref().map(Desk::clear_history) {
            eprintln!("memrium_web: sync: {e}");
        }
    }

    pub fn status(&self) -> String {
        let waiting = self.desk.as_ref().map_or(0, Desk::waiting);
        let names: Vec<&str> = self.peers.iter().map(|p| p.name.as_str()).collect();
        match (self.on, names.is_empty(), waiting) {
            (false, ..) => "Off".into(),
            (true, true, _) => "No phone heard from yet".into(),
            (true, false, 0) => chebrium::i18n::trf("With {}", &[names.join(", ")]),
            (true, false, n) => chebrium::i18n::trf("With {} · {} to be sent", &[names.join(", "), n.to_string()]),
        }
    }

    /// The phones' tabs in one list, as the menu numbers them.
    fn tabs(&self) -> impl Iterator<Item = (&Peer, &memrium_web_core::Saved)> {
        self.peers.iter().flat_map(|p| p.tabs.iter().take(LISTED).map(move |t| (p, t)))
    }
}

impl Web {
    pub(crate) fn start_sync(&mut self, waker: Waker) {
        self.phones.waker = Some(waker);
        self.phones.look();
    }

    /// Takes in what the daemon left; true when there is something new to draw.
    pub(crate) fn take_phone(&mut self) -> bool {
        if !self.phones.news.swap(false, Ordering::Acquire) {
            return false;
        }
        let Some(desk) = self.phones.desk.clone() else { return false };
        self.phones.on = desk.on();
        self.phones.peers = desk.peers();
        // (pages sent from the phone open behind, asleep until chosen)
        for page in self.store.absorb(&desk) {
            self.tabs.restore(&page.url, &page.title);
        }
        true
    }

    pub(crate) fn phone_menu(&self) -> Item {
        if !self.phones.on {
            return Item::new(cmd::PHONE_SETTINGS, "Sync with Phone…");
        }
        let page = self.tabs.peek().is_some_and(|t| memrium_web_core::acceptable(&t.uri));
        let mut out: Vec<Item> = if self.phones.peers.len() < 2 {
            let name = self.phones.peers.first().map_or("Phone", |p| p.name.as_str());
            vec![Item::new(cmd::SEND_TO_PHONE, chebrium::i18n::trf("Send Page to {}", &[name.to_string()])).enabled(page)]
        } else {
            self.phones.peers.iter().enumerate().map(|(i, p)| Item::new(cmd::SEND_TO_PHONE + 1 + i as u32, chebrium::i18n::trf("Send Page to {}", &[p.name.clone()])).enabled(page)).collect()
        };
        let tabs: Vec<Item> = self.phones.tabs().enumerate().map(|(i, (_, t))| Item::new(cmd::PHONE_TABS + i as u32, crate::named(&t.title, &t.url))).collect();
        if !tabs.is_empty() {
            out.push(Item::sep());
            out.extend(tabs);
        }
        out.push(Item::sep());
        out.push(Item::new(cmd::PHONE_SETTINGS, "Sync Settings…"));
        Item::parent("Phone", out)
    }

    /// The commands of the menu above; false for any other.
    pub(crate) fn phone_command(&mut self, id: u32, host: &mut Host) -> bool {
        if id == cmd::PHONE_SETTINGS {
            self.open_settings(Some(crate::settings::Section::General));
        } else if (cmd::SEND_TO_PHONE..cmd::PHONE_TABS).contains(&id) {
            let to = (id - cmd::SEND_TO_PHONE).checked_sub(1).and_then(|i| self.phones.peers.get(i as usize)).map(|p| p.key.clone());
            let t = self.tabs.current();
            let sent = self.phones.desk.as_ref().is_some_and(|d| d.send(&t.uri, &t.title, to.as_deref()));
            t.status = if sent { "The page goes to the phone".into() } else { "This page cannot be sent".into() };
        } else if id >= cmd::PHONE_TABS {
            let url = self.phones.tabs().nth((id - cmd::PHONE_TABS) as usize).map(|(_, t)| t.url.clone());
            if let Some(url) = url {
                self.new_tab(&url);
            }
        } else {
            return false;
        }
        host.redraw = true;
        true
    }
}
