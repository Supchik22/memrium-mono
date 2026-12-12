//! Two cards the context menu opens: a new tag, and a folder colour of one's own (the row's "Other…").

use crate::FilesApp;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::input::Key;
use chebrium::ui::Ui;
use memrium_core::colour::unit as colour;
use memrium_core::fsops;
use std::path::PathBuf;

pub struct NewTag {
    paths: Vec<PathBuf>,
    name: String,
    /// the field has been put to typing
    begun: bool,
}

impl NewTag {
    pub fn new(paths: Vec<PathBuf>) -> NewTag {
        NewTag { paths, name: String::new(), begun: false }
    }
}

pub struct ColourPick {
    dirs: Vec<PathBuf>,
    /// hue, saturation, value
    hsv: [f32; 3],
    /// the folder in that colour, and the colour it was drawn for
    shown: Option<([f32; 3], std::sync::Arc<chebrium::picture::Pic>)>,
}

impl ColourPick {
    /// Starts from the colour the first folder has.
    pub fn new(dirs: Vec<PathBuf>) -> ColourPick {
        let c = dirs.first().and_then(|d| {
            fsops::folder_tint(d)
        });
        ColourPick { hsv: colour::rgb_to_hsv(c.unwrap_or(fsops::FOLDER_BLUE)), dirs, shown: None }
    }

    fn rgb(&self) -> [f32; 3] {
        colour::hsv_to_rgb(self.hsv[0], self.hsv[1], self.hsv[2])
    }
}

impl FilesApp {
    /// Put `tag` on `paths`, or take it off.
    pub fn put_tag(&mut self, paths: &[PathBuf], tag: &str, on: bool) {
        for p in paths {
            let mut tags = fsops::tags_of(p);
            tags.retain(|t| t.to_lowercase() != tag.to_lowercase());
            if on {
                tags.push(tag.to_string());
            }
            if let Err(e) = fsops::set_tags(p, &tags) {
                self.fm.note = chebrium::i18n::trf("Could not tag {}: {}", &[p.display().to_string(), e.to_string()]);
            }
        }
        self.tags_used = fsops::tagged(None).1;
        self.icons.forget();
        if crate::places::tag_of(&self.cwd).is_some() {
            self.reload();
        }
    }

    /// The card of a new tag is done: the tag goes on what was selected.
    pub fn create_tag(&mut self) {
        let Some(card) = &self.tag_new else { return };
        let name = card.name.trim().to_string();
        if name.is_empty() || name.contains(',') {
            return;
        }
        let paths = card.paths.clone();
        self.tag_new = None;
        self.put_tag(&paths, &name, true);
    }

    pub fn apply_colour(&mut self) {
        let Some(card) = self.colour_pick.take() else { return };
        let c = card.rgb();
        for d in &card.dirs {
            if let Err(e) = fsops::set_folder_colour(d, c) {
                self.fm.note = chebrium::i18n::trf("Could not change the colour: {}", &[e.to_string()]);
            }
        }
        self.reload();
        self.icons.forget();
    }

    /// A key while one of the cards is up (a key typed into its field does not come here). True: it took the key.
    pub fn card_key(&mut self, key: Key) -> bool {
        if self.tag_new.is_some() {
            match key {
                Key::Esc => self.tag_new = None,
                Key::Enter => self.create_tag(),
                _ => {}
            }
        } else if self.colour_pick.is_some() {
            match key {
                Key::Esc => self.colour_pick = None,
                Key::Enter => self.apply_colour(),
                _ => {}
            }
        } else {
            return false;
        }
        true
    }

    /// The programs' own icons in Open With, as the icon theme gives them (it is read on a thread: they may come a frame late).
    pub fn menu_pictures(&mut self, host: &mut Host) {
        let Some(menu) = self.menu.as_mut() else { return };
        for item in menu.items.iter_mut().flat_map(|i| i.sub.iter_mut()).filter(|i| i.pic.is_none() && i.id >= crate::actions::OPEN_WITH_BASE) {
            let Some(h) = self.open_with.get((item.id - crate::actions::OPEN_WITH_BASE) as usize).filter(|h| h.name == item.label) else { continue };
            item.pic = self.icons.app(&h.icon).map(|i| i.pic);
        }
        host.redraw |= self.icons.waiting;
    }

    pub fn draw_new_tag(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let ink = ui.ink;
        let r = self.card(ui, size, 400.0, 202.0, 45_003);
        let Some(card) = self.tag_new.as_mut() else { return };
        let field = [r[0] + 20.0, r[1] + 54.0, r[2] - 40.0, 32.0];
        let first = !card.begun;
        if first {
            card.begun = true;
            ui.begin_edit("tag-new", "");
        }
        let was_editing = ui.edit_text("tag-new").is_some();
        let typed = ui.edit_text("tag-new").unwrap_or(&card.name).trim().to_string();
        ui.glyph(r[0] + 30.0, r[1] + 28.0, 18.0, "tag", if typed.is_empty() { ink } else { fsops::tag_colour(&typed) }, 0.95);
        ui.text(r[0] + 46.0, r[1] + 33.0, "New Tag", 15.0, true, ink, 0.95, Align::Left);
        let by_click = ui.click;
        let applied = ui.text_field(field, "tag-new", &mut card.name);
        // Enter in the field creates; a click elsewhere only puts the text in
        let mut create = applied && !by_click;

        ui.text(r[0] + 20.0, r[1] + 112.0, if typed.contains(',') { "A tag cannot have a comma" } else { "Or a colour tag" }, 12.0, false, ink, 0.6, Align::Left);
        for (i, (name, c)) in fsops::TAG_COLOURS.iter().enumerate().rev() {
            let b = [r[0] + r[2] - 20.0 - (fsops::TAG_COLOURS.len() - i) as f32 * 25.0, r[1] + 95.0, 25.0, 25.0];
            let hov = ui.hit(b);
            let d = if hov { 21.0 } else { 17.0 };
            ui.fill([b[0] + (25.0 - d) / 2.0, b[1] + (25.0 - d) / 2.0, d, d], d * 0.34, *c, 1.0);
            if hov && ui.click {
                card.name = (*name).to_string();
            }
        }
        let by = r[1] + r[3] - 52.0;
        let bx = r[0] + r[2] - 16.0;
        create |= ui.button([bx - 108.0, by, 108.0, 34.0], "Create", true);
        let mut cancel = ui.button([bx - 226.0, by, 108.0, 34.0], "Cancel", false);
        // (Esc in the empty field closes the card at once)
        cancel |= !first && was_editing && !by_click && !applied && card.name.is_empty() && ui.edit_text("tag-new").is_none();
        if cancel {
            self.tag_new = None;
        } else if create {
            self.create_tag();
        }
        host.redraw |= first || was_editing || create || cancel || by_click;
    }

