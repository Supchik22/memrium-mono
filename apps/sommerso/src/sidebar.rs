//! The left side: the icons there are, and the layers of the one at hand.

use super::*;
use chebrium::find::Finder;
use chebrium::ui::Field;

impl Composer {
    pub(super) fn draw_left(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let ink = ui.ink;
        self.panel_bg(ui, area);
        ui.fill([area[0] + area[2] - 1.0, area[1], 1.0, area[3]], 0.0, ink, 0.09);
        let mut tab = self.left_tab;
        if ui.segmented([area[0] + 14.0, area[1] + 14.0, area[2] - 28.0, 30.0], &["Layers", "Icons"], &mut tab) {
            self.left_tab = tab;
        }
        if self.left_tab == 0 {
            self.draw_tree(ui, [area[0], area[1] + 54.0, area[2] - 1.0, area[3] - 54.0]);
        } else {
            self.draw_apps(ui, [area[0], area[1] + 54.0, area[2] - 1.0, area[3] - 54.0]);
        }
    }

    pub(super) fn draw_apps(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let (ink, accent) = (ui.ink, ui.accent);
        // which icons: those of the installed applications, or every icon of the pack; and a button for an icon from nothing
        let mut set = self.icon_set;
        if ui.segmented([area[0] + 12.0, area[1], area[2] - 24.0, 28.0], &["Applications", "All of Papirus"], &mut set) {
            self.icon_set = set;
            self.list_scroll = 0.0;
        }
        if self.icon_set == 1 {
            self.ensure_all();
        }
        let mut area = [area[0], area[1] + 38.0, area[2], area[3] - 38.0];
        if self.naming {
            let mut name = self.new_name.clone();
            ui.push_clip([area[0] + 9.0, area[1] - 3.0, area[2] - 18.0, 36.0]);
            let hint = Field { hint: "Name of the new icon", ..Field::default() };
            let committed = ui.field([area[0] + 12.0, area[1], area[2] - 24.0, 30.0], "new-icon-name", &mut name, hint);
            ui.pop_clip();
            self.new_name = name;
            let half = (area[2] - 30.0) / 2.0;
            let create = ui.button([area[0] + 12.0, area[1] + 36.0, half, 28.0], "Create", true);
            let cancel = ui.button([area[0] + 18.0 + half, area[1] + 36.0, half, 28.0], "Cancel", false);
            if cancel {
                self.naming = false;
            } else if create || (committed && !self.new_name.trim().is_empty()) {
                let n = self.new_name.clone();
                self.new_icon(&n);
                return;
            }
            area = [area[0], area[1] + 74.0, area[2], area[3] - 74.0];
        } else if ui.button([area[0] + 12.0, area[1], area[2] - 24.0, 28.0], "New icon from scratch…", false) {
            self.naming = true;
            self.new_name.clear();
            area = [area[0], area[1] + 38.0, area[2], area[3] - 38.0];
        } else {
            area = [area[0], area[1] + 38.0, area[2], area[3] - 38.0];
        }
        let mut q = self.query.clone();
        ui.push_clip([area[0] + 9.0, area[1] - 3.0, area[2] - 18.0, 36.0]);
        ui.search_field([area[0] + 12.0, area[1], area[2] - 24.0, 30.0], "search", &mut q, if self.icon_set == 1 { "Search icons" } else { "Search applications" });
        ui.pop_clip();
        self.query = q;
        let list = [area[0], area[1] + 40.0, area[2], area[3] - 40.0];
        let all_set = self.icon_set == 1 && self.all.is_some();
        let list_of: &[Entry] = if all_set { &self.all.as_ref().expect("listed").0 } else { &self.entries };
        const H: f32 = 44.0;
        let names = icondoc::saved_names();
        let saved: HashSet<String> = names.iter().cloned().collect();
        let links: Vec<_> = IconContext::THEMED.iter().map(|&c| iconrender::pack_links(SOURCE_THEME, c)).collect();
        // (the whole pack is thousands of names: searched when something about the search changed, not every frame)
        let key: FoundFor = (self.query.trim().to_string(), self.icon_set, all_set, list_of.len(), names);
        let rows = match self.found.take() {
            Some((k, rows)) if k == key => rows,
            _ => {
                let finder = Finder::new(&key.0);
                let mut hits: Vec<(u32, usize)> = Vec::new();
                for (i, e) in list_of.iter().enumerate() {
                    // in the list of the whole pack a link is not a row of its own (unless it has its own document): it is
                    // found under the icon it links to
                    if all_set && !saved.contains(&e.icon) && links.iter().any(|l| l.canonical(&e.icon) != e.icon) {
                        continue;
                    }
                    let own = finder.score(&e.name).max(finder.score(&e.icon));
                    let linked = links.iter().filter(|_| all_set && !finder.is_empty()).flat_map(|l| l.links_to(&e.icon)).map(|n| finder.score(n)).max();
                    hits.push((own.max(linked.unwrap_or(0)), i));
                }
                hits.retain(|h| h.0 > 0);
                // (the best first; the same good ones stay in the order of the alphabet)
                hits.sort_by_key(|h| std::cmp::Reverse(h.0));
                hits.into_iter().map(|h| h.1).collect()
            }
        };
        let current = self.doc.as_ref().map(|d| d.name.clone());
        let view = widgets::scroll_area(ui, list, rows.len() as f32 * H + 8.0, &mut self.list_scroll);
        let shown = view.rows(H, rows.len());
        let mut open = None;
        for (k, &i) in rows.iter().enumerate().take(shown.end).skip(shown.start) {
            let list_of: &[Entry] = if all_set { &self.all.as_ref().expect("listed").0 } else { &self.entries };
            let (name, icon) = (list_of[i].name.clone(), list_of[i].icon.clone());
            let r = [list[0] + 6.0, view.y(4.0 + k as f32 * H), list[2] - 12.0, H - 2.0];
            let on = current.as_deref().is_some_and(|c| c == icon || (!saved.contains(&icon) && links.iter().any(|l| l.canonical(&icon) == c)));
            let hov = view.hit(ui, r);
            if on {
                ui.fill(r, 10.0, accent, 0.20);
            } else if hov {
                ui.fill(r, 10.0, ink, 0.06);
            }
            if let Some(pic) = self.source_pic(&icon) {
                ui.picture([r[0] + 8.0, r[1] + 5.0, 32.0, 32.0], &pic, [0.0, 0.0, 64.0, 64.0], 1.0);
            }
            // under the name: what this is a link to, or the other names that go with it
            let under = links.iter().find_map(|l| {
                let to = l.canonical(&icon);
                if to != icon {
                    return Some(format!("→ {to}"));
                }
                match l.links_to(&icon) {
                    [] => None,
                    [one] => Some(format!("also {one}")),
                    [first, rest @ ..] => Some(format!("+{} links: {first}…", rest.len() + 1)),
                }
            });
            let label = fit(ui, &name, 13.0, on, r[2] - 70.0);
            ui.text_raw(r[0] + 50.0, r[1] + if under.is_some() { 19.0 } else { 26.0 }, &label, 13.0, on, ink, 0.92, Align::Left);
            if let Some(under) = under {
                let under = fit(ui, &under, 11.0, false, r[2] - 70.0);
                ui.text_raw(r[0] + 50.0, r[1] + 34.0, &under, 11.0, false, ink, 0.55, Align::Left);
            }
            if saved.contains(&icon) {
                ui.fill([r[0] + r[2] - 18.0, r[1] + r[3] / 2.0 - 3.0, 6.0, 6.0], 3.0, accent, 0.9);
            }
            if ui.click && hov {
                open = Some(icon);
            }
        }
        view.end(ui);
        self.found = Some((key, rows));
        if let Some(icon) = open {
            self.open(&icon);
            self.left_tab = 0;
        }
    }

