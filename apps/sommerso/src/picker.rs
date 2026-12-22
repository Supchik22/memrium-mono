//! The window a colour is picked in.

use super::*;

impl Composer {
    pub(super) fn open_picker(&mut self, target: PickTarget, colour: [f32; 3], anchor_y: f32) {
        self.picker = Some(Picker { target, hsv: rgb_to_hsv(colour), hex: to_hex(colour), drag: 0, eyedrop: false, anchor_y, fresh: true, focus: false, selected: false, applied: colour });
    }

    pub(super) fn picker_rect(&self, size: [f32; 2]) -> Option<[f32; 4]> {
        let pk = self.picker.as_ref()?;
        let (pw, ph) = (292.0, 326.0);
        let x = size[0] - RIGHT_W + 24.0;
        let y = (pk.anchor_y + 20.0).min(size[1] - BAR_H - ph - 8.0).max(8.0);
        Some([x, y, pw, ph])
    }

    /// Write the picker's colour into the document.
    pub(super) fn apply_picker(&mut self) {
        let Some(pk) = self.picker.as_mut() else { return };
        let rgb = hsv_to_rgb(pk.hsv);
        if rgb.iter().zip(pk.applied).all(|(a, b)| (a - b).abs() < 1e-4) {
            return;
        }
        pk.applied = rgb;
        let target = pk.target;
        let look = self.look;
        match target {
            PickTarget::BgTop | PickTarget::BgBottom => {
                if let Some(mut b) = self.doc.as_ref().map(|d| iconrender::background_for(d, look)) {
                    if target == PickTarget::BgTop {
                        b.top = rgb;
                    } else {
                        b.bottom = rgb;
                    }
                    self.set_background(b);
                }
            }
            PickTarget::IconTint => self.set_icon_tint(Some(rgb)),
            PickTarget::SolidColour => {
                if let Some(Sel::Node(id)) = self.sel {
                    if let Some(mut s) = self.solid_of(id) {
                        s.colour = rgb;
                        self.set_solid(id, s);
                    }
                }
            }
            PickTarget::HeldColour(i) => {
                if let Some(Sel::Node(id)) = self.sel {
                    if let Some(mut s) = self.solid_of(id).filter(|s| i < s.inside.len()) {
                        s.inside[i].colour = rgb;
                        self.set_solid(id, s);
                    }
                }
            }
            PickTarget::LayerFill => {
                if let Some(Sel::Node(id)) = self.sel {
                    if let Some(mut p) = self.props_of(id) {
                        p.fill = Some(rgb);
                        self.edit_props(id, p);
                    }
                }
            }
            PickTarget::Vec(t) => {
                self.vec.set_colour(t, rgb);
                self.vec_flush();
            }
            PickTarget::GradBlob(i) => {
                if let Some(Sel::Node(id)) = self.sel {
                    if let Some(mut p) = self.props_of(id) {
                        let mut g = p.gradient.unwrap_or_default();
                        if i < g.blobs.count as usize {
                            g.blobs.spots[i].colour = rgb;
                        }
                        p.gradient = Some(g);
                        self.edit_props(id, p);
                    }
                }
            }
            PickTarget::GradFrom | PickTarget::GradTo => {
                if let Some(Sel::Node(id)) = self.sel {
                    if let Some(mut p) = self.props_of(id) {
                        let mut g = p.gradient.unwrap_or_default();
                        if target == PickTarget::GradFrom {
                            g.a = rgb;
                        } else {
                            g.b = rgb;
                        }
                        p.gradient = Some(g);
                        self.edit_props(id, p);
                    }
                }
            }
        }
    }

