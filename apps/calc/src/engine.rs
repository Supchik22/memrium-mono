//! The calculator itself, independent of how it is drawn: a simple one that works left to right, a scientific one with
//! priorities and brackets, a programmer's with number bases and bit operations, and RPN for those who like a stack.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Simple,
    Scientific,
    Programmer,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Base {
    Hex,
    Dec,
    Oct,
    Bin,
}

impl Base {
    pub fn radix(self) -> u32 {
        match self {
            Base::Hex => 16,
            Base::Dec => 10,
            Base::Oct => 8,
            Base::Bin => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    /// x to the power y
    Pow,
    /// the y-th root of x
    Root,
    /// x times ten to the y (the EE key)
    Ee,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Mod,
}

impl Op {
    pub fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "−",
            Op::Mul => "×",
            Op::Div => "÷",
            Op::Pow => "^",
            Op::Root => "ʸ√",
            Op::Ee => "EE",
            Op::And => "AND",
            Op::Or => "OR",
            Op::Xor => "XOR",
            Op::Shl => "<<",
            Op::Shr => ">>",
            Op::Mod => "MOD",
        }
    }

    /// How tight it binds: a higher number goes first.
    pub fn prec(self) -> u8 {
        match self {
            Op::Or => 1,
            Op::Xor => 2,
            Op::And => 3,
            Op::Shl | Op::Shr => 4,
            Op::Add | Op::Sub => 5,
            Op::Mul | Op::Div | Op::Mod => 6,
            Op::Pow | Op::Root => 7,
            Op::Ee => 8,
        }
    }

    pub fn apply(self, a: f64, b: f64) -> f64 {
        let (x, y) = (a as i64, b as i64);
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => a / b,
            Op::Pow => a.powf(b),
            Op::Root => a.powf(1.0 / b),
            Op::Ee => a * 10f64.powf(b),
            Op::And => (x & y) as f64,
            Op::Or => (x | y) as f64,
            Op::Xor => (x ^ y) as f64,
            Op::Shl => x.checked_shl((y & 63) as u32).unwrap_or(0) as f64,
            Op::Shr => (x >> (y & 63)) as f64,
            Op::Mod => a % b,
        }
    }
}

/// What a key that works on the number on the display alone does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fun {
    Sq,
    Cube,
    Inv,
    Sqrt,
    Cbrt,
    Ln,
    Log10,
    Log2,
    ExpE,
    Exp10,
    Exp2,
    Fact,
    Sin,
    Cos,
    Tan,
    Sinh,
    Cosh,
    Tanh,
    Asin,
    Acos,
    Atan,
    Asinh,
    Acosh,
    Atanh,
    Pi,
    E,
    Rand,
    Not,
}

