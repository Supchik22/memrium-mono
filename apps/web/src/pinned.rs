//! The buttons beside the menu's: entries of the menu the user put there. A right click on an entry pins it (or takes
//! it off again), a right click on a button takes it off, a drag moves it.

use crate::look::Colors;
use crate::sites::{SWITCHES, VIDEO};
use crate::{cmd, Web};
use chebrium::app::Host;
use chebrium::appmenu::Item;
use chebrium::popmenu::PopMenu;
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets::{round_button, Round};

/// From one button to the next.
const STEP: f32 = 34.0;
/// A press that goes this far sideways is a drag.
const DRAG: f32 = 6.0;

/// The button that is held: which, where the press was, and whether it became a drag.
pub struct Held {
    name: String,
    from: f32,
    dragged: bool,
}

/// Commands that may be pinned: the command, the name kept, the icon.
const COMMANDS: [(u32, &str, &str); 19] = [
    (cmd::NEW_TAB, "new-tab", "plus"),
    (cmd::REOPEN, "reopen", "undo-2"),
    (cmd::RELOAD, "reload", "rotate-cw"),
    (cmd::FIND, "find", "search"),
    (cmd::ZOOM_IN, "zoom-in", "zoom-in"),
    (cmd::ZOOM_OUT, "zoom-out", "zoom-out"),
    (cmd::ZOOM_USUAL, "zoom-usual", "scan"),
    (cmd::FULLSCREEN, "fullscreen", "maximize"),
    (cmd::PIP, "pip", "app-window"),
    (cmd::WATCH, "watch-part", "bell"),
    (cmd::READ_AREA, "read-text", "scan-line"),
    (cmd::CUT_OBJECT, "cut-object", "scissors"),
    (cmd::INSTALL, "install", "package"),
    (cmd::UNCLUTTER, "unclutter", "brush-cleaning"),
    (cmd::DOWNLOADS, "downloads", "download"),
    (cmd::SETTINGS, "settings", "settings"),
    (cmd::BOOKMARK, "bookmark", "bookmark"),
    (cmd::MARKS_BAR, "bookmarks-bar", "panel-top"),
    (cmd::TO_NOTES, "to-notes", "sticky-note"),
];
/// Submenus that may be pinned (their button opens them): the menu's label, the name kept, the icon.
const MENUS: [(&str, &str, &str); 6] = [
    ("History", "history", "history"),
    ("Bookmarks", "bookmarks", "library"),
    ("Zoom", "zoom", "scaling"),
    ("Video", "video", "video"),
    ("Sound of This Tab", "sound", "volume-2"),
    ("Watch for Changes", "watch", "eye"),
];
/// The site's switches and the video's buttons, in the order of `SWITCHES` and `VIDEO`: name and icon.
const SWITCH_TOOLS: [(&str, &str); 8] = [("copy", "copy"), ("paste", "clipboard-paste"), ("awake", "pin"), ("no-hold", "lock-open"), ("dark", "moon"), ("full-in-tab", "shrink"), ("hide-screen", "monitor"), ("theme-colours", "palette")];
const VIDEO_TOOLS: [(&str, &str); 6] = [("faster", "zap"), ("slower", "gauge"), ("usual-speed", "play"), ("video-back", "skip-back"), ("video-forward", "skip-forward"), ("video-controls", "sliders-vertical")];

/// One pinned button as it is now: the name kept, its icon, the menu's entry.
pub struct Tool {
    name: String,
    icon: &'static str,
    item: Item,
}

impl Web {
    /// The name and the icon of a menu's entry; none for one that cannot be pinned.
    fn tool_of(&self, item: &Item) -> Option<(String, &'static str)> {
        if !item.sub.is_empty() {
            return MENUS.iter().find(|m| m.0 == item.label).map(|m| (m.1.into(), m.2));
        }
        if let Some(c) = COMMANDS.iter().find(|c| c.0 == item.id) {
            return Some((c.1.into(), c.2));
        }
        let at = |first: u32, len: usize| item.id.checked_sub(first).map(|n| n as usize).filter(|n| *n < len);
        if let Some(n) = at(cmd::SWITCH, SWITCHES.len()) {
            return Some((SWITCH_TOOLS[n].0.into(), SWITCH_TOOLS[n].1));
        }
        if let Some(n) = at(cmd::VIDEO, VIDEO.len()) {
            return Some((VIDEO_TOOLS[n].0.into(), VIDEO_TOOLS[n].1));
        }
        let c = self.extensions.commands.get(at(cmd::EXTENSION, 100)?)?;
        Some((format!("ext:{}/{}", c.plugin, c.id), "sparkles"))
    }

