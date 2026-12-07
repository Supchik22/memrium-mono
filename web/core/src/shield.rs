//! Ads and trackers on the phone: Brave's filter engine over the same lists the desktop uses. The app fetches the
//! lists; here they are made into an engine (kept serialized, so later starts are quick) that is asked about every
//! request of a page.

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// The lists, as on the desktop: file name, name shown, where it comes from.
pub const LISTS: [(&str, &str, &str); 3] = [
    ("easylist", "EasyList", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy", "EasyPrivacy", "https://easylist.to/easylist/easyprivacy.txt"),
    ("ruadlist", "RU AdList", "https://easylist-downloads.adblockplus.org/ruadlist.txt"),
];

pub struct Shield {
    engine: Engine,
}

/// What the lists on disk are: their sizes and times, so that a serialized engine made of others is not used.
fn stamp(dir: &Path) -> String {
    LISTS
        .iter()
        .map(|l| {
            let m = std::fs::metadata(dir.join(format!("{}.txt", l.0))).ok();
            let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
            format!("{}:{t};", m.map_or(0, |m| m.len()))
        })
        .collect()
}

impl Shield {
    pub fn from_text<'a>(lists: impl IntoIterator<Item = &'a str>) -> Shield {
        let mut set = FilterSet::new(false);
        for text in lists {
            set.add_filter_list(text.to_string(), ParseOptions::default());
        }
        Shield { engine: Engine::new_with_filter_set(set) }
    }

    /// The engine for the lists in `dir`; `None` when there are none yet.
    pub fn load(dir: &Path) -> Option<Shield> {
        let texts: Vec<String> = LISTS.iter().filter_map(|l| std::fs::read_to_string(dir.join(format!("{}.txt", l.0))).ok()).collect();
        if texts.is_empty() {
            return None;
        }
        let (data, marked) = (dir.join("engine.dat"), dir.join("engine.stamp"));
        let now = stamp(dir);
        if std::fs::read_to_string(&marked).ok().as_deref() == Some(&now) {
            if let Ok(bytes) = std::fs::read(&data) {
                let mut engine = Engine::default();
                if engine.deserialize(&bytes).is_ok() {
                    return Some(Shield { engine });
                }
            }
        }
        let made = Shield::from_text(texts.iter().map(String::as_str));
        let _ = std::fs::remove_file(&marked);
        if std::fs::write(&data, made.engine.serialize()).is_ok() {
            let _ = std::fs::write(&marked, now);
        }
        Some(made)
    }

    /// Whether a page at `source` may not fetch `url`. `kinds`: what it may be, as filter lists name it.
    pub fn blocks(&self, url: &str, source: &str, kinds: &str) -> bool {
        kinds.split(',').any(|kind| Request::new(url, source, kind, "GET").is_ok_and(|r| self.engine.check_network_request(&r).should_block()))
    }

    /// A style sheet that hides what the lists name for this very page (the general rules are left out).
    pub fn style(&self, url: &str) -> String {
        let mut selectors: Vec<String> = self.engine.url_cosmetic_resources(url).hide_selectors.into_iter().filter(|s| !s.contains(['{', '}'])).collect();
        selectors.sort();
        selectors.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "[Adblock Plus 2.0]\n||ads.example^\n||track.example^$third-party\n@@||ads.example/allowed^\nsite.example##.banner\n";

    #[test]
    fn blocks_as_the_list_says() {
        let s = Shield::from_text([LIST]);
        assert!(s.blocks("https://ads.example/a.js", "https://site.example/", "script"));
        assert!(!s.blocks("https://ads.example/allowed/a.js", "https://site.example/", "script"));
        assert!(s.blocks("https://track.example/p", "https://site.example/", "script,xmlhttprequest"));
        assert!(!s.blocks("https://track.example/p", "https://track.example/", "image"));
        assert!(!s.blocks("https://fine.example/a.js", "https://site.example/", "script"));
        assert!(s.style("https://site.example/x").contains(".banner{display:none!important}"));
        assert!(!s.style("https://other.example/").contains(".banner"));
    }

    #[test]
    fn kept_serialized_until_the_lists_change() {
        let dir = std::env::temp_dir().join(format!("memrium-web-shield-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(Shield::load(&dir).is_none());
        std::fs::write(dir.join("easylist.txt"), LIST).unwrap();
        assert!(Shield::load(&dir).unwrap().blocks("https://ads.example/x", "https://a.example/", "image"));
        assert!(dir.join("engine.dat").exists());
        assert!(Shield::load(&dir).unwrap().blocks("https://ads.example/x", "https://a.example/", "image"));
        std::fs::write(dir.join("easylist.txt"), "[Adblock Plus 2.0]\n||other.example^\n").unwrap();
        let s = Shield::load(&dir).unwrap();
        assert!(!s.blocks("https://ads.example/x", "https://a.example/", "image") && s.blocks("https://other.example/x", "https://a.example/", "image"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
