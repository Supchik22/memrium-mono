//! Memrium Lights Out: a 5x5 board of lights; a press flips the light and its four neighbours, and the board is solved
//! when every light is off. Levels get harder and are the same every time (level N is always the same puzzle); the
//! level reached is kept. Arrows move the keyboard cursor, Space or Enter presses, H shows a hint, R restarts the
//! level, N goes to the next one.

#[path = "../../games_ui.rs"]
mod games_ui;

use chebrium::app::{self, App, Config, Decorations, Host};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::i18n::{tr, trf};
use chebrium::input::{Key, KeyMods};
use chebrium::ui::{Cursor, Ui};
use games_ui::{key, BAR_H};

const N: usize = 5;
const CELLS: usize = N * N;

type Grid = [bool; CELLS];

/// Flip the light at `i` and its four neighbours.
fn press(g: &mut Grid, i: usize) {
    let (x, y) = (i % N, i / N);
    g[i] = !g[i];
    if x > 0 {
        g[i - 1] = !g[i - 1];
    }
    if x + 1 < N {
        g[i + 1] = !g[i + 1];
    }
    if y > 0 {
        g[i - N] = !g[i - N];
    }
    if y + 1 < N {
        g[i + N] = !g[i + N];
    }
}

/// The fewest presses that turn every light of `g` off (each cell pressed at most once; order does not matter), or
/// `None` when the board cannot be solved. Gaussian elimination over GF(2), then the best of the solutions the free
/// variables give (the 5x5 board has two, so four solutions).
fn solve(g: &Grid) -> Option<Vec<usize>> {
    // rows: [effect of each press on this cell (25 bits) | the light (bit 25)]
    let mut rows: Vec<u32> = (0..CELLS)
        .map(|c| {
            let mut bits = 0u32;
            for p in 0..CELLS {
                let mut t = [false; CELLS];
                press(&mut t, p);
                if t[c] {
                    bits |= 1 << p;
                }
            }
            bits | (u32::from(g[c]) << CELLS)
        })
        .collect();
    let mut pivots = Vec::new();
    let mut r = 0;
    for col in 0..CELLS {
        let Some(p) = (r..CELLS).find(|&k| rows[k] >> col & 1 == 1) else { continue };
        rows.swap(r, p);
        for k in 0..CELLS {
            if k != r && rows[k] >> col & 1 == 1 {
                rows[k] ^= rows[r];
            }
        }
        pivots.push(col);
        r += 1;
    }
    // a row with no presses left but a light: no solution
    if rows[r..].iter().any(|row| row >> CELLS & 1 == 1) {
        return None;
    }
    let free: Vec<usize> = (0..CELLS).filter(|c| !pivots.contains(c)).collect();
    let mut best: Option<Vec<usize>> = None;
    for mask in 0..(1u32 << free.len()) {
        let mut x = 0u32;
        for (k, f) in free.iter().enumerate() {
            if mask >> k & 1 == 1 {
                x |= 1 << f;
            }
        }
        for (k, &col) in pivots.iter().enumerate() {
            let row = rows[k];
            let rest = (row & ((1 << CELLS) - 1) & !(1 << col)) & x;
            let v = (row >> CELLS & 1) ^ (rest.count_ones() & 1);
            if v == 1 {
                x |= 1 << col;
            }
        }
        let presses: Vec<usize> = (0..CELLS).filter(|c| x >> c & 1 == 1).collect();
        if best.as_ref().is_none_or(|b| presses.len() < b.len()) {
            best = Some(presses);
        }
    }
    best
}

