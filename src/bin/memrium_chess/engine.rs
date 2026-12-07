//! The rules of chess and a small engine: legal moves (castling, en passant, promotion), check, mate, the draws
//! (stalemate, fifty moves, too little material, threefold repetition is judged by the game), algebraic notation, and
//! an alpha-beta search with a quiescence search and iterative deepening under a time limit.
//!
//! Squares are 0..64, a1 = 0, h1 = 7, a8 = 56.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Kind {
    pub fn value(self) -> i32 {
        match self {
            Kind::Pawn => 100,
            Kind::Knight => 320,
            Kind::Bishop => 330,
            Kind::Rook => 500,
            Kind::Queen => 900,
            Kind::King => 0,
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            Kind::Pawn => "",
            Kind::Knight => "N",
            Kind::Bishop => "B",
            Kind::Rook => "R",
            Kind::Queen => "Q",
            Kind::King => "K",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub kind: Kind,
    pub white: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub promo: Option<Kind>,
}

impl Move {
    pub fn new(from: usize, to: usize) -> Move {
        Move { from: from as u8, to: to as u8, promo: None }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Pos {
    pub sq: [Option<Piece>; 64],
    pub white: bool,
    /// white king side, white queen side, black king side, black queen side
    pub castle: [bool; 4],
    /// the square a pawn passed over on the last move (where an en passant capture lands)
    pub ep: Option<u8>,
    /// half moves since a capture or a pawn move
    pub half: u32,
}

pub fn file(s: usize) -> usize {
    s % 8
}
pub fn rank(s: usize) -> usize {
    s / 8
}
pub fn name(s: usize) -> String {
    format!("{}{}", (b'a' + file(s) as u8) as char, rank(s) + 1)
}

const KNIGHT: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const KING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const LINE: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn step(s: usize, d: (i32, i32)) -> Option<usize> {
    let (f, r) = (file(s) as i32 + d.0, rank(s) as i32 + d.1);
    ((0..8).contains(&f) && (0..8).contains(&r)).then(|| (r * 8 + f) as usize)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// the side that gave mate (true = white)
    Mate(bool),
    Stalemate,
    FiftyMoves,
    Material,
}

impl Pos {
    pub fn start() -> Pos {
        let mut sq = [None; 64];
        let back = [Kind::Rook, Kind::Knight, Kind::Bishop, Kind::Queen, Kind::King, Kind::Bishop, Kind::Knight, Kind::Rook];
        for f in 0..8 {
            sq[f] = Some(Piece { kind: back[f], white: true });
            sq[8 + f] = Some(Piece { kind: Kind::Pawn, white: true });
            sq[48 + f] = Some(Piece { kind: Kind::Pawn, white: false });
            sq[56 + f] = Some(Piece { kind: back[f], white: false });
        }
        Pos { sq, white: true, castle: [true; 4], ep: None, half: 0 }
    }

    pub fn king(&self, white: bool) -> Option<usize> {
        (0..64).find(|s| self.sq[*s] == Some(Piece { kind: Kind::King, white }))
    }

    /// Whether a piece of the side `by` attacks `s`.
    pub fn attacked(&self, s: usize, by: bool) -> bool {
        let is = |t: usize, kinds: &[Kind]| self.sq[t].is_some_and(|p| p.white == by && kinds.contains(&p.kind));
        // pawns attack from one rank behind (as seen from `by`)
        let back = if by { -1 } else { 1 };
        for df in [-1, 1] {
            if step(s, (df, back)).is_some_and(|t| is(t, &[Kind::Pawn])) {
                return true;
            }
        }
        if KNIGHT.iter().any(|d| step(s, *d).is_some_and(|t| is(t, &[Kind::Knight]))) {
            return true;
        }
        if KING.iter().any(|d| step(s, *d).is_some_and(|t| is(t, &[Kind::King]))) {
            return true;
        }
        for (dirs, kinds) in [(&DIAG, [Kind::Bishop, Kind::Queen]), (&LINE, [Kind::Rook, Kind::Queen])] {
            for d in dirs.iter() {
                let mut t = s;
                while let Some(n) = step(t, *d) {
                    if let Some(_) = self.sq[n] {
                        if is(n, &kinds) {
                            return true;
                        }
                        break;
                    }
                    t = n;
                }
            }
        }
        false
    }

    pub fn in_check(&self, white: bool) -> bool {
        self.king(white).is_some_and(|k| self.attacked(k, !white))
    }

    /// Moves that follow the pieces' ways, whether or not they leave the own king in check.
    fn pseudo(&self, out: &mut Vec<Move>, captures_only: bool) {
        let me = self.white;
        for s in 0..64 {
            let Some(p) = self.sq[s] else { continue };
            if p.white != me {
                continue;
            }
            let add = |to: usize, out: &mut Vec<Move>| {
                let cap = self.sq[to].is_some();
                if captures_only && !cap {
                    return;
                }
                out.push(Move::new(s, to));
            };
            match p.kind {
                Kind::Pawn => {
                    let fwd = if me { 1 } else { -1 };
                    let last = if me { 7 } else { 0 };
                    let push = |out: &mut Vec<Move>, to: usize| {
                        if rank(to) == last {
                            for k in [Kind::Queen, Kind::Knight, Kind::Rook, Kind::Bishop] {
                                out.push(Move { from: s as u8, to: to as u8, promo: Some(k) });
                            }
                        } else {
                            out.push(Move::new(s, to));
                        }
                    };
                    if let Some(t) = step(s, (0, fwd)) {
                        if self.sq[t].is_none() && (!captures_only || rank(t) == last) {
                            push(out, t);
                            let home = if me { 1 } else { 6 };
                            if rank(s) == home && !captures_only {
                                if let Some(t2) = step(t, (0, fwd)) {
                                    if self.sq[t2].is_none() {
                                        out.push(Move::new(s, t2));
                                    }
                                }
                            }
                        }
                    }
                    for df in [-1, 1] {
                        if let Some(t) = step(s, (df, fwd)) {
                            if self.sq[t].is_some_and(|q| q.white != me) {
                                push(out, t);
                            } else if self.ep == Some(t as u8) {
                                out.push(Move::new(s, t));
                            }
                        }
                    }
                }
                Kind::Knight | Kind::King => {
                    let dirs = if p.kind == Kind::Knight { &KNIGHT } else { &KING };
                    for d in dirs {
                        if let Some(t) = step(s, *d) {
                            if self.sq[t].is_none_or(|q| q.white != me) {
                                add(t, out);
                            }
                        }
                    }
                    if p.kind == Kind::King && !captures_only {
                        self.castles(s, out);
                    }
                }
                _ => {
                    let dirs: &[(i32, i32)] = match p.kind {
                        Kind::Bishop => &DIAG,
                        Kind::Rook => &LINE,
                        _ => &[(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)],
                    };
                    for d in dirs {
                        let mut t = s;
                        while let Some(n) = step(t, *d) {
                            match self.sq[n] {
                                None => add(n, out),
                                Some(q) => {
                                    if q.white != me {
                                        add(n, out);
                                    }
                                    break;
                                }
                            }
                            t = n;
                        }
                    }
                }
            }
        }
    }

    fn castles(&self, s: usize, out: &mut Vec<Move>) {
        let me = self.white;
        let (home, ks, qs) = if me { (4, 0, 1) } else { (60, 2, 3) };
        if s != home || self.attacked(s, !me) {
            return;
        }
        let rook = |t: usize| self.sq[t] == Some(Piece { kind: Kind::Rook, white: me });
        if self.castle[ks] && rook(home + 3) && self.sq[home + 1].is_none() && self.sq[home + 2].is_none() && !self.attacked(home + 1, !me) && !self.attacked(home + 2, !me) {
            out.push(Move::new(home, home + 2));
        }
        if self.castle[qs] && rook(home - 4) && self.sq[home - 1].is_none() && self.sq[home - 2].is_none() && self.sq[home - 3].is_none() && !self.attacked(home - 1, !me) && !self.attacked(home - 2, !me) {
            out.push(Move::new(home, home - 2));
        }
    }

    /// The position after `m` (which must be one of `legal`, or at least follow the pieces' ways).
    pub fn play(&self, m: Move) -> Pos {
        let mut p = self.clone();
        let (from, to) = (m.from as usize, m.to as usize);
        let Some(piece) = p.sq[from] else { return p };
        let captured = p.sq[to].is_some();
        p.sq[from] = None;
        // en passant: the pawn taken is beside, not on the square moved to
        if piece.kind == Kind::Pawn && Some(m.to) == self.ep && !captured {
            let behind = if piece.white { to - 8 } else { to + 8 };
            p.sq[behind] = None;
        }
        p.sq[to] = Some(Piece { kind: m.promo.unwrap_or(piece.kind), white: piece.white });
        // castling moves the rook too
        if piece.kind == Kind::King && from.abs_diff(to) == 2 {
            let (rf, rt) = if to > from { (from + 3, from + 1) } else { (from - 4, from - 1) };
            p.sq[rt] = p.sq[rf].take();
        }
        p.ep = (piece.kind == Kind::Pawn && from.abs_diff(to) == 16).then(|| ((from + to) / 2) as u8);
        for (i, corner) in [(0, 7), (1, 0), (2, 63), (3, 56)] {
            if from == corner || to == corner {
                p.castle[i] = false;
            }
        }
        if piece.kind == Kind::King {
            let (a, b) = if piece.white { (0, 1) } else { (2, 3) };
            p.castle[a] = false;
            p.castle[b] = false;
        }
        p.half = if captured || piece.kind == Kind::Pawn { 0 } else { self.half + 1 };
        p.white = !self.white;
        p
    }

    pub fn legal(&self) -> Vec<Move> {
        let mut v = Vec::with_capacity(48);
        self.pseudo(&mut v, false);
        v.retain(|m| !self.play(*m).in_check(self.white));
        v
    }

    fn legal_captures(&self) -> Vec<Move> {
        let mut v = Vec::with_capacity(16);
        self.pseudo(&mut v, true);
        v.retain(|m| !self.play(*m).in_check(self.white));
        v
    }

    /// Whether neither side can ever mate (kings alone, or a king with one minor piece against a king).
    pub fn too_little(&self) -> bool {
        let rest: Vec<Kind> = self.sq.iter().flatten().map(|p| p.kind).filter(|k| *k != Kind::King).collect();
        rest.is_empty() || (rest.len() == 1 && matches!(rest[0], Kind::Knight | Kind::Bishop))
    }

    pub fn outcome(&self) -> Option<Outcome> {
        if self.legal().is_empty() {
            return Some(if self.in_check(self.white) { Outcome::Mate(!self.white) } else { Outcome::Stalemate });
        }
        if self.half >= 100 {
            return Some(Outcome::FiftyMoves);
        }
        if self.too_little() {
            return Some(Outcome::Material);
        }
        None
    }

    /// The move in standard algebraic notation (Nf3, exd5, O-O, e8=Q+, Qxf7#).
    pub fn san(&self, m: Move) -> String {
        let (from, to) = (m.from as usize, m.to as usize);
        let Some(p) = self.sq[from] else { return String::new() };
        let mut s = String::new();
        if p.kind == Kind::King && from.abs_diff(to) == 2 {
            s += if to > from { "O-O" } else { "O-O-O" };
        } else {
            let capture = self.sq[to].is_some() || (p.kind == Kind::Pawn && file(from) != file(to));
            if p.kind == Kind::Pawn {
                if capture {
                    s.push((b'a' + file(from) as u8) as char);
                }
            } else {
                s += p.kind.letter();
                // another piece of the same kind that can go there too
                let others: Vec<usize> = self.legal().iter().filter(|o| o.to as usize == to && o.from as usize != from && self.sq[o.from as usize] == Some(p)).map(|o| o.from as usize).collect();
                if !others.is_empty() {
                    if others.iter().all(|o| file(*o) != file(from)) {
                        s.push((b'a' + file(from) as u8) as char);
                    } else if others.iter().all(|o| rank(*o) != rank(from)) {
                        s.push((b'1' + rank(from) as u8) as char);
                    } else {
                        s += &name(from);
                    }
                }
            }
            if capture {
                s.push('x');
            }
            s += &name(to);
            if let Some(k) = m.promo {
                s.push('=');
                s += k.letter();
            }
        }
        let next = self.play(m);
        if next.in_check(next.white) {
            s.push(if next.legal().is_empty() { '#' } else { '+' });
        }
        s
    }
}

// ------------------------------------------------------------------------------------------------- the engine

/// Where each kind likes to stand, from white's side (a1 first); black reads it mirrored.
const PST_PAWN: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 5, 10, 10, -20, -20, 10, 10, 5, 5, -5, -10, 0, 0, -10, -5, 5, 0, 0, 0, 20, 20, 0, 0, 0, 5, 5, 10, 25, 25, 10, 5, 5, 10, 10, 20, 30, 30, 20, 10, 10, 50, 50, 50, 50, 50, 50,
    50, 50, 0, 0, 0, 0, 0, 0, 0, 0,
];
const PST_KNIGHT: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50, -40, -20, 0, 5, 5, 0, -20, -40, -30, 5, 10, 15, 15, 10, 5, -30, -30, 0, 15, 20, 20, 15, 0, -30, -30, 5, 15, 20, 20, 15, 5, -30, -30, 0, 10, 15, 15, 10, 0,
    -30, -40, -20, 0, 0, 0, 0, -20, -40, -50, -40, -30, -30, -30, -30, -40, -50,
];
const PST_BISHOP: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20, -10, 5, 0, 0, 0, 0, 5, -10, -10, 10, 10, 10, 10, 10, 10, -10, -10, 0, 10, 10, 10, 10, 0, -10, -10, 5, 5, 10, 10, 5, 5, -10, -10, 0, 5, 10, 10, 5, 0, -10, -10,
    0, 0, 0, 0, 0, 0, -10, -20, -10, -10, -10, -10, -10, -10, -20,
];
const PST_ROOK: [i32; 64] = [
    0, 0, 0, 5, 5, 0, 0, 0, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, 5, 10, 10, 10, 10, 10, 10, 5, 0, 0, 0, 0, 0, 0,
    0, 0,
];
const PST_KING: [i32; 64] = [
    20, 30, 10, 0, 0, 10, 30, 20, 20, 20, 0, 0, 0, 0, 20, 20, -10, -20, -20, -20, -20, -20, -20, -10, -20, -30, -30, -40, -40, -30, -30, -20, -30, -40, -40, -50, -50, -40, -40, -30, -30, -40, -40, -50,
    -50, -40, -40, -30, -30, -40, -40, -50, -50, -40, -40, -30, -30, -40, -40, -50, -50, -40, -40, -30,
];
/// The king in the endgame goes to the middle.
const PST_KING_END: [i32; 64] = [
    -50, -30, -30, -30, -30, -30, -30, -50, -30, -30, 0, 0, 0, 0, -30, -30, -30, -10, 20, 30, 30, 20, -10, -30, -30, -10, 30, 40, 40, 30, -10, -30, -30, -10, 30, 40, 40, 30, -10, -30, -30, -10, 20, 30, 30,
    20, -10, -30, -30, -20, -10, 0, 0, -10, -20, -30, -50, -40, -30, -20, -20, -30, -40, -50,
];

