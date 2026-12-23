//! The program drawn without a window, fed with a pointer the way the runtime does it.

use super::documents::open_target;
use super::*;
use chebrium::canvas::Canvas;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::State;

const W: usize = 1280;
const H: usize = 700;

/// The program drawn without a window, fed with a pointer the way the runtime does it.
/// the tests share one folder of documents (and the environment), so one runs at a time
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Rig {
    _one: std::sync::MutexGuard<'static, ()>,
    app: Composer,
    state: State,
    gfx: Gfx,
    host: Host,
}

impl Rig {
    fn new() -> Rig {
        let one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        // documents are saved: keep that away from the real ones
        let dir = std::env::temp_dir().join(format!("memrium-icons-test-{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        // what an earlier test saved is not there
        let _ = std::fs::remove_dir_all(icondoc::docs_dir());
        let mut app = Composer::new(Some("firefox".into()));
        // not the glass that another test left in the shared config
        app.tune = GlassTune::default();
        // no icon theme is written in the background while a test runs
        app.live = false;
        app.left_tab = 0;
        let mut r = Rig { _one: one, app, state: State::default(), gfx: Gfx::new(), host: Host::default() };
        r.frame();
        r
    }

    fn frame(&mut self) {
        // (a picture asked for is drawn as on a sharp screen)
        let k = if std::env::var_os("TMP_SHOT").is_some() { 2.5 } else { 1.0 };
        let (bw, bh) = ((W as f32 * k) as usize, (H as f32 * k) as usize);
        let mut buf = vec![0u8; bw * bh * 4];
        let mut canvas = Canvas::new(&mut buf, bw, bh);
        let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx).scaled(k);
        let dt = self.state.begin_frame();
        let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(std::env::var_os("TMP_LIGHT").is_none(), [0.23, 0.55, 1.0]), dt);
        // (as the runtime does it: the window's own ground, and the open menu of the header over the program)
        let ground = if ui.dark { [0.13, 0.13, 0.14] } else { [0.97, 0.98, 1.0] };
        ui.fill([0.0, 0.0, W as f32, H as f32], 0.0, ground, 1.0);
        let held = chrome::strip_begin(&mut ui, &mut self.host);
        self.app.draw(&mut ui, [W as f32, H as f32], &mut self.host);
        if let Some(id) = chrome::strip_end(&mut ui, &mut self.host, held, [W as f32, H as f32]) {
            self.app.menu_action(id, &mut self.host);
        }
        let seen = ui.edit_seen;
        self.state.end_frame(seen);
        if let Ok(path) = std::env::var("TMP_SHOT") {
            let mut rgba = buf.clone();
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            image::save_buffer(path, &rgba, bw as u32, bh as u32, image::ColorType::Rgba8).unwrap();
        }
    }

    /// Move there, press, let go, with a frame after each step.
    fn click(&mut self, p: [f32; 2]) {
        self.state.pointer_move(p);
        self.frame();
        self.state.pointer_down(p);
        self.frame();
        self.state.pointer_up();
        self.frame();
    }

    fn key(&mut self, keysym: Keysym, text: &str, ctrl: bool) -> bool {
        let event = KeyEvent { time: 0, raw_code: 0, keysym, utf8: if text.is_empty() { None } else { Some(text.to_string()) } };
        let mods = Modifiers { ctrl, ..Modifiers::default() };
        let used = self.app.raw_key(&event, &mods, 0, &mut self.host);
        self.frame();
        used
    }

    fn center_of_row(&self, i: usize) -> [f32; 2] {
        let r = self.app.rows[i].1;
        [r[0] + r[2] / 2.0 - 20.0, r[1] + r[3] / 2.0]
    }
}

fn alpha_sum(img: &image::RgbaImage) -> u64 {
    img.pixels().map(|p| p[3] as u64).sum()
}

#[test]
fn an_icon_opens_as_layers_and_is_drawn() {
    let r = Rig::new();
    let doc = r.app.doc.as_ref().expect("firefox opens");
    assert!(doc.layers().len() > 1, "Papirus firefox has several shapes");
    assert!(!r.app.rows.is_empty(), "the layer list shows them");
    let shown = r.app.shown.as_ref().expect("the icon is drawn");
    assert!(alpha_sum(&shown.img) > 10_000);
}

#[test]
fn a_click_on_the_icon_selects_the_layer_under_it_and_the_list_follows() {
    let mut r = Rig::new();
    let rect = r.app.big_rect;
    r.click([rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.6]);
    let Some(Sel::Node(id)) = r.app.sel else { panic!("a layer is selected") };
    assert!(r.app.doc.as_ref().unwrap().find(id).is_some());
    // clicking a row selects it too
    let second = r.app.rows[1].0;
    let p = r.center_of_row(1);
    r.click(p);
    assert_eq!(r.app.sel, Some(Sel::Node(second)));
    // and a click on empty stage selects the plate
    r.click([rect[0] + 3.0, rect[1] + 3.0]);
    assert_eq!(r.app.sel, Some(Sel::Background));
}

#[test]
fn glass_and_opacity_change_the_picture_and_undo_brings_it_back() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[2].id;
    let before = r.app.shown.as_ref().unwrap().img.clone();
    let mut p = r.app.props_of(id).unwrap();
    p.opacity = 0.3;
    p.glass.enabled = true;
    r.app.set_props(id, p);
    r.frame();
    let after = r.app.shown.as_ref().unwrap().img.clone();
    assert_ne!(before.as_raw(), after.as_raw(), "the picture follows the settings");

    // delete the selected layer with the button, then Undo
    let p = r.center_of_row(0);
    r.click(p);
    let count = r.app.doc.as_ref().unwrap().layers().len();
    r.click([130.0, 666.0]);
    assert_eq!(r.app.doc.as_ref().unwrap().layers().len(), count - 1, "Delete removed a layer");
    assert!(r.key(Keysym::z, "z", true), "Ctrl+Z is taken");
    assert_eq!(r.app.doc.as_ref().unwrap().layers().len(), count, "Undo brought it back");
    assert!(r.key(Keysym::y, "y", true));
    assert_eq!(r.app.doc.as_ref().unwrap().layers().len(), count - 1, "Redo took it away again");
}

#[test]
fn the_dark_look_is_edited_on_its_own() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[1].id;
    r.app.look = Appearance::Dark;
    let mut p = r.app.props_of(id).unwrap();
    p.visible = false;
    r.app.set_props(id, p);
    r.frame();
    let doc = r.app.doc.as_ref().unwrap();
    assert!(doc.find(id).unwrap().props().get(Appearance::Default).visible, "the default look is untouched");
    assert!(!doc.find(id).unwrap().props().get(Appearance::Dark).visible);
    assert!(r.app.shown.as_ref().unwrap().look == Appearance::Dark);
}

#[test]
fn the_document_is_saved_in_the_memicon_format_and_opens_again() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    let mut p = r.app.props_of(id).unwrap();
    p.fill = Some([0.9, 0.1, 0.2]);
    r.app.set_props(id, p);
    r.frame();
    let path = icondoc::doc_path("firefox");
    assert!(path.exists(), "saved when the change was done: {}", path.display());
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..8], icondoc::MAGIC);
    let back = icondoc::load(&path).unwrap();
    assert_eq!(&back, r.app.doc.as_ref().unwrap());
    // opening the icon again takes the saved document, not the SVG
    r.app.open("firefox");
    assert_eq!(r.app.props_of(id).unwrap().fill, Some([0.9, 0.1, 0.2]));
}

#[test]
fn the_colour_picker_sets_the_fill_of_the_selected_layer() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    r.app.sel = Some(Sel::Node(id));
    r.app.open_picker(PickTarget::LayerFill, [0.5, 0.5, 0.5], 330.0);
    r.frame();
    let panel = r.app.picker_rect([W as f32, H as f32]).unwrap();
    let sv = [panel[0] + 16.0, panel[1] + 16.0, 260.0, 172.0];
    r.click([sv[0] + sv[2] * 0.9, sv[1] + sv[3] * 0.1]);
    let fill = r.app.props_of(id).unwrap().fill.expect("the layer got a fill");
    assert!(fill.iter().any(|v| *v > 0.7), "{fill:?}");
    // typing a code in the hex field
    r.click([panel[0] + 16.0 + 50.0, panel[1] + 256.0 + 15.0]);
    assert!(r.app.picker.as_ref().unwrap().focus);
    for (sym, c) in [(Keysym::f, "f"), (Keysym::f, "f"), (Keysym::_0, "0"), (Keysym::_0, "0"), (Keysym::_0, "0"), (Keysym::_0, "0")] {
        r.key(sym, c, false);
    }
    let fill = r.app.props_of(id).unwrap().fill.unwrap();
    assert!(fill[0] > 0.99 && fill[1] < 0.01 && fill[2] < 0.01, "typed red: {fill:?}");
    // Ctrl+V takes a code from the clipboard, Esc closes the picker
    r.app.clipboard("#00ff00".into(), &mut r.host);
    assert!(r.app.props_of(id).unwrap().fill.unwrap()[1] > 0.99);
    r.key(Keysym::Return, "", false);
    r.key(Keysym::Escape, "", false);
    assert!(r.app.picker.is_none());
}

#[test]
fn the_eyedropper_takes_the_colour_from_the_icon() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    r.app.sel = Some(Sel::Node(id));
    r.app.open_picker(PickTarget::LayerFill, [0.0; 3], 330.0);
    r.app.picker.as_mut().unwrap().eyedrop = true;
    r.frame();
    // a picture of a known colour in place of the icon
    let red = image::RgbaImage::from_pixel(BIG, BIG, image::Rgba([230, 20, 20, 255]));
    let shown = r.app.shown.as_mut().unwrap();
    shown.img = red;
    let rect = r.app.big_rect;
    r.click([rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0]);
    let fill = r.app.props_of(id).unwrap().fill.expect("the colour was taken");
    assert!(fill[0] > 0.85 && fill[1] < 0.15, "{fill:?}");
    assert!(r.app.picker.is_some() && !r.app.picker.as_ref().unwrap().eyedrop, "the picker stays open, the eyedropper is done");
}

