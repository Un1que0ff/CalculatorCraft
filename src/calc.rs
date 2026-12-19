//! The calculator's input: what each button does to the expression.

use crate::engine::{self, AngleMode, CalcResult, EvalCtx};
use crate::format::plain_number;
use crate::layout::Action;

/// A finished calculation (goes into the history).
pub struct Done {
    pub expr: String,
    pub value: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Calc {
    /// The expression being typed, in plain form ("12*3+sqrt(2)").
    pub expr: String,
    /// Result of the last "=", shown big until you type again.
    pub result: Option<CalcResult>,
    /// The expression that gave `result`.
    pub last_expr: String,
    pub ans: f64,
    pub mem: f64,
    pub angle: AngleMode,
    undo: Vec<(String, Option<CalcResult>, String)>,
}

fn is_op(c: char) -> bool {
    matches!(c, '+' | '-' | '*' | '/' | '^')
}

impl Calc {
    pub fn ctx(&self) -> EvalCtx {
        EvalCtx { angle: self.angle, ans: self.ans, mem: self.mem }
    }

    pub fn showing_result(&self) -> bool {
        self.result.is_some()
    }

    /// Live result while typing (None when the expression is unfinished).
    pub fn preview(&self) -> Option<f64> {
        if self.expr.is_empty() {
            return None;
        }
        let mut e = self.expr.trim_end_matches(|c: char| is_op(c) || c == '(').to_string();
        if e.is_empty() {
            return None;
        }
        // Do not preview a lone number: it would just repeat it.
        if e.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        // Unclosed parentheses are fine (the engine closes them).
        while e.ends_with(',') {
            e.pop();
        }
        engine::evaluate(&e, &self.ctx()).ok()
    }

    /// The number the display stands for right now (to copy, save, convert).
    pub fn current_value(&self) -> Option<f64> {
        match &self.result {
            Some(Ok(v)) => Some(*v),
            Some(Err(_)) => None,
            // A number too big to hold ("9E999") is not a value.
            None => self.preview().or_else(|| self.expr.parse().ok()).filter(|v: &f64| v.is_finite()),
        }
    }

    fn snapshot(&mut self) {
        self.undo.push((self.expr.clone(), self.result.clone(), self.last_expr.clone()));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self) {
        if let Some((e, r, l)) = self.undo.pop() {
            self.expr = e;
            self.result = r;
            self.last_expr = l;
        }
    }

    /// After "=": continue from the answer (for operators) or start fresh (for digits).
    fn leave_result(&mut self, continue_with_answer: bool) {
        if let Some(r) = self.result.take() {
            self.expr = match (continue_with_answer, r) {
                (true, Ok(v)) => plain_number(v),
                _ => String::new(),
            };
        }
    }

    fn last(&self) -> Option<char> {
        self.expr.chars().last()
    }

    /// Start index of the number at the end of the expression.
    fn last_number_start(&self) -> Option<usize> {
        let b = self.expr.as_bytes();
        let mut i = b.len();
        while i > 0 && (b[i - 1].is_ascii_digit() || b[i - 1] == b'.' || b[i - 1] == b'E' || ((b[i - 1] == b'-' || b[i - 1] == b'+') && i >= 2 && b[i - 2] == b'E')) {
            i -= 1;
        }
        if i == b.len() { None } else { Some(i) }
    }

    fn open_parens(&self) -> i32 {
        self.expr.chars().fold(0, |n, c| match c {
            '(' => n + 1,
            ')' => n - 1,
            _ => n,
        })
    }

    fn push_operator(&mut self, op: char) {
        self.leave_result(true);
        match self.last() {
            None => {
                if op == '-' {
                    self.expr.push('-');
                } else {
                    self.expr = format!("{}{op}", plain_number(self.ans));
                }
            }
            Some('(') => {
                if op == '-' {
                    self.expr.push('-');
                }
            }
            Some(c) if is_op(c) => {
                // A minus after × ÷ ^ makes a negative number; otherwise replace.
                if op == '-' && matches!(c, '*' | '/' | '^') {
                    self.expr.push('-');
                } else {
                    // Replace the operator (and a "×−" pair).
                    self.expr.pop();
                    if let Some(p) = self.last() {
                        if is_op(p) {
                            self.expr.pop();
                        }
                    }
                    if self.expr.is_empty() && op != '-' {
                        self.expr = "0".into();
                    }
                    self.expr.push(op);
                }
            }
            Some(_) => self.expr.push(op),
        }
    }