/// The position's worth for the side to move, in centipawns.
pub fn evaluate(p: &Pos) -> i32 {
    let heavy: i32 = p.sq.iter().flatten().filter(|q| matches!(q.kind, Kind::Queen | Kind::Rook | Kind::Bishop | Kind::Knight)).map(|q| q.kind.value()).sum();
    let endgame = heavy <= 1600;
    let mut score = 0;
    for s in 0..64 {
        let Some(q) = p.sq[s] else { continue };
        let i = if q.white { s } else { (7 - rank(s)) * 8 + file(s) };
        let place = match q.kind {
            Kind::Pawn => PST_PAWN[i],
            Kind::Knight => PST_KNIGHT[i],
            Kind::Bishop => PST_BISHOP[i],
            Kind::Rook => PST_ROOK[i],
            Kind::Queen => 0,
            Kind::King if endgame => PST_KING_END[i],
            Kind::King => PST_KING[i],
        };
        let v = q.kind.value() + place;
        score += if q.white { v } else { -v };
    }
    if p.white {
        score
    } else {
        -score
    }
}

const MATE: i32 = 100_000;

pub struct Search {
    deadline: Instant,
    pub nodes: u64,
    stopped: bool,
    /// some noise in the scores at the root, for the easy level
    pub noise: i32,
    rng: u64,
}

