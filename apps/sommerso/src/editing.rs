//! What is changed in a document: what is picked, its settings, undo, layers moved and joined, 3D objects.

use super::*;

/// The ids of `nodes` and what is in them, as the list shows them: the front first.
pub(super) fn front_to_back(nodes: &[icondoc::Node], out: &mut Vec<u32>) {
    for n in nodes.iter().rev() {
        out.push(n.id);
        front_to_back(n.children(), out);
    }
}

impl Composer {
    /// Every picked layer: the main one first, then the others.
    pub(super) fn picked(&self) -> Vec<u32> {
        let mut v = Vec::new();
        if let Some(Sel::Node(id)) = self.sel {
            v.push(id);
        }
        v.extend(self.also.iter().copied());
        v
    }

    pub(super) fn prune_picked(&mut self) {
        if let Some(d) = &self.doc {
            self.also.retain(|id| d.find(*id).is_some());
        }
    }

    /// Pick layer `id`: plainly, or added to / taken out of the picked ones with Ctrl or Shift. `order` is the list as it is
    /// shown, for Shift to take the stretch up to `id`.
    pub(super) fn pick(&mut self, id: u32, mods: KeyMods, order: &[u32]) {
        self.inner = None;
        let main = match self.sel {
            Some(Sel::Node(m)) => Some(m),
            _ => None,
        };
        match main {
            Some(m) if mods.shift && m != id => {
                let (a, b) = (order.iter().position(|&x| x == m), order.iter().position(|&x| x == id));
                if let (Some(a), Some(b)) = (a, b) {
                    self.also = order[a.min(b)..=a.max(b)].iter().copied().filter(|&x| x != m).collect();
                }
            }
            Some(m) if mods.ctrl && m != id => {
                if let Some(i) = self.also.iter().position(|&x| x == id) {
                    self.also.remove(i);
                } else {
                    self.also.push(id);
                }
            }
            Some(m) if mods.ctrl && m == id => {
                // the main one is taken out: another picked layer takes over
                if self.also.is_empty() {
                    self.sel = None;
                } else {
                    self.sel = Some(Sel::Node(self.also.remove(0)));
                }
            }
            _ => {
                self.also.clear();
                self.sel = Some(Sel::Node(id));
            }
        }
    }

    pub(super) fn props_of(&self, id: u32) -> Option<Props> {
        self.doc.as_ref()?.find(id).map(|n| iconrender::effective_props(n, self.look))
    }

    /// Change the settings of node `id` in the look being edited.
    pub(super) fn set_props(&mut self, id: u32, p: Props) {
        let look = self.look;
        let mut before = None;
        if let Some(n) = self.doc.as_mut().and_then(|d| d.find_mut(id)) {
            let was = iconrender::effective_props(n, look);
            if was != p {
                iconrender::set_node_props(n, look, p);
                before = Some(was);
            }
        }
        let Some(before) = before else { return };
        let outline = self.outline.take();
        self.touch();
        // (another light leaves every shape as it was: the outline of a big photo takes longer than the photo itself)
        if (Props { adjust: p.adjust, ..before }) == p {
            let last = self.version - 1;
            self.outline = outline.filter(|o| o.1 == last).map(|o| (o.0, self.version, o.2, o.3, o.4));
            if let Some(b) = self.boxed.as_mut().filter(|b| b.0 .1 == last) {
                b.0 .1 = self.version;
            }
        }
    }

    /// An edit of what the inspector shows (the settings of `id`): what changed in it is made in every picked layer too.
    pub(super) fn edit_props(&mut self, id: u32, p: Props) {
        let Some(before) = self.props_of(id) else { return };
        let patch = Props::diff(&before, &p);
        let mut ids = self.picked();
        if !ids.contains(&id) {
            ids.push(id);
        }
        for other in ids {
            if other == id {
                self.set_props(id, p);
            } else if let Some(q) = self.props_of(other) {
                self.set_props(other, q.apply(&patch));
            }
        }
    }