    fn push_text(&mut self, text: &str) {
        self.leave_result(false);
        self.expr.push_str(text);
    }

    /// Apply a function to the answer right after "=" (30 = sin → sin(30) = 0.5).
    fn wrap_result(&mut self, before: &str, after: &str) -> Option<Done> {
        if let Some(Ok(v)) = self.result {
            self.result = None;
            self.expr = format!("{before}{}{after}", plain_number(v));
            return self.equals();
        }
        None
    }

    pub fn equals(&mut self) -> Option<Done> {
        if self.result.is_some() || self.expr.is_empty() {
            return None;
        }
        let mut e = self.expr.clone();
        // Close what is open, drop a dangling operator.
        while e.ends_with(|c: char| is_op(c)) {
            e.pop();
        }
        let r = engine::evaluate(&e, &self.ctx());
        self.last_expr = e.clone();
        match r {
            Ok(v) => {
                self.ans = v;
                self.result = Some(Ok(v));
                Some(Done { expr: e, value: v })
            }
            Err(err) => {
                self.result = Some(Err(err));
                None
            }
        }
    }

    /// Press a button. Returns a finished calculation for the history.
    pub fn press(&mut self, a: &Action) -> Option<Done> {
        use Action::*;
        if !matches!(a, Undo | Copy | SaveNumber | PrecisionCycle | AngleCycle | MemClear | MemAdd | MemSub | MemStore) {
            self.snapshot();
        }
        match a {
            Digit(d) => {
                self.leave_result(false);
                if self.last() == Some(')') || self.last() == Some('%') {
                    self.expr.push('*');
                }
                // "0" then "5" → "5", not "05"
                if let Some(s) = self.last_number_start() {
                    if &self.expr[s..] == "0" {
                        self.expr.pop();
                    }
                }
                self.expr.push(char::from(b'0' + d.min(&9)));
            }
            DoubleZero => {
                self.leave_result(false);
                if self.last_number_start().is_some_and(|s| &self.expr[s..] != "0") {
                    self.expr.push_str("00");
                }
            }
            Dot => {
                self.leave_result(false);
                match self.last_number_start() {
                    Some(s) if self.expr[s..].contains('.') || self.expr[s..].contains('E') => {}
                    Some(_) => self.expr.push('.'),
                    None => {
                        if self.last() == Some(')') {
                            self.expr.push('*');
                        }
                        self.expr.push_str("0.");
                    }
                }
            }
            Add => self.push_operator('+'),
            Sub => self.push_operator('-'),
            Mul => self.push_operator('*'),
            Div => self.push_operator('/'),
            Pow => self.push_operator('^'),
            Mod => {
                self.leave_result(true);
                if self.last().is_some_and(|c| c.is_ascii_digit() || c == ')' || c == '%' || c == '!') {
                    self.expr.push_str(" mod ");
                }
            }
            Percent => {
                self.leave_result(true);
                if self.last().is_some_and(|c| c.is_ascii_digit() || c == ')' || c == '.') {
                    self.expr.push('%');
                }
            }
            Open => {
                self.leave_result(false);
                self.expr.push('(');
            }
            Close => {
                if self.result.is_none() && self.open_parens() > 0 && !self.last().is_some_and(|c| is_op(c) || c == '(') {
                    self.expr.push(')');
                }
            }
            Equals => return self.equals(),
            Clear => {
                self.expr.clear();
                self.result = None;
            }
            ClearEntry => {
                if self.result.is_some() {
                    self.result = None;
                    self.expr.clear();
                } else if let Some(s) = self.last_number_start() {
                    self.expr.truncate(s);
                } else {
                    self.expr.pop();
                }
            }
            Backspace => {
                if self.result.take().is_some() {
                    // Back to editing the expression that gave the answer.
                    self.expr = self.last_expr.clone();
                } else {
                    // Remove a whole function name at once ("sin(").
                    if self.expr.ends_with('(') {
                        self.expr.pop();
                        while self.last().is_some_and(|c| c.is_ascii_alphabetic()) {
                            self.expr.pop();
                        }
                    } else if self.expr.ends_with(" mod ") {
                        self.expr.truncate(self.expr.len() - 5);
                    } else {
                        self.expr.pop();
                    }
                }
            }
            Negate => {
                if let Some(Ok(v)) = self.result {
                    self.result = None;
                    self.expr = plain_number(-v);
                } else if let Some(s) = self.last_number_start() {
                    let before = &self.expr[..s];
                    let unary = before.ends_with('-') && (s == 1 || before[..s - 1].ends_with(|c: char| is_op(c) || c == '('));
                    if unary {
                        self.expr.remove(s - 1);
                    } else if before.ends_with('+') {
                        self.expr.replace_range(s - 1..s, "-");
                    } else if before.ends_with('-') {
                        self.expr.replace_range(s - 1..s, "+");
                    } else {
                        self.expr.insert(s, '-');
                    }
                } else if self.expr.is_empty() {
                    self.expr.push('-');
                }
            }
            Square => return self.postfix("²"),
            Cube => return self.postfix("³"),
            Reciprocal => return self.postfix("⁻¹"),
            Factorial => return self.postfix("!"),
            Sqrt => return self.func("sqrt"),
            Cbrt => return self.func("cbrt"),
            Abs => return self.func("abs"),
            NthRoot => return self.func("root"),
            Exp10 => {
                if let Some(d) = self.wrap_result("10^", "") {
                    return Some(d);
                }
                self.implicit_mul();
                self.expr.push_str("10^");
            }
            ExpE => return self.func("exp"),
            Func(name) => {
                if name == "rand" {
                    self.push_text("");
                    self.implicit_mul();
                    self.expr.push_str("rand()");
                } else {
                    return self.func(name);
                }
            }
            Const(name) => {
                self.leave_result(false);
                self.implicit_mul();
                self.expr.push_str(name);
            }
            Insert(text) => self.push_text(text),
            Ans => {
                self.leave_result(false);
                self.implicit_mul();
                self.expr.push_str("ans");
            }
            Ee => {
                self.leave_result(true);
                if self.last().is_some_and(|c| c.is_ascii_digit()) && !self.last_number_start().is_some_and(|s| self.expr[s..].contains('E')) {
                    self.expr.push('E');
                }
            }
            MemClear => self.mem = 0.0,
            MemRecall => {
                self.leave_result(false);
                self.implicit_mul();
                self.expr.push_str(&plain_number(self.mem));
            }
            MemAdd => self.mem += self.current_value().unwrap_or(0.0),
            MemSub => self.mem -= self.current_value().unwrap_or(0.0),
            MemStore => self.mem = self.current_value().unwrap_or(0.0),
            AngleCycle => self.angle = self.angle.next(),
            Undo => self.undo(),
            // Handled by the app (they need the settings or the clipboard).
            PrecisionCycle | SaveNumber | Copy | Paste => {}
        }
        None
    }

