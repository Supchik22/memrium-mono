use super::*;
use chebrium::canvas::Canvas;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::State;
use std::sync::Mutex;

static ENV: Mutex<()> = Mutex::new(());

const W: usize = 1000;
const H: usize = 700;

const PROSE: &str = "The pilcrow is older than the paragraph. Scribes marked the start of a new thought with a sign in red ink, and left the space for the rubricator to fill in later, which often never happened.\n\nA text editor is a quiet room: a wide column of words, a caret, and nothing that asks for attention. Lines that are longer than the window wrap at a space, and the caret moves through them row by row, the way the eye reads. Привіт, світе: тут теж є українські слова, і вони переносяться так само.\n\n- one\n- two\n\nThe end.\n";
const CODE: &str = "//! A small example.\nuse std::collections::HashMap;\n\n/// Counts words.\nfn count(text: &str) -> HashMap<String, usize> {\n    let mut out = HashMap::new();\n    for w in text.split_whitespace() {\n        *out.entry(w.to_lowercase()).or_insert(0) += 1; // one more\n    }\n    out\n}\n\nfn main() {\n    let n = count(\"a b a\");\n    println!(\"{} words, {:?}\", n.len(), 'x');\n}\n";

struct Rig {
    app: Diple,
    state: State,
    gfx: Gfx,
    host: Host,
    dark: bool,
    sheet: &'static chebrium::stylesheet::Sheet,
    buf: Vec<u8>,
    dir: PathBuf,
}

impl Rig {
    fn new(tag: &str, files: &[(&str, &str)], dark: bool) -> Rig {
        let dir = std::env::temp_dir().join(format!("diple-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        std::env::set_var("XDG_CONFIG_HOME", dir.join("config"));
        std::env::remove_var("WAYLAND_DISPLAY");
        let mut args = Vec::new();
        for (n, t) in files {
            let p = dir.join(n);
            std::fs::write(&p, t).unwrap();
            args.push(p.to_string_lossy().into_owned());
        }
        let app = Diple::new(args, Settings::default());
        let mut host = Host::default();
        host.activated = true;
        Rig { app, state: State::default(), gfx: Gfx::new(), host, dark, sheet: chebrium::stylesheet::Sheet::memrium(), buf: Vec::new(), dir }
    }

    fn frame(&mut self) {
        let mut buf = vec![0u8; W * H * 4];
        for (i, px) in buf.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
            let (r, g, b) = if self.dark { (0.10 + 0.10 * x, 0.12 + 0.08 * y, 0.22 + 0.12 * (1.0 - x)) } else { (0.62 + 0.25 * x, 0.74 + 0.1 * y, 0.95 - 0.1 * x) };
            px.copy_from_slice(&[(b * 255.0) as u8, (g * 255.0) as u8, (r * 255.0) as u8, 255]);
        }
        let mut canvas = Canvas::new(&mut buf, W, H);
        let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx);
        let dt = self.state.begin_frame();
        let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(self.dark, [0.95, 0.68, 0.10]).with_controls(self.sheet.apply(Default::default())), dt);
        let held = chrome::strip_begin(&mut ui, &mut self.host);
        self.app.draw(&mut ui, [W as f32, H as f32], &mut self.host);
        if let Some(id) = chrome::strip_end(&mut ui, &mut self.host, held, [W as f32, H as f32]) {
            self.app.menu_action(id, &mut self.host);
        }
        let seen = ui.edit_seen;
        self.state.end_frame(seen);
        self.buf = buf;
    }

    fn settle(&mut self, n: usize) {
        for _ in 0..n {
            // (a frame takes real time in a window: the animations need it)
            std::thread::sleep(std::time::Duration::from_millis(16));
            self.frame();
        }
    }

    fn key(&mut self, keysym: Keysym, utf8: Option<&str>, ctrl: bool, shift: bool, raw_code: u32) {
        let ev = KeyEvent { time: 0, raw_code, keysym, utf8: utf8.map(str::to_string) };
        let m = Modifiers { ctrl, shift, ..Default::default() };
        self.app.raw_key(&ev, &m, 0, &mut self.host);
        self.frame();
    }

    fn typ(&mut self, s: &str) {
        for c in s.chars() {
            self.key(Keysym::from_char(c), Some(&c.to_string()), false, false, 0);
        }
    }

    fn doc(&self) -> &Doc {
        &self.app.tabs[self.app.cur].doc
    }

    fn click(&mut self, p: [f32; 2]) {
        self.state.pointer_move(p);
        self.frame();
        self.state.pointer_down(p);
        self.frame();
        self.state.pointer_up();
        self.frame();
    }

    fn shot(&self, name: &str) {
        let Ok(dir) = std::env::var("DIPLE_SHOTS") else { return };
        let mut rgba = self.buf.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        image::save_buffer(PathBuf::from(dir).join(name), &rgba, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn prose_and_code_are_drawn_in_both_looks() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    for dark in [false, true] {
        let mut r = Rig::new("look", &[("essay.txt", PROSE), ("main.rs", CODE)], dark);
        assert_eq!(r.app.tabs.len(), 2);
        r.app.cur = 0;
        r.settle(3);
        assert!(!r.app.mono());
        // the long paragraph wrapped into several rows
        assert!(r.app.tabs[0].layout.rows.len() > r.app.tabs[0].doc.lines.len() + 2);
        r.shot(if dark { "prose-dark.png" } else { "prose-light.png" });
        r.app.cur = 1;
        r.settle(3);
        assert!(r.app.mono());
        r.shot(if dark { "code-dark.png" } else { "code-light.png" });
    }
}

#[test]
fn typing_moving_undo_and_saving_work_through_the_keys() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Rig::new("keys", &[("a.txt", "one\ntwo\n")], false);
    r.settle(2);
    r.key(Keysym::Down, None, true, false, 0);
    r.typ("end ");
    assert_eq!(r.doc().lines[2], "end ");
    r.key(Keysym::Up, None, false, false, 0);
    r.key(Keysym::Home, None, false, false, 0);
    r.typ("ab");
    assert_eq!(r.doc().lines[1], "abtwo");
    // Ctrl+Z by the key's place: one word is one step
    r.key(Keysym::from_char('z'), None, true, false, 44);
    assert_eq!(r.doc().lines[1], "two");
    r.key(Keysym::from_char('s'), None, true, false, 31);
    assert_eq!(std::fs::read_to_string(r.dir.join("a.txt")).unwrap(), "one\ntwo\nend ");
    assert!(!r.doc().dirty);
}

