//! Memrium Chess: against the computer (easy, normal, hard; white or black) or two players at one screen. Click a
//! piece and then its square, or drag it. All the rules: castling, en passant, promotion (a choice of piece), check,
//! mate, stalemate, the fifty-move rule, threefold repetition, too little material. The computer thinks on a thread
//! of its own. Ctrl+Z takes back a move (against the computer, the pair), Ctrl+N starts a new game, F flips the board.

#[path = "../../games_ui.rs"]
mod games_ui;
mod engine;

use chebrium::app::{self, App, Config, Decorations, Host, Waker};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::i18n::tr;
use chebrium::input::{Key, KeyMods};
use chebrium::ui::{Cursor, Ui};
use chebrium::widgets;
use engine::{file, rank, Kind, Move, Outcome, Piece, Pos, Search};
use games_ui::{key, Pics, BAR_H};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const LIGHT: [f32; 3] = [0.91, 0.93, 0.97];
const DARK: [f32; 3] = [0.49, 0.59, 0.78];
const LAST: [f32; 3] = [1.0, 0.84, 0.30];
const CHECK: [f32; 3] = [1.0, 0.25, 0.25];

/// The picture of a piece (viewBox 100).
fn piece_svg(p: Piece) -> String {
    let (fill, stroke) = if p.white { ("#FBFAF6", "#2C2C32") } else { ("#33333B", "#0C0C0E") };
    let base = "<rect x=\"24\" y=\"79\" width=\"52\" height=\"12\" rx=\"4\"/>";
    let body = match p.kind {
        Kind::Pawn => format!("<path d=\"M42 50Q41 68 31 79H69Q59 68 58 50Z\"/><path d=\"M37 42H63L59 51H41Z\"/><circle cx=\"50\" cy=\"28\" r=\"13\"/>{base}"),
        Kind::Rook => format!("<path d=\"M33 79L36 46H64L67 79Z\"/><rect x=\"28\" y=\"38\" width=\"44\" height=\"9\" rx=\"2\"/><path d=\"M28 38V17H37V25H45V17H55V25H63V17H72V38Z\"/>{base}"),
        Kind::Bishop => format!(
            "<path d=\"M37 79Q41 64 44 57H56Q59 64 63 79Z\"/><path d=\"M50 15C63 26 66 40 57 51H43C34 40 37 26 50 15Z\"/><rect x=\"37\" y=\"51\" width=\"26\" height=\"7\" rx=\"3\"/><circle cx=\"50\" cy=\"11\" r=\"5\"/><path d=\"M55 27L47 37\" fill=\"none\"/>{base}"
        ),
        Kind::Knight => format!(
            "<g transform=\"scale(0.1953)\" stroke-width=\"16\"><path d=\"M178 350C176 300 212 278 226 248L150 268C120 274 98 252 110 228L190 140L204 92L238 124C324 116 380 190 362 262C354 300 336 318 336 350Z\"/></g><circle cx=\"45\" cy=\"34\" r=\"2.6\" fill=\"{stroke}\" stroke=\"none\"/>{base}"
        ),
        Kind::Queen => format!(
            "<path d=\"M34 79L37 62H63L66 79Z\"/><path d=\"M25 30L36 62H64L75 30L61 46L50 23L39 46Z\"/><circle cx=\"25\" cy=\"27\" r=\"5\"/><circle cx=\"50\" cy=\"18\" r=\"5\"/><circle cx=\"75\" cy=\"27\" r=\"5\"/>{base}"
        ),
        Kind::King => format!("<path d=\"M34 79L37 60H63L66 79Z\"/><path d=\"M30 38Q50 24 70 38L63 60H37Z\"/><path d=\"M46 5H54V12H61V20H54V29H46V20H39V12H46Z\"/>{base}"),
    };
    games_ui::svg100(&format!("<g fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"3\" stroke-linejoin=\"round\">{body}</g>"))
}

/// What the computer is asked: the game it answers (so a stale answer after an undo is dropped) and the move.
type Answer = (u64, Option<Move>);

struct Played {
    /// the position before the move
    before: Pos,
    mv: Move,
    san: String,
}

