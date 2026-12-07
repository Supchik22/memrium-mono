//! Memrium Legramium: a Telegram client built on Chebrium. A standalone Wayland client (software-drawn, redraws only
//! while something moves or the network delivers). The protocol is `grammers` on a tokio thread (`net`); this file owns
//! the state and the event loop, `view` draws the chat list and the conversation, `login` the sign-in screens.
//!
//! Not supported (the library has no support): secret chats and calls.

mod config;
mod layout;
mod login;
mod model;
mod net;
mod pics;
mod view;
mod widgets;

use chebrium::app::{self, App, Config, Decorations, Host, Inbox, KeyEvent, Keysym, Modifiers, Waker};
use chebrium::chrome;
use chebrium::input::{Key, KeyMods};
use chebrium::spring::Spring;
use chebrium::ui::Ui;
use model::{Chats, History, Message};
use net::{Cmd, Ev};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

/// the folder rail on the left, then the chat list
pub const RAIL_W: f32 = 78.0;
pub const SIDE_W: f32 = 312.0 + RAIL_W;
pub const TOP_H: f32 = 52.0;

/// Where the user is in the sign-in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// no api_id / api_hash: explain how to get them
    Setup,
    Phone,
    Code,
    Password,
    /// sign in by scanning a QR code
    Qr,
    /// waiting for the first answer of the network
    Connecting,
    Main,
}

pub struct Legramium {
    screen: Screen,
    cmd: Option<UnboundedSender<Cmd>>,
    inbox: Inbox<Ev>,
    outbox: app::Outbox<Ev>,
    // ---- login
    phone: String,
    code: String,
    password: String,
    hint: String,
    /// how the login code was delivered, and what a resend would use
    pub code_sent: String,
    pub code_next: Option<String>,
    /// `tg://login?token=…` to show as a QR code
    pub qr_url: String,
    /// decoded round profile photos (`None`: the chat has none)
    avatars: HashMap<i64, Option<Arc<chebrium::picture::Pic>>>,
    avatar_asked: HashSet<i64>,
    /// avatars of chats without a photo: a colour squircle, made once
    plain_avatars: HashMap<i64, Arc<chebrium::picture::Pic>>,
    /// pictures of photo / sticker / video messages (`None`: nothing to show)
    thumbs: HashMap<(i64, i32), Option<Arc<chebrium::picture::Pic>>>,
    thumb_asked: HashSet<(i64, i32)>,
    folders: Vec<model::Folder>,
    /// 0 = all chats, i = folders[i - 1]
    folder: usize,
    rail_scroll: f32,
    /// a request is in flight: the button is disabled
    busy: bool,
    error: String,
    /// the error text eases out after a few seconds
    error_age: f32,
    // ---- messenger
    me: String,
    chats: Chats,
    history: History,
    selected: Option<i64>,
    search: String,
    draft: String,
    /// Enter was pressed this frame (the composer field cannot tell Enter from a click elsewhere)
    enter: bool,
    focus_composer: bool,
    offline: bool,
    next_local: i32,
    /// chats whose newest page was requested / older pages asked for (by oldest id)
    opened: HashSet<i64>,
    older_asked: HashSet<(i64, i32)>,
    now: i64,
    // ---- view state
    list_scroll: f32,
    /// distance of the view from the newest message, px (0 = at the bottom)
    thread_scroll: f32,
    cache: Option<view::ThreadCache>,
    sel_hl: [Spring; 5],
    sel_init: bool,
    /// pop-in of the conversation when another chat opens
    pop: Spring,
    login_pop: Spring,
    focus_login: bool,
}

impl Legramium {
    pub fn new(creds: Option<config::Credentials>) -> Legramium {
        let (outbox, inbox) = app::channel();
        let mut s = Legramium::blank(outbox, inbox);
        // the first screen pops in too
        s.login_pop.target = 1.0;
        match creds {
            Some(c) => {
                s.cmd = Some(net::spawn(c, s.outbox.clone()));
                s.screen = Screen::Connecting;
            }
            None => s.screen = Screen::Setup,
        }
        s
    }