#[test]
fn find_selects_matches_and_replace_all_is_one_step() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Rig::new("find", &[("a.txt", "red green red\nblue red\n")], false);
    r.settle(2);
    r.key(Keysym::from_char('f'), None, true, false, 33);
    assert!(r.app.find.open);
    r.typ("red");
    r.key(Keysym::Return, None, false, false, 0);
    assert_eq!(r.app.find.hits.len(), 3);
    assert_eq!(r.doc().selected_text(), "red");
    r.key(Keysym::Return, None, false, false, 0);
    assert_eq!(r.doc().cur, Pos::new(0, 13));
    r.key(Keysym::from_char('h'), None, true, false, 35);
    r.key(Keysym::Tab, None, false, false, 0);
    r.typ("PINK");
    r.app.replace_all();
    assert_eq!(r.doc().lines[0], "PINK green PINK");
    r.shot("find.png");
    r.app.focus = Focus::Doc;
    r.key(Keysym::from_char('z'), None, true, false, 44);
    assert_eq!(r.doc().lines[0], "red green red");
}

#[test]
fn clicking_puts_the_caret_between_the_letters_and_dragging_selects() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Rig::new("mouse", &[("a.txt", "hello world\nsecond line\n")], false);
    r.settle(3);
    let lh = r.app.face.line_h();
    let y = r.app.area[1] + PAD + lh * 1.5;
    // the second row, far right: the end of the line
    r.click([900.0, y]);
    assert_eq!(r.doc().cur, Pos::new(1, 11));
    r.state.pointer_move([90.0, y]);
    r.frame();
    r.state.pointer_down([90.0, y]);
    r.frame();
    r.state.pointer_move([140.0, y]);
    r.frame();
    r.frame();
    r.state.pointer_up();
    r.frame();
    assert!(r.doc().selection().is_some());
}

