//! The playful looks of sliders and switches: Drop, Wave, Comb, Beads, Arc and Ink. A slider keeps to its row (about
//! 30 px; only Drop's bubble rises above it) and a switch to the 44 x 24 box every switch has. Nothing bounces.

use crate::design::Tonal;
use crate::draw::Align;
use crate::style::SwitchLook;
use crate::ui::Ui;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The first slider look of `style::PARTS[0]` drawn here; the six follow in the order of this module's name list.
pub(crate) const FIRST_SLIDER: u8 = 8;

struct Paint {
    acc: [f32; 3],
    /// the bed of what is not filled, and a stronger grey for what must be seen
    pale: [f32; 3],
    grey: [f32; 3],
    on_acc: [f32; 3],
}

fn paint(ui: &Ui<'_>, acc: [f32; 3]) -> Paint {
    let t = Tonal::new(acc, ui.dark);
    Paint { acc, pale: t.outline_variant, grey: t.outline, on_acc: t.on_primary }
}

fn dot(ui: &mut Ui<'_>, x: f32, y: f32, r: f32, c: [f32; 3]) {
    ui.fill([x - r, y - r, 2.0 * r, 2.0 * r], r, c, 1.0);
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// A liquid bridge between two round ends `[x, y, radius]`: thinner in the middle the further they are apart.
fn goo(ui: &mut Ui<'_>, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let pinch = (len / 70.0).min(0.7);
    let n = len.ceil().max(1.0) as usize;
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let r = (a[2] + (b[2] - a[2]) * k) * (1.0 - pinch * (k * PI).sin());
        dot(ui, a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, r, c);
    }
}

/// A thick line that waves `amp` high from `x0` to `x1` around `y`, calm at both ends.
fn wave(ui: &mut Ui<'_>, x0: f32, x1: f32, y: f32, amp: f32, phase: f32, thick: f32, c: [f32; 3]) {
    let mut x = x0;
    while x <= x1 {
        let calm = ((x - x0).min(x1 - x) / 12.0).clamp(0.0, 1.0);
        dot(ui, x, y + ((x - x0) * TAU / 24.0 - phase).sin() * amp * calm, thick / 2.0, c);
        // (every dot is a shape the renderer has to go through: no closer than the stroke needs to look whole)
        x += thick * 0.4;
    }
}

/// Where the waves are; they run while `moving`.
fn phase(ui: &mut Ui<'_>, key: u64, moving: bool) -> f32 {
    let dt = ui.dt();
    if moving {
        ui.keep_moving();
    }
    ui.keep(key, 0.0, |p| if moving { (p + dt * 5.0) % TAU } else { p })
}

