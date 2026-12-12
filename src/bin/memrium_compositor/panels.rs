//! Editing the panels (bars): the right-click menu, and an edit mode where widgets can be dragged around,
//! removed or added. Everything goes through the theme (`bars`, or `tiling_bar` while tiling shows that one), so it is
//! saved with the rest of the config.

use crate::state::{MenuFor, State};
use memrium_de::menu::MenuItem;
use memrium_de::theme::Edge;
use memrium_de::renderer::{Align, Label, Panel};
use memrium_de::widget::{self, BarConfig, BarShape, WidgetSpec};

const P_EDIT: u32 = 7000;
const P_REMOVE: u32 = 7030;
const P_LEFT: u32 = 7031;
const P_RIGHT: u32 = 7032;
const P_RESET: u32 = 7040;
const P_ADD: u32 = 7100; // + catalog index
const P_MORE: u32 = 7041;
const P_OPT: u32 = 8000; // + 32 * the widget's option + the choice
const P_PROP: u32 = 7200; // + 16 * the property in `PANEL_PROPS` + the choice


/// A widget being dragged to a new place.
pub struct PanelDrag {
    pub bar: usize,
    pub widget: usize,
    pub start: [f32; 2],
    pub active: bool,
}

fn inside(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]
}

impl State {
    fn edit_theme(&mut self, f: impl FnOnce(&mut memrium_de::theme::Theme)) {
        let mut t = self.base_theme.clone();
        f(&mut t);
        self.apply_theme(t);
    }

    /// The settings of the bar shown as number `bar`.
    fn shown_bar(&self, bar: usize) -> Option<&BarConfig> {
        if self.config.tiling.status_bar() {
            (bar == 0).then_some(&self.theme.tiling_bar)
        } else {
            self.theme.bars.get(bar)
        }
    }

    /// Change the settings of the bar shown as number `bar`.
    fn edit_bar(&mut self, bar: usize, f: impl FnOnce(&mut BarConfig)) {
        let tiling = self.config.tiling.status_bar();
        self.edit_theme(|t| {
            if let Some(b) = if tiling { (bar == 0).then_some(&mut t.tiling_bar) } else { t.bars.get_mut(bar) } {
                f(b);
            }
        });
    }

    /// Widget rectangles of a bar: (widget index, rect, kind).
    pub(crate) fn panel_widgets(&self, bar: usize) -> Vec<(usize, [f32; 4], &'static str)> {
        self.with_bar_ctx(|ctx| self.bars.get(bar).map(|b| b.widget_rects(ctx)).unwrap_or_default())
    }

    pub(crate) fn panel_widget_at(&self, bar: usize, p: [f32; 2]) -> Option<usize> {
        self.panel_widgets(bar).into_iter().filter(|(_, r, _)| r[2] > 1.0).find(|(_, r, _)| inside(p, *r)).map(|(i, _, _)| i)
    }

    // ------------------------------------------------------------ the context menu

    /// What can be chosen about a panel, as menu items (the same table the Panels page is made from).
    fn panel_prop_items(&self, bar: usize) -> Vec<MenuItem> {
        let Some(cfg) = self.shown_bar(bar) else { return Vec::new() };
        let mut items = Vec::new();
        for (pi, p) in widget::PANEL_PROPS.iter().enumerate().filter(|(_, p)| (p.shown)(cfg)) {
            let now = (p.get)(cfg, &self.theme.menubar);
            let sub: Vec<MenuItem> = p.choices.iter().enumerate().map(|(ci, name)| MenuItem::new(P_PROP + (pi * 16 + ci) as u32, *name).checked(now == ci)).collect();
            items.push(MenuItem::new(0, p.name).icon(p.icon).sub(sub));
        }
        items
    }

    /// Architect mode: the menu of the panel itself, opened from its toolbar.
    fn open_architect_panel_menu(&mut self, bar: usize, at: [f32; 2]) {
        let mut items = self.panel_prop_items(bar);
        let add: Vec<MenuItem> = widget::CATALOG.iter().enumerate().map(|(i, (_, name))| MenuItem::new(P_ADD + i as u32, *name)).collect();
        items.push(MenuItem::sep());
        items.push(MenuItem::new(0, "Add Widget").icon("plus").sub(add));
        self.arch_at = at;
        self.menu_for = MenuFor::Panel(bar, None);
        self.menu.open_at(at, items);
    }

