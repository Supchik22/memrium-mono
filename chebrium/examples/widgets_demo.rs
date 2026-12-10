//! A tour of the widgets on one window-sized card, no window needed: buttons, check boxes, radio buttons, switches,
//! a segmented picker, sliders, text / password / number fields, a list with selection and a scroll bar.
//!   cargo run -p chebrium --release --example widgets_demo -- out_dir     # widgets-light.png, widgets-dark.png
//! With no folder given it opens as a real window (run it inside the session or a nested compositor).
//! `DEMO_SCALE=2` renders at twice the resolution; `DEMO_ACCENT=0.95,0.45,0.15` picks the accent; `DEMO_CONTROLS=jelly`
//! picks the control texture, `DEMO_SWITCH=handle` the switch look, `DEMO_BACKDROP=ocean` the sky, `DEMO_DARK=1` the dark look (both can also be picked in the window) (`keys`, `glass`, `mono`, `pearl`, `jelly` ...); `DEMO_MENU=1` draws the context menu open,
//! with the pointer on its second row.

use chebrium::app::{self, App, Config, Host, Modifiers, PointerEvt, PointerKind};
use chebrium::appmenu::{Item, Menu};
use chebrium::input::{Key, KeyMods};
use chebrium::popmenu::{self, Outcome, PopMenu};
use chebrium::canvas::Canvas;
use chebrium::draw::Align;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::{State, Ui};

const W: usize = 1260;
/// the width of the side panel with the pickers
const PANEL: f32 = 390.0;
const H: usize = 560;

struct Values {
    checks: [bool; 4],
    radio: usize,
    on: bool,
    off: bool,
    seg: usize,
    volume: f32,
    bright: f32,
    name: String,
    pass: String,
    number: f32,
    row: usize,
    scroll: f32,
    /// what the last menu entry did, and the sort order the drop-down shows
    status: String,
    sort: usize,
    reverse: bool,
    /// where `window` put the drop-down button and the list, and whether the button was pressed this frame
    drop_rect: [f32; 4],
    drop_clicked: bool,
    list_rect: [f32; 4],
    /// the texture and the switch look being shown (the pickers at the top)
    tex: usize,
    sw: usize,
    /// the backdrop behind the window, and light (0) or dark (1)
    bg: usize,
    night: usize,
    /// the look chosen for each of `chebrium::style::PARTS`
    parts: [usize; 5],
    /// Memrium Design: its controls and its tonal colours instead of the picked ones
    design: usize,
    /// 0 glass, 1 jelly plates
    jelly: usize,
    /// how solid the glass plates are (0 clear .. 100 nearly opaque)
    plate: f32,
}

const BACKDROPS: [&str; 7] = ["Sunset", "Ocean", "Forest", "Paper", "Night", "White", "Black"];

const TEXTURES: [&str; 4] = ["Keys", "Flat", "Mono", "Jelly"];
const SWITCHES: [&str; 5] = ["Texture", "Classic", "Handle", "Ring", "Tick"];

fn backdrop(ui: &mut Ui<'_>, dark: bool, which: usize) {
    // (top, bottom, the sun / moon, the hill): a few skies to see the glass and the translucent parts over
    let (top, bottom, orb, hill) = match which {
        0 if dark => ([0.10, 0.10, 0.24], [0.33, 0.14, 0.34], [0.75, 0.80, 1.0], [0.18, 0.12, 0.36]),
        0 => ([1.0, 0.72, 0.52], [0.98, 0.55, 0.62], [1.0, 0.93, 0.55], [0.45, 0.32, 0.62]),
        1 => ([0.55, 0.85, 0.98], [0.10, 0.45, 0.78], [1.0, 1.0, 0.85], [0.05, 0.25, 0.50]),
        2 => ([0.78, 0.92, 0.62], [0.16, 0.50, 0.38], [1.0, 0.97, 0.72], [0.07, 0.30, 0.24]),
        3 => ([0.96, 0.95, 0.92], [0.88, 0.86, 0.82], [0.99, 0.98, 0.95], [0.80, 0.78, 0.74]),
        4 => ([0.02, 0.02, 0.05], [0.07, 0.07, 0.14], [0.55, 0.60, 0.75], [0.04, 0.04, 0.09]),
        // plain: nothing behind the window but the colour
        5 => ([1.0; 3], [1.0; 3], [1.0; 3], [1.0; 3]),
        _ => ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]),
    };
    ui.grad([0.0, 0.0, W as f32, H as f32], 0.0, top, bottom, 1.0);
    ui.fill([W as f32 - 220.0, 20.0, 150.0, 150.0], 75.0, orb, 0.9);
    ui.fill([-100.0, H as f32 - 120.0, W as f32 * 0.7, 320.0], 160.0, hill, 0.9);
}

