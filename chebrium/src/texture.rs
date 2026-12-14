//! Materials drawn by hand: jelly (window buttons, a program's main button), soft shadows and the colour maths. How a
//! theme makes its surfaces is in `boxes`.

use crate::ui::Ui;

const BLACK: [f32; 3] = [0.0; 3];

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn inset(r: [f32; 4], d: f32) -> [f32; 4] {
    [r[0] + d, r[1] + d, (r[2] - 2.0 * d).max(0.0), (r[3] - 2.0 * d).max(0.0)]
}

/// A soft shadow: a few shapes, each a little bigger and fainter than the last, so the edge fades without a blur.
pub(crate) fn shadow(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, dx: f32, dy: f32, blur: f32, colour: [f32; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    // (enough of them that the steps do not show, also when the picture is blown up)
    let layers = (blur * 1.2).ceil().clamp(4.0, 10.0) as usize;
    for i in 0..layers {
        let g = blur * (i + 1) as f32 / layers as f32;
        ui.fill([r[0] + dx - g, r[1] + dy - g, r[2] + 2.0 * g, r[3] + 2.0 * g], radius + g, colour, alpha / layers as f32);
    }
}

/// Jelly in colour `c`, measured from the plates of the Memrium icons (`examples/jelly_disc.rs` in the desktop renders one
/// with the icon renderer, `examples/jelly_compare.rs` here measures how close this is). No shadow. `c` is the colour in
/// the middle; the plates' rule, from all of their gradients, in OKLCH from top to bottom: lightness falls by 0.224,
/// chroma grows by 1.15, hue turns 4.3° (Endorphin's own plate). Round it a rim (1.4 pixels and 1 % of its height) that fades into the body, coloured
/// against the body under it: lighter and paler at the top, deeper at the sides, light coming through at the bottom.
/// `wash` (0..1, the pointer on it) lights it a little.
pub fn jelly(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, c: [f32; 3], wash: f32) {
    let px = ui.dev_px(1.0);
    for l in jelly_layers(r, radius, c, wash, px, ui.dark, ui.ink, 64) {
        if let Some([y0, y1]) = l.band {
            ui.push_clip([r[0] - px, y0, r[2] + 2.0 * px, y1 - y0]);
        }
        if l.top == l.bottom {
            ui.fill(l.rect, l.radius, l.top, l.alpha);
        } else {
            ui.grad(l.rect, l.radius, l.top, l.bottom, l.alpha);
        }
        if l.band.is_some() {
            ui.pop_clip();
        }
    }
}

/// One layer of jelly for a renderer of its own (the desktop's window buttons): a rounded rectangle with a gradient from
/// top to bottom, drawn in order; `band` cuts it to the rows from `band[0]` to `band[1]`.
#[derive(Clone, Copy, Debug)]
pub struct JellyLayer {
    pub rect: [f32; 4],
    pub radius: f32,
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    pub alpha: f32,
    pub band: Option<[f32; 2]>,
}

/// What [`jelly`] draws, as layers: `px` is one device pixel in the units of `r`, `dark` and `ink` the page it lies on,
/// `max_bands` how finely the rim follows its colour round (64 for a program; a few where layers are dear).
pub fn jelly_layers(r: [f32; 4], radius: f32, c: [f32; 3], wash: f32, px: f32, dark: bool, ink: [f32; 3], max_bands: usize) -> Vec<JellyLayer> {
    // (the body is one flat colour: only the rim turns through colours)
    layers(r, radius, c, c, true, wash, px, dark, ink, max_bands)
}

/// Jelly's chromatic rim round a body of one flat colour `c` (no gradient): the rim is worked out from `tint` (a
/// body that has some colour, so the rim turns through hues even when `c` is grey).
pub fn jelly_rim_layers(r: [f32; 4], radius: f32, c: [f32; 3], tint: [f32; 3], wash: f32, px: f32, dark: bool, ink: [f32; 3], max_bands: usize) -> Vec<JellyLayer> {
    layers(r, radius, c, tint, true, wash, px, dark, ink, max_bands)
}

fn layers(r: [f32; 4], radius: f32, c: [f32; 3], tint: [f32; 3], flat: bool, wash: f32, px: f32, dark: bool, ink: [f32; 3], max_bands: usize) -> Vec<JellyLayer> {
    let mut out = Vec::new();
    let h = r[3].max(1.0);
    let (top, bottom) = jelly_body(tint, 0.03 * wash);
    // pale jelly has a hairline round it, as the icons' white plate stands off a white page by its own edge
    if 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] > 0.8 {
        let line = if dark { BLACK } else { ink };
        out.push(JellyLayer { rect: [r[0] - px, r[1] - px, r[2] + 2.0 * px, r[3] + 2.0 * px], radius: radius + px, top: line, bottom: line, alpha: if dark { 0.35 } else { 0.16 }, band: None });
    }
    // the rim: bands of the shape, each the rim colour at its height, the body over them leaves only the edge
    // (on the plates it is nearly two pixels on a small icon, nearly four on a big one)
    let e = 1.4 * px + 0.0102 * h;
    // (a band every two and a half pixels: the rim turns fast near the top and the bottom)
    let bands = ((h / px / 2.5) as usize).clamp(4, max_bands.max(2));
    let snap = |y: f32| (y / px).round() * px;
    for i in 0..bands {
        // (the first and the last band reach past the shape: its edge pixels are only partly inside it)
        let y0 = if i == 0 { r[1] - px } else { snap(r[1] + h * i as f32 / bands as f32) };
        let y1 = if i + 1 == bands { r[1] + h + px } else { snap(r[1] + h * (i + 1) as f32 / bands as f32) };
        if y1 <= y0 {
            continue;
        }
        let t = (((y0 + y1) / 2.0 - r[1]) / h).clamp(0.0, 1.0);
        let rim = jelly_rim(mix(top, bottom, t), t);
        out.push(JellyLayer { rect: r, radius, top: rim, bottom: rim, alpha: 1.0, band: Some([y0, y1]) });
    }
    // the body over it in three steps, so the rim fades into it as on the plate (all of it in the outer half of `e`, 60 %
    // in the next quarter, 20 % in the last); the body's gradient runs over the whole height, as the plate's does
    for (step, alpha) in [(0.47, 0.4), (0.735, 0.667), (1.0, 1.0)] {
        let i = e * step;
        let (bt, bb) = if flat { (c, c) } else { (mix(top, bottom, i / h), mix(top, bottom, 1.0 - i / h)) };
        out.push(JellyLayer { rect: inset(r, i), radius: (radius - i).max(0.0), top: bt, bottom: bb, alpha, band: None });
    }
    out
}

