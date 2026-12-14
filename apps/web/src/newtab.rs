//! `memrium://new-tab`: what a new tab shows, drawn by the browser itself: a place to type, and the pages one goes to
//! (the bookmarks first, then the sites visited most).

use crate::look::Colors;
use crate::store::Store;
use crate::toolbar::shown;
use crate::Web;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, fit};

pub const ADDRESS: &str = "memrium://new-tab";

pub fn is(url: &str) -> bool {
    url.strip_prefix("memrium:").is_some_and(|r| matches!(r.trim_matches('/'), "new-tab" | "newtab"))
}

const TILE: [f32; 2] = [112.0, 108.0];
const COLUMNS: usize = 5;
const ROWS: usize = 2;

/// The pages offered, as (address, name): bookmarks, then sites by how often they were visited, one for each host.
pub fn offered(store: &Store, n: usize) -> Vec<(String, String)> {
    let host = |url: &str| shown(url).0.to_string();
    let mut out: Vec<(String, String)> = store.bookmarks.iter().filter(|b| !b.removed).take(n).map(|b| (b.url.clone(), if b.title.is_empty() { host(&b.url) } else { b.title.clone() })).collect();
    let mut taken: Vec<String> = out.iter().map(|o| host(&o.0)).collect();
    // visits of each site together; a site is opened at its most visited page
    let mut sites: Vec<(String, u32, &str, u32)> = Vec::new();
    for v in store.history.iter().filter(|v| v.url.starts_with("http")) {
        let h = host(&v.url);
        match sites.iter_mut().find(|s| s.0 == h) {
            Some(s) => {
                s.1 += v.visits;
                if v.visits > s.3 {
                    (s.2, s.3) = (&v.url, v.visits);
                }
            }
            None => sites.push((h, v.visits, &v.url, v.visits)),
        }
    }
    sites.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (h, _, url, _) in sites {
        if out.len() >= n {
            break;
        }
        if !taken.contains(&h) {
            out.push((url.to_string(), h.clone()));
            taken.push(h);
        }
    }
    out
}

impl Web {
    pub(crate) fn new_tab_page(&mut self, ui: &mut Ui<'_>, area: [f32; 4], c: Colors, host: &mut Host) {
        let ink = ui.ink;
        ui.fill(area, 0.0, c.bar, 1.0);
        let mid = area[0] + area[2] / 2.0;
        let columns = (((area[2] - 40.0) / TILE[0]) as usize).clamp(2, COLUMNS);
        let pages = offered(&self.store, columns * ROWS);
        let rows = pages.len().div_ceil(columns);
        let height = 120.0 + rows as f32 * TILE[1];
        let top = area[1] + ((area[3] - height) * 0.38).max(20.0);
        ui.push_clip(area);
        ui.text(mid, top + 30.0, "Memrium", 34.0, true, ink, 0.92, Align::Center);
        // the place to type is the address field: pressing here puts the keyboard there
        let w = (area[2] - 48.0).clamp(240.0, 540.0);
        let pill = [mid - w / 2.0, top + 56.0, w, 44.0];
        let over = ui.hit(pill);
        let round = ui.corner(22.0);
        ui.boxed("field", if over { "hover" } else { "" }, pill, round, 1.0);
        ui.glyph(pill[0] + 22.0, pill[1] + 22.0, 16.0, "search", ink, 0.6);
        ui.text(pill[0] + 42.0, pill[1] + 27.0, "Search or type an address", 14.0, false, ink, 0.5, Align::Left);
        if over {
            ui.want_cursor(Cursor::Text);
            if ui.click {
                self.want_address = true;
                host.redraw = true;
            }
        }
        let mut taken = None;
        for (i, (url, name)) in pages.iter().enumerate() {
            let (row, column) = (i / columns, i % columns);
            // (a last row that is not full stands in the middle too)
            let here = (pages.len() - row * columns).min(columns);
            let r = [mid - here as f32 * TILE[0] / 2.0 + column as f32 * TILE[0], top + 124.0 + row as f32 * TILE[1], TILE[0], TILE[1]];
            let over = ui.hit(r);
            widgets::list_row(ui, [r[0] + 4.0, r[1] + 2.0, r[2] - 8.0, r[3] - 8.0], ui.corner(16.0), 0x7eb0_9e00 + i as u64, over, false);
            if over {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    taken = Some(url.clone());
                }
            }
            let at = [r[0] + r[2] / 2.0, r[1] + 36.0];
            ui.plate([at[0] - 25.0, at[1] - 25.0, 50.0, 50.0], 25.0, false, over);
            self.icons.draw(ui, url, at, 24.0, "globe", 0.75);
            let name = fit(ui, name, 12.5, false, r[2] - 16.0);
            ui.text_raw(at[0], r[1] + 82.0, &name, 12.5, false, ink, 0.85, Align::Center);
        }
        ui.pop_clip();
        if let Some(url) = taken {
            if ui.mods.ctrl {
                self.new_tab(&url);
            } else {
                self.go(&url);
            }
            host.redraw = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_first_then_sites_once_each() {
        let mut s = Store::default();
        for url in ["https://a.org/one", "https://b.org/", "https://a.org/two", "https://a.org/two", "file:///tmp/x", "https://c.org/"] {
            s.visit(url);
        }
        s.toggle_bookmark("https://c.org/", "Sea");
        let got = offered(&s, 8);
        assert_eq!(got, [("https://c.org/".into(), "Sea".into()), ("https://a.org/two".into(), "a.org".into()), ("https://b.org/".into(), "b.org".into())]);
        assert_eq!(offered(&s, 1).len(), 1);
        assert!(is("memrium://new-tab") && is("memrium:newtab/") && !is("memrium://settings"));
    }
}
