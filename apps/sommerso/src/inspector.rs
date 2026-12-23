//! The right side: the settings of what is picked.

use super::*;
use super::rows::*;
use chebrium::layout::{self, Node};

/// A section title with a glyph before it.
pub(super) fn section_icon(ui: &mut Ui<'_>, x: f32, y: f32, glyph: &str, label: &str) {
    ui.glyph(x + 7.0, y - 1.0, 14.0, glyph, ui.ink, 0.55);
    ui.section(x + 20.0, y, label);
}

/// A small "Reset" link with an arrow, right-aligned at `x_right`; true when it was pressed.
pub(super) fn reset_link(ui: &mut Ui<'_>, x_right: f32, y: f32, label: &str) -> bool {
    let w = ui.measure(label, 11.5, true) + 20.0;
    let r = [x_right - w, y - 14.0, w, 20.0];
    let hov = ui.hit(r);
    let accent = ui.accent;
    ui.glyph(r[0] + 7.0, y - 4.5, 12.0, "rotate-ccw", accent, if hov { 0.95 } else { 0.6 });
    ui.text(r[0] + 16.0, y, label, 11.5, true, accent, if hov { 0.95 } else { 0.6 }, Align::Left);
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    hov && ui.click
}

/// A row with a label and a swatch of `colour` (with its hex code) that opens the colour picker; true when pressed.
/// `None` is shown as "Original colours".
pub(super) fn swatch(ui: &mut Ui<'_>, f: &mut Form, label: &str, colour: Option<[f32; 3]>) -> bool {
    ui.row(f.x, f.y, label);
    let pressed = swatch_in(ui, [f.x + 110.0, f.y - 15.0, f.cw - 110.0, 30.0], colour);
    f.skip(36.0);
    pressed
}

pub(super) fn swatch_in(ui: &mut Ui<'_>, r: [f32; 4], colour: Option<[f32; 3]>) -> bool {
    let hov = ui.hit(r);
    let ink = ui.ink;
    ui.fill(r, 9.0, ink, if hov { 0.35 } else { 0.2 });
    match colour {
        Some(c) => {
            ui.fill([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.0], 8.0, c, 1.0);
            let light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2] > 0.6;
            let on = if light { [0.08; 3] } else { [1.0; 3] };
            ui.text_raw(r[0] + 12.0, r[1] + 20.0, &to_hex(c), 12.5, true, on, 0.9, Align::Left);
            ui.glyph(r[0] + r[2] - 18.0, r[1] + 15.0, 14.0, "pipette", on, 0.7);
        }
        None => {
            ui.fill([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.0], 8.0, card_color(ui), 1.0);
            ui.text(r[0] + 12.0, r[1] + 20.0, "Original colours", 12.5, false, ink, 0.6, Align::Left);
            ui.glyph(r[0] + r[2] - 18.0, r[1] + 15.0, 14.0, "pipette", ink, 0.5);
        }
    }
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    hov && ui.click
}