    pub fn draw_colour_pick(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let ink = ui.ink;
        let r = self.card(ui, size, 470.0, 300.0, 45_004);
        let plain = self.icons.plain_folder();
        let Some(card) = self.colour_pick.as_mut() else { return };
        ui.text(r[0] + 20.0, r[1] + 33.0, "Folder Colour", 15.0, true, ink, 0.95, Align::Left);

        let sx = r[0] + 158.0;
        let sw = r[2] - 158.0 - 26.0;
        let [h, s, v] = card.hsv;
        let rows: [(&str, Box<dyn Fn(f32) -> [f32; 3]>); 3] = [
            ("Hue", Box::new(|t| colour::hsv_to_rgb(t * 0.999, 1.0, 1.0))),
            ("Saturation", Box::new(move |t| colour::hsv_to_rgb(h, t, v.max(0.5)))),
            ("Brightness", Box::new(move |t| colour::hsv_to_rgb(h, s, t))),
        ];
        for (i, (name, colour)) in rows.iter().enumerate() {
            let y = r[1] + 62.0 + i as f32 * 46.0;
            ui.text(sx, y, name, 12.0, false, ink, 0.6, Align::Left);
            // (the last hair of the hue is the first again: the knob would jump back)
            let mut at = card.hsv[i];
            ui.gradient_slider([sx, y + 10.0, sw, 12.0], &mut at, colour.as_ref());
            card.hsv[i] = if i == 0 { at.min(0.999) } else { at };
        }
        let presets: Vec<[f32; 3]> = [fsops::FOLDER_BLUE].into_iter().chain(fsops::FOLDER_COLOURS.iter().map(|f| f.2)).collect();
        let step = (r[2] - 40.0) / presets.len() as f32;
        for (i, c) in presets.iter().enumerate() {
            let (cx, cy) = (r[0] + 20.0 + step * (i as f32 + 0.5), r[1] + 212.0);
            let hov = ui.hit([cx - step / 2.0, cy - 16.0, step, 32.0]);
            let d = if hov { 28.0 } else { 24.0 };
            ui.fill([cx - d / 2.0, cy - d / 2.0, d, d], d * 0.34, *c, 1.0);
            if hov && ui.click {
                card.hsv = colour::rgb_to_hsv(*c);
            }
        }

        let c = card.rgb();
        let fr = [r[0] + 22.0, r[1] + 52.0, 112.0, 112.0];
        match &plain {
            Some(base) => {
                if card.shown.as_ref().is_none_or(|(was, _)| *was != c) {
                    let img = fsops::recolour_folder(&base.rgba, c);
                    card.shown = Some((c, std::sync::Arc::new(chebrium::picture::Pic::from_rgba(img.width(), img.height(), img.as_raw()))));
                }
                if let Some((_, pic)) = &card.shown {
                    ui.picture(fr, pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0);
                }
            }
            None => ui.glyph(fr[0] + 56.0, fr[1] + 56.0, 80.0, "folder", c, 1.0),
        }
        ui.text_raw(fr[0] + 56.0, fr[1] + 128.0, &colour::to_hex(c), 12.0, false, ink, 0.6, Align::Center);

        let by = r[1] + r[3] - 52.0;
        let bx = r[0] + r[2] - 16.0;
        let apply = ui.button([bx - 116.0, by, 116.0, 34.0], "Apply", true);
        let cancel = ui.button([bx - 242.0, by, 116.0, 34.0], "Cancel", false);
        if cancel {
            self.colour_pick = None;
        } else if apply {
            self.apply_colour();
        }
        host.redraw = true;
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::{tag_items, tag_list};

    #[test]
    fn the_tags_menu_has_create_first_and_a_box_for_each_tag() {
        let words = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let sel = vec![words(&["grey", "Робота"]), words(&["Робота"])];
        let list = tag_list(&words(&["Red", "Grey", "робота"]), &sel);
        assert_eq!(list, ["Red", "grey", "Робота"], "one of each, whatever the case");
        let items = tag_items(&list, &sel);
        assert_eq!(items[0].label, "Create New…");
        assert!(items[1].separator);
        let state: Vec<(bool, bool, bool)> = items[2..].iter().map(|i| (i.boxed, i.checked, i.mixed)).collect();
        assert_eq!(state, [(true, false, false), (true, false, true), (true, true, false)]);
        assert_eq!(tag_items(&[], &[]).len(), 1, "no tags yet: only Create New");
    }
}
