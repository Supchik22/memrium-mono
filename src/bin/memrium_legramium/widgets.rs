//! Small drawing helpers shared by the screens.

use crate::model::{avatar_color, initials};
use chebrium::draw::Align;
use chebrium::ui::Ui;

// text cut to fit is the toolkit's (the same everywhere)
pub use chebrium::widgets::fit;

/// The avatar of a peer: a coloured circle with initials, `d` px wide, centred on (cx, cy).
pub fn avatar(ui: &mut Ui<'_>, cx: f32, cy: f32, d: f32, id: i64, name: &str, alpha: f32) {
    let c = avatar_color(id);
    let dark: [f32; 3] = [c[0] * 0.78, c[1] * 0.78, c[2] * 0.78];
    ui.grad([cx - d / 2.0, cy - d / 2.0, d, d], d / 2.0, c, dark, alpha);
    let size = (d * 0.38).max(9.0);
    ui.text_raw(cx, cy + size * 0.36, &initials(name), size, true, [1.0; 3], alpha, Align::Center);
}

/// A count badge: pill with the number. `filled` = accent background (else grey).
pub fn badge(ui: &mut Ui<'_>, right: f32, cy: f32, count: u32, bg: [f32; 3], bg_alpha: f32, fg: [f32; 3]) {
    let label = if count > 999 { "999+".to_string() } else { count.to_string() };
    let w = (ui.measure_raw(&label, 11.0, true) + 12.0).max(20.0);
    ui.fill([right - w, cy - 10.0, w, 20.0], 10.0, bg, bg_alpha);
    ui.text_raw(right - w / 2.0, cy + 4.0, &label, 11.0, true, fg, 1.0, Align::Center);
}

/// `a` mixed towards `b` by `t`.
pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