/// The rows that edit the blobs of a gradient: which blob, its colour, place and size, and adding or removing one. Gives
/// whether anything changed and, when a swatch was pressed, the colour picker request (blob, colour, y of the row).
pub(super) fn blob_rows(ui: &mut Ui<'_>, f: &mut Form, blobs: &mut Blobs, sel: &mut usize) -> (bool, Option<(usize, [f32; 3], f32)>) {
    let mut changed = false;
    let mut ask = None;
    *sel = (*sel).min((blobs.count as usize).saturating_sub(1));
    if blobs.count == 0 {
        f.note(ui, "No blobs yet.", true);
    } else {
        let step = f.stepper(ui, "Blob", &format!("{} of {}", *sel + 1, blobs.count));
        if step != 0 {
            *sel = (*sel as i32 + step).rem_euclid(blobs.count as i32) as usize;
        }
        let i = *sel;
        let mut b = blobs.spots[i];
        let y = f.y;
        if swatch(ui, f, "Colour", Some(b.colour)) {
            ask = Some((i, b.colour, y));
        }
        let (mut x, mut yy, mut size) = (b.at[0] * 100.0, b.at[1] * 100.0, b.size * 100.0);
        f.slider(ui, "Left", &mut x, -20.0, 120.0, "%");
        f.slider(ui, "Top", &mut yy, -20.0, 120.0, "%");
        f.slider(ui, "Size", &mut size, 5.0, 150.0, "%");
        b.at = [x / 100.0, yy / 100.0];
        b.size = size / 100.0;
        if b != blobs.spots[i] {
            blobs.spots[i] = b;
            changed = true;
        }
    }
    let w = (f.cw - 110.0 - 8.0) / 2.0;
    if ui.button([f.x + 110.0, f.y - 15.0, w, 30.0], "Add blob", false) && blobs.add() {
        *sel = blobs.count as usize - 1;
        changed = true;
    }
    if ui.danger_button([f.x + 118.0 + w, f.y - 15.0, w, 30.0], "Remove") && blobs.count > 1 {
        blobs.remove(*sel);
        changed = true;
    }
    f.skip(36.0);
    (changed, ask)
}

/// A row of one choice out of `all`, drawn as a segmented control with the label on its left.
pub(super) fn pick<T: Copy + PartialEq>(ui: &mut Ui<'_>, f: &mut Form, label: &str, value: &mut T, all: &[T], name: fn(T) -> &'static str) -> bool {
    ui.row(f.x, f.y, label);
    let names: Vec<&str> = all.iter().map(|v| name(*v)).collect();
    let mut at = all.iter().position(|v| v == value).unwrap_or(0);
    let changed = ui.segmented([f.x + 110.0, f.y - 15.0, f.cw - 110.0, 30.0], &names, &mut at);
    if changed {
        *value = all[at];
    }
    f.skip(36.0);
    changed
}

/// The colour of a drawing: the mean of what it covers.
pub(super) fn average_colour(svg: &str) -> [f32; 3] {
    let Some(img) = memrium_core::svgedit::rasterize(svg, 48) else { return [0.8; 3] };
    let (mut sum, mut w) = ([0.0f32; 3], 0.0f32);
    for p in img.pixels() {
        let a = p[3] as f32 / 255.0;
        for k in 0..3 {
            sum[k] += p[k] as f32 / 255.0 * a;
        }
        w += a;
    }
    if w < 1e-3 { [0.8; 3] } else { sum.map(|v| v / w) }
}

/// The glass a new 3D object is put on with: only a soft shadow under it, as the drawn objects of the icons have.
pub(super) fn solid_glass() -> icondoc::Glass {
    icondoc::Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.5, ..icondoc::Glass::default() }
}

/// Whether there is a photo in a drawing. (A 3D object is no drawing.)
pub(super) fn has_photo(svg: &icondoc::Svg) -> bool {
    !Solid::is(svg) && svg.contains("<image")
}

impl Composer {
    pub(super) fn draw_inspector(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let (ink, accent) = (ui.ink, ui.accent);
        let (x, cw) = (area[0] + 20.0, area[2] - 40.0);
        let Some(doc) = self.doc.clone() else {
            ui.text(x, area[1] + 40.0, "No icon is open.", 13.0, false, ink, 0.6, Align::Left);
            return;
        };

        // what is picked, and which look of it is being edited
        let title = match self.sel {
            Some(Sel::Background) => "Background".to_string(),
            Some(Sel::Node(id)) => doc.find(id).map(|n| n.name.clone()).unwrap_or_default(),
            None => doc.name.clone(),
        };
        let shown = fit(ui, &title, 15.0, true, cw - 120.0);
        ui.text_raw(x, area[1] + 28.0, &shown, 15.0, true, ink, 0.95, Align::Left);
        ui.text(x + cw, area[1] + 28.0, self.look.label(), 11.5, true, accent, 0.9, Align::Right);

        // the settings scroll under that
        let list = [area[0] + 1.0, area[1] + 44.0, area[2] - 1.0, area[3] - 44.0];
        let mut e = self.edit_of(&doc);
        let was = e.clone();
        let mut page = layout::column(self.inspector_page(&doc, &e)).gap(20.0);
        let height = page.measure(cw, ui) + 40.0;
        // (what is scrolled out of the list takes no clicks: the fence)
        let view = widgets::scroll_area(ui, list, height, &mut self.insp_scroll).fence(ui);
        page.show(ui, x, list[1] + 12.0 - view.offset, cw, &mut e);
        view.end(ui);
        drop(page);
        self.take_edit(&doc, was, e);
    }