    /// Put `*` in front when something that multiplies is typed after a value ("2π").
    fn implicit_mul(&mut self) {
        if self.last().is_some_and(|c| c.is_ascii_digit() || c == ')' || c == '%' || c == '!' || c == '²' || c == '³' || c == '.') {
            self.expr.push('*');
        }
    }

    fn func(&mut self, name: &str) -> Option<Done> {
        if let Some(d) = self.wrap_result(&format!("{name}("), ")") {
            return Some(d);
        }
        self.leave_result(false);
        self.implicit_mul();
        self.expr.push_str(name);
        self.expr.push('(');
        None
    }

    fn postfix(&mut self, op: &str) -> Option<Done> {
        if let Some(d) = self.wrap_result("", op) {
            return Some(d);
        }
        if self.last().is_some_and(|c| c.is_ascii_digit() || c == ')' || c == '²' || c == '³' || c == '!' || c == '¹' || c.is_ascii_alphabetic()) {
            self.expr.push_str(op);
        }
        None
    }

    /// Typing on the keyboard.
    pub fn type_char(&mut self, c: char, decimal: char) -> Option<Done> {
        let a = match c {
            '0'..='9' => Action::Digit(c as u8 - b'0'),
            '.' | ',' => {
                // The key matching the decimal mark (or '.' always) types a decimal point.
                if c == '.' || c == decimal {
                    Action::Dot
                } else {
                    Action::Insert(",".into())
                }
            }
            '+' => Action::Add,
            '-' | '−' => Action::Sub,
            '*' | '×' | 'x' | 'X' if !(c == 'x' && self.last().is_some_and(|l| l.is_ascii_alphabetic())) => Action::Mul,
            '/' | '÷' | ':' => Action::Div,
            '^' => Action::Pow,
            '%' => Action::Percent,
            '(' => Action::Open,
            ')' => Action::Close,
            '!' => Action::Factorial,
            '=' => Action::Equals,
            ';' => Action::Insert(",".into()),
            '²' => Action::Square,
            '³' => Action::Cube,
            '√' => Action::Sqrt,
            'π' => Action::Const("pi".into()),
            c if c.is_ascii_alphabetic() => {
                self.snapshot();
                self.leave_result(false);
                if self.last().is_some_and(|l| l.is_ascii_digit() || l == ')') && c != 'E' {
                    self.expr.push('*');
                }
                self.expr.push(c.to_ascii_lowercase());
                if c == 'E' {
                    // keep E for scientific notation
                    self.expr.pop();
                    self.expr.push('E');
                }
                return None;
            }
            ' ' => return None,
            _ => return None,
        };
        self.press(&a)
    }