/// A plate of jelly glass: the glass (it still blurs and bends what is behind), then the accent poured over it, light at the
/// top and deep at the bottom, a bright line along the top rim, light coming through the lower edge, and a soft shadow in its
/// own colour under it.
fn jelly_glass(ui: &mut Ui<'_>, r: [f32; 4], radius: f32, accent: [f32; 3]) {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    for (g, a) in [(18.0, 0.05), (11.0, 0.07), (5.0, 0.09)] {
        ui.fill([r[0] - g, r[1] - g + 8.0, r[2] + 2.0 * g, r[3] + 2.0 * g], radius + g, accent, a);
    }
    ui.glass(r, radius, 1.0);
    ui.grad(r, radius, mix(accent, [1.0; 3], 0.55), mix(accent, [0.0; 3], 0.18), 0.40);
    // the lower edge lets light through
    ui.grad([r[0] + 3.0, r[1] + r[3] - radius, r[2] - 6.0, radius - 3.0], radius * 0.7, mix(accent, [1.0; 3], 0.0), mix(accent, [1.0; 3], 0.6), 0.22);
    // the lit rim along the top
    ui.fill([r[0] + radius * 0.8, r[1] + 2.0, r[2] - radius * 1.6, 1.6], 0.8, [1.0; 3], 0.75);
}

/// The side panel: one picker for each thing a theme is made of.
fn panel(ui: &mut Ui<'_>, v: &mut Values, x: f32, y: f32, w: f32, h: f32) {
    let ink = ui.ink;
    if v.jelly == 1 {
        let acc = ui.accent;
        jelly_glass(ui, [x, y, w, h], 22.0, acc);
    } else {
        ui.glass([x, y, w, h], 22.0, 1.0);
    }
    ui.text(x + 20.0, y + 34.0, "Theme", 17.0, true, ink, 0.95, Align::Left);
    ui.segmented([x + w - 20.0 - 250.0, y + 16.0, 250.0, 26.0], &["Custom", "Design", "Adwaita"], &mut v.design);
    let mut rows: Vec<(String, Vec<String>, usize)> = vec![("Texture".into(), TEXTURES.iter().map(|s| s.to_string()).collect(), v.tex), ("Switches".into(), SWITCHES.iter().map(|s| s.to_string()).collect(), v.sw), ("Background".into(), BACKDROPS.iter().map(|s| s.to_string()).collect(), v.bg)];
    for (i, p) in chebrium::style::PARTS.iter().enumerate() {
        rows.push((p.1.to_string(), p.2.iter().map(|l| l.1.to_string()).collect(), v.parts[i]));
    }
    let step = (h - 66.0) / rows.len() as f32;
    for (i, (title, names, mut sel)) in rows.into_iter().enumerate() {
        let ry = y + 52.0 + i as f32 * step;
        ui.text(x + 20.0, ry + 8.0, &title, 11.0, true, ink, 0.55, Align::Left);
        let labels: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        ui.segmented([x + 14.0, ry + 14.0, w - 28.0, 24.0], &labels, &mut sel);
        match i {
            0 => v.tex = sel,
            1 => v.sw = sel,
            2 => v.bg = sel,
            n => v.parts[n - 3] = sel,
        }
    }
}

