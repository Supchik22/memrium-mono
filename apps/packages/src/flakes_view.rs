//! The page of third-party flakes, laid out like the packages: a toolbar with the search, a list (the flakes added,
//! what else the profile holds, and what GitHub has) and a card about the row selected.

use crate::catalog;
use crate::flakes::{self, Flake, Found, Job, Pick};
use crate::view::{badge, paper, wrap, ROW_H, TOP_H};
use crate::PackagesApp;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::style::Tone;
use chebrium::ui::Ui;
use chebrium::widgets::{self, fit};

const CARD_W: f32 = 372.0;
const HEAD: f32 = 30.0;
const PKG: f32 = 36.0;
/// packages of one flake shown at most
const SHOWN: usize = 80;

const WARNING: &str = "A flake is a stranger's program. Installing or running its packages runs their code as you: it can read your files, your passwords and your keys. Nobody has checked it for you, unlike the packages of nixpkgs.";

fn date(seconds: u64) -> String {
    // civil date from days since the epoch (Howard Hinnant's algorithm)
    let z = (seconds / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

enum Click {
    Enable(bool),
    Select(Pick),
    Search(String),
    Job(Job, String),
    Ask(String),
    Cancel,
    Forget(String),
    Open(String),
}

struct Row {
    pick: Pick,
    title: String,
    about: String,
    glyph: &'static str,
    /// the pill at the right end, and whether it is in the accent
    tag: Option<(String, bool)>,
    section: &'static str,
}

impl PackagesApp {
    fn flake_job(&mut self, job: Job, doing: String) {
        if self.flakes.busy.is_some() {
            return;
        }
        self.flakes.busy = Some(doing);
        self.flakes.error = None;
        flakes::start(job, self.tx.clone(), self.waker.clone());
    }

    pub fn search_flakes(&mut self, words: String) {
        self.flakes.asked = Some(words.clone());
        self.flakes.searching = true;
        self.flakes.error = None;
        flakes::start(Job::Search(words), self.tx.clone(), self.waker.clone());
    }

    fn flake_rows(&self, words: &str) -> Vec<Row> {
        let s = &self.flakes;
        let q = words.trim().to_lowercase();
        let fits = |t: &str| q.split_whitespace().all(|w| t.to_lowercase().contains(w));
        let mut rows = Vec::new();
        let on = s.store.enabled;
        // an address typed or pasted: offered as it is
        let typed = flakes::address(words).ok().filter(|a| on && !s.store.flakes.iter().any(|f| f.address == *a));
        if let Some(a) = &typed {
            rows.push(Row { pick: Pick::Flake(a.clone()), title: a.clone(), about: "The address you typed".into(), glyph: "plus", tag: None, section: "THIS ADDRESS" });
        }
        for f in s.store.flakes.iter().filter(|f| on && fits(&format!("{} {}", f.address, f.description))) {
            let n = f.packages.get(&self.system).map_or(0, Vec::len);
            let have = f.packages.get(&self.system).into_iter().flatten().any(|p| s.installed(f, &self.system, p).is_some());
            let tag = if have { ("Installed".to_string(), true) } else { (format!("{n} packages"), false) };
            rows.push(Row { pick: Pick::Flake(f.address.clone()), title: f.address.clone(), about: f.description.clone(), glyph: "package", tag: Some(tag), section: "ADDED BY YOU" });
        }
        if !self.system.is_empty() {
            for e in s.others(&self.system).into_iter().filter(|e| fits(&e.name)) {
                rows.push(Row { pick: Pick::Other(e.name.clone()), title: e.name.clone(), about: e.address.clone(), glyph: "circle-check", tag: Some(("Installed".into(), true)), section: "ALSO IN YOUR PROFILE" });
            }
        }
        for f in s.found.iter().filter(|f| on && !s.store.flakes.iter().any(|a| a.address.eq_ignore_ascii_case(&f.address()))) {
            let tag = (format!("★ {}", catalog::short_count(f.stars as usize)), false);
            rows.push(Row { pick: Pick::Flake(f.address()), title: f.name.clone(), about: f.description.clone(), glyph: "boxes", tag: Some(tag), section: "ON GITHUB, MOST STARRED FIRST" });
        }
        rows
    }

    /// Draws the whole page in `r` (the sheet right of the sidebar); true while the pointer is on its toolbar's controls.
    pub fn draw_flakes(&mut self, ui: &mut Ui<'_>, r: [f32; 4], host: &mut Host) -> bool {
        let ink = ui.ink;
        let on = self.flakes.store.enabled;
        let mut click = None;
        let cy = TOP_H / 2.0;
        ui.text_raw(r[0] + 20.0, cy - 1.5, &chebrium::i18n::tr("Flakes"), 15.0, true, ink, 0.95, Align::Left);
        let sub = if !on {
            "Switched off".to_string()
        } else if let Some(doing) = &self.flakes.busy {
            doing.clone()
        } else if self.flakes.searching {
            "Asking GitHub…".to_string()
        } else {
            format!("{} added · {} on GitHub", self.flakes.store.flakes.len(), self.flakes.found.len())
        };
        let sw = 330.0f32.min(r[2] * 0.42);
        let field = [r[0] + r[2] - 16.0 - sw, cy - 15.0, sw, 30.0];
        let off = [field[0] - 12.0 - 84.0, cy - 15.0, 84.0, 30.0];
        let sub = fit(ui, &sub, 11.0, false, (off[0] - r[0] - 34.0).max(60.0));
        ui.text_raw(r[0] + 20.0, cy + 13.0, &sub, 11.0, false, ink, 0.5, Align::Left);
        let mut used = false;
        if on {
            used = ui.hit(field) || ui.hit(off);
            if ui.button(off, "Turn off", false) {
                click = Some(Click::Enable(false));
            }
            ui.text_field(field, "flake-search", &mut self.flakes.typed);
        }
        let words = ui.edit_text("flake-search").map(str::to_string).unwrap_or_else(|| self.flakes.typed.clone());
        if on {
            if words.is_empty() {
                ui.text(field[0] + 10.0, cy + 4.5, "Search flakes, or paste an address", 12.5, false, ink, 0.4, Align::Left);
            }
            ui.glyph(field[0] + field[2] - 15.0, cy, 14.0, "search", ink, 0.45);
            // Enter (or leaving the field) asks GitHub; an address is not a search
            let committed = ui.edit_text("flake-search").is_none();
            if committed && self.flakes.asked.as_deref().is_some_and(|a| a != words.trim()) && flakes::address(&words).is_err() {
                click = Some(Click::Search(words.trim().to_string()));
            }
        }
        host.redraw |= self.flakes.searching || self.flakes.busy.is_some();

        let card_w = CARD_W.min(r[2] * 0.48);
        let mut list = [r[0], TOP_H, r[2] - card_w, r[3] - TOP_H];
        if !on {
            // the warning, and the switch
            let w = (list[2] - 48.0).min(560.0);
            let lines = wrap(ui, WARNING, 12.5, false, w - 36.0, 8);
            let h = 58.0 + lines.len() as f32 * 19.0 + 50.0;
            let (x, y) = (list[0] + 24.0, TOP_H + 12.0);
            let red = ui.tone(Tone::Danger);
            ui.card([x, y, w, h], 14.0);
            ui.glyph(x + 26.0, y + 27.0, 19.0, "triangle-alert", red, 1.0);
            ui.text(x + 46.0, y + 32.0, "Third-party flakes", 15.0, true, ink, 0.97, Align::Left);
            for (i, l) in lines.iter().enumerate() {
                ui.text_raw(x + 18.0, y + 62.0 + i as f32 * 19.0, l, 12.5, false, ink, 0.78, Align::Left);
            }
            if ui.button([x + w - 198.0, y + h - 42.0, 180.0, 28.0], "I understand, turn on", true) {
                click = Some(Click::Enable(true));
            }
            list = [list[0], y + h + 8.0, list[2], (r[3] - y - h - 8.0).max(0.0)];
        }

        let rows = self.flake_rows(&words);
        if !self.flakes.selected.as_ref().is_some_and(|s| rows.iter().any(|row| row.pick == *s)) && self.flakes.busy.is_none() {
            self.flakes.selected = rows.first().map(|row| row.pick.clone());
        }
        // the rows with a header over each section
        let mut placed: Vec<(f32, Option<&str>, usize)> = Vec::new();
        let mut y = 2.0;
        let mut last = "";
        for (i, row) in rows.iter().enumerate() {
            if row.section != last {
                last = row.section;
                placed.push((y, Some(row.section), i));
                y += HEAD;
            }
            placed.push((y, None, i));
            y += ROW_H;
        }
        let area = widgets::scroll_area(ui, list, y + 10.0, &mut self.flakes.scroll);
        let (rx, rw) = (list[0] + 10.0, list[2] - 20.0);
        let (accent, dark) = (ui.accent, ui.dark);
        for (py, header, i) in placed {
            let sy = area.y(py);
            if sy > list[1] + list[3] || sy + ROW_H < list[1] {
                continue;
            }
            if let Some(h) = header {
                ui.text(rx + 12.0, sy + 20.0, h, 10.5, true, ink, 0.42, Align::Left);
                continue;
            }
            let row = &rows[i];
            let b = [rx, sy, rw, ROW_H - 4.0];
            let hov = area.hit(ui, b);
            let selected = self.flakes.selected.as_ref() == Some(&row.pick);
            if selected {
                ui.fill(b, 12.0, accent, if dark { 0.34 } else { 0.22 });
            }
            widgets::list_row(ui, b, 12.0, 0x7e00_0000 + i as u64, hov && !selected, false);
            let mid = b[1] + b[3] / 2.0;
            ui.fill([b[0] + 11.0, mid - 19.0, 38.0, 38.0], 10.0, accent, if dark { 0.24 } else { 0.14 });
            ui.glyph(b[0] + 30.0, mid, 19.0, row.glyph, accent, 0.95);
            let mut right = b[0] + b[2] - 14.0;
            if let Some((t, strong)) = &row.tag {
                right = badge(ui, right, mid - 8.0, t, if *strong { accent } else { ink }) - 8.0;
            }
            let nx = b[0] + 60.0;
            let name = fit(ui, &row.title, 13.5, true, (right - nx - 4.0).max(40.0));
            ui.text_raw(nx, mid - 3.0, &name, 13.5, true, ink, 0.95, Align::Left);
            let about = if row.about.is_empty() { "No description" } else { &row.about };
            let about = fit(ui, about, 12.0, false, b[0] + b[2] - 14.0 - nx);
            ui.text_raw(nx, mid + 14.0, &about, 12.0, false, ink, if row.about.is_empty() { 0.35 } else { 0.6 }, Align::Left);
            if hov && ui.click {
                click = Some(Click::Select(row.pick.clone()));
            }
        }
        if on && rows.is_empty() && !self.flakes.searching {
            ui.text(list[0] + list[2] / 2.0, area.y(70.0), "Nothing found", 14.0, true, ink, 0.55, Align::Center);
        }
        area.end(ui);

        let card = [r[0] + r[2] - card_w, TOP_H, card_w - 12.0, r[3] - TOP_H - 12.0];
        if let Some(c) = self.draw_flake_card(ui, card, host) {
            click = Some(c);
        }

        match click {
            Some(Click::Enable(v)) => {
                self.flakes.store.enabled = v;
                self.flakes.confirm = None;
                self.flakes.error = self.flakes.store.save().err().map(|e| e.to_string());
                if v {
                    self.search_flakes(String::new());
                }
            }
            Some(Click::Select(p)) => {
                self.flakes.selected = Some(p);
                self.flakes.confirm = None;
                self.flakes.card_scroll = 0.0;
            }
            Some(Click::Search(w)) => self.search_flakes(w),
            Some(Click::Job(job, doing)) => {
                self.flakes.confirm = None;
                self.flake_job(job, doing);
            }
            Some(Click::Ask(t)) => self.flakes.confirm = Some(t),
            Some(Click::Cancel) => self.flakes.confirm = None,
            Some(Click::Forget(a)) => {
                self.flakes.store.flakes.retain(|f| f.address != a);
                self.flakes.error = self.flakes.store.save().err().map(|e| e.to_string());
            }
            Some(Click::Open(url)) => {
                let _ = std::process::Command::new("xdg-open").arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
            }
            None => {}
        }
        host.redraw |= ui.click;
        used
    }

    fn draw_flake_card(&mut self, ui: &mut Ui<'_>, card: [f32; 4], host: &mut Host) -> Option<Click> {
        let ink = ui.ink;
        let red = ui.tone(Tone::Danger);
        let paper = paper(ui);
        ui.fill(card, 18.0, paper, if ui.dark { 0.05 } else { 0.5 });
        let (x, cw) = (card[0] + 18.0, card[2] - 36.0);
        let mut click = None;
        let area = widgets::scroll_area(ui, [card[0], card[1] + 4.0, card[2], card[3] - 8.0], self.flakes.card_height, &mut self.flakes.card_scroll);
        let mut y = 18.0;
        if let Some(e) = &self.flakes.error {
            for l in wrap(ui, e, 12.0, false, cw, 4) {
                ui.text_raw(x, area.y(y + 10.0), &l, 12.0, false, red, 1.0, Align::Left);
                y += 17.0;
            }
            y += 10.0;
        }
        if let Some(doing) = &self.flakes.busy {
            let accent = ui.accent;
            for l in wrap(ui, doing, 12.5, true, cw, 3) {
                ui.text_raw(x, area.y(y + 10.0), &l, 12.5, true, accent, 1.0, Align::Left);
                y += 18.0;
            }
            y += 10.0;
        }
        let Some(pick) = self.flakes.selected.clone() else {
            ui.glyph(card[0] + card[2] / 2.0, card[1] + card[3] * 0.4, 36.0, "boxes", ink, 0.18);
            area.end(ui);
            return None;
        };
        match &pick {
            Pick::Other(name) => {
                let address = self.flakes.elements.iter().find(|e| e.name == *name).map(|e| e.address.clone()).unwrap_or_default();
                let t = fit(ui, name, 18.0, true, cw);
                ui.text_raw(x, area.y(y + 16.0), &t, 18.0, true, ink, 0.97, Align::Left);
                y += 34.0;
                for l in wrap(ui, &format!("In your profile, from {address}"), 12.5, false, cw, 4) {
                    ui.text_raw(x, area.y(y + 10.0), &l, 12.5, false, ink, 0.7, Align::Left);
                    y += 18.0;
                }
                let b = [x, area.y(y + 12.0), 110.0, 30.0];
                if ui.danger_button(b, "Remove") && area.hit(ui, b) {
                    click = Some(Click::Job(Job::Remove(name.clone()), format!("Removing {name}…")));
                }
                y += 52.0;
            }
            Pick::Flake(address) => {
                let added: Option<Flake> = self.flakes.store.flakes.iter().find(|f| f.address == *address).cloned();
                let found: Option<Found> = self.flakes.found.iter().find(|f| f.address().eq_ignore_ascii_case(address)).cloned();
                let title = found.as_ref().map_or_else(|| address.clone(), |f| f.name.clone());
                for l in wrap(ui, &title, 18.0, true, cw, 2) {
                    let l = fit(ui, &l, 18.0, true, cw);
                    ui.text_raw(x, area.y(y + 16.0), &l, 18.0, true, ink, 0.97, Align::Left);
                    y += 25.0;
                }
                y += 4.0;
                let about = added.as_ref().map(|f| f.description.clone()).filter(|d| !d.is_empty()).or_else(|| found.as_ref().map(|f| f.description.clone())).unwrap_or_default();
                for l in wrap(ui, &about, 13.0, false, cw, 5) {
                    ui.text_raw(x, area.y(y + 10.0), &l, 13.0, false, ink, 0.85, Align::Left);
                    y += 18.5;
                }
                y += 10.0;
                let mut facts: Vec<(&str, String)> = Vec::new();
                if let Some(f) = &found {
                    facts.push(("Stars", catalog::grouped(f.stars as usize)));
                    facts.push(("Updated", f.updated.clone()));
                    if !f.license.is_empty() {
                        facts.push(("License", f.license.clone()));
                    }
                    if f.archived {
                        facts.push(("State", "Archived: no longer looked after".into()));
                    }
                }
                if let Some(f) = &added {
                    facts.push(("Pinned", format!("{} of {}", f.revision, date(f.modified))));
                }
                for (k, v) in facts {
                    ui.text(x, area.y(y + 10.0), k, 11.5, false, ink, 0.45, Align::Left);
                    let v = fit(ui, &v, 12.0, false, cw - 76.0);
                    ui.text_raw(x + 76.0, area.y(y + 10.0), &v, 12.0, false, ink, 0.9, Align::Left);
                    y += 20.0;
                }
                if let Some(repo) = address.strip_prefix("github:") {
                    let b = [x, area.y(y + 6.0), 140.0, 28.0];
                    if ui.button(b, "Open on GitHub", false) && area.hit(ui, b) {
                        click = Some(Click::Open(format!("https://github.com/{repo}")));
                    }
                    y += 42.0;
                    if let Some(repo) = crate::readme::repo_of(&format!("github:{repo}")) {
                        let view = [area.rect[1], area.rect[1] + area.rect[3]];
                        let (h, jump) = self.draw_readme(ui, &repo, x, cw, area.y(y), view, host);
                        if let Some(j) = jump {
                            self.flakes.card_scroll = (y + j - 8.0).max(0.0);
                        }
                        y += h + 16.0;
                    }
                }
                y += 4.0;
                match added {
                    None => {
                        for l in wrap(ui, WARNING, 12.0, false, cw, 8) {
                            ui.text_raw(x, area.y(y + 10.0), &l, 12.0, false, red, 0.95, Align::Left);
                            y += 17.0;
                        }
                        let b = [x, area.y(y + 12.0), 200.0, 32.0];
                        if ui.button(b, "List its packages", true) && area.hit(ui, b) {
                            click = Some(Click::Job(Job::Inspect(address.clone()), format!("Fetching and reading {address}…")));
                        }
                        y += 54.0;
                        for l in wrap(ui, "This only fetches the flake and reads the names. Nothing of it is built or run.", 11.5, false, cw, 3) {
                            ui.text_raw(x, area.y(y + 8.0), &l, 11.5, false, ink, 0.5, Align::Left);
                            y += 16.0;
                        }
                    }
                    Some(f) => {
                        let check = [x, area.y(y), 110.0, 28.0];
                        let forget = [x + 118.0, area.y(y), 90.0, 28.0];
                        if ui.button(check, "Check again", false) && area.hit(ui, check) {
                            click = Some(Click::Job(Job::Inspect(f.address.clone()), format!("Looking at {}…", f.address)));
                        }
                        if ui.danger_button(forget, "Forget") && area.hit(ui, forget) {
                            click = Some(Click::Forget(f.address.clone()));
                        }
                        y += 44.0;
                        let system = self.system.clone();
                        let names = f.packages.get(&system).cloned().unwrap_or_default();
                        ui.text(x, area.y(y + 12.0), "PACKAGES", 10.5, true, ink, 0.42, Align::Left);
                        y += 20.0;
                        if names.is_empty() {
                            let offers: Vec<&str> = f.packages.keys().map(String::as_str).collect();
                            let line = if offers.is_empty() { "It offers no packages.".to_string() } else { format!("None for {system}. It has them for: {}.", offers.join(", ")) };
                            for l in wrap(ui, &line, 12.0, false, cw, 4) {
                                ui.text_raw(x, area.y(y + 12.0), &l, 12.0, false, ink, 0.65, Align::Left);
                                y += 17.0;
                            }
                        }
                        for n in names.iter().take(SHOWN) {
                            let target = flakes::installable(&f, &system, n);
                            let have = self.flakes.installed(&f, &system, n).map(|e| e.name.clone());
                            let confirm = self.flakes.confirm.as_deref() == Some(target.as_str());
                            chebrium::widgets::hline(ui, [x, area.y(y), cw, 1.0]);
                            let name = fit(ui, n, 13.0, have.is_some(), cw - 96.0);
                            ui.text_raw(x, area.y(y + 23.0), &name, 13.0, have.is_some(), ink, 0.92, Align::Left);
                            let b = [x + cw - 86.0, area.y(y + 5.0), 86.0, 26.0];
                            if let Some(element) = have {
                                if ui.danger_button(b, "Remove") && area.hit(ui, b) {
                                    click = Some(Click::Job(Job::Remove(element), format!("Removing {n}…")));
                                }
                            } else if !confirm && ui.button(b, "Install…", false) && area.hit(ui, b) {
                                click = Some(Click::Ask(target.clone()));
                            }
                            y += PKG;
                            if confirm {
                                for l in wrap(ui, &format!("From {} at {}. Only if you trust its authors.", f.address, f.revision), 11.5, false, cw, 4) {
                                    ui.text_raw(x, area.y(y + 8.0), &l, 11.5, false, red, 1.0, Align::Left);
                                    y += 16.0;
                                }
                                let yes = [x, area.y(y + 6.0), 160.0, 28.0];
                                let no = [x + 168.0, yes[1], 80.0, 28.0];
                                if ui.button(yes, "Yes, run their code", true) && area.hit(ui, yes) {
                                    click = Some(Click::Job(Job::Install(target), format!("Installing {n}: nix may have to build it, which can take long…")));
                                }
                                if ui.button(no, "Cancel", false) && area.hit(ui, no) {
                                    click = Some(Click::Cancel);
                                }
                                y += 44.0;
                            }
                        }
                        if names.len() > SHOWN {
                            ui.text_raw(x, area.y(y + 14.0), &format!("and {} more", names.len() - SHOWN), 11.5, false, ink, 0.5, Align::Left);
                            y += 20.0;
                        }
                    }
                }
            }
        }
        area.end(ui);
        self.flakes.card_height = y + 18.0;
        click
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        assert_eq!(super::date(0), "1970-01-01");
        assert_eq!(super::date(1_796_376_000), "2026-12-04");
    }
}
