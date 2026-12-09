//! The shield: ads and trackers blocked by WebKit's content rules, made here from the public filter lists with Brave's
//! parser (`adblock`); the button in the address pill, its panel, and switching it off for a site.

use crate::look::Colors;
use crate::Web;
use adblock::lists::{FilterSet, ParseOptions};
use chebrium::app::{Host, Waker};
use chebrium::draw::Align;
use chebrium::form::Form;
use chebrium::ui::Ui;
use chebrium::widgets::fit;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The filter lists: the name of its files, the name shown, where it comes from.
const LISTS: [(&str, &str, &str); 3] = [
    ("easylist", "EasyList", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy", "EasyPrivacy", "https://easylist.to/easylist/easyprivacy.txt"),
    ("ruadlist", "RU AdList", "https://easylist-downloads.adblockplus.org/ruadlist.txt"),
];
/// A list older than this is fetched anew.
const OLD: Duration = Duration::from_secs(4 * 24 * 3600);

enum Event {
    /// rules ready for the engine: list, when its text was fetched, the file, how many
    Rules { list: &'static str, stamp: u64, file: PathBuf, count: usize },
    Failed(String),
}

#[derive(Default)]
pub struct Shield {
    pub open: bool,
    rect: [f32; 4],
    pub button: [f32; 4],
    /// where the lists are kept (nowhere: in tests)
    pub dir: Option<PathBuf>,
    pub waker: Option<Waker>,
    work: Option<Receiver<Event>>,
    /// per list: stamp, rules in it, whether the engine has taken them
    lists: Vec<(&'static str, u64, usize, bool)>,
    /// lines the engine is to be told
    pub lines: Vec<String>,
    error: Option<String>,
    /// what the engine was last told: blocking at all, and the sites left alone
    told: Option<(bool, Vec<String>)>,
}

/// The site of an address, as exceptions name it.
pub fn site(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    let host = host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(host, |h| h.0);
    let host = host.strip_prefix("www.").unwrap_or(host).to_ascii_lowercase();
    (!host.is_empty() && !host.contains(char::is_whitespace)).then_some(host)
}

/// Whether `host` is left alone: it, or a domain it belongs to, is among `excepted`.
pub fn left_alone(excepted: &[String], host: &str) -> bool {
    excepted.iter().any(|e| host == e || host.strip_suffix(e.as_str()).is_some_and(|rest| rest.ends_with('.')))
}

/// A list's text as WebKit's content rules, and how many there are.
pub fn convert(text: String) -> Result<(String, usize), String> {
    let mut set = FilterSet::new(true);
    set.add_filter_list(text, ParseOptions::default());
    let (rules, _) = set.into_content_blocking().map_err(|()| "the list could not be turned into rules")?;
    if rules.is_empty() {
        return Err("the list holds no rules".into());
    }
    Ok((serde_json::to_string(&rules).map_err(|e| e.to_string())?, rules.len()))
}

fn age(file: &Path) -> Option<Duration> {
    std::fs::metadata(file).ok()?.modified().ok()?.elapsed().ok()
}

fn stamp(file: &Path) -> u64 {
    std::fs::metadata(file).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn fetch(url: &str, to: &Path) -> Result<(), String> {
    let part = to.with_extension("part");
    let ran = Command::new("curl").args(["--silent", "--show-error", "--fail", "--location", "--max-time", "90", "--output"]).arg(&part).arg(url).stdin(Stdio::null()).output();
    let out = ran.map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    // (an error page of some network is not a filter list)
    let start = std::fs::read_to_string(&part).map_err(|e| e.to_string())?;
    if !start.trim_start().starts_with('[') {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{url} sent something else than a filter list"));
    }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// The rules of one list, made anew when its text is newer than they are.
fn rules(dir: &Path, list: &'static str) -> Result<Event, String> {
    let (text, file, count) = (dir.join(format!("{list}.txt")), dir.join(format!("{list}.json")), dir.join(format!("{list}.count")));
    let stamp = stamp(&text);
    let kept = std::fs::read_to_string(&count).ok().and_then(|c| {
        let (s, n) = c.trim().split_once(' ')?;
        (s.parse::<u64>().ok()? == stamp && file.is_file()).then(|| n.parse::<usize>().ok())?
    });
    let count_of = match kept {
        Some(n) => n,
        None => {
            let (json, n) = convert(std::fs::read_to_string(&text).map_err(|e| e.to_string())?)?;
            std::fs::write(&file, json).map_err(|e| e.to_string())?;
            let _ = std::fs::write(&count, format!("{stamp} {n}"));
            n
        }
    };
    Ok(Event::Rules { list, stamp, file, count: count_of })
}

impl Shield {
    /// Brings the rules up to date on a thread of their own: what is already here first, then what is old or missing
    /// (`all`: every list) is fetched.
    pub fn refresh(&mut self, all: bool) {
        let (Some(dir), Some(waker), None) = (self.dir.clone(), self.waker.clone(), self.work.as_ref()) else { return };
        let (tx, rx) = channel();
        self.work = Some(rx);
        self.error = None;
        std::thread::spawn(move || {
            let say = |e: Event| {
                let _ = tx.send(e);
                waker.wake();
            };
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return say(Event::Failed(e.to_string()));
            }
            if !all {
                for (list, ..) in LISTS {
                    if dir.join(format!("{list}.txt")).is_file() {
                        say(rules(&dir, list).unwrap_or_else(Event::Failed));
                    }
                }
            }
            for (list, _, url) in LISTS {
                let text = dir.join(format!("{list}.txt"));
                if all || age(&text).is_none_or(|a| a > OLD) {
                    match fetch(url, &text).and_then(|()| rules(&dir, list)) {
                        Ok(e) => say(e),
                        Err(e) => say(Event::Failed(e)),
                    }
                }
            }
            waker.wake();
        });
    }

    /// Takes what the thread has made.
    pub fn take(&mut self) -> bool {
        let Some(rx) = &self.work else { return false };
        let mut heard = false;
        loop {
            match rx.try_recv() {
                Ok(Event::Rules { list, stamp, file, count }) => {
                    heard = true;
                    if self.lists.iter().any(|l| l.0 == list && l.1 == stamp) {
                        continue;
                    }
                    self.lists.retain(|l| l.0 != list);
                    self.lists.push((list, stamp, count, false));
                    self.lines.push(format!("rules {list} {stamp} {}", file.display()));
                }
                Ok(Event::Failed(why)) => {
                    heard = true;
                    eprintln!("memrium_web: filter lists: {why}");
                    self.error = Some(why);
                }
                Err(TryRecvError::Empty) => return heard,
                Err(TryRecvError::Disconnected) => {
                    self.work = None;
                    return true;
                }
            }
        }
    }

    /// The engine took a list's rules, or could not.
    pub fn taken(&mut self, list: &str, why: Option<&str>) {
        match why {
            None => self.lists.iter_mut().filter(|l| l.0 == list).for_each(|l| l.3 = true),
            Some(why) => {
                eprintln!("memrium_web: rules of {list}: {why}");
                self.error = Some(format!("{list}: {why}"));
            }
        }
    }

    /// Tells of a change of what is blocked, once.
    pub fn sync(&mut self, on: bool, excepted: &[String]) {
        if self.told.as_ref().is_some_and(|t| t.0 == on && t.1 == excepted) {
            return;
        }
        self.told = Some((on, excepted.to_vec()));
        self.lines.push(format!("block {}", u8::from(on)));
        self.lines.push(format!("excepts {}", excepted.join(" ")));
    }

    pub fn status(&self) -> String {
        let ready: usize = self.lists.iter().filter(|l| l.3).map(|l| l.2).sum();
        let oldest = self.lists.iter().map(|l| l.1).min();
        match (ready, &self.error) {
            (0, Some(_)) => "The filter lists could not be loaded".into(),
            (0, None) => "Preparing the filter lists…".into(),
            (n, _) if self.work.is_some() => format!("{n} rules · updating…"),
            (n, _) => {
                let days = oldest.and_then(|s| SystemTime::now().duration_since(UNIX_EPOCH + Duration::from_secs(s)).ok()).map_or(0, |a| a.as_secs() / 86400);
                let when = match days {
                    0 => "today".to_string(),
                    1 => "yesterday".to_string(),
                    d => format!("{d} days ago"),
                };
                format!("{n} rules · lists from {when}")
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    /// Whether a point is on the open panel.
    pub fn over(&self, p: [f32; 2]) -> bool {
        let r = self.rect;
        self.open && p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
    }

    /// The names of the lists, for the settings.
    pub fn names() -> String {
        LISTS.map(|l| l.1).join(", ")
    }
}

impl Web {
    /// Switches blocking for the site in front, or (`None`) everywhere, and loads the page anew as it now is.
    pub(crate) fn set_shield(&mut self, here: Option<&str>, on: bool) {
        match here {
            Some(host) => {
                self.prefs.unblocked.retain(|e| !left_alone(std::slice::from_ref(e), host));
                if !on {
                    self.prefs.unblocked.push(host.to_string());
                }
            }
            None => self.prefs.block_ads = on,
        }
        self.apply_prefs();
        self.shield.sync(self.prefs.block_ads, &self.prefs.unblocked);
        self.tell_shield();
        if !self.in_own_page() {
            self.tell(format_args!("reload"));
        }
    }

    pub(crate) fn tell_shield(&mut self) {
        if self.engine.is_none() {
            return;
        }
        for line in std::mem::take(&mut self.shield.lines) {
            self.tell(format_args!("{line}"));
        }
    }

    /// The panel under the shield.
    pub(crate) fn shield_panel(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, c: Colors, host: &mut Host) {
        let here = self.tabs.peek().filter(|t| t.own.is_none()).and_then(|t| site(&t.uri));
        let Some(here) = here.filter(|_| self.shield.open) else {
            (self.shield.open, self.shield.rect) = (false, [0.0; 4]);
            return;
        };
        let ink = ui.ink;
        let width = 340.0f32.min(w - 16.0);
        let x = (self.shield.button[0] + self.shield.button[2] / 2.0 - width + 40.0).clamp(8.0, (w - width - 8.0).max(8.0));
        let r = [x, top + 6.0, width, 202.0];
        if ui.click && !self.shield.over(ui.mouse) && self.shield.rect[2] > 0.0 && !ui.hit(self.shield.button) {
            self.shield.open = false;
            host.redraw = true;
            return;
        }
        self.shield.rect = r;
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 15.0, ink, 0.18);
        ui.fill(r, 14.0, c.bar, 1.0);
        let everywhere = self.prefs.block_ads;
        let on_here = everywhere && !left_alone(&self.prefs.unblocked, &here);
        let accent = ui.accent;
        ui.glyph(r[0] + 28.0, r[1] + 28.0, 22.0, if on_here { "shield-check" } else { "shield-off" }, if on_here { accent } else { ink }, if on_here { 1.0 } else { 0.55 });
        let name = fit(ui, &here, 14.0, true, width - 70.0);
        ui.text_raw(r[0] + 50.0, r[1] + 26.0, &name, 14.0, true, ink, 0.95, Align::Left);
        ui.text_raw(r[0] + 50.0, r[1] + 43.0, if on_here { "Ads and trackers are blocked here" } else { "Nothing is blocked here" }, 11.5, false, ink, 0.6, Align::Left);
        let mut f = Form::new(r[0] + 16.0, r[1] + 80.0, width - 32.0, 38.0);
        let (mut site_on, mut all_on) = (on_here, everywhere);
        f.toggle(ui, "Block on this site", &mut site_on);
        f.toggle(ui, "Block on all sites", &mut all_on);
        chebrium::widgets::hline(ui, [r[0] + 16.0, r[1] + 145.0, width - 32.0, 1.0]);
        let status = fit(ui, &self.shield.status(), 11.5, false, width - 130.0);
        ui.text_raw(r[0] + 16.0, r[1] + 177.0, &status, 11.5, false, ink, 0.6, Align::Left);
        if !self.shield.busy() && ui.button([r[0] + width - 96.0, r[1] + 158.0, 80.0, 28.0], "Update", false) {
            self.shield.refresh(true);
        }
        if all_on != everywhere {
            self.set_shield(None, all_on);
            host.redraw = true;
        } else if site_on != on_here {
            if site_on {
                self.prefs.block_ads = true;
            }
            self.set_shield(Some(&here), site_on);
            host.redraw = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_and_their_exceptions() {
        assert_eq!(site("https://www.Example.com:8080/a"), Some("example.com".into()));
        assert_eq!(site("file:///tmp"), None);
        let e = vec!["example.com".to_string()];
        assert!(left_alone(&e, "example.com") && left_alone(&e, "news.example.com") && !left_alone(&e, "badexample.com"));
    }

    #[test]
    fn a_list_becomes_rules() {
        let (json, n) = convert("[Adblock Plus 2.0]\n||ads.example^\nexample.com##.banner\n".into()).unwrap();
        assert!(n >= 2 && json.contains("\"block\"") && json.contains("css-display-none"));
    }
}