    /// Gives every entry of a menu its icon: a site's own where it is about a page, else the one its button on the
    /// toolbar would have.
    pub(crate) fn dress(&self, items: &mut [Item]) {
        for item in items.iter_mut().filter(|i| !i.separator) {
            self.dress(&mut item.sub);
            if !item.icon.is_empty() || item.pic.is_some() {
                continue;
            }
            let id = item.id;
            let page = if (cmd::VISITED..cmd::SEND_TO_PHONE).contains(&id) {
                self.store.history.get((id - cmd::VISITED) as usize).map(|v| (v.url.as_str(), "globe"))
            } else if (cmd::BOOKMARKS..cmd::WATCH_OPEN).contains(&id) {
                self.store.bookmarks.get((id - cmd::BOOKMARKS) as usize).map(|b| (b.url.as_str(), "star"))
            } else {
                None
            };
            if let Some((url, plain)) = page {
                item.pic = self.icons.get(url);
                item.icon = plain.into();
                continue;
            }
            let icon = match self.tool_of(item) {
                Some((_, icon)) => icon,
                None => match id {
                    cmd::QUIT => "power",
                    cmd::CLEAR_HISTORY => "trash-2",
                    cmd::MIXER => "sliders-horizontal",
                    cmd::OPEN_LINK => "external-link",
                    cmd::COPY_LINK | cmd::COPY_ADDRESS => "link",
                    cmd::LINK_TO_NOTES => "sticky-note",
                    cmd::OPEN_IMAGE => "image",
                    cmd::COPY_IMAGE | cmd::COPY => "copy",
                    cmd::CUT => "scissors",
                    cmd::PASTE => "clipboard-paste",
                    cmd::UNDO => "undo-2",
                    cmd::SELECT_ALL => "square-dashed",
                    cmd::PHONE_SETTINGS => "smartphone",
                    n if (cmd::OUTPUT..cmd::OUTPUT + 100).contains(&n) => "speaker",
                    n if (cmd::SEND_TO_PHONE..cmd::PHONE_TABS).contains(&n) => "upload",
                    n if (cmd::PHONE_TABS..cmd::PHONE_TABS + 1000).contains(&n) => "smartphone",
                    n if (cmd::WATCH_OPEN..cmd::WATCH_STOP).contains(&n) => "external-link",
                    n if (cmd::WATCH_STOP..cmd::VISITED).contains(&n) => "x",
                    // (a parent of pages watched, or of the phone's tabs)
                    _ if item.label == "Phone" => "smartphone",
                    _ if !item.sub.is_empty() => "eye",
                    _ => "",
                },
            };
            item.icon = icon.into();
        }
    }

    /// Puts an entry of the menu on the toolbar, or takes it off; false: it is none that can be there.
    pub(crate) fn pin(&mut self, item: &Item) -> bool {
        let Some((name, _)) = self.tool_of(item) else { return false };
        let had = self.prefs.tools.contains(&name);
        if had {
            self.prefs.tools.retain(|n| *n != name);
        } else {
            self.prefs.tools.push(name);
        }
        self.apply_prefs();
        let said = if had { "Taken off the toolbar" } else { "Added to the toolbar" };
        self.notice = Some((said.into(), std::time::Instant::now()));
        true
    }

    /// The pinned buttons that there is room for, in order. One whose entry is not in the menu now (an extension taken
    /// away) is left out, and stays kept.
    pub(crate) fn pinned(&self, room: f32) -> Vec<Tool> {
        if self.prefs.tools.is_empty() {
            return Vec::new();
        }
        let mut all = self.tools();
        let fits = (room / STEP) as usize;
        self.prefs.tools.iter().filter_map(|n| all.iter().position(|t| t.name == *n).map(|i| all.swap_remove(i))).take(fits).collect()
    }