#[test]
fn unsaved_text_comes_back_as_a_draft_and_discard_removes_it() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Rig::new("draft", &[], false);
    r.settle(2);
    r.typ("careful words");
    r.app.flush_drafts();
    let drafts = files::load_drafts();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].text, "careful words");
    // a new window finds it again
    let again = Diple::new(Vec::new(), Settings::default());
    assert_eq!(again.tabs[0].doc.text(), "careful words");
    assert!(again.tabs[0].doc.dirty);
    // closing it asks, and discarding deletes the draft
    r.app.close(0);
    assert_eq!(r.app.confirm, Some(0));
    r.app.remove(0);
    assert!(files::load_drafts().is_empty());
}

#[test]
fn a_wrapped_line_is_walked_row_by_row() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let long = "word ".repeat(60);
    let mut r = Rig::new("wrap", &[("a.txt", &format!("{long}\nshort\n"))], false);
    r.settle(3);
    let rows = r.app.tabs[0].layout.rows.iter().filter(|x| x.line == 0).count();
    assert!(rows >= 3, "rows {rows}");
    r.key(Keysym::Down, None, false, false, 0);
    let c = r.doc().cur;
    assert_eq!(c.line, 0);
    assert!(c.col > 20, "{c:?}");
    r.key(Keysym::Up, None, false, false, 0);
    assert_eq!(r.doc().cur.line, 0);
    r.key(Keysym::End, None, true, false, 0);
    assert_eq!(r.doc().cur, Pos::new(2, 0));
}

#[test]
fn every_tab_shape_draws_with_its_options() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    for shape in 0..4u8 {
        for dark in [false, true] {
            let mut r = Rig::new("shapes", &[("essay.txt", PROSE), ("main.rs", CODE), ("notes.md", "# Notes\n"), ("long_file_name_for_the_test.txt", "x")], dark);
            r.app.set.tabs.shape = shape;
            r.app.cur = 1;
            r.app.tabs[2].doc.dirty = true;
            r.settle(30);
            assert_eq!(r.app.strip.rects().len(), 4);
            r.shot(&format!("tabs-{shape}-{}.png", if dark { "dark" } else { "light" }));
        }
    }
}

#[test]
fn a_dragged_tab_follows_the_pointer_and_the_others_glide_aside() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Rig::new("drag", &[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")], false);
    r.settle(30);
    let rects = r.app.strip.rects().to_vec();
    let (a, c) = (rects[0], rects[2]);
    let y = a[1] + a[3] / 2.0;
    // take the first tab by its middle and pull it over the last one
    r.state.pointer_move([a[0] + a[2] / 2.0, y]);
    r.frame();
    r.state.pointer_down([a[0] + a[2] / 2.0, y]);
    r.frame();
    let mut seen_between = false;
    for k in 1..=12 {
        let x = a[0] + a[2] / 2.0 + (c[0] + c[2] - 12.0 - a[0] - a[2] / 2.0) * k as f32 / 12.0;
        r.state.pointer_move([x, y]);
        r.settle(3);
        // while it is on its way, the tabs are not in their final places yet
        let now = r.app.strip.rects().to_vec();
        if now.len() == 3 && now.iter().zip(&rects).any(|(n, o)| (n[0] - o[0]).abs() > 3.0 && (n[0] - o[0]).abs() < (c[0] - a[0]).abs() - 3.0) {
            seen_between = true;
        }
    }
    assert!(seen_between, "tabs jumped instead of gliding");
    r.state.pointer_up();
    r.settle(40);
    let names: Vec<String> = r.app.tabs.iter().map(Tab::name).collect();
    assert_eq!(names, ["b.txt", "c.txt", "a.txt"]);
    assert_eq!(r.app.cur, 2);
    // and they come to rest in even places
    let end = r.app.strip.rects().to_vec();
    assert!((end[1][0] - (end[0][0] + end[0][2])).abs() < 1.5);
    assert!(!r.app.strip.dragging());
}

#[test]
fn closing_a_tab_lets_the_next_ones_slide_into_its_place() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Rig::new("close", &[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")], false);
    r.settle(30);
    let before = r.app.strip.rects().to_vec();
    r.app.close(0);
    r.frame();
    // right after, the third tab has not jumped to the first's place
    let mid = r.app.strip.rects().to_vec();
    assert_eq!(mid.len(), 2);
    assert!(mid[0][0] > before[0][0] + 5.0, "no glide: {mid:?}");
    r.settle(60);
    let end = r.app.strip.rects().to_vec();
    assert!(end[0][0] < mid[0][0]);
    assert!(end[0][2] >= before[0][2]);
}