fn window(ui: &mut Ui<'_>, v: &mut Values) {
    let (x0, y0, w, h) = (30.0, 30.0, W as f32 - 60.0 - PANEL, H as f32 - 60.0);
    // light or dark is the picker's, not the desktop's
    ui.dark = v.night == 1;
    ui.ink = if ui.dark { [0.95, 0.96, 0.99] } else { [0.10, 0.12, 0.18] };
    // what is shown is what the pickers say (the desktop's own look is not used in this window)
    ui.controls.kind = chebrium::style::ControlKind::parse(&TEXTURES[v.tex].to_lowercase());
    let tonal = chebrium::design::Tonal::new(ui.accent, ui.dark);
    ui.controls.switch = chebrium::style::SwitchLook::parse(&SWITCHES[v.sw].to_lowercase());
    for i in 0..5 {
        ui.controls.parts[i] = v.parts[i] as u8;
    }
    if v.design == 1 {
        let d = chebrium::design::controls();
        ui.controls = d;
        ui.ink = tonal.on_surface;
    }
    if v.design == 2 {
        ui.controls = chebrium::design::adwaita_controls();
        ui.accent = chebrium::design::Tonal::adwaita(ui.dark).primary;
        ui.ink = chebrium::design::Tonal::adwaita(ui.dark).on_surface;
    }
    let ink = ui.ink;
    // how solid the glass is: the theme's tint, made denser
    let mut gl = chebrium::canvas::glass_look();
    let a = 0.10 + 0.82 * (v.plate / 100.0);
    gl.tint = if ui.dark { [0.09, 0.09, 0.09, a] } else { [0.98, 0.98, 0.98, a] };
    if v.design == 2 {
        // libadwaita's windows are solid: the colour of its window, no glass
        let w = chebrium::design::Tonal::adwaita(ui.dark).surface;
        gl.tint = [w[0], w[1], w[2], 1.0];
    }
    gl.dark = ui.dark;
    chebrium::canvas::set_glass_look(gl);
    // the plate between the backdrop and the widgets is glass: it blurs and bends what is behind it
    let plate_radius = if v.design == 1 { chebrium::design::radius::L } else { 22.0 };
    if v.jelly == 1 {
        let acc = ui.accent;
        jelly_glass(ui, [x0, y0, w, h], plate_radius, acc);
    } else {
        ui.glass([x0, y0, w, h], plate_radius, 1.0);
    }
    ui.text(x0 + 28.0, y0 + 42.0, "Widgets", 22.0, true, ink, 0.97, Align::Left);
    ui.text(x0 + 28.0, y0 + 62.0, "Everything chebrium draws, in one place", 12.0, false, ink, 0.55, Align::Left);
    let (c1, c2) = (x0 + 28.0, x0 + w / 2.0 + 8.0);
    let cw = w / 2.0 - 44.0;
    ui.segmented([c1 + 130.0, y0 + 24.0, 130.0, 24.0], &["Light", "Dark"], &mut v.night);
    ui.text(c1 + 290.0, y0 + 40.0, "Glass", 11.0, true, ink, 0.5, Align::Left);
    ui.slider([c1 + 330.0, y0 + 26.0, 160.0, 20.0], &mut v.plate, 0.0, 100.0, "%");
    ui.segmented([c1 + 560.0, y0 + 24.0, 150.0, 24.0], &["Glass", "Jelly"], &mut v.jelly);
    // ---- left column
    ui.section(c1, y0 + 100.0, "BUTTONS");
    ui.button([c1, y0 + 112.0, 96.0, 32.0], "Apply", true);
    ui.button([c1 + 104.0, y0 + 112.0, 96.0, 32.0], "Cancel", false);
    ui.icon_button([c1 + 208.0, y0 + 112.0, 116.0, 32.0], "settings", "Options", false);

    ui.section(c1, y0 + 176.0, "CHECK BOXES");
    for (i, l) in ["Show hidden files", "Open folders in tabs", "Preview on hover", "Ask before deleting"].iter().enumerate() {
        ui.checkbox(c1 + (i % 2) as f32 * 190.0, y0 + 190.0 + (i / 2) as f32 * 30.0, l, &mut v.checks[i]);
    }

    ui.section(c1, y0 + 270.0, "RADIO BUTTONS");
    for (i, l) in ["Icons", "List", "Columns"].iter().enumerate() {
        let mut sel = v.radio;
        ui.radio(c1 + i as f32 * 110.0, y0 + 284.0, l, &mut sel, i);
        v.radio = sel;
    }

    ui.section(c1, y0 + 332.0, "SWITCHES AND SEGMENTS");
    ui.toggle(c1, y0 + 346.0, &mut v.on);
    ui.toggle(c1 + 56.0, y0 + 346.0, &mut v.off);
    ui.segmented([c1 + 124.0, y0 + 343.0, 200.0, 30.0], &["Day", "Week", "Month"], &mut v.seg);

    ui.section(c1, y0 + 404.0, "SLIDERS");
    ui.slider([c1, y0 + 420.0, cw - 60.0, 20.0], &mut v.volume, 0.0, 100.0, "%");
    ui.slider([c1, y0 + 454.0, cw - 60.0, 20.0], &mut v.bright, 0.0, 100.0, "%");

    // ---- right column
    ui.section(c2, y0 + 100.0, "TEXT FIELDS");
    ui.text_field([c2, y0 + 112.0, cw, 32.0], "name", &mut v.name);
    ui.password_field([c2, y0 + 152.0, cw, 32.0], "pass", &mut v.pass);
    ui.row(c2, y0 + 208.0, "Number field");
    ui.number_field([c2 + cw - 120.0, y0 + 192.0, 120.0, 30.0], "num", &mut v.number, 0.0, 100.0, "px");

    ui.section(c2, y0 + 270.0, "LIST  (right-click for a menu)");
    let sorts = ["Name", "Date", "Size"];
    v.drop_rect = [c2 + cw - 150.0, y0 + 254.0, 150.0, 26.0];
    v.drop_clicked = ui.button([v.drop_rect[0], v.drop_rect[1], v.drop_rect[2], v.drop_rect[3]], &format!("Sort: {}", sorts[v.sort]), false);
    let ink = ui.ink;
    ui.glyph(v.drop_rect[0] + v.drop_rect[2] - 18.0, v.drop_rect[1] + 13.0, 13.0, "chevron-down", ink, 0.7);
    let list = [c2, y0 + 284.0, cw, 190.0];
    chebrium::widgets::well(ui, list, 12.0);
    let names = ["Documents", "Downloads", "Music", "Pictures", "Videos", "Projects", "Backups", "Notes", "Archive", "Games", "Work", "Travel"];
    v.list_rect = list;
    const ROW_H: f32 = 32.0;
    // the wheel and the touchpad scroll it and the view glides to where it is going; the bar is the toolkit's
    let sc = chebrium::widgets::scroll_area(ui, [list[0], list[1] + 4.0, list[2], list[3] - 8.0], names.len() as f32 * ROW_H + 4.0, &mut v.scroll);
    // the pale wash under the pointer, row by row, easing in and out
    for i in sc.rows(ROW_H, names.len()) {
        let r = [list[0] + 6.0, sc.y(2.0 + i as f32 * ROW_H), list[2] - 6.0 - chebrium::widgets::BAR_ZONE, ROW_H - 2.0];
        let hov = sc.hit(ui, r);
        chebrium::widgets::list_row(ui, r, 8.0, 30_000 + i as u64, hov && v.row != i, false);
    }
    // the selection is one accent bar that glides from row to row (and moves with the scrolling)
    let top = ui.ease(0x11A7, 2.0 + v.row as f32 * ROW_H, 20.0);
    let accent = ui.accent;
    chebrium::widgets::selection_bar(ui, [list[0] + 6.0, sc.y(top), list[2] - 6.0 - chebrium::widgets::BAR_ZONE, ROW_H - 2.0], 8.0, accent, 1.0);
    for (i, n) in names.iter().enumerate().take(sc.rows(ROW_H, names.len()).end).skip(sc.rows(ROW_H, names.len()).start) {
        let r = [list[0] + 6.0, sc.y(2.0 + i as f32 * ROW_H), list[2] - 6.0 - chebrium::widgets::BAR_ZONE, ROW_H - 2.0];
        // the label turns white as the bar arrives under it
        let near = (1.0 - ((top - (2.0 + i as f32 * ROW_H)).abs() / ROW_H)).clamp(0.0, 1.0);
        let col = [ink[0] + (1.0 - ink[0]) * near, ink[1] + (1.0 - ink[1]) * near, ink[2] + (1.0 - ink[2]) * near];
        ui.glyph(r[0] + 18.0, r[1] + 15.0, 15.0, "folder", col, 0.85);
        ui.text(r[0] + 36.0, r[1] + 20.0, n, 13.0, false, col, 0.95, Align::Left);
        if ui.click && sc.hit(ui, r) {
            v.row = i;
        }
    }
    sc.end(ui);
    panel(ui, v, x0 + w + 16.0, y0, PANEL - 16.0, h);
    ui.text(x0 + 28.0, y0 + h - 8.0, &format!("Last menu choice: {}", v.status), 12.0, false, ink, 0.6, Align::Left);
}