    /// Architect mode: the menu of one widget. What it has that is a choice or a switch is in the menu itself; the rest
    /// (numbers, text) is in its page of Settings, one item away.
    fn open_architect_widget_menu(&mut self, bar: usize, widget: usize, at: [f32; 2]) {
        let Some(mut cfg) = self.shown_bar(bar).cloned() else { return };
        let Some((z, i)) = self.bars.get(bar).map(|b| b.origin(widget)) else { return };
        let Some(spec) = cfg.zone_mut(z).get(i).cloned() else { return };
        let mut items = vec![MenuItem::new(0, widget::CATALOG.iter().find(|(k, _)| *k == spec.kind).map(|(_, l)| l.to_string()).unwrap_or_else(|| spec.kind.clone())).enabled(false)];
        for (oi, o) in widget::options(&spec.kind).iter().enumerate() {
            match o.kind {
                widget::OptKind::Bool(_) => items.push(MenuItem::new(P_OPT + (oi * 32) as u32, o.label).checked(spec.opt_bool(o))),
                widget::OptKind::Choice(choices, _) => {
                    let now = spec.opt_choice(o);
                    let sub: Vec<MenuItem> = choices.iter().enumerate().take(32).map(|(ci, (_, name))| MenuItem::new(P_OPT + (oi * 32 + ci) as u32, *name).checked(now == ci)).collect();
                    items.push(MenuItem::new(0, o.label).sub(sub));
                }
                _ => {}
            }
        }
        items.push(MenuItem::sep());
        if !self.config.tiling.status_bar() {
            items.push(MenuItem::new(P_MORE, "All Settings…").icon("settings"));
        }
        items.push(MenuItem::new(P_LEFT, "Move Left").icon("arrow-left"));
        items.push(MenuItem::new(P_RIGHT, "Move Right").icon("arrow-right"));
        items.push(MenuItem::new(P_REMOVE, "Remove").icon("trash-2"));
        self.arch_at = at;
        self.menu_for = MenuFor::Panel(bar, Some(widget));
        self.menu.open_at(at, items);
    }

    /// Right click on a panel.
    pub fn open_panel_menu(&mut self, bar: usize) {
        let Some(cfg) = self.shown_bar(bar).cloned() else { return };
        let widget = self.panel_widget_at(bar, self.mouse);
        let mut items = vec![MenuItem::new(P_EDIT, if self.panel_edit == Some(bar) { "Leave Architect Mode" } else { "Architect Mode" }).icon("pencil"), MenuItem::sep()];
        items.extend(self.panel_prop_items(bar));
        let add: Vec<MenuItem> = widget::CATALOG.iter().enumerate().map(|(i, (_, name))| MenuItem::new(P_ADD + i as u32, *name)).collect();
        items.push(MenuItem::new(0, "Add Widget").icon("plus").sub(add));
        if let Some(w) = widget {
            let kind = self.panel_widgets(bar).into_iter().find(|(i, _, _)| *i == w).map(|(_, _, k)| k).unwrap_or("widget");
            items.push(MenuItem::sep());
            items.push(MenuItem::new(P_LEFT, "Move Left").icon("arrow-left"));
            items.push(MenuItem::new(P_RIGHT, "Move Right").icon("arrow-right"));
            items.push(MenuItem::new(P_REMOVE, format!("Remove “{kind}”")).icon("trash-2"));
        }
        items.push(MenuItem::sep());
        items.push(MenuItem::new(P_RESET, "Reset Panels").icon("rotate-ccw"));
        self.menu_for = MenuFor::Panel(bar, widget);
        self.menu.open_at(self.mouse, items);
    }

