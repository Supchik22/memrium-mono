use crate::editor::Pos;
use crate::md::Block;
use super::*;
use chebrium::canvas::Canvas;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::State;
use std::time::SystemTime;

const W: usize = 1100;
const H: usize = 700;

/// A notes folder with a few notes of every kind, of different ages.
fn sample(tag: &str) -> PathBuf {
    std::env::remove_var("WAYLAND_DISPLAY");
    let root = std::env::temp_dir().join(format!("memrium-myelin-app-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Home")).unwrap();
    std::fs::create_dir_all(root.join("Travel/.attachments")).unwrap();
    std::fs::create_dir_all(root.join("Work")).unwrap();
    // a picture: a sunset of a gradient with a sun
    let pic = image::RgbaImage::from_fn(640, 400, |x, y| {
        let t = y as f32 / 400.0;
        let (dx, dy) = (x as f32 - 420.0, y as f32 - 250.0);
        if dx * dx + dy * dy < 60.0 * 60.0 && y < 300 {
            return image::Rgba([255, 214, 120, 255]);
        }
        if y > 300 {
            return image::Rgba([(40.0 + 30.0 * t) as u8, (60.0 + 20.0 * t) as u8, (110.0 + 40.0 * t) as u8, 255]);
        }
        image::Rgba([(250.0 - 40.0 * t) as u8, (140.0 - 60.0 * t) as u8, (90.0 + 60.0 * t) as u8, 255])
    });
    pic.save(root.join("Travel/.attachments/sunset.png")).unwrap();
    std::fs::write(root.join("Travel/.attachments/tickets.pdf"), vec![0u8; 182_000]).unwrap();
    let notes: [(&str, &str, u64); 5] = [
        (
            "Travel/Weekend in Lviv.md",
            "# Weekend in Lviv\n\nTrain leaves at **7:40** from platform 3. Coffee at the old market, then a walk to the High Castle for the ==sunset==. #travel #lviv\n\n## To pack\n- [x] Tickets\n- [x] Charger\n- [ ] Rain jacket\n- [ ] Camera, *the small one*\n\n![sunset](.attachments/sunset.png)\n\n### Plan\n1. Rynok Square\n2. Lychakiv cemetery\n   - the ~~old~~ main gate\n3. Dinner at Baczewski\n\n> The best views are from the tower at golden hour.\n\n[tickets.pdf](.attachments/tickets.pdf)\n\nMore at https://lviv.travel and `booking 4471`.\n",
            0,
        ),
        ("Home/Shopping list.md", "# Shopping list\n- [ ] Milk\n- [x] Bread\n- [ ] **Coffee** beans #groceries\n- [ ] Apples\n", 1),
        ("Ideas.md", "# Ideas\nA desk widget that shows the train times #ideas\n\nNotes app: tables, drawing, links between notes. See [[Weekend in Lviv]] and [[Shopping list]].\n", 3),
        ("Work/Standup.md", "# Standup\n- Sync with phone works over Link\n- Ship the notes app\n#work\n", 9),
        ("Home/Recipes.md", "# Borscht\nBeets, cabbage, potatoes, carrots, onion, a little vinegar.\n```\n1 h on low heat\n```\n", 40),
    ];
    let now = SystemTime::now();
    for (path, text, days) in notes {
        let p = root.join(path);
        std::fs::write(&p, text).unwrap();
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(now - Duration::from_secs(days * 86_400 + 600)).unwrap();
    }
    root
}

struct Rig {
    app: Notes,
    state: State,
    gfx: Gfx,
    host: Host,
    dark: bool,
    /// the theme it wears
    sheet: &'static chebrium::stylesheet::Sheet,
    buf: Vec<u8>,
}

