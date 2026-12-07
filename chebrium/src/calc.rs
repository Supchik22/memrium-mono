//! Arithmetic typed into a number field: `5+5`, `5/8`, `(2+3)*4`, `2^10`, `sqrt(2)`, `pi*2`, `-3,5*2`.
//!
//! [`eval`] works out such a line. The operators are `+ - * / % ^` (also `×`, `·`, `÷`, `**`), brackets nest, a minus or
//! a plus may stand before a number, and `^` groups to the right (`2^3^2` is 2^9). A number takes a point or a comma as
//! its decimal mark (`3,5` is 3.5) and an exponent (`1e3`); spaces are ignored. The names are `pi`, `π`, `e`, `tau` and
//! the functions `sqrt abs sin cos tan asin acos atan ln log log2 exp floor ceil round min max pow` (degrees are not
//! guessed: the angles are radians). A number written before a bracket or a name multiplies it (`2(3+4)`, `2pi`).

/// The value of `text`, or None when it is not a whole expression or the result is not a finite number.
pub fn eval(text: &str) -> Option<f64> {
    let toks = lex(text)?;
    let mut p = Parser { toks, at: 0 };
    let v = p.expr()?;
    (p.at == p.toks.len() && v.is_finite()).then_some(v)
}

/// [`eval`] of what a number field holds: `unit` (the field's own, as shown after the number) may follow the expression.
pub fn eval_field(text: &str, unit: &str) -> Option<f64> {
    let t = text.trim();
    let u = unit.trim();
    let t = if u.is_empty() { t } else { t.strip_suffix(u).unwrap_or(t) };
    eval(t)
}

/// Does `text` hold arithmetic, not just a number (a field shows the result beside it while it is being typed)?
pub fn is_expression(text: &str) -> bool {
    match lex(text.trim()) {
        Some(toks) => toks.len() > 1 && !(toks.len() == 2 && matches!(toks[0], Tok::Op('-') | Tok::Op('+'))) && eval(text).is_some(),
        None => false,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Op(char),
    Open,
    Close,
    Comma,
}

fn lex(text: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\u{a0}' | '\u{2009}' | '\u{202f}' => i += 1,
            '0'..='9' | '.' => {
                // a comma between digits is a decimal mark (but in a function's brackets, where it separates arguments)
                let start = i;
                let mut s = String::new();
                while i < chars.len() {
                    let d = chars[i];
                    if d.is_ascii_digit() || d == '.' {
                        s.push(d);
                    } else if d == ',' && i > start && chars[i - 1].is_ascii_digit() && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()) && !in_call(&out) {
                        s.push('.');
                    } else if (d == 'e' || d == 'E') && !s.is_empty() && (chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()) || chars.get(i + 1).is_some_and(|n| *n == '-' || *n == '+') && chars.get(i + 2).is_some_and(|n| n.is_ascii_digit())) {
                        s.push('e');
                        if chars[i + 1] == '-' || chars[i + 1] == '+' {
                            i += 1;
                            s.push(chars[i]);
                        }
                    } else {
                        break;
                    }
                    i += 1;
                }
                out.push(Tok::Num(s.parse().ok()?));
            }
            ',' | ';' => {
                out.push(Tok::Comma);
                i += 1;
            }
            '+' | '-' | '−' | '/' | '÷' | '%' | '^' | '×' | '·' => {
                out.push(Tok::Op(match c {
                    '−' => '-',
                    '÷' => '/',
                    '×' | '·' => '*',
                    o => o,
                }));
                i += 1;
            }
            '*' => {
                // `**` is a power, as in many languages
                if chars.get(i + 1) == Some(&'*') {
                    out.push(Tok::Op('^'));
                    i += 2;
                } else {
                    out.push(Tok::Op('*'));
                    i += 1;
                }
            }
            '(' | '[' => {
                out.push(Tok::Open);
                i += 1;
            }
            ')' | ']' => {
                out.push(Tok::Close);
                i += 1;
            }
            'π' => {
                out.push(Tok::Name("pi".into()));
                i += 1;
            }
            c if c.is_alphabetic() => {
                let mut s = String::new();
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    s.push(chars[i].to_ascii_lowercase());
                    i += 1;
                }
                out.push(Tok::Name(s));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Inside the brackets of a function call (there a comma separates arguments, so it is not a decimal mark).
