//! Memrium Design on one window: the tonal palette, elevation, the type scale, spacing, corners, motion and the controls,
//! all read from `chebrium::design` (see `docs/DESIGN.md`).
//!   cargo run -p chebrium --release --example design_demo               # a window
//!   cargo run -p chebrium --release --example design_demo -- out_dir    # design-light.png, design-dark.png
//! The window picks the accent and light or dark; `DEMO_DARK=1` starts dark.

use chebrium::app::{self, App, Config, Host};
use chebrium::canvas::Canvas;
use chebrium::design::{self, motion, radius, space, text, TabPill, Tonal, Variant};
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::stylesheet::Sheet;
use chebrium::ui::{Cursor, State, Ui};
use std::time::Instant;

const W: usize = 1480;
const H: usize = 800;
const ACCENTS: [[f32; 3]; 6] = [[0.23, 0.55, 1.0], [0.55, 0.38, 0.95], [0.93, 0.27, 0.55], [0.95, 0.45, 0.15], [0.16, 0.66, 0.42], [0.45, 0.47, 0.50]];

struct Demo {
    dark: usize,
    accent: usize,
    sync: bool,
    wifi: bool,
    check: bool,
    radio: usize,
    seg: usize,
    tabs: TabPill,
    tab: usize,
    volume: f32,
    name: String,
    /// one value and one switch per variant
    levels: [f32; 7],
    flags: [bool; 7],
    /// when the motion tracks were last started
    played: Option<Instant>,
}

impl Demo {
    fn new() -> Demo {
        Demo { dark: std::env::var_os("DEMO_DARK").is_some() as usize, accent: 0, sync: true, wifi: false, check: true, radio: 0, seg: 1, tabs: TabPill::default(), tab: 2, volume: 62.0, name: "Memrium".into(), levels: [62.0, 40.0, 70.0, 55.0, 60.0, 45.0, 66.0], flags: [true; 7], played: None }
    }
}

fn label(ui: &mut Ui<'_>, x: f32, y: f32, t: &str, style: (f32, bool), c: [f32; 3]) {
    ui.text(x, y, t, style.0, style.1, c, 1.0, Align::Left);
}

/// A card of the page with its heading; returns the left edge and the top of its content.
fn card(ui: &mut Ui<'_>, t: &Tonal, r: [f32; 4], title: &str) -> (f32, f32) {
    design::container(ui, t, r, radius::L);
    label(ui, r[0] + space::L, r[1] + space::XL + space::XS, title, text::TITLE, t.on_surface);
    (r[0] + space::L, r[1] + 48.0)
}

fn hex(c: [f32; 3]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", b(c[0]), b(c[1]), b(c[2]))
}

/// The third kind of action, which the toolkit has no widget for yet: a ring of `outline` and no fill.
fn outlined(ui: &mut Ui<'_>, t: &Tonal, r: [f32; 4], title: &str) {
    let hov = ui.hit(r);
    if hov {
        ui.want_cursor(Cursor::Pointer);
    }
    // the same corners as the other buttons
    let corner = ui.controls.radius(r[3] / 2.0);
    ui.fill(r, corner, t.outline, 1.0);
    let inner = [r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.0];
    ui.fill(inner, corner - 1.0, if hov { t.container_high } else { t.container }, 1.0);
    ui.text(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + 4.5, title, text::LABEL.0, false, t.primary, 1.0, Align::Center);
}

fn colours(ui: &mut Ui<'_>, t: &Tonal, r: [f32; 4]) {
    let (x, y) = card(ui, t, r, "Colour");
    let w = r[2] - 2.0 * space::L;
    // each swatch is a surface with the colour that is read on it
    let swatches = [
        ("primary", t.primary, t.on_primary),
        ("primary_container", t.primary_container, t.on_primary_container),
        ("surface", t.surface, t.on_surface),
        ("container", t.container, t.on_surface),
        ("container_high", t.container_high, t.on_surface),
        ("on_surface", t.on_surface, t.surface),
        ("on_surface_variant", t.on_surface_variant, t.surface),
        ("outline", t.outline, t.surface),
        ("outline_variant", t.outline_variant, t.on_surface),
    ];
    for (i, (name, c, on)) in swatches.iter().enumerate() {
        let s = [x, y + i as f32 * 40.0, w, 36.0];
        // a hairline, or `container` would vanish on its own card
        ui.fill([s[0] - 1.0, s[1] - 1.0, s[2] + 2.0, s[3] + 2.0], radius::S + 1.0, t.outline_variant, 1.0);
        ui.fill(s, radius::S, *c, 1.0);
        label(ui, s[0] + space::M, s[1] + 22.5, name, text::LABEL, *on);
        ui.text(s[0] + s[2] - space::M, s[1] + 22.5, &hex(*c), text::CAPTION.0, false, *on, 0.85, Align::Right);
    }
    let top = y + swatches.len() as f32 * 40.0 + space::XL;
    label(ui, x, top, "Elevation is told by tone, not shadow", text::CAPTION, t.on_surface_variant);
    let step = (w - 5.0 * space::XS) / 6.0;
    for level in 0..6u8 {
        let s = [x + level as f32 * (step + space::XS), top + space::M, step, 56.0];
        ui.fill([s[0] - 1.0, s[1] - 1.0, s[2] + 2.0, s[3] + 2.0], radius::S + 1.0, t.outline_variant, 1.0);
        ui.fill(s, radius::S, t.elevated(level), 1.0);
        ui.text(s[0] + step / 2.0, s[1] + 33.0, &level.to_string(), text::LABEL.0, true, t.on_surface, 1.0, Align::Center);
    }
}

