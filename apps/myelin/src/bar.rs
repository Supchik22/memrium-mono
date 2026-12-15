//! The bar over selected text: what can be on it, how a button is drawn, and the editor in the settings window that
//! shows the bar itself (drag a button to move it, right click to take it off, press one below to put it on).

use crate::cmd;
use crate::settings::Settings;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{self, Round};
use memrium_core::plugins::Action;

/// The width of a button, and the height of the bar.
pub const W: f32 = 34.0;
pub const H: f32 = 36.0;

pub struct Format {
    /// the name kept in the settings
    pub name: &'static str,
    pub label: &'static str,
    pub id: u32,
    pub icon: &'static str,
    /// letters in place of an icon
    pub letters: &'static str,
    pub bold: bool,
}

const fn f(name: &'static str, label: &'static str, id: u32, icon: &'static str, letters: &'static str, bold: bool) -> Format {
    Format { name, label, id, icon, letters, bold }
}

pub const FORMATS: [Format; 13] = [
    f("bold", "Bold", cmd::BOLD, "", "B", true),
    f("italic", "Italic", cmd::ITALIC, "", "I", false),
    f("strike", "Strikethrough", cmd::STRIKE, "", "S\u{336}", false),
    f("highlight", "Highlight", cmd::HIGHLIGHT, "highlighter", "", false),
    f("code", "Code", cmd::CODE, "code", "", false),
    f("title", "Title", cmd::TITLE, "", "H1", true),
    f("heading", "Heading", cmd::HEADING, "", "H2", true),
    f("subheading", "Subheading", cmd::SUBHEADING, "", "H3", true),
    f("bullets", "Bulleted list", cmd::BULLETS, "list", "", false),
    f("numbers", "Numbered list", cmd::NUMBERS, "list-ordered", "", false),
    f("checklist", "Checklist", cmd::CHECKLIST, "circle-check", "", false),
    f("quote", "Quote", cmd::QUOTE, "quote", "", false),
    f("rule", "Line", cmd::RULE, "minus", "", false),
];

/// The button that opens what extensions do with a selection.
pub const EXTENSIONS: &str = "extensions";

/// The bar a person who has chosen nothing gets.
pub fn default_items() -> Vec<String> {
    ["bold", "italic", "strike", "highlight", "code", "title", "heading", "bullets", "checklist", EXTENSIONS].iter().map(|s| s.to_string()).collect()
}

/// What a press on a button does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// a format: the menu's command
    Format(u32),
    /// the menu of the actions that have no button of their own
    Menu,
    /// an action of an extension: its place in the list of actions
    Action(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// as kept in the settings
    pub name: String,
    pub label: String,
    pub icon: &'static str,
    pub letters: &'static str,
    pub bold: bool,
    pub press: Press,
}

fn action_name(a: &Action) -> String {
    format!("{}/{}", a.plugin, a.id)
}

/// One button by its name; none when it names something that is not there (an extension taken away).
pub fn resolve(name: &str, actions: &[Action]) -> Option<Cell> {
    if name == EXTENSIONS {
        return (!actions.is_empty()).then(|| Cell { name: name.into(), label: "Extensions".into(), icon: "sparkles", letters: "", bold: false, press: Press::Menu });
    }
    if let Some(x) = FORMATS.iter().find(|x| x.name == name) {
        return Some(Cell { name: name.into(), label: x.label.into(), icon: x.icon, letters: x.letters, bold: x.bold, press: Press::Format(x.id) });
    }
    let (i, a) = actions.iter().enumerate().find(|(_, a)| action_name(a) == name)?;
    Some(Cell { name: name.into(), label: a.label.clone(), icon: "sparkles", letters: "", bold: false, press: Press::Action(i) })
}

/// The buttons of the bar, in order.
pub fn cells(items: &[String], actions: &[Action]) -> Vec<Cell> {
    let mut seen: Vec<&str> = Vec::new();
    items.iter().filter(|n| !seen.contains(&n.as_str()) && { seen.push(n.as_str()); true }).filter_map(|n| resolve(n, actions)).collect()
}