impl Fun {
    pub fn name(self) -> &'static str {
        match self {
            Fun::Sq => "sqr",
            Fun::Cube => "cube",
            Fun::Inv => "1/",
            Fun::Sqrt => "√",
            Fun::Cbrt => "3√",
            Fun::Ln => "ln",
            Fun::Log10 => "log",
            Fun::Log2 => "log2",
            Fun::ExpE => "e^",
            Fun::Exp10 => "10^",
            Fun::Exp2 => "2^",
            Fun::Fact => "fact",
            Fun::Sin => "sin",
            Fun::Cos => "cos",
            Fun::Tan => "tan",
            Fun::Sinh => "sinh",
            Fun::Cosh => "cosh",
            Fun::Tanh => "tanh",
            Fun::Asin => "asin",
            Fun::Acos => "acos",
            Fun::Atan => "atan",
            Fun::Asinh => "asinh",
            Fun::Acosh => "acosh",
            Fun::Atanh => "atanh",
            Fun::Pi => "π",
            Fun::E => "e",
            Fun::Rand => "rand",
            Fun::Not => "NOT",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tok {
    Num(f64),
    Op(Op),
    Open,
    Close,
}

/// A finished calculation as the history keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub expr: String,
    pub result: String,
}

/// Evaluate a list of tokens with priorities and brackets (a bracket left open is closed at the end). None when the
/// expression is not whole or the answer is not a number.
pub fn eval(tokens: &[Tok]) -> Option<f64> {
    #[derive(Clone, Copy)]
    enum Item {
        Op(Op),
        Open,
    }
    fn reduce(out: &mut Vec<f64>, op: Op) -> Option<()> {
        let b = out.pop()?;
        let a = out.pop()?;
        out.push(op.apply(a, b));
        Some(())
    }
    let (mut out, mut ops): (Vec<f64>, Vec<Item>) = (Vec::new(), Vec::new());
    for t in tokens {
        match *t {
            Tok::Num(v) => out.push(v),
            Tok::Open => ops.push(Item::Open),
            Tok::Close => loop {
                match ops.pop() {
                    Some(Item::Op(o)) => reduce(&mut out, o)?,
                    Some(Item::Open) | None => break,
                }
            },
            Tok::Op(o) => {
                while let Some(Item::Op(top)) = ops.last().copied() {
                    // a power binds to the right: 2^3^2 is 2^(3^2)
                    if top.prec() > o.prec() || (top.prec() == o.prec() && o != Op::Pow) {
                        ops.pop();
                        reduce(&mut out, top)?;
                    } else {
                        break;
                    }
                }
                ops.push(Item::Op(o));
            }
        }
    }
    while let Some(item) = ops.pop() {
        if let Item::Op(o) = item {
            reduce(&mut out, o)?;
        }
    }
    let r = out.pop()?;
    (out.is_empty() && r.is_finite()).then_some(r)
}

pub fn format_number(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.len() > 15 {
        format!("{:e}", v)
    } else {
        s.to_string()
    }
}

/// An integer in a base, in capitals, with a minus sign when it is negative.
pub fn radix_string(i: i64, base: Base) -> String {
    let digits = |mut n: u64| -> String {
        if n == 0 {
            return "0".into();
        }
        let r = base.radix() as u64;
        let mut s = Vec::new();
        while n > 0 {
            s.push(std::char::from_digit((n % r) as u32, base.radix()).unwrap_or('0').to_ascii_uppercase());
            n /= r;
        }
        s.iter().rev().collect()
    };
    if i < 0 { format!("-{}", digits(i.unsigned_abs())) } else { digits(i as u64) }
}

/// A whole number wrapped to a word of `bits` (two's complement), as a programmer's calculator does.
pub fn wrap(v: f64, bits: u32) -> f64 {
    let i = v as i64;
    (match bits {
        8 => i as i8 as i64,
        16 => i as i16 as i64,
        32 => i as i32 as i64,
        _ => i,
    }) as f64
}

/// The calculator.
pub struct Calc {
    /// what is being typed (or the last result), in the current base
    pub entry: String,
    /// the left operand and the operator waiting for the right one (the simple calculator)
    pub pending: Option<(f64, Op)>,
    /// the next digit starts a new number
    pub fresh: bool,
    pub error: bool,
    /// the memory (M+, M−, MRC) and the grand total (what every = has produced since it was last cleared)
    pub memory: f64,
    pub grand: f64,
    /// the last key was MRC / GT: pressed again, it clears
    pub mrc_armed: bool,
    pub gt_armed: bool,
    pub mode: Mode,
    pub base: Base,
    /// the word of the programmer's calculator, in bits
    pub word: u32,
    /// the second set of keys (inverse functions) and degrees instead of radians
    pub second: bool,
    pub degrees: bool,
    /// the expression so far (scientific and programmer)
    pub expr: Vec<Tok>,
    pub rpn: bool,
    pub stack: Vec<f64>,
    /// the calculations finished in this session, oldest first
    pub done: Vec<Done>,
    rng: u64,
}

impl Default for Calc {
    fn default() -> Calc {
        Calc { entry: String::new(), pending: None, fresh: false, error: false, memory: 0.0, grand: 0.0, mrc_armed: false, gt_armed: false, mode: Mode::Simple, base: Base::Dec, word: 64, second: false, degrees: false, expr: Vec::new(), rpn: false, stack: Vec::new(), done: Vec::new(), rng: 0x9e3779b97f4a7c15 }
    }
}

impl Calc {
    pub fn value(&self) -> f64 {
        match self.base {
            Base::Dec => self.entry.parse().unwrap_or(0.0),
            b => {
                let (neg, digits) = match self.entry.strip_prefix('-') {
                    Some(d) => (true, d),
                    None => (false, self.entry.as_str()),
                };
                let v = i64::from_str_radix(digits, b.radix()).unwrap_or(0);
                (if neg { -v } else { v }) as f64
            }
        }
    }