    fn blank(outbox: app::Outbox<Ev>, inbox: Inbox<Ev>) -> Legramium {
        Legramium {
            screen: Screen::Setup,
            cmd: None,
            inbox,
            outbox,
            phone: String::new(),
            code: String::new(),
            password: String::new(),
            hint: String::new(),
            code_sent: String::new(),
            code_next: None,
            qr_url: String::new(),
            avatars: HashMap::new(),
            avatar_asked: HashSet::new(),
            plain_avatars: HashMap::new(),
            thumbs: HashMap::new(),
            thumb_asked: HashSet::new(),
            folders: Vec::new(),
            folder: 0,
            rail_scroll: 0.0,
            busy: false,
            error: String::new(),
            error_age: 0.0,
            me: String::new(),
            chats: Chats::default(),
            history: History::default(),
            selected: None,
            search: String::new(),
            draft: String::new(),
            enter: false,
            focus_composer: false,
            offline: false,
            next_local: -1,
            opened: HashSet::new(),
            older_asked: HashSet::new(),
            now: now(),
            list_scroll: 0.0,
            thread_scroll: 0.0,
            cache: None,
            sel_hl: [Spring::new(0.0, 2200.0, 1.0), Spring::new(0.0, 2200.0, 1.0), Spring::new(0.0, 2200.0, 1.0), Spring::new(0.0, 2200.0, 1.0), Spring::new(0.0, 2400.0, 1.0)],
            sel_init: false,
            pop: Spring::new(1.0, 1100.0, 0.85),
            login_pop: Spring::new(0.0, 1100.0, 0.85),
            focus_login: true,
        }
    }

    fn send_cmd(&mut self, c: Cmd) {
        if let Some(tx) = &self.cmd {
            let _ = tx.send(c);
        }
    }

    /// Apply one thing the network said.
    pub fn apply(&mut self, ev: Ev) {
        self.busy = false;
        match ev {
            Ev::NeedPhone => self.step(Screen::Phone),
            Ev::NeedCode { sent, next } => {
                (self.code_sent, self.code_next) = (sent, next);
                self.step(Screen::Code)
            }
            Ev::Qr(url) => {
                self.qr_url = url;
                self.step(Screen::Qr);
            }
            Ev::NeedPassword(hint) => {
                self.hint = hint;
                self.step(Screen::Password);
            }
            Ev::Ready(name) => {
                self.me = name;
                self.step(Screen::Main);
                // secrets are not kept in memory longer than needed
                self.phone.clear();
                self.code.clear();
                self.password.clear();
            }
            Ev::Chats(list) => {
                self.chats.set(list);
                if self.screen != Screen::Main {
                    self.step(Screen::Main);
                }
            }
            Ev::History { chat, msgs, older } => {
                let _ = older;
                self.history.merge(chat, msgs);
            }
            Ev::Incoming { chat, msg } => {
                let viewing = self.selected == Some(chat);
                let unread = u32::from(!msg.out && !viewing);
                let (text, date) = (msg.text.clone(), msg.date);
                self.history.merge(chat, vec![msg]);
                if self.chats.get(chat).is_some() {
                    self.chats.bump(chat, &text, date, unread);
                }
                if viewing {
                    self.send_cmd(Cmd::MarkRead(chat));
                }
            }
            Ev::Sent { chat, msg, local } => {
                self.history.remove(chat, local);
                let (text, date) = (msg.text.clone(), msg.date);
                self.history.merge(chat, vec![msg]);
                self.chats.bump(chat, &text, date, 0);
            }
            Ev::SendFailed { chat, local } => self.history.remove(chat, local),
            Ev::Error { text, login } => {
                self.error = text;
                self.error_age = 0.0;
                if login && self.screen == Screen::Main {
                    self.step(Screen::Phone);
                }
            }
            Ev::Offline(o) => self.offline = o,
            Ev::Avatar { chat, bytes } => {
                let pic = pics::avatar_photo(&bytes, 128).map(Arc::new);
                self.avatars.insert(chat, pic);
            }
            Ev::Thumb { chat, msg, bytes } => {
                let sticker = self.history.get(chat).iter().any(|m| m.id == msg && m.media.as_ref().is_some_and(|x| x.kind == model::MediaKind::Sticker));
                let pic = pics::media_tile(&bytes, 640, 16.0, sticker).map(Arc::new);
                self.thumbs.insert((chat, msg), pic);
                self.cache = None;
            }
            Ev::Folders(list) => {
                self.folders = list;
                self.folder = self.folder.min(self.folders.len());
            }
        }
    }

    /// A profile photo, or the initials on a colour squircle until it arrives (asked for once). Both carry the lit rim.
    pub fn avatar(&mut self, ui: &mut Ui<'_>, cx: f32, cy: f32, d: f32, id: i64, name: &str, alpha: f32) {
        let r = [cx - d / 2.0, cy - d / 2.0, d, d];
        if !self.avatars.contains_key(&id) && self.avatar_asked.insert(id) {
            self.send_cmd(Cmd::Avatar(id));
        }
        if let Some(Some(pic)) = self.avatars.get(&id) {
            let pic = Arc::clone(pic);
            ui.picture(r, &pic, [0.0, 0.0, pic.w as f32, pic.h as f32], alpha);
            return;
        }
        let pic = Arc::clone(self.plain_avatars.entry(id).or_insert_with(|| Arc::new(pics::avatar_plain(model::avatar_color(id), 96))));
        ui.picture(r, &pic, [0.0, 0.0, pic.w as f32, pic.h as f32], alpha);
        let size = (d * 0.38).max(9.0);
        ui.text_raw(cx, cy + size * 0.36, &model::initials(name), size, true, [1.0; 3], alpha, chebrium::draw::Align::Center);
    }