/// Press on a row, move to (x, y), let go: the way a layer is dragged.
fn drag_row(r: &mut Rig, from: usize, to: [f32; 2]) {
    let start = r.center_of_row(from);
    r.state.pointer_move(start);
    r.frame();
    r.state.pointer_down(start);
    r.frame();
    for k in 1..=4 {
        let t = k as f32 / 4.0;
        r.state.pointer_move([start[0] + (to[0] - start[0]) * t, start[1] + (to[1] - start[1]) * t]);
        r.frame();
    }
    r.state.pointer_up();
    r.frame();
    r.frame();
}

#[test]
fn a_layer_is_dragged_in_the_list_to_reorder_and_to_group() {
    let mut r = Rig::new();
    let front_to_back = |r: &Rig| r.app.rows.iter().map(|(id, _)| *id).collect::<Vec<u32>>();
    let before = front_to_back(&r);
    assert!(before.len() > 5);
    // the layer in the 4th row, dropped on the upper edge of the first row: it becomes the frontmost
    let moved = before[3];
    let top = r.app.rows[0].1;
    drag_row(&mut r, 3, [top[0] + 60.0, top[1] + 3.0]);
    let after = front_to_back(&r);
    assert_eq!(after[0], moved, "now at the front: {after:?}");
    assert_eq!(after.len(), before.len());

    // a layer dropped on the middle of another one is grouped with it
    let (a, b) = (r.app.rows[4].0, r.app.rows[2].0);
    let mid = r.app.rows[2].1;
    drag_row(&mut r, 4, [mid[0] + 60.0, mid[1] + mid[3] / 2.0]);
    let doc = r.app.doc.as_ref().unwrap();
    let group = doc.nodes.iter().find(|n| matches!(n.kind, Kind::Group(_)) && n.children().iter().any(|c| c.id == a) && n.children().iter().any(|c| c.id == b));
    assert!(group.is_some(), "a and b are in a new group");
    assert_eq!(r.app.sel, Some(Sel::Node(a)));

    // a layer dropped on the group goes into it; Undo takes the last drag back
    let gid = group.unwrap().id;
    let row_of_group = r.app.rows.iter().position(|(id, _)| *id == gid).unwrap();
    let outside = r.app.rows.iter().position(|(id, _)| ![gid, a, b].contains(id)).unwrap();
    let outside_id = r.app.rows[outside].0;
    let g = r.app.rows[row_of_group].1;
    drag_row(&mut r, outside, [g[0] + 60.0, g[1] + g[3] * 0.6]);
    assert!(r.app.doc.as_ref().unwrap().find(gid).unwrap().children().iter().any(|c| c.id == outside_id), "dropped into the group");
    assert!(r.key(Keysym::z, "z", true));
    assert!(!r.app.doc.as_ref().unwrap().find(gid).unwrap().children().iter().any(|c| c.id == outside_id), "undone");
}

/// Press at `from`, move to `to` in a few steps, let go.
fn drag_to(r: &mut Rig, from: [f32; 2], to: [f32; 2]) {
    r.state.pointer_move(from);
    r.frame();
    r.state.pointer_down(from);
    r.frame();
    for k in 1..=4 {
        let t = k as f32 / 4.0;
        r.state.pointer_move([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]);
        r.frame();
    }
    r.state.pointer_up();
    r.frame();
    r.frame();
}

#[test]
fn a_layer_is_moved_by_dragging_it_on_the_icon_and_undone_with_ctrl_z_on_any_layout() {
    let mut r = Rig::new();
    let rect = r.app.big_rect;
    let at = [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.6];
    r.click(at);
    let Some(Sel::Node(id)) = r.app.sel else { panic!("a layer is selected") };
    let start = r.app.props_of(id).unwrap().offset;
    drag_to(&mut r, at, [at[0] + 40.0, at[1] - 20.0]);
    let moved = r.app.props_of(id).unwrap().offset;
    assert!(moved[0] - start[0] > 0.1 && start[1] - moved[1] > 0.04, "moved right and up: {start:?} -> {moved:?}");

    // Ctrl+Z on a Ukrainian layout: the key is the same (evdev 44), the letter is not a "z"
    let event = KeyEvent { time: 0, raw_code: 44, keysym: Keysym::Cyrillic_ya, utf8: None };
    let used = r.app.raw_key(&event, &Modifiers { ctrl: true, ..Modifiers::default() }, 0, &mut r.host);
    r.frame();
    assert!(used, "the shortcut is taken");
    assert_eq!(r.app.props_of(id).unwrap().offset, start, "the move is undone as one step");
}

#[test]
fn a_corner_handle_scales_and_the_arrow_keys_nudge() {
    let mut r = Rig::new();
    let rect = r.app.big_rect;
    r.click([rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.6]);
    let Some(Sel::Node(id)) = r.app.sel else { panic!("a layer is selected") };
    r.frame();
    let b = r.app.sel_box.expect("the selection has a box");
    // the bottom right corner handle, pulled away from the centre of the icon
    let corner = [rect[0] + b[0] + b[2], rect[1] + b[1] + b[3]];
    let before = r.app.props_of(id).unwrap().scale;
    drag_to(&mut r, corner, [corner[0] + 30.0, corner[1] + 30.0]);
    assert!(r.app.props_of(id).unwrap().scale > before + 0.05, "scaled up: {before} -> {}", r.app.props_of(id).unwrap().scale);

    let x0 = r.app.props_of(id).unwrap().offset[0];
    assert!(r.key(Keysym::Right, "", false));
    assert!(r.app.props_of(id).unwrap().offset[0] > x0, "the arrow key nudged it");
    assert!(r.key(Keysym::z, "z", true));
    assert_eq!(r.app.props_of(id).unwrap().offset[0], x0, "and Undo took the nudge back");
}

#[test]
fn the_overview_shows_all_six_looks_live_and_a_click_picks_one() {
    let mut r = Rig::new();
    r.app.view = 1;
    r.frame();
    r.frame();
    let (_, pics) = r.app.grid.as_ref().expect("the six looks are drawn");
    assert_eq!(pics.len(), 7);
    assert_eq!(r.app.grid_rects.len(), 7);
    // a change in the document is drawn again in the overview
    let first = r.app.grid.as_ref().unwrap().0;
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    let mut p = r.app.props_of(id).unwrap();
    p.visible = false;
    r.app.set_props(id, p);
    r.frame();
    r.frame();
    assert!(r.app.grid.as_ref().unwrap().0 > first, "redrawn after the change");
    // a click on the last one makes it the look being edited and goes back to the editor
    let (look, rect) = r.app.grid_rects[6];
    assert_eq!(look.0, Appearance::TintedDark);
    r.click([rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0]);
    assert_eq!(r.app.look, Appearance::TintedDark);
    assert_eq!(r.app.view, 0);
}

#[test]
fn shift_and_ctrl_pick_several_layers_that_then_move_and_go_together() {
    let mut r = Rig::new();
    let ids: Vec<u32> = (0..4).map(|i| r.app.rows[i].0).collect();
    let p = r.center_of_row(0);
    r.click(p);
    // Shift takes the stretch up to the row, Ctrl takes one out
    r.state.mods.shift = true;
    let p = r.center_of_row(2);
    r.click(p);
    r.state.mods.shift = false;
    let mut got = r.app.picked();
    got.sort();
    let mut want = ids[..3].to_vec();
    want.sort();
    assert_eq!(got, want, "Shift picked the three rows");
    r.state.mods.ctrl = true;
    let p = r.center_of_row(1);
    r.click(p);
    r.state.mods.ctrl = false;
    assert_eq!(r.app.picked().len(), 2, "Ctrl took the middle one out");
    assert!(!r.app.picked().contains(&ids[1]));
    // the arrow keys nudge both
    let before: Vec<f32> = [ids[0], ids[2]].iter().map(|&i| r.app.props_of(i).unwrap().offset[0]).collect();
    assert!(r.key(Keysym::Right, "", false));
    for (k, &i) in [ids[0], ids[2]].iter().enumerate() {
        assert!(r.app.props_of(i).unwrap().offset[0] > before[k], "a picked layer moved");
    }
    assert_eq!(r.app.props_of(ids[1]).unwrap().offset[0], 0.0, "the one left out stayed");
    // Delete takes them all
    let count = r.app.doc.as_ref().unwrap().layers().len();
    r.click([130.0, 666.0]);
    assert_eq!(r.app.doc.as_ref().unwrap().layers().len(), count - 2);
    assert!(r.app.picked().is_empty());
}

#[test]
fn the_looks_follow_each_other_so_one_icon_is_enough() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    let edit = |r: &mut Rig, look: Appearance, f: &dyn Fn(&mut Props)| {
        r.app.look = look;
        let mut p = r.app.props_of(id).unwrap();
        f(&mut p);
        r.app.set_props(id, p);
    };
    // moved once, in the default look: every look has it
    edit(&mut r, Appearance::Default, &|p| p.offset = [0.1, 0.0]);
    for look in Appearance::ALL {
        r.app.look = look;
        assert_eq!(r.app.props_of(id).unwrap().offset, [0.1, 0.0], "{look:?} follows the default look");
    }
    // the dark look changes the opacity; moved again in the default look, dark keeps its opacity and follows the move
    edit(&mut r, Appearance::Dark, &|p| p.opacity = 0.5);
    edit(&mut r, Appearance::Default, &|p| p.offset = [0.2, 0.0]);
    r.app.look = Appearance::Dark;
    let p = r.app.props_of(id).unwrap();
    assert_eq!((p.offset, p.opacity), ([0.2, 0.0], 0.5));
    // clear (dark) follows clear (light)
    edit(&mut r, Appearance::ClearLight, &|p| p.visible = false);
    r.app.look = Appearance::ClearDark;
    assert!(!r.app.props_of(id).unwrap().visible);
    r.app.look = Appearance::TintedDark;
    assert!(r.app.props_of(id).unwrap().visible, "the tinted looks are another branch");
    // a change in the overview's document reaches all six drawings
    r.app.view = 1;
    r.frame();
    r.frame();
    assert_eq!(r.app.grid.as_ref().unwrap().1.len(), 7);
}