struct Demo {
    v: Values,
    menu: Option<PopMenu>,
}

const SORT_BASE: u32 = 1;
const REVERSE: u32 = 4;

/// The sort entries, with the current one ticked: used by the drop-down and by the View menu of the desktop's bar.
fn sort_items(v: &Values) -> Vec<Item> {
    let mut items: Vec<Item> = ["Name", "Date", "Size"].iter().enumerate().map(|(i, n)| Item::new(SORT_BASE + i as u32, *n).checked(v.sort == i)).collect();
    items.push(Item::sep());
    items.push(Item::new(REVERSE, "Reverse order").checked(v.reverse));
    items
}

/// What a right click on the list offers: plain entries with keys, a submenu, a red one.
fn context_items() -> Vec<Item> {
    vec![
        Item::new(10, "Open").key("Enter").icon("folder"),
        Item::new(11, "Open in new tab").key("Ctrl+T"),
        Item::new(12, "Rename").key("F2"),
        Item::sep(),
        Item::parent("Copy as", vec![Item::new(13, "Path"), Item::new(14, "Name"), Item::new(15, "Link")]),
        Item::new(16, "Properties").key("Alt+Enter"),
        Item::sep(),
        Item::new(17, "Move to Trash").key("Del").danger(),
    ]
}

impl Demo {
    fn chosen(&mut self, id: u32) {
        let v = &mut self.v;
        v.status = match id {
            1..=3 => {
                v.sort = (id - SORT_BASE) as usize;
                format!("sort by {}", ["name", "date", "size"][v.sort])
            }
            REVERSE => {
                v.reverse = !v.reverse;
                format!("reverse order {}", if v.reverse { "on" } else { "off" })
            }
            10 => "Open".into(),
            11 => "Open in new tab".into(),
            12 => "Rename".into(),
            13 => "Copy as path".into(),
            14 => "Copy as name".into(),
            15 => "Copy as link".into(),
            16 => "Properties".into(),
            17 => "Move to Trash".into(),
            20 => "File > New window".into(),
            21 => "File > Close".into(),
            n => format!("entry {n}"),
        };
    }
}