    /// Paste text: keep only characters an expression can contain.
    pub fn paste(&mut self, text: &str, decimal: char) {
        self.snapshot();
        self.leave_result(false);
        let mut t: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\u{a0}' && *c != '\u{202f}')
            .map(|c| match c {
                '×' => '*',
                '÷' => '/',
                '−' => '-',
                _ => c,
            })
            .collect();
        if decimal == ',' {
            // "1.234,5" → "1234.5"
            t = t.replace('.', "").replace(',', ".");
        } else {
            // "1,234.5" → "1234.5" (thousands commas)
            if t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.' || c == '-') {
                t = t.replace(',', "");
            }
        }
        self.expr.push_str(&t);
    }

    pub fn set_value(&mut self, v: f64) {
        self.snapshot();
        self.result = None;
        self.expr = plain_number(v);
    }

    /// Put a number into the expression (from history or a saved number).
    pub fn insert_value(&mut self, v: f64) {
        self.snapshot();
        self.leave_result(false);
        self.implicit_mul();
        let s = plain_number(v);
        if v < 0.0 && self.last().is_some_and(|c| is_op(c)) {
            self.expr.push_str(&format!("({s})"));
        } else {
            self.expr.push_str(&s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    fn run(actions: &[Action]) -> Calc {
        let mut c = Calc::default();
        for a in actions {
            c.press(a);
        }
        c
    }

    #[test]
    fn typing_and_equals() {
        let c = run(&[Digit(1), Digit(2), Add, Digit(3), Equals]);
        assert_eq!(c.result, Some(Ok(15.0)));
        let c = run(&[Digit(1), Digit(0), Digit(0), Add, Digit(1), Digit(0), Percent, Equals]);
        assert_eq!(c.result, Some(Ok(110.0)));
    }

    #[test]
    fn operator_replacement() {
        let c = run(&[Digit(5), Add, Mul]);
        assert_eq!(c.expr, "5*");
        let c = run(&[Digit(5), Mul, Sub, Digit(2)]);
        assert_eq!(c.expr, "5*-2");
        let c = run(&[Digit(5), Mul, Sub, Add]);
        assert_eq!(c.expr, "5+");
    }

    #[test]
    fn continue_after_result() {
        let c = run(&[Digit(2), Add, Digit(3), Equals, Mul, Digit(2), Equals]);
        assert_eq!(c.result, Some(Ok(10.0)));
        let c = run(&[Digit(2), Add, Digit(3), Equals, Digit(7)]);
        assert_eq!(c.expr, "7");
    }

    #[test]
    fn functions_on_result() {
        let mut c = run(&[Digit(3), Digit(0), Equals]);
        c.press(&Func("sin".into()));
        assert!((c.result.clone().unwrap().unwrap() - 0.5).abs() < 1e-12);
        let c = run(&[Digit(4), Equals, Square]);
        assert_eq!(c.result, Some(Ok(16.0)));
    }

    #[test]
    fn negate_and_dot() {
        let c = run(&[Digit(5), Negate]);
        assert_eq!(c.expr, "-5");
        let c = run(&[Digit(5), Negate, Negate]);
        assert_eq!(c.expr, "5");
        let c = run(&[Digit(3), Add, Digit(5), Negate]);
        assert_eq!(c.expr, "3-5");
        let c = run(&[Dot, Digit(5), Dot]);
        assert_eq!(c.expr, "0.5");
        let c = run(&[Digit(0), Digit(7)]);
        assert_eq!(c.expr, "7");
    }

    #[test]
    fn backspace_and_parens() {
        let c = run(&[Func("sin".into()), Backspace]);
        assert_eq!(c.expr, "");
        let c = run(&[Open, Digit(2), Add, Digit(3), Close, Close]);
        assert_eq!(c.expr, "(2+3)");
        let c = run(&[Digit(2), Open, Digit(3)]);
        assert_eq!(c.expr, "2(3");
        assert_eq!(c.preview(), Some(6.0));
    }

    #[test]
    fn memory() {
        let mut c = run(&[Digit(4), Equals, MemAdd, MemAdd]);
        assert_eq!(c.mem, 8.0);
        c.press(&MemRecall);
        assert_eq!(c.expr, "8");
    }

    #[test]
    fn keyboard() {
        let mut c = Calc::default();
        for ch in "2*sin(30)".chars() {
            c.type_char(ch, '.');
        }
        c.type_char('=', '.');
        assert_eq!(c.result, Some(Ok(1.0)));
    }

    #[test]
    fn paste_cleans_text() {
        let mut c = Calc::default();
        c.paste("1 234,5", ',');
        assert_eq!(c.expr, "1234.5");
        let mut c = Calc::default();
        c.paste("1,234.5", '.');
        assert_eq!(c.expr, "1234.5");
    }

    /// Random button presses, typing and pasting never panic, and what the display
    /// shows is always a real number or nothing.
    #[test]
    fn fuzz_buttons() {
        let actions = [
            Digit(0), Digit(1), Digit(7), Digit(9), Dot, DoubleZero, Add, Sub, Mul, Div, Pow, Mod, Percent, Open, Close, Equals, Clear, ClearEntry, Backspace, Negate,
            Square, Cube, Reciprocal, Factorial, Sqrt, Cbrt, NthRoot, Exp10, ExpE, Abs, Func("sin".into()), Func("log".into()), Const("pi".into()), Const("e".into()),
            Insert(",".into()), Insert("ans".into()), Ans, Ee, MemClear, MemRecall, MemAdd, MemSub, MemStore, AngleCycle, PrecisionCycle, SaveNumber, Copy, Paste, Undo,
        ];
        let chars: Vec<char> = "0123456789.,+-*/^%()=! eπ√xE\u{8}".chars().collect();
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..300 {
            let mut c = Calc::default();
            for _ in 0..80 {
                match next() % 10 {
                    0..=5 => {
                        c.press(&actions[(next() % actions.len() as u64) as usize]);
                    }
                    6..=8 => {
                        let decimal = if round % 2 == 0 { '.' } else { ',' };
                        c.type_char(chars[(next() % chars.len() as u64) as usize], decimal);
                    }
                    _ => {
                        let text: String = (0..(next() % 12)).map(|_| chars[(next() % chars.len() as u64) as usize]).collect();
                        c.paste(&text, '.');
                    }
                }
                if let Some(v) = c.current_value() {
                    assert!(v.is_finite(), "{:?} shows {v}", c.expr);
                }
                if let Some(Ok(v)) = &c.result {
                    assert!(v.is_finite());
                }
                assert!(c.ans.is_finite() && c.mem.is_finite());
            }
            // Undo all the way back is safe too.
            for _ in 0..300 {
                c.undo();
            }
        }
    }

    #[test]
    fn huge_paste_is_safe() {
        let mut c = Calc::default();
        c.paste(&"(".repeat(5000), '.');
        let _ = c.preview();
        c.press(&Equals);
        let mut c = Calc::default();
        c.paste(&"9".repeat(5000), '.');
        c.press(&Equals);
        assert!(c.current_value().is_none_or(|v| v.is_finite()));
        let mut c = Calc::default();
        c.paste(&vec!["1"; 2000].join("+"), '.');
        c.press(&Equals);
        assert!(matches!(c.result, Some(Err(_))), "too long to calculate");
    }
}
