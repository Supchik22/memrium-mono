//! The menus, and the window of the glass of every icon.

use super::*;

/// What a row of the glass window changes: its name, how to read and write it, and the most it can be (a factor, in
/// percent of 1, or an amount added to every layer's glass).
pub(super) type TuneRow = (&'static str, fn(&GlassTune) -> f32, fn(&mut GlassTune, f32), f32);

/// The title and the two rows of presets over the sliders of the glass window.
const PRESETS_H: f32 = 124.0;

/// The sliders of the glass window, in groups with a heading each.
pub(super) fn tune_groups() -> [(&'static str, Vec<TuneRow>); 5] {
    [
        ("Light", vec![
            ("Specular", |t| t.specular, |t, v| t.specular = v, 2.0),
            ("Edge line", |t| t.edge_line, |t, v| t.edge_line = v, 6.0),
            ("Edge width", |t| t.edge_width, |t, v| t.edge_width = v, 4.0),
            ("Plate edge", |t| t.plate_edge, |t, v| t.plate_edge = v, 8.0),
            ("Edge sharpness", |t| t.edge_sharp, |t, v| t.edge_sharp = v, 4.0),
            ("Soft light", |t| t.soft_light, |t, v| t.soft_light = v, 3.0),
            ("Rim light", |t| t.rim, |t, v| t.rim = v, 3.0),
            ("Sheen", |t| t.sheen, |t, v| t.sheen = v, 4.0),
            ("Sharpness", |t| t.sharp, |t, v| t.sharp = v, 2.5),
            ("Glass edge", |t| t.edge_glow, |t, v| t.edge_glow = v, 2.0),
            ("Coloured light", |t| t.hue_mix, |t, v| t.hue_mix = v, 1.0),
            ("Dark sides", |t| t.edge_dark, |t, v| t.edge_dark = v, 3.0),
            ("Deep edge", |t| t.inner_dark, |t, v| t.inner_dark = v, 2.0),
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
            ("Shadow reach", |t| t.shadow_dist, |t, v| t.shadow_dist = v, 4.0),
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
        let h = (self.glass_height + PRESETS_H + 8.0 + 56.0).min(win[3] - y - 10.0).max(260.0);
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
        let bw = (r[2] - 32.0 - 2.0 * 4.0) / 3.0;
        for (i, (name, preset)) in GLASS_PRESETS.iter().enumerate() {
            let preset = preset.chosen_over(&before);
            if ui.button([r[0] + 16.0 + (i % 3) as f32 * (bw + 4.0), r[1] + 52.0 + (i / 3) as f32 * 32.0, bw, 28.0], name, t == preset) {
                t = preset;
            }
        }
        // the sliders scroll between the presets and the reset button; what is scrolled out takes no clicks
        let list = [r[0], r[1] + PRESETS_H, r[2], r[3] - PRESETS_H - 56.0];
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

    /// The menus of the shell's menu bar: the file, the edit, the glass of every icon and the view.
    pub(super) fn bar_menus(&self) -> Vec<Menu> {
        let has_doc = self.doc.is_some();
        let has_pick = !self.picked().is_empty();
        let t = self.tune;
        let mut glass: Vec<Item> = GLASS_PRESETS.iter().enumerate().map(|(i, (name, p))| Item::new(100 + i as u32, *name).checked(t == p.chosen_over(&t))).collect();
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
                Item::new(30, "Zoom in").enabled(self.zoom < self.zoom_range()[1]),
                Item::new(31, "Zoom out").enabled(self.zoom > self.zoom_range()[0]),
                Item::new(32, if self.is_picture() { "Fit in the window" } else { "Actual size" }).enabled((self.zoom - 1.0).abs() > 1e-3),
                Item::new(36, "Pixel for pixel").enabled(self.is_picture()),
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
            30 => self.zoom_step(true),
            31 => self.zoom_step(false),
            32 => self.fit_view(),
            36 => self.zoom_at(self.actual(), self.middle()),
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
                    self.apply_tune(p.chosen_over(&self.tune));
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