    /// The picture of a media message, asked for once.
    pub fn thumb(&mut self, chat: i64, msg: i32) -> Option<Arc<chebrium::picture::Pic>> {
        if !self.thumbs.contains_key(&(chat, msg)) && self.thumb_asked.insert((chat, msg)) {
            self.send_cmd(Cmd::Thumb(chat, msg));
        }
        self.thumbs.get(&(chat, msg)).cloned().flatten()
    }

    fn step(&mut self, s: Screen) {
        if self.screen != s {
            self.screen = s;
            self.login_pop.x = 0.0;
            self.login_pop.target = 1.0;
            self.focus_login = true;
        }
    }

    /// Open a conversation: ask for its history the first time, clear the badge.
    pub fn select(&mut self, id: i64) {
        if self.selected == Some(id) {
            return;
        }
        self.selected = Some(id);
        self.thread_scroll = 0.0;
        self.cache = None;
        self.focus_composer = true;
        self.pop.x = 0.0;
        self.pop.target = 1.0;
        if self.opened.insert(id) {
            self.send_cmd(Cmd::Open(id));
        }
        if self.chats.get(id).is_some_and(|c| c.unread > 0) {
            self.chats.clear_unread(id);
            self.send_cmd(Cmd::MarkRead(id));
        }
    }