#[test]
fn zoom_resizes_the_icon_and_the_picture_follows() {
    let mut r = Rig::new();
    let before = r.app.big_rect[2];
    r.app.set_zoom(1.5);
    r.frame();
    r.frame();
    assert!(r.app.big_rect[2] > before * 1.4, "the icon is bigger on the stage");
    assert_eq!(r.app.shown.as_ref().unwrap().img.width(), r.app.n(), "and drawn at that size");
    r.app.set_zoom(0.1);
    assert_eq!(r.app.zoom, 0.5, "there is a smallest size");
}

#[test]
fn the_rough_pictures_settle_at_sixty_a_second_on_the_card() {
    // (the time of a picture: something that never changes, and the rays, by the pixels)
    for (still, ray, sharp) in [(2.0, 1.0, true), (4.0, 11.0, true), (8.0, 23.0, false), (15.0, 60.0, false)] {
        let time = |s: u32, k: f32| (still + ray * (s * s).max(1) as f32 * if s == 0 { 0.3 } else { 1.0 }) * k * k;
        let (mut s, mut k) = (1, 1.0);
        let mut last = Vec::new();
        for _ in 0..24 {
            (s, k) = next_rough(time(s, k), 15.0, s, k, 2, 1.5);
            last.push((s, k));
        }
        let (a, b) = (last[last.len() - 1], last[last.len() - 2]);
        assert!(time(a.0, a.1) <= 15.0 * 1.15 || a == (0, 0.6), "{still} {ray}: {last:?}");
        assert!(!sharp || (a == b && a.1 == 1.0 && a.0 >= 1), "{still} {ray}: {last:?}");
    }
}

#[test]
fn a_layer_can_be_flipped_and_the_icon_goes_back_to_the_original() {
    let mut r = Rig::new();
    let first = r.app.doc.as_ref().unwrap().layers()[0].id;
    let svg_of = |r: &Rig| match &r.app.doc.as_ref().unwrap().find(first).unwrap().kind {
        Kind::Layer(l) => l.svg.clone(),
        _ => unreachable!(),
    };
    let original = svg_of(&r);
    r.app.sel = Some(Sel::Node(first));
    r.app.svg_op(SvgOp::FlipH);
    assert_ne!(svg_of(&r), original, "the drawing was flipped");
    r.app.reset_current();
    assert_eq!(svg_of(&r), original, "back to the original");
    r.app.undo_step();
    assert_ne!(svg_of(&r), original, "and Undo brings the flip back");
}

#[test]
fn a_3d_object_is_added_turned_by_dragging_and_a_flat_layer_becomes_3d() {
    let mut r = Rig::new();
    let mut host = Host::default();
    let flat = r.app.doc.as_ref().unwrap().layers()[0].id;
    r.app.bar_action(700, &mut host);
    let Some(Sel::Node(cube)) = r.app.sel else { panic!("the new object is picked") };
    let s = r.app.solid_of(cube).expect("a 3D object");
    r.frame();
    r.frame();
    if let Ok(path) = std::env::var("SOLID_SHOT") {
        std::env::set_var("TMP_SHOT", path);
        r.frame();
        std::env::remove_var("TMP_SHOT");
    }
    // a drag on it turns it
    let c = [r.app.big_rect[0] + r.app.big_rect[2] / 2.0, r.app.big_rect[1] + r.app.big_rect[3] / 2.0];
    r.state.pointer_move(c);
    r.frame();
    r.state.pointer_down(c);
    r.frame();
    r.state.pointer_move([c[0] + 40.0, c[1]]);
    r.frame();
    assert!(r.app.drafting, "drawn roughly while it turns");
    r.state.pointer_up();
    r.frame();
    let turned = r.app.solid_of(cube).unwrap();
    assert!((turned.turn - s.turn).abs() > 10.0, "{} -> {}", s.turn, turned.turn);
    assert!(!r.app.drafting);
    r.app.sel = Some(Sel::Node(flat));
    r.app.extrude_picked();
    assert_eq!(r.app.solid_of(flat).map(|s| s.form), Some(Shape3::Extrude));
    r.app.undo_step();
    assert!(r.app.solid_of(flat).is_none(), "undo makes it flat again");
}

/// How long a frame of the editor takes while a 3D object is turned, the drawing of the icon left out (it is done on
/// the worker): `BENCH_DOC=<path of a .memicon> cargo test --release -p sommerso bench_turning -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_turning() {
    let mut r = Rig::new();
    let doc = icondoc::load(std::path::Path::new(&std::env::var("BENCH_DOC").unwrap())).unwrap();
    r.app.doc = Some(doc);
    let (tx, rx) = std::sync::mpsc::channel();
    drop(rx);
    r.app.jobs = Some(tx);
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    r.app.sel = Some(Sel::Node(id));
    r.frame();
    // (the button is down on the object, as in a drag: nothing is saved until it is let go)
    r.state.pointer_move([r.app.big_rect[0] + r.app.big_rect[2] / 2.0, r.app.big_rect[1] + r.app.big_rect[3] / 2.0]);
    r.frame();
    r.state.pointer_down([r.app.big_rect[0] + r.app.big_rect[2] / 2.0, r.app.big_rect[1] + r.app.big_rect[3] / 2.0]);
    r.frame();
    for held in [None, Some(0)] {
        r.app.inner = held.map(|i| (id, i));
        let mut times = Vec::new();
        for _ in 0..40 {
            let mut s = r.app.solid_of(id).unwrap();
            s.turn += 1.0;
            r.app.set_solid(id, s);
            let t = std::time::Instant::now();
            r.frame();
            times.push(t.elapsed().as_secs_f32() * 1000.0);
        }
        eprintln!("held {held:?}: frames {:?} ms", times.iter().map(|t| t.round() as i32).collect::<Vec<_>>());
    }
}

/// A film of the editor with 3D icons turning, 1920 x 1080 at 60 frames a second, the icon as careful as it is drawn while
/// it is dragged on a dedicated card (560 of 640 px, a ray a pixel):
/// `RECORD_DOCS=<a.memicon:b.memicon> RECORD_TO=<film.mp4> cargo test --release --bin sommerso record_turning -- --ignored --nocapture`
#[test]
#[ignore]
fn record_turning() {
    use std::io::Write;
    const FW: usize = 1920;
    const FH: usize = 1080;
    let frames: usize = std::env::var("RECORD_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(360);
    let mut r = Rig::new();
    r.app.backdrop = 3;
    // (the user's own glass, not the plain one the tests are made with)
    r.app.tune = load_tune();
    let (tx, _rx) = std::sync::mpsc::channel();
    r.app.jobs = Some(tx);
    memrium_core::iconrender::wait_for_card(std::time::Duration::from_secs(60));
    let mut film = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", "1920x1080", "-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "15", "-pix_fmt", "yuv420p", "-movflags", "+faststart"])
        .arg(std::env::var("RECORD_TO").unwrap())
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = film.stdin.take().unwrap();
    let (mut times, mut buf) = (Vec::new(), vec![0u8; FW * FH * 4]);
    for path in std::env::var("RECORD_DOCS").unwrap().split(':') {
        let doc = icondoc::load(std::path::Path::new(path)).unwrap();
        let ids: Vec<u32> = doc.layers().iter().filter(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg))).map(|l| l.id).collect();
        let first: Vec<Solid> = ids.iter().map(|id| match &doc.find(*id).unwrap().kind { Kind::Layer(l) => Solid::from_svg(&l.svg).unwrap(), _ => unreachable!() }).collect();
        r.app.doc = Some(doc);
        r.app.shown = None;
        r.app.thumbs.clear();
        r.app.sel = None;
        r.app.set_zoom(2.0);
        let mut draw = Renderer::new();
        draw.tune = r.app.tune;
        draw.all_cores = true;
        // (the looks along the bottom)
        let looks = GRID_ORDER.iter().map(|l| (*l, { draw.tint_by_icon = l.1; draw.render(r.app.doc.as_ref().unwrap(), l.0, GRID_N) })).collect();
        draw.tint_by_icon = false;
        r.app.version += 1;
        r.app.accept(Done::Grid { version: r.app.version, imgs: looks });
        (draw.draft, draw.draft_samples) = (true, 1);
        // (let go at the end: drawn with all the care, as the editor does)
        for k in 0..frames + 60 {
            let still = k >= frames;
            draw.draft = !still;
            // (a whole turn, tipped to and fro on the way; it ends as it began)
            let a = k.min(frames) as f32 / frames as f32 * std::f32::consts::TAU;
            for (id, s) in ids.iter().zip(&first) {
                r.app.set_solid(*id, Solid { turn: s.turn + a.to_degrees(), tilt: s.tilt + 14.0 * a.sin(), ..s.clone() });
            }
            r.app.sent = Some((r.app.version, r.app.look, false, None));
            let t = std::time::Instant::now();
            draw.backdrop = r.app.behind.clone();
            let img = draw.render(r.app.doc.as_ref().unwrap(), r.app.look, if still { 640 } else { 560 });
            if !still {
                times.push(t.elapsed().as_secs_f32() * 1e3);
            }
            let big = pic_of(&img);
            r.app.accept(Done::One { version: r.app.version, look: r.app.look, part: None, img, big, small: Vec::new() });
            buf.fill(0);
            let mut canvas = Canvas::new(&mut buf, FW, FH);
            let mut painter = SoftDraw::new(&mut canvas, &mut r.gfx);
            let dt = r.state.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut r.state, Style::new(std::env::var_os("TMP_LIGHT").is_none(), [0.23, 0.55, 1.0]), dt);
            r.app.draw(&mut ui, [FW as f32, FH as f32], &mut r.host);
            let seen = ui.edit_seen;
            r.state.end_frame(seen);
            r.app.save_due = false;
            r.app.drafting = true;
            pipe.write_all(&buf).unwrap();
        }
    }
    drop(pipe);
    assert!(film.wait().unwrap().success());
    times.sort_by(f32::total_cmp);
    eprintln!("the icon: {:.1} ms a picture, 99 of 100 within {:.1} ms", times[times.len() / 2], times[times.len() * 99 / 100]);
}

