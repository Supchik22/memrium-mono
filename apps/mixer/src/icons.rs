//! The programs' own icons for their cards (and a site's for a tab of Memrium Web), found by a thread of their own:
//! reading every desktop file and the icon theme takes a moment.

use chebrium::app::Waker;
use chebrium::picture::Pic;
use memrium_core::apps::{self, AppEntry, IconIndex};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

const PX: u32 = 96;

/// What to look for: a site's icon as the browser keeps it, else what the program says of itself, in this order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wanted {
    pub site: String,
    pub names: Vec<String>,
}

pub struct Finder {
    apps: Vec<AppEntry>,
    theme: IconIndex,
}

impl Finder {
    pub fn new() -> Finder {
        Finder { apps: apps::scan(), theme: IconIndex::build() }
    }

    pub fn find(&self, w: &Wanted) -> Option<Pic> {
        if let Some(pic) = (!w.site.is_empty()).then(|| site_icon(&w.site)).flatten() {
            return Some(pic);
        }
        let image = w.names.iter().filter(|n| !n.is_empty()).find_map(|name| {
            let lower = name.to_lowercase();
            let entry = apps::find_for_app_id(&self.apps, name).or_else(|| apps::find_for_app_id(&self.apps, &lower.replace(' ', "-"))).or_else(|| self.apps.iter().find(|a| a.name.to_lowercase() == lower || a.wm_class.to_lowercase() == lower.replace(' ', "")));
            match entry {
                Some(e) if e.icon.starts_with('/') => apps::load_icon_file(std::path::Path::new(&e.icon), PX),
                Some(e) => self.theme.load(&e.icon, PX),
                None => self.theme.load(name, PX).or_else(|| self.theme.load(&lower, PX)),
            }
        })?;
        Some(Pic::from_rgba(image.width(), image.height(), &image))
    }
}

/// The browser's file: width and height (little-endian u32), then premultiplied BGRA.
fn site_icon(path: &str) -> Option<Pic> {
    let bytes = std::fs::read(path).ok()?;
    let w = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
    let h = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
    let data = bytes.get(8..)?;
    (w > 0 && h > 0 && w <= 256 && h <= 256 && data.len() == (w * h * 4) as usize).then(|| Pic::from_bgra(w, h, data.to_vec(), false, true))
}

#[derive(Default)]
pub struct Icons {
    /// `None`: asked for, not there (yet)
    known: HashMap<Wanted, Option<Arc<Pic>>>,
    asks: Option<Sender<Wanted>>,
    found: Option<Receiver<(Wanted, Option<Arc<Pic>>)>>,
}

impl Icons {
    pub fn start(&mut self, waker: Waker) {
        let (asks, asked) = channel::<Wanted>();
        let (say, found) = channel();
        (self.asks, self.found) = (Some(asks), Some(found));
        std::thread::spawn(move || {
            let mut finder = None;
            for w in asked {
                let pic = finder.get_or_insert_with(Finder::new).find(&w).map(Arc::new);
                if say.send((w, pic)).is_err() {
                    break;
                }
                waker.wake();
            }
        });
    }

    pub fn put(&mut self, w: Wanted, pic: Option<Arc<Pic>>) {
        self.known.insert(w, pic);
    }

    pub fn get(&mut self, w: &Wanted) -> Option<Arc<Pic>> {
        for (w, pic) in self.found.iter().flat_map(|f| f.try_iter()) {
            self.known.insert(w, pic);
        }
        if let Some(known) = self.known.get(w) {
            return known.clone();
        }
        if let Some(asks) = &self.asks {
            let _ = asks.send(w.clone());
            self.known.insert(w.clone(), None);
        }
        None
    }
}