    /// Forget the number and what is pending (the memory, the grand total, the mode and the history stay).
    pub fn reset(&mut self) {
        let keep = Calc { memory: self.memory, grand: self.grand, mode: self.mode, base: self.base, word: self.word, degrees: self.degrees, rpn: self.rpn, done: std::mem::take(&mut self.done), rng: self.rng, ..Calc::default() };
        *self = keep;
    }

    fn record(&mut self, expr: String) {
        let result = self.shown().to_string();
        self.done.push(Done { expr, result });
        if self.done.len() > 200 {
            self.done.remove(0);
        }
    }

    fn max_len(&self) -> usize {
        match self.base {
            Base::Dec => 15,
            Base::Hex => 13,
            Base::Oct => 17,
            Base::Bin => 53,
        }
    }

    /// Can this digit be typed in the base now?
    pub fn digit_ok(&self, d: char) -> bool {
        d.to_digit(16).is_some_and(|n| n < self.base.radix())
    }

    pub fn digit(&mut self, d: char) {
        if self.error {
            self.reset();
        }
        if !self.digit_ok(d) {
            return;
        }
        if self.fresh || self.entry == "0" {
            self.entry.clear();
            self.fresh = false;
        }
        if self.entry.len() < self.max_len() {
            self.entry.push(d.to_ascii_uppercase());
        }
    }

    pub fn dot(&mut self) {
        if self.base != Base::Dec {
            return;
        }
        if self.error {
            self.reset();
        }
        if self.fresh || self.entry.is_empty() {
            self.entry = "0".into();
            self.fresh = false;
        }
        if !self.entry.contains('.') {
            self.entry.push('.');
        }
    }

    pub fn backspace(&mut self) {
        if self.fresh || self.error {
            return;
        }
        self.entry.pop();
        if self.entry == "-" {
            self.entry.clear();
        }
    }

    pub fn clear(&mut self) {
        self.reset();
    }

    pub fn negate(&mut self) {
        if self.error || self.entry.is_empty() || self.value() == 0.0 {
            return;
        }
        if let Some(rest) = self.entry.strip_prefix('-') {
            self.entry = rest.to_string();
        } else {
            self.entry.insert(0, '-');
        }
    }

    pub fn percent(&mut self) {
        if self.error {
            return;
        }
        // "200 + 10 %" means 10 % of 200; on its own it is just a hundredth
        let v = self.value();
        let r = match self.pending {
            Some((a, Op::Add | Op::Sub)) => a * v / 100.0,
            _ => v / 100.0,
        };
        self.set(r);
        self.fresh = true;
    }

    pub fn set(&mut self, v: f64) {
        if !v.is_finite() {
            self.entry = "Error".into();
            self.error = true;
            self.pending = None;
            self.expr.clear();
            return;
        }
        self.entry = match self.base {
            Base::Dec => format_number(v),
            b => radix_string(wrap(v, self.word) as i64, b),
        };
    }

    pub fn sqrt(&mut self) {
        self.function(Fun::Sqrt);
    }

    // ---- the keys that work on the display alone

