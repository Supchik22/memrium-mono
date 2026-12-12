//! What belongs to the page and is drawn over it: the context menu, and the find bar.

use crate::look::Colors;
use crate::{cmd, Web};
use chebrium::app::Host;
use chebrium::appmenu::Item;
use chebrium::draw::Align;
use chebrium::popmenu::PopMenu;
use chebrium::ui::Ui;
use chebrium::widgets::{round_button, Round};

/// What a context menu was wanted over.
#[derive(Default)]
pub struct Target {
    pub link: String,
    pub image: String,
    pub editable: bool,
    pub selection: bool,
}

#[derive(Default)]
pub struct Find {
    pub text: String,
    /// matches of the text, once the page has said
    pub count: Option<u32>,
    /// the field should take the keyboard on the next frame
    pub focus: bool,
    pub typing: bool,
    pub rect: [f32; 4],
}

impl Web {
    pub(crate) fn context_menu(&self) -> Vec<Item> {
        let t = &self.target;
        let tab = self.tabs.peek();
        let mut out = Vec::new();
        let clip = |label: &str| Item::new(cmd::TO_NOTES, label).key("Ctrl+Shift+S").icon("sticky-note");
        if !t.link.is_empty() {
            out.extend([Item::new(cmd::OPEN_LINK, "Open Link in New Tab").icon("plus"), Item::new(cmd::COPY_LINK, "Copy Link Address"), Item::new(cmd::LINK_TO_NOTES, "Save Link to Notes").icon("sticky-note"), Item::sep()]);
        }
        if !t.image.is_empty() {
            out.extend([Item::new(cmd::OPEN_IMAGE, "Open Image in New Tab"), Item::new(cmd::COPY_IMAGE, "Copy Image Address"), Item::sep()]);
        }
        if t.editable {
            out.extend([Item::new(cmd::UNDO, "Undo").key("Ctrl+Z"), Item::sep(), Item::new(cmd::CUT, "Cut").key("Ctrl+X").enabled(t.selection), Item::new(cmd::COPY, "Copy").key("Ctrl+C").enabled(t.selection), Item::new(cmd::PASTE, "Paste").key("Ctrl+V"), Item::new(cmd::SELECT_ALL, "Select All").key("Ctrl+A")]);
        } else if t.selection {
            out.extend([Item::new(cmd::COPY, "Copy").key("Ctrl+C"), clip("Save Selection to Notes")]);
        } else if t.link.is_empty() && t.image.is_empty() {
            out.extend([
                Item::new(cmd::BACK, "Back").key("Alt+Left").enabled(tab.is_some_and(|t| t.back)).icon("arrow-left"),
                Item::new(cmd::FORWARD, "Forward").key("Alt+Right").enabled(tab.is_some_and(|t| t.forward)).icon("arrow-right"),
                Item::new(cmd::RELOAD, "Reload").key("Ctrl+R").icon("rotate-cw"),
                Item::sep(),
                Item::new(cmd::BOOKMARK, "Bookmark This Page").key("Ctrl+D").icon("star"),
                Item::new(cmd::COPY_ADDRESS, "Copy Page Address"),
                clip("Save Page to Notes"),
                Item::new(cmd::FIND, "Find in Page…").key("Ctrl+F").icon("search"),
                Item::sep(),
                Item::new(cmd::SELECT_ALL, "Select All").key("Ctrl+A"),
            ]);
        }
        if out.last().is_some_and(|i| i.separator) {
            out.pop();
        }
        out
    }

    /// Save to Notes: the selected passage of the page, or the page itself when nothing is selected.
    pub(crate) fn to_notes(&mut self) {
        let Some((title, url)) = self.tabs.peek().map(|t| (t.title.clone(), t.uri.clone())) else { return };
        if !url.contains("://") || url.starts_with("memrium://") {
            return;
        }
        // asking for the selection: the engine answers with it as copied text; with none it says nothing, and the page
        // alone is saved after a moment
        self.clipping = Some((title, url, std::time::Instant::now()));
        self.tell(format_args!("edit Copy"));
    }

    pub(crate) fn clip(&mut self, title: &str, url: &str, passage: &str) {
        use memrium_core::notes::Clipped;
        let done = memrium_core::notes::clip(title, url, passage);
        // the page's own note: shown in the corner at once, and a small window to add one's own words to it
        if let (Ok(Clipped::New(path) | Clipped::Added(path)), false) = (&done, title.is_empty()) {
            self.noted.write_into(path);
        }
        self.noted.look_again();
        let said = match done {
            Ok(Clipped::New(_)) => "Saved to Notes".to_string(),
            Ok(Clipped::Added(_)) => "Added to the page's note".to_string(),
            Ok(Clipped::Kept(_)) => "Already in Notes".to_string(),
            Err(e) => format!("Could not save: {e}"),
        };
        self.notice = Some((said, std::time::Instant::now()));
    }