    /// The settings of what is picked, for the page to change.
    pub(super) fn edit_of(&self, doc: &IconDoc) -> Edit {
        let node = if let Some(Sel::Node(id)) = self.sel { doc.find(id) } else { None };
        let p = node.map(|n| iconrender::effective_props(n, self.look)).unwrap_or_default();
        let gradient = p.gradient.unwrap_or(Gradient { a: p.fill.unwrap_or(Gradient::default().a), ..Gradient::default() });
        Edit {
            name: node.map(|n| n.name.clone()).unwrap_or_default(),
            paint: if p.gradient.is_some() { Paint::Gradient } else if p.fill.is_some() { Paint::Solid } else { Paint::Original },
            run: if gradient.blobs.count > 0 { Run::Blobs } else if gradient.radial { Run::Radial } else { Run::Linear },
            gradient,
            blob: self.blob_sel.min((gradient.blobs.count as usize).saturating_sub(1)),
            p,
            solid: node.and_then(|n| self.solid_of(n.id)),
            held: node.and_then(|n| self.inner_of(n.id)).unwrap_or(0),
            spray: SprayEdit { on: self.spray.on, size: self.spray.size, flow: self.spray.flow, wide: self.spray.wide },
            plate: iconrender::background_for(doc, self.look),
            base: doc.bases[index_of(self.look)],
            by_hand: doc.icon_tint.is_some(),
            live: self.live,
            live_glass: self.live_glass,
            photo: node.is_some_and(|n| matches!(&n.kind, Kind::Layer(l) if has_photo(&l.svg))),
            histogram: self.counted.as_ref().map(|c| c.2.clone()),
            acts: Vec::new(),
        }
    }

    fn inspector_page<'a>(&self, doc: &IconDoc, e: &Edit) -> Vec<Node<'a, Edit>> {
        let mut page = Vec::new();
        if let Some(part) = self.look_note(doc) {
            page.push(part);
        }
        match self.sel {
            Some(Sel::Node(id)) => {
                let Some(node) = doc.find(id) else { return page };
                match &e.solid {
                    Some(s) if self.inner_of(id).is_some() && e.held < s.inside.len() => page.extend(held_parts(&s.inside[e.held], e.held)),
                    _ => page.extend(layer_parts(e, matches!(node.kind, Kind::Group(_)))),
                }
            }
            Some(Sel::Background) => {
                page.extend(plate_parts(e));
                page.extend(self.document_parts(doc));
            }
            None => {
                if self.home() != Home::Library {
                    page.push(crop::canvas_part(&doc.canvas));
                }
                page.extend(e.histogram.clone().map(histogram_row));
                // (the photo a document is, or the one on top)
                if let Some(id) = doc.layers().iter().rev().find(|n| matches!(&n.kind, Kind::Layer(l) if has_photo(&l.svg))).map(|n| n.id) {
                    page.push(layout::row(vec![act_button("aperture", "Light and colour…", false, move |e| e.acts.push(Act::Pick(id)))]));
                }
                page.push(part(vec![layout::note("Click a layer on the icon or in the list."), layout::note("Click the plate to change its shape and colour.")]));
                page.extend(self.document_parts(doc));
            }
        }
        page
    }