    /// Send the text of the composer to the open chat. The bubble appears at once, marked pending.
    pub fn send_draft(&mut self) {
        let text = self.draft.trim().to_string();
        let Some(chat) = self.selected else { return };
        if text.is_empty() {
            return;
        }
        let local = self.next_local;
        self.next_local -= 1;
        let msg = Message { id: local, out: true, text: text.clone(), date: now(), sender: String::new(), sender_id: 0, pending: true, ..Default::default() };
        self.history.merge(chat, vec![msg]);
        self.chats.bump(chat, &text, now(), 0);
        self.thread_scroll = 0.0;
        self.draft.clear();
        self.send_cmd(Cmd::Send(chat, text, local));
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl App for Legramium {
    fn start(&mut self, waker: Waker) {
        self.inbox.connect(waker);
    }

    fn tick(&mut self, host: &mut Host) {
        let evs = self.inbox.drain();
        if !evs.is_empty() {
            host.redraw = true;
        }
        for e in evs {
            self.apply(e);
        }
        self.now = now();
    }

    fn raw_key(&mut self, event: &KeyEvent, _mods: &Modifiers, _serial: u32, _host: &mut Host) -> bool {
        if matches!(event.keysym, Keysym::Return | Keysym::KP_Enter) {
            self.enter = true;
        }
        false
    }

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        host.redraw = true;
        match key {
            Key::Char('q') | Key::Char('w') if mods.ctrl => host.quit = true,
            Key::Esc if self.screen == Screen::Main => self.selected = None,
            Key::Up | Key::Down if self.screen == Screen::Main && mods.alt => {
                let step: isize = if key == Key::Down { 1 } else { -1 };
                let cur = self.selected.and_then(|id| self.chats.index(id)).map_or(-1, |i| i as isize);
                let next = (cur + step).clamp(0, self.chats.list.len() as isize - 1);
                if let Some(c) = self.chats.list.get(next as usize) {
                    let id = c.id;
                    self.select(id);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        chrome::resize_borders(ui, host, size);
        let dt = ui.dt();
        self.pop.update(dt);
        self.login_pop.update(dt);
        host.redraw |= !self.pop.at_rest() || !self.login_pop.at_rest();
        if !self.error.is_empty() {
            self.error_age += dt;
            host.redraw = true;
            if self.error_age > 8.0 && self.screen == Screen::Main {
                self.error.clear();
            }
        }
        match self.screen {
            Screen::Main => self.draw_main(ui, size, host),
            _ => self.draw_login(ui, size, host),
        }
        self.enter = false;
        if self.screen == Screen::Main {
            host.title = Some("Memrium Legramium".into());
        }
    }
}

fn main() {
    let creds = config::load();
    app::run(Config::new("Memrium Legramium", "memrium-legramium").size(1040, 700).min_size(720, 460).decorations(Decorations::Client), Legramium::new(creds));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Chat, Message};
    use chebrium::canvas::Canvas;
    use chebrium::soft::{Gfx, SoftDraw};
    use chebrium::style::Style;
    use chebrium::ui::State;

    const W: usize = 1040;
    const H: usize = 700;
    const T0: i64 = 1_700_000_000;

    /// The app drawn without a window (the `Rig` pattern of DEVELOPING.md section 8) with a fake data source:
    /// events are fed through `apply`, nothing touches the network.
    struct Rig {
        app: Legramium,
        state: State,
        gfx: Gfx,
        host: Host,
        dark: bool,
        buf: Vec<u8>,
    }

    impl Rig {
        fn new(dark: bool) -> Rig {
            let (out, inbox) = app::channel();
            let mut app = Legramium::blank(out, inbox);
            app.login_pop.target = 1.0;
            app.now = T0 + 7200;
            app.screen = Screen::Main;
            app.me = "Mykhailo D.".into();
            Rig { app, state: State::default(), gfx: Gfx::new(), host: Host::default(), dark, buf: Vec::new() }
        }

        fn frame(&mut self) {
            let mut buf = vec![0u8; W * H * 4];
            // stand-in for the desktop wallpaper behind the glass (premultiplied BGRA, opaque)
            for (i, px) in buf.chunks_exact_mut(4).enumerate() {
                let (x, y) = ((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
                let (r, g, b) = if self.dark { (0.10 + 0.10 * x, 0.12 + 0.08 * y, 0.22 + 0.12 * (1.0 - x)) } else { (0.62 + 0.25 * x, 0.74 + 0.1 * y, 0.95 - 0.1 * x) };
                px.copy_from_slice(&[(b * 255.0) as u8, (g * 255.0) as u8, (r * 255.0) as u8, 255]);
            }
            let mut canvas = Canvas::new(&mut buf, W, H);
            let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx);
            let dt = self.state.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(self.dark, [0.23, 0.55, 1.0]), dt);
            self.app.draw(&mut ui, [W as f32, H as f32], &mut self.host);
            let seen = ui.edit_seen;
            self.state.end_frame(seen);
            self.buf = buf;
        }

        /// Let the springs settle.
        fn settle(&mut self) {
            for _ in 0..70 {
                std::thread::sleep(std::time::Duration::from_millis(16));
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

        fn shot(&self, name: &str) {
            let Ok(dir) = std::env::var("LEGRAMIUM_SHOT") else { return };
            let mut rgba = self.buf.clone();
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            image::save_buffer(format!("{dir}/{name}.png"), &rgba, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
        }
    }

    fn chat(id: i64, title: &str, last: &str, ago: i64, unread: u32, group: bool) -> Chat {
        Chat { id, title: title.into(), last: last.into(), date: T0 + 7200 - ago, unread, pinned: id == 1, group, muted: id == 5, ..Default::default() }
    }

    fn msg(id: i32, out: bool, who: (&str, i64), at: i64, text: &str) -> Message {
        Message { id, out, text: text.into(), date: T0 + at, sender: who.0.into(), sender_id: who.1, pending: false, ..Default::default() }
    }

    fn fill(rig: &mut Rig) {
        rig.app.apply(Ev::Chats(vec![
            chat(1, "Saved Messages", "Remember to renew the domain", 3600 * 20, 0, false),
            chat(2, "Ada Lovelace", "Sounds good, see you tomorrow!", 300, 2, false),
            chat(3, "Rust Ukraine", "Taras: has anyone tried the new edition?", 1200, 14, true),
            chat(4, "Іван Франко", "Привіт! Коли будуть результати?", 7000, 0, false),
            chat(5, "Release bot", "Build #482 passed", 90_000, 120, true),
            chat(6, "Grace Hopper", "The compiler is done", 200_000, 0, false),
            chat(7, "Family", "Mom: dinner at 7", 400_000, 1, true),
            chat(8, "Linus T.", "ok", 900_000, 0, false),
        ]));
        let ada = ("Ada Lovelace", 2);
        let me = ("", 0);
        rig.app.apply(Ev::History {
            chat: 2,
            msgs: vec![
                msg(1, false, ada, -86_400 * 2, "Hi! Did you get a chance to look at the notes from the engine?"),
                msg(2, true, me, -86_400 * 2 + 60, "Yes, reading them now."),
                msg(3, false, ada, -3600 * 5, "The part about loops is the interesting one. I think we can compute Bernoulli numbers with it, and the whole thing fits on a handful of cards."),
                msg(4, false, ada, -3600 * 5 + 20, "Also lunch?"),
                msg(5, true, me, -3600 * 4, "Lunch sounds great. Where?"),
                msg(6, true, me, -3600 * 4 + 30, "I can do 13:00, the place near the bridge."),
                msg(7, false, ada, -600, "Sounds good, see you tomorrow!"),
                msg(8, false, ada, -300, "Sounds good, see you tomorrow!"),
            ],
            older: false,
        });
        let (taras, olena) = (("Taras", 31), ("Olena", 47));
        rig.app.apply(Ev::History {
            chat: 3,
            msgs: vec![
                msg(1, false, taras, -3000, "Morning everyone. 2024 edition is out"),
                msg(2, false, olena, -2900, "Finally! Let-else everywhere"),
                msg(3, false, olena, -2880, "Also the new async closures"),
                msg(4, true, me, -2000, "Updating the workspace tonight."),
                msg(5, false, taras, -1200, "has anyone tried the new edition?"),
            ],
            older: false,
        });
    }

    #[test]
    fn chat_list_and_conversation_in_light_and_dark() {
        for (dark, name) in [(false, "light"), (true, "dark")] {
            let mut rig = Rig::new(dark);
            fill(&mut rig);
            rig.frame();
            rig.app.select(2);
            rig.settle();
            rig.shot(&format!("{name}-dm"));
            // the group conversation (sender names, avatars at the bottom of a run)
            rig.app.select(3);
            rig.settle();
            rig.shot(&format!("{name}-group"));
            assert_eq!(rig.app.chats.get(3).unwrap().unread, 0, "opening clears the badge");
        }
    }

    #[test]
    fn typing_and_enter_sends_a_pending_bubble() {
        let mut rig = Rig::new(false);
        fill(&mut rig);
        rig.frame();
        rig.app.select(2);
        rig.settle();
        let before = rig.app.history.get(2).len();
        // the composer is focused by selecting the chat; type and press Enter
        rig.state.insert_text("hello there");
        rig.frame();
        let ev = KeyEvent { time: 0, raw_code: 0, keysym: Keysym::Return, utf8: None };
        rig.app.raw_key(&ev, &Modifiers::default(), 0, &mut rig.host);
        rig.state.key(Key::Enter, KeyMods::default());
        rig.frame();
        let h = rig.app.history.get(2);
        assert_eq!(h.len(), before + 1);
        let last = h.last().unwrap();
        assert!(last.pending && last.out && last.text == "hello there");
        assert_eq!(rig.app.chats.list[0].id, 1, "pinned chat stays first");
        assert_eq!(rig.app.chats.get(2).unwrap().last, "hello there");
        assert!(rig.app.draft.is_empty());
        // the server confirms it: the pending copy is replaced
        let local = last.id;
        rig.app.apply(Ev::Sent { chat: 2, msg: msg(9, true, ("", 0), 7200, "hello there"), local });
        assert!(rig.app.history.get(2).iter().all(|m| !m.pending));
        assert_eq!(rig.app.history.get(2).len(), before + 1);
    }

    #[test]
    fn incoming_message_updates_badge_and_preview() {
        let mut rig = Rig::new(false);
        fill(&mut rig);
        rig.frame();
        rig.app.select(2);
        rig.settle();
        // a message in another chat: badge up, chat moves to the top (below the pinned one)
        rig.app.apply(Ev::Incoming { chat: 4, msg: msg(50, false, ("Іван Франко", 4), 7200, "Нове повідомлення") });
        assert_eq!(rig.app.chats.get(4).unwrap().unread, 1);
        assert_eq!(rig.app.chats.get(4).unwrap().last, "Нове повідомлення");
        assert_eq!(rig.app.chats.list[1].id, 4);
        // a message in the open chat does not raise the badge
        rig.app.apply(Ev::Incoming { chat: 2, msg: msg(51, false, ("Ada Lovelace", 2), 7201, "ping") });
        assert_eq!(rig.app.chats.get(2).unwrap().unread, 0);
        assert_eq!(rig.app.history.get(2).last().unwrap().text, "ping");
        rig.settle();
    }

    #[test]
    fn login_screens_draw() {
        for (screen, name) in [(Screen::Setup, "setup"), (Screen::Phone, "phone"), (Screen::Code, "code"), (Screen::Password, "password")] {
            let mut rig = Rig::new(false);
            rig.app.screen = screen;
            rig.app.hint = "first pet".into();
            rig.app.error = if screen == Screen::Code { "That code is not right. Try again.".into() } else { String::new() };
            rig.settle();
            rig.shot(&format!("login-{name}"));
        }
    }
}