/// The top and bottom of jelly whose middle is `c` (in sRGB, as a gradient is drawn), `lift` lighter.
fn jelly_body(c: [f32; 3], lift: f32) -> ([f32; 3], [f32; 3]) {
    let ends = |m: [f32; 3]| {
        let [l, ch, hue] = oklch(m);
        // pale jelly (a knob, a neutral button) is the icons' white plate: a shorter fall, no colour of its own to deepen
        let span = 0.224 * (1.0 - 0.55 * ((l - 0.75) / 0.2).clamp(0.0, 1.0));
        let k = 1.15f32.sqrt();
        let turn = 4.3f32.to_radians() / 2.0;
        (from_oklch([l + span / 2.0 + lift, ch / k, hue + turn]), from_oklch([l - span / 2.0 + lift, ch * k, hue - turn]))
    };
    // the rule holds round the middle in OKLab; find the middle there whose drawn gradient has `c` half way down
    let want = c.map(|v| (v + lift * 0.8).clamp(0.0, 1.0));
    let mut m = want;
    for _ in 0..4 {
        let (t, b) = ends(m);
        for i in 0..3 {
            m[i] = (m[i] + want[i] - (t[i] + b[i]) / 2.0).clamp(0.0, 1.0);
        }
    }
    ends(m)
}

/// The rim over jelly whose body is `body` at height `t` (0 top .. 1 bottom), as measured on the icon plate.
fn jelly_rim(body: [f32; 3], t: f32) -> [f32; 3] {
    // (t, lightness added, chroma times, hue turned in degrees)
    // (every 15° round Endorphin's round plate)
    const STOPS: [(f32, f32, f32, f32); 13] = [
        (0.0, 0.043, 0.85, -3.4),
        (0.022, 0.045, 0.85, -3.9),
        (0.072, 0.033, 0.94, -2.3),
        (0.150, 0.025, 1.04, -0.8),
        (0.253, 0.006, 1.11, 1.0),
        (0.372, -0.013, 1.15, 3.1),
        (0.500, -0.022, 1.14, 4.4),
        (0.628, -0.012, 1.12, 4.3),
        (0.747, 0.023, 1.10, 0.8),
        (0.850, 0.068, 1.10, -3.5),
        (0.928, 0.094, 1.09, -6.6),
        (0.978, 0.134, 1.07, -10.7),
        (1.0, 0.149, 1.05, -12.3),
    ];
    let mut s = STOPS[0];
    for w in STOPS.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t >= a.0 {
            let k = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            s = (t, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k, a.3 + (b.3 - a.3) * k);
        }
    }
    let [l, ch, hue] = oklch(body);
    from_oklch([l + s.1, ch * s.2, hue + s.3.to_radians()])
}

/// sRGB to OKLCH (lightness, chroma, hue in radians).
pub(crate) fn oklch(c: [f32; 3]) -> [f32; 3] {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let [r, g, b] = c.map(lin);
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let lab = [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s];
    [lab[0], lab[1].hypot(lab[2]), lab[2].atan2(lab[1])]
}

/// OKLCH to sRGB, each channel clamped.
pub(crate) fn from_oklch([l, ch, hue]: [f32; 3]) -> [f32; 3] {
    let (a, b) = (ch * hue.cos(), ch * hue.sin());
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let lin = [4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_, -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_, -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_];
    lin.map(|v| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    })
}