    pub(super) fn draw_picker(&mut self, ui: &mut Ui<'_>, panel: [f32; 4], host: &mut Host) {
        let ink = ui.ink;
        let dark = ui.dark;
        let Some(pk) = self.picker.as_mut() else { return };
        let fresh = std::mem::replace(&mut pk.fresh, false);
        // a click outside closes it (the eyedropper handles its own clicks)
        if ui.click && !fresh && !inside(ui.mouse, panel) && !pk.eyedrop {
            self.picker = None;
            return;
        }
        ui.fill([panel[0] - 3.0, panel[1] - 1.0, panel[2] + 6.0, panel[3] + 8.0], 20.0, [0.0; 3], 0.22);
        ui.fill(panel, 16.0, ink, 0.16);
        ui.fill([panel[0] + 1.0, panel[1] + 1.0, panel[2] - 2.0, panel[3] - 2.0], 15.0, if dark { [0.2, 0.2, 0.22] } else { [0.99, 0.99, 1.0] }, 1.0);
        let sv = [panel[0] + 16.0, panel[1] + 16.0, 260.0, 172.0];
        let hue = pk.hsv[0];
        // the square: saturation across, value down, drawn as strips
        let cols = 52;
        let cw = sv[2] / cols as f32;
        ui.push_clip(sv);
        for i in 0..cols {
            let s = (i as f32 + 0.5) / cols as f32;
            ui.grad([sv[0] + i as f32 * cw, sv[1], cw + 0.6, sv[3]], 0.0, hsv_to_rgb([hue, s, 1.0]), [0.0; 3], 1.0);
        }
        ui.pop_clip();
        if ui.click && inside(ui.mouse, sv) {
            pk.drag = 1;
        }
        let hue_r = [sv[0], sv[1] + sv[3] + 14.0, sv[2], 18.0];
        if ui.click && inside(ui.mouse, [hue_r[0] - 4.0, hue_r[1] - 6.0, hue_r[2] + 8.0, hue_r[3] + 12.0]) {
            pk.drag = 2;
        }
        if !ui.held {
            pk.drag = 0;
        }
        if pk.drag == 1 {
            pk.hsv[1] = ((ui.mouse[0] - sv[0]) / sv[2]).clamp(0.0, 1.0);
            pk.hsv[2] = 1.0 - ((ui.mouse[1] - sv[1]) / sv[3]).clamp(0.0, 1.0);
        }
        let mut h01 = hue / 360.0;
        ui.gradient_slider(hue_r, &mut h01, &|t| hsv_to_rgb([t * 360.0, 1.0, 1.0]));
        if pk.drag != 1 {
            pk.hsv[0] = h01 * 360.0;
        }
        let (hx, hy) = (sv[0] + pk.hsv[1] * sv[2], sv[1] + (1.0 - pk.hsv[2]) * sv[3]);
        ui.fill([hx - 8.0, hy - 8.0, 16.0, 16.0], 8.0, [1.0; 3], 1.0);
        ui.fill([hx - 6.0, hy - 6.0, 12.0, 12.0], 6.0, hsv_to_rgb(pk.hsv), 1.0);
        if ui.click && inside(ui.mouse, sv) || pk.drag == 1 {
            ui.want_cursor(Cursor::Crosshair);
        }

        // hex field (typing, Ctrl+C / Ctrl+V / Ctrl+A), swatch, copy and paste buttons, eyedropper
        let rgb = hsv_to_rgb(pk.hsv);
        let row_y = panel[1] + 256.0;
        if !pk.focus {
            pk.hex = to_hex(rgb);
        }
        let field = [sv[0], row_y, 104.0, 30.0];
        let hov = ui.hit(field);
        if hov {
            ui.want_cursor(Cursor::Text);
        }
        if ui.click {
            pk.focus = hov;
            pk.selected = hov;
        }
        if pk.focus {
            ui.fill([field[0] - 1.5, field[1] - 1.5, field[2] + 3.0, field[3] + 3.0], 8.0, ui.accent, 0.55);
        }
        ui.fill(field, 7.0, ink, if pk.focus || hov { 0.12 } else { 0.07 });
        let tw = ui.measure_raw(&pk.hex, 13.0, false);
        if pk.focus && pk.selected && !pk.hex.is_empty() {
            ui.fill([field[0] + 7.0, field[1] + 5.0, tw + 4.0, 20.0], 4.0, ui.accent, 0.4);
        }
        ui.text_raw(field[0] + 9.0, field[1] + 20.0, &pk.hex, 13.0, false, ink, 0.95, Align::Left);
        if pk.focus && !pk.selected {
            ui.fill([field[0] + 10.0 + tw, field[1] + 6.0, 1.5, 18.0], 0.0, ink, 0.9);
        }
        let mut x = sv[0] + 112.0;
        ui.fill([x, row_y, 30.0, 30.0], 8.0, ink, 0.25);
        ui.fill([x + 1.0, row_y + 1.0, 28.0, 28.0], 7.0, rgb, 1.0);
        x += 38.0;
        let icon_button = |ui: &mut Ui<'_>, x: f32, glyph: &str, on: bool| -> bool {
            let r = [x, row_y, 30.0, 30.0];
            let hov = ui.hit(r);
            ui.fill(r, 8.0, if on { ui.accent } else { ink }, if on { 0.9 } else if hov { 0.2 } else { 0.12 });
            ui.glyph(x + 15.0, row_y + 15.0, 15.0, glyph, if on { [1.0; 3] } else { ink }, 0.9);
            if hov {
                ui.want_cursor(Cursor::Pointer);
            }
            hov && ui.click
        };
        if icon_button(ui, x, "copy", false) {
            host.copy = Some(to_hex(rgb));
        }
        x += 36.0;
        if icon_button(ui, x, "clipboard-paste", false) {
            host.paste = true;
        }
        x += 36.0;
        if icon_button(ui, x, "pipette", pk.eyedrop) {
            pk.eyedrop = !pk.eyedrop;
        }
        ui.text(panel[0] + 16.0, panel[1] + 308.0, if pk.eyedrop { "Click a colour on the icon" } else { "Type a hex code, paste, or use the eyedropper" }, 11.0, false, ink, 0.5, Align::Left);
        self.apply_picker();
    }
}
