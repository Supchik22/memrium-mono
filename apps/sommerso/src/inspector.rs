//! The right side: the settings of what is picked.

use super::*;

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
    let r = [f.x + 110.0, f.y - 15.0, f.cw - 110.0, 30.0];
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
    f.skip(36.0);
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

pub(super) fn percent(ui: &mut Ui<'_>, f: &mut Form, label: &str, v: &mut f32) {
    let mut x = *v * 100.0;
    f.slider(ui, label, &mut x, 0.0, 100.0, "%");
    *v = x / 100.0;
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

/// The rows of a 3D object. Returns where the colour swatch is when it was pressed.
/// The glass a new 3D object is put on with: only a soft shadow under it, as the drawn objects of the icons have.
pub(super) fn solid_glass() -> icondoc::Glass {
    icondoc::Glass { enabled: true, specular: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.5, ..icondoc::Glass::default() }
}

pub(super) fn solid_rows(ui: &mut Ui<'_>, f: &mut Form, x: f32, s: &mut Solid) -> Option<f32> {
    section_icon(ui, x, f.y - 4.0, "box", &format!("3D: {}", s.form.label()));
    f.skip(18.0);
    f.note(ui, "Drag it on the icon to turn it. Alt+drag moves it.", true);
    pick(ui, f, "Material", &mut s.material, &Material::ALL, Material::label);
    let mut open = None;
    if swatch(ui, f, "Colour", Some(s.colour)) {
        open = Some(f.y - 36.0);
    }
    f.slider(ui, "Turn", &mut s.turn, -180.0, 180.0, "°");
    f.slider(ui, "Tilt", &mut s.tilt, -90.0, 90.0, "°");
    f.slider(ui, "Roll", &mut s.roll, -180.0, 180.0, "°");
    if matches!(s.form, Shape3::Slab | Shape3::Star | Shape3::Extrude) {
        f.slider(ui, "Thickness", &mut s.depth, 0.05, 1.0, "");
    }
    if matches!(s.form, Shape3::Cube | Shape3::Cylinder | Shape3::Slab | Shape3::Extrude) {
        percent(ui, f, "Rounding", &mut s.bevel);
    }
    if s.form == Shape3::Blobs {
        let mut count = s.count as f32;
        f.slider(ui, "Blobs", &mut count, 1.0, 9.0, "");
        s.count = count.round() as u32;
        percent(ui, f, "Merge", &mut s.merge);
        if ui.icon_button([f.x, f.y - 12.0, f.cw, 28.0], "shuffle", "Another arrangement", false) {
            s.seed = s.seed.wrapping_add(1);
        }
        f.skip(40.0);
    }
    if matches!(s.material, Material::Glass | Material::Crystal) {
        f.slider(ui, "Refraction", &mut s.ior, 1.0, 2.4, "");
        percent(ui, f, "Rainbow", &mut s.dispersion);
    }
    if s.material.clear() {
        percent(ui, f, "Colour depth", &mut s.density);
    }
    if s.material == Material::Crystal {
        percent(ui, f, "Cloudiness", &mut s.haze);
    }
    percent(ui, f, "Roughness", &mut s.rough);
    f.slider(ui, "Light", &mut s.light, 0.0, 360.0, "°");
    percent(ui, f, "Coloured edge", &mut s.fringe);
    f.skip(8.0);
    open
}

/// The rows of an object held in a 3D object: what it is made of, where it is in the glass and how big. It turns with the
/// glass, so it has no turn of its own. `gone` is set when it is taken out. Returns where the colour swatch is when pressed.
pub(super) fn held_rows(ui: &mut Ui<'_>, f: &mut Form, x: f32, s: &mut Solid, gone: &mut bool) -> Option<f32> {
    section_icon(ui, x, f.y - 4.0, "box", &format!("Inside: {}", s.form.label()));
    f.skip(18.0);
    f.note(ui, "Drag it on the icon to turn it in the glass; pick the layer above to turn them all.", true);
    let mut name = s.name.clone();
    if f.text(ui, "Name", "held-name", &mut name, Some(&s.label())) {
        s.name = name;
    }
    pick(ui, f, "Material", &mut s.material, &Material::ALL, Material::label);
    let mut open = None;
    if swatch(ui, f, "Colour", Some(s.colour)) {
        open = Some(f.y - 36.0);
    }
    f.slider(ui, "Turn", &mut s.spin[0], -180.0, 180.0, "°");
    f.slider(ui, "Tilt", &mut s.spin[1], -90.0, 90.0, "°");
    f.slider(ui, "Roll", &mut s.spin[2], -180.0, 180.0, "°");
    f.slider(ui, "Move across", &mut s.at[0], -1.0, 1.0, "");
    f.slider(ui, "Move up", &mut s.at[1], -1.0, 1.0, "");
    f.slider(ui, "Move nearer", &mut s.at[2], -1.0, 1.0, "");
    f.slider(ui, "Size", &mut s.scale, 0.05, 2.0, "×");
    if matches!(s.form, Shape3::Slab | Shape3::Star | Shape3::Extrude) {
        f.slider(ui, "Thickness", &mut s.depth, 0.05, 1.0, "");
    }
    if matches!(s.form, Shape3::Cube | Shape3::Cylinder | Shape3::Slab | Shape3::Extrude) {
        percent(ui, f, "Rounding", &mut s.bevel);
    }
    if matches!(s.material, Material::Glass | Material::Crystal) {
        f.slider(ui, "Refraction", &mut s.ior, 1.0, 2.4, "");
        percent(ui, f, "Rainbow", &mut s.dispersion);
    }
    if s.material.clear() {
        percent(ui, f, "Colour depth", &mut s.density);
    }
    if s.material == Material::Crystal {
        percent(ui, f, "Cloudiness", &mut s.haze);
    }
    percent(ui, f, "Roughness", &mut s.rough);
    f.skip(4.0);
    if ui.icon_button([f.x, f.y - 12.0, f.cw, 28.0], "trash-2", "Take it out", false) {
        *gone = true;
    }
    f.skip(40.0);
    open
}

/// The Liquid Glass rows of a layer, group or plate.
pub(super) fn glass_rows(ui: &mut Ui<'_>, f: &mut Form, g: &mut Glass) {
    f.toggle(ui, "Liquid Glass", &mut g.enabled);
    if !g.enabled {
        return;
    }
    percent(ui, f, "Specular", &mut g.specular);
    // (the edge light on the outer side too, as Icon Composer's "Exterior" specular: only with some specular to show)
    if g.specular > 0.0 {
        percent(ui, f, "Exterior light", &mut g.exterior);
    }
    percent(ui, f, "Blur", &mut g.blur);
    percent(ui, f, "Refractivity", &mut g.refraction);
    percent(ui, f, "Translucency", &mut g.translucency);
    percent(ui, f, "Bevel", &mut g.bevel);
    if g.bevel > 0.0 {
        percent(ui, f, "Bevel width", &mut g.bevel_width);
    }
    percent(ui, f, "Inner shadow", &mut g.inner_shadow);
    percent(ui, f, "Glow", &mut g.glow);
    percent(ui, f, "Coloured edge", &mut g.fringe);
    pick(ui, f, "Shadow", &mut g.shadow, ShadowKind::ALL, ShadowKind::label);
    if g.shadow != ShadowKind::None {
        percent(ui, f, "Shadow strength", &mut g.shadow_amount);
    }
}

impl Composer {
    pub(super) fn draw_inspector(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        let (ink, accent) = (ui.ink, ui.accent);
        let x = area[0] + 20.0;
        let cw = area[2] - 40.0;
        let Some(doc) = self.doc.clone() else {
            ui.text(x, area[1] + 40.0, "No icon is open.", 13.0, false, ink, 0.6, Align::Left);
            return;
        };

        // which look is being edited
        let mut y = area[1] + 22.0;
        let title = match self.sel {
            Some(Sel::Background) => "Background".to_string(),
            Some(Sel::Node(id)) => doc.find(id).map(|n| n.name.clone()).unwrap_or_default(),
            None => doc.name.clone(),
        };
        let shown = fit(ui, &title, 15.0, true, cw - 120.0);
        ui.text_raw(x, y + 6.0, &shown, 15.0, true, ink, 0.95, Align::Left);
        ui.text(x + cw, y + 6.0, self.look.label(), 11.5, true, accent, 0.9, Align::Right);
        y += 34.0;
        let own = match self.sel {
            Some(Sel::Background) => doc.background.is_set(self.look),
            Some(Sel::Node(id)) => doc.find(id).is_none_or(|n| n.props().is_set(self.look)),
            None => true,
        };
        if self.look != Appearance::Default {
            let parent = match self.look {
                Appearance::ClearDark => "Clear (light)",
                Appearance::TintedDark => "Tinted (light)",
                _ => "Default",
            };
            let note = if own { format!("Changes some settings; the rest follows {parent}.") } else { format!("Follows {parent}. What you change here stays in this look.") };
            let note = fit(ui, &note, 11.5, false, cw - 100.0);
            ui.text_raw(x, y, &note, 11.5, false, ink, 0.55, Align::Left);
            if own && reset_link(ui, x + cw, y, "Inherit all") {
                let look = self.look;
                let sel = self.sel;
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
            y += 20.0;
        }

        // the settings scroll under the header
        let list = [area[0] + 1.0, y, area[2] - 1.0, area[1] + area[3] - y];
        // (what is scrolled out of the list takes no clicks: the fence)
        let page = widgets::scroll_area(ui, list, self.insp_height + 12.0, &mut self.insp_scroll).fence(ui);
        let mut f = Form::new(x, list[1] + 14.0 - page.offset, cw, 36.0);
        let start = f.y;
        let mut open: Option<(PickTarget, [f32; 3], f32)> = None;

        match self.sel {
            Some(Sel::Node(id)) if self.inner_of(id).is_some_and(|i| self.solid_of(id).is_some_and(|s| i < s.inside.len())) => {
                let i = self.inner_of(id).unwrap_or(0);
                if let Some(mut s) = self.solid_of(id) {
                    let was = s.clone();
                    let mut gone = false;
                    if let Some(at) = held_rows(ui, &mut f, x, &mut s.inside[i], &mut gone) {
                        open = Some((PickTarget::HeldColour(i), s.inside[i].colour, at));
                    }
                    if gone {
                        s.inside.remove(i);
                        self.inner = None;
                    }
                    if s != was {
                        self.set_solid(id, s);
                    }
                }
            }
            Some(Sel::Node(id)) => {
                if let Some(node) = doc.find(id) {
                    let mut name = node.name.clone();
                    if f.text(ui, "Name", "node-name", &mut name, None) {
                        if let Some(n) = self.doc.as_mut().and_then(|d| d.find_mut(id)) {
                            n.name = name;
                        }
                        self.touch();
                    }
                    let is_group = matches!(node.kind, Kind::Group(_));
                    let solid_now = self.solid_of(id);
                    if let Some(s) = &solid_now {
                        let mut s = s.clone();
                        let was = s.clone();
                        // the water on it
                        ui.row(f.x, f.y, "Water drops");
                        let clear = !s.drops.is_empty();
                        let bw = (f.cw - 110.0 - 8.0) / if clear { 2.0 } else { 1.0 } + if clear { 0.0 } else { 8.0 };
                        if ui.icon_button([f.x + 110.0, f.y - 14.0, bw, 28.0], "droplets", "Spray", self.spray.on) {
                            self.spray.on = !self.spray.on;
                            if self.drawing() {
                                self.vec.set_tool(vector::Tool::Layer);
                            }
                        }
                        if clear && ui.icon_button([f.x + 118.0 + bw, f.y - 14.0, bw, 28.0], "eraser", "Dry", false) {
                            s.drops.clear();
                        }
                        f.skip(40.0);
                        if self.spray.on {
                            percent(ui, &mut f, "Drop size", &mut self.spray.size);
                            percent(ui, &mut f, "Flow", &mut self.spray.flow);
                            let mut wide = self.spray.wide * 100.0;
                            f.slider(ui, "Spray width", &mut wide, 3.0, 60.0, "%");
                            self.spray.wide = wide / 100.0;
                        }
                        if let Some(at) = solid_rows(ui, &mut f, x, &mut s) {
                            open = Some((PickTarget::SolidColour, s.colour, at));
                        }
                        // something to hold inside it (seen through it when it is clear glass), listed under the layer
                        ui.row(f.x, f.y, "Put inside");
                        let bw = (f.cw - 110.0 - 8.0) / 3.0;
                        for (k, (glyph, form)) in [("circle", Shape3::Sphere), ("square", Shape3::Cube), ("cylinder", Shape3::Cylinder)].into_iter().enumerate() {
                            if ui.icon_button([f.x + 110.0 + k as f32 * (bw + 4.0), f.y - 14.0, bw, 28.0], glyph, "", false) {
                                s.inside.push(Solid::held(form));
                                self.collapsed.remove(&id);
                                self.inner = Some((id, s.inside.len() - 1));
                            }
                        }
                        f.skip(40.0);
                        if s != was {
                            self.set_solid(id, s);
                        }
                    }
                    let before = iconrender::effective_props(node, self.look);
                    let mut p = before;

                    section_icon(ui, x, f.y - 4.0, "palette", "Color");
                    f.skip(18.0);
                    if !is_group && solid_now.is_none() {
                        // the layer's own colours, one colour, or a gradient
                        let mut mode = if p.gradient.is_some() { 2 } else if p.fill.is_some() { 1 } else { 0 };
                        ui.row(f.x, f.y, "Paint");
                        if ui.segmented([f.x + 110.0, f.y - 15.0, f.cw - 110.0, 30.0], &["Original", "Solid", "Gradient"], &mut mode) {
                            match mode {
                                0 => {
                                    p.fill = None;
                                    p.gradient = None;
                                }
                                1 => {
                                    p.gradient = None;
                                    p.fill = Some(p.fill.unwrap_or([0.5; 3]));
                                }
                                _ => p.gradient = Some(Gradient { a: p.fill.unwrap_or(Gradient::default().a), ..Gradient::default() }),
                            }
                        }
                        f.skip(36.0);
                        match p.gradient {
                            Some(mut g) => {
                                let mut kind = if g.blobs.count > 0 { 2 } else { usize::from(g.radial) };
                                ui.row(f.x, f.y, "Type");
                                if ui.segmented([f.x + 110.0, f.y - 15.0, f.cw - 110.0, 30.0], &["Linear", "Radial", "Blobs"], &mut kind) {
                                    g.radial = kind == 1;
                                    if kind == 2 {
                                        if g.blobs.count == 0 {
                                            g.blobs = Blobs::starter(g.a, g.b);
                                        }
                                        self.blob_sel = 0;
                                    } else {
                                        g.blobs.count = 0;
                                    }
                                }
                                f.skip(36.0);
                                if swatch(ui, &mut f, if kind == 2 { "Base" } else { "From" }, Some(g.a)) {
                                    open = Some((PickTarget::GradFrom, g.a, f.y - 36.0));
                                }
                                if kind == 2 {
                                    let (_, ask) = blob_rows(ui, &mut f, &mut g.blobs, &mut self.blob_sel);
                                    if let Some((i, c, y)) = ask {
                                        open = Some((PickTarget::GradBlob(i), c, y));
                                    }
                                    // a gradient without blobs would turn back into a plain one: keep one
                                    if g.blobs.count == 0 {
                                        g.blobs.add();
                                    }
                                } else {
                                    if swatch(ui, &mut f, "To", Some(g.b)) {
                                        open = Some((PickTarget::GradTo, g.b, f.y - 36.0));
                                    }
                                    if kind == 0 {
                                        f.slider(ui, "Angle", &mut g.angle, 0.0, 360.0, "°");
                                    }
                                }
                                p.gradient = Some(g);
                            }
                            None if p.fill.is_some() => {
                                if swatch(ui, &mut f, "Fill", p.fill) {
                                    open = Some((PickTarget::LayerFill, p.fill.unwrap_or([0.5; 3]), f.y - 36.0));
                                }
                            }
                            None => {}
                        }
                    }
                    percent(ui, &mut f, "Opacity", &mut p.opacity);
                    let step = f.stepper(ui, "Blend mode", p.blend.label());
                    if step != 0 {
                        let at = Blend::ALL.iter().position(|b| *b == p.blend).unwrap_or(0) as i32;
                        p.blend = Blend::ALL[(at + step).rem_euclid(Blend::ALL.len() as i32) as usize];
                    }

                    // (a 3D object has the same glass as a flat layer: its shadow, rim and the rest)
                    {
                        f.skip(8.0);
                        section_icon(ui, x, f.y - 4.0, "sparkles", "Liquid Glass");
                        f.skip(18.0);
                        if is_group {
                            pick(ui, &mut f, "Mode", &mut p.glass_mode, GlassMode::ALL, GlassMode::label);
                        }
                        if is_group && p.glass_mode == GlassMode::Individual {
                            f.note(ui, "Each layer in the group has its own glass.", true);
                        } else {
                            glass_rows(ui, &mut f, &mut p.glass);
                        }
                    }

                    f.skip(8.0);
                    section_icon(ui, x, f.y - 4.0, "sliders-horizontal", "Composition");
                    f.skip(18.0);
                    f.toggle(ui, "Visible", &mut p.visible);
                    f.slider(ui, "Move across", &mut p.offset[0], -0.5, 0.5, "");
                    f.slider(ui, "Move down", &mut p.offset[1], -0.5, 0.5, "");
                    f.slider(ui, "Scale", &mut p.scale, 0.2, 2.0, "×");
                    if p != before {
                        self.edit_props(id, p);
                    }
                    // flip, turn and centre the drawing
                    let bw = (f.cw - 3.0 * 4.0) / 4.0;
                    let mut op = None;
                    let mut centre = false;
                    for (i, (glyph, o)) in [("flip-horizontal", Some(SvgOp::FlipH)), ("flip-vertical", Some(SvgOp::FlipV)), ("rotate-cw", Some(SvgOp::RotateCw)), ("crosshair", None)].iter().enumerate() {
                        if ui.icon_button([f.x + i as f32 * (bw + 4.0), f.y - 12.0, bw, 28.0], glyph, "", false) {
                            op = *o;
                            centre = o.is_none();
                        }
                    }
                    f.skip(40.0);
                    if let Some(o) = op {
                        self.svg_op(o);
                    }
                    if !is_group && solid_now.is_none() && ui.icon_button([f.x, f.y - 12.0, f.cw, 28.0], "box", "Make 3D", false) {
                        self.extrude_picked();
                    }
                    if !is_group && solid_now.is_none() {
                        f.skip(40.0);
                    }
                    if centre {
                        self.centre_picked();
                    }
                }
            }
            Some(Sel::Background) => {
                let before = iconrender::background_for(&doc, self.look);
                let mut b = before;
                section_icon(ui, x, f.y - 4.0, "square-round-corner", "Plate");
                f.skip(18.0);
                f.note(ui, "The plate shape is set for all icons in the glass panel.", false);
                pick(ui, &mut f, "Fill", &mut b.fill, FillKind::ALL, FillKind::label);
                if matches!(b.fill, FillKind::Solid | FillKind::Gradient | FillKind::Auto) {
                    if swatch(ui, &mut f, if matches!(b.fill, FillKind::Solid | FillKind::Auto) { "Colour" } else { "Top" }, Some(b.top)) {
                        open = Some((PickTarget::BgTop, b.top, f.y - 36.0));
                    }
                    if b.fill == FillKind::Gradient && swatch(ui, &mut f, "Bottom", Some(b.bottom)) {
                        open = Some((PickTarget::BgBottom, b.bottom, f.y - 36.0));
                    }
                }
                f.skip(8.0);
                section_icon(ui, x, f.y - 4.0, "sparkles", "Liquid Glass");
                f.skip(18.0);
                glass_rows(ui, &mut f, &mut b.glass);
                if b != before {
                    self.set_background(b);
                }
                self.document_rows(ui, &mut f, x, &mut open);
            }
            None => {
                f.note(ui, "Click a layer on the icon or in the list.", false);
                f.note(ui, "Click the plate to change its shape and colour.", false);
                self.document_rows(ui, &mut f, x, &mut open);
            }
        }
        self.insp_height = f.y - start + 40.0;
        page.end(ui);
        if let Some((target, c, ay)) = open {
            self.open_picker(target, c, ay);
        }
    }

    /// Settings of the whole icon: the empty border, the colour of the tinted looks.
    /// The other names the source theme has for this icon: the theme written from the document has them all, except
    /// those with a document of their own (a click opens it).
    pub(super) fn link_rows(&mut self, ui: &mut Ui<'_>, f: &mut Form, x: f32) {
        const SHOWN: usize = 10;
        let Some((name, context)) = self.doc.as_ref().map(|d| (d.name.clone(), d.context)) else { return };
        let links = iconrender::pack_links(SOURCE_THEME, context);
        let others: Vec<String> = links.family(&name).into_iter().filter(|n| *n != name).map(str::to_string).collect();
        if others.is_empty() {
            return;
        }
        section_icon(ui, x, f.y - 4.0, "copy", "Papirus links");
        f.skip(18.0);
        let canon = links.canonical(&name);
        let theirs = canon != name && icondoc::doc_path(canon).exists();
        let count = others.iter().filter(|n| !icondoc::doc_path(n).exists()).count();
        let note = if theirs { format!("{canon} has its own icon, which takes the other names.") } else { format!("This icon is used for {count} more names:") };
        f.note(ui, &note, false);
        let mut open = None;
        let shown = if self.links_all { others.len() } else { others.len().min(SHOWN) };
        for other in &others[..shown] {
            let own = icondoc::doc_path(other).exists();
            let label = fit(ui, other, 12.0, false, f.cw - 90.0);
            ui.text_raw(f.x + 8.0, f.y, &label, 12.0, false, ui.ink, 0.75, Align::Left);
            if own && reset_link(ui, f.x + f.cw, f.y + 4.0, "own icon") {
                open = Some(other.clone());
            }
            f.skip(19.0);
        }
        if others.len() > SHOWN {
            let label = if self.links_all { "Show fewer".to_string() } else { format!("Show all {}", others.len()) };
            if reset_link(ui, f.x + f.cw, f.y + 4.0, &label) {
                self.links_all = !self.links_all;
            }
            f.skip(22.0);
        }
        f.skip(8.0);
        if let Some(other) = open {
            self.open(&other);
        }
    }

    pub(super) fn document_rows(&mut self, ui: &mut Ui<'_>, f: &mut Form, x: f32, open: &mut Option<(PickTarget, [f32; 3], f32)>) {
        f.skip(8.0);
        if let Some(doc) = self.doc.clone() {
            // where the look on the stage is drawn from: itself, the look it pairs with, or the system's tinted-by-icon
            section_icon(ui, x, f.y - 4.0, "copy", "Look source");
            f.skip(18.0);
            let look = self.look;
            let twin = match look {
                Appearance::Default => Appearance::Dark,
                Appearance::Dark => Appearance::Default,
                Appearance::ClearLight => Appearance::ClearDark,
                Appearance::ClearDark => Appearance::ClearLight,
                Appearance::TintedLight => Appearance::TintedDark,
                Appearance::TintedDark => Appearance::TintedLight,
            };
            let mut options = vec![Base::Own, Base::Look(twin)];
            let mut names = vec![format!("{} on its own", look.label()), format!("Same as {}", twin.label())];
            if !look.is_tinted() {
                options.push(Base::TintedByIcon);
                names.push("Tinted by icon".to_string());
            }
            let at_look = Appearance::ALL.iter().position(|a| *a == look).unwrap_or(0);
            let mut at = options.iter().position(|b| *b == doc.bases[at_look]).unwrap_or(0);
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            ui.row(f.x, f.y, "Draw from");
            if ui.segmented([f.x + 110.0, f.y - 15.0, f.cw - 110.0, 30.0], &names, &mut at) {
                let base = options[at];
                if let Some(d) = self.doc.as_mut() {
                    d.bases[at_look] = base;
                    // (two looks drawn from each other would draw neither: the other goes back to its own)
                    let at_twin = Appearance::ALL.iter().position(|a| *a == twin).unwrap_or(0);
                    if base == Base::Look(twin) && d.bases[at_twin] == Base::Look(look) {
                        d.bases[at_twin] = Base::Own;
                    }
                }
                self.touch();
            }
            f.skip(36.0);
            let note = match doc.bases[at_look] {
                Base::Own => "This look is drawn from its own settings.".to_string(),
                Base::Look(a) => format!("Drawn as {} is: what you change in this look is kept, but not shown.", a.label()),
                Base::TintedByIcon => "Drawn as the look tinted by the icon's colour: what you change here is kept, but not shown.".to_string(),
            };
            f.note(ui, &note, false);
            if doc.bases[at_look] != Base::Own {
                // the look keeps what it is drawn as now, and is its own from here on
                if reset_link(ui, f.x + f.cw, f.y + 4.0, "Make unique") {
                    self.make_unique(look);
                }
                f.skip(22.0);
            }
            f.skip(8.0);
            section_icon(ui, x, f.y - 4.0, "pipette", "Tinted by icon");
            f.skip(18.0);
            let mut manual = doc.icon_tint.is_some();
            f.toggle(ui, "Choose the colour myself", &mut manual);
            if manual != doc.icon_tint.is_some() {
                if manual {
                    // starts from the colour found, so that nothing jumps
                    let mut r = Renderer::new();
                    r.cpu = true;
                    let c = r.found_colour(&doc);
                    self.set_icon_tint(Some(c));
                } else {
                    self.set_icon_tint(None);
                }
            }
            if let Some(c) = self.doc.as_ref().and_then(|d| d.icon_tint) {
                if swatch(ui, f, "Colour", Some(c)) {
                    *open = Some((PickTarget::IconTint, c, f.y - 36.0));
                }
            } else {
                f.note(ui, "The colour comes from the colours of the layers.", false);
            }
            f.skip(8.0);
        }
        self.link_rows(ui, f, x);
        section_icon(ui, x, f.y - 4.0, "image", "Icon");
        f.skip(18.0);
        f.toggle(ui, "Live in the shell", &mut self.live);
        f.toggle(ui, "Glass changes too (all icons)", &mut self.live_glass);
        let w = (f.cw - 8.0) / 2.0;
        let fx = f.x;
        let row = |i: usize, y: f32| [fx + i as f32 * (w + 8.0), y - 12.0, w, 28.0];
        if ui.icon_button(row(0, f.y), "file-image", "Export…", false) {
            self.exporting = true;
        }
        if ui.icon_button(row(1, f.y), "rotate-ccw", "Back to original", false) {
            self.reset_current();
        }
        f.skip(38.0);
        let all = row(0, f.y);
        let all = [all[0], all[1], f.cw, all[3]];
        if ui.icon_button(all, "trash-2", "Reset all icons…", false) {
            self.confirm_reset_all = true;
        }
        f.skip(38.0);
    }
}
