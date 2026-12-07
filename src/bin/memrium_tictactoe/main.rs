//! Memrium Tic-Tac-Toe: against the computer (easy, normal or unbeatable) or two players at one screen. Click a cell or
//! press 1-9 (laid out like a phone's keys), N starts a new game. Who begins changes every game.

#[path = "../../games_ui.rs"]
mod games_ui;

use chebrium::app::{self, App, Config, Decorations, Host};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::input::{Key, KeyMods};
use chebrium::ui::{Cursor, Ui};
use games_ui::{key, Pics, BAR_H};
use std::time::Instant;

const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];

/// A cell: 0 empty, 1 X, 2 O.
type Board = [u8; 9];

fn winner(b: &Board) -> Option<(u8, [usize; 3])> {
    LINES.iter().find(|l| b[l[0]] != 0 && b[l[0]] == b[l[1]] && b[l[1]] == b[l[2]]).map(|l| (b[l[0]], *l))
}

fn full(b: &Board) -> bool {
    b.iter().all(|c| *c != 0)
}

/// The score of the board for `me` with `turn` to move: +10 a win (sooner is better), -10 a loss, 0 a draw.
fn minimax(b: &mut Board, me: u8, turn: u8, depth: i32) -> i32 {
    if let Some((w, _)) = winner(b) {
        return if w == me { 10 - depth } else { depth - 10 };
    }
    if full(b) {
        return 0;
    }
    let mut best = if turn == me { i32::MIN } else { i32::MAX };
    for i in 0..9 {
        if b[i] == 0 {
            b[i] = turn;
            let s = minimax(b, me, 3 - turn, depth + 1);
            b[i] = 0;
            best = if turn == me { best.max(s) } else { best.min(s) };
        }
    }
    best
}

/// The computer's cell for `me`. Level 0 plays at random but takes a win and blocks a loss it sees; level 1 plays
/// perfectly two times out of three; level 2 never loses.
fn computer_move(b: &Board, me: u8, level: usize, rng: &mut u64) -> Option<usize> {
    let free: Vec<usize> = (0..9).filter(|i| b[*i] == 0).collect();
    if free.is_empty() {
        return None;
    }
    let mut roll = || {
        *rng ^= *rng << 13;
        *rng ^= *rng >> 7;
        *rng ^= *rng << 17;
        *rng
    };
    let perfect = match level {
        0 => false,
        1 => roll() % 3 != 0,
        _ => true,
    };
    if !perfect {
        // a win now, else a block, else anything
        for who in [me, 3 - me] {
            for &i in &free {
                let mut t = *b;
                t[i] = who;
                if winner(&t).is_some() {
                    return Some(i);
                }
            }
        }
        return Some(free[(roll() % free.len() as u64) as usize]);
    }
    let mut work = *b;
    let mut best = (i32::MIN, Vec::new());
    for &i in &free {
        work[i] = me;
        let s = minimax(&mut work, me, 3 - me, 1);
        work[i] = 0;
        if s > best.0 {
            best = (s, vec![i]);
        } else if s == best.0 {
            best.1.push(i);
        }
    }
    // among equal cells pick at random, so that the games differ
    let pick = (roll() % best.1.len() as u64) as usize;
    Some(best.1[pick])
}

const X_COL: [f32; 3] = [1.0, 0.33, 0.42];
const O_COL: [f32; 3] = [0.13, 0.62, 0.96];

/// An X as one rounded polygon (a plus turned by 45 degrees).
fn x_svg(c: [f32; 3]) -> String {
    let (l, t) = (40.0f32, 11.0f32);
    let p = [(t, l), (t, t), (l, t), (l, -t), (t, -t), (t, -l), (-t, -l), (-t, -t), (-l, -t), (-l, t), (-t, t), (-t, l)];
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let pts: Vec<String> = p.iter().map(|(x, y)| format!("{:.1},{:.1}", 50.0 + (x - y) * s, 50.0 + (x + y) * s)).collect();
    let hex = hex(c);
    games_ui::svg100(&format!("<polygon points=\"{}\" fill=\"{hex}\" stroke=\"{hex}\" stroke-width=\"8\" stroke-linejoin=\"round\"/>", pts.join(" ")))
}

fn o_svg(c: [f32; 3]) -> String {
    games_ui::svg100(&format!("<circle cx=\"50\" cy=\"50\" r=\"33\" fill=\"none\" stroke=\"{}\" stroke-width=\"17\"/>", hex(c)))
}