/// How long a picture of a 3D icon takes while it turns, by the rays a pixel and the size:
/// `BENCH_DOC=<file.memicon> cargo test --release --bin sommerso bench_draft -- --ignored --nocapture`
#[test]
#[ignore]
fn bench_draft() {
    let mut doc = icondoc::load(std::path::Path::new(&std::env::var("BENCH_DOC").unwrap())).unwrap();
    let id = doc.layers().iter().find(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg))).expect("a 3D layer").id;
    let mut r = Renderer::new();
    r.draft = true;
    memrium_core::iconrender::wait_for_card(std::time::Duration::from_secs(60));
    r.all_cores = std::env::var_os("NARROW").is_none();
    for n in [740u32, 1000] {
        for samples in 0..=Renderer::full_samples(n as usize) {
            r.draft_samples = samples;
            let mut times = vec![];
            for k in 0..6 {
                // (turned a little every time: no picture comes from the cache)
                let Some(Kind::Layer(l)) = doc.find_mut(id).map(|l| &mut l.kind) else { unreachable!() };
                let mut s = Solid::from_svg(&l.svg).unwrap();
                s.turn += 1.0 + k as f32;
                l.svg = s.to_svg().into();
                let t = std::time::Instant::now();
                let _ = r.render(&doc, Appearance::Default, n);
                times.push(t.elapsed().as_secs_f32() * 1000.0);
            }
            eprintln!("{n} px, {samples} rays a side: {:?} ms", times.iter().skip(1).map(|t| t.round() as i32).collect::<Vec<_>>());
        }
    }
}

/// The spray wets the object under it as long as the button is down; Undo takes the whole press back, Alt wipes, and the
/// object is not turned meanwhile.
#[test]
fn the_spray_leaves_drops_on_the_object() {
    let mut r = Rig::new();
    let mut host = Host::default();
    r.app.bar_action(700, &mut host);
    let Some(Sel::Node(cube)) = r.app.sel else { panic!("the new object is picked") };
    r.frame();
    let dry = r.app.solid_of(cube).unwrap();
    r.app.spray.on = true;
    r.frame();
    let b = r.app.big_rect;
    let spot = |x: f32, y: f32| [b[0] + b[2] * x, b[1] + b[3] * y];
    let stroke = |r: &mut Rig| {
        r.state.pointer_move(spot(0.45, 0.5));
        r.frame();
        r.state.pointer_down(spot(0.45, 0.5));
        for k in 0..8 {
            r.state.pointer_move(spot(0.45 + k as f32 * 0.02, 0.5));
            r.frame();
        }
        r.state.pointer_up();
        r.frame();
    };
    stroke(&mut r);
    let wet = r.app.solid_of(cube).unwrap();
    assert!(wet.drops.len() > 5, "{} drops", wet.drops.len());
    assert_eq!((wet.turn, wet.tilt), (dry.turn, dry.tilt), "it is sprayed, not turned");
    // (every drop lies on the surface: a cube of 0.62, seen from the front)
    assert!(wet.drops.iter().all(|d| d[..3].iter().any(|v| (v.abs() - 0.62).abs() < 0.12)));
    r.app.undo_step();
    assert_eq!(r.app.solid_of(cube).unwrap().drops.len(), 0, "one press is one step");
    r.app.redo_step();
    assert_eq!(r.app.solid_of(cube).unwrap().drops, wet.drops);
    r.state.mods.alt = true;
    r.app.spray.wide = 0.6;
    stroke(&mut r);
    assert!(r.app.solid_of(cube).unwrap().drops.len() < wet.drops.len() / 2, "wiped off");
    r.state.mods.alt = false;
    assert!(r.key(Keysym::Escape, "", false));
    assert!(!r.app.spray.on);
}

#[test]
fn what_a_glass_holds_is_listed_under_it_and_edited_on_its_own() {
    let mut r = Rig::new();
    let mut host = Host::default();
    r.app.bar_action(700, &mut host);
    let Some(Sel::Node(cube)) = r.app.sel else { panic!("the new object is picked") };
    let mut s = r.app.solid_of(cube).unwrap();
    s.inside.push(Solid { name: "Heart".into(), ..Solid::held(Shape3::Sphere) });
    r.app.set_solid(cube, s);
    let rows = r.app.rows_of();
    let held: Vec<&Row> = rows.iter().filter(|w| w.inner.is_some()).collect();
    assert_eq!(held.len(), 1);
    assert_eq!((held[0].id, held[0].name.as_str()), (cube, "Heart"));
    assert!(rows.iter().any(|w| w.id == cube && w.holds));
    // picked, its own settings change it and not the glass
    r.app.inner = Some((cube, 0));
    assert_eq!(r.app.inner_of(cube), Some(0));
    r.frame();
    let mut s = r.app.solid_of(cube).unwrap();
    s.inside[0].at = [0.2, 0.1, 0.0];
    r.app.set_solid(cube, s);
    assert_eq!(r.app.solid_of(cube).unwrap().inside[0].at, [0.2, 0.1, 0.0]);
    // picking the layer again leaves the held object
    let order = [cube];
    r.app.pick(cube, KeyMods::default(), &order);
    assert_eq!(r.app.inner_of(cube), None);
    r.frame();
}

#[test]
fn a_new_icon_starts_empty_with_a_drawing_and_any_icon_of_the_pack_opens() {
    let mut r = Rig::new();
    r.app.new_icon("My Icon");
    r.frame();
    let d = r.app.doc.as_ref().expect("a document");
    assert_eq!(d.name, "my-icon");
    assert_eq!(d.nodes.len(), 1, "a drawing layer to begin on");
    r.app.icon_set = 1;
    r.app.ensure_all();
    let n = r.app.all.as_ref().unwrap().0.len();
    assert!(n > r.app.entries.len(), "the pack has more icons than there are applications ({n})");
    r.app.open("folder");
    // (Papirus has "folder" as a link to the folder of its default colour: that drawing is opened)
    assert_eq!(r.app.doc.as_ref().map(|d| d.name.clone()), Some(open_target("folder")));
}

#[test]
fn the_photo_is_the_ground_and_the_glass_is_drawn_over_it() {
    let mut r = Rig::new();
    // not whatever glass another test saved in the shared config
    r.app.tune = GlassTune::default();
    r.app.backdrop = 3;
    for _ in 0..4 {
        r.frame();
    }
    if r.app.walls.is_empty() {
        return;
    }
    assert!(r.app.photo(), "a wallpaper was loaded");
    assert!(r.app.behind.is_some(), "the icon has the photo under it");
    r.app.look = Appearance::ClearLight;
    r.app.version += 1;
    for _ in 0..3 {
        r.frame();
    }
    let img = &r.app.shown.as_ref().unwrap().img;
    let clear = img.pixels().filter(|p| p[3] < 255).count();
    assert!(clear < img.pixels().len() / 10, "the picture holds the photo ({clear} of {} pixels are see-through)", img.pixels().len());
    r.app.set_zoom(1.0);
    r.app.view = 1;
    for _ in 0..4 {
        r.frame();
    }
    assert!(r.app.grid_behind.as_ref().is_some_and(|b| b.len() == GRID_ORDER.len()), "each look of the overview has its own piece of the photo");
}

#[test]
fn the_glass_is_set_from_the_menu_bar() {
    let mut r = Rig::new();
    // keep the saved glass settings of the real user out of this
    std::env::set_var("XDG_CONFIG_HOME", std::env::temp_dir().join(format!("memrium-icons-cfg-{}", std::process::id())));
    let glass = r.app.menus().into_iter().find(|m| m.title == "Glass").expect("a Glass menu");
    assert!(glass.items.iter().any(|i| i.label == "Frosted"), "the presets are in it");
    let mut host = Host::default();
    // the sliders are in a window that the menu opens
    r.app.menu_action(430, &mut host);
    assert!(r.app.glass_panel);
    r.frame();
    r.frame();
    if let Ok(path) = std::env::var("GLASS_SHOT") {
        std::env::set_var("TMP_SHOT", path);
        r.frame();
        std::env::remove_var("TMP_SHOT");
    }
    // a preset
    r.app.menu_action(100 + 1, &mut host);
    assert_eq!(r.app.tune, GLASS_PRESETS[1].1);
    let glass = r.app.menus().into_iter().find(|m| m.title == "Glass").unwrap();
    assert!(glass.items.iter().find(|i| i.label == "Frosted").unwrap().checked, "and it shows as chosen");
    // a preset is a look of the glass: the plate and the clear looks chosen stay, and the first brings the dark sides back
    r.app.menu_action(432, &mut host);
    let dress = r.app.tune.dress;
    let standard = GLASS_PRESETS.iter().position(|p| p.0 == "Liquid").unwrap();
    r.app.menu_action(100 + standard as u32, &mut host);
    assert!(r.app.tune.edge_dark > 0.0 && r.app.tune.inner_dark > 0.0 && r.app.tune.dress == dress);
    r.app.menu_action(420, &mut host);
    assert_eq!(r.app.tune, GlassTune::default());
}