    pub(super) fn set_background(&mut self, b: Background) {
        let look = self.look;
        let mut changed = false;
        if let Some(d) = self.doc.as_mut() {
            if iconrender::background_for(d, look) != b {
                iconrender::set_background(d, look, b);
                changed = true;
            }
        }
        if changed {
            self.touch();
        }
    }

    /// Look `look` stops being drawn from another look and keeps what that look draws, as its own settings: the plate, the
    /// glass and the placement of every layer. (What the clear and tinted looks do to the colours of the layers is not a
    /// setting: taking one of those, the layers keep their own colours.)
    pub(super) fn make_unique(&mut self, look: Appearance) {
        let Some(mut doc) = self.doc.clone() else { return };
        let (from, by_icon) = doc.source(look);
        let mut r = Renderer::new();
        r.tune = self.tune;
        r.cpu = true;
        if by_icon {
            r.tint_override = Some(r.icon_colour(&doc));
        }
        let (bg, props) = r.drawn_settings(&doc, from);
        // (every field is kept, so that the look is not moved by what changes in the others any more)
        doc.background.pin(look, bg);
        for (id, p) in props {
            if let Some(n) = doc.find_mut(id) {
                n.props_mut().pin(look, p);
            }
        }
        let at = Appearance::ALL.iter().position(|a| *a == look).unwrap_or(0);
        doc.bases[at] = Base::Own;
        self.doc = Some(doc);
        self.touch();
    }

    /// The colour of the "tinted by icon" look: by hand, or None to find it from the layers again.
    pub(super) fn set_icon_tint(&mut self, c: Option<[f32; 3]>) {
        let mut changed = false;
        if let Some(d) = self.doc.as_mut() {
            if d.icon_tint != c {
                d.icon_tint = c;
                changed = true;
            }
        }
        if changed {
            // (the look is shown on the stage as soon as its colour is chosen)
            self.look = Appearance::TintedLight;
            self.by_icon = true;
            self.touch();
        }
    }

    pub(super) fn undo_step(&mut self) {
        if let Some(prev) = self.undo.pop() {
            if let Some(now) = self.doc.take() {
                self.redo.push(now);
            }
            self.doc = Some(prev);
            self.after_history();
        }
    }

    pub(super) fn redo_step(&mut self) {
        if let Some(next) = self.redo.pop() {
            if let Some(now) = self.doc.take() {
                self.undo.push(now);
            }
            self.doc = Some(next);
            self.after_history();
        }
    }

    pub(super) fn after_history(&mut self) {
        // the selected layer may be gone
        if let (Some(Sel::Node(id)), Some(d)) = (self.sel, &self.doc) {
            if d.find(id).is_none() {
                self.sel = None;
            }
        }
        self.prune_picked();
        self.touch();
    }

    /// Rows of the layer list, front to back.
    pub(super) fn rows_of(&self) -> Vec<Row> {
        fn walk(nodes: &[icondoc::Node], depth: usize, look: Appearance, collapsed: &HashSet<u32>, out: &mut Vec<Row>) {
            for n in nodes.iter().rev() {
                let group = matches!(n.kind, Kind::Group(_));
                let open = !collapsed.contains(&n.id);
                // (what a 3D object holds is listed under it)
                let held = match &n.kind {
                    Kind::Layer(l) if Solid::is(&l.svg) => Solid::from_svg(&l.svg).map(|s| s.inside.iter().map(Solid::label).collect()).unwrap_or_default(),
                    _ => Vec::new(),
                };
                let shown = iconrender::effective_props(n, look).visible;
                out.push(Row { id: n.id, depth, name: n.name.clone(), group, open, shown, holds: !held.is_empty(), inner: None });
                if group && open {
                    walk(n.children(), depth + 1, look, collapsed, out);
                }
                if open {
                    for (i, name) in held.into_iter().enumerate() {
                        out.push(Row { id: n.id, depth: depth + 1, name, group: false, open: false, shown, holds: false, inner: Some(i) });
                    }
                }
            }
        }
        let mut out = Vec::new();
        if let Some(d) = &self.doc {
            walk(&d.nodes, 0, self.look, &self.collapsed, &mut out);
        }
        out
    }