fn scales(ui: &mut Ui<'_>, t: &Tonal, r: [f32; 4]) {
    let (x, y) = card(ui, t, [r[0], r[1], r[2], 300.0], "Type");
    let kinds = [("Display", text::DISPLAY), ("Headline", text::HEADLINE), ("Title", text::TITLE), ("Body", text::BODY), ("Label", text::LABEL), ("Caption", text::CAPTION)];
    let mut at = y;
    for (name, s) in kinds {
        at += s.0 + space::M;
        label(ui, x, at, name, s, t.on_surface);
        let note = format!("{} px{}", s.0, if s.1 { ", bold" } else { "" });
        ui.text(r[0] + r[2] - space::L, at, &note, text::CAPTION.0, false, t.on_surface_variant, 1.0, Align::Right);
    }

    let (x, y) = card(ui, t, [r[0], r[1] + 300.0 + space::L, r[2], 210.0], "Space, a 4 px grid");
    for (i, (name, v)) in [("XS", space::XS), ("S", space::S), ("M", space::M), ("L", space::L), ("XL", space::XL), ("XXL", space::XXL)].iter().enumerate() {
        let row = y + i as f32 * 25.0;
        label(ui, x, row + 14.0, name, text::LABEL, t.on_surface);
        ui.fill([x + 44.0, row + 3.0, *v * 6.0, 14.0], 4.0, t.primary, 1.0);
        ui.text(r[0] + r[2] - space::L, row + 14.0, &format!("{v} px"), text::CAPTION.0, false, t.on_surface_variant, 1.0, Align::Right);
    }

    let top = r[1] + 300.0 + 210.0 + 2.0 * space::L;
    let (x, y) = card(ui, t, [r[0], top, r[2], r[1] + r[3] - top], "Corners");
    let w = (r[2] - 2.0 * space::L - 3.0 * space::M) / 4.0;
    for (i, (name, rad)) in [("S 8", radius::S), ("M 14", radius::M), ("L 22", radius::L), ("pill", 32.0)].iter().enumerate() {
        let s = [x + i as f32 * (w + space::M), y + space::XS, w, 64.0];
        ui.fill(s, *rad, t.primary_container, 1.0);
        ui.text(s[0] + w / 2.0, s[1] + 36.5, name, text::LABEL.0, true, t.on_primary_container, 1.0, Align::Center);
    }
}