/// A slider in look `look`, `t` 0..1 of the way along `r`. `key` is the widget's own, with 40 free numbers above it.
pub(crate) fn slider(ui: &mut Ui<'_>, look: u8, key: u64, r: [f32; 4], t: f32, acc: [f32; 3], held: bool, hover: bool) {
    let p = paint(ui, acc);
    let (x, w, cy) = (r[0], r[2], r[1] + r[3] / 2.0);
    let lift = ui.ease(key + 20, if held { 1.0 } else { 0.0 }, 16.0);
    match look - FIRST_SLIDER {
        // Drop: the knob is liquid, it trails behind and lifts a bubble with the value while held
        0 => {
            let head = x + 10.0 + (w - 20.0) * ui.ease(key + 21, t, 34.0);
            let tail = x + 10.0 + (w - 20.0) * ui.ease(key + 22, t, 11.0);
            ui.fill([x, cy - 4.0, w, 8.0], 4.0, p.pale, 1.0);
            ui.fill([x, cy - 4.0, head - x, 8.0], 4.0, p.acc, 1.0);
            goo(ui, [tail, cy, 5.0], [head, cy, 10.0], p.acc);
            if lift > 0.02 {
                let by = cy - 34.0 * lift;
                goo(ui, [head, cy, 7.0], [head, by, 8.0 + 8.0 * lift], p.acc);
                ui.text(head, by + 4.0, &format!("{:.0}", t * 100.0), 11.0, true, p.on_acc, lift, Align::Center);
            }
            dot(ui, head, cy, 3.0 + lift, p.on_acc);
        }
        // Wave: the filled part is a wave as high as the value; it runs under the pointer
        1 => {
            let head = x + 4.0 + (w - 8.0) * ui.ease(key + 21, t, 26.0);
            let ph = phase(ui, key + 22, hover || held);
            if x + w - head - 6.0 > 0.5 {
                ui.fill([head + 6.0, cy - 2.5, x + w - head - 6.0, 5.0], 2.5, p.pale, 1.0);
            }
            wave(ui, x + 2.0, head - 5.0, cy, 1.0 + 6.0 * t, ph, 4.0, p.acc);
            let h = 22.0 + 6.0 * lift;
            ui.fill([head - 3.0, cy - h / 2.0, 6.0, h], 3.0, p.acc, 1.0);
        }
        // Comb: no knob, the bars rise where the value is
        2 => {
            let head = x + w * ui.ease(key + 21, t, 22.0);
            let n = (w / 7.0).floor().max(4.0) as usize;
            for i in 0..n {
                let bx = x + (i as f32 + 0.5) * w / n as f32;
                let near = (-((bx - head) / 18.0).powi(2)).exp();
                let h = 8.0 + near * (14.0 + 8.0 * lift);
                let c = if bx <= head { p.acc } else { mix(p.pale, p.grey, near) };
                ui.fill([bx - 1.75, cy + 6.0 - h, 3.5, h], 1.75, c, 1.0);
            }
        }
        // Beads: an abacus, the beads of the value on the left
        3 => {
            let n = ((w / 18.0).floor() as usize).clamp(4, 10);
            let bw = (w / (n as f32 + 2.0)).min(14.0);
            let left = (t * n as f32).round() as usize;
            ui.fill([x, cy - 1.0, w, 2.0], 1.0, p.pale, 1.0);
            for i in 0..n {
                let home = if i < left { i as f32 * (bw + 1.5) } else { w - bw - (n - 1 - i) as f32 * (bw + 1.5) };
                // each bead has a weight of its own, so they arrive one after another
                let at = ui.ease(key + 21 + i as u64, home / w, 10.0 + 1.6 * i as f32);
                let c = if i < left { p.acc } else { p.grey };
                ui.fill([x + at * w, cy - 10.0 - lift, bw, 20.0 + 2.0 * lift], bw / 2.0, c, 1.0);
            }
        }
        // Arc: a gentle bow of dots
        4 => {
            let at = ui.ease(key + 21, t, 22.0);
            let on_bow = |k: f32| [x + 9.0 + (w - 18.0) * k, cy + 5.0 - 11.0 * (k * PI).sin()];
            let n = (w / 11.0).floor().max(6.0) as usize;
            for i in 0..=n {
                let k = i as f32 / n as f32;
                let q = on_bow(k);
                dot(ui, q[0], q[1], if k <= at { 3.0 } else { 2.0 }, if k <= at { p.acc } else { p.grey });
            }
            let q = on_bow(at);
            dot(ui, q[0], q[1], 8.0 + 2.0 * lift, p.acc);
            dot(ui, q[0], q[1], 3.0, p.on_acc);
        }
        // Ink: dots that swell as ink soaks in
        _ => {
            let head = x + w * ui.ease(key + 21, t, 18.0);
            let n = (w / 13.0).floor().max(5.0) as usize;
            for i in 0..n {
                let bx = x + (i as f32 + 0.5) * w / n as f32;
                let wet = ((head - bx) / 30.0 + 0.5).clamp(0.0, 1.0);
                let front = (-((bx - head) / 14.0).powi(2)).exp();
                dot(ui, bx, cy, 2.5 + 3.0 * wet + front * (1.5 + 3.0 * lift), mix(p.pale, p.acc, wet));
            }
        }
    }
}

/// Is this a switch look drawn here?
pub(crate) fn is_switch(look: SwitchLook) -> bool {
    matches!(look, SwitchLook::Drop | SwitchLook::Wave | SwitchLook::Comb | SwitchLook::Beads | SwitchLook::Orbit | SwitchLook::Ink)
}

