//! The control textures side by side, with no window: one card per `ControlKind` (buttons, switches, a segmented picker, sliders, a field)
//! over a wallpaper-like backdrop, in light and dark.
//!   cargo run -p chebrium --release --example controls_gallery -- out_dir     # controls-light.png, controls-dark.png
//! Every card has the same layout: the shapes never change between textures, only what they are made of. Below the
//! controls: check boxes, radio buttons, list rows (one selected), round buttons (one on), a seek bar and a colour slider.
//!
//! `GALLERY_ONLY=pearl` renders just the card with that title (a part of it: `pearl` finds "Pearl", `mono - squircle` the squircle one) and
//! `GALLERY_SCALE=4` renders at four times the resolution: controls-light-pearl.png, controls-dark-pearl.png.
//! `GALLERY_ACCENT=0.95,0.45,0.15` picks the accent (default a blue).
//! `GALLERY_SET=flavours` shows `Mono` and its flavours (Halo, Edge, Aurora, Line, Tint), each as a pill and as a squircle.

use chebrium::canvas::Canvas;
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::{ControlKind, Controls, Flavour, Style};
use chebrium::ui::{State, Ui};
use std::time::Duration;

const CARD_W: f32 = 360.0;
const CARD_H: f32 = 560.0;
const GAP: f32 = 28.0;
const COLS: usize = 3;

/// (texture, title, note, roundness, corner smoothing): the last two are the shape; 1.0 / 0.0 is the pill the controls have had.
const NOTES: [(ControlKind, &str, &str, f32, f32); 12] = [
    (ControlKind::Keys, "Keys", "domed keys, sunk grooves (as it was)", 1.0, 0.0),
    (ControlKind::Flat, "Flat", "plain fills", 1.0, 0.0),
    (ControlKind::Glass, "Glass", "clear glass, bright rim, highlight", 1.0, 0.0),
    (ControlKind::Frost, "Frost", "matte plates, hairline, soft shadow", 1.0, 0.0),
    (ControlKind::Soft, "Soft", "clay pressed up from the surface", 1.0, 0.0),
    (ControlKind::Mono, "Mono", "ink and paper, the accent where it is on", 1.0, 0.0),
    (ControlKind::Pearl, "Pearl", "between Keys and Mono: white pearls, accent", 1.0, 0.0),
    (ControlKind::Keys, "Keys - squircle", "the same keys, corners bent in smoothly", 0.55, 1.0),
    (ControlKind::Mono, "Mono - squircle", "ink, paper and accent in a squircle", 0.55, 1.0),
    (ControlKind::Pearl, "Pearl - squircle", "pearls in a squircle", 0.55, 1.0),
    (ControlKind::Jelly, "Jelly", "the icon plates' jelly: accent and white", 1.0, 0.0),
    (ControlKind::Glass, "Glass - squircle", "clear glass in a squircle", 0.55, 1.0),
];

/// What one card shows: a texture (and a Mono flavour), its words and its shape.
#[derive(Clone)]
struct Spec {
    kind: ControlKind,
    flavour: Flavour,
    title: String,
    note: String,
    round: f32,
    smooth: f32,
}

fn textures() -> Vec<Spec> {
    NOTES.iter().map(|&(kind, title, note, round, smooth)| Spec { kind, flavour: Flavour::Plain, title: title.into(), note: note.into(), round, smooth }).collect()
}

/// Mono and its five flavours, as pills and then as squircles.
fn flavours() -> Vec<Spec> {
    let notes = [
        (Flavour::Plain, "Mono", "the reference: rings, pale beds, accent"),
        (Flavour::Halo, "Mono - Halo", "what is on glows in the accent"),
        (Flavour::Edge, "Mono - Edge", "hairlines lit from above"),
        (Flavour::Aurora, "Mono - Aurora", "the accent drifts in hue"),
        (Flavour::Line, "Mono - Line", "outlines only, accent solid"),
        (Flavour::Tint, "Mono - Tint", "the greys take a hint of the accent"),
    ];
    let mut out = Vec::new();
    for (round, smooth, tag) in [(1.0, 0.0, ""), (0.55, 1.0, " (squircle)")] {
        for (flavour, title, note) in notes {
            out.push(Spec { kind: ControlKind::Mono, flavour, title: format!("{title}{tag}"), note: note.into(), round, smooth });
        }
    }
    out
}