/// The puzzle of `level` (from 1): some presses on a dark board, more as the levels go up; never solved already.
fn puzzle(level: u32) -> Grid {
    let mut rng = (level as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let presses = (2 + level as usize).min(14);
    loop {
        let mut g = [false; CELLS];
        let mut used = [false; CELLS];
        let mut k = 0;
        while k < presses {
            let i = (next() % CELLS as u64) as usize;
            if !used[i] {
                used[i] = true;
                press(&mut g, i);
                k += 1;
            }
        }
        // the shortest way must be close to what was pressed, so the level is as hard as meant
        if g.iter().any(|l| *l) && solve(&g).is_some_and(|s| s.len() + 2 >= presses.min(8)) {
            return g;
        }
    }
}

fn level_path() -> std::path::PathBuf {
    memrium_de::theme::config_dir().join("lightsout-level")
}

const ON_TOP: [f32; 3] = [1.0, 0.88, 0.45];
const ON_BOTTOM: [f32; 3] = [1.0, 0.70, 0.18];

struct Lights {
    grid: Grid,
    level: u32,
    /// the highest level reached (levels up to it can be chosen)
    reached: u32,
    moves: u32,
    /// the fewest presses for the level's puzzle
    par: usize,
    cursor: Option<usize>,
    hint: Option<usize>,
    solved: bool,
    /// cells pressed this frame, to ripple
    pressed: Vec<usize>,
}

impl Lights {
    fn new() -> Lights {
        let reached = std::fs::read_to_string(level_path()).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(1).max(1);
        let mut l = Lights { grid: [false; CELLS], level: reached, reached, moves: 0, par: 0, cursor: None, hint: None, solved: false, pressed: Vec::new() };
        l.load(reached);
        l
    }

    fn load(&mut self, level: u32) {
        self.level = level.max(1);
        self.grid = puzzle(self.level);
        self.par = solve(&self.grid).map_or(0, |s| s.len());
        self.moves = 0;
        self.hint = None;
        self.solved = false;
    }

    fn tap(&mut self, i: usize) {
        if self.solved {
            return;
        }
        press(&mut self.grid, i);
        self.pressed.push(i);
        self.moves += 1;
        self.hint = None;
        if self.grid.iter().all(|l| !l) {
            self.solved = true;
            if self.level >= self.reached {
                self.reached = self.level + 1;
                let _ = std::fs::create_dir_all(level_path().parent().unwrap_or(std::path::Path::new(".")));
                let _ = std::fs::write(level_path(), self.reached.to_string());
            }
        }
    }

    fn show_hint(&mut self) {
        if !self.solved {
            // the solution's press nearest the cursor (or the first)
            let at = self.cursor.unwrap_or(0);
            let d = |c: usize| (c % N).abs_diff(at % N) + (c / N).abs_diff(at / N);
            self.hint = solve(&self.grid).and_then(|s| s.into_iter().min_by_key(|c| d(*c)));
        }
    }

    fn next(&mut self) {
        if self.level < self.reached {
            self.load(self.level + 1);
        }
    }
}

const M_RESTART: u32 = 1;
const M_NEXT: u32 = 2;
const M_PREV: u32 = 3;
const M_HINT: u32 = 4;

impl App for Lights {
    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(
            "Game",
            vec![
                Item::new(M_RESTART, "Restart Level").key("R"),
                Item::new(M_HINT, "Hint").key("H").enabled(!self.solved),
                Item::sep(),
                Item::new(M_PREV, "Previous Level").enabled(self.level > 1),
                Item::new(M_NEXT, "Next Level").key("N").enabled(self.level < self.reached),
            ],
        )]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        match id {
            M_RESTART => self.load(self.level),
            M_NEXT => self.next(),
            M_PREV if self.level > 1 => self.load(self.level - 1),
            M_HINT => self.show_hint(),
            _ => {}
        }
        host.redraw = true;
    }

    fn key(&mut self, k: Key, _mods: KeyMods, host: &mut Host) {
        let c = self.cursor.unwrap_or(N * N / 2);
        match k {
            Key::Left => self.cursor = Some(if c % N > 0 { c - 1 } else { c }),
            Key::Right => self.cursor = Some(if c % N + 1 < N { c + 1 } else { c }),
            Key::Up => self.cursor = Some(if c >= N { c - N } else { c }),
            Key::Down => self.cursor = Some(if c + N < CELLS { c + N } else { c }),
            Key::Char(' ') | Key::Enter if self.solved => self.next(),
            Key::Char(' ') | Key::Enter => {
                self.cursor = Some(c);
                self.tap(c);
            }
            Key::Char('h' | 'H' | 'р' | 'Р') => self.show_hint(),
            Key::Char('r' | 'R' | 'к' | 'К') => self.load(self.level),
            Key::Char('n' | 'N' | 'т' | 'Т') => self.next(),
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

        // ---- toolbar: title; hint and restart at the right
        used |= games_ui::header_title(ui, host, &self.menus(), "Lights Out", size);
        let rw = games_ui::pill_w(ui, "", true);
        let restart = [w - rp - rw, 10.0, rw, 32.0];
        let hw = games_ui::pill_w(ui, "Hint", true);
        let hint = [restart[0] - 8.0 - hw, 10.0, hw, 32.0];
        used |= ui.hit(restart) || ui.hit(hint);
        if !resizing && games_ui::pill(ui, restart, "rotate-ccw", "", false, true) {
            self.load(self.level);
        }
        if !resizing && games_ui::pill(ui, hint, "sparkles", "Hint", self.hint.is_some(), !self.solved) {
            self.show_hint();
        }

        // ---- the level (with arrows to go back and forward), the moves and the fewest possible
        let pad = 18.0;
        let y = BAR_H + 6.0;
        let row_w = (w - 2.0 * pad).min(440.0);
        let x0 = (w - row_w) / 2.0;
        let cw = (row_w - 16.0) / 3.0;
        let lv = [x0, y, cw, 64.0];
        games_ui::chip(ui, lv, "Level", &self.level.to_string(), Some(ui.accent), 0.0);
        let back = [lv[0] + 4.0, lv[1] + 30.0, 26.0, 26.0];
        let fwd = [lv[0] + lv[2] - 30.0, lv[1] + 30.0, 26.0, 26.0];
        for (r, glyph, ok, go) in [(back, "chevron-left", self.level > 1, -1i32), (fwd, "chevron-right", self.level < self.reached, 1)] {
            let hov = ok && ui.hit(r);
            let wash = ui.ease(key("arrow", go as u64), if hov { 1.0 } else { 0.0 }, 22.0);
            ui.fill(r, 13.0, ink, 0.10 * wash);
            ui.glyph(r[0] + 13.0, r[1] + 13.0, 15.0, glyph, ink, if ok { 0.7 } else { 0.2 });
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    self.load((self.level as i32 + go) as u32);
                }
            }
        }
        games_ui::chip(ui, [x0 + cw + 8.0, y, cw, 64.0], "Moves", &self.moves.to_string(), None, 0.0);
        games_ui::chip(ui, [x0 + 2.0 * (cw + 8.0), y, cw, 64.0], "Fewest", &self.par.to_string(), Some(ON_BOTTOM), 0.0);

        // ---- the board
        let top = y + 64.0 + 18.0;
        let status_h = 36.0;
        let side = (w - 2.0 * pad).min(h - top - status_h - pad).max(150.0);
        let bx = (w - side) / 2.0;
        let gap = (side * 0.025).max(5.0);
        let cell = (side - gap * (N as f32 - 1.0)) / N as f32;
        let frame = [bx - 10.0, top - 10.0, side + 20.0, side + 20.0];
        ui.fill(frame, cell * 0.30 + 10.0, ink, 0.05);
        let pressed: Vec<usize> = std::mem::take(&mut self.pressed);
        let mut tapped = None;
        for i in 0..CELLS {
            let r = [bx + (i % N) as f32 * (cell + gap), top + (i / N) as f32 * (cell + gap), cell, cell];
            let hov = !resizing && !self.solved && ui.hit(r);
            if hov {
                ui.want_cursor(Cursor::Pointer);
                if ui.click {
                    tapped = Some(i);
                }
            }
            let on = ui.ease(key("on", i as u64), if self.grid[i] { 1.0 } else { 0.0 }, 11.0);
            let wash = ui.ease(key("hov", i as u64), if hov { 1.0 } else { 0.0 }, 22.0);
            // a press pushes the cell in a little and lets it spring back
            let kp = key("push", i as u64);
            if pressed.contains(&i) {
                ui.snap(kp, 1.0);
            }
            let push = ui.ease(kp, 0.0, 7.0);
            let inset = cell * 0.06 * push;
            let r = [r[0] + inset, r[1] + inset, r[2] - 2.0 * inset, r[3] - 2.0 * inset];
            let rad = cell * 0.24;
            // off: a dim tile; on: a warm light with a glow round it
            ui.fill(r, rad, ink, (0.08 + 0.05 * wash) * (1.0 - on));
            if on > 0.01 {
                for (grow, a) in [(cell * 0.16, 0.10), (cell * 0.08, 0.16)] {
                    ui.fill([r[0] - grow, r[1] - grow, r[2] + 2.0 * grow, r[3] + 2.0 * grow], rad + grow, ON_BOTTOM, a * on);
                }
                ui.grad(r, rad, ON_TOP, ON_BOTTOM, on);
                // the shine at the top
                ui.fill([r[0] + r[2] * 0.14, r[1] + r[3] * 0.08, r[2] * 0.72, r[3] * 0.22], rad * 0.6, [1.0; 3], 0.35 * on);
                ui.fill(r, rad, [1.0; 3], 0.10 * wash * on);
            }
            if self.cursor == Some(i) {
                ui.fill([r[0] - 3.0, r[1] - 3.0, r[2] + 6.0, 3.0], 1.5, ui.accent, 0.9);
                ui.fill([r[0] - 3.0, r[1] + r[3], r[2] + 6.0, 3.0], 1.5, ui.accent, 0.9);
                ui.fill([r[0] - 3.0, r[1], 3.0, r[3]], 1.5, ui.accent, 0.9);
                ui.fill([r[0] + r[2], r[1], 3.0, r[3]], 1.5, ui.accent, 0.9);
            }
            let hk = key("hint", i as u64);
            let hint = ui.ease(hk, if self.hint == Some(i) { 1.0 } else { 0.0 }, 10.0);
            if hint > 0.01 {
                let d = cell * 0.34;
                ui.fill([r[0] + (r[2] - d) / 2.0, r[1] + (r[3] - d) / 2.0, d, d], d / 2.0, ui.accent, 0.85 * hint);
                ui.glyph(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, d * 0.6, "hand", [1.0; 3], hint);
            }
        }
        if let Some(i) = tapped {
            self.cursor = None;
            self.tap(i);
            host.redraw = true;
        }

        // ---- the line under the board, and the banner when solved
        let lit = self.grid.iter().filter(|l| **l).count();
        let status = if self.solved { trf("Solved in {} moves", &[self.moves.to_string()]) } else { trf("Lights on: {}", &[lit.to_string()]) };
        ui.text_raw(w / 2.0, top + side + 30.0, &status, 14.0, true, ink, 0.75, Align::Center);
        let line = if self.moves as usize <= self.par { tr("The fewest moves possible!").into_owned() } else { trf("It can be done in {}", &[self.par.to_string()]) };
        if games_ui::banner(ui, [bx, top, side, side], "Lights out!", &line, "Next Level", self.solved) {
            self.next();
            host.redraw = true;
        }
        chrome::integrated(ui, host, size, BAR_H, used);
    }
}