impl Rig {
    fn new(root: PathBuf, dark: bool) -> Rig {
        let mut app = Notes::new(root, false);
        app.pics.at_once = true;
        let mut host = Host::default();
        host.activated = true;
        Rig { app, state: State::default(), gfx: Gfx::new(), host, dark, sheet: chebrium::stylesheet::Sheet::memrium(), buf: Vec::new() }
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

    /// A frame of the settings window (a window of its own, 560 by 330).
    fn dialog_frame(&mut self) -> Vec<u8> {
        let (w, h) = (560usize, 330usize);
        let mut buf = vec![0u8; w * h * 4];
        for px in buf.chunks_exact_mut(4) {
            px.copy_from_slice(&if self.dark { [40, 32, 30, 255] } else { [243, 238, 236, 255] });
        }
        let mut canvas = Canvas::new(&mut buf, w, h);
        let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx);
        let dt = self.state.begin_frame();
        let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(self.dark, [0.95, 0.68, 0.10]).with_controls(self.sheet.apply(Default::default())), dt);
        self.app.draw_dialog(DIALOG_SETTINGS, &mut ui, [w as f32, h as f32], &mut self.host);
        let seen = ui.edit_seen;
        self.state.end_frame(seen);
        buf
    }

    fn settle(&mut self, n: usize) {
        for _ in 0..n {
            std::thread::sleep(Duration::from_millis(16));
            self.frame();
        }
    }

    fn click(&mut self, p: [f32; 2]) {
        self.state.pointer_move(p);
        self.frame();
        self.state.pointer_down(p);
        self.frame();
        self.state.pointer_up();
        self.frame();
    }

    fn key(&mut self, keysym: Keysym, utf8: Option<&str>, ctrl: bool, raw_code: u32) {
        let ev = KeyEvent { time: 0, raw_code, keysym, utf8: utf8.map(str::to_string) };
        let m = Modifiers { ctrl, ..Default::default() };
        self.app.raw_key(&ev, &m, 0, &mut self.host);
        self.frame();
    }

    fn typ(&mut self, s: &str) {
        for c in s.chars() {
            self.key(Keysym::from_char(c), Some(&c.to_string()), false, 0);
        }
    }

    fn shot(&self, name: &str) {
        let Ok(dir) = std::env::var("NOTES_SHOTS") else { return };
        let mut rgba = self.buf.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        image::save_buffer(PathBuf::from(dir).join(name), &rgba, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
    }
}