    /// A look other than the default one: what it is made of, and a way back.
    fn look_note<'a>(&self, doc: &IconDoc) -> Option<Node<'a, Edit>> {
        let parent = match self.look {
            Appearance::Default => return None,
            Appearance::ClearDark => "Clear (light)",
            Appearance::TintedDark => "Tinted (light)",
            _ => "Default",
        };
        let own = match self.sel {
            Some(Sel::Background) => doc.background.is_set(self.look),
            Some(Sel::Node(id)) => doc.find(id).is_none_or(|n| n.props().is_set(self.look)),
            // (nothing is picked: there is nothing to inherit)
            None => return None,
        };
        Some(if own {
            let about = layout::note(format!("Changes some settings; the rest follows {parent}."));
            layout::row(vec![about.fill(), link("Inherit all", || Act::Inherit)])
        } else {
            layout::note(format!("Follows {parent}. What you change here stays in this look."))
        })
    }

    fn document_parts<'a>(&self, doc: &IconDoc) -> Vec<Node<'a, Edit>> {
        if self.is_picture() {
            // (no icon: the shell and the theme have nothing to do with it)
            let export = act_button("image", "Export…", false, |e| e.acts.push(Act::Export));
            return vec![self.look_part(doc), tint_part(doc), layout::row(vec![export])];
        }
        [Some(self.look_part(doc)), Some(tint_part(doc)), self.links_part(doc), Some(icon_part())].into_iter().flatten().collect()
    }

    /// What the page changed in this frame, written into the document.
    pub(super) fn take_edit(&mut self, doc: &IconDoc, was: Edit, mut e: Edit) {
        let look = self.look;
        (self.live, self.live_glass, self.blob_sel) = (e.live, e.live_glass, e.blob);
        (self.spray.size, self.spray.flow, self.spray.wide) = (e.spray.size, e.spray.flow, e.spray.wide);
        if e.spray.on != was.spray.on {
            self.spray.on = e.spray.on;
            if self.drawing() {
                self.vec.set_tool(vector::Tool::Layer);
            }
        }
        if let Some(Sel::Node(id)) = self.sel {
            if e.name != was.name {
                if let Some(n) = self.doc.as_mut().and_then(|d| d.find_mut(id)) {
                    n.name = e.name.clone();
                }
                self.touch();
            }
            for act in &e.acts {
                match (act, &mut e.solid) {
                    (Act::PutInside(form), Some(s)) => {
                        s.inside.push(Solid::held(*form));
                        self.collapsed.remove(&id);
                        self.inner = Some((id, s.inside.len() - 1));
                    }
                    (Act::TakeOut, Some(s)) if e.held < s.inside.len() => {
                        s.inside.remove(e.held);
                        self.inner = None;
                    }
                    _ => {}
                }
            }
            if e.solid != was.solid {
                if let Some(s) = e.solid.clone() {
                    self.set_solid(id, s);
                }
            }
            e.paint_props(&was);
            if e.p != was.p {
                self.edit_props(id, e.p);
            }
        }
        if e.plate != was.plate {
            self.set_background(e.plate);
        }
        if e.base != was.base {
            if let Some(d) = self.doc.as_mut() {
                d.bases[index_of(look)] = e.base;
                // (two looks drawn from each other would draw neither: the other goes back to its own)
                let twin = twin_of(look);
                if e.base == Base::Look(twin) && d.bases[index_of(twin)] == Base::Look(look) {
                    d.bases[index_of(twin)] = Base::Own;
                }
            }
            self.touch();
        }
        if e.by_hand != was.by_hand {
            // starts from the colour found, so that nothing jumps
            let found = e.by_hand.then(|| {
                let mut r = Renderer::new();
                r.cpu = true;
                r.found_colour(doc)
            });
            self.set_icon_tint(found);
        }
        for act in e.acts {
            match act {
                Act::Colour(target, c, y) => self.open_picker(target, c, y),
                Act::Svg(op) => self.svg_op(op),
                Act::Centre => self.centre_picked(),
                Act::Make3d => self.extrude_picked(),
                Act::Inherit => self.inherit_all(),
                Act::Unique => self.make_unique(look),
                Act::Open(name) => self.open(&name),
                Act::AllLinks => self.links_all = !self.links_all,
                Act::Export => self.start_export(),
                Act::Crop => self.start_crop(),
                Act::Pick(id) => {
                    self.sel = Some(Sel::Node(id));
                    self.also.clear();
                    self.insp_scroll = 0.0;
                }
                Act::Original => self.reset_current(),
                Act::ResetAll => self.confirm_reset_all = true,
                Act::PutInside(_) | Act::TakeOut => {}
            }
        }
    }