    /// All that can be pinned, as it is now: the menu's entries and the site's switches (which are under the shield).
    fn tools(&self) -> Vec<Tool> {
        let mut all = Vec::new();
        self.gather(&self.main_menu(), &mut all);
        self.gather(&self.site_menu(), &mut all);
        all
    }

    fn gather(&self, items: &[Item], out: &mut Vec<Tool>) {
        for item in items {
            if let Some((name, icon)) = self.tool_of(item) {
                out.push(Tool { name, icon, item: item.clone() });
            }
            self.gather(&item.sub, out);
        }
    }

    /// Draws them leftwards from the button centred at `end`; the centre of the leftmost.
    pub(crate) fn pinned_buttons(&mut self, ui: &mut Ui<'_>, tools: Vec<Tool>, end: f32, cy: f32, c: Colors, host: &mut Host) -> f32 {
        let count = tools.len();
        if count == 0 {
            self.tool_held = None;
            return end;
        }
        let first = end - count as f32 * STEP;
        let x = |i: usize| first + i as f32 * STEP;
        c.capsule(ui, [first - 17.0, cy - 17.0, count as f32 * STEP, 34.0], 0.85);
        for (i, t) in tools.iter().enumerate() {
            let r = [x(i) - 15.0, cy - 15.0, 30.0, 30.0];
            let over = ui.hit(r);
            let lifted = self.tool_held.as_ref().is_some_and(|h| h.dragged && h.name == t.name);
            let look = Round::ink(30.0).glyph(16.0).enabled(t.item.enabled);
            // (the press is taken below: a drag is not a click)
            round_button(ui, x(i), cy, t.icon, look);
            if t.item.checked || lifted {
                let accent = ui.accent;
                ui.fill([x(i) - 5.0, cy + 10.0, 10.0, 2.0], 1.0, accent, 1.0);
            }
            if !over {
                continue;
            }
            if ui.click {
                self.tool_held = Some(Held { name: t.name.clone(), from: ui.mouse[0], dragged: false });
            }
            if ui.right_click {
                self.pin(&t.item);
                host.redraw = true;
            }
            if self.tool_held.is_none() {
                let said = chebrium::i18n::tr(&t.item.label);
                let width = ui.measure_raw(&said, 12.0, false) + 20.0;
                let left = (x(i) - width / 2.0).min(end + 30.0 - width).max(8.0).round();
                self.hint = Some(([left, cy + 21.0, width, 26.0], said.into_owned()));
            }
        }
        let Some(held) = &mut self.tool_held else { return first };
        held.dragged |= (ui.mouse[0] - held.from).abs() > DRAG;
        let name = held.name.clone();
        let dragged = held.dragged;
        let Some(at) = tools.iter().position(|t| t.name == name) else {
            self.tool_held = None;
            return first;
        };
        if dragged {
            ui.want_cursor(Cursor::Grabbing);
            let to = (((ui.mouse[0] - first) / STEP).round().max(0.0) as usize).min(count - 1);
            if to != at {
                // (the place among all that are kept, the hidden ones too)
                let target = &tools[to].name;
                let (from, to) = (self.prefs.tools.iter().position(|n| *n == name), self.prefs.tools.iter().position(|n| n == target));
                if let (Some(from), Some(to)) = (from, to) {
                    let moved = self.prefs.tools.remove(from);
                    self.prefs.tools.insert(to, moved);
                    host.redraw = true;
                }
            }
        }
        if !ui.held {
            self.tool_held = None;
            if dragged {
                self.apply_prefs();
            } else if ui.hit([x(at) - 15.0, cy - 15.0, 30.0, 30.0]) && tools[at].item.enabled {
                self.press_tool(&tools[at], [x(at) - 15.0, cy + 19.0], host);
            }
        }
        first
    }

    fn press_tool(&mut self, tool: &Tool, under: [f32; 2], host: &mut Host) {
        if tool.item.sub.is_empty() {
            return self.command(tool.item.id, host);
        }
        // (the sound's menu lists what is there now)
        self.look_at_sound();
        let all = self.tools();
        if let Some(t) = all.into_iter().find(|t| t.name == tool.name) {
            self.menu = Some(PopMenu::new(under, t.item.sub));
        }
    }
}