fn in_call(toks: &[Tok]) -> bool {
    let mut depth = 0i32;
    for (k, t) in toks.iter().enumerate().rev() {
        match t {
            Tok::Close => depth += 1,
            Tok::Open if depth > 0 => depth -= 1,
            Tok::Open => return k > 0 && matches!(toks[k - 1], Tok::Name(_)),
            _ => {}
        }
    }
    false
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at).cloned();
        if t.is_some() {
            self.at += 1;
        }
        t
    }

    // expr := term (('+' | '-') term)*
    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(Tok::Op(o @ ('+' | '-'))) = self.peek().cloned() {
            self.at += 1;
            let r = self.term()?;
            v = if o == '+' { v + r } else { v - r };
        }
        Some(v)
    }

    // term := unary (('*' | '/' | '%') unary | a bracket or a name right after: implied '*')*
    fn term(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            match self.peek().cloned() {
                Some(Tok::Op(o @ ('*' | '/' | '%'))) => {
                    self.at += 1;
                    let r = self.unary()?;
                    v = match o {
                        '*' => v * r,
                        '/' => v / r,
                        _ => v % r,
                    };
                }
                Some(Tok::Open) | Some(Tok::Name(_)) => v *= self.power()?,
                _ => return Some(v),
            }
        }
    }

    // unary := ('-' | '+') unary | power
    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.at += 1;
                Some(-self.unary()?)
            }
            Some(Tok::Op('+')) => {
                self.at += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    // power := atom ('^' unary)?   (right-grouping, and -2^2 is -(2^2))
    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.at += 1;
            let e = self.unary()?;
            return Some(base.powf(e));
        }
        Some(base)
    }

    fn atom(&mut self) -> Option<f64> {
        match self.next()? {
            Tok::Num(v) => Some(v),
            Tok::Open => {
                let v = self.expr()?;
                // a bracket left open at the end is closed (`(2+3` while typing)
                match self.next() {
                    Some(Tok::Close) | None => Some(v),
                    _ => None,
                }
            }
            Tok::Name(n) => {
                let constant = match n.as_str() {
                    "pi" => Some(std::f64::consts::PI),
                    "tau" => Some(std::f64::consts::TAU),
                    "e" => Some(std::f64::consts::E),
                    _ => None,
                };
                if let Some(c) = constant {
                    return Some(c);
                }
                // a function: its arguments in brackets, or one atom right after it (`sqrt 2`)
                let args = if let Some(Tok::Open) = self.peek() {
                    self.at += 1;
                    let mut args = vec![self.expr()?];
                    while let Some(Tok::Comma) = self.peek() {
                        self.at += 1;
                        args.push(self.expr()?);
                    }
                    match self.next() {
                        Some(Tok::Close) | None => {}
                        _ => return None,
                    }
                    args
                } else {
                    vec![self.unary()?]
                };
                let one = |f: fn(f64) -> f64| (args.len() == 1).then(|| f(args[0]));
                match n.as_str() {
                    "sqrt" => one(f64::sqrt),
                    "abs" => one(f64::abs),
                    "sin" => one(f64::sin),
                    "cos" => one(f64::cos),
                    "tan" => one(f64::tan),
                    "asin" => one(f64::asin),
                    "acos" => one(f64::acos),
                    "atan" => one(f64::atan),
                    "ln" => one(f64::ln),
                    "log" | "lg" => one(f64::log10),
                    "log2" => one(f64::log2),
                    "exp" => one(f64::exp),
                    "floor" => one(f64::floor),
                    "ceil" => one(f64::ceil),
                    "round" => one(f64::round),
                    "min" if !args.is_empty() => Some(args.iter().copied().fold(f64::INFINITY, f64::min)),
                    "max" if !args.is_empty() => Some(args.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
                    "pow" if args.len() == 2 => Some(args[0].powf(args[1])),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn the_four_operations_keep_their_order() {
        assert!(close(eval("5+5"), 10.0));
        assert!(close(eval("5/8"), 0.625));
        assert!(close(eval("2+3*4"), 14.0));
        assert!(close(eval("(2+3)*4"), 20.0));
        assert!(close(eval("10 - 4 - 3"), 3.0));
        assert!(close(eval("100/10/5"), 2.0));
        assert!(close(eval("7 % 3"), 1.0));
    }

    #[test]
    fn powers_signs_and_other_marks() {
        assert!(close(eval("2^10"), 1024.0));
        assert!(close(eval("2**3"), 8.0));
        assert!(close(eval("2^3^2"), 512.0));
        assert!(close(eval("-2^2"), -4.0));
        assert!(close(eval("-(3+2)"), -5.0));
        assert!(close(eval("3 × 4 ÷ 2"), 6.0));
        assert!(close(eval("5 − 7"), -2.0));
        assert!(close(eval("--3"), 3.0));
    }

    #[test]
    fn a_comma_between_digits_is_a_decimal_mark() {
        assert!(close(eval("3,5*2"), 7.0));
        assert!(close(eval("0.25+0,25"), 0.5));
        assert!(close(eval("1e3/4"), 250.0));
        assert!(close(eval("2.5e-1"), 0.25));
        assert!(close(eval("max(1,5, 2)"), 5.0), "inside a call the comma separates (1 and 5, not 1.5)");
    }

    #[test]
    fn names_functions_and_implied_multiplication() {
        assert!(close(eval("pi"), std::f64::consts::PI));
        assert!(close(eval("2pi"), std::f64::consts::TAU));
        assert!(close(eval("2(3+4)"), 14.0));
        assert!(close(eval("sqrt(16)+abs(-2)"), 6.0));
        assert!(close(eval("sqrt 9"), 3.0));
        assert!(close(eval("min(4, 2, 8)"), 2.0));
        assert!(close(eval("pow(2, 5)"), 32.0));
        assert!(close(eval("round(2.6)"), 3.0));
        assert!(close(eval("(2+3"), 5.0), "an unclosed bracket at the end is closed");
    }

    #[test]
    fn nonsense_and_infinity_give_nothing() {
        for bad in ["", "5+", "*3", "2 3", "abc", "1/0", "sqrt(-1)", "(", "5$", "max()"] {
            assert_eq!(eval(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_field_strips_its_unit_and_knows_arithmetic_from_a_number() {
        assert!(close(eval_field("12 px", "px"), 12.0));
        assert!(close(eval_field("50+25%", "%"), 75.0));
        assert!(close(eval_field("40/2", " ms"), 20.0));
        assert!(is_expression("5+5"));
        assert!(is_expression("sqrt 2"));
        assert!(!is_expression("42"));
        assert!(!is_expression("-3"));
        assert!(!is_expression("5+"));
    }
}