    pub fn function(&mut self, f: Fun) {
        if self.error {
            return;
        }
        let v = self.value();
        let to_rad = |x: f64| if self.degrees { x.to_radians() } else { x };
        let from_rad = |x: f64| if self.degrees { x.to_degrees() } else { x };
        let r = match f {
            Fun::Sq => v * v,
            Fun::Cube => v * v * v,
            Fun::Inv => 1.0 / v,
            Fun::Sqrt => v.sqrt(),
            Fun::Cbrt => v.cbrt(),
            Fun::Ln => v.ln(),
            Fun::Log10 => v.log10(),
            Fun::Log2 => v.log2(),
            Fun::ExpE => v.exp(),
            Fun::Exp10 => 10f64.powf(v),
            Fun::Exp2 => 2f64.powf(v),
            Fun::Fact => {
                if v < 0.0 || v != v.trunc() || v > 170.0 {
                    f64::NAN
                } else {
                    (1..=v as u64).fold(1.0, |a, n| a * n as f64)
                }
            }
            Fun::Sin => to_rad(v).sin(),
            Fun::Cos => to_rad(v).cos(),
            Fun::Tan => to_rad(v).tan(),
            Fun::Sinh => v.sinh(),
            Fun::Cosh => v.cosh(),
            Fun::Tanh => v.tanh(),
            Fun::Asin => from_rad(v.asin()),
            Fun::Acos => from_rad(v.acos()),
            Fun::Atan => from_rad(v.atan()),
            Fun::Asinh => v.asinh(),
            Fun::Acosh => v.acosh(),
            Fun::Atanh => v.atanh(),
            Fun::Pi => std::f64::consts::PI,
            Fun::E => std::f64::consts::E,
            Fun::Rand => {
                self.rng ^= self.rng << 13;
                self.rng ^= self.rng >> 7;
                self.rng ^= self.rng << 17;
                (self.rng >> 11) as f64 / (1u64 << 53) as f64
            }
            Fun::Not => wrap(!(v as i64) as f64, self.word),
        };
        let constant = matches!(f, Fun::Pi | Fun::E | Fun::Rand);
        let text = format!("{}({})", f.name(), self.shown());
        // in RPN a result takes the place of the number it came from
        let on_stack = self.rpn && self.fresh && !self.stack.is_empty() && !constant;
        self.set(r);
        if !self.error && !constant {
            self.record(text);
        }
        if on_stack && !self.error {
            self.stack.pop();
            self.stack.push(r);
        }
        self.fresh = true;
    }

    // ---- the memory and the grand total

    /// M+ (`1.0`) and M− (`-1.0`): add the number on the display to the memory, or take it away.
    pub fn memory_add(&mut self, sign: f64) {
        if self.error {
            return;
        }
        self.memory += sign * self.value();
        self.fresh = true;
    }

    /// MRC: the memory onto the display; pressed again straight away, the memory is cleared.
    pub fn memory_recall(&mut self) {
        if self.error {
            return;
        }
        if self.mrc_armed {
            self.memory = 0.0;
            self.mrc_armed = false;
        } else {
            let m = self.memory;
            self.set(m);
            self.fresh = true;
            self.mrc_armed = true;
        }
    }

    pub fn grand_total(&mut self) {
        if self.error {
            return;
        }
        if self.gt_armed {
            self.grand = 0.0;
            self.gt_armed = false;
        } else {
            let g = self.grand;
            self.set(g);
            self.fresh = true;
            self.gt_armed = true;
        }
    }

    // ---- operators

    pub fn operator(&mut self, op: Op) {
        if self.error {
            return;
        }
        if self.rpn {
            return self.rpn_operator(op);
        }
        if self.mode != Mode::Simple {
            return self.expr_operator(op);
        }
        if let (Some((a, prev)), false) = (self.pending, self.fresh) {
            self.set(prev.apply(a, self.value()));
            if self.error {
                return;
            }
        }
        self.pending = Some((self.value(), op));
        self.fresh = true;
    }

    fn expr_operator(&mut self, op: Op) {
        match (self.expr.last(), self.fresh) {
            // another operator straight after one: it replaces it
            (Some(Tok::Op(_)), true) => {
                self.expr.pop();
            }
            // after a bracket the number is the bracket's
            (Some(Tok::Close), true) => {}
            _ => {
                let v = self.value();
                self.expr.push(Tok::Num(v));
            }
        }
        self.expr.push(Tok::Op(op));
        self.fresh = true;
    }

    pub fn open(&mut self) {
        if self.error || self.mode == Mode::Simple {
            return;
        }
        self.expr.push(Tok::Open);
        self.fresh = true;
        self.entry = "0".into();
    }