struct Chess {
    pos: Pos,
    history: Vec<Played>,
    /// 0 against the computer, 1 two players
    mode: usize,
    level: usize,
    /// the person plays white (against the computer)
    human_white: bool,
    /// turned round by hand, on top of the side the person plays
    flipped: bool,
    selected: Option<usize>,
    /// a piece held by the pointer: its square and where the press began
    drag: Option<(usize, [f32; 2])>,
    /// a pawn reached the last rank: the move waits for the choice of piece
    promo: Option<(usize, usize)>,
    /// the move being slid into place: (from, to) pairs (two for castling) and when it began
    slide: Option<(Vec<(usize, usize)>, Instant)>,
    over: Option<String>,
    thinking: bool,
    game_id: u64,
    tx: Sender<Answer>,
    rx: Receiver<Answer>,
    waker: Option<Waker>,
    pics: Pics,
    scroll: f32,
    seed: u64,
}

impl Chess {
    fn new() -> Chess {
        let (tx, rx) = channel();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
        Chess {
            pos: Pos::start(),
            history: Vec::new(),
            mode: 0,
            level: 1,
            human_white: true,
            flipped: false,
            selected: None,
            drag: None,
            promo: None,
            slide: None,
            over: None,
            thinking: false,
            game_id: 0,
            tx,
            rx,
            waker: None,
            pics: Pics::default(),
            scroll: 0.0,
            seed,
        }
    }

    fn cpu_turn(&self) -> bool {
        self.mode == 0 && self.over.is_none() && self.pos.white != self.human_white
    }

    fn new_game(&mut self) {
        self.pos = Pos::start();
        self.history.clear();
        self.reset_view();
        self.over = None;
        self.ask_cpu();
    }

    fn reset_view(&mut self) {
        self.selected = None;
        self.drag = None;
        self.promo = None;
        self.slide = None;
        self.thinking = false;
        self.game_id += 1;
    }