/// A backdrop like the wallpapers: a sky that warms towards the bottom, a sun and a hill, so that glass has something to show.
fn backdrop(ui: &mut Ui<'_>, dark: bool, w: f32, h: f32) {
    let (top, bottom) = if dark { ([0.10, 0.10, 0.24], [0.33, 0.14, 0.34]) } else { ([1.0, 0.72, 0.52], [0.98, 0.55, 0.62]) };
    ui.grad([0.0, 0.0, w, h], 0.0, top, bottom, 1.0);
    let sun = if dark { [0.75, 0.80, 1.0] } else { [1.0, 0.93, 0.55] };
    let k = (w / 1200.0).min(1.0).max(0.45);
    ui.fill([w - 250.0 * k, 30.0 * k, 170.0 * k, 170.0 * k], 85.0 * k, sun, 0.9);
    ui.fill([-120.0 * k, h - 150.0 * k, w * 0.7, 360.0 * k], 180.0 * k, if dark { [0.18, 0.12, 0.36] } else { [0.45, 0.32, 0.62] }, 0.9);
    ui.fill([w * 0.35, h - 110.0 * k, w * 0.8, 300.0 * k], 150.0 * k, if dark { [0.30, 0.15, 0.40] } else { [0.85, 0.40, 0.58] }, 0.9);
    ui.fill([w * 0.1, 120.0 * k, 340.0 * k, 120.0 * k], 60.0 * k, [1.0; 3], if dark { 0.06 } else { 0.35 });
}

struct Values {
    on: bool,
    off: bool,
    seg: usize,
    low: f32,
    high: f32,
    text: String,
    checks: [bool; 2],
    radio: usize,
    seek: f32,
    hue: f32,
}

impl Values {
    fn new() -> Values {
        Values { on: true, off: false, seg: 1, low: 35.0, high: 80.0, text: "Search".into(), checks: [true, false], radio: 1, seek: 0.42, hue: 0.62 }
    }
}

fn card(ui: &mut Ui<'_>, x: f32, y: f32, title: &str, note: &str, v: &mut Values) {
    // the window the card sits in: the desktop's glass, as in Settings
    let pane = if ui.dark { [0.12, 0.12, 0.16] } else { [1.0, 1.0, 1.0] };
    ui.fill([x - 16.0, y - 16.0, CARD_W + 32.0, CARD_H + 32.0], 26.0, pane, if ui.dark { 0.62 } else { 0.72 });
    ui.card([x, y, CARD_W, CARD_H], 18.0);
    let ink = ui.ink;
    ui.text_raw(x + 20.0, y + 36.0, title, 17.0, true, ink, 0.95, Align::Left);
    ui.text_raw(x + 20.0, y + 56.0, note, 11.5, false, ink, 0.58, Align::Left);

    let r1 = y + 76.0;
    ui.button([x + 20.0, r1, 98.0, 32.0], "Apply", true);
    ui.button([x + 126.0, r1, 92.0, 32.0], "Cancel", false);
    ui.icon_button([x + 226.0, r1, 114.0, 32.0], "settings", "Options", false);

    let r2 = r1 + 54.0;
    ui.toggle(x + 20.0, r2, &mut v.on);
    ui.toggle(x + 76.0, r2, &mut v.off);
    ui.segmented([x + 140.0, r2 - 3.0, 200.0, 30.0], &["Day", "Week", "Month"], &mut v.seg);

    let r3 = r2 + 52.0;
    ui.slider([x + 20.0, r3, 258.0, 20.0], &mut v.low, 0.0, 100.0, "%");
    ui.slider([x + 20.0, r3 + 36.0, 258.0, 20.0], &mut v.high, 0.0, 100.0, "%");

    ui.text_field([x + 20.0, r3 + 80.0, CARD_W - 40.0, 32.0], "search", &mut v.text);

    let r4 = r3 + 132.0;
    ui.checkbox(x + 20.0, r4, "Sync", &mut v.checks[0]);
    ui.checkbox(x + 100.0, r4, "Share", &mut v.checks[1]);
    for (i, l) in ["Day", "Night"].iter().enumerate() {
        let mut sel = v.radio;
        ui.radio(x + 190.0 + i as f32 * 80.0, r4, l, &mut sel, i);
        v.radio = sel;
    }

    let r5 = r4 + 38.0;
    for (i, name) in ["Documents", "Pictures", "Music"].iter().enumerate() {
        let row = [x + 14.0, r5 + i as f32 * 30.0, 180.0, 28.0];
        chebrium::widgets::list_row(ui, row, 8.0, 40_000 + i as u64, false, i == 1);
        ui.glyph(row[0] + 18.0, row[1] + 14.0, 15.0, ["folder", "image", "music"][i], ink, 0.85);
        ui.text_raw(row[0] + 34.0, row[1] + 18.5, name, 12.5, false, ink, 0.92, Align::Left);
    }
    use chebrium::widgets::{round_button, Round};
    for (i, icon) in ["shuffle", "repeat", "heart"].iter().enumerate() {
        round_button(ui, x + 230.0 + i as f32 * 42.0, r5 + 30.0, icon, Round::ink(34.0).on(i == 1));
    }

    let r6 = r5 + 106.0;
    chebrium::widgets::seek_bar(ui, [x + 20.0, r6, CARD_W - 40.0, 4.0], &mut v.seek, 1.0, None);
    // a rainbow: hue t, full saturation and value
    ui.gradient_slider([x + 20.0, r6 + 22.0, CARD_W - 40.0, 14.0], &mut v.hue, &|t| {
        let f = |n: f32| {
            let k = (n + t * 6.0) % 6.0;
            1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
        };
        [f(5.0), f(3.0), f(1.0)]
    });
    ui.text_raw(x + 20.0, r6 + 64.0, "Hover and press feel the same in every texture.", 11.0, false, ink, 0.5, Align::Left);
}