fn components(ui: &mut Ui<'_>, t: &Tonal, v: &mut Demo, r: [f32; 4]) {
    let (x, y) = card(ui, t, [r[0], r[1], r[2], 480.0], "Controls");
    let w = r[2] - 2.0 * space::L;
    let quiet = t.on_surface_variant;

    label(ui, x, y + 12.0, "Three kinds of action: filled, tonal, outlined", text::CAPTION, quiet);
    let bw = (w - 2.0 * space::S) / 3.0;
    ui.button([x, y + 22.0, bw, design::CONTROL], "Filled", true);
    ui.button([x + bw + space::S, y + 22.0, bw, design::CONTROL], "Tonal", false);
    outlined(ui, t, [x + 2.0 * (bw + space::S), y + 22.0, bw, design::CONTROL], "Outlined");

    label(ui, x, y + 88.0, "Switches and segments", text::CAPTION, quiet);
    ui.toggle(x, y + 102.0, &mut v.sync);
    ui.toggle(x + 56.0, y + 102.0, &mut v.wifi);
    ui.segmented([x + 124.0, y + 98.0, w - 124.0, design::CONTROL], &["Day", "Week", "Month"], &mut v.seg);

    label(ui, x, y + 164.0, "Check boxes and radio buttons", text::CAPTION, quiet);
    ui.checkbox(x, y + 178.0, "Sync", &mut v.check);
    for (i, name) in ["Icons", "List"].iter().enumerate() {
        let mut sel = v.radio;
        ui.radio(x + 130.0 + i as f32 * 100.0, y + 178.0, name, &mut sel, i);
        v.radio = sel;
    }

    label(ui, x, y + 232.0, &format!("Slider: rail {}, knob {}", design::RAIL, design::DOT), text::CAPTION, quiet);
    ui.slider([x, y + 244.0, w - 60.0, design::KNOB], &mut v.volume, 0.0, 100.0, "%");

    label(ui, x, y + 298.0, &format!("Field: {} px tall", design::CONTROL), text::CAPTION, quiet);
    ui.text_field([x, y + 310.0, w, design::CONTROL], "name", &mut v.name);

    label(ui, x, y + 376.0, "The chosen row takes primary_container", text::CAPTION, quiet);
    ui.fill([x, y + 386.0, w, design::TARGET], radius::S, t.primary_container, 1.0);
    ui.glyph(x + 20.0, y + 406.0, 16.0, "folder", t.on_primary_container, 1.0);
    label(ui, x + 40.0, y + 410.5, "Documents", text::BODY, t.on_primary_container);

    let top = r[1] + 480.0 + space::L;
    let (x, y) = card(ui, t, [r[0], top, r[2], r[1] + r[3] - top], "Motion, no bounce");
    if ui.button([r[0] + r[2] - space::L - 76.0, top + space::M, 76.0, 28.0], "Play", true) {
        v.played = Some(Instant::now());
    }
    let since = v.played.map(|p| p.elapsed().as_secs_f32() * 1000.0);
    for (i, (name, ms)) in [("FAST", motion::FAST), ("BASE", motion::BASE), ("SLOW", motion::SLOW)].iter().enumerate() {
        let row = y + space::M + i as f32 * 36.0;
        label(ui, x, row + 14.0, &format!("{name} {ms} ms"), text::CAPTION, t.on_surface);
        let rail = [x + 92.0, row + 4.0, w - 92.0, 12.0];
        ui.fill(rail, 6.0, t.container_high, 1.0);
        // ease out: fast at first, settling at the end
        let k = since.map_or(0.0, |s| 1.0 - (1.0 - (s / *ms as f32).min(1.0)).powi(3));
        ui.fill([rail[0] + k * (rail[2] - 20.0), row, 20.0, 20.0], 10.0, t.primary, 1.0);
    }
}

/// Every variant of the slider and the switch at once.
fn variants(ui: &mut Ui<'_>, t: &Tonal, v: &mut Demo, r: [f32; 4]) {
    let (x, y) = card(ui, t, r, "Variants");
    let w = r[2] - 2.0 * space::L;
    let step = (r[1] + r[3] - space::S - y) / Variant::ALL.len() as f32;
    for (i, variant) in Variant::ALL.into_iter().enumerate() {
        let top = y + i as f32 * step;
        label(ui, x, top + 18.0, variant.name(), text::LABEL, t.on_surface);
        ui.variant(variant, |ui| {
            ui.toggle(x + w - 44.0, top + 2.0, &mut v.flags[i]);
            ui.slider([x, top + 48.0, w - 56.0, design::KNOB], &mut v.levels[i], 0.0, 100.0, "%");
        });
    }
}