    pub(super) fn layer_action(&mut self, ids: &[u32], action: usize) {
        let mut new_sel = Vec::new();
        let mut deselect = false;
        let Some(d) = self.doc.as_mut() else { return };
        let mut ok = false;
        match action {
            // each one steps, the front ones first when going forward and the back ones first when going back
            0 | 1 => {
                let up = action == 0;
                let mut order = Vec::new();
                front_to_back(&d.nodes, &mut order);
                order.retain(|id| ids.contains(id));
                if !up {
                    order.reverse();
                }
                for id in order {
                    ok |= d.shift(id, up);
                }
            }
            2 => {
                // the one at the back is grouped and the others go into that group, from the back to the front, so that they
                // keep the order they had (the order of the selection says nothing about it)
                let mut order = Vec::new();
                front_to_back(&d.nodes, &mut order);
                order.retain(|id| ids.contains(id));
                order.reverse();
                if let Some(&back) = order.first() {
                    if let Some(g) = d.group(back) {
                        for &id in &order[1..] {
                            d.move_node(id, Drop::Into(g));
                        }
                        new_sel.push(g);
                        ok = true;
                    }
                }
            }
            3 => {
                for &id in ids {
                    ok |= d.ungroup(id);
                }
            }
            4 => {
                for &id in ids {
                    ok |= d.remove(id).is_some();
                }
                deselect = ok;
            }
            5 => {
                for &id in ids {
                    if let Some(copy) = d.duplicate(id) {
                        new_sel.push(copy);
                        ok = true;
                    }
                }
            }
            _ => {}
        }
        if !new_sel.is_empty() {
            self.sel = Some(Sel::Node(new_sel[0]));
            self.also = new_sel[1..].to_vec();
        }
        if deselect {
            self.sel = None;
            self.also.clear();
        }
        if ok {
            self.prune_picked();
            self.touch();
        }
    }

    /// Flip or turn the drawing of the picked layers (all the layers of a picked group).
    pub(super) fn svg_op(&mut self, op: SvgOp) {
        let ids = self.picked();
        let Some(d) = self.doc.as_mut() else { return };
        fn layers(node: &icondoc::Node, out: &mut Vec<u32>) {
            match &node.kind {
                Kind::Layer(_) => out.push(node.id),
                Kind::Group(g) => g.children.iter().for_each(|c| layers(c, out)),
            }
        }
        let mut all = Vec::new();
        for id in ids {
            if let Some(n) = d.find(id) {
                layers(n, &mut all);
            }
        }
        let mut changed = false;
        for id in all {
            if let Some(Kind::Layer(l)) = d.find_mut(id).map(|n| &mut n.kind) {
                if let Some(t) = iconrender::transform_svg(&l.svg, op) {
                    l.svg = t.into();
                    changed = true;
                }
            }
        }
        if changed {
            self.touch();
        }
    }

    /// The 3D object layer `id` holds, if it is one.
    /// Which held object of layer `id` is picked, if one is.
    pub(super) fn inner_of(&self, id: u32) -> Option<usize> {
        self.inner.filter(|(l, _)| self.sel == Some(Sel::Node(*l)) && *l == id).map(|(_, i)| i)
    }

    pub(super) fn solid_of(&self, id: u32) -> Option<Solid> {
        match &self.doc.as_ref()?.find(id)?.kind {
            Kind::Layer(l) => Solid::from_svg(&l.svg),
            Kind::Group(_) => None,
        }
    }

    /// Change the 3D object of layer `id`. It is drawn roughly until the pointer is up.
    pub(super) fn set_solid(&mut self, id: u32, s: Solid) {
        if let Some(Kind::Layer(l)) = self.doc.as_mut().and_then(|d| d.find_mut(id)).map(|n| &mut n.kind) {
            l.svg = s.to_svg().into();
            self.drafting = true;
            self.touch();
        }
    }

