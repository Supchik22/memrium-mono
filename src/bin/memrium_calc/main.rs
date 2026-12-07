//! Memrium Calculator: a pocket calculator built on Chebrium (software-drawn, redraws only while something moves). Simple, like
//! the one on the desk; Scientific, with priorities, brackets and functions; Programmer, with bases and bits; a history
//! of what was calculated, RPN, and number formatting.

mod engine;

use chebrium::app::{self, App, Config, Decorations, Host};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::input::{Key, KeyMods};
use chebrium::retro::{digit_cell, key_body_dark, key_body_with};
use chebrium::ui::Ui;
use chebrium::widgets;
use engine::{format_number, Base, Calc, Done, Fun, Mode, Op};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Digit(char),
    Dot,
    Op(Op),
    Fun(Fun),
    Equals,
    Clear,
    Negate,
    Percent,
    GrandTotal,
    MemoryRecall,
    MemoryClear,
    MemoryAdd,
    MemorySub,
    /// the ▶ key: takes the last digit away
    Back,
    Open,
    Close,
    Second,
    Angle,
    Base(Base),
    Word,
    /// a key with nothing on it
    Blank,
}

// ---------------------------------------------------------------------------------------- what the keys are

/// The two rows of oval keys over the keypad of the simple calculator, then the keypad: like the pocket one it copies.
const OVALS: [[(&str, Act); 4]; 2] = [
    [("GT", Act::GrandTotal), ("%", Act::Percent), ("√", Act::Fun(Fun::Sqrt)), ("ON/AC", Act::Clear)],
    [("MRC", Act::MemoryRecall), ("M−", Act::MemorySub), ("M+", Act::MemoryAdd), ("▶", Act::Back)],
];

const KEYS: [[(&str, Act); 4]; 4] = [
    [("7", Act::Digit('7')), ("8", Act::Digit('8')), ("9", Act::Digit('9')), ("÷", Act::Op(Op::Div))],
    [("4", Act::Digit('4')), ("5", Act::Digit('5')), ("6", Act::Digit('6')), ("×", Act::Op(Op::Mul))],
    [("1", Act::Digit('1')), ("2", Act::Digit('2')), ("3", Act::Digit('3')), ("−", Act::Op(Op::Sub))],
    [("0", Act::Digit('0')), (".", Act::Dot), ("=", Act::Equals), ("+", Act::Op(Op::Add))],
];

/// The round keys of the scientific and programmer's calculators (the right block): five rows of four.
const ROUND: [[(&str, Act); 4]; 5] = [
    [("AC", Act::Clear), ("±", Act::Negate), ("%", Act::Percent), ("÷", Act::Op(Op::Div))],
    [("7", Act::Digit('7')), ("8", Act::Digit('8')), ("9", Act::Digit('9')), ("×", Act::Op(Op::Mul))],
    [("4", Act::Digit('4')), ("5", Act::Digit('5')), ("6", Act::Digit('6')), ("−", Act::Op(Op::Sub))],
    [("1", Act::Digit('1')), ("2", Act::Digit('2')), ("3", Act::Digit('3')), ("+", Act::Op(Op::Add))],
    [("0", Act::Digit('0')), (".", Act::Dot), ("▶", Act::Back), ("=", Act::Equals)],
];