/// What could still be put on the bar.
pub fn available(items: &[String], actions: &[Action]) -> Vec<Cell> {
    let on = |n: &str| items.iter().any(|i| i == n);
    let mut out: Vec<Cell> = FORMATS.iter().filter(|x| !on(x.name)).filter_map(|x| resolve(x.name, actions)).collect();
    out.extend(resolve(EXTENSIONS, actions).filter(|c| !on(&c.name)));
    out.extend(actions.iter().filter(|a| !on(&action_name(a))).filter_map(|a| resolve(&action_name(a), actions)));
    out
}

/// The actions the menu button opens: those with no button of their own.
pub fn menu_actions(items: &[String], actions: &[Action]) -> Vec<usize> {
    actions.iter().enumerate().filter(|(_, a)| !items.iter().any(|i| *i == action_name(a))).map(|(i, _)| i).collect()
}

/// `item` moved to place `to`.
pub fn move_item(items: &mut Vec<String>, from: usize, to: usize) {
    if from < items.len() {
        let x = items.remove(from);
        items.insert(to.min(items.len()), x);
    }
}

/// One button. `key` tells its hover apart from the others'.
pub fn draw_cell(ui: &mut Ui<'_>, cell: &Cell, r: [f32; 4], key: u64, hot: bool, lifted: bool) {
    let ink = ui.ink;
    widgets::list_row(ui, r, ui.corner(8.0), key, hot || lifted, false);
    let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let c = if lifted { ui.accent } else { ink };
    if cell.icon.is_empty() {
        ui.text_raw(cx, cy + 5.0, cell.letters, 14.0, cell.bold, c, 0.9, Align::Center);
    } else {
        ui.glyph(cx, cy, 16.0, cell.icon, c, 0.9);
    }
}