    /// The notice at the bottom, and the page saved when the engine had no selection to give.
    pub(crate) fn draw_notice(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        if self.clipping.as_ref().is_some_and(|c| c.2.elapsed().as_millis() > 400) {
            if let Some((title, url, _)) = self.clipping.take() {
                self.clip(&title, &url, "");
            }
        }
        let shown = self.notice.as_ref().filter(|n| n.1.elapsed().as_millis() < 2200).map(|n| n.0.clone());
        if let Some(said) = &shown {
            let w = said.chars().count() as f32 * 7.5 + 40.0;
            let r = [(size[0] - w) / 2.0, size[1] - 56.0, w, 36.0];
            ui.fill(r, 18.0, [0.1, 0.1, 0.12], 0.92);
            ui.text(size[0] / 2.0, r[1] + 23.0, said, 13.0, false, [1.0; 3], 1.0, Align::Center);
        }
        host.redraw |= shown.is_some() || self.clipping.is_some();
    }

    /// The menu the page asked for, opened where the right button was pressed.
    pub(crate) fn open_wanted_menu(&mut self) {
        if std::mem::take(&mut self.menu_wanted) {
            self.menu = Some(PopMenu::new(self.right_at, self.context_menu()));
        }
    }

    pub(crate) fn close_find(&mut self) {
        if self.find.take().is_some() {
            self.tell(format_args!("findend"));
        }
    }

    /// The find bar, in the page's top right corner.
    pub(crate) fn find_bar(&mut self, ui: &mut Ui<'_>, w: f32, top: f32, c: Colors, _host: &mut Host) {
        let Some(mut find) = self.find.take() else { return };
        let ink = ui.ink;
        let width = 340.0f32.min(w - 16.0);
        let r = [w - width - 14.0, top + 6.0, width, 44.0];
        find.rect = r;
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 13.0, ink, 0.18);
        ui.fill(r, 12.0, c.bar, 1.0);
        let field = [r[0] + 6.0, r[1] + 7.0, r[2] - 170.0, 30.0];
        if std::mem::take(&mut find.focus) {
            ui.begin_edit("find", &find.text);
        }
        // a press in the field after it let go takes it back, with the text selected
        if ui.edit_text("find").is_none() && ui.click && ui.hit(field) {
            ui.begin_edit("find", &find.text);
            ui.click = false;
        }
        let mut typed = find.text.clone();
        if ui.edit_text("find").is_some() {
            ui.push_clip(field);
            ui.text_field_bare_sized(field, "find", &mut typed, 14.0);
            ui.pop_clip();
        } else {
            ui.text_raw(field[0] + 9.0, field[1] + 20.0, &typed, 14.0, false, ink, 0.95, Align::Left);
        }
        if let Some(t) = ui.edit_text("find") {
            typed = t.to_string();
        }
        find.typing = ui.edit_text("find").is_some();
        if typed != find.text {
            find.text = typed;
            find.count = None;
            let line: String = find.text.chars().filter(|c| !c.is_control()).collect();
            if line.is_empty() {
                self.tell(format_args!("findend"));
            } else {
                self.tell(format_args!("find {line}"));
            }
        }
        let mid = r[1] + r[3] / 2.0;
        if let Some(n) = find.count.filter(|_| !find.text.is_empty()) {
            let said = if n == 1 { "1 match".to_string() } else if n >= 1000 { "1000+ matches".to_string() } else { format!("{n} matches") };
            ui.text_raw(r[0] + r[2] - 108.0, mid + 4.5, &said, 12.5, false, ink, if n == 0 { 0.9 } else { 0.55 }, Align::Right);
        }
        let any = find.count.is_some_and(|n| n > 0);
        if round_button(ui, r[0] + r[2] - 84.0, mid, "chevron-up", Round::ink(28.0).glyph(15.0).enabled(any)) {
            self.tell(format_args!("findprev"));
        }
        if round_button(ui, r[0] + r[2] - 52.0, mid, "chevron-down", Round::ink(28.0).glyph(15.0).enabled(any)) {
            self.tell(format_args!("findnext"));
        }
        if round_button(ui, r[0] + r[2] - 20.0, mid, "x", Round::ink(28.0).glyph(14.0)) {
            ui.end_edit();
            self.tell(format_args!("findend"));
            return;
        }
        self.find = Some(find);
    }
}