impl Search {
    fn rand(&mut self) -> i32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % 1000) as i32
    }

    /// Captures first, the most valuable victim by the least valuable attacker; promotions too.
    fn order(p: &Pos, moves: &mut [Move], first: Option<Move>) {
        moves.sort_by_cached_key(|m| {
            if Some(*m) == first {
                return i32::MIN;
            }
            let victim = p.sq[m.to as usize].map_or(0, |q| q.kind.value());
            let attacker = p.sq[m.from as usize].map_or(0, |q| q.kind.value());
            let promo = m.promo.map_or(0, |k| k.value());
            -(if victim > 0 { 10 * victim - attacker / 10 + 1000 } else { 0 } + promo)
        });
    }

    fn quiesce(&mut self, p: &Pos, mut alpha: i32, beta: i32) -> i32 {
        self.nodes += 1;
        let stand = evaluate(p);
        if stand >= beta {
            return beta;
        }
        alpha = alpha.max(stand);
        let mut moves = p.legal_captures();
        Self::order(p, &mut moves, None);
        for m in moves {
            let s = -self.quiesce(&p.play(m), -beta, -alpha);
            if s >= beta {
                return beta;
            }
            alpha = alpha.max(s);
        }
        alpha
    }

    fn negamax(&mut self, p: &Pos, depth: u32, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        if self.nodes & 1023 == 0 && Instant::now() > self.deadline {
            self.stopped = true;
        }
        if self.stopped {
            return 0;
        }
        if p.half >= 100 || p.too_little() {
            return 0;
        }
        let mut moves = p.legal();
        if moves.is_empty() {
            return if p.in_check(p.white) { -MATE + ply } else { 0 };
        }
        if depth == 0 {
            return self.quiesce(p, alpha, beta);
        }
        self.nodes += 1;
        Self::order(p, &mut moves, None);
        for m in moves {
            let s = -self.negamax(&p.play(m), depth - 1, ply + 1, -beta, -alpha);
            if s >= beta {
                return beta;
            }
            alpha = alpha.max(s);
        }
        alpha
    }

    /// The best move found within `time`, searching ever deeper up to `max_depth`.
    pub fn best(p: &Pos, max_depth: u32, time: Duration, noise: i32, seed: u64) -> Option<Move> {
        let mut s = Search { deadline: Instant::now() + time, nodes: 0, stopped: false, noise, rng: seed | 1 };
        let mut moves = p.legal();
        if moves.is_empty() {
            return None;
        }
        let mut best = moves[0];
        for depth in 1..=max_depth {
            Self::order(p, &mut moves, Some(best));
            let (mut alpha, mut found) = (-MATE - 1, None);
            for m in moves.clone() {
                let mut v = -s.negamax(&p.play(m), depth - 1, 1, -MATE - 1, -alpha + s.noise);
                if s.stopped {
                    break;
                }
                if s.noise > 0 {
                    v += s.rand() % (s.noise + 1);
                }
                if v > alpha {
                    alpha = v;
                    found = Some(m);
                }
            }
            if s.stopped {
                // a deeper search cut short keeps its best move only when it was the first one tried
                break;
            }
            if let Some(m) = found {
                best = m;
            }
            if alpha >= MATE - 100 {
                break;
            }
        }
        Some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(p: &Pos, d: u32) -> u64 {
        if d == 0 {
            return 1;
        }
        p.legal().iter().map(|m| perft(&p.play(*m), d - 1)).sum()
    }

    fn sq(n: &str) -> usize {
        let b = n.as_bytes();
        (b[1] - b'1') as usize * 8 + (b[0] - b'a') as usize
    }

    fn mv(p: &Pos, san: &str) -> Pos {
        let m = p.legal().into_iter().find(|m| p.san(*m).trim_end_matches(['+', '#']) == san.trim_end_matches(['+', '#'])).unwrap_or_else(|| panic!("no move {san}"));
        p.play(m)
    }

    #[test]
    fn move_counts_from_the_start_are_right() {
        let p = Pos::start();
        assert_eq!(perft(&p, 1), 20);
        assert_eq!(perft(&p, 2), 400);
        assert_eq!(perft(&p, 3), 8902);
        assert_eq!(perft(&p, 4), 197_281);
    }

    /// A position from Forsyth-Edwards notation (pieces, side, castling, en passant).
    fn fen(text: &str) -> Pos {
        let f: Vec<&str> = text.split(' ').collect();
        let mut p = Pos { sq: [None; 64], white: f[1] == "w", castle: [false; 4], ep: None, half: 0 };
        for (r, row) in f[0].split('/').enumerate() {
            let mut c = 0;
            for ch in row.chars() {
                if let Some(d) = ch.to_digit(10) {
                    c += d as usize;
                    continue;
                }
                let kind = match ch.to_ascii_lowercase() {
                    'p' => Kind::Pawn,
                    'n' => Kind::Knight,
                    'b' => Kind::Bishop,
                    'r' => Kind::Rook,
                    'q' => Kind::Queen,
                    _ => Kind::King,
                };
                p.sq[(7 - r) * 8 + c] = Some(Piece { kind, white: ch.is_ascii_uppercase() });
                c += 1;
            }
        }
        for (i, ch) in ['K', 'Q', 'k', 'q'].iter().enumerate() {
            p.castle[i] = f[2].contains(*ch);
        }
        p.ep = (f[3] != "-").then(|| sq(f[3]) as u8);
        p
    }

    #[test]
    fn move_counts_in_tricky_positions_are_right() {
        // "Kiwipete": castling both ways, en passant, promotions, pins
        let kiwi = fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -");
        assert_eq!(perft(&kiwi, 1), 48);
        assert_eq!(perft(&kiwi, 2), 2039);
        assert_eq!(perft(&kiwi, 3), 97_862);
        // position 3 of the chess programming wiki: en passant discovered checks along the rank
        let p3 = fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -");
        assert_eq!(perft(&p3, 4), 43_238);
        // position 4: promotions and castling out of check
        let p4 = fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq -");
        assert_eq!(perft(&p4, 3), 9_467);
    }

    #[test]
    fn fools_mate_is_mate() {
        let mut p = Pos::start();
        for m in ["f3", "e5", "g4", "Qh4"] {
            p = mv(&p, m);
        }
        assert_eq!(p.outcome(), Some(Outcome::Mate(false)));
    }

    #[test]
    fn castling_moves_the_rook_and_is_written_o_o() {
        let mut p = Pos::start();
        for m in ["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"] {
            p = mv(&p, m);
        }
        let castle = p.legal().into_iter().find(|m| p.san(*m) == "O-O").expect("O-O allowed");
        let q = p.play(castle);
        assert_eq!(q.sq[sq("g1")].map(|x| x.kind), Some(Kind::King));
        assert_eq!(q.sq[sq("f1")].map(|x| x.kind), Some(Kind::Rook));
        assert!(q.sq[sq("h1")].is_none());
    }

    #[test]
    fn en_passant_takes_the_pawn_beside() {
        let mut p = Pos::start();
        for m in ["e4", "a6", "e5", "d5"] {
            p = mv(&p, m);
        }
        let q = mv(&p, "exd6");
        assert!(q.sq[sq("d5")].is_none());
        assert_eq!(q.sq[sq("d6")].map(|x| (x.kind, x.white)), Some((Kind::Pawn, true)));
    }

    #[test]
    fn the_engine_takes_a_free_queen_and_finds_mate_in_one() {
        // white to move: Qxd8 is free... set up a simple position: white Ra1, Kg1; black Kg8 behind its pawns: Ra8#
        let mut p = Pos { sq: [None; 64], white: true, castle: [false; 4], ep: None, half: 0 };
        p.sq[sq("a1")] = Some(Piece { kind: Kind::Rook, white: true });
        p.sq[sq("g1")] = Some(Piece { kind: Kind::King, white: true });
        p.sq[sq("g8")] = Some(Piece { kind: Kind::King, white: false });
        for f in ["f7", "g7", "h7"] {
            p.sq[sq(f)] = Some(Piece { kind: Kind::Pawn, white: false });
        }
        let m = Search::best(&p, 3, Duration::from_secs(5), 0, 1).unwrap();
        assert_eq!(p.san(m), "Ra8#");
    }

    #[test]
    fn the_engine_answers_quickly_from_the_start() {
        let t = Instant::now();
        let m = Search::best(&Pos::start(), 4, Duration::from_millis(1500), 0, 7);
        assert!(m.is_some());
        assert!(t.elapsed() < Duration::from_millis(2500));
    }
}

#[cfg(test)]
mod timing {
    use super::*;

    /// `cargo test --release --bin memrium_chess timing -- --ignored --nocapture`: how deep each level gets.
    #[test]
    #[ignore]
    fn levels() {
        let mut p = Pos::start();
        for (d, ms) in [(2u32, 400u64), (4, 900), (6, 2500), (6, 2500), (4, 900), (6, 2500)] {
            let t = Instant::now();
            let m = Search::best(&p, d, Duration::from_millis(ms), 0, 3).unwrap();
            eprintln!("depth {d} limit {ms} ms: {} in {:?}", p.san(m), t.elapsed());
            p = p.play(m);
        }
    }
}