/// The settings window: the bar as it will look, then what can be added to it. True when something changed.
pub fn draw_settings(ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host, settings: &mut Settings, actions: &[Action], drag: &mut Option<usize>) -> bool {
    let [w, h] = size;
    let ink = ui.ink;
    let mut changed = false;
    ui.text(24.0, 34.0, "Settings", 17.0, true, ink, 1.0, Align::Left);
    if widgets::round_button(ui, w - 24.0, 28.0, "x", Round::ink(28.0).glyph(14.0)) {
        host.quit = true;
    }
    ui.hit([w - 40.0, 12.0, 32.0, 32.0]);

    ui.text(24.0, 78.0, "Bar over selected text", 12.0, true, ink, 0.5, Align::Left);
    let mut caption: Option<String> = None;

    // the bar itself: a drag moves a button, a right click takes it off
    let mut now = cells(&settings.items, actions);
    let x0 = 24.0;
    let y0 = 90.0;
    let plate = [x0, y0, (now.len().max(5) as f32 * W + 8.0).min(w - 48.0), H];
    ui.sheet(plate, 12.0);
    if now.is_empty() {
        ui.text(plate[0] + 16.0, y0 + H / 2.0 + 4.5, "Nothing here: press a button below.", 12.5, false, ink, 0.5, Align::Left);
    }
    let mut take_off = None;
    let held = ui.held;
    if !held {
        *drag = None;
    }
    for (i, cell) in now.iter().enumerate() {
        let r = [x0 + 4.0 + i as f32 * W, y0 + 3.0, W, H - 6.0];
        let hot = ui.hit(r);
        if hot {
            ui.want_cursor(if drag.is_some() { Cursor::Grabbing } else { Cursor::Pointer });
            caption = Some(cell.label.clone());
            if ui.click {
                *drag = Some(i);
            }
            if ui.right_click {
                take_off = Some(i);
            }
        }
        draw_cell(ui, cell, r, 0x6e11_0000 + i as u64, hot, *drag == Some(i));
    }
    // (the button follows the pointer along the bar)
    if let (Some(from), true) = (*drag, held) {
        let to = (((ui.mouse[0] - x0 - 4.0) / W).floor().max(0.0) as usize).min(now.len().saturating_sub(1));
        if to != from && from < now.len() {
            let name = now[from].name.clone();
            // (the settings hold the names of what is not there too, an extension not installed: they stay, after the rest)
            let mut shown: Vec<String> = now.iter().map(|c| c.name.clone()).collect();
            move_item(&mut shown, from, to);
            let hidden: Vec<String> = settings.items.iter().filter(|n| !shown.contains(n)).cloned().collect();
            settings.items = shown.into_iter().chain(hidden).collect();
            now = cells(&settings.items, actions);
            *drag = now.iter().position(|c| c.name == name);
            changed = true;
        }
    }
    if let Some(i) = take_off {
        let name = now[i].name.clone();
        settings.items.retain(|n| *n != name);
        changed = true;
        now = cells(&settings.items, actions);
    }

    // what can be added
    ui.text(24.0, 160.0, "Add to the bar", 12.0, true, ink, 0.5, Align::Left);
    let free = available(&settings.items, actions);
    let per_row = (((w - 48.0) / W).floor() as usize).max(1);
    let mut add = None;
    for (i, cell) in free.iter().enumerate() {
        let r = [24.0 + (i % per_row) as f32 * W, 172.0 + (i / per_row) as f32 * (H - 2.0), W, H - 6.0];
        let hot = ui.hit(r);
        if hot {
            ui.want_cursor(Cursor::Pointer);
            caption = Some(cell.label.clone());
            if ui.click {
                add = Some(cell.name.clone());
            }
        }
        draw_cell(ui, cell, r, 0x6e12_0000 + i as u64, hot, false);
    }
    if free.is_empty() {
        ui.text(24.0, 192.0, "Everything is on the bar.", 12.5, false, ink, 0.5, Align::Left);
    }
    if let Some(name) = add {
        settings.items.push(name);
        changed = true;
    }
    let rows = free.len().div_ceil(per_row).max(1);
    let cap_y = 172.0 + rows as f32 * (H - 2.0) + 18.0;
    let hint = "Drag to move · right click to take off · press one in the list to add";
    ui.text_raw(24.0, cap_y, caption.as_deref().unwrap_or(hint), 12.5, false, ink, if caption.is_some() { 0.9 } else { 0.5 }, Align::Left);

    // the rest
    let mut shown = settings.bar;
    let mut f = chebrium::form::Form::new(24.0, h - 78.0, w - 48.0, 40.0);
    f.toggle(ui, "Show the bar over selected text", &mut shown);
    if shown != settings.bar {
        settings.bar = shown;
        changed = true;
    }
    if ui.button([w - 24.0 - 120.0, h - 52.0, 120.0, 30.0], "Reset", false) {
        settings.items = default_items();
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(plugin: &str, id: &str) -> Action {
        Action { plugin: plugin.into(), id: id.into(), label: format!("{plugin} {id}") }
    }

    #[test]
    fn the_bar_is_what_the_names_say_and_a_gone_extension_leaves_no_hole() {
        let items = default_items();
        // no extension: the button that opens them is not shown
        assert_eq!(cells(&items, &[]).len(), 9);
        let a = [action("rozbir", "members")];
        assert_eq!(cells(&items, &a).len(), 10);
        let mut own = items.clone();
        own.push("rozbir/members".into());
        own.push("gone/x".into());
        own.push("bold".into());
        // (a name twice, or of what is not installed, is not drawn)
        let shown = cells(&own, &a);
        assert_eq!(shown.len(), 11);
        assert_eq!(shown[10].press, Press::Action(0));
        // an action with a button of its own is not in the menu
        assert_eq!(menu_actions(&items, &a), vec![0]);
        assert!(menu_actions(&own, &a).is_empty());
    }

    #[test]
    fn what_is_not_on_the_bar_can_be_added_and_buttons_move() {
        let a = [action("x", "go")];
        let mut items = default_items();
        let free: Vec<String> = available(&items, &a).into_iter().map(|c| c.name).collect();
        assert_eq!(free, ["subheading", "numbers", "quote", "rule", "x/go"]);
        move_item(&mut items, 0, 2);
        assert_eq!(&items[..3], ["italic", "strike", "bold"]);
        move_item(&mut items, 2, 99);
        assert_eq!(items.last().map(String::as_str), Some("bold"));
    }
}