impl App for Demo {
    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let dark = self.v.night == 1;
        // an open menu is over everything: the widgets under it do not see the pointer
        let held = self.menu.as_ref().map(|_| popmenu::shield(ui));
        backdrop(ui, dark, self.v.bg);
        window(ui, &mut self.v);
        if held.is_none() && self.v.drop_clicked {
            let r = self.v.drop_rect;
            self.menu = Some(PopMenu::new([r[0], r[1] + r[3] + 4.0], sort_items(&self.v)));
        }
        if let (Some(m), Some(held)) = (self.menu.as_mut(), held) {
            match m.draw(ui, held, size) {
                Outcome::Chosen(id) => {
                    self.menu = None;
                    self.chosen(id);
                }
                Outcome::Closed => self.menu = None,
                Outcome::Open => {}
            }
            host.redraw |= self.menu.as_ref().is_some_and(|m| m.animating());
        }
        host.redraw |= self.menu.is_some();
    }

    fn raw_pointer(&mut self, e: &PointerEvt, _mods: &Modifiers, host: &mut Host) -> bool {
        if let PointerKind::Press { button: 0x111, .. } = e.kind {
            if chebrium::ui::inside(e.pos, self.v.list_rect) {
                self.menu = Some(PopMenu::new(e.pos, context_items()));
                host.redraw = true;
                return true;
            }
        }
        false
    }

    fn key(&mut self, key: Key, _mods: KeyMods, host: &mut Host) {
        if let Some(m) = &mut self.menu {
            m.key(key);
            host.redraw = true;
        }
    }

    /// The desktop's menu bar (the top of the screen) shows these while the window is focused.
    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new("File", vec![Item::new(20, "New window").key("Ctrl+N"), Item::sep(), Item::new(21, "Close").key("Ctrl+W")]), Menu::new("View", vec![Item::parent("Sort by", sort_items(&self.v))])]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        self.chosen(id);
        host.redraw = true;
    }
}