fn hex(c: [f32; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", (c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
}

#[derive(Clone, Copy, PartialEq)]
enum Over {
    Win(u8, [usize; 3]),
    Draw,
}

struct Game {
    board: Board,
    turn: u8,
    /// who began this game (the other begins the next)
    first: u8,
    /// 0 against the computer, 1 two players
    mode: usize,
    level: usize,
    /// the computer's mark, when it plays
    cpu: u8,
    /// wins of X, of O, draws
    score: [u32; 3],
    over: Option<Over>,
    /// when the computer may move (a short pause looks like thought)
    cpu_at: Option<Instant>,
    /// cells just played, to pop in on the next frame
    fresh: [bool; 9],
    rng: u64,
    pics: Pics,
}

impl Game {
    fn new() -> Game {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
        let mut g = Game { board: [0; 9], turn: 1, first: 2, mode: 0, level: 1, cpu: 2, score: [0; 3], over: None, cpu_at: None, fresh: [false; 9], rng: seed, pics: Pics::default() };
        g.new_round();
        g
    }

    /// A new game: the other side begins; the person keeps X against the computer.
    fn new_round(&mut self) {
        self.board = [0; 9];
        self.first = 3 - self.first;
        self.turn = self.first;
        self.over = None;
        self.cpu = 2;
        self.schedule();
    }

    fn cpu_plays(&self) -> bool {
        self.mode == 0 && self.over.is_none() && self.turn == self.cpu
    }

    fn schedule(&mut self) {
        self.cpu_at = self.cpu_plays().then(|| Instant::now() + std::time::Duration::from_millis(420));
    }

    fn play(&mut self, i: usize) {
        if self.over.is_some() || self.board[i] != 0 {
            return;
        }
        self.board[i] = self.turn;
        self.fresh[i] = true;
        if let Some((w, line)) = winner(&self.board) {
            self.over = Some(Over::Win(w, line));
            self.score[w as usize - 1] += 1;
        } else if full(&self.board) {
            self.over = Some(Over::Draw);
            self.score[2] += 1;
        } else {
            self.turn = 3 - self.turn;
        }
        self.schedule();
    }

    /// A press by the person: ignored while it is the computer's turn.
    fn press(&mut self, i: usize) {
        if !self.cpu_plays() {
            self.play(i);
        }
    }

    fn set_mode(&mut self, m: usize) {
        if m != self.mode {
            self.mode = m;
            self.score = [0; 3];
            self.first = 2;
            self.new_round();
        }
    }

    fn name(&self, mark: u8) -> &'static str {
        match (self.mode, mark == self.cpu) {
            (0, true) => "Computer",
            (0, false) => "You",
            _ if mark == 1 => "Player X",
            _ => "Player O",
        }
    }
}

const M_NEW: u32 = 1;
const M_CPU: u32 = 2;
const M_TWO: u32 = 3;
const M_LEVEL: u32 = 10;

impl App for Game {
    fn menus(&self) -> Vec<Menu> {
        let lv = ["Easy", "Normal", "Hard"];
        vec![Menu::new(
            "Game",
            vec![
                Item::new(M_NEW, "New Game").key("Ctrl+N"),
                Item::sep(),
                Item::new(M_CPU, "Against the Computer").checked(self.mode == 0),
                Item::new(M_TWO, "Two Players").checked(self.mode == 1),
                Item::sep(),
                Item::parent("Difficulty", (0..3).map(|i| Item::new(M_LEVEL + i as u32, lv[i]).checked(self.level == i)).collect()),
            ],
        )]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        match id {
            M_NEW => self.new_round(),
            M_CPU => self.set_mode(0),
            M_TWO => self.set_mode(1),
            l if (M_LEVEL..M_LEVEL + 3).contains(&l) => self.level = (l - M_LEVEL) as usize,
            _ => {}
        }
        host.redraw = true;
    }

    fn tick(&mut self, host: &mut Host) {
        if let Some(at) = self.cpu_at {
            if Instant::now() >= at {
                self.cpu_at = None;
                if let Some(i) = computer_move(&self.board, self.cpu, self.level, &mut self.rng) {
                    self.play(i);
                }
            }
            host.redraw = true;
        }
    }