/// The sheet of `css`, parsed again only when the text changed.
fn leaked(css: String) -> &'static Sheet {
    thread_local!(static LAST: std::cell::RefCell<Option<(String, &'static Sheet)>> = Default::default());
    LAST.with_borrow_mut(|last| {
        if let Some((seen, sheet)) = last {
            if *seen == css {
                return *sheet;
            }
        }
        let (sheet, warnings) = Sheet::parse(&css);
        warnings.iter().for_each(|w| eprintln!("not understood: {w}"));
        let sheet: &'static Sheet = Box::leak(Box::new(sheet));
        *last = Some((css, sheet));
        sheet
    })
}

fn page(ui: &mut Ui<'_>, v: &mut Demo) {
    // the language's own look, whatever the desktop has chosen
    ui.dark = v.dark == 1;
    ui.accent = ACCENTS[v.accent];
    // `DEMO_STYLE=file.css` shows that style file, read again whenever it is saved
    ui.controls = match std::env::var("DEMO_STYLE").ok().and_then(|p| std::fs::read_to_string(p).ok()) {
        Some(css) => design::styled(leaked(css)),
        None => design::controls(),
    };
    let t = Tonal::new(ui.accent, ui.dark);
    ui.ink = t.on_surface;

    ui.fill([0.0, 0.0, W as f32, H as f32], 0.0, t.surface, 1.0);
    label(ui, space::XL, 46.0, "Memrium Design", text::HEADLINE, t.on_surface);
    label(ui, space::XL, 68.0, "One accent. Everything else is a tone of the surface.", text::BODY, t.on_surface_variant);
    for (i, c) in ACCENTS.iter().enumerate() {
        let dot = [W as f32 - 480.0 + i as f32 * design::TARGET, 24.0, design::TARGET, design::TARGET];
        let (cx, cy) = (dot[0] + 20.0, dot[1] + 20.0);
        if i == v.accent {
            ui.fill([cx - 16.0, cy - 16.0, 32.0, 32.0], 16.0, *c, 1.0);
            ui.fill([cx - 14.0, cy - 14.0, 28.0, 28.0], 14.0, t.surface, 1.0);
        }
        ui.fill([cx - 11.0, cy - 11.0, 22.0, 22.0], 11.0, *c, 1.0);
        if ui.hit(dot) {
            ui.want_cursor(Cursor::Pointer);
            if ui.click {
                v.accent = i;
            }
        }
    }
    ui.segmented([W as f32 - space::XL - 190.0, 27.0, 190.0, design::CONTROL], &["Light", "Dark"], &mut v.dark);
    let pages = [("layers", "Themes"), ("palette", "Colours"), ("sliders-horizontal", "Controls"), ("droplet", "Glass"), ("shapes", "Icons")];
    if let Some(i) = v.tabs.draw(ui, [0.0, 24.0, W as f32, TabPill::HEIGHT], &pages, v.tab) {
        v.tab = i;
    }

    let (y, h) = (88.0, H as f32 - 88.0 - space::XL);
    let w = (W as f32 - 2.0 * space::XL - 3.0 * space::L) / 4.0;
    colours(ui, &t, [space::XL, y, w, h]);
    scales(ui, &t, [space::XL + w + space::L, y, w, h]);
    components(ui, &t, v, [space::XL + 2.0 * (w + space::L), y, w, h]);
    variants(ui, &t, v, [space::XL + 3.0 * (w + space::L), y, w, h]);
}

impl App for Demo {
    fn draw(&mut self, ui: &mut Ui<'_>, _size: [f32; 2], host: &mut Host) {
        let (dark, accent) = (self.dark, self.accent);
        page(ui, self);
        // a style file being edited is looked at a few times a second
        if std::env::var_os("DEMO_STYLE").is_some() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            host.redraw = true;
        }
        // one more frame after a pick, and while the motion tracks run
        host.redraw |= (dark, accent) != (self.dark, self.accent) || self.played.is_some_and(|p| p.elapsed().as_millis() < motion::SLOW as u128 + 50);
    }
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        let mut cfg = Config::new("Memrium Design", "chebrium-design");
        cfg.size = (W as u32, H as u32);
        app::run(cfg, Demo::new());
        return;
    };
    let dir = std::path::PathBuf::from(arg);
    std::fs::create_dir_all(&dir).expect("output folder");
    for (dark, tag) in [(0, "light"), (1, "dark")] {
        let (mut st, mut gfx) = (State::default(), Gfx::new());
        let mut v = Demo::new();
        v.dark = dark;
        let mut buf = vec![0u8; W * H * 4];
        // the eased parts (switches, knobs) need a moment to arrive
        for _ in 0..40 {
            buf.iter_mut().for_each(|b| *b = 0);
            {
                let mut canvas = Canvas::new(&mut buf, W, H);
                let mut painter = SoftDraw::new(&mut canvas, &mut gfx);
                let dt = st.begin_frame();
                let mut ui = Ui::new(&mut painter, &mut st, Style::new(dark == 1, ACCENTS[0]), dt);
                page(&mut ui, &mut v);
                let seen = ui.edit_seen;
                st.end_frame(seen);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        // BGRA -> RGBA (the page is opaque)
        buf.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        let path = dir.join(format!("design-{tag}.png"));
        image::save_buffer(&path, &buf, W as u32, H as u32, image::ColorType::Rgba8).expect("write the picture");
        println!("{}", path.display());
    }
}
