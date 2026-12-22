//! The menus, and the window of the glass of every icon.

use super::*;

/// What a row of the glass window changes: its name, how to read and write it, and the most it can be (a factor, in
/// percent of 1, or an amount added to every layer's glass).
pub(super) type TuneRow = (&'static str, fn(&GlassTune) -> f32, fn(&mut GlassTune, f32), f32);

/// The sliders of the glass window, in groups with a heading each.
pub(super) fn tune_groups() -> [(&'static str, Vec<TuneRow>); 5] {
    [
        ("Light", vec![
            ("Specular", |t| t.specular, |t, v| t.specular = v, 2.0),
            ("Edge line", |t| t.edge_line, |t, v| t.edge_line = v, 2.0),
            ("Edge width", |t| t.edge_width, |t, v| t.edge_width = v, 4.0),
            ("Plate edge", |t| t.plate_edge, |t, v| t.plate_edge = v, 8.0),
            ("Edge sharpness", |t| t.edge_sharp, |t, v| t.edge_sharp = v, 4.0),
            ("Soft light", |t| t.soft_light, |t, v| t.soft_light = v, 3.0),
            ("Rim light", |t| t.rim, |t, v| t.rim = v, 3.0),
            ("Sheen", |t| t.sheen, |t, v| t.sheen = v, 4.0),
            ("Sharpness", |t| t.sharp, |t, v| t.sharp = v, 2.5),
            ("Glass edge", |t| t.edge_glow, |t, v| t.edge_glow = v, 2.0),
        ]),
        ("Lens", vec![
            ("Refractivity", |t| t.refraction, |t, v| t.refraction = v, 2.0),
            ("Lens width", |t| t.lens_width, |t, v| t.lens_width = v, 3.0),
            ("Dispersion", |t| t.dispersion, |t, v| t.dispersion = v, 4.0),
            ("Own bending", |t| t.inner_bend, |t, v| t.inner_bend = v, 3.0),
            ("Blur", |t| t.blur, |t, v| t.blur = v, 2.0),
            ("Translucency", |t| t.translucency, |t, v| t.translucency = v, 2.0),
        ]),
        ("Depth", vec![
            ("Bevel", |t| t.bevel, |t, v| t.bevel = v, 1.0),
            ("Bevel width", |t| t.bevel_width, |t, v| t.bevel_width = v, 3.0),
            ("Inner shadow", |t| t.inner_shadow, |t, v| t.inner_shadow = v, 1.0),
            ("Glow", |t| t.glow, |t, v| t.glow = v, 1.0),
        ]),
        ("Shadow", vec![
            ("Shadow", |t| t.shadow, |t, v| t.shadow = v, 2.0),
            ("Shadow reach", |t| t.shadow_dist, |t, v| t.shadow_dist = v, 2.0),
            ("Shadow softness", |t| t.shadow_soft, |t, v| t.shadow_soft = v, 3.0),
        ]),
        ("Shape", vec![("Corners", |t| t.corner, |t, v| t.corner = v, 2.0)]),
    ]
}

impl Composer {
    /// New glass settings for every icon: kept, drawn again, and written into the theme a moment after the last change.
    pub(super) fn apply_tune(&mut self, t: GlassTune) {
        if t == self.tune {
            return;
        }
        self.tune = t;
        iconrender::save_tune(&t);
        self.version += 1;
        self.thumbs.clear();
        self.outline = None;
        // every icon of the shell is drawn again for a glass change: only when asked (the toggle, or Build icon theme)
        if self.live_glass {
            self.live_all_due = Some(std::time::Instant::now());
        } else if self.live {
            self.note = "Glass changed: press Build icon theme to show it in the shell.".into();
        }
    }

    /// Where the glass window is, clamped to the window.
    pub(super) fn glass_rect(&self, win: [f32; 4]) -> [f32; 4] {
        // as tall as the sliders need, or as the window allows (the sliders scroll)
        let w = 340.0;
        let y = self.glass_pos[1].clamp(0.0, (win[3] - 200.0).max(0.0));
        let h = (self.glass_height + 100.0 + 56.0).min(win[3] - y - 10.0).max(260.0);
        let x = if self.glass_pos[0] < 0.0 { win[2] - RIGHT_W - w - 14.0 } else { self.glass_pos[0] };
        [x.clamp(0.0, (win[2] - w).max(0.0)), y, w, h]
    }

    /// The window that floats over the editor with the presets and the sliders of the glass of every icon.
    pub(super) fn draw_glass_panel(&mut self, ui: &mut Ui<'_>) {
        let ink = ui.ink;
        let r = self.glass_rect(self.win);
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 15.0, ink, 0.18);
        ui.fill(r, 14.0, card_color(ui), 0.985);
        // the title bar: it carries the window about
        let bar = [r[0], r[1], r[2], 40.0];
        chebrium::widgets::hline(ui, [r[0], r[1] + 39.0, r[2], 1.0]);
        ui.glyph(r[0] + 22.0, r[1] + 20.0, 15.0, "sparkles", ink, 0.7);
        ui.text(r[0] + 40.0, r[1] + 25.0, "Glass of every icon", 13.5, true, ink, 0.95, Align::Left);
        let close = [r[0] + r[2] - 34.0, r[1] + 8.0, 24.0, 24.0];
        let close_hov = ui.hit(close);
        if close_hov {
            ui.fill(close, 12.0, ink, 0.12);
            ui.want_cursor(Cursor::Pointer);
        }
        ui.glyph(close[0] + 12.0, close[1] + 12.0, 13.0, "x", ink, 0.8);
        if ui.click && close_hov {
            self.glass_panel = false;
            return;
        }
        if ui.click && ui.hit(bar) && !close_hov {
            self.glass_grab = Some([ui.mouse[0] - r[0], ui.mouse[1] - r[1]]);
        }
        if let Some(g) = self.glass_grab {
            if ui.held {
                self.glass_pos = [ui.mouse[0] - g[0], ui.mouse[1] - g[1]];
            } else {
                self.glass_grab = None;
            }
        }
        // the presets
        let before = self.tune;
        let mut t = before;
        let bw = (r[2] - 32.0 - 4.0 * 4.0) / 5.0;
        for (i, (name, preset)) in GLASS_PRESETS.iter().enumerate() {
            let preset = GlassTune { plate: before.plate, clear: before.clear, colour_clear: before.colour_clear, dress: before.dress, ..*preset };
            if ui.button([r[0] + 16.0 + i as f32 * (bw + 4.0), r[1] + 52.0, bw, 28.0], name, t == preset) {
                t = preset;
            }
        }
        // the sliders scroll between the presets and the reset button; what is scrolled out takes no clicks
        let list = [r[0], r[1] + 92.0, r[2], r[3] - 92.0 - 56.0];
        let page = widgets::scroll_area(ui, list, self.glass_height + 8.0, &mut self.glass_scroll).fence(ui);
        let mut f = Form::new(r[0] + 16.0, list[1] + 14.0 - page.offset, r[2] - 32.0, 34.0);
        let start = f.y;
        for (title, rows) in tune_groups() {
            f.note(ui, title, true);
            for (label, get, set, max) in rows {
                let mut pc = get(&t) * 100.0;
                f.slider(ui, label, &mut pc, 0.0, max * 100.0, "%");
                set(&mut t, pc / 100.0);
            }
            f.skip(6.0);
        }
        f.slider(ui, "Light from", &mut t.light, 0.0, 360.0, "°");
        // the clear looks in colour
        f.skip(4.0);
        f.toggle(ui, "Clear keeps colours", &mut t.colour_clear);
        f.toggle(ui, "Dress plain icons", &mut t.dress);
        // the plate shape is global and only a view: no document keeps it
        pick(ui, &mut f, "Plate", &mut t.plate, Shape::ALL, Shape::label);
        self.glass_height = f.y - start + 14.0;
        page.end(ui);
        let reset = [r[0] + 16.0, r[1] + r[3] - 44.0, r[2] - 32.0, 30.0];
        if ui.icon_button(reset, "rotate-ccw", "Reset the glass", false) {
            t = GlassTune::default();
        }
        if t != before {
            self.apply_tune(t);
        }
    }

    /// The menu bar along the top of the window (only when the shell does not show the menus itself), and the open menu.
    pub(super) fn draw_menu_strip(&mut self, ui: &mut Ui<'_>, w: f32, host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let strip = [0.0, 0.0, w, MENU_H];
        self.panel_bg(ui, strip);
        chebrium::widgets::hline(ui, [0.0, MENU_H - 1.0, w, 1.0]);
        let menus = self.bar_menus();
        let mut x = 8.0;
        let mut titles: Vec<[f32; 4]> = Vec::new();
        for (i, m) in menus.iter().enumerate() {
            let tw = ui.measure(&m.title, 13.0, false) + 22.0;
            let r = [x, 3.0, tw, MENU_H - 6.0];
            titles.push(r);
            let on = self.menu_open == Some(i);
            let hov = ui.hit(r);
            if on {
                ui.fill(r, 7.0, accent, 0.9);
            } else if hov {
                ui.fill(r, 7.0, ink, 0.10);
            }
            ui.text(r[0] + tw / 2.0, r[1] + r[3] / 2.0 + 4.5, &m.title, 13.0, on, if on { [1.0; 3] } else { ink }, 0.95, Align::Center);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    // a press on the open one closes it; with one open, passing over another opens that
                    self.menu_open = if on { None } else { Some(i) };
                    self.menu_sub.clear();
                } else if self.menu_open.is_some() && !on {
                    self.menu_open = Some(i);
                    self.menu_sub.clear();
                }
            }
            x += tw + 2.0;
        }
        let Some(open) = self.menu_open else { return };
        let Some(menu) = menus.get(open) else {
            self.menu_open = None;
            return;
        };
        let mut chosen = None;
        let mut rects = vec![];
        let at = titles[open];
        self.menu_panel(ui, &menu.items, 0, at[0], MENU_H - 2.0, w, &mut chosen, &mut rects);
        if let Some(id) = chosen {
            self.menu_open = None;
            self.menu_sub.clear();
            self.bar_action(id, host);
            host.redraw = true;
        } else if ui.click && !titles.iter().chain(rects.iter()).any(|r| inside(ui.mouse, *r)) {
            self.menu_open = None;
            self.menu_sub.clear();
        }
        host.redraw = true;
    }

    /// One dropdown of the bar (and, below it, the submenu that is open in it). `chosen` gets the id that was pressed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn menu_panel(&mut self, ui: &mut Ui<'_>, items: &[Item], depth: usize, x: f32, y: f32, win_w: f32, chosen: &mut Option<u32>, rects: &mut Vec<[f32; 4]>) {
        let (ink, accent) = (ui.ink, ui.accent);
        const ROW: f32 = 26.0;
        const SEP: f32 = 9.0;
        let mut w = 190.0f32;
        for it in items.iter().filter(|i| !i.separator) {
            let key = if it.key.is_empty() { 0.0 } else { ui.measure(&it.key, 11.5, false) + 24.0 };
            w = w.max(ui.measure(&it.label, 13.0, false) + key + 64.0);
        }
        let h: f32 = items.iter().map(|i| if i.separator { SEP } else { ROW }).sum::<f32>() + 12.0;
        let x = x.min(win_w - w - 6.0).max(4.0);
        let panel = [x, y, w, h];
        rects.push(panel);
        ui.fill([x - 1.0, y - 1.0, w + 2.0, h + 2.0], 11.0, ink, 0.16);
        ui.fill(panel, 10.0, card_color(ui), 0.985);
        let mut yy = y + 6.0;
        let mut sub_at = None;
        for (i, it) in items.iter().enumerate() {
            if it.separator {
                chebrium::widgets::hline(ui, [x + 10.0, yy + SEP / 2.0, w - 20.0, 1.0]);
                yy += SEP;
                continue;
            }
            let r = [x + 5.0, yy, w - 10.0, ROW];
            let hov = ui.hit(r) && it.enabled;
            let open_sub = self.menu_sub.get(depth) == Some(&i) && !it.sub.is_empty();
            if hov || open_sub {
                ui.fill(r, 6.0, accent, if hov { 0.9 } else { 0.35 });
            }
            let text = if hov { [1.0; 3] } else { ink };
            let a = if it.enabled { 0.95 } else { 0.35 };
            if it.checked {
                ui.glyph(r[0] + 14.0, r[1] + ROW / 2.0, 13.0, "check", text, a);
            }
            ui.text(r[0] + 28.0, r[1] + ROW / 2.0 + 4.5, &it.label, 13.0, false, text, a, Align::Left);
            if !it.sub.is_empty() {
                ui.glyph(r[0] + r[2] - 14.0, r[1] + ROW / 2.0, 13.0, "chevron-right", text, a);
            } else if !it.key.is_empty() {
                ui.text(r[0] + r[2] - 12.0, r[1] + ROW / 2.0 + 4.5, &it.key, 11.5, false, text, a * 0.6, Align::Right);
            }
            if hov {
                // the pointer decides which submenu is open at this depth
                self.menu_sub.truncate(depth);
                if !it.sub.is_empty() {
                    self.menu_sub.push(i);
                }
                if ui.click && it.sub.is_empty() {
                    *chosen = it.id.into();
                }
            }
            if self.menu_sub.get(depth) == Some(&i) && !it.sub.is_empty() {
                sub_at = Some((i, r[1] - 6.0));
            }
            yy += ROW;
        }
        if let Some((i, sy)) = sub_at {
            let sub = items[i].sub.clone();
            self.menu_panel(ui, &sub, depth + 1, x + w - 4.0, sy, win_w, chosen, rects);
        }
    }

    /// The menus of the shell's menu bar: the file, the edit, the glass of every icon and the view.
    pub(super) fn bar_menus(&self) -> Vec<Menu> {
        let has_doc = self.doc.is_some();
        let has_pick = !self.picked().is_empty();
        let t = self.tune;
        let mut glass: Vec<Item> = GLASS_PRESETS.iter().enumerate().map(|(i, (name, p))| Item::new(100 + i as u32, *name).checked(t == GlassTune { plate: t.plate, clear: t.clear, colour_clear: t.colour_clear, dress: t.dress, ..*p })).collect();
        glass.push(Item::sep());
        glass.push(Item::new(431, "Clear keeps the colours").checked(t.colour_clear));
        glass.push(Item::new(432, "Dress plain icons (default look)").checked(t.dress));
        glass.push(Item::new(430, "Glass settings…").checked(self.glass_panel));
        glass.push(Item::sep());
        glass.push(Item::new(420, "Reset the glass").enabled(t != GlassTune::default()));
        vec![
            Menu::new("File", vec![
                Item::new(4, "New icon…"),
                Item::parent("New picture", crop::NEW_SIZES.iter().enumerate().map(|(k, s)| Item::new(850 + k as u32, s.0)).collect()),
                Item::new(5, "Open…").key("Ctrl+O"),
                {
                    let drafts = files::drafts();
                    if drafts.is_empty() {
                        Item::new(0, "Open draft").enabled(false)
                    } else {
                        Item::parent("Open draft", drafts.iter().take(20).enumerate().map(|(k, p)| Item::new(800 + k as u32, files::stem(p))).collect())
                    }
                },
                Item::sep(),
                Item::new(6, "Save As…").key("Ctrl+Shift+S").enabled(has_doc),
                Item::new(7, "Place pictures…").key("Ctrl+Shift+P").enabled(has_doc),
                Item::new(1, "Export…").key("Ctrl+E").enabled(has_doc),
                Item::sep(),
                Item::new(2, "Build icon theme"),
                if self.apple_icons.is_empty() {
                    Item::new(0, "Import Apple .icon (none on the Desktop or in Downloads)").enabled(false)
                } else {
                    Item::parent("Import Apple .icon", self.apple_icons.iter().enumerate().map(|(k, p)| Item::new(600 + k as u32, p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string()))).collect())
                },
                Item::sep(),
                Item::new(3, "Close").key("Ctrl+Q"),
            ]),
            Menu::new("Edit", if self.drawing() {
                let has = !self.vec.sel.is_empty();
                vec![
                    Item::new(10, "Undo").key("Ctrl+Z").enabled(!self.undo.is_empty()),
                    Item::new(11, "Redo").key("Ctrl+Y").enabled(!self.redo.is_empty()),
                    Item::sep(),
                    Item::new(1054, "Cut").key("Ctrl+X").enabled(has),
                    Item::new(1053, "Copy").key("Ctrl+C").enabled(has),
                    Item::new(1050, "Paste").key("Ctrl+V"),
                    Item::new(1030, "Duplicate").key("Ctrl+D").enabled(has),
                    Item::new(1031, "Delete").key("Del").enabled(has),
                    Item::new(1051, "Select all").key("Ctrl+A"),
                    Item::sep(),
                    Item::new(1010, "Simplify").enabled(has),
                    Item::parent("Effects", vec![Item::new(1020, "Round corners"), Item::new(1022, "Roughen"), Item::new(1021, "Reverse direction")]),
                    Item::sep(),
                    Item::new(1036, "Flip horizontally").enabled(has),
                    Item::new(1037, "Flip vertically").enabled(has),
                    Item::new(1038, "Turn right").enabled(has),
                    Item::new(1039, "Object to path").enabled(has),
                ]
            } else { vec![
                Item::new(10, "Undo").key("Ctrl+Z").enabled(!self.undo.is_empty()),
                Item::new(11, "Redo").key("Ctrl+Y").enabled(!self.redo.is_empty()),
                Item::sep(),
                Item::new(12, "Duplicate").enabled(has_pick),
                Item::new(13, "Delete").enabled(has_pick),
                Item::new(14, "Group").enabled(has_pick),
                Item::new(15, "Ungroup").enabled(has_pick),
                Item::sep(),
                Item::new(16, "Flip horizontally").enabled(has_pick),
                Item::new(17, "Flip vertically").enabled(has_pick),
                Item::new(18, "Turn right").enabled(has_pick),
                Item::new(19, "Centre").enabled(has_pick),
                Item::sep(),
                Item::new(22, "Crop…").enabled(has_doc && self.crop.is_none()),
                Item::new(20, "Back to original").enabled(has_doc),
                Item::new(21, "Reset all icons…"),
            ] }),
            Menu::new("Glass", glass),
            Menu::new("3D", {
                let mut v: Vec<Item> = Shape3::BUILT_IN.iter().enumerate().map(|(i, f)| Item::new(700 + i as u32, format!("Add {}", f.label().to_lowercase())).enabled(has_doc)).collect();
                v.push(Item::sep());
                v.push(Item::new(710, "Make the picked layer 3D").enabled(has_pick));
                v.push(Item::new(711, "Import a model (OBJ, STL, glTF)…").enabled(has_doc && self.model_rx.is_none()));
                v
            }),
            Menu::new("View", vec![
                Item::new(30, "Zoom in").enabled(self.zoom < 2.0),
                Item::new(31, "Zoom out").enabled(self.zoom > 0.5),
                Item::new(32, "Actual size").enabled((self.zoom - 1.0).abs() > 1e-3),
                Item::sep(),
                Item::new(33, "All looks").checked(self.view == 1),
                Item::new(34, "Flat glass").checked(self.flat),
                Item::new(35, "Live in the shell").checked(self.live),
                Item::sep(),
                Item::parent("Background", ["Dark", "Light", "Colour", "Photo"].iter().enumerate().map(|(i, n)| Item::new(40 + i as u32, *n).checked(self.backdrop == i)).collect()),
                Item::new(44, "Next wallpaper").enabled(self.backdrop == 3),
                Item::new(45, "Previous wallpaper").enabled(self.backdrop == 3),
            ]),
        ]
    }

    pub(super) fn bar_action(&mut self, id: u32, host: &mut Host) {
        match id {
            1 => self.start_export(),
            22 => self.start_crop(),
            850..=859 => {
                if let Some((_, size)) = crop::NEW_SIZES.get((id - 850) as usize) {
                    self.new_picture(*size);
                }
            }
            5 => self.ask_open(Ask::Open),
            6 => self.ask_save(),
            7 => self.ask_open(Ask::Place),
            800..=819 => {
                if let Some(p) = files::drafts().get((id - 800) as usize).cloned() {
                    self.open_file(&p);
                }
            }
            2 => self.start_build(),
            3 => host.quit = true,
            4 => {
                self.left_tab = 1;
                self.naming = true;
                self.new_name.clear();
            }
            10 => self.undo_step(),
            11 => self.redo_step(),
            1000..=1099 => {
                // from the shell's menu bar there is no click to keep the step of history, so it is kept here
                let before = self.doc.clone();
                self.vec.menu_action(id);
                self.vec_clipboard(host);
                if self.vec.dirty {
                    if let Some(d) = before {
                        self.undo.push(d);
                        self.redo.clear();
                    }
                    self.vec_flush();
                }
            }
            12..=15 => {
                let picked = self.picked();
                self.layer_action(&picked, match id { 12 => 5, 13 => 4, 14 => 2, _ => 3 });
            }
            16 => self.svg_op(SvgOp::FlipH),
            17 => self.svg_op(SvgOp::FlipV),
            18 => self.svg_op(SvgOp::RotateCw),
            19 => self.centre_picked(),
            20 => self.reset_current(),
            21 => self.confirm_reset_all = true,
            30 => self.set_zoom(self.zoom + 0.1),
            31 => self.set_zoom(self.zoom - 0.1),
            32 => self.set_zoom(1.0),
            33 => {
                self.view = 1 - self.view;
                self.cdrag = None;
            }
            34 => {
                self.flat = !self.flat;
                self.version += 1;
                self.thumbs.clear();
            }
            35 => self.live = !self.live,
            40..=43 => {
                self.backdrop = (id - 40) as usize;
                self.backdrop_key = None;
            }
            44 | 45 => {
                if !self.walls.is_empty() {
                    let n = self.walls.len() as i32;
                    self.wall = (self.wall as i32 + if id == 44 { 1 } else { -1 }).rem_euclid(n) as usize;
                }
            }
            100..=199 => {
                if let Some((_, p)) = GLASS_PRESETS.get((id - 100) as usize) {
                    self.apply_tune(GlassTune { plate: self.tune.plate, ..*p });
                }
            }
            420 => self.apply_tune(GlassTune::default()),
            430 => self.glass_panel = !self.glass_panel,
            431 => self.apply_tune(GlassTune { colour_clear: !self.tune.colour_clear, ..self.tune }),
            432 => self.apply_tune(GlassTune { dress: !self.tune.dress, ..self.tune }),
            700..=709 => {
                if let Some(form) = Shape3::BUILT_IN.get((id - 700) as usize) {
                    self.add_solid(form.label(), Solid::of(*form));
                }
            }
            710 => self.extrude_picked(),
            711 => self.import_model(),
            600..=699 => {
                if let Some(p) = self.apple_icons.get((id - 600) as usize).cloned() {
                    self.import_apple(&p);
                }
            }
            _ => return,
        }
        host.redraw = true;
    }
}