    pub fn panel_menu_command(&mut self, id: u32, bar: usize, widget: Option<usize>) {
        match id {
            P_EDIT => self.panel_edit = if self.panel_edit == Some(bar) { None } else { Some(bar) },
            i if (P_PROP..P_PROP + 16 * widget::PANEL_PROPS.len() as u32).contains(&i) => {
                let n = (i - P_PROP) as usize;
                let tiling = self.config.tiling.status_bar();
                self.edit_theme(|t| {
                    let b = if tiling { (bar == 0).then_some(&mut t.tiling_bar) } else { t.bars.get_mut(bar) };
                    if let Some(b) = b {
                        (widget::PANEL_PROPS[n / 16].set)(b, &mut t.menubar, n % 16);
                    }
                });
                // (in Architect mode the menu stays, to change the next thing)
                if self.panel_edit == Some(bar) {
                    self.open_architect_panel_menu(bar, self.arch_at);
                }
            }
            i if (P_OPT..P_OPT + 32 * 32).contains(&i) => {
                let n = (i - P_OPT) as usize;
                let Some(w) = widget else { return };
                let Some((z, at)) = self.bars.get(bar).map(|b| b.origin(w)) else { return };
                let Some(kind) = self.shown_bar(bar).and_then(|c| c.clone().zone_mut(z).get(at).map(|s| s.kind.clone())) else { return };
                let opts = widget::options(&kind);
                if let Some(o) = opts.get(n / 32) {
                    self.edit_bar(bar, |b| {
                        if let Some(spec) = b.zone_mut(z).get_mut(at) {
                            match o.kind {
                                widget::OptKind::Bool(_) => {
                                    let now = spec.opt_bool(o);
                                    spec.set_bool(o.key, !now);
                                }
                                widget::OptKind::Choice(choices, _) => {
                                    if let Some((value, _)) = choices.get(n % 32) {
                                        spec.set_str(o.key, value);
                                    }
                                }
                                _ => {}
                            }
                        }
                    });
                }
                if self.panel_edit == Some(bar) {
                    self.open_architect_widget_menu(bar, w, self.arch_at);
                }
            }
            P_MORE => {
                if let (Some(w), Some((z, at))) = (widget, widget.and_then(|w| self.bars.get(bar).map(|b| b.origin(w)))) {
                    let _ = w;
                    self.open_shell(crate::state::Sw::Settings);
                    self.settings.open_panel(bar, z, at);
                }
            }
            i if (P_ADD..P_ADD + widget::CATALOG.len() as u32).contains(&i) => {
                let kind = widget::CATALOG[(i - P_ADD) as usize].0;
                self.add_widget(bar, kind);
            }
            P_REMOVE => {
                if let Some(w) = widget {
                    self.remove_widget(bar, w);
                }
            }
            P_LEFT | P_RIGHT => {
                if let Some(w) = widget {
                    self.nudge_widget(bar, w, if id == P_LEFT { -1 } else { 1 });
                }
            }
            P_RESET => {
                self.panel_edit = None;
                if self.config.tiling.status_bar() {
                    self.edit_theme(|t| t.tiling_bar = widget::tiling_bar());
                } else {
                    self.edit_theme(|t| t.bars = widget::default_bars());
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ changing widgets

    pub fn add_widget(&mut self, bar: usize, kind: &str) {
        let spec = match kind {
            "button" => {
                let mut s = WidgetSpec::new("button");
                s.opts.insert("icon".into(), toml::Value::String("camera".into()));
                s.opts.insert("action".into(), toml::Value::String("screenshot".into()));
                s
            }
            "text" => {
                let mut s = WidgetSpec::new("text");
                s.opts.insert("text".into(), toml::Value::String("Memrium".into()));
                s
            }
            k => WidgetSpec::new(k),
        };
        self.edit_bar(bar, |b| {
            let zone = if b.shape == BarShape::Floating { 1 } else { 2 };
            // before the clock when there is one, so new icons sit with the other status icons
            let list = b.zone_mut(zone);
            let at = list.iter().position(|w| w.kind == "clock").unwrap_or(list.len());
            list.insert(at, spec);
        });
    }

    fn remove_widget(&mut self, bar: usize, widget: usize) {
        let Some((z, i)) = self.bars.get(bar).map(|b| b.origin(widget)) else { return };
        self.edit_bar(bar, |b| {
            let list = b.zone_mut(z);
            if i < list.len() {
                list.remove(i);
            }
        });
    }

    fn nudge_widget(&mut self, bar: usize, widget: usize, d: i32) {
        let Some((z, i)) = self.bars.get(bar).map(|b| b.origin(widget)) else { return };
        self.edit_bar(bar, |b| {
            let list = b.zone_mut(z);
            let j = i as i32 + d;
            if j >= 0 && (j as usize) < list.len() {
                list.swap(i, j as usize);
            }
        });
    }

    /// Drop a dragged widget at `x`: it goes before or after the widget it landed on (possibly in another zone).
    fn move_widget(&mut self, bar: usize, widget: usize, x: f32) {
        let rects = self.panel_widgets(bar);
        let Some(b) = self.bars.get(bar) else { return };
        let (sz, si) = b.origin(widget);
        // the nearest other widget decides the place
        let Some((target, rect, _)) = rects.into_iter().filter(|(i, r, _)| *i != widget && r[2] > 1.0).min_by(|a, b| {
            let da = (a.1[0] + a.1[2] / 2.0 - x).abs();
            let db = (b.1[0] + b.1[2] / 2.0 - x).abs();
            da.total_cmp(&db)
        }) else {
            return;
        };
        let after = x > rect[0] + rect[2] / 2.0;
        let (tz, ti) = b.origin(target);
        self.edit_bar(bar, |cfg| {
            if si >= cfg.zone_mut(sz).len() {
                return;
            }
            let spec = cfg.zone_mut(sz).remove(si);
            let mut at = ti + after as usize;
            if sz == tz && si < ti {
                at -= 1;
            }
            let list = cfg.zone_mut(tz);
            list.insert(at.min(list.len()), spec);
        });
    }

    // ------------------------------------------------------------ edit mode

    /// The buttons of Architect mode's toolbar: add a widget, the panel's own menu, done.
    fn toolbar(&self, bar: usize) -> Option<[[f32; 4]; 3]> {
        let r = self.with_bar_ctx(|ctx| self.bars.get(bar).map(|b| b.rect(ctx)))?;
        let cfg = self.shown_bar(bar)?;
        let (cx, cy) = match cfg.edge {
            Edge::Top => (self.size[0] / 2.0, r[1] + r[3] + 30.0),
            Edge::Left => (r[0] + r[2] + 150.0, self.size[1] / 2.0),
            Edge::Right => (r[0] - 150.0, self.size[1] / 2.0),
            Edge::Bottom => (self.size[0] / 2.0, r[1] - 34.0),
        };
        let x0 = cx - 150.0;
        Some([[x0, cy - 15.0, 126.0, 30.0], [x0 + 132.0, cy - 15.0, 96.0, 30.0], [x0 + 234.0, cy - 15.0, 66.0, 30.0]])
    }

    /// Outlines, remove badges and the toolbar of the panel being edited.
    pub fn panel_edit_overlay(&self) -> (Vec<Panel>, Vec<Label>) {
        let (mut p, mut l) = (Vec::new(), Vec::new());
        let Some(bar) = self.panel_edit else { return (p, l) };
        let acc = self.theme.accent;
        let dragging = self.panel_drag.as_ref().filter(|d| d.active);
        for (i, r, kind) in self.panel_widgets(bar) {
            if r[2] < 1.0 {
                continue;
            }
            let lifted = dragging.is_some_and(|d| d.widget == i);
            let (x, y, w, h) = (r[0] + 2.0, r[1] + 4.0, r[2] - 4.0, r[3] - 8.0);
            p.push(Panel::solid(x + w / 2.0, y + h / 2.0, w, h, 8.0, acc, acc).flat().alpha(if lifted { 0.60 } else { 0.30 }));
            // remove badge
            let (bx, by) = (x + w - 1.0, y + 1.0);
            p.push(Panel::solid(bx, by, 17.0, 17.0, 8.5, [0.95, 0.27, 0.25], [0.95, 0.27, 0.25]).shadow(0.25, 4.0, 1.0));
            p.push(Panel::glyph(bx, by, 11.0, "x", [1.0; 3], 1.0));
            if w > 46.0 {
                l.push(Label::new(kind, x + w / 2.0, y + h + 11.0, 10.5, false, [1.0; 3], 0.8, Align::Center));
            }
        }
        if let Some([add, menu, done]) = self.toolbar(bar) {
            let bg = [add[0] - 8.0, add[1] - 4.0, done[0] + done[2] - add[0] + 16.0, add[3] + 8.0];
            let mut g = self.theme.glass.panel(bg[0] + bg[2] / 2.0, bg[1] + bg[3] / 2.0, bg[2], bg[3], 19.0).tinted([0.06, 0.08, 0.14, 0.62]);
            g.extra[0] = 0.25;
            p.push(g);
            let hover = |r: [f32; 4]| inside(self.mouse, r);
            for (r, glyph, name) in [(add, "plus", "Add widget"), (menu, "sliders-horizontal", "Panel")] {
                p.push(Panel::solid(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, r[2], r[3], 15.0, [1.0; 3], [1.0; 3]).flat().alpha(if hover(r) { 0.28 } else { 0.12 }));
                p.push(Panel::glyph(r[0] + 20.0, r[1] + r[3] / 2.0, 14.0, glyph, [1.0; 3], 0.95));
                l.push(Label::new(name, r[0] + 38.0, r[1] + r[3] / 2.0 + 4.5, 13.0, true, [1.0; 3], 0.95, Align::Left));
            }
            p.push(Panel::solid(done[0] + done[2] / 2.0, done[1] + done[3] / 2.0, done[2], done[3], 15.0, acc, acc).flat().alpha(if hover(done) { 1.0 } else { 0.85 }));
            l.push(Label::new("Done", done[0] + done[2] / 2.0, done[1] + done[3] / 2.0 + 4.5, 13.0, true, [1.0; 3], 1.0, Align::Center));
            l.push(Label::new("Architect mode", add[0] + 4.0, add[1] - 10.0, 11.0, true, [1.0; 3], 0.75, Align::Left));
        }
        (p, l)
    }

    /// Left press while a panel is being edited. True when it was used.
    pub fn panel_edit_press(&mut self) -> bool {
        let Some(bar) = self.panel_edit else { return false };
        let m = self.mouse;
        if let Some([add, menu, done]) = self.toolbar(bar) {
            if inside(m, done) {
                self.panel_edit = None;
                return true;
            }
            if inside(m, add) {
                let items: Vec<MenuItem> = widget::CATALOG.iter().enumerate().map(|(i, (_, name))| MenuItem::new(P_ADD + i as u32, *name)).collect();
                self.menu_for = MenuFor::Panel(bar, None);
                self.menu.open_at([add[0], add[1] + add[3] + 4.0], items);
                return true;
            }
            if inside(m, menu) {
                self.open_architect_panel_menu(bar, [menu[0], menu[1] + menu[3] + 4.0]);
                return true;
            }
        }
        for (i, r, _) in self.panel_widgets(bar) {
            if r[2] < 1.0 {
                continue;
            }
            // the remove badge
            let (bx, by) = (r[0] + r[2] - 3.0, r[1] + 5.0);
            if (m[0] - bx).hypot(m[1] - by) < 10.0 {
                self.remove_widget(bar, i);
                return true;
            }
            if inside(m, r) {
                self.panel_drag = Some(PanelDrag { bar, widget: i, start: m, active: false });
                return true;
            }
        }
        // a click anywhere else ends editing
        if self.bar_at(m) != Some(bar) {
            self.panel_edit = None;
            return false;
        }
        true
    }

    pub fn panel_edit_motion(&mut self) {
        let m = self.mouse;
        if let Some(d) = &mut self.panel_drag {
            if !d.active && (m[0] - d.start[0]).abs() > 6.0 {
                d.active = true;
            }
        }
    }

    /// Left button released: finish a drag.
    pub fn panel_edit_release(&mut self) -> bool {
        let Some(d) = self.panel_drag.take() else { return false };
        if d.active {
            self.move_widget(d.bar, d.widget, self.mouse[0]);
        } else {
            // a click that did not drag: this widget's menu, where it is
            let at = self.panel_widgets(d.bar).into_iter().find(|(i, _, _)| *i == d.widget).map(|(_, r, _)| [r[0], r[1] + r[3] + 4.0]).unwrap_or(self.mouse);
            self.open_architect_widget_menu(d.bar, d.widget, at);
        }
        true
    }

    /// Does `cfg` contain a widget of this kind?
    #[allow(dead_code)]
    pub fn bar_has(cfg: &BarConfig, kind: &str) -> bool {
        cfg.left.iter().chain(&cfg.center).chain(&cfg.right).any(|w| w.kind == kind)
    }
}