    /// Start the computer thinking when it is its turn.
    fn ask_cpu(&mut self) {
        if !self.cpu_turn() || self.thinking {
            return;
        }
        self.thinking = true;
        let (pos, id, tx, waker) = (self.pos.clone(), self.game_id, self.tx.clone(), self.waker.clone());
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let (depth, time, noise) = match self.level {
            0 => (2, 400, 180),
            1 => (4, 900, 25),
            _ => (6, 2500, 0),
        };
        let seed = self.seed;
        std::thread::spawn(move || {
            let started = Instant::now();
            let m = Search::best(&pos, depth, Duration::from_millis(time), noise, seed);
            // a moment to see the move coming even when the answer was instant
            let min = Duration::from_millis(350);
            if started.elapsed() < min {
                std::thread::sleep(min - started.elapsed());
            }
            let _ = tx.send((id, m));
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    fn apply(&mut self, m: Move) {
        let san = self.pos.san(m);
        let mut pairs = vec![(m.from as usize, m.to as usize)];
        if self.pos.sq[m.from as usize].is_some_and(|p| p.kind == Kind::King) && (m.from as usize).abs_diff(m.to as usize) == 2 {
            let (f, t) = (m.from as usize, m.to as usize);
            pairs.push(if t > f { (f + 3, f + 1) } else { (f - 4, f - 1) });
        }
        self.slide = Some((pairs, Instant::now()));
        let next = self.pos.play(m);
        self.history.push(Played { before: std::mem::replace(&mut self.pos, next), mv: m, san });
        self.selected = None;
        self.promo = None;
        self.scroll = f32::MAX;
        self.over = self.judge();
        self.ask_cpu();
    }

    /// How the game ended, in words, or `None` while it goes on.
    fn judge(&self) -> Option<String> {
        match self.pos.outcome() {
            Some(Outcome::Mate(w)) => return Some(tr(if w { "Checkmate. White wins" } else { "Checkmate. Black wins" }).into_owned()),
            Some(Outcome::Stalemate) => return Some(tr("Stalemate. A draw").into_owned()),
            Some(Outcome::FiftyMoves) => return Some(tr("Fifty moves without a capture. A draw").into_owned()),
            Some(Outcome::Material) => return Some(tr("Too little material. A draw").into_owned()),
            None => {}
        }
        // the same position (same side to move, same rights) for the third time
        let same = |p: &Pos| p.sq == self.pos.sq && p.white == self.pos.white && p.castle == self.pos.castle && p.ep == self.pos.ep;
        if self.history.iter().filter(|h| same(&h.before)).count() >= 2 {
            return Some(tr("Threefold repetition. A draw").into_owned());
        }
        None
    }

    fn undo(&mut self) {
        // against the computer take back to the person's own turn
        let n = if self.mode == 0 { if self.pos.white == self.human_white { 2 } else { 1 } } else { 1 };
        for _ in 0..n {
            if let Some(h) = self.history.pop() {
                self.pos = h.before;
            }
        }
        self.reset_view();
        self.over = self.judge();
        self.ask_cpu();
    }

    /// The person moves a piece from `from` to `to`, if that is legal (asking for the piece when a pawn promotes).
    fn try_move(&mut self, from: usize, to: usize) -> bool {
        let legal: Vec<Move> = self.pos.legal().into_iter().filter(|m| m.from as usize == from && m.to as usize == to).collect();
        match legal.len() {
            0 => false,
            1 => {
                self.apply(legal[0]);
                true
            }
            _ => {
                self.promo = Some((from, to));
                self.selected = None;
                true
            }
        }
    }

    fn can_touch(&self, s: usize) -> bool {
        self.over.is_none() && !self.cpu_turn() && self.promo.is_none() && self.pos.sq[s].is_some_and(|p| p.white == self.pos.white)
    }

    /// The board is drawn with black at the bottom.
    fn black_below(&self) -> bool {
        (self.mode == 0 && !self.human_white) != self.flipped
    }

    fn set_mode(&mut self, m: usize) {
        if self.mode != m {
            self.mode = m;
            self.new_game();
        }
    }

    fn set_side(&mut self, white: bool) {
        if self.human_white != white {
            self.human_white = white;
            self.new_game();
        }
    }
}

const M_NEW: u32 = 1;
const M_UNDO: u32 = 2;
const M_FLIP: u32 = 3;
const M_CPU: u32 = 4;
const M_TWO: u32 = 5;
const M_WHITE: u32 = 6;
const M_BLACK: u32 = 7;
const M_LEVEL: u32 = 10;

impl App for Chess {
    fn start(&mut self, waker: Waker) {
        self.waker = Some(waker);
        self.ask_cpu();
    }

    fn menus(&self) -> Vec<Menu> {
        let lv = ["Easy", "Normal", "Hard"];
        vec![Menu::new(
            "Game",
            vec![
                Item::new(M_NEW, "New Game").key("Ctrl+N").icon("rotate-ccw"),
                Item::new(M_UNDO, "Take Back").key("Ctrl+Z").icon("undo-2").enabled(!self.history.is_empty()),
                Item::new(M_FLIP, "Flip Board").key("F").icon("arrow-up-down"),
                Item::sep(),
                Item::new(M_CPU, "Against the Computer").checked(self.mode == 0),
                Item::new(M_TWO, "Two Players").checked(self.mode == 1),
                Item::sep(),
                Item::new(M_WHITE, "Play White").checked(self.human_white).enabled(self.mode == 0),
                Item::new(M_BLACK, "Play Black").checked(!self.human_white).enabled(self.mode == 0),
                Item::parent("Difficulty", (0..3).map(|i| Item::new(M_LEVEL + i as u32, lv[i]).checked(self.level == i)).collect()),
            ],
        )]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        match id {
            M_NEW => self.new_game(),
            M_UNDO => self.undo(),
            M_FLIP => self.flipped = !self.flipped,
            M_CPU => self.set_mode(0),
            M_TWO => self.set_mode(1),
            M_WHITE => self.set_side(true),
            M_BLACK => self.set_side(false),
            l if (M_LEVEL..M_LEVEL + 3).contains(&l) => self.level = (l - M_LEVEL) as usize,
            _ => {}
        }
        host.redraw = true;
    }

    fn tick(&mut self, host: &mut Host) {
        while let Ok((id, m)) = self.rx.try_recv() {
            if id == self.game_id && self.thinking {
                self.thinking = false;
                if let Some(m) = m {
                    self.apply(m);
                }
                host.redraw = true;
            }
        }
        if self.slide.as_ref().is_some_and(|(_, t)| t.elapsed() < Duration::from_millis(260)) {
            host.redraw = true;
        }
    }

    fn key(&mut self, k: Key, mods: KeyMods, host: &mut Host) {
        match k {
            Key::Char('z') if mods.ctrl => self.undo(),
            Key::Char('n') if mods.ctrl => self.new_game(),
            Key::Char('f' | 'F' | 'а' | 'А') if !mods.ctrl => self.flipped = !self.flipped,
            Key::Esc if self.promo.is_some() || self.selected.is_some() => {
                self.promo = None;
                self.selected = None;
            }
            Key::Esc => host.quit = true,
            _ => return,
        }
        host.redraw = true;
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        let resizing = chrome::resize_borders(ui, host, size);
        games_ui::sheet(ui, size);
        let ink = ui.ink;
        let (lp, rp) = games_ui::insets(host);
        let mut used = false;

        // ---- toolbar: title; take back, flip and a new game at the right
        used |= games_ui::header_title(ui, host, &self.menus(), "Chess", size);
        let mut x = w - rp;
        let mut act = None;
        for (glyph, label, id, ok) in [("rotate-ccw", "New Game", M_NEW, true), ("arrow-up-down", "", M_FLIP, true), ("undo-2", "", M_UNDO, !self.history.is_empty())] {
            let pw = games_ui::pill_w(ui, label, true);
            x -= pw;
            let r = [x, 10.0, pw, 32.0];
            used |= ui.hit(r);
            if games_ui::pill(ui, r, glyph, label, false, ok) && !resizing {
                act = Some(id);
            }
            x -= 8.0;
        }
        if let Some(id) = act {
            self.menu_action(id, host);
        }

        // ---- the board at the left, the panel at the right
        let pad = 18.0;
        let panel_w = 250.0;
        let top = BAR_H + 4.0;
        let side = (h - top - pad).min(w - panel_w - 3.0 * pad).max(200.0);
        let cell = side / 8.0;
        let bx = pad;
        let board = [bx, top, side, side];
        let below_black = self.black_below();
        // square -> its rectangle, and back
        let at = |s: usize| -> [f32; 4] {
            let (c, r) = if below_black { (7 - file(s), rank(s)) } else { (file(s), 7 - rank(s)) };
            [bx + c as f32 * cell, top + r as f32 * cell, cell, cell]
        };
        let under = |p: [f32; 2]| -> Option<usize> {
            let (c, r) = (((p[0] - bx) / cell).floor(), ((p[1] - top) / cell).floor());
            if !(0.0..8.0).contains(&c) || !(0.0..8.0).contains(&r) {
                return None;
            }
            let (c, r) = (c as usize, r as usize);
            Some(if below_black { r * 8 + (7 - c) } else { (7 - r) * 8 + c })
        };

        // the frame and the squares
        ui.fill([bx - 4.0, top - 4.0, side + 8.0, side + 8.0], 14.0, [0.0; 3], 0.14);
        ui.push_clip(board);
        for s in 0..64 {
            let r = at(s);
            let light = (file(s) + rank(s)) % 2 == 1;
            ui.fill(r, 0.0, if light { LIGHT } else { DARK }, 1.0);
        }
        ui.pop_clip();
        let last = self.history.last().map(|h| h.mv);
        if let Some(m) = last {
            for s in [m.from as usize, m.to as usize] {
                ui.fill(at(s), 0.0, LAST, 0.38);
            }
        }
        if let Some(s) = self.selected {
            ui.fill(at(s), 0.0, ui.accent, 0.42);
        }
        if self.pos.in_check(self.pos.white) {
            if let Some(k) = self.pos.king(self.pos.white) {
                let r = at(k);
                for (g, a) in [(0.0, 0.25), (cell * 0.12, 0.25), (cell * 0.24, 0.3)] {
                    ui.fill([r[0] + g, r[1] + g, r[2] - 2.0 * g, r[3] - 2.0 * g], (cell - 2.0 * g) / 2.0, CHECK, a);
                }
            }
        }
        // coordinates in the corners of the edge squares
        let label = |sq: usize| if (file(sq) + rank(sq)) % 2 == 1 { DARK } else { LIGHT };
        for i in 0..8 {
            // the files along the bottom row, the ranks down the left column
            let bottom = if below_black { 56 + (7 - i) } else { i };
            let r = at(bottom);
            ui.text_raw(r[0] + r[2] - 4.0, r[1] + r[3] - 4.0, &((b'a' + file(bottom) as u8) as char).to_string(), cell * 0.18, true, label(bottom), 0.95, Align::Right);
            let left = if below_black { i * 8 + 7 } else { (7 - i) * 8 };
            let r = at(left);
            ui.text_raw(r[0] + 4.0, r[1] + cell * 0.22, &(rank(left) + 1).to_string(), cell * 0.18, true, label(left), 0.95, Align::Left);
        }

        // ---- pointer: select, move by two clicks, or drag
        let mut targets: Vec<usize> = Vec::new();
        if let Some(s) = self.selected.or(self.drag.map(|d| d.0)) {
            targets = self.pos.legal().iter().filter(|m| m.from as usize == s).map(|m| m.to as usize).collect();
        }
        let hover = if resizing || self.promo.is_some() { None } else { under(ui.mouse) };
        if let Some(s) = hover {
            if self.can_touch(s) || targets.contains(&s) {
                ui.want_cursor(if self.drag.is_some() { Cursor::Grabbing } else { Cursor::Pointer });
            }
            if ui.click {
                if self.selected.is_some_and(|f| targets.contains(&s) && self.try_move(f, s)) {
                    host.redraw = true;
                } else if self.can_touch(s) {
                    self.selected = Some(s);
                    self.drag = Some((s, ui.mouse));
                } else {
                    self.selected = None;
                }
            }
        } else if ui.click && ui.hit(board) {
            self.selected = None;
        }
        if let Some((from, _)) = self.drag {
            if !ui.held {
                self.drag = None;
                if let Some(to) = under(ui.mouse) {
                    if to != from && self.try_move(from, to) {
                        host.redraw = true;
                    }
                }
            }
        }
        // the piece in hand follows the pointer once it moved a little
        let lifted = self.drag.filter(|(_, p)| (ui.mouse[0] - p[0]).abs() + (ui.mouse[1] - p[1]).abs() > 4.0).map(|d| d.0);

        // legal targets: a dot on a free square, a ring on a capture
        for &t in &targets {
            let r = at(t);
            if self.pos.sq[t].is_some() {
                let g = cell * 0.04;
                ui.fill([r[0] + g, r[1] + g, r[2] - 2.0 * g, r[3] - 2.0 * g], cell / 2.0, [0.0; 3], 0.18);
            } else {
                let d = cell * 0.30;
                ui.fill([r[0] + (cell - d) / 2.0, r[1] + (cell - d) / 2.0, d, d], d / 2.0, [0.0; 3], 0.20);
            }
        }

        // ---- the pieces, the moving one slid into place
        let slide_t = self.slide.as_ref().map(|(_, t)| (t.elapsed().as_secs_f32() / 0.22).min(1.0)).unwrap_or(1.0);
        if slide_t >= 1.0 {
            self.slide = None;
        } else {
            host.redraw = true;
        }
        let ease = 1.0 - (1.0 - slide_t).powi(3);
        let pairs: Vec<(usize, usize)> = self.slide.as_ref().map(|s| s.0.clone()).unwrap_or_default();
        for s in 0..64 {
            let Some(p) = self.pos.sq[s] else { continue };
            if lifted == Some(s) || self.promo.is_some_and(|(f, _)| f == s) {
                continue;
            }
            let mut r = at(s);
            if let Some(&(f, _)) = pairs.iter().find(|(_, t)| *t == s) {
                let a = at(f);
                r = [a[0] + (r[0] - a[0]) * ease, a[1] + (r[1] - a[1]) * ease, cell, cell];
            }
            let svg = piece_svg(p);
            self.pics.draw(ui, &svg, [r[0] + cell * 0.04, r[1] + cell * 0.04, cell * 0.92, cell * 0.92], 1.0);
        }
        if let Some(s) = lifted {
            if let Some(p) = self.pos.sq[s] {
                let d = cell * 1.08;
                let svg = piece_svg(p);
                self.pics.draw(ui, &svg, [ui.mouse[0] - d / 2.0, ui.mouse[1] - d * 0.6, d, d], 1.0);
            }
        }

        // ---- the choice of piece for a promotion, over the target's file
        if let Some((from, to)) = self.promo {
            ui.fill(board, 0.0, [0.0; 3], 0.35);
            let white = self.pos.white;
            let kinds = [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight];
            let r0 = at(to);
            // the column runs from the target towards the middle of the board
            let down = r0[1] < top + side / 2.0;
            let mut chosen = None;
            for (i, k) in kinds.iter().enumerate() {
                let y = if down { r0[1] + i as f32 * cell } else { r0[1] - i as f32 * cell };
                let r = [r0[0], y, cell, cell];
                let hov = ui.hit(r);
                let wash = ui.ease(key("promo", i as u64), if hov { 1.0 } else { 0.0 }, 22.0);
                let paper = if ui.dark { [0.16, 0.165, 0.18] } else { [1.0; 3] };
                ui.fill(r, cell / 2.0, paper, 0.96);
                ui.fill(r, cell / 2.0, ui.accent, 0.25 * wash);
                self.pics.draw(ui, &piece_svg(Piece { kind: *k, white }), [r[0] + cell * 0.08, r[1] + cell * 0.08, cell * 0.84, cell * 0.84], 1.0);
                if hov {
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        chosen = Some(*k);
                    }
                }
            }
            if let Some(k) = chosen {
                self.apply(Move { from: from as u8, to: to as u8, promo: Some(k) });
                host.redraw = true;
            } else if ui.click && !ui.hit([r0[0], if down { r0[1] } else { r0[1] - 3.0 * cell }, cell, 4.0 * cell]) {
                self.promo = None;
            }
        }

        // ---- the panel: who plays, the state of the game, the moves
        let px = bx + side + pad + 4.0;
        let pw = (w - px - pad).max(160.0);
        let mut y = top;
        let mut mode = self.mode;
        if ui.segmented([px, y, pw, 28.0], &["Computer", "Two Players"], &mut mode) {
            self.set_mode(mode);
        }
        y += 38.0;
        if self.mode == 0 {
            let mut lv = self.level;
            if ui.segmented([px, y, pw, 28.0], &["Easy", "Normal", "Hard"], &mut lv) {
                self.level = lv;
            }
            y += 38.0;
            let mut sd = usize::from(!self.human_white);
            if ui.segmented([px, y, pw, 28.0], &["Play White", "Play Black"], &mut sd) {
                self.set_side(sd == 0);
            }
            y += 38.0;
        }
        // the state: whose move, check, thinking, or the end
        let card = [px, y, pw, 64.0];
        ui.fill(card, 14.0, ink, 0.05);
        let (title, line) = match &self.over {
            Some(t) => (tr("Game over").into_owned(), t.clone()),
            None => {
                let who = tr(if self.pos.white { "White to move" } else { "Black to move" }).into_owned();
                let note = if self.thinking {
                    tr("The computer is thinking…").into_owned()
                } else if self.pos.in_check(self.pos.white) {
                    tr("Check!").into_owned()
                } else if self.mode == 0 {
                    tr("Your move").into_owned()
                } else {
                    String::new()
                };
                (who, note)
            }
        };
        // a token of the side to move
        let dot = [card[0] + 14.0, card[1] + 15.0, 14.0, 14.0];
        ui.fill(dot, 7.0, if self.pos.white { [0.98; 3] } else { [0.12; 3] }, 1.0);
        ui.fill([dot[0] - 1.0, dot[1] - 1.0, 16.0, 16.0], 8.0, ink, 0.25);
        ui.fill(dot, 7.0, if self.pos.white { [0.98; 3] } else { [0.12; 3] }, 1.0);
        ui.text_raw(card[0] + 38.0, card[1] + 27.0, &title, 14.0, true, ink, 0.9, Align::Left);
        if self.thinking {
            // three dots breathing while the computer thinks
            let phase = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0) % 900) as f32 / 900.0;
            for i in 0..3 {
                let a = 0.25 + 0.6 * (((phase - i as f32 / 3.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5);
                ui.fill([card[0] + card[2] - 44.0 + i as f32 * 11.0, card[1] + 20.0, 7.0, 7.0], 3.5, ui.accent, a);
            }
            host.redraw = true;
        }
        let red = self.over.is_none() && self.pos.in_check(self.pos.white);
        let shown = widgets::fit(ui, &line, 12.5, false, card[2] - 28.0);
        ui.text_raw(card[0] + 14.0, card[1] + 50.0, &shown, 12.5, red, if red { CHECK } else { ink }, if red { 1.0 } else { 0.6 }, Align::Left);
        y += 64.0 + 12.0;

        // the pieces each side has taken, and who is ahead
        let worth = |white: bool| -> i32 { self.pos.sq.iter().flatten().filter(|p| p.white == white).map(|p| p.kind.value()).sum() };
        let lead = (worth(true) - worth(false)) / 100;
        for white in [false, true] {
            // the pieces of `white` that are gone (taken by the other side)
            let start = Pos::start();
            let mut gone: Vec<Kind> = Vec::new();
            for k in [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight, Kind::Pawn] {
                let had = start.sq.iter().flatten().filter(|p| p.white == white && p.kind == k).count();
                let has = self.pos.sq.iter().flatten().filter(|p| p.white == white && p.kind == k).count();
                for _ in has..had {
                    gone.push(k);
                }
            }
            let sz = 20.0;
            let mut gx = px + 4.0;
            // a pale strip under them, so that black pieces show on a dark panel too
            if !gone.is_empty() {
                let wide = sz * 0.62 * (gone.len() - 1) as f32 + sz + 8.0;
                ui.fill([px, y - 2.0, wide, sz + 4.0], (sz + 4.0) / 2.0, if white { [0.30, 0.32, 0.38] } else { [0.93, 0.94, 0.97] }, 0.9);
            }
            for k in gone {
                self.pics.draw(ui, &piece_svg(Piece { kind: k, white }), [gx, y, sz, sz], 0.9);
                gx += sz * 0.62;
            }
            let ahead = if white { -lead } else { lead };
            if ahead > 0 {
                ui.text_raw(gx + sz * 0.62 + 8.0, y + 15.0, &format!("+{ahead}"), 12.0, true, ink, 0.6, Align::Left);
            }
            y += sz + 4.0;
        }
        y += 8.0;

        // the moves, two to a row
        ui.text(px + 4.0, y + 12.0, "Moves", 11.0, true, ink, 0.5, Align::Left);
        y += 20.0;
        let list = [px, y, pw, (h - pad - y).max(40.0)];
        ui.fill(list, 14.0, ink, 0.04);
        let row_h = 24.0;
        let rows = self.history.len().div_ceil(2);
        let content = rows as f32 * row_h + 12.0;
        let s = widgets::scroll_area(ui, list, content, &mut self.scroll);
        for i in s.rows(row_h, rows) {
            let ry = s.y(6.0 + i as f32 * row_h);
            if i % 2 == 1 {
                ui.fill([list[0] + 6.0, ry, list[2] - 12.0, row_h], 8.0, ink, 0.035);
            }
            ui.text_raw(list[0] + 34.0, ry + 16.5, &format!("{}.", i + 1), 12.5, false, ink, 0.45, Align::Right);
            for k in 0..2 {
                if let Some(p) = self.history.get(i * 2 + k) {
                    let lastone = i * 2 + k + 1 == self.history.len();
                    ui.text_raw(list[0] + 46.0 + k as f32 * (list[2] - 56.0) / 2.0, ry + 16.5, &p.san, 12.5, lastone, ink, if lastone { 0.95 } else { 0.8 }, Align::Left);
                }
            }
        }
        s.end(ui);

        chrome::integrated(ui, host, size, BAR_H, used);
    }
}

fn main() {
    let mut chess = Chess::new();
    // GAME_DEMO=1 opens on a game a few moves in, with a piece picked up (for screenshots)
    if std::env::var_os("GAME_DEMO").is_some() {
        chess.mode = 1;
        for san in ["e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6", "Ng5", "d5", "exd5", "Nxd5", "Nxf7"] {
            if let Some(m) = chess.pos.legal().into_iter().find(|m| chess.pos.san(*m).trim_end_matches(['+', '#']) == san) {
                chess.apply(m);
            }
        }
        chess.slide = None;
        chess.selected = Some(59);
    }
    app::run(Config::new("Memrium Chess", "memrium-chess").size(900, 680).min_size(660, 520).decorations(Decorations::Client), chess);
}