    /// What is picked keeps nothing of its own in this look.
    fn inherit_all(&mut self) {
        let (look, sel) = (self.look, self.sel);
        if let Some(d) = self.doc.as_mut() {
            match sel {
                Some(Sel::Background) => d.background.clear(look),
                Some(Sel::Node(id)) => {
                    if let Some(n) = d.find_mut(id) {
                        n.props_mut().clear(look);
                    }
                }
                None => {}
            }
        }
        self.touch();
    }

    /// Where the look on the stage is drawn from: itself, the look it pairs with, or the system's tinted-by-icon.
    fn look_part<'a>(&self, doc: &IconDoc) -> Node<'a, Edit> {
        let (look, twin) = (self.look, twin_of(self.look));
        let base = doc.bases[index_of(look)];
        let mut options = vec![(Base::Own, "On its own"), (Base::Look(twin), twin.label())];
        if !look.is_tinted() {
            options.push((Base::TintedByIcon, "Tinted by icon"));
        }
        let about = match base {
            Base::Own => "This look is drawn from its own settings.".to_string(),
            Base::Look(a) => format!("Drawn as {} is: what you change in this look is kept, but not shown.", a.label()),
            Base::TintedByIcon => "Drawn as the look tinted by the icon's colour: what you change here is kept, but not shown.".to_string(),
        };
        let mut lines = vec![heading("copy", "Look source"), layout::label(format!("Draw {} from", look.label())), layout::pick(&options, |e: &mut Edit| &mut e.base), layout::note(about)];
        if base != Base::Own {
            // the look keeps what it is drawn as now, and is its own from here on
            lines.push(layout::row(vec![layout::spacer(), link("Make unique", || Act::Unique)]));
        }
        part(lines)
    }

    /// The other names the source theme has for this icon: the theme written from the document has them all, except
    /// those with a document of their own (a click opens it).
    fn links_part<'a>(&self, doc: &IconDoc) -> Option<Node<'a, Edit>> {
        const SHOWN: usize = 10;
        let links = iconrender::pack_links(SOURCE_THEME, doc.context);
        let others: Vec<String> = links.family(&doc.name).into_iter().filter(|n| *n != doc.name).map(str::to_string).collect();
        if others.is_empty() {
            return None;
        }
        let own = |n: &str| icondoc::doc_path(n).exists();
        let canon = links.canonical(&doc.name);
        let about = if canon != doc.name && own(canon) {
            format!("{canon} has its own icon, which takes the other names.")
        } else {
            format!("This icon is used for {} more names:", others.iter().filter(|n| !own(n)).count())
        };
        let mut lines = vec![heading("copy", "Papirus links"), layout::note(about)];
        let count = others.len();
        for other in others.into_iter().take(if self.links_all { count } else { SHOWN }) {
            let mut line = vec![quiet_name(other.clone())];
            if own(&other) {
                line.push(link("own icon", move || Act::Open(other.clone())));
            }
            lines.push(layout::row(line));
        }
        if count > SHOWN {
            let text = if self.links_all { "Show fewer".to_string() } else { format!("Show all {count}") };
            lines.push(layout::row(vec![layout::spacer(), link(text, || Act::AllLinks)]));
        }
        Some(part(lines))
    }
}