    fn key(&mut self, k: Key, mods: KeyMods, host: &mut Host) {
        match k {
            Key::Char(c @ '1'..='9') => {
                // a phone's layout: 1 is the top left
                self.press(c as usize - '1' as usize);
            }
            Key::Char('n' | 'N' | 'т' | 'Т') => self.new_round(),
            Key::Enter if self.over.is_some() => self.new_round(),
            Key::Esc if !mods.ctrl => host.quit = true,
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

        // ---- toolbar: the title, and a new game at the right
        used |= games_ui::header_title(ui, host, &self.menus(), "Tic-Tac-Toe", size);
        let nw = games_ui::pill_w(ui, "New Game", true);
        let nr = [w - rp - nw, 10.0, nw, 32.0];
        used |= ui.hit(nr);
        if games_ui::pill(ui, nr, "rotate-ccw", "New Game", false, true) && !resizing {
            self.new_round();
        }

        // ---- who plays, how well
        let pad = 18.0;
        let mut y = BAR_H + 6.0;
        let seg_w = (w - 2.0 * pad).min(420.0);
        let mut mode = self.mode;
        if ui.segmented([(w - seg_w) / 2.0, y, seg_w, 28.0], &["Computer", "Two Players"], &mut mode) {
            self.set_mode(mode);
        }
        y += 38.0;
        if self.mode == 0 {
            let mut lv = self.level;
            if ui.segmented([(w - seg_w) / 2.0, y, seg_w, 28.0], &["Easy", "Normal", "Hard"], &mut lv) {
                self.level = lv;
            }
            y += 38.0;
        }

        // ---- the score: X, draws, O; the side to move is lit
        let cw = (seg_w - 16.0) / 3.0;
        let x0 = (w - seg_w) / 2.0;
        let lit_x = ui.ease(key("lit", 1), if self.over.is_none() && self.turn == 1 { 1.0 } else { 0.0 }, 12.0);
        let lit_o = ui.ease(key("lit", 2), if self.over.is_none() && self.turn == 2 { 1.0 } else { 0.0 }, 12.0);
        games_ui::chip(ui, [x0, y, cw, 64.0], &format!("{} · X", chebrium::i18n::tr(self.name(1))), &self.score[0].to_string(), Some(X_COL), lit_x);
        games_ui::chip(ui, [x0 + cw + 8.0, y, cw, 64.0], "Draws", &self.score[2].to_string(), None, 0.0);
        games_ui::chip(ui, [x0 + 2.0 * (cw + 8.0), y, cw, 64.0], &format!("{} · O", chebrium::i18n::tr(self.name(2))), &self.score[1].to_string(), Some(O_COL), lit_o);
        y += 64.0 + 16.0;

        // ---- the board
        let status_h = 34.0;
        let side = (w - 2.0 * pad).min(h - y - status_h - pad).max(120.0);
        let bx = (w - side) / 2.0;
        let board = [bx, y, side, side];
        let gap = (side * 0.03).max(6.0);
        let cell = (side - 2.0 * gap) / 3.0;
        let rect = |i: usize| [bx + (i % 3) as f32 * (cell + gap), y + (i / 3) as f32 * (cell + gap), cell, cell];
        let line = match self.over {
            Some(Over::Win(_, l)) => Some(l),
            _ => None,
        };
        let can_press = self.over.is_none() && !self.cpu_plays() && !resizing;
        let mut pressed = None;
        for i in 0..9 {
            let r = rect(i);
            let empty = self.board[i] == 0;
            let hov = can_press && empty && ui.hit(r);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    pressed = Some(i);
                }
            }
            let wash = ui.ease(key("hover", i as u64), if hov { 1.0 } else { 0.0 }, 22.0);
            let won = line.is_some_and(|l| l.contains(&i));
            let glow = ui.ease(key("won", i as u64), if won { 1.0 } else { 0.0 }, 8.0);
            ui.fill(r, cell * 0.16, ink, 0.055 + 0.05 * wash);
            if glow > 0.01 {
                let c = if self.board[i] == 1 { X_COL } else { O_COL };
                ui.fill(r, cell * 0.16, c, 0.20 * glow);
            }
            // a faint preview of the mark under the pointer
            if wash > 0.01 && empty {
                let svg = if self.turn == 1 { x_svg(X_COL) } else { o_svg(O_COL) };
                let s = cell * 0.56;
                self.pics.draw(ui, &svg, [r[0] + (cell - s) / 2.0, r[1] + (cell - s) / 2.0, s, s], 0.18 * wash);
            }
            if !empty {
                let k = key("pop", i as u64);
                if self.fresh[i] {
                    ui.snap(k, 0.0);
                    self.fresh[i] = false;
                }
                let t = ui.ease(k, 1.0, 9.0);
                // a little overshoot as the mark lands
                let s = cell * 0.62 * (0.55 + 0.45 * t + 0.08 * (t * std::f32::consts::PI).sin());
                let dim = if line.is_some() && !won { 0.35 } else { 1.0 };
                let svg = if self.board[i] == 1 { x_svg(X_COL) } else { o_svg(O_COL) };
                self.pics.draw(ui, &svg, [r[0] + (cell - s) / 2.0, r[1] + (cell - s) / 2.0, s, s], t.min(1.0) * dim);
            }
        }
        if let Some(i) = pressed {
            self.press(i);
            host.redraw = true;
        }