#[test]
fn without_a_shell_the_menus_are_along_the_top_of_the_window() {
    let mut r = Rig::new();
    std::env::set_var("XDG_CONFIG_HOME", std::env::temp_dir().join(format!("memrium-icons-cfg2-{}", std::process::id())));
    assert!(!r.host.menu_bar);
    r.frame();
    let glass = r.app.bar_menus().iter().position(|m| m.title == "Glass").unwrap();
    let title = r.host.strip.rects[glass];
    r.click([title[0] + title[2] / 2.0, title[1] + title[3] / 2.0]);
    assert_eq!(r.host.strip.open, Some(glass), "a press on the title opens the menu");
    // a picture of the open menu, when asked for
    if let Ok(path) = std::env::var("MENU_SHOT") {
        (0..20).for_each(|_| r.frame());
        std::env::set_var("TMP_SHOT", path);
        r.frame();
        std::env::remove_var("TMP_SHOT");
    }
    // the second row of the Glass menu is the preset "Frosted"
    let before = r.app.tune;
    let pop = r.host.strip.pop.as_mut().unwrap();
    pop.key(Key::Down);
    pop.key(Key::Down);
    pop.key(Key::Enter);
    r.frame();
    assert!(r.host.strip.pop.is_none(), "and a choice closes it");
    assert_ne!(r.app.tune, before, "after applying the preset");
    assert_eq!(r.app.tune, GLASS_PRESETS[1].1);
}

