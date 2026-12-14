//! A one-time code the phone received (SMS, a bank's push), offered for the page in front. Memrium Link leaves it in
//! the runtime folder and says `code` over the browser's socket; "Type It" pastes it into the focused field.

use crate::Web;
use chebrium::app::Host;
use chebrium::draw::Align;
use chebrium::ui::{Cursor, Ui};
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub struct PhoneCode {
    /// the code, who sent it, and when it came
    card: Option<(String, String, Instant)>,
    rect: Option<[f32; 4]>,
}

impl PhoneCode {
    pub fn over(&self, p: [f32; 2]) -> bool {
        self.rect.is_some_and(|r| p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3])
    }
}

/// The file's two lines: the digits and the sender.
fn parse(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    let code = lines.next()?;
    ((4..=8).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_digit())).then(|| (code.to_string(), lines.next().unwrap_or("").to_string()))
}

impl Web {
    /// Takes the code left for the browser; it is read once.
    pub(crate) fn hear_code(&mut self) {
        let Some(file) = std::env::var_os("XDG_RUNTIME_DIR").map(|d| std::path::PathBuf::from(d).join("memrium-phone-code")) else { return };
        let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < FRESH);
        let text = std::fs::read_to_string(&file);
        let _ = std::fs::remove_file(&file);
        if let (true, Some((code, from))) = (fresh, text.ok().and_then(|t| parse(&t))) {
            self.phone_code.card = Some((code, from, Instant::now()));
        }
    }

    pub(crate) fn code_card(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        self.phone_code.rect = None;
        if self.phone_code.card.as_ref().is_some_and(|c| c.2.elapsed() >= FRESH) {
            self.phone_code.card = None;
        }
        let Some((code, from, _)) = self.phone_code.card.clone() else { return };
        if self.page_full || self.in_own_page() {
            return;
        }
        // above the card of the notes, when both are there
        let below = if self.noted.over_any() { 96.0 } else { 0.0 };
        let r = [size[0] - 252.0, size[1] - 108.0 - below, 232.0, 92.0];
        self.phone_code.rect = Some(r);
        let ink = ui.ink;
        ui.sheet(r, 12.0);
        ui.text(r[0] + 14.0, r[1] + 24.0, &chebrium::i18n::trf("Code from {}", &[from]), 11.5, false, ink, 0.6, Align::Left);
        ui.text(r[0] + 14.0, r[1] + 48.0, &code, 20.0, true, ink, 0.95, Align::Left);
        let cross = [r[0] + r[2] - 16.0, r[1] + 16.0];
        let on_cross = (ui.mouse[0] - cross[0]).hypot(ui.mouse[1] - cross[1]) < 10.0;
        ui.glyph(cross[0], cross[1], 10.0, "x", ink, if on_cross { 0.95 } else { 0.5 });
        let button = [r[0] + 14.0, r[1] + 58.0, r[2] - 28.0, 24.0];
        let on_button = ui.mouse[0] >= button[0] && ui.mouse[0] < button[0] + button[2] && ui.mouse[1] >= button[1] && ui.mouse[1] < button[1] + button[3];
        ui.fill(button, 8.0, ui.accent, if on_button { 1.0 } else { 0.85 });
        ui.text(button[0] + button[2] / 2.0, button[1] + 16.0, "Type It", 12.0, true, [1.0; 3], 1.0, Align::Center);
        if on_cross || on_button {
            ui.want_cursor(Cursor::Pointer);
        }
        if ui.click && (on_cross || on_button) {
            ui.click = false;
            if on_button {
                // (pasted rather than typed: forms of one box a digit take a paste whole)
                self.tell(format_args!("clip {code}"));
                self.tell(format_args!("edit Paste"));
            }
            self.phone_code.card = None;
            self.phone_code.rect = None;
            host.redraw = true;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_digits_are_taken_from_the_file() {
        assert_eq!(super::parse("482913\nBank\n"), Some(("482913".into(), "Bank".into())));
        for bad in ["", "12\nx", "123456789\nx", "12a456\nx", "load file:///\n"] {
            assert_eq!(super::parse(bad), None, "{bad}");
        }
    }
}