    pub(super) fn draw_tree(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let (ink, accent) = (ui.ink, ui.accent);
        let rows = self.rows_of();
        self.rows.clear();
        // the list, then the plate at its bottom, then the buttons
        let tools_h = 84.0;
        let list = [area[0], area[1], area[2], area[3] - tools_h];
        let content = (rows.len() as f32 + 1.0) * ROW_H + 12.0;
        let max_scroll = (content - list[3]).max(0.0);
        self.tree_scroll = self.tree_scroll.clamp(0.0, max_scroll);
        let view = widgets::scroll_area(ui, list, content, &mut self.tree_scroll);
        let scroll = view.offset;
        // (id, eye pressed, fold pressed)
        let mut click_row: Option<(u32, bool, bool)> = None;
        let mut click_inner: Option<(u32, usize)> = None;
        // while a layer is dragged: the list scrolls when it is near an edge, and the place it would land is found as the rows go by
        let dragging = self.drag.as_ref().filter(|d| d.active).map(|d| d.id);
        let mut hint: Option<(Drop, [f32; 4])> = None;
        let mut last_bottom = list[1];
        if dragging.is_some() && inside(ui.mouse, [list[0], list[1] - 30.0, list[2], list[3] + 60.0]) {
            if ui.mouse[1] < list[1] + 26.0 {
                self.tree_scroll = (self.tree_scroll - 8.0).max(0.0);
            } else if ui.mouse[1] > list[1] + list[3] - 26.0 {
                self.tree_scroll = (self.tree_scroll + 8.0).min(max_scroll);
            }
        }
        let mut y = list[1] + 6.0 - scroll;
        for row in &rows {
            let r = [list[0] + 6.0, y, list[2] - 12.0, ROW_H - 2.0];
            y += ROW_H;
            if r[1] + r[3] < list[1] || r[1] > list[1] + list[3] {
                continue;
            }
            if row.inner.is_none() {
                self.rows.push((row.id, r));
            }
            last_bottom = r[1] + r[3];
            if let Some(dragged) = dragging.filter(|_| row.inner.is_none()) {
                if inside(ui.mouse, [r[0], r[1] - 1.0, r[2], r[3] + 2.0]) && !self.doc.as_ref().is_some_and(|d| d.is_within(dragged, row.id)) {
                    let t = (ui.mouse[1] - r[1]) / r[3];
                    hint = Some(if row.group {
                        if t < 0.3 { (Drop::InFront(row.id), [r[0], r[1] - 1.0, r[2], 2.0]) } else { (Drop::Into(row.id), r) }
                    } else if t < 0.3 {
                        (Drop::InFront(row.id), [r[0] + row.depth as f32 * 16.0, r[1] - 1.0, r[2] - row.depth as f32 * 16.0, 2.0])
                    } else if t > 0.7 {
                        (Drop::Behind(row.id), [r[0] + row.depth as f32 * 16.0, r[1] + r[3] - 1.0, r[2] - row.depth as f32 * 16.0, 2.0])
                    } else {
                        (Drop::Pair(row.id), r)
                    });
                }
            }
            let on = (self.sel == Some(Sel::Node(row.id)) && self.inner_of(row.id) == row.inner) || (row.inner.is_none() && self.also.contains(&row.id));
            let hov = view.hit(ui, r);
            if on {
                ui.fill(r, 8.0, accent, 0.22);
            } else if hov {
                ui.fill(r, 8.0, ink, 0.06);
            }
            let x0 = r[0] + 6.0 + row.depth as f32 * 16.0;
            let dim = if row.shown { 1.0 } else { 0.4 };
            let chev = [x0 - 2.0, r[1], 18.0, r[3]];
            if row.group || row.holds {
                ui.glyph(x0 + 7.0, r[1] + r[3] / 2.0, 13.0, if row.open { "chevron-down" } else { "chevron-right" }, ink, 0.7);
            }
            let tx = x0 + 20.0;
            if row.group {
                ui.glyph(tx + 11.0, r[1] + r[3] / 2.0, 16.0, "folder-open", ink, 0.6 * dim);
            } else if row.inner.is_some() {
                ui.glyph(tx + 11.0, r[1] + r[3] / 2.0, 15.0, "box", ink, 0.6 * dim);
            } else if let Some(pic) = self.thumb(row.id) {
                ui.fill([tx, r[1] + 2.0, 24.0, 24.0], 5.0, [0.62, 0.64, 0.68], 0.45 * dim);
                ui.picture([tx + 1.0, r[1] + 3.0, 22.0, 22.0], &pic, [0.0, 0.0, 48.0, 48.0], dim);
            }
            let label = fit(ui, &row.name, 12.5, false, r[2] - (tx - r[0]) - 62.0);
            ui.text_raw(tx + 32.0, r[1] + 19.0, &label, 12.5, false, ink, 0.92 * dim, Align::Left);
            if let Some(i) = row.inner {
                // (a held object has no eye of its own and is not dragged: it is moved with its sliders)
                if ui.click && hov {
                    click_inner = Some((row.id, i));
                }
                continue;
            }
            let eye = [r[0] + r[2] - 30.0, r[1], 26.0, r[3]];
            let eye_hov = view.hit(ui, eye);
            ui.glyph(eye[0] + 13.0, eye[1] + eye[3] / 2.0, 14.0, if row.shown { "eye" } else { "eye-off" }, ink, if eye_hov { 0.95 } else if row.shown { 0.5 } else { 0.8 });
            if ui.click && hov {
                if eye_hov {
                    click_row = Some((row.id, true, false));
                } else if (row.group || row.holds) && ui.hit(chev) {
                    click_row = Some((row.id, false, true));
                } else {
                    click_row = Some((row.id, false, false));
                    // a press on a row may become a drag
                    if !ui.mods.shift && !ui.mods.ctrl {
                        self.drag = Some(Drag { id: row.id, from: ui.mouse, active: false });
                    }
                }
            }
        }
        // the plate
        let r = [list[0] + 6.0, y + 4.0, list[2] - 12.0, ROW_H - 2.0];
        if r[1] + r[3] >= list[1] && r[1] <= list[1] + list[3] {
            let on = self.sel == Some(Sel::Background);
            let hov = view.hit(ui, r);
            if on {
                ui.fill(r, 8.0, accent, 0.22);
            } else if hov {
                ui.fill(r, 8.0, ink, 0.06);
            }
            ui.glyph(r[0] + 18.0, r[1] + r[3] / 2.0, 15.0, "layers", ink, 0.7);
            ui.text(r[0] + 40.0, r[1] + 19.0, "Background", 12.5, false, ink, 0.92, Align::Left);
            if ui.click && hov {
                self.sel = Some(Sel::Background);
                self.also.clear();
            }
        }
        // dropped below the last row: behind everything
        if let (Some(dragged), None) = (dragging, &hint) {
            let first = self.doc.as_ref().and_then(|d| d.nodes.first()).map(|n| n.id);
            if let Some(f) = first {
                if ui.mouse[1] > last_bottom && inside(ui.mouse, list) && f != dragged {
                    hint = Some((Drop::Behind(f), [list[0] + 6.0, last_bottom + 1.0, list[2] - 12.0, 2.0]));
                }
            }
        }
        if let Some((_, mark)) = &hint {
            let accent = ui.accent;
            if mark[3] <= 2.5 {
                ui.fill([mark[0], mark[1], mark[2], 3.0], 1.5, accent, 1.0);
            } else {
                ui.fill([mark[0] - 1.0, mark[1] - 1.0, mark[2] + 2.0, mark[3] + 2.0], 9.0, accent, 0.9);
                ui.fill(*mark, 8.0, card_color(ui), 0.9);
                ui.fill(*mark, 8.0, accent, 0.25);
            }
        }
        view.end(ui);

        // the dragged layer follows the pointer
        if let Some(d) = self.drag.as_mut() {
            if !d.active && ui.held && (ui.mouse[0] - d.from[0]).hypot(ui.mouse[1] - d.from[1]) > 6.0 {
                d.active = true;
            }
        }
        if let Some(dragged) = dragging {
            let name = self.doc.as_ref().and_then(|d| d.find(dragged)).map(|n| n.name.clone()).unwrap_or_default();
            let g = [area[0] + 10.0, ui.mouse[1] - ROW_H / 2.0, area[2] - 20.0, ROW_H - 2.0];
            ui.fill([g[0] - 1.0, g[1] - 1.0, g[2] + 2.0, g[3] + 2.0], 9.0, accent, 0.8);
            ui.fill(g, 8.0, card_color(ui), 0.96);
            ui.text_raw(g[0] + 14.0, g[1] + 19.0, &name, 12.5, true, ink, 0.95, Align::Left);
            ui.want_cursor(Cursor::Pointer);
        }
        if self.drag.is_some() && !ui.held {
            let d = self.drag.take().unwrap();
            if d.active {
                if let Some((to, _)) = hint {
                    let moved = self.doc.as_mut().is_some_and(|doc| doc.move_node(d.id, to));
                    if moved {
                        self.also.clear();
                        self.sel = Some(Sel::Node(d.id));
                        self.touch();
                    }
                }
            }
        }

        if let Some((id, i)) = click_inner {
            self.also.clear();
            self.sel = Some(Sel::Node(id));
            self.inner = Some((id, i));
        }
        if let Some((id, eye, fold)) = click_row {
            if eye {
                if let Some(mut p) = self.props_of(id) {
                    p.visible = !p.visible;
                    self.set_props(id, p);
                }
            } else if fold {
                if !self.collapsed.remove(&id) {
                    self.collapsed.insert(id);
                }
            } else {
                let order: Vec<u32> = rows.iter().filter(|r| r.inner.is_none()).map(|r| r.id).collect();
                self.pick(id, ui.mods, &order);
            }
        }

        // what can be done with the selected layer
        let tools = [area[0] + 10.0, area[1] + area[3] - tools_h + 10.0, area[2] - 20.0, tools_h - 20.0];
        chebrium::widgets::hline(ui, [area[0], tools[1] - 10.0, area[2], 1.0]);
        let picked = self.picked();
        let sel = picked.first().copied();
        let is_group = picked.len() == 1 && sel.and_then(|id| self.doc.as_ref()?.find(id)).is_some_and(|n| matches!(n.kind, Kind::Group(_)));
        let bw = (tools[2] - 8.0) / 3.0;
        let b = |i: usize| [tools[0] + (i % 3) as f32 * (bw + 4.0), tools[1] + (i / 3) as f32 * 34.0, bw, 28.0];
        let mut action = None;
        for (i, (glyph, label, a)) in [("arrow-up", "Forward", 0), ("arrow-down", "Backward", 1), ("group", "Group", 2), ("ungroup", "Ungroup", 3), ("trash-2", "Delete", 4), ("copy", "Duplicate", 5)].iter().enumerate() {
            let usable = sel.is_some() && (*a != 3 || is_group);
            // the name of a tool is shown above them while the pointer is on it
            if ui.hit(b(i)) {
                ui.text(tools[0] + tools[2] / 2.0, tools[1] - 16.0, label, 11.5, true, ink, 0.8, Align::Center);
            }
            if ui.icon_button(b(i), glyph, "", false) && usable {
                action = Some(*a);
            }
        }
        if let Some(a) = action {
            self.layer_action(&picked, a);
        }
    }
}
