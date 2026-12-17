//! What the user turned on for single sites: the browser keeps it, the engine does it (web/engine/sites.js).

use crate::Web;
use chebrium::appmenu::Item;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The switches of a site, in the order of their commands: what the menu says.
pub const SWITCHES: [&str; 8] = ["Allow Copying and Right Click", "Allow Pasting", "Always “In Front of the Screen”", "Don’t Let It Hold Me", "Dark Colours", "Full Screen Stays in Tab", "Hide Screen Size", "Theme Colours"];
/// What `sites.js` calls the switches (none for the one of the window).
const FEATURES: [Option<&str>; 8] = [Some("copy"), Some("paste"), Some("awake"), Some("nohold"), Some("dark"), None, Some("hidescreen"), Some("theme")];
/// What a site is told the browser is: the name kept, and in the menu.
pub const AGENTS: [(&str, &str); 4] = [("", "Memrium Web"), ("chrome", "Chrome"), ("android", "Phone (Android)"), ("iphone", "Phone (iPhone)")];
/// Where a site is told we are: name, latitude, longitude, time zone.
pub const PLACES: [(&str, &str, &str, &str); 8] = [
    ("Kyiv", "50.4501", "30.5234", "Europe/Kyiv"),
    ("Warsaw", "52.2297", "21.0122", "Europe/Warsaw"),
    ("Berlin", "52.5200", "13.4050", "Europe/Berlin"),
    ("London", "51.5074", "-0.1278", "Europe/London"),
    ("New York", "40.7128", "-74.0060", "America/New_York"),
    ("Los Angeles", "34.0522", "-118.2437", "America/Los_Angeles"),
    ("Tokyo", "35.6762", "139.6503", "Asia/Tokyo"),
    ("Sydney", "-33.8688", "151.2093", "Australia/Sydney"),
];
/// The buttons for the video in front: the engine's word and the menu's.
pub const VIDEO: [(&str, &str); 6] = [("faster", "Faster"), ("slower", "Slower"), ("normal", "Usual Speed"), ("back", "10 s Back"), ("forward", "10 s Forward"), ("controls", "Show Its Controls")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteRules {
    pub copy: bool,
    pub paste: bool,
    /// the site is not told that the tab or the window was left
    pub awake: bool,
    /// no "leave this page?", no pages added to "Back" unasked
    pub no_hold: bool,
    pub dark: bool,
    /// the page is painted with the theme's colours (not together with `dark`)
    pub theme: bool,
    /// told it has the whole screen while the window stays as it is
    pub tab_fullscreen: bool,
    /// the site is told the screen is as big as the window, always (as Firefox does with "resist fingerprinting"): it
    /// cannot tell one person's screen from another's
    pub hide_screen: bool,
    /// a first part of `AGENTS`, a name of `PLACES` (empty: as it is)
    pub agent: String,
    pub place: String,
}

impl SiteRules {
    pub fn switch(&mut self, n: usize) -> &mut bool {
        match n {
            0 => &mut self.copy,
            1 => &mut self.paste,
            2 => &mut self.awake,
            3 => &mut self.no_hold,
            4 => &mut self.dark,
            5 => &mut self.tab_fullscreen,
            6 => &mut self.hide_screen,
            _ => &mut self.theme,
        }
    }
}

/// The line that tells the engine of all sites.
pub fn line(all: &BTreeMap<String, SiteRules>) -> String {
    let mut out = "sites".to_string();
    for (host, r) in all {
        // (the marks of the line itself; no name of a site has them)
        if host.contains([' ', '|', ':', '"']) {
            continue;
        }
        let flags: String = [(r.copy, 'c'), (r.paste, 'p'), (r.awake, 'a'), (r.no_hold, 'h'), (r.dark, 'd'), (r.theme, 't'), (r.tab_fullscreen, 'f'), (r.hide_screen, 's')].into_iter().filter_map(|(on, c)| on.then_some(c)).collect();
        let agent = AGENTS.iter().find(|a| !a.0.is_empty() && a.0 == r.agent).map_or("-", |a| a.0);
        let (lat, lon, zone) = PLACES.iter().find(|p| p.0 == r.place).map_or(("-", "-", "-"), |p| (p.1, p.2, p.3));
        out.push_str(&format!(" {host}|{flags}|{agent}|{lat}|{lon}|{zone}"));
    }
    out
}

impl Web {
    /// The site in front, if it is one.
    pub(crate) fn site_here(&self) -> Option<String> {
        self.tabs.peek().filter(|t| t.own.is_none()).and_then(|t| crate::shield::site(&t.uri))
    }

    pub(crate) fn rules_here(&self) -> SiteRules {
        self.site_here().and_then(|h| self.prefs.sites.get(&h).cloned()).unwrap_or_default()
    }

    pub(crate) fn tell_sites(&mut self) {
        let line = line(&self.prefs.sites);
        self.tell(format_args!("{line}"));
    }

    /// Changes what is turned on for the site in front; `reload`: the page has to be loaded again for it.
    pub(crate) fn change_site(&mut self, reload: bool, change: impl FnOnce(&mut SiteRules)) {
        let Some(here) = self.site_here() else { return };
        let mut rules = self.rules_here();
        change(&mut rules);
        if rules == SiteRules::default() {
            self.prefs.sites.remove(&here);
        } else {
            self.prefs.sites.insert(here, rules);
        }
        self.apply_prefs();
        self.tell_sites();
        if reload {
            self.tell(format_args!("reload"));
        }
    }

    pub(crate) fn flip_switch(&mut self, n: usize) {
        // (the one whose page is told it has the screen: 5)
        let full = n == 5;
        // turned on, a feature takes hold in the page as it is; turned off, it takes a fresh page to be gone
        let was = *self.rules_here().switch(n);
        // the two darks do not go together: turning one on takes the other off, and a fresh page to be rid of it
        let other = match n {
            4 => Some(7),
            7 => Some(4),
            _ => None,
        };
        let swaps = !was && other.is_some_and(|o| *self.rules_here().switch(o));
        self.change_site((was && !full) || swaps, |r| {
            *r.switch(n) ^= true;
            if let Some(o) = other.filter(|_| swaps) {
                *r.switch(o) = false;
            }
        });
        if let Some(name) = FEATURES.get(n).copied().flatten().filter(|_| !was && !swaps && self.site_here().is_some()) {
            self.tell(format_args!("apply {name}"));
        }
        // a page that has the screen now changes over at once
        if let Some(id) = self.tabs.peek().filter(|t| full && t.full).map(|t| t.id) {
            self.page_says_full(id, true);
        }
    }

    pub(crate) fn site_menu(&self) -> Vec<Item> {
        use crate::cmd;
        let mut rules = self.rules_here();
        let here = self.site_here().is_some();
        let mut switches: Vec<Item> = SWITCHES.iter().enumerate().map(|(i, name)| Item::new(cmd::SWITCH + i as u32, *name).checked(*rules.switch(i)).enabled(here)).collect();
        let agents = AGENTS.iter().enumerate().map(|(i, a)| Item::new(cmd::AGENT + i as u32, a.1).checked(rules.agent == a.0).enabled(here)).collect();
        let mut places = vec![Item::new(cmd::PLACE, "As It Is").checked(rules.place.is_empty()).enabled(here)];
        places.extend(PLACES.iter().enumerate().map(|(i, p)| Item::new(cmd::PLACE + 1 + i as u32, p.0).checked(rules.place == p.0).enabled(here)));
        switches.extend([Item::sep(), Item::parent("Say the Browser Is", agents), Item::parent("Say We Are In", places)]);
        switches
    }

    pub(crate) fn video_menu() -> Vec<Item> {
        VIDEO.iter().enumerate().map(|(i, v)| Item::new(crate::cmd::VIDEO + i as u32, v.1)).collect()
    }

    /// A command of these menus; false: it is none of them.
    pub(crate) fn site_command(&mut self, id: u32) -> bool {
        use crate::cmd;
        let at = |first: u32, len: usize| id.checked_sub(first).map(|n| n as usize).filter(|n| *n < len);
        if let Some(n) = at(cmd::SWITCH, SWITCHES.len()) {
            self.flip_switch(n);
        } else if let Some(n) = at(cmd::AGENT, AGENTS.len()) {
            self.change_site(true, |r| r.agent = AGENTS[n].0.into());
        } else if let Some(n) = at(cmd::PLACE, PLACES.len() + 1) {
            self.change_site(true, |r| r.place = n.checked_sub(1).map_or(String::new(), |p| PLACES[p].0.into()));
        } else if let Some(n) = at(cmd::VIDEO, VIDEO.len()) {
            self.tell(format_args!("video {}", VIDEO[n].0));
        } else if id == cmd::UNCLUTTER {
            self.tell(format_args!("unclutter"));
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_is_told_of_sites_in_one_line() {
        let mut all = BTreeMap::new();
        all.insert("a.org".to_string(), SiteRules { copy: true, dark: true, agent: "chrome".into(), ..Default::default() });
        all.insert("b.org".to_string(), SiteRules { place: "Kyiv".into(), ..Default::default() });
        all.insert("bad host".to_string(), SiteRules::default());
        assert_eq!(line(&all), "sites a.org|cd|chrome|-|-|- b.org||-|50.4501|30.5234|Europe/Kyiv");
        // "full screen stays in tab" is told to the engine too: the page's idea of the screen follows it
        all.get_mut("b.org").unwrap().tab_fullscreen = true;
        assert_eq!(line(&all), "sites a.org|cd|chrome|-|-|- b.org|f|-|50.4501|30.5234|Europe/Kyiv");
        all.get_mut("b.org").unwrap().hide_screen = true;
        assert_eq!(line(&all), "sites a.org|cd|chrome|-|-|- b.org|fs|-|50.4501|30.5234|Europe/Kyiv");
    }
}