#[test]
fn an_apple_icon_folder_becomes_a_document() {
    let mut r = Rig::new();
    let dir = std::env::temp_dir().join(format!("apple-{}/Spot.icon", std::process::id()));
    std::fs::create_dir_all(dir.join("Assets")).unwrap();
    std::fs::write(dir.join("Assets/Dot.svg"), r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><circle cx="512" cy="512" r="300" fill="#ff0000"/></svg>"##).unwrap();
    std::fs::write(
        dir.join("icon.json"),
        r#"{"fill":{"automatic-gradient":"srgb:0.1,0.3,0.9,1"},"groups":[{"layers":[{"image-name":"Dot.svg","name":"Dot"}],"specular":true}]}"#,
    )
    .unwrap();
    r.app.import_apple(&dir);
    let doc = r.app.doc.as_ref().unwrap();
    assert_eq!(doc.name, "Spot");
    assert_eq!(doc.layers().len(), 1);
    r.frame();
    r.frame();
    assert!(alpha_sum(&r.app.shown.as_ref().unwrap().img) > 10_000, "and it is drawn");
    r.app.undo_step();
    assert_eq!(r.app.doc.as_ref().unwrap().name, "firefox", "Undo brings the open icon back");
}

#[test]
fn a_layer_is_painted_with_a_gradient_from_the_inspector() {
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    r.app.sel = Some(Sel::Node(id));
    r.frame();
    let mut p = r.app.props_of(id).unwrap();
    p.gradient = Some(Gradient { a: [1.0, 0.0, 0.0], b: [0.0, 0.0, 1.0], angle: 90.0, ..Gradient::default() });
    p.glass = Glass { enabled: true, bevel: 0.8, inner_shadow: 0.3, glow: 0.2, ..Glass::default() };
    r.app.set_props(id, p);
    if let Ok(path) = std::env::var("GRAD_SHOT") {
        std::env::set_var("TMP_SHOT", path);
        r.frame();
        r.frame();
        std::env::remove_var("TMP_SHOT");
    } else {
        r.frame();
        r.frame();
    }
    let back = r.app.props_of(id).unwrap();
    assert_eq!(back.gradient.map(|g| g.angle), Some(90.0));
    assert!(back.glass.bevel > 0.7);
    // and it is saved with the document
    r.app.flush();
    let loaded = icondoc::load(&icondoc::doc_path("firefox")).unwrap();
    let Kind::Layer(l) = &loaded.find(id).unwrap().kind else { panic!() };
    assert!(l.props.default.gradient.is_some());
}

/// A point of the icon on the stage: `fx`, `fy` are fractions of its square.
fn on_icon(r: &Rig, fx: f32, fy: f32) -> [f32; 2] {
    let b = r.app.big_rect;
    [b[0] + b[2] * fx, b[1] + b[3] * fy]
}

#[test]
fn drawing_tools_work_on_the_icon_and_undo_takes_a_shape_back() {
    let mut r = Rig::new();
    r.app.sel = None;
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    r.frame();
    let layer = r.app.vec_layer.expect("a drawing layer");
    let svg_of = |r: &Rig| match r.app.doc.as_ref().and_then(|d| d.find(layer)).map(|n| &n.kind) {
        Some(Kind::Layer(l)) => l.svg.to_string(),
        _ => String::new(),
    };
    let (a, b) = (on_icon(&r, 0.25, 0.25), on_icon(&r, 0.55, 0.45));
    drag_to(&mut r, a, b);
    assert_eq!(r.app.vec.drawing.shapes.len(), 1);
    assert!(svg_of(&r).contains("<rect"), "the layer holds the rectangle");
    r.app.vec.set_tool(vector::Tool::Ellipse);
    let (a, b) = (on_icon(&r, 0.5, 0.5), on_icon(&r, 0.8, 0.8));
    drag_to(&mut r, a, b);
    assert_eq!(r.app.vec.drawing.shapes.len(), 2);
    // Undo takes the ellipse back and the editor follows the layer
    r.key(Keysym::z, "z", true);
    assert_eq!(r.app.vec.drawing.shapes.len(), 1);
    // the layer tool is the old way: a click on the icon picks a layer
    r.app.vec.set_tool(vector::Tool::Layer);
    r.frame();
    assert!(!r.app.drawing());
}

#[test]
fn every_drawing_tool_leaves_a_shape() {
    let mut r = Rig::new();
    r.app.sel = None;
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    r.frame();
    let tools = [
        (vector::Tool::Rect, (0.2, 0.2), (0.4, 0.35)),
        (vector::Tool::Ellipse, (0.5, 0.2), (0.7, 0.35)),
        (vector::Tool::Star, (0.3, 0.6), (0.3, 0.45)),
        (vector::Tool::Line, (0.5, 0.5), (0.8, 0.65)),
    ];
    for (tool, a, b) in tools {
        r.app.vec.set_tool(tool);
        let (a, b) = (on_icon(&r, a.0, a.1), on_icon(&r, b.0, b.1));
        drag_to(&mut r, a, b);
    }
    // freehand
    r.app.vec.set_tool(vector::Tool::Pencil);
    let start = on_icon(&r, 0.2, 0.8);
    r.state.pointer_move(start);
    r.frame();
    r.state.pointer_down(start);
    r.frame();
    for k in 1..=30 {
        r.state.pointer_move([start[0] + k as f32 * 6.0, start[1] + (k as f32 * 0.5).sin() * 20.0]);
        r.frame();
    }
    r.state.pointer_up();
    r.frame();
    r.frame();
    // the pen: a curve, then a straight node, finished with Enter
    r.app.vec.set_tool(vector::Tool::Pen);
    let p = on_icon(&r, 0.55, 0.85);
    r.state.pointer_move(p);
    r.frame();
    r.state.pointer_down(p);
    r.frame();
    for k in 1..=4 {
        r.state.pointer_move([p[0] + k as f32 * 8.0, p[1] - k as f32 * 8.0]);
        r.frame();
    }
    r.state.pointer_up();
    r.frame();
    let q = on_icon(&r, 0.85, 0.85);
    r.click(q);
    r.key(Keysym::Return, "", false);
    let kinds: Vec<&str> = r.app.vec.drawing.shapes.iter().map(|s| s.name.split(' ').next().unwrap_or("")).collect();
    assert_eq!(kinds, ["Rectangle", "Ellipse", "Star", "Line", "Path", "Path"], "{kinds:?}");
}

#[test]
fn picking_the_background_goes_back_to_the_layer_tool_without_a_new_drawing() {
    let mut r = Rig::new();
    r.app.sel = None;
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    let layers = r.app.doc.as_ref().unwrap().nodes.len();
    r.app.sel = Some(Sel::Background);
    r.frame();
    r.frame();
    assert_eq!(r.app.doc.as_ref().unwrap().nodes.len(), layers);
    assert!(!r.app.drawing(), "the layer tool is back");
}

#[test]
fn right_click_opens_the_menu_and_the_effects_and_clipboard_work() {
    let mut r = Rig::new();
    r.app.sel = None;
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    r.frame();
    let (a, b) = (on_icon(&r, 0.3, 0.3), on_icon(&r, 0.6, 0.5));
    drag_to(&mut r, a, b);
    r.app.vec.set_tool(vector::Tool::Select);
    let at = on_icon(&r, 0.45, 0.4);
    let evt = PointerEvt { pos: at, kind: PointerKind::Press { button: 273, serial: 0 } };
    assert!(r.app.raw_pointer(&evt, &Modifiers::default(), &mut r.host));
    r.frame();
    let items = r.app.vec_menu.as_ref().expect("a menu").items.clone();
    assert!(items.iter().any(|i| i.label == "Effects"), "a shape has Effects");
    r.app.vec.menu_action(1039);
    r.app.vec.menu_action(1020);
    let n = match &r.app.vec.drawing.shapes[0].geom {
        vector::Geom::Path(s) => s[0].nodes.len(),
        _ => 0,
    };
    assert_eq!(n, 8, "four corners became eight nodes");
    r.app.vec.menu_action(1010);
    r.app.vec.menu_action(1053);
    let text = r.app.vec.want_copy.take().expect("svg text");
    r.app.vec.paste_svg(&text);
    assert_eq!(r.app.vec.drawing.shapes.len(), 2);
    r.app.vec.menu_action(1054);
    assert_eq!(r.app.vec.drawing.shapes.len(), 1);
    assert!(r.app.vec.paste_internal());
    assert_eq!(r.app.vec.drawing.shapes.len(), 2);
    r.frame();
}

#[test]
fn a_picture_file_is_a_draft_until_it_is_saved_and_never_goes_into_the_library() {
    let mut r = Rig::new();
    let _ = std::fs::remove_dir_all(files::drafts_dir());
    let dir = std::env::temp_dir().join(format!("memrium-icons-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let photo = dir.join("lake.png");
    image::RgbaImage::from_pixel(80, 40, image::Rgba([10, 200, 90, 255])).save(&photo).unwrap();

    r.app.open_file(&photo);
    r.frame();
    assert_eq!((r.app.home(), r.app.doc.as_ref().unwrap().name.as_str()), (Home::Draft, "lake"));
    assert!(alpha_sum(&r.app.shown.as_ref().unwrap().img) > 10_000, "the photo is drawn");
    r.app.place_file(&photo);
    r.frame();
    assert_eq!(r.app.doc.as_ref().unwrap().nodes.len(), 2);
    assert!(files::draft_path("lake").exists() && !icondoc::doc_path("lake").exists());
    assert_eq!(files::drafts().len(), 1);

    let own = dir.join("My lake");
    r.app.save_as(&own);
    let own = dir.join("My lake.sommerso");
    assert_eq!(r.app.home(), Home::File(own.clone()));
    assert!(!files::draft_path("lake").exists(), "the draft has become the file");
    r.app.undo_step();
    r.frame();
    assert_eq!(icondoc::load(&own).unwrap().nodes.len(), 1, "saved in its file as it is worked on");
    assert!(!icondoc::doc_path("lake").exists());

    // an icon of the library is still saved there
    r.app.open("firefox");
    assert_eq!(r.app.home(), Home::Library);
    r.app.open_file(&own);
    assert_eq!(r.app.home(), Home::File(own));
    r.app.open_file(&dir.join("none.png"));
    assert!(r.app.note.starts_with("Cannot open") && r.app.doc.as_ref().unwrap().name == "lake", "what was open stays");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_export_window_writes_every_look_and_never_over_a_file() {
    let mut r = Rig::new();
    r.app.exporting = true;
    assert_eq!(r.app.dialogs().len(), 1);
    let (w, h) = (EXPORT_SIZE.0 as usize, EXPORT_SIZE.1 as usize);
    let mut buf = vec![0u8; w * h * 4];
    let mut canvas = Canvas::new(&mut buf, w, h);
    let mut painter = SoftDraw::new(&mut canvas, &mut r.gfx);
    let dt = r.state.begin_frame();
    let mut ui = Ui::new(&mut painter, &mut r.state, Style::new(std::env::var_os("TMP_LIGHT").is_none(), [0.23, 0.55, 1.0]), dt);
    r.app.draw_dialog(EXPORT_DIALOG, &mut ui, [w as f32, h as f32], &mut r.host);
    if let Ok(path) = std::env::var("EXPORT_SHOT") {
        buf.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        image::save_buffer(path, &buf, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
    }
    let dir = std::env::temp_dir().join(format!("memrium-icons-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    r.app.export = Export { format: Format::WebP, size: 64, all_looks: true };
    r.app.export_to(dir.clone());
    let note = r.app.exported.take().unwrap().recv().unwrap();
    assert!(note.starts_with("Exported"), "{note}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), GRID_ORDER.len());
    r.app.export_to(dir.clone());
    assert!(r.app.exported.is_none() && r.app.note.contains("already there"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_picture_of_the_merged_mode() {
    let mut r = Rig::new();
    r.app.sel = None;
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    r.frame();
    let (a, b) = (on_icon(&r, 0.2, 0.25), on_icon(&r, 0.8, 0.7));
    drag_to(&mut r, a, b);
    r.app.vec.set_tool(vector::Tool::Ellipse);
    let (a, b) = (on_icon(&r, 0.35, 0.35), on_icon(&r, 0.65, 0.65));
    drag_to(&mut r, a, b);
    r.app.vec.set_tool(vector::Tool::Select);
    r.frame();
    r.frame();
}

#[test]
fn a_picture_of_a_blob_fill_with_rulers() {
    let mut r = Rig::new();
    r.app.sel = None;
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    r.frame();
    let (a, b) = (on_icon(&r, 0.2, 0.25), on_icon(&r, 0.8, 0.7));
    drag_to(&mut r, a, b);
    r.app.vec.set_tool(vector::Tool::Select);
    let id = r.app.vec.drawing.shapes[0].id;
    r.app.vec.drawing.shapes[0].style.fill = vector::Fill::Blobs([0.1, 0.2, 0.8], Blobs::starter([0.1, 0.2, 0.8], [1.0, 0.5, 0.1]));
    r.app.vec.sel = vec![id];
    r.app.vec.touch();
    r.frame();
    r.frame();
    assert!(r.app.vec.drawing.to_svg().contains("radialGradient"));
    if let Ok(path) = std::env::var("BLOB_SHOT") {
        std::env::set_var("TMP_SHOT", path);
        r.frame();
        r.frame();
        std::env::remove_var("TMP_SHOT");
    }
}

#[test]
fn an_icon_is_found_by_its_sound_and_in_the_wrong_layout() {
    let mut r = Rig::new();
    r.app.left_tab = 1;
    r.app.entries = ["Firefox", "Файли", "Terminal"].iter().map(|n| Entry { name: n.to_string(), icon: n.to_lowercase() }).collect();
    let mut found = |typed: &str| {
        r.app.query = typed.into();
        r.frame();
        r.app.found.as_ref().unwrap().1.iter().map(|&i| r.app.entries[i].name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(found("").len(), 3);
    assert_eq!(found("faily"), ["Файли"]);
    assert_eq!(found("ашкуащч"), ["Firefox"]);
}

#[test]
fn what_a_page_changes_reaches_the_document() {
    use super::rows::{Act, Edit, Paint, Run};
    fn change(r: &mut Rig, what: impl Fn(&mut Edit)) {
        let doc = r.app.doc.clone().unwrap();
        let was = r.app.edit_of(&doc);
        let mut now = was.clone();
        what(&mut now);
        r.app.take_edit(&doc, was, now);
        r.frame();
    }
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    r.app.sel = Some(Sel::Node(id));
    r.frame();
    let before = r.app.doc.clone();
    change(&mut r, |_| {});
    assert!(r.app.doc == before, "a page nobody touched changes nothing");
    change(&mut r, |e| e.paint = Paint::Solid);
    assert_eq!(r.app.props_of(id).unwrap().fill, Some([0.5; 3]));
    change(&mut r, |e| e.paint = Paint::Gradient);
    change(&mut r, |e| e.run = Run::Blobs);
    let g = r.app.props_of(id).unwrap().gradient.unwrap();
    assert!(g.blobs.count > 0 && g.a == [0.5; 3], "it begins with the colour there was");
    change(&mut r, |e| e.run = Run::Radial);
    let g = r.app.props_of(id).unwrap().gradient.unwrap();
    assert!(g.radial && g.blobs.count == 0);
    // (with the mouse, on the first choice of "Paint")
    r.app.insp_scroll = 0.0;
    r.frame();
    r.click([1105.0, 244.0]);
    r.frame();
    let p = r.app.props_of(id).unwrap();
    assert!(p.gradient.is_none() && p.fill.is_none());
    change(&mut r, |e| e.name = "Tail".into());
    assert_eq!(r.app.doc.as_ref().unwrap().find(id).unwrap().name, "Tail");
    // an object put into a 3D one is picked at once, edited on its own, and taken out again
    r.app.bar_action(700, &mut Host::default());
    let Some(Sel::Node(cube)) = r.app.sel else { panic!("the new object is picked") };
    change(&mut r, |e| e.acts.push(Act::PutInside(Shape3::Sphere)));
    assert_eq!(r.app.inner_of(cube), Some(0));
    change(&mut r, |e| e.solid.as_mut().unwrap().inside[0].scale = 0.7);
    assert_eq!(r.app.solid_of(cube).unwrap().inside[0].scale, 0.7);
    change(&mut r, |e| e.acts.push(Act::TakeOut));
    assert!(r.app.solid_of(cube).unwrap().inside.is_empty() && r.app.inner_of(cube).is_none());
}

/// `PAGES=<folder> cargo test --release -p sommerso pictures_of_the_pages -- --ignored`: every page of the right side.
#[test]
#[ignore]
fn pictures_of_the_pages() {
    let Ok(dir) = std::env::var("PAGES") else { return };
    let mut r = Rig::new();
    let id = r.app.doc.as_ref().unwrap().layers()[0].id;
    let shot = |r: &mut Rig, name: &str| {
        for (k, scroll) in [0.0, 540.0, 1080.0].into_iter().enumerate() {
            r.app.insp_scroll = scroll;
            (0..12).for_each(|_| r.frame());
            std::env::set_var("TMP_SHOT", format!("{dir}/{name}{k}.png"));
            r.frame();
            std::env::remove_var("TMP_SHOT");
        }
    };
    r.app.sel = Some(Sel::Node(id));
    let mut p = r.app.props_of(id).unwrap();
    p.gradient = Some(Gradient { blobs: Blobs::starter([0.9, 0.3, 0.2], [0.2, 0.3, 0.9]), ..Gradient::default() });
    p.glass.enabled = true;
    r.app.set_props(id, p);
    shot(&mut r, "layer");
    r.app.look = Appearance::ClearDark;
    shot(&mut r, "clear");
    r.app.look = Appearance::Default;
    r.app.sel = Some(Sel::Background);
    r.app.backdrop = 3;
    shot(&mut r, "plate");
    r.app.bar_action(700, &mut Host::default());
    r.app.spray.on = true;
    shot(&mut r, "solid");
}

#[test]
fn a_frame_is_pulled_by_its_sides_and_keeps_its_shape() {
    use super::crop::{pulled, shaped};
    let near = |a: [f32; 4], b: [f32; 4]| assert!(a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-5), "{a:?} {b:?}");
    let f = [0.2, 0.2, 0.4, 0.2];
    near(pulled(f, [0, 0], [9.0, -9.0], None), [0.6, 0.0, 0.4, 0.2]);
    near(pulled(f, [1, 0], [0.1, 0.5], None), [0.2, 0.2, 0.5, 0.2]);
    near(pulled(f, [-1, -1], [-0.1, 0.1], None), [0.1, 0.3, 0.5, 0.1]);
    near(pulled(f, [-1, 1], [-0.1, 0.0], Some(2.0)), [0.1, 0.2, 0.5, 0.25]);
    near(shaped(f, 1.0), [0.3, 0.2, 0.2, 0.2]);
    // wherever it is pulled to, it stays inside, is of some size and has its shape
    for ratio in [None, Some(1.0), Some(16.0 / 9.0), Some(0.5)] {
        let start = ratio.map_or(f, |k| shaped(f, k));
        for hold in (0..9).map(|i| [i % 3 - 1, i / 3 - 1]) {
            for by in (0..49).map(|i| [(i % 7 - 3) as f32 * 0.4, (i / 7 - 3) as f32 * 0.4]) {
                let [x, y, w, h] = pulled(start, hold, by, ratio);
                assert!(x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w < 1.0 + 1e-5 && y + h < 1.0 + 1e-5, "{hold:?} {by:?} {ratio:?}");
                assert!(ratio.is_none_or(|k| (w / h - k).abs() < 1e-3), "{hold:?} {by:?} {ratio:?}: {w} by {h}");
            }
        }
    }
}

#[test]
fn a_photo_is_cropped_with_the_mouse_and_can_be_made_whole_again() {
    let mut r = Rig::new();
    r.app.start_crop();
    assert!(r.app.crop.is_none() && r.app.note.contains("square"), "an icon of the library is a square");
    let path = std::env::temp_dir().join(format!("sommerso-crop-{}.png", std::process::id()));
    image::RgbaImage::from_fn(600, 400, |x, y| image::Rgba(if x < 300 { [210, (y / 2) as u8, 40, 255] } else { [30, 90, (y / 2) as u8 + 50, 255] })).save(&path).unwrap();
    r.app.open_file(&path);
    std::fs::remove_file(&path).unwrap();
    r.frame();
    let whole = r.app.doc.as_ref().unwrap().canvas;
    assert_eq!(whole.size, [600, 400]);
    let shot = |r: &mut Rig, name: &str| {
        if let Ok(dir) = std::env::var("CROP") {
            (0..25).for_each(|_| r.frame());
            std::env::set_var("TMP_SHOT", format!("{dir}/{name}.png"));
            r.frame();
            std::env::remove_var("TMP_SHOT");
        }
    };
    shot(&mut r, "open");
    let drag = |r: &mut Rig, from: [f32; 2], to: [f32; 2]| {
        r.state.pointer_move(from);
        r.frame();
        r.state.pointer_down(from);
        r.frame();
        r.state.pointer_move(to);
        r.frame();
        r.state.pointer_up();
        r.frame();
    };
    // the left edge to the middle: the right half is left
    r.app.start_crop();
    r.frame();
    let b = r.app.big_rect;
    drag(&mut r, [b[0], b[1] + b[3] / 2.0], [b[0] + b[2] / 2.0, b[1] + b[3] / 2.0]);
    shot(&mut r, "cropping");
    assert!(r.app.doc.as_ref().unwrap().canvas == whole, "nothing is changed before it is kept");
    r.key(Keysym::Return, "", false);
    let half = r.app.doc.as_ref().unwrap().canvas;
    assert_eq!((half.size, r.app.crop.is_none()), ([300, 400], true));
    shot(&mut r, "cropped");
    let mut draw = Renderer::new();
    let out = draw.render_canvas(r.app.doc.as_ref().unwrap(), Appearance::Default, 400);
    assert_eq!(out.dimensions(), (300, 400));
    assert!(out.pixels().all(|p| p[0] < 60), "nothing of the left half");
    // a click on the stage picks what is under it there
    let seen = half.within(r.app.big_rect);
    r.click([seen[0] + seen[2] / 2.0, seen[1] + seen[3] / 2.0]);
    assert!(matches!(r.app.sel, Some(Sel::Node(_))));
    // given up, it is as it was; Undo takes the crop back
    r.app.start_crop();
    r.frame();
    drag(&mut r, [seen[0] + 40.0, seen[1] + 60.0], [seen[0] + 60.0, seen[1] + 90.0]);
    r.key(Keysym::Escape, "", false);
    assert_eq!(r.app.doc.as_ref().unwrap().canvas, half);
    r.app.undo_step();
    assert_eq!(r.app.doc.as_ref().unwrap().canvas, whole);
    r.app.new_picture([1500, 500]);
    r.frame();
    shot(&mut r, "new");
    assert_eq!(r.app.doc.as_ref().unwrap().canvas.pixels(1500), [1500, 500]);
    // drawn with the mouse, the shape is where it was drawn, in the picture's own pixels
    let seen = r.app.canvas().within(r.app.big_rect);
    let at = |x: f32, y: f32| [seen[0] + seen[2] * x, seen[1] + seen[3] * y];
    r.app.vec.snap = false;
    r.app.vec.smart = false;
    drag(&mut r, at(0.25, 0.25), at(0.5, 0.75));
    shot(&mut r, "drawn");
    let out = draw.render_canvas(r.app.doc.as_ref().unwrap(), Appearance::Default, 1500);
    assert_eq!(out.dimensions(), (1500, 500));
    assert!(out.get_pixel(560, 250)[3] > 200 && out.get_pixel(350, 250)[3] == 0 && out.get_pixel(780, 250)[3] == 0 && out.get_pixel(560, 80)[3] == 0);
}

#[test]
fn a_big_photo_is_seen_pixel_for_pixel_and_moved_about() {
    let mut r = Rig::new();
    let path = std::env::temp_dir().join(format!("sommerso-big-{}.png", std::process::id()));
    // (every pixel says where it is)
    let photo = image::RgbaImage::from_fn(5000, 3000, |x, y| image::Rgba([(x % 251) as u8, (y % 241) as u8, (x / 251 * 12 + y / 241) as u8, 255]));
    photo.save(&path).unwrap();
    r.app.open_file(&path);
    std::fs::remove_file(&path).unwrap();
    (0..3).for_each(|_| r.frame());
    assert_eq!(r.app.doc.as_ref().unwrap().canvas.size, [5000, 3000]);
    let shot = |r: &mut Rig, name: &str| {
        if let Ok(dir) = std::env::var("BIG") {
            std::env::set_var("TMP_SHOT", format!("{dir}/{name}.png"));
            r.frame();
            std::env::remove_var("TMP_SHOT");
        }
    };
    shot(&mut r, "fitted");
    let mid = |r: &Rig| [r.app.stage[0] + r.app.stage[2] / 2.0, r.app.stage[1] + r.app.stage[3] / 2.0];
    // the pixel of the photo under a point of the window, and what is shown there
    let under = |r: &Rig, p: [f32; 2]| {
        let (b, c) = (r.app.big_rect, r.app.canvas());
        let side = c.side();
        [0, 1].map(|k| ((p[k] - b[k]) / b[2] - c.frame[k]) * side)
    };
    assert!(!r.app.overflows(), "fitted, there is nothing to move");

    // Ctrl and the wheel: what is under the pointer stays there
    let p = [mid(&r)[0] + 130.0, mid(&r)[1] - 60.0];
    r.state.pointer_move(p);
    r.frame();
    // (in the first turn it is still lower than its room, and stays in the middle of that)
    for both in [false, true] {
        let was = under(&r, p);
        for _ in 0..6 {
            r.state.mods.ctrl = true;
            r.state.pointer_scroll(-40.0);
            r.frame();
        }
        r.state.mods.ctrl = false;
        let is = under(&r, p);
        assert!(r.app.overflows() && (was[0] - is[0]).abs() < 12.0 && (!both || (was[1] - is[1]).abs() < 12.0), "{was:?} {is:?}");
    }

    // pixel for pixel: what is drawn is the photo itself
    r.app.bar_action(36, &mut Host::default());
    (0..2).for_each(|_| r.frame());
    assert_eq!(r.app.percent().round(), 100.0);
    let same = |r: &Rig| {
        let s = r.app.shown.as_ref().unwrap();
        let part = s.part.expect("only a part is drawn");
        assert!(part.side == 5000 && part.size[0] < 2500 && part.size[1] < 2000, "{part:?}");
        let top = 1000;
        for (x, y) in [(0, 0), (part.size[0] / 2, part.size[1] / 2), (part.size[0] - 1, part.size[1] - 1)] {
            let (px, py) = (part.at[0] as u32 + x, part.at[1] as u32 + y - top);
            assert_eq!(s.img.get_pixel(x, y), photo.get_pixel(px, py), "at {px} {py}");
        }
    };
    same(&r);
    shot(&mut r, "pixels");

    // the middle button carries it; so does the space bar with the left one
    let mods = Modifiers::default();
    let from = mid(&r);
    let was = under(&r, from);
    r.state.pointer_move(from);
    r.frame();
    assert!(r.app.raw_pointer(&PointerEvt { pos: from, kind: PointerKind::Press { button: 274, serial: 0 } }, &mods, &mut Host::default()));
    r.state.pointer_move([from[0] - 200.0, from[1] - 90.0]);
    r.frame();
    assert!(r.app.raw_pointer(&PointerEvt { pos: from, kind: PointerKind::Release { button: 274 } }, &mods, &mut Host::default()));
    r.frame();
    let is = under(&r, from);
    assert!((is[0] - was[0] - 200.0).abs() < 2.0 && (is[1] - was[1] - 90.0).abs() < 2.0, "{was:?} {is:?}");
    same(&r);
    let undone = r.app.undo.len();
    r.state.pointer_move(from);
    assert!(r.key(Keysym::space, " ", false));
    r.state.pointer_down(from);
    r.frame();
    r.state.pointer_move([from[0] + 300.0, from[1]]);
    r.frame();
    r.state.pointer_up();
    r.frame();
    r.app.raw_key_release(&KeyEvent { time: 0, raw_code: 57, keysym: Keysym::space, utf8: None }, &mods);
    assert!((under(&r, from)[0] - is[0] + 300.0).abs() < 2.0);
    assert_eq!(r.app.undo.len(), undone, "the picture itself is not changed");

    // the wheel goes to its end and no further
    for _ in 0..200 {
        r.state.pointer_scroll(40.0);
        r.frame();
    }
    let seen = r.app.canvas().within(r.app.big_rect);
    assert!((seen[1] + seen[3] - (r.app.stage[1] + STAGE_TOP + r.app.room[1])).abs() < 2.0, "the lower edge is at the end of the room");
    same(&r);

    // a click on a control over the picture is the control's; one beside it picks the layer
    r.app.sel = None;
    let light = [r.app.stage[0] + 240.0, r.app.stage[1] + 28.0];
    r.click(light);
    assert!(r.app.sel.is_none());
    r.click(from);
    assert!(matches!(r.app.sel, Some(Sel::Node(_))));
    r.frame();
    shot(&mut r, "picked");

    // something drawn on it is a layer of its own: the photo stays
    let photo_layer = r.app.doc.as_ref().unwrap().nodes[0].clone();
    r.app.start_drawing(vector::Tool::Rect);
    r.frame();
    r.state.pointer_move(from);
    r.frame();
    r.state.pointer_down(from);
    r.frame();
    r.state.pointer_move([from[0] + 120.0, from[1] + 80.0]);
    r.frame();
    r.state.pointer_up();
    (0..2).for_each(|_| r.frame());
    let doc = r.app.doc.as_ref().unwrap();
    assert_eq!((doc.nodes.len(), &doc.nodes[0]), (2, &photo_layer));
    shot(&mut r, "drawn");
    // and fitted again, all of it is there
    r.app.vec.set_tool(vector::Tool::Layer);
    r.app.bar_action(32, &mut Host::default());
    (0..2).for_each(|_| r.frame());
    assert!(!r.app.overflows());
    let covers = r.app.shown.as_ref().unwrap().covers;
    assert!(covers[2] > 0.999 && (covers[3] - 0.6).abs() < 1e-3, "{covers:?}");
}

/// The times of a photo as big as a canvas can be: `cargo test --release big_photo_times -- --ignored --nocapture`.
#[test]
#[ignore]
fn big_photo_times() {
    let mut r = Rig::new();
    let path = std::env::temp_dir().join(format!("sommerso-times-{}.jpg", std::process::id()));
    // (some noise, so that the file is as long as a camera's)
    let mut seed = 1u32;
    image::RgbImage::from_fn(8192, 6144, |x, y| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = (seed >> 27) as u8;
        image::Rgb([(x / 40) as u8 / 2 + n, (y / 30) as u8 / 2 + n, ((x + y) / 64) as u8 / 2 + n])
    })
    .save(&path)
    .unwrap();
    eprintln!("the file: {} MB", std::fs::metadata(&path).unwrap().len() >> 20);
    let time = |name: &str, f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        eprintln!("{name}: {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
    };
    time("opened", &mut || r.app.open_file(&path));
    std::fs::remove_file(&path).unwrap();
    // (here everything is drawn at once and waited for; in the window only `on this thread` is)
    time("first frame", &mut || r.frame());
    time("a frame with nothing new", &mut || r.frame());
    let doc = r.app.doc.clone().unwrap();
    let mut draw = Renderer::new();
    for (side, at) in [(2000, [0, 250]), (4100, [900, 900]), (8192, [3000, 3000]), (30000, [9000, 9000])] {
        for k in 0..2 {
            let part = Part { side, at: [at[0] + k * 50, at[1]], size: [2000, 1500] };
            time(&format!("a part of 2000 x 1500 at {side}"), &mut || drop(draw.render_part(&doc, Appearance::Default, part)));
        }
    }
    r.app.bar_action(36, &mut Host::default());
    time("pixel for pixel", &mut || r.frame());
    for _ in 0..3 {
        r.app.at.pan[0] -= 400.0;
        time("moved", &mut || r.frame());
    }
    let mut p = r.app.props_of(doc.nodes[0].id).unwrap();
    p.adjust = Adjust { exposure: 0.5, contrast: 0.2, highlights: -0.3, saturation: 0.2, ..Adjust::default() };
    r.app.set_props(doc.nodes[0].id, p);
    let bright = r.app.doc.clone().unwrap();
    let part = Part { side: 2000, at: [0, 250], size: [2000, 1500] };
    for (name, doc) in [("as it was taken", &doc), ("its light changed", &bright)] {
        time(&format!("a part of 2000 x 1500, {name}"), &mut || drop(draw.render_part(doc, Appearance::Default, part)));
    }
    time("the colours counted", &mut || drop(preview::counted(&mut draw, &bright, Appearance::Default)));
    r.app.sel = Some(Sel::Node(doc.nodes[0].id));
    time("picked", &mut || r.frame());
    r.app.at.pan[0] -= 900.0;
    for k in 0..3 {
        p.adjust.exposure = 0.1 * k as f32;
        r.app.set_props(doc.nodes[0].id, p);
        time("a step of a slider", &mut || r.frame());
        r.app.set_props(doc.nodes[0].id, Props { adjust: Adjust { exposure: 0.1 * k as f32 + 0.05, ..p.adjust }, ..p });
        r.app.sent = Some((r.app.version, r.app.look, false, r.app.at.part));
        r.app.grid_sent = Some(r.app.version);
        // (saved once the slider is let go)
        r.app.save_due = false;
        time("... on this thread", &mut || r.frame());
    }
    time("moved with it picked", &mut || r.frame());
    r.app.touch();
    time("saved", &mut || r.app.flush());
    time("drawn whole", &mut || drop(draw.render_canvas(&doc, Appearance::Default, 8192)));
    let rss = std::fs::read_to_string("/proc/self/status").unwrap();
    eprintln!("{}", rss.lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS")).collect::<Vec<_>>().join(", "));
}

#[test]
fn the_light_of_a_photo_is_changed_from_the_inspector_and_the_photo_stays() {
    let mut r = Rig::new();
    let path = std::env::temp_dir().join(format!("sommerso-light-{}.png", std::process::id()));
    match std::env::var("PHOTO") {
        Ok(p) => drop(std::fs::copy(p, &path).unwrap()),
        Err(_) => image::RgbaImage::from_fn(900, 600, |x, y| image::Rgba([(x / 6 + 30) as u8, (y / 5 + 40) as u8, 90, 255])).save(&path).unwrap(),
    }
    r.app.open_file(&path);
    std::fs::remove_file(&path).unwrap();
    (0..3).for_each(|_| r.frame());
    let shot = |r: &mut Rig, name: &str| {
        if let Ok(dir) = std::env::var("LIGHT") {
            (0..12).for_each(|_| r.frame());
            std::env::set_var("TMP_SHOT", format!("{dir}/{name}.png"));
            r.frame();
            std::env::remove_var("TMP_SHOT");
        }
    };
    let mean = |r: &Rig| {
        let img = &r.app.shown.as_ref().unwrap().img;
        img.pixels().filter(|p| p[3] == 255).map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum::<u64>() / img.pixels().filter(|p| p[3] == 255).count() as u64
    };
    let bins = |r: &Rig| r.app.counted.as_ref().expect("the colours are counted").2.clone();
    let (was, counted, layer) = (mean(&r), bins(&r), r.app.doc.as_ref().unwrap().nodes[0].clone());
    assert!(r.app.sel.is_none());
    shot(&mut r, "opened");

    // the button of the document's page leads to the photo's
    let id = layer.id;
    let doc = r.app.doc.clone().unwrap();
    let mut e = r.app.edit_of(&doc);
    e.acts.push(super::rows::Act::Pick(id));
    let same = r.app.edit_of(&doc);
    r.app.take_edit(&doc, same, e);
    r.frame();
    assert!(r.app.edit_of(&doc).photo);
    shot(&mut r, "picked");

    // the slider under the histogram, with the mouse: found by trying each height
    let undone = r.app.undo.len();
    let x = r.app.stage[0] + r.app.stage[2] + 230.0;
    let hit = (200..460).step_by(6).find(|y| {
        r.click([x, *y as f32]);
        r.app.props_of(id).unwrap().adjust.exposure != 0.0
    });
    assert!(hit.is_some(), "there is a slider of the exposure");
    let exposure = r.app.props_of(id).unwrap().adjust.exposure;
    r.frame();
    assert_eq!(mean(&r) > was, exposure > 0.0, "{exposure}");
    assert!(bins(&r) != counted, "the histogram is of what is shown");
    assert!(r.app.undo.len() > undone);

    let mut p = r.app.props_of(id).unwrap();
    p.adjust = Adjust { exposure: 0.6, contrast: 0.35, highlights: -0.5, shadows: 0.4, warmth: 0.25, tint: 0.0, saturation: 0.3 };
    r.app.set_props(id, p);
    (0..2).for_each(|_| r.frame());
    shot(&mut r, "developed");
    // its outline was not made again for that, but it is for a new size
    let line = |r: &Rig| Arc::as_ptr(&r.app.outline.as_ref().unwrap().4);
    let had = r.app.outline.as_ref().unwrap().4.clone();
    r.app.set_props(id, Props { adjust: Adjust { contrast: 0.1, ..p.adjust }, ..p });
    r.frame();
    assert_eq!(line(&r), Arc::as_ptr(&had));
    r.app.set_props(id, Props { scale: 0.5, ..p });
    r.frame();
    assert_ne!(line(&r), Arc::as_ptr(&had));
    r.app.set_props(id, p);
    r.frame();
    let mut back = r.app.doc.as_ref().unwrap().nodes[0].clone();
    back.props_mut().default.adjust = Adjust::default();
    assert!(back == layer, "only the settings of the light have changed");
    while !r.app.undo.is_empty() {
        r.app.undo_step();
    }
    (0..2).for_each(|_| r.frame());
    assert_eq!((mean(&r), bins(&r) == counted), (was, true));
}