/// A switch in a playful look in the 44 x 24 box `r`; `k` is the eased state, `target` where it goes (0 off, 1 on).
pub(crate) fn switch(ui: &mut Ui<'_>, look: SwitchLook, key: u64, r: [f32; 4], k: f32, target: f32, acc: [f32; 3], hover: bool) {
    let p = paint(ui, acc);
    let [x, y, w, h] = r;
    let cy = y + h / 2.0;
    match look {
        SwitchLook::Drop => {
            // the drop's front runs ahead and its back follows
            let (fast, slow) = (ui.ease(key + 1, target, 24.0), ui.ease(key + 2, target, 9.0));
            let at = |v: f32| x + h / 2.0 + v * (w - h);
            ui.fill(r, h / 2.0, mix(p.pale, p.acc, 0.3 * k), 1.0);
            let size = h / 2.0 - 6.0 + 1.0 * k;
            goo(ui, [at(slow), cy, size], [at(fast), cy, size], mix(p.grey, p.acc, k));
        }
        SwitchLook::Wave => {
            // off it is a straight line, on it comes alive
            let px = x + 4.0 + k * (w - 8.0);
            let ph = phase(ui, key + 1, hover);
            if x + w - px - 5.0 > 0.5 {
                ui.fill([px + 5.0, cy - 2.0, x + w - px - 5.0, 4.0], 2.0, p.pale, 1.0);
            }
            if k > 0.02 {
                wave(ui, x + 2.0, px - 4.0, cy, 5.0 * k, ph, 3.5, p.acc);
            }
            ui.fill([px - 3.0, y + 2.0, 6.0, h - 4.0], 3.0, mix(p.grey, p.acc, k), 1.0);
        }
        SwitchLook::Comb => {
            // a peak runs along the comb and the bars stay lit behind it
            for b in 0..7 {
                let bx = x + 4.0 + b as f32 * 6.0;
                let near = (-((bx - (x + 4.0 + k * (w - 8.0))) / 8.0).powi(2)).exp();
                let bh = 8.0 + 14.0 * near;
                let c = if bx <= x + k * w && k > 0.05 { p.acc } else { mix(p.pale, p.grey, near) };
                ui.fill([bx - 2.0, cy - bh / 2.0, 4.0, bh], 2.0, c, 1.0);
            }
        }
        SwitchLook::Beads => {
            ui.fill([x, cy - 1.0, w, 2.0], 1.0, p.pale, 1.0);
            for b in 0..3 {
                // the leading bead goes first
                let lead = if target > 0.5 { b } else { 2 - b };
                let v = ui.ease(key + 3 + b as u64, target, 9.0 + 6.0 * lead as f32);
                let bx = x + b as f32 * 10.0 + v * (w - 29.0);
                ui.fill([bx, y + 3.0, 9.0, h - 6.0], 4.5, mix(p.grey, p.acc, v), 1.0);
            }
        }
        SwitchLook::Orbit => {
            // a ring that draws itself, then the middle fills in
            let cx = x + w - h / 2.0;
            for s in 0..16 {
                let a = s as f32 / 16.0 * TAU - FRAC_PI_2;
                let lit = (k * 16.0 - s as f32).clamp(0.0, 1.0);
                dot(ui, cx + 10.0 * a.cos(), cy + 10.0 * a.sin(), 1.4 + 0.5 * lit, mix(p.grey, p.acc, lit));
            }
            dot(ui, cx, cy, 2.5 + 3.5 * k, mix(p.grey, p.acc, k));
        }
        _ => {
            // dots soak one by one, the last swells into the knob
            for b in 0..4 {
                let wet = (k * 4.0 - b as f32).clamp(0.0, 1.0);
                let bx = x + 5.0 + b as f32 * 10.5;
                let swell = if b == 3 { 3.0 * wet } else { 0.0 };
                dot(ui, bx, cy, 3.0 + 1.5 * wet + swell, mix(p.grey, p.acc, wet));
            }
        }
    }
}