        // ---- the line under the board: whose turn, or how it ended
        let status = match self.over {
            Some(Over::Win(m, _)) => match (self.mode, m == self.cpu) {
                (0, true) => chebrium::i18n::tr("The computer wins").into_owned(),
                (0, false) => chebrium::i18n::tr("You win!").into_owned(),
                _ => chebrium::i18n::trf("{} wins!", &[chebrium::i18n::tr(self.name(m)).into_owned()]),
            },
            Some(Over::Draw) => chebrium::i18n::tr("A draw").into_owned(),
            None if self.cpu_plays() => chebrium::i18n::tr("The computer is thinking…").into_owned(),
            None if self.mode == 0 => chebrium::i18n::tr("Your move").into_owned(),
            None => chebrium::i18n::trf("{} to move", &[chebrium::i18n::tr(self.name(self.turn)).into_owned()]),
        };
        ui.text_raw(w / 2.0, board[1] + board[3] + 26.0, &status, 14.0, true, ink, 0.75, Align::Center);
        chrome::integrated(ui, host, size, BAR_H, used);
    }
}

fn main() {
    let mut game = Game::new();
    // GAME_DEMO=1 starts with a finished game on the board (for screenshots)
    if std::env::var_os("GAME_DEMO").is_some() {
        game.first = 1;
        game.turn = 1;
        for i in [0, 4, 8, 2, 6, 3] {
            game.play(i);
        }
        game.cpu_at = None;
    }
    app::run(Config::new("Memrium Tic-Tac-Toe", "memrium-tictactoe").size(440, 680).min_size(340, 560).decorations(Decorations::Client), game);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_line_wins() {
        let b = [1, 1, 1, 0, 2, 2, 0, 0, 0];
        assert_eq!(winner(&b), Some((1, [0, 1, 2])));
        assert_eq!(winner(&[1, 2, 0, 0, 2, 1, 0, 2, 0]), Some((2, [1, 4, 7])));
    }

    #[test]
    fn the_hard_computer_takes_a_win_and_blocks_one() {
        let mut rng = 99;
        // O wins at 2 rather than block X at 5
        assert_eq!(computer_move(&[2, 2, 0, 1, 1, 0, 1, 0, 0], 2, 2, &mut rng), Some(2));
        // O must block X at 2
        assert_eq!(computer_move(&[1, 1, 0, 0, 2, 0, 0, 0, 0], 2, 2, &mut rng), Some(2));
    }

    #[test]
    fn the_hard_computer_never_loses() {
        // play every possible line of the person against the perfect computer
        fn walk(b: Board, turn: u8, rng: &mut u64) {
            if winner(&b).is_some_and(|(w, _)| w == 1) {
                panic!("the computer lost: {b:?}");
            }
            if winner(&b).is_some() || full(&b) {
                return;
            }
            if turn == 2 {
                let i = computer_move(&b, 2, 2, rng).unwrap();
                let mut n = b;
                n[i] = 2;
                walk(n, 1, rng);
            } else {
                for i in 0..9 {
                    if b[i] == 0 {
                        let mut n = b;
                        n[i] = 1;
                        walk(n, 2, rng);
                    }
                }
            }
        }
        let mut rng = 12345;
        walk([0; 9], 1, &mut rng);
        walk([0; 9], 2, &mut rng);
    }

    #[test]
    fn the_first_player_alternates() {
        let mut g = Game::new();
        let a = g.first;
        g.new_round();
        assert_ne!(a, g.first);
    }
}
