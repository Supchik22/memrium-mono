//! The vector editor (`vector`) in the window: a drawing layer opened in it, and what it changes written back.

use super::*;

impl Composer {
    /// A drawing tool is picked (the layer tool is the way the icon was always edited).
    pub(super) fn drawing(&self) -> bool {
        self.vec.tool != vector::Tool::Layer
    }

    /// Pick the shape tool: the editor then opens the selected layer, or makes a drawing.
    pub(super) fn start_drawing(&mut self, tool: vector::Tool) {
        self.cdrag = None;
        self.vec.set_tool(tool);
        self.vec_sync();
    }

    /// A layer that holds a drawing, made at the top of the icon (a new icon when none is open).
    pub(super) fn new_drawing(&mut self) {
        let doc = self.doc.get_or_insert_with(|| IconDoc::new("new-icon"));
        let id = doc.fresh_id();
        let svg = vector::Drawing::default().to_svg();
        let count = doc.nodes.len() + 1;
        doc.nodes.push(icondoc::Node { id, name: format!("Drawing {count}"), kind: Kind::Layer(icondoc::Layer { svg: svg.into(), props: icondoc::Variants::new(Props::default()) }) });
        self.sel = Some(Sel::Node(id));
        self.also.clear();
        self.touch();
        self.sent = None;
    }

    /// Keep the editor on the layer that is selected, and on the SVG the layer holds (Undo changes it behind our back).
    pub(super) fn vec_sync(&mut self) {
        let layer_svg = |d: &IconDoc, id: u32| match d.find(id).map(|n| &n.kind) {
            Some(Kind::Layer(l)) => Some(l.svg.clone()),
            _ => None,
        };
        let picked = match (self.sel, self.doc.as_ref()) {
            (Some(Sel::Node(id)), Some(d)) => layer_svg(d, id).map(|s| (id, s)),
            _ => None,
        };
        // (a photo is no drawing: what is drawn over one is a layer of its own, and one picked meanwhile ends the drawing)
        if picked.as_ref().is_some_and(|(_, svg)| !Solid::is(svg) && svg.contains("<image")) {
            self.vec_layer = None;
            if self.inking {
                self.vec.set_tool(vector::Tool::Layer);
                return;
            }
            self.new_drawing();
            return self.vec_sync();
        }
        match picked {
            Some((id, svg)) if self.vec_layer != Some(id) => {
                self.vec.open(&svg);
                self.vec_layer = Some(id);
            }
            Some((_, svg)) => {
                if !self.vec.is_current(&svg) {
                    self.vec.load(&svg);
                }
            }
            // the background or a group was picked: that is edited as a whole, with the layer tool
            None if self.vec_layer.is_some() && self.sel.is_some() => {
                self.vec.set_tool(vector::Tool::Layer);
                self.vec_layer = None;
            }
            None => {
                self.vec_layer = None;
                self.new_drawing();
                if let (Some(Sel::Node(id)), Some(d)) = (self.sel, self.doc.as_ref()) {
                    if let Some(svg) = layer_svg(d, id) {
                        self.vec.open(&svg);
                        self.vec_layer = Some(id);
                    }
                }
            }
        }
    }

    /// Write the drawing into its layer when it changed.
    pub(super) fn vec_flush(&mut self) {
        if !self.vec.dirty {
            return;
        }
        let svg = self.vec.commit();
        if let (Some(id), Some(d)) = (self.vec_layer, self.doc.as_mut()) {
            if let Some(Kind::Layer(l)) = d.find_mut(id).map(|n| &mut n.kind) {
                l.svg = svg.into();
                self.touch();
            }
        }
    }

    /// What the editor wants of the system clipboard: copy its SVG, or ask for the text to paste.
    pub(super) fn vec_clipboard(&mut self, host: &mut Host) {
        if let Some(t) = self.vec.want_copy.take() {
            host.copy = Some(t);
        }
        if std::mem::take(&mut self.vec.want_paste) {
            host.paste = true;
        }
    }

    /// The context menu of the canvas, drawn over everything while it is open.
    pub(super) fn draw_vec_menu(&mut self, ui: &mut Ui<'_>, held: popmenu::Held, size: [f32; 2], host: &mut Host) {
        let Some(menu) = self.vec_menu.as_mut() else { return held.restore(ui) };
        let out = menu.draw(ui, held, size);
        host.redraw = true;
        if out != popmenu::Outcome::Open {
            self.vec_menu = None;
        }
        if let popmenu::Outcome::Chosen(id) = out {
            self.vec.menu_action(id);
            self.vec_clipboard(host);
            self.vec_flush();
        }
    }

    pub(super) fn draw_vec_inspector(&mut self, ui: &mut Ui<'_>, area: [f32; 4]) {
        if let Some((t, c, y)) = self.vec.panel(ui, area) {
            self.open_picker(PickTarget::Vec(t), c, y);
        }
        self.vec_flush();
    }

    /// The vector editor over the icon on the stage: the canvas is the layer's own square as it is drawn on the icon.
    pub(super) fn vec_stage(&mut self, ui: &mut Ui<'_>, stage: [f32; 4], rect: [f32; 4]) {
        self.vec_sync();
        if !self.drawing() {
            return;
        }
        let Some(id) = self.vec_layer else { return };
        let Some((s, o, _)) = self.doc.as_ref().and_then(|d| Renderer::placement(d, self.look, id)) else { return };
        let centre = [rect[0] + rect[2] / 2.0 + o[0] * rect[2], rect[1] + rect[3] / 2.0 + o[1] * rect[3]];
        let side = rect[2] * s;
        // a little room round the icon, to start a shape beside it and to grab handles that lie outside
        let pad = 44.0;
        let canvas = self.canvas();
        let seen = canvas.within(rect);
        self.vec.page = (canvas != Canvas::WHOLE).then_some((seen, rect[2] / canvas.side()));
        let (x0, y0) = ((seen[0] - pad).max(stage[0]), (seen[1] - pad).max(stage[1]));
        let (x1, y1) = ((seen[0] + seen[2] + pad).min(stage[0] + stage[2]), (seen[1] + seen[3] + pad).min(stage[1] + stage[3]));
        let area = [x0, y0, x1 - x0, y1 - y0];
        let (m, c) = (ui.mouse, ui.click);
        if !inside(m, area) {
            ui.click = false;
        }
        ui.push_clip(area);
        if let Some(pic) = &self.stencil {
            ui.picture([centre[0] - side / 2.0, centre[1] - side / 2.0, side, side], pic, [0.0, 0.0, 256.0, 256.0], 0.45);
        }
        self.vec.frame(ui, area, self.px_scale.max(1.0), centre, side);
        ui.pop_clip();
        ui.mouse = m;
        ui.click = c;
        self.vec_flush();
    }
}