fn main() {
    let mut lights = Lights::new();
    // GAME_DEMO=1 shows level 3 with a hint (for screenshots)
    if std::env::var_os("GAME_DEMO").is_some() {
        lights.load(3);
        lights.show_hint();
    }
    app::run(Config::new("Memrium Lights Out", "memrium-lightsout").size(460, 640).min_size(360, 540).decorations(Decorations::Client), lights);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_flips_a_plus() {
        let mut g = [false; CELLS];
        press(&mut g, 12);
        let on: Vec<usize> = (0..CELLS).filter(|i| g[*i]).collect();
        assert_eq!(on, vec![7, 11, 12, 13, 17]);
        let mut c = [false; CELLS];
        press(&mut c, 0);
        assert_eq!((0..CELLS).filter(|i| c[*i]).collect::<Vec<_>>(), vec![0, 1, 5]);
    }

    #[test]
    fn the_solution_turns_every_light_off() {
        for level in 1..60 {
            let mut g = puzzle(level);
            let s = solve(&g).expect("solvable");
            for i in s {
                press(&mut g, i);
            }
            assert!(g.iter().all(|l| !l), "level {level}");
        }
    }

    #[test]
    fn a_board_that_cannot_be_solved_is_found() {
        // a single light in a corner cannot be turned off on 5x5
        let mut g = [false; CELLS];
        g[0] = true;
        assert!(solve(&g).is_none());
    }

    #[test]
    fn the_fewest_presses_are_found() {
        let mut g = [false; CELLS];
        press(&mut g, 6);
        press(&mut g, 18);
        assert_eq!(solve(&g).map(|s| s.len()), Some(2));
    }

    #[test]
    fn levels_are_the_same_every_time() {
        assert_eq!(puzzle(7), puzzle(7));
        assert_ne!(puzzle(7), puzzle(8));
    }
}