/// Draw `cards` (index in `NOTES`, cell column, cell row) on a `w` x `h` logical backdrop at `scale`, and save it.
fn render(dark: bool, accent: [f32; 3], specs: &[Spec], cards: &[(usize, usize, usize)], w: usize, h: usize, scale: f32, path: &std::path::Path) {
    let (mut st, mut gfx) = (State::default(), Gfx::new());
    let mut values: Vec<Values> = specs.iter().map(|_| Values::new()).collect();
    let (pw, ph) = ((w as f32 * scale) as usize, (h as f32 * scale) as usize);
    let mut buf = vec![0u8; pw * ph * 4];
    // the eased parts (switches, knobs) need a moment to arrive
    for _ in 0..40 {
        buf.iter_mut().for_each(|b| *b = 0);
        {
            let mut canvas = Canvas::new(&mut buf, pw, ph);
            let mut painter = SoftDraw::new(&mut canvas, &mut gfx).scaled(scale);
            let dt = st.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut st, Style::new(dark, accent), dt);
            backdrop(&mut ui, dark, w as f32, h as f32);
            let seen = ui.edit_seen;
            st.end_frame(seen);
        }
        for &(i, c, r) in cards {
            let Spec { kind, flavour, title, note, round, smooth } = specs[i].clone();
            let mut canvas = Canvas::new(&mut buf, pw, ph);
            let mut painter = SoftDraw::new(&mut canvas, &mut gfx).scaled(scale);
            let dt = st.begin_frame();
            let style = Style::new(dark, accent).with_controls(Controls { kind, round, flavour, ..Controls::default() });
            // (the smoothing of corners is the desktop's, set for the whole painter)
            chebrium::canvas::set_corner_smoothing(smooth);
            let mut ui = Ui::new(&mut painter, &mut st, style, dt);
            card(&mut ui, GAP + c as f32 * (CARD_W + GAP), GAP + r as f32 * (CARD_H + GAP), &title, &note, &mut values[i]);
            let seen = ui.edit_seen;
            st.end_frame(seen);
            chebrium::canvas::set_corner_smoothing(0.0);
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    // premultiplied BGRA -> straight RGBA
    let mut rgba = buf.clone();
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as f32 / 255.0;
        if a > 0.0 {
            for c in 0..3 {
                p[c] = (p[c] as f32 / a).round().min(255.0) as u8;
            }
        }
        p.swap(0, 2);
    }
    image::save_buffer(path, &rgba, pw as u32, ph as u32, image::ColorType::Rgba8).expect("write the picture");
    println!("{}", path.display());
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).expect("output folder");
    let accent = std::env::var("GALLERY_ACCENT")
        .ok()
        .and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            (n.len() == 3).then(|| [n[0], n[1], n[2]])
        })
        .unwrap_or([0.23, 0.55, 1.0]);
    let scale: f32 = std::env::var("GALLERY_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let specs = if std::env::var("GALLERY_SET").is_ok_and(|v| v == "flavours") { flavours() } else { textures() };
    let set = if std::env::var("GALLERY_SET").is_ok_and(|v| v == "flavours") { "flavours-" } else { "" };
    match std::env::var("GALLERY_ONLY") {
        Ok(name) => {
            let name = name.to_lowercase();
            let Some(i) = specs.iter().position(|n| n.title.to_lowercase() == name).or_else(|| specs.iter().position(|n| n.title.to_lowercase().contains(&name))) else {
                eprintln!("no card called {name}");
                return;
            };
            let slug: String = specs[i].title.to_lowercase().replace(" - ", "-").replace(" (squircle)", "-squircle").replace(' ', "-");
            let (w, h) = ((CARD_W + 2.0 * GAP) as usize, (CARD_H + 2.0 * GAP) as usize);
            for (dark, tag) in [(false, "light"), (true, "dark")] {
                render(dark, accent, &specs, &[(i, 0, 0)], w, h, scale, &dir.join(format!("controls-{tag}-{slug}.png")));
            }
        }
        Err(_) => {
            let rows = specs.len().div_ceil(COLS);
            let (w, h) = ((COLS as f32 * CARD_W + (COLS as f32 + 1.0) * GAP) as usize, (rows as f32 * CARD_H + (rows as f32 + 1.0) * GAP) as usize);
            let all: Vec<(usize, usize, usize)> = (0..specs.len()).map(|i| (i, i % COLS, i / COLS)).collect();
            for (dark, tag) in [(false, "light"), (true, "dark")] {
                render(dark, accent, &specs, &all, w, h, scale, &dir.join(format!("controls-{set}{tag}.png")));
            }
        }
    }
}
