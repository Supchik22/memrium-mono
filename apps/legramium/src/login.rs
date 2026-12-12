//! The screens before the messenger: the API-credentials setup, phone, code, two-step password and "connecting".

use super::{Legramium, Screen, TOP_H};
use crate::config;
use crate::layout::wrap;
use crate::net::Cmd;
use chebrium::app::Host;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::ui::Ui;

impl Legramium {
    pub(super) fn draw_login(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        let (ink, accent) = (ui.ink, ui.accent);
        let dark = ink[0] > 0.5;
        let paper = if dark { [0.0; 3] } else { [1.0; 3] };
        let p = self.login_pop.x.clamp(0.0, 1.06);
        let a = p.min(1.0);

        let cw = if self.screen == Screen::Setup { 500.0 } else { 380.0 };
        let ch = match self.screen {
            Screen::Setup => 420.0,
            Screen::Connecting => 230.0,
            Screen::Qr => 470.0,
            _ => 340.0,
        };
        let scale = 0.94 + 0.06 * p;
        let (cw_s, ch_s) = (cw * scale, ch * scale);
        let card = [(w - cw_s) / 2.0, (h - ch_s) / 2.0, cw_s, ch_s];
        ui.fill(card, 24.0, paper, (if dark { 0.34 } else { 0.78 }) * a);
        ui.fill([card[0] + 12.0, card[1], card[2] - 24.0, 1.0], 0.0, [1.0; 3], (if dark { 0.06 } else { 0.6 }) * a);
        let cx = w / 2.0;
        let top = card[1];

        // the round mark
        let c = [cx - 28.0, top + 26.0, 56.0, 56.0];
        ui.grad(c, 28.0, accent, [accent[0] * 0.7, accent[1] * 0.7, accent[2] * 0.7], a);
        ui.text_raw(cx, c[1] + 38.0, "L", 28.0, true, [1.0; 3], a, Align::Center);

        let mut y = top + 108.0;
        let fw = 300.0;
        let fx = cx - fw / 2.0;
        let mut submit = false;
        let mut go_next = false;
        let (title, sub): (&str, String) = match self.screen {
            Screen::Setup => ("Set up Legramium", "Telegram needs an API id and hash for every app.".into()),
            Screen::Phone => ("Sign in to Telegram", "Enter your phone number with the country code.".into()),
            Screen::Code => ("Enter the code", match self.code_sent.as_str() {
                "App" => "Telegram sent the code to the Telegram app on your other device (the chat “Telegram”).".to_string(),
                "Sms" => "Telegram sent the code by SMS.".to_string(),
                "Call" => "Telegram will call you and read the code.".to_string(),
                "" => "Telegram sent you a code.".to_string(),
                other => format!("Telegram sent the code ({other})."),
            }),
            Screen::Qr => ("Scan to sign in", "On your phone: Telegram → Settings → Devices → Link Desktop Device.".into()),
            Screen::Password => ("Two-step password", if self.hint.is_empty() { "Your account is protected by a password.".into() } else { format!("Hint: {}", self.hint) }),
            _ => ("Connecting", "Reaching Telegram…".into()),
        };
        ui.text_raw(cx, y, title, 20.0, true, ink, 0.95 * a, Align::Center);
        y += 24.0;

        if self.screen == Screen::Setup {
            let max = cw - 64.0;
            let mut lines = vec![sub.clone(), String::new()];
            lines.push("1. Open https://my.telegram.org and sign in.".into());
            lines.push("2. Choose “API development tools” and create an application (any name).".into());
            lines.push("3. Copy api_id and api_hash into this file:".into());
            let mut shown = Vec::new();
            for l in &lines {
                shown.extend(wrap(l, max, &mut |s| ui.measure_raw(s, 13.0, false)));
            }
            for l in &shown {
                ui.text_raw(card[0] + 32.0, y + 12.0, l, 13.0, false, ink, 0.75 * a, Align::Left);
                y += 19.0;
            }
            y += 4.0;
            let path = config::config_path().display().to_string();
            let r = [card[0] + 32.0, y, max, 30.0];
            ui.fill(r, 8.0, ink, 0.07 * a);
            let path = crate::widgets::fit(ui, &path, 12.0, false, max - 20.0);
            ui.text_raw(r[0] + 10.0, r[1] + 19.5, &path, 12.0, false, ink, 0.9 * a, Align::Left);
            y += 40.0;
            for l in wrap("as  api_id = 12345  and  api_hash = \"…\"  or set LEGRAMIUM_API_ID and LEGRAMIUM_API_HASH. Then press the button.", max, &mut |s| ui.measure_raw(s, 12.0, false)) {
                ui.text_raw(card[0] + 32.0, y + 10.0, &l, 12.0, false, ink, 0.55 * a, Align::Left);
                y += 17.0;
            }
            if ui.button([cx - 80.0, card[1] + ch_s - 56.0, 160.0, 34.0], "Check again", true) {
                if let Some(cr) = config::load() {
                    self.cmd = Some(crate::net::spawn(cr, self.outbox.clone()));
                    self.screen = Screen::Connecting;
                    self.error.clear();
                } else {
                    self.error = "Still no api_id / api_hash found.".into();
                    self.error_age = 0.0;
                }
            }
        } else if self.screen == Screen::Connecting {
            ui.text_raw(cx, y + 14.0, &sub, 13.0, false, ink, 0.6 * a, Align::Center);
            // three dots that pulse in turn
            let t = ui.ease(7_700, 1.0, 1.0);
            let _ = t;
            let phase = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) % 1200) as f32 / 1200.0;
            for i in 0..3 {
                let k = ((phase - i as f32 * 0.18).rem_euclid(1.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                ui.fill([cx - 20.0 + i as f32 * 16.0 - 4.0, y + 50.0 - 4.0 * k, 8.0, 8.0], 4.0, accent, 0.35 + 0.65 * k);
            }
            host.redraw = true;
        } else if self.screen == Screen::Qr {
            for (i, line) in wrap(&sub, cw - 64.0, &mut |s| ui.measure_raw(s, 12.5, false)).iter().enumerate() {
                ui.text_raw(cx, y + 12.0 + i as f32 * 17.0, line, 12.5, false, ink, 0.55 * a, Align::Center);
            }
            y += 56.0;
            let plate = 216.0;
            let pr = [cx - plate / 2.0, y, plate, plate];
            ui.fill(pr, 14.0, [1.0; 3], a);
            match qrcodegen::QrCode::encode_text(&self.qr_url, qrcodegen::QrCodeEcc::Medium).ok().filter(|_| !self.qr_url.is_empty()) {
                Some(code) => {
                    let n = code.size();
                    let m = ((plate - 28.0) / (n + 0) as f32).floor().max(1.0);
                    let side = m * n as f32;
                    let (ox, oy) = (pr[0] + (plate - side) / 2.0, pr[1] + (plate - side) / 2.0);
                    for yy in 0..n {
                        for xx in 0..n {
                            if code.get_module(xx, yy) {
                                ui.fill([ox + xx as f32 * m, oy + yy as f32 * m, m, m], 0.0, [0.0; 3], a);
                            }
                        }
                    }
                }
                None => {
                    ui.text_raw(cx, pr[1] + plate / 2.0 + 5.0, "Preparing…", 13.0, false, [0.3; 3], a, Align::Center);
                    host.redraw = true;
                }
            }
            y += plate + 22.0;
            if ui.button([fx, y, fw, 32.0], "Use phone number instead", false) {
                self.error.clear();
                self.qr_url.clear();
                self.send_cmd(Cmd::UsePhone);
                host.redraw = true;
            }
        } else {
            ui.text_raw(cx, y + 12.0, &sub, 12.5, false, ink, 0.55 * a, Align::Center);
            y += 40.0;
            let (key, label, hint_text) = match self.screen {
                Screen::Phone => ("login-phone", "Phone number", "+380 00 000 0000"),
                Screen::Code => ("login-code", "Code", "12345"),
                _ => ("login-password", "Password", ""),
            };
            ui.text_raw(fx + 2.0, y, label, 11.0, true, ink, 0.5 * a, Align::Left);
            y += 8.0;
            let r = [fx, y, fw, 36.0];
            if self.focus_login {
                self.focus_login = false;
                ui.begin_edit(key, "");
            }
            let mut buf = match self.screen {
                Screen::Phone => self.phone.clone(),
                Screen::Code => self.code.clone(),
                _ => self.password.clone(),
            };
            let changed = if self.screen == Screen::Password { ui.password_field(r, key, &mut buf) } else { ui.text_field(r, key, &mut buf) };
            if buf.is_empty() && !ui.editing() && !hint_text.is_empty() {
                ui.text_raw(r[0] + 9.0, r[1] + 22.5, hint_text, 12.5, false, ink, 0.3 * a, Align::Left);
            }
            match self.screen {
                Screen::Phone => self.phone = buf.clone(),
                Screen::Code => self.code = buf.clone(),
                _ => self.password = buf.clone(),
            }
            go_next = changed && self.enter;
            y += 36.0 + 18.0;
            let ready = !buf.trim().is_empty() && !self.busy;
            let br = [fx, y, fw, 36.0];
            if ready {
                submit = ui.button(br, if self.busy { "Please wait…" } else { "Continue" }, true);
            } else {
                ui.fill(br, 8.0, ink, 0.06);
                ui.text(br[0] + br[2] / 2.0, br[1] + 22.0, "Continue", 12.5, true, ink, 0.3, Align::Center);
            }
        }
        // the code never comes for some apps: sign in by scanning a QR code instead
        if self.screen == Screen::Phone && !self.busy {
            if ui.button([fx, y + 46.0, fw, 32.0], "Sign in with a QR code", false) {
                self.error.clear();
                self.qr_url.clear();
                self.send_cmd(Cmd::Qr);
                self.step(Screen::Qr);
                host.redraw = true;
            }
        }
        // the code did not come: ask for it again by the next method
        if self.screen == Screen::Code && !self.busy {
            if let Some(next) = self.code_next.clone() {
                let label = match next.as_str() {
                    "Sms" => "Send the code by SMS".to_string(),
                    "Call" => "Call me with the code".to_string(),
                    other => format!("Send again ({other})"),
                };
                if ui.button([fx, y + 46.0, fw, 32.0], &label, false) {
                    self.busy = true;
                    self.error.clear();
                    self.send_cmd(Cmd::Resend);
                    host.redraw = true;
                }
            }
        }
        if submit || (go_next && !self.busy) {
            let cmd = match self.screen {
                Screen::Phone => Some(Cmd::Phone(self.phone.trim().to_string())),
                Screen::Code => Some(Cmd::Code(self.code.trim().to_string())),
                Screen::Password => Some(Cmd::Password(self.password.clone())),
                _ => None,
            };
            if let Some(c) = cmd.filter(|_| !self.phone.is_empty() || self.screen != Screen::Phone) {
                self.busy = true;
                self.error.clear();
                self.send_cmd(c);
                host.redraw = true;
            }
        }
        // the error, under the card
        if !self.error.is_empty() {
            let fade = (1.0 - ((self.error_age - 6.0) / 2.0).clamp(0.0, 1.0)) * a;
            let msg = crate::widgets::fit(ui, &self.error, 12.5, false, cw);
            ui.text_raw(cx, card[1] + ch_s + 28.0, &msg, 12.5, false, [0.92, 0.3, 0.27], fade, Align::Center);
        }
        chrome::integrated(ui, host, size, TOP_H, false);
    }
}