/// The scientific keys (the left block): five rows of six, the second set of functions when `second` is on.
fn scientific_keys(second: bool, degrees: bool) -> [[(&'static str, Act); 6]; 5] {
    let f = |a: &'static str, b: &'static str, x: Fun, y: Fun| if second { (b, Act::Fun(y)) } else { (a, Act::Fun(x)) };
    [
        [("(", Act::Open), (")", Act::Close), ("mc", Act::MemoryClear), ("m+", Act::MemoryAdd), ("m−", Act::MemorySub), ("mr", Act::MemoryRecall)],
        [("2nd", Act::Second), ("x²", Act::Fun(Fun::Sq)), ("x³", Act::Fun(Fun::Cube)), ("x^y", Act::Op(Op::Pow)), f("e^x", "2^x", Fun::ExpE, Fun::Exp2), f("10^x", "y^x", Fun::Exp10, Fun::Exp10)],
        [("1/x", Act::Fun(Fun::Inv)), ("√x", Act::Fun(Fun::Sqrt)), ("3√x", Act::Fun(Fun::Cbrt)), ("y√x", Act::Op(Op::Root)), f("ln", "ln", Fun::Ln, Fun::Ln), f("log", "log2", Fun::Log10, Fun::Log2)],
        [("x!", Act::Fun(Fun::Fact)), f("sin", "asin", Fun::Sin, Fun::Asin), f("cos", "acos", Fun::Cos, Fun::Acos), f("tan", "atan", Fun::Tan, Fun::Atan), ("e", Act::Fun(Fun::E)), ("EE", Act::Op(Op::Ee))],
        [(if degrees { "Deg" } else { "Rad" }, Act::Angle), f("sinh", "asinh", Fun::Sinh, Fun::Asinh), f("cosh", "acosh", Fun::Cosh, Fun::Acosh), f("tanh", "atanh", Fun::Tanh, Fun::Atanh), ("π", Act::Fun(Fun::Pi)), ("Rand", Act::Fun(Fun::Rand))],
    ]
}

/// The programmer's keys: four rows of six (the fifth row of the block is the bit editor).
fn programmer_keys(word: u32) -> [[(&'static str, Act); 6]; 4] {
    let _ = word;
    [
        [("(", Act::Open), (")", Act::Close), ("AND", Act::Op(Op::And)), ("OR", Act::Op(Op::Or)), ("XOR", Act::Op(Op::Xor)), ("NOT", Act::Fun(Fun::Not))],
        [("<<", Act::Op(Op::Shl)), (">>", Act::Op(Op::Shr)), ("MOD", Act::Op(Op::Mod)), ("mc", Act::MemoryClear), ("m+", Act::MemoryAdd), ("m−", Act::MemorySub)],
        [("A", Act::Digit('A')), ("B", Act::Digit('B')), ("C", Act::Digit('C')), ("D", Act::Digit('D')), ("mr", Act::MemoryRecall), ("Word", Act::Word)],
        [("E", Act::Digit('E')), ("F", Act::Digit('F')), ("HEX", Act::Base(Base::Hex)), ("DEC", Act::Base(Base::Dec)), ("OCT", Act::Base(Base::Oct)), ("BIN", Act::Base(Base::Bin))],
    ]
}

// ---------------------------------------------------------------------------------------- preferences

#[derive(Clone, Copy, PartialEq)]
struct Prefs {
    mode: Mode,
    history: bool,
    /// digits in groups of three ("9 173")
    group: bool,
    /// decimal places of a result (None: as many as it has)
    places: Option<u8>,
    rpn: bool,
    degrees: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { mode: Mode::Simple, history: false, group: true, places: None, rpn: false, degrees: false }
    }
}

fn prefs_path() -> PathBuf {
    memrium_de::theme::config_dir().join("calc-prefs")
}

/// The decimal places the View menu offers (and the Dec button steps through).
const PLACES: [Option<u8>; 8] = [None, Some(0), Some(1), Some(2), Some(3), Some(4), Some(6), Some(8)];

// ids of the entries in the menu bar's View menu
const M_MODE: u32 = 0;
const M_HISTORY: u32 = 10;
const M_GROUP: u32 = 11;
const M_RPN: u32 = 12;
const M_PLACES: u32 = 20;

fn history_path() -> PathBuf {
    memrium_de::theme::config_dir().join("calc-history")
}

fn parse_prefs(text: &str) -> Prefs {
    let mut p = Prefs::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "mode" => p.mode = match v { "scientific" => Mode::Scientific, "programmer" => Mode::Programmer, _ => Mode::Simple },
            "history" => p.history = v == "true",
            "group" => p.group = v != "false",
            "places" => p.places = v.parse().ok(),
            "rpn" => p.rpn = v == "true",
            "degrees" => p.degrees = v == "true",
            _ => {}
        }
    }
    p
}

fn prefs_text(p: &Prefs) -> String {
    let mode = match p.mode {
        Mode::Simple => "simple",
        Mode::Scientific => "scientific",
        Mode::Programmer => "programmer",
    };
    format!("mode = {mode}\nhistory = {}\ngroup = {}\nplaces = {}\nrpn = {}\ndegrees = {}\n", p.history, p.group, p.places.map_or("auto".to_string(), |n| n.to_string()), p.rpn, p.degrees)
}

fn load_history() -> Vec<Done> {
    std::fs::read_to_string(history_path())
        .map(|t| t.lines().filter_map(|l| l.split_once('\t').map(|(e, r)| Done { expr: e.to_string(), result: r.to_string() })).collect())
        .unwrap_or_default()
}

fn save_history(done: &[Done]) {
    let text: String = done.iter().map(|d| format!("{}\t{}\n", d.expr.replace('\t', " "), d.result)).collect();
    let _ = std::fs::create_dir_all(memrium_de::theme::config_dir());
    let _ = std::fs::write(history_path(), text);
}

/// The window the mode and the history need: (size, smallest size).
fn wanted_size(mode: Mode, history: bool) -> ((u32, u32), (u32, u32)) {
    let hist = if history { 236 } else { 0 };
    match mode {
        Mode::Simple => ((396 + hist, 680), (380 + hist, 600)),
        _ => ((700 + hist, 660), (640 + hist, 600)),
    }
}

// ---------------------------------------------------------------------------------------- the look

/// The colours of the body: pale in a light desktop, near black in a dark one (the LCD takes the accent).
struct Look {
    body: [f32; 3],
    key_ink: [f32; 3],
    /// the face of a key, the ring round it, and its shadow (colour, strength)
    face: [f32; 3],
    ring: [f32; 3],
    shadow: ([f32; 3], f32),
    /// the header's ink
    head_ink: [f32; 3],
    /// the plate behind the history
    plate: [f32; 3],
}

fn look(dark: bool) -> Look {
    if dark {
        Look { body: [0.075, 0.082, 0.098], key_ink: [0.78, 0.81, 0.87], face: [0.19, 0.21, 0.26], ring: [0.34, 0.37, 0.44], shadow: ([0.0, 0.0, 0.0], 0.55), head_ink: [0.86, 0.88, 0.93], plate: [0.04, 0.045, 0.055] }
    } else {
        Look { body: [0.855, 0.890, 0.915], key_ink: [0.40, 0.44, 0.49], face: [0.905, 0.930, 0.945], ring: [0.99, 1.0, 1.0], shadow: ([0.30, 0.38, 0.46], 0.22), head_ink: [0.22, 0.26, 0.31], plate: [0.79, 0.83, 0.87] }
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Digits of `s` (a plain number) in groups of three, with a space between: "9173" is "9 173". The part after a point,
/// a sign and an exponent are left alone.
fn grouped(s: &str) -> String {
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s),
    };
    if rest.contains('e') || rest.contains('E') || !rest.chars().take_while(|c| *c != '.').all(|c| c.is_ascii_digit()) {
        return s.to_string();
    }
    let (int, frac) = rest.split_once('.').map_or((rest, None), |(i, f)| (i, Some(f)));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    match frac {
        Some(f) => format!("{sign}{out}.{f}"),
        None => format!("{sign}{out}"),
    }
}

struct CalcApp {
    calc: Calc,
    prefs: Prefs,
    /// the key that was just pressed (by what it does), so it can flash
    flash: Option<Act>,
    /// the mode and history the window was last sized for
    sized_for: (Mode, bool),
    /// how far the history is scrolled back from its newest entry
    hist_off: f32,
    saved_history: usize,
    /// the View menu (history, separators, RPN, decimal places) is open
    view_open: bool,
}

impl CalcApp {
    fn new() -> CalcApp {
        let prefs = std::fs::read_to_string(prefs_path()).map(|t| parse_prefs(&t)).unwrap_or_default();
        let mut calc = Calc::default();
        calc.mode = prefs.mode;
        calc.rpn = prefs.rpn;
        calc.degrees = prefs.degrees;
        calc.done = load_history();
        calc.fresh = true;
        let saved_history = calc.done.len();
        CalcApp { calc, prefs, flash: None, sized_for: (prefs.mode, prefs.history), hist_off: 0.0, saved_history, view_open: false }
    }

    fn save_prefs(&self) {
        let _ = std::fs::create_dir_all(memrium_de::theme::config_dir());
        let _ = std::fs::write(prefs_path(), prefs_text(&self.prefs));
    }

    fn act(&mut self, act: Act) {
        // MRC and GT clear when pressed twice in a row; anything else between breaks the pair
        if act != Act::MemoryRecall {
            self.calc.mrc_armed = false;
        }
        if act != Act::GrandTotal {
            self.calc.gt_armed = false;
        }
        match act {
            Act::Digit(d) => self.calc.digit(d),
            Act::Dot => self.calc.dot(),
            Act::Op(op) => self.calc.operator(op),
            Act::Fun(f) => self.calc.function(f),
            Act::Equals => self.calc.equals(),
            Act::Clear => self.calc.clear(),
            Act::Negate => self.calc.negate(),
            Act::Percent => self.calc.percent(),
            Act::GrandTotal => self.calc.grand_total(),
            Act::MemoryRecall => self.calc.memory_recall(),
            Act::MemoryClear => self.calc.memory = 0.0,
            Act::MemoryAdd => self.calc.memory_add(1.0),
            Act::MemorySub => self.calc.memory_add(-1.0),
            Act::Back => self.calc.backspace(),
            Act::Open => self.calc.open(),
            Act::Close => self.calc.close(),
            Act::Second => self.calc.second = !self.calc.second,
            Act::Angle => {
                self.calc.degrees = !self.calc.degrees;
                self.prefs.degrees = self.calc.degrees;
                self.save_prefs();
            }
            Act::Base(b) => self.calc.set_base(b),
            Act::Word => self.calc.cycle_word(),
            Act::Blank => {}
        }
        self.flash = Some(act);
    }

    fn set_mode(&mut self, mode: Mode) {
        self.calc.set_mode(mode);
        self.prefs.mode = mode;
        self.save_prefs();
    }

    /// The number as the display shows it: grouped by three, rounded to the places asked for.
    fn display(&self) -> String {
        let c = &self.calc;
        let raw = c.shown().to_string();
        if c.error || c.base != Base::Dec {
            return raw;
        }
        let mut s = raw;
        // a finished result is rounded; what is being typed is shown as typed
        if let (Some(p), true) = (self.prefs.places, c.fresh) {
            s = format!("{:.*}", p as usize, c.value());
        }
        if self.prefs.group { grouped(&s) } else { s }
    }
}

impl CalcApp {
    fn toggle_group(&mut self) {
        self.prefs.group = !self.prefs.group;
        self.save_prefs();
    }

    fn toggle_rpn(&mut self) {
        self.calc.rpn = !self.calc.rpn;
        self.calc.stack.clear();
        self.calc.pending = None;
        self.calc.expr.clear();
        self.prefs.rpn = self.calc.rpn;
        self.save_prefs();
    }

    /// A choice in the desktop's View menu.
    fn choose(&mut self, id: u32) {
        match id {
            M_HISTORY => {
                self.prefs.history = !self.prefs.history;
                self.save_prefs();
            }
            M_GROUP => self.toggle_group(),
            M_RPN => self.toggle_rpn(),
            id if (M_MODE..M_MODE + 3).contains(&id) => self.set_mode([Mode::Simple, Mode::Scientific, Mode::Programmer][(id - M_MODE) as usize]),
            id if (M_PLACES..M_PLACES + PLACES.len() as u32).contains(&id) => {
                self.prefs.places = PLACES[(id - M_PLACES) as usize];
                self.save_prefs();
            }
            _ => {}
        }
    }
}

impl App for CalcApp {
    fn menus(&self) -> Vec<Menu> {
        let places: Vec<Item> = PLACES.iter().enumerate().map(|(i, v)| Item::new(M_PLACES + i as u32, v.map_or("Automatic".to_string(), |n| n.to_string())).checked(*v == self.prefs.places)).collect();
        let mode = self.calc.mode;
        vec![Menu::new(
            "View",
            vec![
                Item::new(M_MODE, "Simple").key("Ctrl+1").checked(mode == Mode::Simple),
                Item::new(M_MODE + 1, "Scientific").key("Ctrl+2").checked(mode == Mode::Scientific),
                Item::new(M_MODE + 2, "Programmer").key("Ctrl+3").checked(mode == Mode::Programmer),
                Item::sep(),
                Item::new(M_HISTORY, "Show history").checked(self.prefs.history),
                Item::new(M_GROUP, "Thousands separators").checked(self.prefs.group),
                Item::new(M_RPN, "RPN mode").checked(self.calc.rpn),
                Item::parent("Decimal places", places),
            ],
        )]
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        self.choose(id);
        host.redraw = true;
    }

    fn tick(&mut self, host: &mut Host) {
        // the history is kept on disk
        if self.calc.done.len() != self.saved_history {
            self.saved_history = self.calc.done.len();
            save_history(&self.calc.done);
            self.hist_off = 0.0;
        }
        let _ = host;
    }

    fn key(&mut self, key: Key, mods: KeyMods, host: &mut Host) {
        if mods.ctrl {
            match key {
                Key::Char('1') => self.set_mode(Mode::Simple),
                Key::Char('2') => self.set_mode(Mode::Scientific),
                Key::Char('3') => self.set_mode(Mode::Programmer),
                _ => return,
            }
            host.redraw = true;
            return;
        }
        let act = match key {
            Key::Char(c @ '0'..='9') => Act::Digit(c),
            Key::Char(c @ ('a'..='f' | 'A'..='F')) if self.calc.mode == Mode::Programmer && self.calc.base == Base::Hex => Act::Digit(c.to_ascii_uppercase()),
            Key::Char('.' | ',') => Act::Dot,
            Key::Char('+') => Act::Op(Op::Add),
            Key::Char('-') => Act::Op(Op::Sub),
            Key::Char('*' | 'x') => Act::Op(Op::Mul),
            Key::Char('/') => Act::Op(Op::Div),
            Key::Char('^') => Act::Op(Op::Pow),
            Key::Char('(') => Act::Open,
            Key::Char(')') => Act::Close,
            Key::Char('!') => Act::Fun(Fun::Fact),
            Key::Char('%') => Act::Percent,
            Key::Char('r') => Act::Fun(Fun::Sqrt),
            Key::Char('=') | Key::Enter => Act::Equals,
            Key::Char('c' | 'C') | Key::Delete => Act::Clear,
            Key::Backspace => Act::Back,
            Key::Esc => {
                host.quit = true;
                return;
            }
            _ => return,
        };
        self.act(act);
        host.redraw = true;
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        let look = look(ui.dark);
        let dark = ui.dark;
        ui.fill([0.0, 0.0, w, h], 0.0, look.body, 1.0);
        let resizing = chrome::resize_borders(ui, host, size);
        let ink = ui.ink;
        ui.ink = look.head_ink;
        let head = chrome::titlebar(ui, host, w, "");
        // the mode picker and the View menu button live in the header, beside the window's own buttons
        let room = chrome::button_room(host);
        let (lp, rp) = (if room[0] > 0.0 { room[0] + 4.0 } else { 16.0 }, if room[1] > 0.0 { room[1] + 6.0 } else { 16.0 });
        let btn_w = 34.0;
        let seg_w = (w - lp - rp - btn_w - 12.0).clamp(150.0, 330.0);
        let seg = [lp, (head - 26.0) / 2.0, seg_w, 26.0];
        let view_btn = [w - rp - btn_w, (head - 26.0) / 2.0, btn_w, 26.0];
        let mut sel = match self.calc.mode {
            Mode::Simple => 0,
            Mode::Scientific => 1,
            Mode::Programmer => 2,
        };
        let mut new_mode: Option<Mode> = None;
        // with a menu bar on the desktop the modes and options are in its View menu: the header is only the window's own
        let menubar = host.menu_bar;
        let mut on_view = false;
        if !menubar {
            if ui.segmented(seg, &["Simple", "Scientific", "Programmer"], &mut sel) {
                new_mode = Some([Mode::Simple, Mode::Scientific, Mode::Programmer][sel]);
            }
            on_view = ui.hit(view_btn);
            if ui.button(view_btn, "", self.view_open) {
                self.view_open = !self.view_open;
            }
            ui.glyph(view_btn[0] + btn_w / 2.0, view_btn[1] + 13.0, 15.0, "sliders-horizontal", if self.view_open { [1.0; 3] } else { look.head_ink }, 0.9);
            // a press on one of these is not a press on the header (which would start dragging the window)
            if ui.hit(seg) || on_view {
                host.drag = false;
                host.toggle_maximize = false;
            }
        } else {
            self.view_open = false;
        }
        ui.ink = ink;
        let menu_was_open = self.view_open;
        let press_ok = !resizing && ui.mouse[1] > head && !menu_was_open;
        let pad = (w * 0.05).clamp(14.0, 24.0);
        let (mode, hist_on) = (self.calc.mode, self.prefs.history);

        // the window follows the mode: the scientific one wants room for its keys, the history for its list
        if self.sized_for != (mode, hist_on) {
            let (s, m) = wanted_size(mode, hist_on);
            host.set_min_size = Some(m);
            host.set_size = Some(s);
            self.sized_for = (mode, hist_on);
            host.redraw = true;
        }

        let mut pressed: Option<Act> = None;
        let mut toggle_history = false;
        let wide = mode != Mode::Simple;

        let top = head + 14.0;

        // ---- the history, on the left
        let mut mx = pad;
        if hist_on {
            let hp = [pad, top, 220.0, h - top - pad];
            ui.fill(hp, 14.0, look.plate, if dark { 0.7 } else { 0.55 });
            ui.text(hp[0] + 16.0, hp[1] + 26.0, "History", 13.0, true, look.key_ink, 0.9, Align::Left);
            let trash = [hp[0] + hp[2] - 40.0, hp[1] + 8.0, 28.0, 28.0];
            ui.glyph(trash[0] + 14.0, trash[1] + 14.0, 15.0, "trash-2", look.key_ink, if ui.hit(trash) { 1.0 } else { 0.6 });
            if ui.click && ui.hit(trash) && press_ok {
                self.calc.done.clear();
            }
            let list = [hp[0], hp[1] + 44.0, hp[2], hp[3] - 52.0];
            let row = 58.0;
            let total = self.calc.done.len() as f32 * row;
            let max_off = (total - list[3]).max(0.0);
            if ui.hit(list) {
                self.hist_off = (self.hist_off - ui.scroll).clamp(0.0, max_off);
            }
            self.hist_off = self.hist_off.clamp(0.0, max_off);
            // the bar counts from the top, the history from its newest entry at the bottom
            let mut from_top = max_off - self.hist_off;
            if widgets::scrollbar(ui, widgets::bar_track(list), total, list[3], &mut from_top) {
                self.hist_off = (max_off - from_top).clamp(0.0, max_off);
            }
            ui.d.push_clip(list);
            let mut recall: Option<usize> = None;
            for (i, d) in self.calc.done.iter().enumerate().rev() {
                let age = (self.calc.done.len() - 1 - i) as f32;
                let y = list[1] + list[3] - (age + 1.0) * row + self.hist_off;
                if y + row < list[1] || y > list[1] + list[3] {
                    continue;
                }
                let r = [list[0] + 8.0, y, list[2] - 16.0, row];
                if ui.hit(r) && ui.hit(list) {
                    ui.fill(r, 8.0, look.key_ink, 0.10);
                    if ui.click && press_ok {
                        recall = Some(i);
                    }
                }
                let expr = widgets::fit(ui, &d.expr, 11.5, false, list[2] - 32.0);
                ui.text_raw(list[0] + list[2] - 16.0, y + 20.0, &expr, 11.5, false, look.key_ink, 0.6, Align::Right);
                ui.text_raw(list[0] + list[2] - 16.0, y + 44.0, &d.result, 18.0, false, look.key_ink, 1.0, Align::Right);
                ui.fill([list[0] + 14.0, y + row - 1.0, list[2] - 28.0, 1.0], 0.5, look.key_ink, 0.15);
            }
            ui.d.pop_clip();
            if let Some(i) = recall {
                let r = self.calc.done[i].result.clone();
                if r.replace(' ', "").parse::<f64>().is_ok() && self.calc.base == Base::Dec {
                    self.calc.entry = r.replace(' ', "");
                    self.calc.fresh = true;
                    self.calc.error = false;
                }
            }
            mx = pad + 220.0 + 16.0;
        }
        let mw = w - mx - pad;

        // ---- the sizes: the keys come first (round, nearly touching, as on the real thing); what height is left over goes
        // to the display
        let (lcd_gap, below) = (24.0f32, 16.0f32);
        let lcd_h;
        let (gap_x, kw, oval_h, oval_gap, d, pitch);
        if wide {
            let spare = h - top - lcd_gap - pad;
            let p = ((spare - 110.0) / 5.0).clamp(46.0, 66.0);
            pitch = p;
            lcd_h = (spare - 5.0 * p).clamp(104.0, 170.0);
            gap_x = 4.0;
            kw = 0.0;
            oval_h = 0.0;
            oval_gap = 0.0;
            d = 0.0;
        } else {
            gap_x = 4.0;
            kw = (mw - 3.0 * gap_x) / 4.0;
            oval_h = 32.0;
            oval_gap = 10.0;
            let spare = h - top - lcd_gap - (2.0 * oval_h + oval_gap) - below - pad;
            let (mut dd, mut pp) = (kw * 0.94, kw * 0.94 * 1.10);
            if 4.0 * pp + 72.0 > spare {
                let k = ((spare - 72.0) / (4.0 * pp)).max(0.5);
                dd *= k;
                pp *= k;
            }
            d = dd;
            pitch = pp;
            lcd_h = (spare - 4.0 * pp).clamp(72.0, 150.0);
        }

        // ---- the display: the screen takes the accent: a pale tint of it with dark digits in a light desktop, a backlit
        // panel with bright digits in a dark one
        let lcd = [mx, top, mw, lcd_h];
        let acc = ui.accent;
        let (frame, face_top, face_bot, lcd_ink) = if dark {
            (mix([0.02, 0.02, 0.03], acc, 0.18), mix([0.03, 0.04, 0.06], acc, 0.30), mix([0.02, 0.03, 0.05], acc, 0.20), mix(acc, [1.0; 3], 0.45))
        } else {
            let t = mix([0.10, 0.11, 0.12], acc, 0.12);
            (mix([0.60, 0.64, 0.67], acc, 0.30), mix([0.66, 0.67, 0.65], acc, 0.38), mix([0.76, 0.77, 0.74], acc, 0.26), mix(t, [0.0; 3], 0.55))
        };
        ui.fill([lcd[0] - 5.0, lcd[1] - 5.0, lcd[2] + 10.0, lcd[3] + 10.0], 14.0, frame, if dark { 0.9 } else { 0.55 });
        ui.grad(lcd, 10.0, face_top, face_bot, 1.0);
        ui.fill([lcd[0], lcd[1], lcd[2], 3.0], 2.0, [0.0; 3], 0.10);
        let c = &self.calc;
        if !wide {
            ui.text_raw(lcd[0] + lcd[2] - 12.0, lcd[1] + 18.0, "GRAND TOTAL", 10.0, true, lcd_ink, 0.85, Align::Right);
            if c.grand != 0.0 {
                ui.text_raw(lcd[0] + 12.0, lcd[1] + 36.0, "GT", 10.0, true, lcd_ink, 0.7, Align::Left);
            }
        } else {
            // the expression so far, small, above the number
            let ex = c.history();
            let ex: String = if ex.chars().count() > 40 { ex.chars().skip(ex.chars().count() - 40).collect() } else { ex };
            ui.text_raw(lcd[0] + lcd[2] - 12.0, lcd[1] + 18.0, &ex, 12.0, false, lcd_ink, 0.75, Align::Right);
        }
        if c.memory != 0.0 {
            ui.text_raw(lcd[0] + 12.0, lcd[1] + 20.0, "M", 12.0, true, lcd_ink, 0.85, Align::Left);
        }
        let mut tag_y = lcd[1] + 36.0;
        if c.error {
            ui.text_raw(lcd[0] + 12.0, lcd[1] + 52.0, "E", 12.0, true, lcd_ink, 0.85, Align::Left);
        }
        if mode == Mode::Scientific {
            let tags = [if c.degrees { "DEG" } else { "RAD" }, if c.second { "2nd" } else { "" }];
            for t in tags.iter().filter(|t| !t.is_empty()) {
                ui.text_raw(lcd[0] + 12.0, tag_y + 16.0, t, 10.0, true, lcd_ink, 0.7, Align::Left);
                tag_y += 14.0;
            }
        }
        if mode == Mode::Programmer {
            for (i, (name, base)) in [("HEX", Base::Hex), ("DEC", Base::Dec), ("OCT", Base::Oct), ("BIN", Base::Bin)].iter().enumerate() {
                let value = c.in_base(*base);
                let shown: String = if value.len() > 22 { value.chars().skip(value.len() - 22).collect() } else { value };
                let on = c.base == *base;
                ui.text_raw(lcd[0] + 12.0, lcd[1] + 30.0 + i as f32 * 13.0, &format!("{name}  {shown}"), 10.0, on, lcd_ink, if on { 0.95 } else { 0.55 }, Align::Left);
            }
        }
        if self.calc.rpn {
            // the top of the stack
            let st = &self.calc.stack;
            for (i, name) in ["Z", "Y", "X"].iter().enumerate() {
                let at = st.len() as i32 - 3 + i as i32;
                if at >= 0 {
                    ui.text_raw(lcd[0] + 12.0, tag_y + 16.0 + i as f32 * 13.0 - 0.0, &format!("{name}: {}", format_number(st[at as usize])), 10.0, false, lcd_ink, 0.7, Align::Left);
                }
            }
        }
        // the cells: twelve (sixteen on the wide ones); a '.' is a point on the cell before it, a '-' a cell of its own,
        // and a space (the grouping) a half cell
        let cells: usize = if wide { 16 } else { 12 };
        let dh = (lcd[3] * 0.50).min((lcd[2] - 28.0) / (cells as f32 * 0.72 + (cells as f32 / 3.0) * 0.36));
        let (dw, dpitch) = (dh * 0.52, dh * 0.52 + dh * 0.20);
        let shown = if c.error { "Error".to_string() } else { self.display() };
        struct Cell {
            ch: char,
            point: bool,
            gap: bool,
        }
        let mut glyphs: Vec<Cell> = Vec::new();
        let mut gap = false;
        for ch in shown.chars() {
            match ch {
                '.' => {
                    if let Some(last) = glyphs.last_mut() {
                        last.point = true;
                    }
                }
                ' ' => gap = true,
                _ => {
                    let ch = match ch {
                        'e' | 'E' if c.base == Base::Dec => 'E',
                        c2 if c2.is_ascii_digit() || c2 == '-' => c2,
                        'A'..='F' | 'r' | 'o' => ch,
                        _ => '-',
                    };
                    glyphs.push(Cell { ch, point: false, gap: std::mem::take(&mut gap) });
                }
            }
        }
        if glyphs.len() > cells {
            glyphs.truncate(cells);
        }
        let right = lcd[0] + lcd[2] - 16.0;
        let dy = lcd[1] + lcd[3] - 14.0 - dh;
        // the ghosts of the unlit segments, then the number from its right end
        for i in 0..cells {
            digit_cell(ui, right - dw - i as f32 * dpitch - (i / 3) as f32 * dpitch * 0.5 * if self.prefs.group && c.base == Base::Dec { 1.0 } else { 0.0 }, dy, dw, dh, ' ', lcd_ink);
        }
        let mut x = right - dw;
        for cell in glyphs.iter().rev() {
            digit_cell(ui, x, dy, dw, dh, cell.ch, lcd_ink);
            if cell.point {
                ui.fill([x + dw + dh * 0.05, dy + dh - dh * 0.10, dh * 0.10, dh * 0.10], dh * 0.05, lcd_ink, 0.92);
            }
            x -= dpitch + if cell.gap { dpitch * 0.5 } else { 0.0 };
        }

        // ---- the keys
        let keys_top = lcd[1] + lcd[3] + lcd_gap;
        let (ring, shadow) = (look.ring, look.shadow);
        // (the flash lasts a frame: the easing of the key makes it fade after that)
        let flash = self.flash.take();
        let calc = &self.calc;
        let mut key = |ui: &mut Ui<'_>, r: [f32; 4], label: &str, act: Act, face: [f32; 3], text: [f32; 3], size: f32, enabled: bool| {
            if act == Act::Blank {
                return;
            }
            let hov = ui.hit(r) && enabled;
            let wash = ui.ease(10_000 + (r[0] * 7.0 + r[1] * 13.0) as u64, if hov { 1.0 } else { 0.0 }, 20.0);
            let flash_t = ui.ease(30_000 + (r[0] * 7.0 + r[1] * 13.0) as u64, if flash == Some(act) { 1.0 } else { 0.0 }, 28.0);
            if dark {
                key_body_dark(ui, r, face, wash, flash_t, 1.0, 1.0);
            } else {
                key_body_with(ui, r, face, ring, shadow, wash, flash_t);
            }
            ui.text_raw(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 + size * 0.34, label, size, false, text, if enabled { 0.95 } else { 0.3 }, Align::Center);
            if ui.click && hov && press_ok {
                pressed = Some(act);
            }
        };
        let pale = look.face;
        let accent_face = mix(acc, if dark { [0.0; 3] } else { [1.0; 3] }, if dark { 0.15 } else { 0.10 });
        let lit = |act: Act| match act {
            Act::Second => calc.second,
            Act::Base(b) => calc.base == b,
            Act::Op(o) => matches!((calc.pending, o), (Some((_, p)), q) if p == q && calc.fresh && calc.mode == Mode::Simple) || (calc.mode != Mode::Simple && !calc.rpn && calc.fresh && calc.expr.last() == Some(&engine::Tok::Op(o))),
            _ => false,
        };
        if !wide {
            let ovals_top = keys_top;
            let round_top = ovals_top + 2.0 * oval_h + oval_gap + below;
            for (row, keys) in OVALS.iter().enumerate() {
                for (col, (label, act)) in keys.iter().enumerate() {
                    let r = [mx + col as f32 * (kw + gap_x) + kw * 0.01, ovals_top + row as f32 * (oval_h + oval_gap), kw * 0.98, oval_h];
                    let green = *act == Act::Clear;
                    let face = if green { [0.62, 0.84, 0.42] } else { pale };
                    key(ui, r, label, *act, face, if green { [0.20, 0.35, 0.16] } else { look.key_ink }, if label.chars().count() > 2 { 12.5 } else { 15.0 }, true);
                }
            }
            for (row, keys) in KEYS.iter().enumerate() {
                for (col, (label, act)) in keys.iter().enumerate() {
                    let (cx, cy) = (mx + col as f32 * (kw + gap_x) + kw / 2.0, round_top + row as f32 * pitch + pitch / 2.0);
                    let r = [cx - d / 2.0, cy - d / 2.0, d, d];
                    let size = if matches!(act, Act::Op(_) | Act::Equals) { d * 0.42 } else { d * 0.40 };
                    let face = if lit(*act) { accent_face } else { pale };
                    key(ui, r, label, *act, face, if lit(*act) { [1.0; 3] } else { look.key_ink }, size, true);
                }
            }
        } else {
            // the left block (functions) and the right block (the pad), five rows each
            let rkw = (mw * 0.36 - 3.0 * gap_x) / 4.0;
            let right_x = mx + mw - (4.0 * rkw + 3.0 * gap_x);
            let left_w = right_x - mx - 18.0;
            let lkw = (left_w - 5.0 * 6.0) / 6.0;
            let rd = (rkw * 0.94).min(pitch * 0.90);
            let ph = (pitch * 0.74).min(46.0);
            for (row, keys) in ROUND.iter().enumerate() {
                for (col, (label, act)) in keys.iter().enumerate() {
                    let (cx, cy) = (right_x + col as f32 * (rkw + gap_x) + rkw / 2.0, keys_top + row as f32 * pitch + pitch / 2.0);
                    let r = [cx - rd / 2.0, cy - rd / 2.0, rd, rd];
                    let green = *act == Act::Clear;
                    let face = if green { [0.62, 0.84, 0.42] } else if lit(*act) { accent_face } else { pale };
                    let enabled = match act {
                        Act::Digit(dg) => calc.digit_ok(*dg),
                        Act::Dot => calc.base == Base::Dec,
                        _ => true,
                    };
                    let size = if matches!(act, Act::Op(_) | Act::Equals) { rd * 0.42 } else if *label == "AC" { rd * 0.34 } else { rd * 0.40 };
                    key(ui, r, label, *act, face, if green { [0.20, 0.35, 0.16] } else if lit(*act) { [1.0; 3] } else { look.key_ink }, size, enabled);
                }
            }
            let draw_row = |ui: &mut Ui<'_>, row: usize, keys: &[(&str, Act)], key: &mut dyn FnMut(&mut Ui<'_>, [f32; 4], &str, Act, [f32; 3], [f32; 3], f32, bool)| {
                for (col, (label, act)) in keys.iter().enumerate() {
                    let r = [mx + col as f32 * (lkw + 6.0), keys_top + row as f32 * pitch + (pitch - ph) / 2.0, lkw, ph];
                    let on = lit(*act);
                    let text = if on { [1.0; 3] } else { look.key_ink };
                    let enabled = match act {
                        Act::Digit(dg) => calc.digit_ok(*dg),
                        _ => true,
                    };
                    let size = if label.chars().count() > 3 { 11.5 } else { 13.5 };
                    let label = if *act == Act::Word { format!("W{}", calc.word) } else { label.to_string() };
                    key(ui, r, &label, *act, if on { accent_face } else { pale }, text, size, enabled);
                }
            };
            if mode == Mode::Scientific {
                for (row, keys) in scientific_keys(calc.second, calc.degrees).iter().enumerate() {
                    draw_row(ui, row, keys, &mut key);
                }
            } else {
                for (row, keys) in programmer_keys(calc.word).iter().enumerate() {
                    draw_row(ui, row, keys, &mut key);
                }
                // the bit editor: the bits of the number (the low 32 of a long word), a click on one turns it over
                let bits = calc.word.min(32);
                let per_row = if bits > 16 { 16 } else { bits };
                let rows = bits.div_ceil(per_row);
                let plate = [mx, keys_top + 4.0 * pitch + 4.0, left_w, pitch - 8.0];
                ui.grad(plate, 10.0, face_top, face_bot, 1.0);
                let cell_w = (plate[2] - 20.0) / (per_row as f32 + (per_row / 4) as f32 * 0.4);
                let row_h = (plate[3] - 8.0) / rows as f32;
                let value = wrap_bits(calc.value() as i64, calc.word);
                for b in 0..bits {
                    let (rowi, col) = ((bits - 1 - b) / per_row, (bits - 1 - b) % per_row);
                    let x = plate[0] + 10.0 + col as f32 * cell_w + (col / 4) as f32 * cell_w * 0.4;
                    let y = plate[1] + 4.0 + rowi as f32 * row_h;
                    let r = [x, y, cell_w, row_h];
                    let on = value >> b & 1 == 1;
                    let hov = ui.hit(r);
                    if hov {
                        ui.fill([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.0], 4.0, lcd_ink, 0.14);
                    }
                    ui.text_raw(x + cell_w / 2.0, y + row_h / 2.0 + 4.5, if on { "1" } else { "0" }, (row_h * 0.52).min(15.0), on, lcd_ink, if on { 1.0 } else { 0.4 }, Align::Center);
                    if ui.click && hov && press_ok {
                        pressed = Some(Act::Blank);
                        self.calc.flip_bit(b);
                    }
                }
            }
        }
        // ---- the View menu, over everything
        if menu_was_open {
            let places_label = match self.prefs.places {
                Some(n) => format!("Decimal places: {n}"),
                None => "Decimal places: auto".to_string(),
            };
            let items: [(String, bool, bool); 4] = [("Show history".to_string(), self.prefs.history, true), ("Thousands separators".to_string(), self.prefs.group, true), ("RPN mode".to_string(), self.calc.rpn, true), (places_label, false, false)];
            let (mw_, rh) = (250.0, 36.0);
            let panel = [(view_btn[0] + btn_w - mw_).max(8.0), head + 2.0, mw_, items.len() as f32 * rh + 12.0];
            ui.fill([panel[0], panel[1] + 3.0, panel[2], panel[3]], 14.0, [0.0; 3], if dark { 0.5 } else { 0.18 });
            ui.fill(panel, 14.0, if dark { [0.329, 0.329, 0.329] } else { [1.0; 3] }, 1.0);
            ui.fill([panel[0] + 1.5, panel[1] + 1.5, panel[2] - 3.0, panel[3] - 3.0], 12.5, if dark { [0.141, 0.141, 0.141] } else { [0.97, 0.98, 0.99] }, 1.0);
            let mut done = false;
            for (i, (label, on, closes)) in items.iter().enumerate() {
                let r = [panel[0] + 6.0, panel[1] + 6.0 + i as f32 * rh, panel[2] - 12.0, rh];
                let hov = ui.hit(r);
                if hov {
                    ui.fill(r, 9.0, acc, if dark { 0.30 } else { 0.18 });
                }
                if *on {
                    ui.glyph(r[0] + 18.0, r[1] + rh / 2.0, 14.0, "check", look.key_ink, 1.0);
                }
                ui.text(r[0] + 38.0, r[1] + rh / 2.0 + 4.5, label, 13.0, false, look.key_ink, 0.95, Align::Left);
                if ui.click && hov {
                    match i {
                        0 => toggle_history = true,
                        1 => self.toggle_group(),
                        2 => self.toggle_rpn(),
                        _ => {
                            let at = PLACES.iter().position(|p| *p == self.prefs.places).unwrap_or(0);
                            self.prefs.places = PLACES[(at + 1) % PLACES.len()];
                            self.save_prefs();
                        }
                    }
                    done = *closes;
                }
            }
            // a click anywhere else shuts the menu
            if ui.click && !ui.hit(panel) && !on_view {
                done = true;
            }
            if done {
                self.view_open = false;
            }
            host.redraw = true;
        }
        if toggle_history {
            self.prefs.history = !self.prefs.history;
            self.save_prefs();
        }
        if let Some(m) = new_mode {
            self.set_mode(m);
        }
        if let Some(act) = pressed {
            self.act(act);
            host.redraw = true;
        }
    }
}

/// A whole number in a word, as its bits (negative numbers in two's complement).
fn wrap_bits(v: i64, word: u32) -> i64 {
    if word >= 64 { v } else { v & ((1i64 << word) - 1) }
}

fn main() {
    let app = CalcApp::new();
    let (size, min) = wanted_size(app.prefs.mode, app.prefs.history);
    app::run(Config::new("Memrium Calculator", "memrium-calc").size(size.0, size.1).min_size(min.0, min.1).resizable(false).decorations(Decorations::Client), app);
}