    /// A new layer on top that is a 3D object, picked.
    pub(super) fn add_solid(&mut self, name: &str, s: Solid) {
        let Some(d) = self.doc.as_mut() else { return };
        let before = d.clone();
        let id = d.next_id;
        d.next_id += 1;
        let props = Props { scale: 0.85, glass: solid_glass(), ..Props::default() };
        d.nodes.push(icondoc::Node { id, name: name.to_string(), kind: Kind::Layer(icondoc::Layer { svg: s.to_svg().into(), props: icondoc::Variants::new(props) }) });
        self.undo.push(before);
        self.redo.clear();
        self.pending = None;
        self.sel = Some(Sel::Node(id));
        self.also.clear();
        self.touch();
    }

    /// Each picked flat layer becomes a 3D object: its outlines given thickness, in its colour, where it was.
    pub(super) fn extrude_picked(&mut self) {
        let ids = self.picked();
        let Some(d) = self.doc.as_mut() else { return };
        let before = d.clone();
        let mut changed = false;
        for id in ids {
            let Some(node) = d.find_mut(id) else { continue };
            let Kind::Layer(l) = &node.kind else { continue };
            if Solid::is(&l.svg) {
                continue;
            }
            let Some((rings, centre, wide)) = solid::outlines(&l.svg) else { continue };
            let p = node.props().default;
            let colour = p.fill.or(p.gradient.map(|g| g.a)).unwrap_or_else(|| average_colour(&l.svg));
            let s = Solid { rings, colour, ..Solid::of(Shape3::Extrude) };
            // the same place and size as the flat drawing had (the object fills 0.77 of its layer)
            let props = Props { scale: p.scale * wide / 0.77, offset: [p.offset[0] + centre[0] * p.scale, p.offset[1] + centre[1] * p.scale], fill: None, gradient: None, glass: solid_glass(), ..p };
            node.kind = Kind::Layer(icondoc::Layer { svg: s.to_svg().into(), props: icondoc::Variants::new(props) });
            changed = true;
        }
        if changed {
            self.undo.push(before);
            self.redo.clear();
            self.pending = None;
            self.touch();
        } else {
            self.note = "Pick a flat layer with a closed shape to make it 3D.".to_string();
        }
    }

    /// Ask for a model file in the desktop's file dialog and read it on a thread of its own.
    pub(super) fn import_model(&mut self) {
        let (tx, rx) = channel();
        self.model_rx = Some(rx);
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let files = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("memrium_files"))).filter(|p| p.exists()).unwrap_or_else(|| "memrium_files".into());
            let filter = "3D models\x1fg:*.obj\x1fg:*.stl\x1fg:*.glb\x1fg:*.gltf\x1fg:*.OBJ\x1fg:*.STL\x1fg:*.GLB";
            let out = std::process::Command::new(files).args(["--choose", "open", "--title", "Import a 3D model", "--filter", filter]).stdin(std::process::Stdio::null()).output();
            let answer = match out {
                Err(e) => Err(format!("The file dialog did not open: {e}")),
                Ok(o) => {
                    let text = String::from_utf8_lossy(&o.stdout).to_string();
                    let path = text.lines().rev().find(|l| l.starts_with('{')).and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok()).and_then(|j| j["paths"][0].as_str().map(std::path::PathBuf::from));
                    match path {
                        None => Err(String::new()),
                        Some(p) => solid::import(&p).map_err(String::from).map(|(points, faces)| {
                            let name = p.file_stem().map_or("Model".to_string(), |n| n.to_string_lossy().to_string());
                            (name, Solid { form: Shape3::Model, material: Material::Plastic, colour: [0.86, 0.88, 0.92], points, faces, turn: 30.0, tilt: 20.0, ..Solid::default() })
                        }),
                    }
                }
            };
            let _ = tx.send(answer);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    /// Put the picked layers back in the middle at their own size.
    pub(super) fn centre_picked(&mut self) {
        for id in self.picked() {
            if let Some(mut p) = self.props_of(id) {
                p.offset = [0.0, 0.0];
                p.scale = 1.0;
                self.set_props(id, p);
            }
        }
    }
}