/// The index of the entry of `names` that the variable `var` names (case ignored), else `default`.
fn pick(names: &[&str], var: &str, default: usize) -> usize {
    std::env::var(var).ok().and_then(|v| names.iter().position(|n| n.eq_ignore_ascii_case(&v))).unwrap_or(default)
}

fn values() -> Values {
    Values { checks: [true, false, true, false], radio: 1, on: true, off: false, seg: 1, volume: 40.0, bright: 75.0, name: "Memrium".into(), pass: "secret".into(), number: 12.0, row: 2, scroll: 0.0, status: "none yet".into(), sort: 0, reverse: false, drop_rect: [0.0; 4], drop_clicked: false, list_rect: [0.0; 4], tex: pick(&TEXTURES, "DEMO_CONTROLS", 3), sw: pick(&SWITCHES, "DEMO_SWITCH", 0), bg: pick(&BACKDROPS, "DEMO_BACKDROP", 0), night: std::env::var_os("DEMO_DARK").is_some() as usize, plate: std::env::var("DEMO_GLASS").ok().and_then(|v| v.parse().ok()).unwrap_or(60.0), jelly: std::env::var_os("DEMO_JELLY").is_some() as usize, design: std::env::var("DEMO_DESIGN").ok().map(|v| v.parse().unwrap_or(1)).unwrap_or(0), parts: std::env::var("DEMO_PARTS").ok().map(|v| { let mut a = [0usize; 5]; for (i, n) in v.split(',').take(5).enumerate() { a[i] = n.trim().parse().unwrap_or(0); } a }).unwrap_or([0; 5]) }
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        let mut cfg = Config::new("Chebrium widgets", "chebrium-widgets");
        cfg.size = (W as u32, H as u32);
        app::run(cfg, Demo { v: values(), menu: None });
        return;
    };
    let dir = std::path::PathBuf::from(arg);
    std::fs::create_dir_all(&dir).expect("output folder");
    let accent = std::env::var("DEMO_ACCENT")
        .ok()
        .and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            (n.len() == 3).then(|| [n[0], n[1], n[2]])
        })
        .unwrap_or([0.23, 0.55, 1.0]);
    let scale: f32 = std::env::var("DEMO_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let show_menu = std::env::var_os("DEMO_MENU").is_some();
    for (dark, tag) in [(false, "light"), (true, "dark")] {
        let (mut st, mut gfx) = (State::default(), Gfx::new());
        let mut v = values();
        let menu_at = [470.0, 190.0];
        let mut menu = show_menu.then(|| PopMenu::new(menu_at, context_items()));
        if show_menu {
            // on "Open in new tab": the menu's rows start a little below where it opens
            st.pointer_move([menu_at[0] + 60.0, menu_at[1] + 46.0]);
        }
        let (pw, ph) = ((W as f32 * scale) as usize, (H as f32 * scale) as usize);
        let mut buf = vec![0u8; pw * ph * 4];
        // the eased parts (switches, ticks, knobs) need a moment to arrive
        for _ in 0..40 {
            buf.iter_mut().for_each(|b| *b = 0);
            {
                let mut canvas = Canvas::new(&mut buf, pw, ph);
                let mut painter = SoftDraw::new(&mut canvas, &mut gfx).scaled(scale);
                let dt = st.begin_frame();
                let style = Style::new(dark, accent).with_controls(chebrium::style::Controls::default());
                let mut ui = Ui::new(&mut painter, &mut st, style, dt);
                v.night = dark as usize;
                backdrop(&mut ui, dark, v.bg);
                window(&mut ui, &mut v);
                if let Some(m) = menu.as_mut() {
                    let held = popmenu::shield(&mut ui);
                    m.draw(&mut ui, held, [W as f32, H as f32]);
                }
                let seen = ui.edit_seen;
                st.end_frame(seen);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        for p in buf.chunks_exact_mut(4) {
            let a = p[3] as f32 / 255.0;
            if a > 0.0 {
                for c in 0..3 {
                    p[c] = (p[c] as f32 / a).round().min(255.0) as u8;
                }
            }
            p.swap(0, 2);
        }
        let path = dir.join(format!("widgets-{tag}.png"));
        image::save_buffer(&path, &buf, pw as u32, ph as u32, image::ColorType::Rgba8).expect("write the picture");
        println!("{}", path.display());
    }
}