#[test]
fn the_window_shows_folders_the_list_and_the_note_in_both_looks() {
    let root = sample("look");
    for dark in [false, true] {
        let mut r = Rig::new(root.clone(), dark);
        r.settle(3);
        // the newest note is open, with its picture
        assert_eq!(r.app.open.as_deref(), Some(root.join("Travel/Weekend in Lviv.md").as_path()));
        assert_eq!(r.app.shown.len(), 5);
        assert!(r.buf.iter().any(|&b| b != 0));
        r.shot(if dark { "notes-dark.png" } else { "notes-light.png" });
        // a pinned note goes to the top under its own header
        if !dark {
            let ideas = root.join("Ideas.md");
            r.app.store.toggle_pin(&ideas);
            r.app.refilter();
            r.settle(2);
            assert!(matches!(&r.app.rows[0], Row::Head(h) if h == "Pinned"));
            r.shot("notes-pinned.png");
            r.app.store.toggle_pin(&ideas);
            r.app.refilter();
            r.settle(2);
        }
        // the editor with the caret in the checklist: its marks show
        r.click([760.0, 300.0]);
        r.settle(2);
        assert_eq!(r.app.focus, Focus::Editor);
        r.shot(if dark { "notes-editing-dark.png" } else { "notes-editing-light.png" });
        // the rest of the note: numbered items, a quote, a file, code
        r.app.ed.as_mut().unwrap().scroll = 560.0;
        r.settle(30);
        r.shot(if dark { "notes-lower-dark.png" } else { "notes-lower-light.png" });
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn typing_writes_the_note_and_names_it_after_its_title() {
    let root = sample("type");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    r.key(Keysym::n, Some("n"), true, 49);
    assert_eq!(r.app.focus, Focus::Editor);
    r.typ("Groceries");
    r.key(Keysym::Return, Some("\r"), false, 0);
    r.key(Keysym::L, Some("L"), true, 38);
    // (Ctrl+Shift+L wants Shift: set the line by the menu's command instead)
    r.app.command(cmd::CHECKLIST, &mut r.host);
    r.typ("eggs");
    r.key(Keysym::Return, Some("\r"), false, 0);
    r.typ("tea");
    r.app.save_now();
    let p = root.join("Groceries.md");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "# Groceries\n- [ ] eggs\n- [ ] tea\n");
    assert_eq!(r.app.open.as_deref(), Some(p.as_path()));
    assert_eq!(r.app.store.notes.iter().filter(|n| n.title == "Groceries").count(), 1);
    r.settle(2);
    r.shot("notes-new.png");
    // a note left empty is not kept
    r.key(Keysym::n, Some("n"), true, 49);
    let empty = r.app.open.clone().unwrap();
    assert!(empty.exists());
    r.click([400.0, 140.0]);
    r.settle(1);
    assert!(!empty.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_box_ticks_with_a_click_and_search_and_tags_narrow_the_list() {
    let root = sample("tick");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    let home = root.join("Home/Shopping list.md");
    r.app.open_note(&home);
    r.settle(2);
    // the first box ("Milk") is the second line; find where it was drawn: the editor's column is centred
    let area = r.app.editor_rect;
    let width = (area[2] - 56.0 - widgets::BAR_ZONE).clamp(120.0, 740.0);
    let left = area[0] + ((area[2] - width) / 2.0).max(28.0);
    // the title (26 px, 10 above, rows of 34) then the first item's row
    let y = area[1] + 44.0 + 10.0 + 34.0 + 2.0 + 2.0 + 23.0 / 2.0;
    r.click([left + 9.0, y]);
    r.app.save_now();
    assert!(std::fs::read_to_string(&home).unwrap().contains("- [x] Milk"), "{}", std::fs::read_to_string(&home).unwrap());
    // search
    r.app.query = "borscht".into();
    r.app.refilter();
    assert_eq!(r.app.shown.len(), 1);
    r.app.query.clear();
    r.app.go(Place::Tag("travel".into()));
    assert_eq!(r.app.shown.len(), 1);
    r.app.go(Place::Folder("Home".into()));
    assert_eq!(r.app.shown.len(), 2);
    // deleting goes to Recently Deleted
    r.app.delete_note(&home);
    assert_eq!(r.app.shown.len(), 1);
    r.app.go(Place::Trash);
    assert_eq!(r.app.shown.len(), 1);
    r.settle(2);
    r.shot("notes-trash.png");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn selected_text_gets_a_bar_of_formats() {
    let root = sample("bar");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    r.key(Keysym::n, Some("n"), true, 49);
    r.typ("hello");
    r.key(Keysym::Return, Some("\r"), false, 0);
    r.typ("world");
    r.settle(2);
    assert!(r.app.ed.as_ref().unwrap().shield.is_none());
    r.app.ed.as_mut().unwrap().select_all();
    r.settle(2);
    let bar = r.app.ed.as_ref().unwrap().shield.expect("the bar is up");
    r.shot("notes-bar.png");
    // a press on the first button makes the text bold and leaves it selected
    r.click([bar[0] + 20.0, bar[1] + 18.0]);
    let ed = r.app.ed.as_ref().unwrap();
    assert!(ed.text().contains("**"), "{}", ed.text());
    assert!(ed.selection().is_some());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn code_is_set_in_the_monospace_face() {
    let root = sample("code");
    std::fs::write(root.join("Code.md"), "# Code\n\nA word `inline_code(x)` and a block:\n\n```rust\nfn main() {\n    println!(\"iiii WWWW\");\n}\n```\n").unwrap();
    let mut r = Rig::new(root.clone(), false);
    r.app.open_note(&root.join("Code.md"));
    r.settle(20);
    r.shot("notes-code.png");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_extension_has_a_button_in_the_bar_that_opens_its_actions() {
    use memrium_core::plugins::{Action, Answer, Ask};
    let root = sample("barext");
    let mut r = Rig::new(root.clone(), false);
    r.app.blocks = std::rc::Rc::new(std::cell::RefCell::new(crate::blocks::Blocks::with(|a: &Ask| match a {
        Ask::Actions => Ok(Answer::Actions(vec![Action { plugin: "x".into(), id: "go".into(), label: "Parse it".into() }])),
        _ => Err("no".into()),
    })));
    r.app.blocks.borrow_mut().discover();
    r.settle(10);
    r.key(Keysym::n, Some("n"), true, 49);
    r.typ("hello");
    r.settle(2);
    r.app.ed.as_mut().unwrap().select_all();
    r.settle(2);
    let bar = r.app.ed.as_ref().unwrap().shield.expect("the bar is up");
    // one button more than the nine formats
    assert!(bar[2] > 10.0 * 34.0 - 1.0 && bar[2] < 11.0 * 34.0, "{bar:?}");
    r.shot("notes-bar-extension.png");
    assert!(r.app.menu.is_none());
    r.click([bar[0] + bar[2] - 21.0, bar[1] + 18.0]);
    let menu = r.app.menu.as_ref().expect("the actions are offered");
    assert_eq!(menu.items.len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_settings_say_which_buttons_the_bar_has_and_in_what_order() {
    use memrium_core::plugins::{Action, Answer, Ask};
    let root = sample("barset");
    let mut r = Rig::new(root.clone(), false);
    r.app.blocks = std::rc::Rc::new(std::cell::RefCell::new(crate::blocks::Blocks::with(|a: &Ask| match a {
        Ask::Actions => Ok(Answer::Actions(vec![Action { plugin: "x".into(), id: "go".into(), label: "Parse it".into() }])),
        _ => Err("no".into()),
    })));
    r.app.blocks.borrow_mut().discover();
    r.settle(10);
    r.key(Keysym::n, Some("n"), true, 49);
    r.typ("hello");
    r.app.ed.as_mut().unwrap().select_all();
    r.settle(2);
    let width = |r: &Rig| r.app.ed.as_ref().unwrap().shield.map(|b| b[2]);
    let full = width(&r).expect("the bar is up");
    r.app.command(cmd::SETTINGS, &mut r.host);
    assert_eq!(r.app.dialogs().len(), 1);
    // a button less, and the width follows
    r.app.settings.items.retain(|n| n != "strike");
    r.settle(2);
    assert!((full - width(&r).unwrap() - 34.0).abs() < 0.5, "{full} {:?}", width(&r));
    // an action with a button of its own is one button more
    r.app.settings.items.push("x/go".into());
    r.settle(2);
    assert!((full - width(&r).unwrap()).abs() < 0.5);
    // a button that is not there (an extension taken away) leaves no hole
    r.app.settings.items.push("gone/x".into());
    r.settle(2);
    assert!((full - width(&r).unwrap()).abs() < 0.5);
    // no bar at all
    r.app.settings.bar = false;
    r.settle(2);
    assert!(width(&r).is_none());
    r.app.settings.save(&root);
    assert!(!crate::settings::Settings::load(&root).bar);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_settings_window_shows_the_bar_to_drag_and_to_take_buttons_off() {
    let root = sample("setwin");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    r.app.settings_open = true;
    let cell = |i: usize| [24.0 + 4.0 + i as f32 * 34.0 + 17.0, 90.0 + 18.0];
    let save = |buf: &[u8], name: &str| {
        let Ok(dir) = std::env::var("NOTES_SHOTS") else { return };
        let mut rgba = buf.to_vec();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        image::save_buffer(PathBuf::from(dir).join(name), &rgba, 560, 330, image::ColorType::Rgba8).unwrap();
    };
    let buf = r.dialog_frame();
    save(&buf, "settings-bar.png");
    let before = r.app.settings.items.clone();
    // a drag from the first place to the fourth moves the button as it goes
    r.state.pointer_move(cell(0));
    r.dialog_frame();
    r.state.pointer_down(cell(0));
    r.dialog_frame();
    r.state.pointer_move(cell(3));
    r.dialog_frame();
    r.state.pointer_up();
    r.dialog_frame();
    assert_eq!(&r.app.settings.items[..4], ["italic", "strike", "highlight", "bold"], "{:?}", r.app.settings.items);
    assert_eq!(r.app.settings.items.len(), before.len());
    // a right click takes one off, and it can be added again from below
    r.state.pointer_move(cell(1));
    r.dialog_frame();
    r.state.pointer_right_down(cell(1));
    r.dialog_frame();
    assert!(!r.app.settings.items.iter().any(|n| n == "strike"), "{:?}", r.app.settings.items);
    let buf = r.dialog_frame();
    save(&buf, "settings-bar-took-off.png");
    // the saved file says so
    assert!(!crate::settings::Settings::load(&root).items.iter().any(|n| n == "strike"));
    // the first of the palette is "strike" or the first of what is free: press it and it joins the end
    let n = r.app.settings.items.len();
    r.state.pointer_move([24.0 + 17.0, 172.0 + 15.0]);
    r.dialog_frame();
    r.state.pointer_down([24.0 + 17.0, 172.0 + 15.0]);
    r.dialog_frame();
    r.state.pointer_up();
    r.dialog_frame();
    assert_eq!(r.app.settings.items.len(), n + 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ctrl_and_the_wheel_change_the_size_of_the_text_and_it_is_kept() {
    let root = sample("zoom");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    r.state.pointer_move([760.0, 300.0]);
    r.state.mods.ctrl = true;
    r.state.scroll = -120.0;
    r.frame();
    let z = r.app.ed.as_ref().unwrap().zoom;
    assert!(z > 1.2, "{z}");
    r.state.mods.ctrl = false;
    r.settle(30);
    r.shot("notes-zoom.png");
    assert!((Rig::new(root.clone(), false).app.zoom - z).abs() < 0.01);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_dropped_song_becomes_a_card_that_plays() {
    let root = sample("song");
    // a second of silence, as a WAV
    let wav = root.join("tune.wav");
    let data = 8000u32 * 2;
    let mut b = b"RIFF".to_vec();
    b.extend((36 + data).to_le_bytes());
    b.extend(b"WAVEfmt ");
    for v in [16u32, 0x0001_0001, 8000, 16000, 0x0010_0002] {
        b.extend(v.to_le_bytes());
    }
    b.extend(b"data");
    b.extend(data.to_le_bytes());
    b.resize(44 + data as usize, 0);
    std::fs::write(&wav, b).unwrap();
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    r.key(Keysym::n, Some("n"), true, 49);
    r.typ("Mix");
    r.app.dropped(vec![wav], String::new(), &mut r.host);
    r.settle(3);
    assert!(r.app.ed.as_ref().unwrap().text().contains("[tune.wav](.attachments/"), "{}", r.app.ed.as_ref().unwrap().text());
    r.shot("notes-song.png");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_cross_on_a_picture_takes_it_out_of_the_note() {
    let root = sample("cross");
    let mut r = Rig::new(root.clone(), false);
    r.settle(3);
    assert!(r.app.ed.as_ref().unwrap().text().contains("!["));
    // the picture's top right corner (as in the screenshot of the window)
    r.state.pointer_move([900.0, 500.0]);
    r.settle(2);
    r.shot("notes-cross.png");
    r.click([1066.0, 409.0]);
    r.settle(2);
    assert!(!r.app.ed.as_ref().unwrap().text().contains("!["), "{}", r.app.ed.as_ref().unwrap().text());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_recording_sits_in_the_text_and_its_words_follow_it() {
    let root = sample("voice");
    let mut r = Rig::new(root.clone(), false);
    r.settle(3);
    let rec = std::env::temp_dir().join(format!("memrium-voice-test-{}", std::process::id()));
    std::fs::create_dir_all(&rec).unwrap();
    let file = rec.join("Voice 2026-12-10 15.40.00.wav");
    std::fs::write(&file, b"RIFF....WAVE").unwrap();
    assert!(crate::voice::is_voice(&file));
    // written into a line, between words
    r.app.focus = Focus::Editor;
    let ed = r.app.ed.as_mut().unwrap();
    ed.lines = vec!["Idea".into(), "for tomorrow".into()];
    ed.insert("");
    ed.set_caret(Pos::new(1, 3));
    let link = r.app.keep_voice(&file).expect("the recording went in");
    let line = r.app.ed.as_ref().unwrap().lines[1].clone();
    assert_eq!(line, format!("for [Voice 2026-12-10 15.40.00]({link})  tomorrow"));
    assert!(matches!(crate::md::line(&line).block, Block::Plain));
    r.app.words_arrived(&link, "said out loud");
    assert!(r.app.ed.as_ref().unwrap().lines[1].contains(&format!("{link}) said out loud")));
    // one thing to the caret, and to Backspace
    let end = line.find(".wav)").unwrap() + 5;
    let ed = r.app.ed.as_mut().unwrap();
    ed.set_caret(Pos::new(1, 10));
    assert_eq!(ed.cur.col, end);
    ed.backspace(false);
    assert!(ed.lines[1].starts_with("for  said"), "{}", ed.lines[1]);
    ed.undo();
    // in a note that is not open
    r.app.save_now();
    let path = r.app.open.clone().unwrap();
    r.app.close_note();
    r.app.words_arrived(&link, "and more");
    assert!(std::fs::read_to_string(&path).unwrap().contains(&format!("{link}) and more said")));
    // a note of nothing but a recording is kept, and named for it
    let only = format!("[Voice a]({link})");
    std::fs::write(&path, &only).unwrap();
    r.app.open_note(&path);
    r.app.close_note();
    assert!(path.exists());
    assert_eq!(crate::store::title_and_preview(&only).0, "Voice note");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&rec);
}

#[test]
fn the_quick_window_adds_to_a_saved_page() {
    let root = sample("into");
    let note = root.join("page.md");
    std::fs::write(&note, "# A page\n\n> quoted\n").unwrap();
    let mut q = crate::quick::Quick::into(root.clone(), note.clone());
    q.ed.insert("my words");
    q.save();
    // more is quoted while the window is open
    let old = std::fs::read_to_string(&note).unwrap();
    std::fs::write(&note, old + "\n> more\n").unwrap();
    q.ed.insert(", and more of them");
    q.save();
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "# A page\n\n> quoted\n\nmy words, and more of them\n\n> more\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_quick_window_makes_a_note_only_when_something_is_written() {
    let root = sample("quick");
    let count = || std::fs::read_dir(&root).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).count();
    let before = count();
    let mut q = crate::quick::Quick::new(root.clone());
    q.save();
    assert_eq!(count(), before);
    q.ed.insert("Call the bank");
    q.save();
    assert_eq!(count(), before + 1);
    q.ed.insert(" tomorrow");
    q.save();
    assert_eq!(count(), before + 1);
    assert_eq!(std::fs::read_to_string(q.path.as_ref().unwrap()).unwrap().trim(), "Call the bank tomorrow");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_voice_note_shows_its_wave_and_length() {
    let root = sample("wave");
    let rec = std::env::temp_dir().join(format!("memrium-wave-test-{}", std::process::id()));
    std::fs::create_dir_all(&rec).unwrap();
    let file = rec.join("Voice 2026-12-10 16.00.00.wav");
    // three seconds of a tone that swells and falls, as a WAV
    let samples: Vec<u8> = (0..48000).flat_map(|i| {
        let t = i as f32 / 16000.0;
        (((t * 4.0).sin().abs() * (t * 1.1).sin().abs() * (i as f32 * 0.3).sin() * 12000.0) as i16).to_le_bytes()
    }).collect();
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data".to_vec();
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(&samples);
    std::fs::write(&file, &wav).unwrap();
    let (ms, wave) = crate::voice::shape(&wav);
    assert_eq!((ms, wave.len()), (3000, crate::voice::BARS));
    let mut r = Rig::new(root.clone(), false);
    r.settle(3);
    r.app.focus = Focus::Editor;
    let ed = r.app.ed.as_mut().unwrap();
    ed.set_caret(Pos::new(2, 999));
    let link = r.app.keep_voice(&file).unwrap();
    r.app.words_arrived(&link, "and this is what was said.");
    r.settle(3);
    r.shot("notes-wave.png");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&rec);
}

#[test]
fn a_time_in_a_checklist_item_becomes_a_reminder() {
    let root = sample("remind");
    let mut r = Rig::new(root.clone(), false);
    r.settle(3);
    r.app.focus = Focus::Editor;
    let ed = r.app.ed.as_mut().unwrap();
    ed.lines = vec!["# Today".into(), "- [ ] ".into(), "text tomorrow".into()];
    ed.insert("");
    ed.set_caret(Pos::new(1, 6));
    ed.insert("call mum tomorrow at 9");
    ed.newline();
    let line = ed.lines[1].clone();
    assert!(line.starts_with("- [ ] call mum @20") && line.ends_with(" 09:00"), "{line}");
    // an ordinary line keeps its words
    assert_eq!(ed.lines.last().unwrap(), "text tomorrow");
    // undo gives the words back, and they stay
    ed.undo();
    ed.undo();
    assert_eq!(ed.lines[1], "- [ ] call mum tomorrow at 9");
    ed.redo();
    ed.redo();
    r.settle(3);
    r.shot("notes-reminder.png");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lorem_and_tab_write_placeholder_text() {
    let root = sample("lorem");
    let mut r = Rig::new(root.clone(), false);
    r.settle(3);
    r.app.focus = Focus::Editor;
    let ed = r.app.ed.as_mut().unwrap();
    ed.lines = vec![String::new()];
    ed.insert("");
    ed.set_caret(Pos::new(0, 0));
    r.typ("lorem 2");
    r.key(Keysym::Tab, None, false, 15);
    let ed = r.app.ed.as_ref().unwrap();
    assert!(ed.lines[0].starts_with("Lorem ipsum dolor sit amet"), "{}", ed.lines[0]);
    assert_eq!(ed.lines.len(), 3);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn what_cannot_be_taken_back_is_asked_about_first() {
    let root = sample("ask");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    let home = root.join("Home/Shopping list.md");
    r.app.delete_note(&home);
    r.app.go(Place::Trash);
    r.settle(2);
    let gone = r.app.open.clone().unwrap();
    // the toolbar's click opens the question and is not taken for an answer to it
    r.app.command(cmd::DELETE, &mut r.host);
    r.settle(2);
    assert!(r.app.ask.is_some() && gone.exists());
    r.shot("notes-ask.png");
    r.key(Keysym::Escape, None, false, 0);
    assert!(r.app.ask.is_none() && gone.exists());
    r.app.command(cmd::EMPTY_TRASH, &mut r.host);
    r.settle(2);
    // "Empty", the right one of the two buttons of the card in the middle
    r.click([W as f32 / 2.0 + 75.0, H as f32 / 2.0 + 33.0]);
    r.settle(2);
    assert!(r.app.ask.is_none() && !gone.exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// Every theme, light and dark, for looking at (NOTES_SHOTS).
#[test]
fn every_theme_draws_the_window() {
    let root = sample("themes");
    let mut sheets = vec![("memrium", chebrium::stylesheet::Sheet::memrium())];
    for (name, css) in chebrium::stylesheet::THEMES {
        sheets.push((name, &*Box::leak(Box::new(chebrium::stylesheet::Sheet::parse(css).0))));
    }
    for (name, sheet) in sheets {
        for dark in [false, true] {
            let mut r = Rig::new(root.clone(), dark);
            r.sheet = sheet;
            r.settle(3);
            r.app.ed.as_mut().unwrap().scroll = 330.0;
            r.settle(20);
            r.shot(&format!("theme-{name}-{}.png", if dark { "dark" } else { "light" }));
            assert!(r.buf.iter().any(|&b| b != 0));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The real Rozbir in the real host: `plugins/rozbir/build.sh`, `cargo build --release -p memrium-plugins`, then
/// `MEMRIUM_PLUGINS_BIN=$PWD/target/release/memrium_plugins cargo test -p memrium-myelin`.
#[test]
fn a_block_of_an_extension_is_drawn_and_marked() {
    use memrium_core::plugins::{ask_at, Answer, Ask};
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/rozbir/target/package");
    let Some(program) = std::env::var_os("MEMRIUM_PLUGINS_BIN").filter(|_| built.join("plugin.wasm").exists()) else {
        eprintln!("skipped: the host or plugins/rozbir is not built");
        return;
    };
    let root = sample("blocks");
    // (folders of the host's own, short: a socket's path has a limit)
    let dir = std::env::temp_dir().join(format!("mp{}", std::process::id()));
    std::fs::create_dir_all(dir.join("data/memrium/plugins/rozbir")).unwrap();
    for f in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(built.join(f), dir.join("data/memrium/plugins/rozbir").join(f)).unwrap();
    }
    let mut child = std::process::Command::new(program).arg("serve").env("XDG_RUNTIME_DIR", &dir).env("XDG_DATA_HOME", dir.join("data")).spawn().unwrap();
    let socket = dir.join("memrium-plugins.sock");
    for _ in 0..200 {
        if socket.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let note = "# Урок\n\nМаленький хлопчик швидко читав цікаву книжку.\n";
    std::fs::write(root.join("Urok.md"), note).unwrap();
    let mut r = Rig::new(root.clone(), false);
    r.app.blocks = std::rc::Rc::new(std::cell::RefCell::new(crate::blocks::Blocks::with(move |a: &Ask| -> Result<Answer, String> { ask_at(&socket, a) })));
    r.app.blocks.borrow_mut().discover();
    r.app.open_note(&root.join("Urok.md"));
    r.settle(20);
    assert_eq!(r.app.blocks.borrow().actions.len(), 2);
    let ed = r.app.ed.as_mut().unwrap();
    ed.anchor = Some(crate::editor::Pos::new(2, 0));
    ed.cur = crate::editor::Pos::new(2, ed.lines[2].chars().count());
    r.app.run_extension(0);
    r.settle(30);
    assert!(r.app.ed.as_ref().unwrap().text().contains("```rozbir\nv: 1\ntool: members\ntext: Маленький"), "{}", r.app.ed.as_ref().unwrap().text());
    r.shot("blocks-new.png");
    // mark a word through the block, as a press on it would
    let ed = r.app.ed.as_ref().unwrap();
    let (at, _, plugin, body) = r.app.blocks.borrow().find(&ed.lines).remove(0);
    for (brush, word) in [(3, 1), (0, 2), (4, 3), (1, 4), (3, 5), (2, 6)] {
        let body = r.app.blocks.borrow().find(&r.app.ed.as_ref().unwrap().lines).remove(0).3;
        r.app.blocks.borrow_mut().press(&plugin, &body, memrium_core::plugins::Event::Pressed(100 + brush), at);
        r.settle(10);
        r.app.blocks.borrow_mut().press(&plugin, &body, memrium_core::plugins::Event::PiecePressed { node: 1, piece: word }, at);
        r.settle(10);
    }
    let text = r.app.ed.as_ref().unwrap().text();
    assert_ne!(body, r.app.blocks.borrow().find(&r.app.ed.as_ref().unwrap().lines).remove(0).3);
    assert!(text.contains("2 хлопчик: підмет") && text.contains("4 читав: присудок") && text.contains("6 книжку: додаток"), "{text}");
    r.shot("blocks-marked.png");
    // one undo takes back one mark
    r.app.ed.as_mut().unwrap().undo();
    r.settle(10);
    assert!(!r.app.ed.as_ref().unwrap().text().contains("6 книжку: додаток"));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

/// A note goes out of the window only when it was held still and then moved; a plain drag along the list, a click and
/// a slip take nothing.
#[test]
fn a_note_is_taken_out_only_after_a_hold_and_a_move() {
    let root = sample("dragout");
    let mut r = Rig::new(root.clone(), false);
    r.settle(2);
    let row = r.app.note_rects.first().map(|(_, rect)| *rect).expect("a note row");
    let at = [row[0] + 60.0, row[1] + 20.0];
    // 1. a press and a move at once: an ordinary drag
    r.state.pointer_move(at);
    r.frame();
    r.state.pointer_down(at);
    r.frame();
    r.state.pointer_move([at[0] + 40.0, at[1]]);
    r.frame();
    assert!(r.host.start_drag.is_none() && r.app.hold.is_none(), "moved before the hold");
    r.state.pointer_up();
    r.frame();
    // 2. held, but let go without moving: a click
    r.state.pointer_move(at);
    r.frame();
    r.state.pointer_down(at);
    r.settle(45);
    assert!(r.app.hold.as_ref().is_some_and(|h| h.armed), "held long enough");
    assert!(r.host.start_drag.is_none());
    r.state.pointer_up();
    r.frame();
    assert!(r.host.start_drag.is_none() && r.app.hold.is_none());
    // 3. held, then moved a little (under the threshold): still nothing
    r.state.pointer_move(at);
    r.frame();
    r.state.pointer_down(at);
    r.settle(45);
    r.state.pointer_move([at[0] + 6.0, at[1]]);
    r.frame();
    assert!(r.host.start_drag.is_none(), "a slip is not a drag");
    // 4. held, then moved far: out it goes, as a file
    r.state.pointer_move([at[0] + 40.0, at[1] + 10.0]);
    r.frame();
    let drag = r.host.start_drag.take().expect("dragged out");
    assert_eq!(drag.offers[0].0, "text/uri-list");
    let uri = String::from_utf8(drag.offers[0].1()).unwrap();
    let path = uri.trim().strip_prefix("file://").unwrap_or_default().replace("%20", " ");
    assert!(path.ends_with(".myelmd") && std::path::Path::new(&path).is_file(), "{uri}");
    r.state.pointer_up();
    r.frame();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&root);
}