    pub fn close(&mut self) {
        if self.error || self.mode == Mode::Simple {
            return;
        }
        let open = self.expr.iter().filter(|t| **t == Tok::Open).count();
        let closed = self.expr.iter().filter(|t| **t == Tok::Close).count();
        if open <= closed {
            return;
        }
        if !(self.fresh && self.expr.last() == Some(&Tok::Close)) {
            let v = self.value();
            self.expr.push(Tok::Num(v));
        }
        self.expr.push(Tok::Close);
        // what the bracket comes to, on the display
        let mut depth = 0;
        let mut start = 0;
        for (i, t) in self.expr.iter().enumerate().rev() {
            match t {
                Tok::Close => depth += 1,
                Tok::Open => {
                    depth -= 1;
                    if depth == 0 {
                        start = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(v) = eval(&self.expr[start..]) {
            self.set(v);
        }
        self.fresh = true;
    }

    /// The expression so far as text: `2 + (3 × `.
    pub fn expr_text(&self) -> String {
        let mut s = String::new();
        for t in &self.expr {
            match t {
                Tok::Num(v) => s.push_str(&format_number(*v)),
                Tok::Op(o) => {
                    s.push(' ');
                    s.push_str(o.symbol());
                    s.push(' ');
                }
                Tok::Open => s.push('('),
                Tok::Close => s.push(')'),
            }
        }
        s
    }

    pub fn equals(&mut self) {
        if self.error {
            return;
        }
        if self.rpn {
            return self.enter();
        }
        if self.mode != Mode::Simple {
            if self.expr.is_empty() {
                return;
            }
            if !(self.fresh && self.expr.last() == Some(&Tok::Close)) {
                let v = self.value();
                self.expr.push(Tok::Num(v));
            }
            let text = self.expr_text();
            match eval(&self.expr) {
                Some(v) => {
                    self.set(if self.mode == Mode::Programmer { wrap(v, self.word) } else { v });
                    self.record(text);
                    self.grand += self.value();
                }
                None => {
                    self.entry = "Error".into();
                    self.error = true;
                }
            }
            self.expr.clear();
            self.fresh = true;
            return;
        }
        if let Some((a, op)) = self.pending.take() {
            let rhs = self.shown().to_string();
            self.set(op.apply(a, self.value()));
            if !self.error {
                self.grand += self.value();
                self.record(format!("{} {} {}", format_number(a), op.symbol(), rhs));
            }
            self.fresh = true;
        }
    }

    // ---- RPN

    /// ENTER: the number on the display goes on the stack.
    pub fn enter(&mut self) {
        if self.error {
            return;
        }
        let v = self.value();
        self.stack.push(v);
        self.fresh = true;
    }

    fn rpn_operator(&mut self, op: Op) {
        if !self.fresh {
            let v = self.value();
            self.stack.push(v);
        }
        if self.stack.len() < 2 {
            self.fresh = true;
            return;
        }
        let (y, x) = (self.stack.pop().unwrap_or(0.0), self.stack.pop().unwrap_or(0.0));
        let r = op.apply(x, y);
        self.set(r);
        if !self.error {
            self.record(format!("{} {} {}", format_number(x), op.symbol(), format_number(y)));
            self.stack.push(r);
        }
        self.fresh = true;
    }

    // ---- modes, bases

    pub fn set_mode(&mut self, mode: Mode) {
        if mode == self.mode {
            return;
        }
        let v = self.value();
        self.mode = mode;
        self.pending = None;
        self.expr.clear();
        if mode != Mode::Programmer && self.base != Base::Dec {
            self.base = Base::Dec;
            self.set(v);
        }
        self.fresh = true;
    }

    pub fn set_base(&mut self, base: Base) {
        if base == self.base || self.error {
            return;
        }
        let v = if self.entry.is_empty() { 0.0 } else { self.value() };
        self.base = base;
        self.set(v);
        self.fresh = true;
    }

    pub fn cycle_word(&mut self) {
        self.word = match self.word {
            8 => 16,
            16 => 32,
            32 => 64,
            _ => 8,
        };
        let v = wrap(self.value(), self.word);
        self.set(v);
    }

    pub fn flip_bit(&mut self, bit: u32) {
        let v = self.value() as i64 ^ (1i64 << bit.min(62));
        self.set(wrap(v as f64, self.word));
        self.fresh = true;
    }

    /// The value in any base, for the programmer's readouts.
    pub fn in_base(&self, base: Base) -> String {
        radix_string(wrap(self.value(), self.word) as i64, base)
    }

    /// The small line above the number: `12 ×` while the second operand is typed, or the expression so far.
    pub fn history(&self) -> String {
        if self.mode != Mode::Simple && !self.expr.is_empty() {
            return self.expr_text();
        }
        match self.pending {
            Some((a, op)) => format!("{} {}", format_number(a), op.symbol()),
            None => String::new(),
        }
    }

    pub fn shown(&self) -> &str {
        if self.entry.is_empty() {
            "0"
        } else {
            &self.entry
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(c: &mut Calc, keys: &str) {
        for k in keys.chars() {
            match k {
                '0'..='9' | 'A'..='F' => c.digit(k),
                '.' => c.dot(),
                '+' => c.operator(Op::Add),
                '-' => c.operator(Op::Sub),
                '*' => c.operator(Op::Mul),
                '/' => c.operator(Op::Div),
                '^' => c.operator(Op::Pow),
                '(' => c.open(),
                ')' => c.close(),
                '=' => c.equals(),
                '%' => c.percent(),
                'n' => c.negate(),
                _ => {}
            }
        }
    }

    fn sci() -> Calc {
        Calc { mode: Mode::Scientific, ..Calc::default() }
    }

    #[test]
    fn arithmetic() {
        let mut c = Calc::default();
        press(&mut c, "12+30=");
        assert_eq!(c.shown(), "42");
        press(&mut c, "*2=");
        assert_eq!(c.shown(), "84");
    }

    #[test]
    fn chained_operators_evaluate_left_to_right() {
        let mut c = Calc::default();
        press(&mut c, "2+3*4=");
        assert_eq!(c.shown(), "20");
    }

    #[test]
    fn decimals_and_division() {
        let mut c = Calc::default();
        press(&mut c, "1/4=");
        assert_eq!(c.shown(), "0.25");
        press(&mut c, "+0.5=");
        assert_eq!(c.shown(), "0.75");
    }

    #[test]
    fn divide_by_zero_is_an_error_until_cleared() {
        let mut c = Calc::default();
        press(&mut c, "5/0=");
        assert_eq!(c.shown(), "Error");
        press(&mut c, "7");
        assert_eq!(c.shown(), "7");
    }

    #[test]
    fn percent_of_the_left_operand() {
        let mut c = Calc::default();
        press(&mut c, "200+10%=");
        assert_eq!(c.shown(), "220");
    }

    #[test]
    fn negate_and_backspace() {
        let mut c = Calc::default();
        press(&mut c, "123n");
        assert_eq!(c.shown(), "-123");
        c.backspace();
        c.backspace();
        c.backspace();
        assert_eq!(c.shown(), "0");
    }

    #[test]
    fn the_memory_adds_subtracts_recalls_and_clears() {
        let mut c = Calc::default();
        press(&mut c, "5");
        c.memory_add(1.0);
        press(&mut c, "3");
        c.memory_add(1.0);
        press(&mut c, "1");
        c.memory_add(-1.0);
        c.memory_recall();
        assert_eq!(c.shown(), "7");
        c.mrc_armed = true;
        c.memory_recall();
        assert_eq!(c.memory, 0.0);
    }

    #[test]
    fn the_grand_total_adds_up_the_results() {
        let mut c = Calc::default();
        press(&mut c, "2+3=");
        c.clear();
        press(&mut c, "4*5=");
        c.clear();
        c.grand_total();
        assert_eq!(c.shown(), "25");
        c.gt_armed = true;
        c.grand_total();
        assert_eq!(c.grand, 0.0);
    }

    #[test]
    fn square_root_and_its_error() {
        let mut c = Calc::default();
        press(&mut c, "144");
        c.sqrt();
        assert_eq!(c.shown(), "12");
        c.fresh = false;
        c.entry = "-4".into();
        c.sqrt();
        assert_eq!(c.shown(), "Error");
    }

    #[test]
    fn the_scientific_one_has_priorities() {
        let mut c = sci();
        press(&mut c, "2+3*4=");
        assert_eq!(c.shown(), "14");
        press(&mut c, "2^3^2=");
        assert_eq!(c.shown(), "512");
    }

    #[test]
    fn brackets_group_and_are_closed_at_the_end() {
        let mut c = sci();
        press(&mut c, "(2+3)*4=");
        assert_eq!(c.shown(), "20");
        press(&mut c, "2*(3+4=");
        assert_eq!(c.shown(), "14");
        press(&mut c, "(1+2)*(3+4)=");
        assert_eq!(c.shown(), "21");
    }

    #[test]
    fn functions_work_on_the_display() {
        let mut c = sci();
        press(&mut c, "5");
        c.function(Fun::Fact);
        assert_eq!(c.shown(), "120");
        c.function(Fun::Sq);
        assert_eq!(c.shown(), "14400");
        c.degrees = true;
        press(&mut c, "30");
        c.function(Fun::Sin);
        assert!((c.value() - 0.5).abs() < 1e-9);
        c.function(Fun::Asin);
        assert!((c.value() - 30.0).abs() < 1e-9);
        c.entry = "0".into();
        c.function(Fun::Inv);
        assert_eq!(c.shown(), "Error");
    }

    #[test]
    fn a_history_is_kept_of_what_was_done() {
        let mut c = sci();
        press(&mut c, "2+3=");
        assert_eq!(c.done.last().map(|d| (d.expr.as_str(), d.result.as_str())), Some(("2 + 3", "5")));
        let mut s = Calc::default();
        press(&mut s, "7*6=");
        assert_eq!(s.done.last().map(|d| d.result.as_str()), Some("42"));
    }

    #[test]
    fn the_programmer_one_counts_in_bases_and_does_bits() {
        let mut c = Calc { mode: Mode::Programmer, ..Calc::default() };
        press(&mut c, "255");
        c.set_base(Base::Hex);
        assert_eq!(c.shown(), "FF");
        assert!(!c.digit_ok('G'));
        c.set_base(Base::Bin);
        assert_eq!(c.shown(), "11111111");
        c.set_base(Base::Dec);
        press(&mut c, "12");
        c.operator(Op::And);
        press(&mut c, "10");
        c.equals();
        assert_eq!(c.shown(), "8");
        press(&mut c, "1");
        c.operator(Op::Shl);
        press(&mut c, "4");
        c.equals();
        assert_eq!(c.shown(), "16");
    }

    #[test]
    fn a_word_wraps_like_the_hardware() {
        assert_eq!(wrap(200.0, 8), -56.0);
        assert_eq!(wrap(70000.0, 16), 4464.0);
        let mut c = Calc { mode: Mode::Programmer, word: 8, ..Calc::default() };
        press(&mut c, "127");
        c.operator(Op::Add);
        press(&mut c, "1");
        c.equals();
        assert_eq!(c.shown(), "-128");
        assert_eq!(radix_string(-255, Base::Hex), "-FF");
    }

    #[test]
    fn a_bit_can_be_flipped() {
        let mut c = Calc { mode: Mode::Programmer, ..Calc::default() };
        press(&mut c, "5");
        c.flip_bit(1);
        assert_eq!(c.shown(), "7");
        c.flip_bit(0);
        assert_eq!(c.shown(), "6");
    }

    #[test]
    fn rpn_works_on_a_stack() {
        let mut c = Calc { rpn: true, ..Calc::default() };
        press(&mut c, "3");
        c.enter();
        press(&mut c, "4");
        c.operator(Op::Add);
        assert_eq!(c.shown(), "7");
        press(&mut c, "5");
        c.operator(Op::Mul);
        assert_eq!(c.shown(), "35");
        assert_eq!(c.stack, vec![35.0]);
    }

    #[test]
    fn switching_modes_leaves_a_number_in_decimal() {
        let mut c = Calc { mode: Mode::Programmer, ..Calc::default() };
        press(&mut c, "255");
        c.set_base(Base::Hex);
        c.set_mode(Mode::Scientific);
        assert_eq!(c.shown(), "255");
        assert_eq!(c.base, Base::Dec);
    }

    #[test]
    fn the_evaluator_refuses_nonsense() {
        assert_eq!(eval(&[Tok::Op(Op::Add)]), None);
        assert_eq!(eval(&[Tok::Num(1.0), Tok::Op(Op::Div), Tok::Num(0.0)]), None);
        assert_eq!(eval(&[Tok::Open, Tok::Num(2.0), Tok::Op(Op::Mul), Tok::Num(3.0)]), Some(6.0));
    }
}
