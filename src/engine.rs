//! Expression engine: tokenizer, parser (to a small syntax tree) and evaluator.
//!
//! Percent works like on a phone calculator:
//!   a + b%  = a + a·b/100      (100 + 10% = 110)
//!   a − b%  = a − a·b/100      (200 − 25% = 150)
//!   a × b%  = a × b/100        (50 × 10% = 5)
//!   a ÷ b%  = a ÷ (b/100)      (50 ÷ 10% = 500)
//!   b%      = b/100
//!
//! Other things it understands: implicit multiplication (2π, 3(4+5), 2sin30),
//! postfix ² ³ ⁻¹ ! %, prefix √, right-associative ^, "mod", scientific
//! notation (1.5E-3), unclosed parentheses at the end (closed automatically),
//! functions with or without parentheses (sin 30, sin(30)), and constants.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AngleMode {
    #[default]
    Deg,
    Rad,
    Grad,
}

impl AngleMode {
    pub fn label(self) -> &'static str {
        match self {
            AngleMode::Deg => "DEG",
            AngleMode::Rad => "RAD",
            AngleMode::Grad => "GRAD",
        }
    }
    pub fn next(self) -> Self {
        match self {
            AngleMode::Deg => AngleMode::Rad,
            AngleMode::Rad => AngleMode::Grad,
            AngleMode::Grad => AngleMode::Deg,
        }
    }
    fn to_rad(self, x: f64) -> f64 {
        match self {
            AngleMode::Deg => x.to_radians(),
            AngleMode::Rad => x,
            AngleMode::Grad => x * std::f64::consts::PI / 200.0,
        }
    }
    fn from_rad(self, x: f64) -> f64 {
        match self {
            AngleMode::Deg => x.to_degrees(),
            AngleMode::Rad => x,
            AngleMode::Grad => x * 200.0 / std::f64::consts::PI,
        }
    }
    /// A quarter turn in this unit (90°, π/2, 100 grad).
    fn quarter(self) -> f64 {
        match self {
            AngleMode::Deg => 90.0,
            AngleMode::Rad => std::f64::consts::FRAC_PI_2,
            AngleMode::Grad => 100.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CalcError {
    Empty,
    Syntax(String),
    DivZero,
    Domain(String),
    Overflow,
    Unknown(String),
    Args(String),
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::Empty => write!(f, "Nothing to calculate"),
            CalcError::Syntax(s) => write!(f, "{s}"),
            CalcError::DivZero => write!(f, "Can't divide by 0"),
            CalcError::Domain(s) => write!(f, "{s}"),
            CalcError::Overflow => write!(f, "Number too big"),
            CalcError::Unknown(s) => write!(f, "Unknown name \"{s}\""),
            CalcError::Args(s) => write!(f, "{s}"),
        }
    }
}

pub type CalcResult = Result<f64, CalcError>;

/// Values the expression can refer to.
#[derive(Clone, Debug, Default)]
pub struct EvalCtx {
    pub angle: AngleMode,
    /// Last result ("ans").
    pub ans: f64,
    /// Memory ("mem", M+ / M− / MR).
    pub mem: f64,
}

// ---------------------------------------------------------------- tokens

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
    Comma,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, CalcError> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\n' | '\u{a0}' | '\u{202f}' | '\'' | '_' => i += 1,
            '0'..='9' | '.' => {
                let start = i;
                let mut seen_dot = false;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    if chars[i] == '.' {
                        if seen_dot {
                            return Err(CalcError::Syntax("Two decimal points in a number".into()));
                        }
                        seen_dot = true;
                    }
                    i += 1;
                }
                // Exponent: E5, e-3, E+12 (only when digits follow).
                if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                    let mut j = i + 1;
                    if j < chars.len() && (chars[j] == '+' || chars[j] == '-' || chars[j] == '−') {
                        j += 1;
                    }
                    if j < chars.len() && chars[j].is_ascii_digit() {
                        while j < chars.len() && chars[j].is_ascii_digit() {
                            j += 1;
                        }
                        i = j;
                    }
                }
                let text: String = chars[start..i].iter().map(|&c| if c == '−' { '-' } else { c }).collect();
                if text == "." {
                    return Err(CalcError::Syntax("A lone decimal point".into()));
                }
                let v: f64 = text.parse().map_err(|_| CalcError::Syntax(format!("Bad number {text}")))?;
                out.push(Tok::Num(v));
            }
            'a'..='z' | 'A'..='Z' => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let mut word: String = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
                // Digits belong to the name only for names like log2 / atan2 (so sin30 = sin 30).
                let mut j = i;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j > i {
                    let longer = format!("{word}{}", chars[i..j].iter().collect::<String>());
                    if is_function(&longer) {
                        word = longer;
                        i = j;
                    }
                }
                out.push(Tok::Ident(word));
            }
            'π' => {
                out.push(Tok::Ident("pi".into()));
                i += 1;
            }
            'τ' => {
                out.push(Tok::Ident("tau".into()));
                i += 1;
            }
            'φ' => {
                out.push(Tok::Ident("phi".into()));
                i += 1;
            }
            '+' => {
                out.push(Tok::Op('+'));
                i += 1;
            }
            '-' | '−' | '–' => {
                out.push(Tok::Op('-'));
                i += 1;
            }
            '*' | '×' | '·' | '∙' => {
                out.push(Tok::Op('*'));
                i += 1;
            }
            '/' | '÷' | ':' => {
                out.push(Tok::Op('/'));
                i += 1;
            }
            '^' => {
                out.push(Tok::Op('^'));
                i += 1;
            }
            '%' | '!' | '²' | '³' | '√' | '∛' => {
                out.push(Tok::Op(c));
                i += 1;
            }
            '⁻' => {
                // ⁻¹ = reciprocal
                if chars.get(i + 1) == Some(&'¹') {
                    out.push(Tok::Op('⁻'));
                    i += 2;
                } else {
                    return Err(CalcError::Syntax("Unexpected ⁻".into()));
                }
            }
            '(' | '[' | '{' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' | ']' | '}' => {
                out.push(Tok::RParen);
                i += 1;
            }
            ',' | ';' => {
                out.push(Tok::Comma);
                i += 1;
            }
            _ => return Err(CalcError::Syntax(format!("Unexpected \"{c}\""))),
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- syntax tree

#[derive(Debug, Clone)]
enum Node {
    Num(f64),
    Var(String),
    Neg(Box<Node>),
    Bin(BinOp, Box<Node>, Box<Node>),
    Pct(Box<Node>),
    Fact(Box<Node>),
    Call(String, Vec<Node>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Mod,
}

/// Longest expression, in tokens, and deepest nesting (brackets, signs, powers).
const MAX_TOKENS: usize = 1000;
const MAX_DEPTH: u32 = 200;
/// Parsing, evaluating and even freeing the tree recurse. Up to this many tokens and
/// bracket levels that stays well inside the interface thread's stack (1 MB on Windows,
/// shared with egui; a debug build needs ~8 KB a bracket level); other input is worked
/// out on a helper thread with a big stack.
const SMALL: usize = 64;
const SMALL_NESTING: i32 = 12;
const BIG_STACK: usize = 16 << 20;

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    depth: u32,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn eat_op(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::Op(c)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// Can this token begin an operand? (used for implicit multiplication)
    fn starts_operand(t: Option<&Tok>) -> bool {
        match t {
            Some(Tok::Num(_)) | Some(Tok::LParen) | Some(Tok::Op('√')) | Some(Tok::Op('∛')) => true,
            Some(Tok::Ident(w)) => w != "mod",
            _ => false,
        }
    }

    fn expr(&mut self) -> Result<Node, CalcError> {
        let mut left = self.mul()?;
        loop {
            if self.eat_op('+') {
                let right = self.mul()?;
                left = Node::Bin(BinOp::Add, Box::new(left), Box::new(right));
            } else if self.eat_op('-') {
                let right = self.mul()?;
                left = Node::Bin(BinOp::Sub, Box::new(left), Box::new(right));
            } else {
                return Ok(left);
            }
        }
    }

    fn mul(&mut self) -> Result<Node, CalcError> {
        let mut left = self.unary()?;
        loop {
            let op = if self.eat_op('*') {
                BinOp::Mul
            } else if self.eat_op('/') {
                BinOp::Div
            } else if self.peek() == Some(&Tok::Ident("mod".into())) {
                self.pos += 1;
                BinOp::Mod
            } else if Self::starts_operand(self.peek()) {
                BinOp::Mul // implicit: 2π, 3(4), (1)(2)
            } else {
                return Ok(left);
            };
            let right = self.unary()?;
            left = Node::Bin(op, Box::new(left), Box::new(right));
        }
    }

    /// Every nested level passes through here: count it.
    fn unary(&mut self) -> Result<Node, CalcError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(CalcError::Syntax("Too deeply nested".into()));
        }
        let r = self.unary_inner();
        self.depth -= 1;
        r
    }

    fn unary_inner(&mut self) -> Result<Node, CalcError> {
        if self.eat_op('-') {
            return Ok(Node::Neg(Box::new(self.unary()?)));
        }
        if self.eat_op('+') {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> Result<Node, CalcError> {
        let base = self.postfix()?;
        if self.eat_op('^') {
            let exp = self.unary()?; // right-associative, allows 2^-1
            return Ok(Node::Bin(BinOp::Pow, Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Result<Node, CalcError> {
        let mut node = self.primary()?;
        loop {
            node = match self.peek() {
                Some(Tok::Op('!')) => Node::Fact(Box::new(node)),
                Some(Tok::Op('%')) => Node::Pct(Box::new(node)),
                Some(Tok::Op('²')) => Node::Bin(BinOp::Pow, Box::new(node), Box::new(Node::Num(2.0))),
                Some(Tok::Op('³')) => Node::Bin(BinOp::Pow, Box::new(node), Box::new(Node::Num(3.0))),
                Some(Tok::Op('⁻')) => Node::Bin(BinOp::Div, Box::new(Node::Num(1.0)), Box::new(node)),
                _ => return Ok(node),
            };
            self.pos += 1;
        }
    }

    fn primary(&mut self) -> Result<Node, CalcError> {
        match self.next() {
            Some(Tok::Num(v)) => Ok(Node::Num(v)),
            Some(Tok::LParen) => {
                if self.peek() == Some(&Tok::RParen) {
                    return Err(CalcError::Syntax("Empty parentheses".into()));
                }
                let inner = self.expr()?;
                match self.next() {
                    Some(Tok::RParen) | None => Ok(inner), // unclosed at the end: closed automatically
                    _ => Err(CalcError::Syntax("Missing )".into())),
                }
            }
            Some(Tok::Op('√')) => Ok(Node::Call("sqrt".into(), vec![self.unary()?])),
            Some(Tok::Op('∛')) => Ok(Node::Call("cbrt".into(), vec![self.unary()?])),
            Some(Tok::Ident(name)) => {
                if self.peek() == Some(&Tok::LParen) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if self.peek() == Some(&Tok::RParen) {
                        self.pos += 1;
                        return Ok(Node::Call(name, args));
                    }
                    loop {
                        args.push(self.expr()?);
                        match self.next() {
                            Some(Tok::Comma) => continue,
                            Some(Tok::RParen) | None => break,
                            _ => return Err(CalcError::Syntax("Expected , or )".into())),
                        }
                    }
                    Ok(Node::Call(name, args))
                } else if is_function(&name) && Self::starts_operand(self.peek()) {
                    // sin30, ln 2
                    Ok(Node::Call(name, vec![self.power()?]))
                } else if is_function(&name) {
                    Err(CalcError::Syntax(format!("{name}( needs a value")))
                } else {
                    Ok(Node::Var(name))
                }
            }
            Some(Tok::Op(c)) => Err(CalcError::Syntax(format!("\"{c}\" needs a number before it"))),
            Some(Tok::RParen) => Err(CalcError::Syntax("Unexpected )".into())),
            Some(Tok::Comma) => Err(CalcError::Syntax("Unexpected ,".into())),
            None => Err(CalcError::Syntax("Unfinished expression".into())),
        }
    }
}

// ---------------------------------------------------------------- functions and constants

/// (name, description) of every function, for help and the button catalog.
pub const FUNCTIONS: &[(&str, &str)] = &[
    ("sin", "Sine"),
    ("cos", "Cosine"),
    ("tan", "Tangent"),
    ("cot", "Cotangent"),
    ("sec", "Secant"),
    ("csc", "Cosecant"),
    ("asin", "Arc sine"),
    ("acos", "Arc cosine"),
    ("atan", "Arc tangent"),
    ("atan2", "Arc tangent of y, x"),
    ("sinh", "Hyperbolic sine"),
    ("cosh", "Hyperbolic cosine"),
    ("tanh", "Hyperbolic tangent"),
    ("asinh", "Inverse hyperbolic sine"),
    ("acosh", "Inverse hyperbolic cosine"),
    ("atanh", "Inverse hyperbolic tangent"),
    ("ln", "Natural logarithm"),
    ("log", "Logarithm base 10, or log(x, base)"),
    ("log2", "Logarithm base 2"),
    ("exp", "e to the power x"),
    ("sqrt", "Square root"),
    ("cbrt", "Cube root"),
    ("root", "n-th root: root(x, n)"),
    ("pow", "Power: pow(x, y)"),
    ("abs", "Absolute value"),
    ("sign", "Sign (−1, 0, 1)"),
    ("floor", "Round down"),
    ("ceil", "Round up"),
    ("round", "Round, or round(x, digits)"),
    ("trunc", "Drop the fraction"),
    ("frac", "Fraction part"),
    ("fact", "Factorial"),
    ("gamma", "Gamma function"),
    ("ncr", "Combinations: ncr(n, r)"),
    ("npr", "Permutations: npr(n, r)"),
    ("gcd", "Greatest common divisor"),
    ("lcm", "Least common multiple"),
    ("min", "Smallest value"),
    ("max", "Largest value"),
    ("sum", "Sum of values"),
    ("avg", "Average of values"),
    ("hyp", "Hypotenuse: hyp(a, b)"),
    ("rand", "Random number 0…1"),
    ("randint", "Random whole number: randint(a, b)"),
    ("deg", "Radians to degrees"),
    ("rad", "Degrees to radians"),
];

/// (name, value, description)
pub const CONSTANTS: &[(&str, f64, &str)] = &[
    ("pi", std::f64::consts::PI, "π"),
    ("tau", std::f64::consts::TAU, "τ = 2π"),
    ("e", std::f64::consts::E, "Euler's number"),
    ("phi", 1.618_033_988_749_895, "Golden ratio φ"),
    ("c", 299_792_458.0, "Speed of light, m/s"),
    ("g", 9.806_65, "Standard gravity, m/s²"),
    ("h", 6.626_070_15e-34, "Planck constant, J·s"),
    ("na", 6.022_140_76e23, "Avogadro constant, 1/mol"),
    ("kb", 1.380_649e-23, "Boltzmann constant, J/K"),
    ("qe", 1.602_176_634e-19, "Elementary charge, C"),
];

pub fn is_function(name: &str) -> bool {
    FUNCTIONS.iter().any(|(n, _)| *n == name)
}

fn check(v: f64) -> CalcResult {
    if v.is_nan() {
        Err(CalcError::Domain("Not a real number".into()))
    } else if v.is_infinite() {
        Err(CalcError::Overflow)
    } else {
        Ok(v)
    }
}

/// Values this close to 0 (sin 180°, cos 90°) are shown as 0.
/// Round to 15 significant digits, like a desk calculator: 0.1 + 0.2 = 0.3, 2·sin 30° = 1.
pub fn tidy(v: f64) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return v;
    }
    format!("{v:.14e}").parse().unwrap_or(v)
}

fn snap(v: f64) -> f64 {
    if v.abs() < 1e-14 { 0.0 } else { v }
}

/// Gamma function (Lanczos approximation, g = 7).
pub fn gamma(x: f64) -> f64 {
    use std::f64::consts::PI;
    if x < 0.5 {
        return PI / ((PI * x).sin() * gamma(1.0 - x));
    }
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    (2.0 * PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

fn factorial(x: f64) -> CalcResult {
    if x < 0.0 && x.fract() == 0.0 {
        return Err(CalcError::Domain("No factorial of negative whole numbers".into()));
    }
    if x.fract() == 0.0 {
        if x > 170.0 {
            return Err(CalcError::Overflow);
        }
        let mut r = 1.0;
        let mut k = 2.0;
        while k <= x {
            r *= k;
            k += 1.0;
        }
        return Ok(r);
    }
    check(gamma(x + 1.0))
}

fn whole(x: f64, what: &str) -> Result<f64, CalcError> {
    if x.fract() != 0.0 || !x.is_finite() {
        Err(CalcError::Args(format!("{what} needs whole numbers")))
    } else {
        Ok(x)
    }
}

fn gcd(mut a: f64, mut b: f64) -> f64 {
    a = a.abs();
    b = b.abs();
    while b > 0.0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

thread_local! {
    static RNG: std::cell::Cell<u64> = std::cell::Cell::new({
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        t | 1
    });
}

fn random() -> f64 {
    RNG.with(|r| {
        // xorshift64*
        let mut x = r.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        r.set(x);
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    })
}

fn call(name: &str, args: &[f64], ctx: &EvalCtx) -> CalcResult {
    let n = args.len();
    let one = |f: &dyn Fn(f64) -> CalcResult| -> CalcResult {
        if n != 1 {
            return Err(CalcError::Args(format!("{name}( takes 1 value")));
        }
        f(args[0])
    };
    let two = |f: &dyn Fn(f64, f64) -> CalcResult| -> CalcResult {
        if n != 2 {
            return Err(CalcError::Args(format!("{name}( takes 2 values")));
        }
        f(args[0], args[1])
    };
    let some = || -> Result<(), CalcError> {
        if n == 0 { Err(CalcError::Args(format!("{name}( needs at least 1 value"))) } else { Ok(()) }
    };
    let a = ctx.angle;
    let r = match name {
        "sin" => one(&|x| Ok(snap(a.to_rad(x).sin()))),
        "cos" => one(&|x| Ok(snap(a.to_rad(x).cos()))),
        "tan" => one(&|x| {
            let q = x / a.quarter();
            if q.fract() == 0.0 && (q as i64) % 2 != 0 {
                return Err(CalcError::Domain("tan is undefined here".into()));
            }
            Ok(snap(a.to_rad(x).tan()))
        }),
        "cot" => one(&|x| {
            let t = snap(a.to_rad(x).tan());
            if t == 0.0 { Err(CalcError::Domain("cot is undefined here".into())) } else { Ok(snap(1.0 / t)) }
        }),
        "sec" => one(&|x| {
            let c = snap(a.to_rad(x).cos());
            if c == 0.0 { Err(CalcError::Domain("sec is undefined here".into())) } else { Ok(1.0 / c) }
        }),
        "csc" => one(&|x| {
            let s = snap(a.to_rad(x).sin());
            if s == 0.0 { Err(CalcError::Domain("csc is undefined here".into())) } else { Ok(1.0 / s) }
        }),
        "asin" => one(&|x| if x.abs() > 1.0 { Err(CalcError::Domain("asin needs −1…1".into())) } else { Ok(a.from_rad(x.asin())) }),
        "acos" => one(&|x| if x.abs() > 1.0 { Err(CalcError::Domain("acos needs −1…1".into())) } else { Ok(a.from_rad(x.acos())) }),
        "atan" => one(&|x| Ok(a.from_rad(x.atan()))),
        "atan2" => two(&|y, x| Ok(a.from_rad(y.atan2(x)))),
        "sinh" => one(&|x| Ok(x.sinh())),
        "cosh" => one(&|x| Ok(x.cosh())),
        "tanh" => one(&|x| Ok(x.tanh())),
        "asinh" => one(&|x| Ok(x.asinh())),
        "acosh" => one(&|x| Ok(x.acosh())),
        "atanh" => one(&|x| Ok(x.atanh())),
        "ln" => one(&|x| if x <= 0.0 { Err(CalcError::Domain("ln needs a number above 0".into())) } else { Ok(x.ln()) }),
        "log" => match n {
            1 => {
                let x = args[0];
                if x <= 0.0 { Err(CalcError::Domain("log needs a number above 0".into())) } else { Ok(x.log10()) }
            }
            2 => {
                let (x, b) = (args[0], args[1]);
                if x <= 0.0 || b <= 0.0 || b == 1.0 {
                    Err(CalcError::Domain("log needs x > 0 and a base > 0, not 1".into()))
                } else {
                    Ok(x.ln() / b.ln())
                }
            }
            _ => Err(CalcError::Args("log( takes 1 or 2 values".into())),
        },
        "log2" => one(&|x| if x <= 0.0 { Err(CalcError::Domain("log2 needs a number above 0".into())) } else { Ok(x.log2()) }),
        "exp" => one(&|x| Ok(x.exp())),
        "sqrt" => one(&|x| if x < 0.0 { Err(CalcError::Domain("No square root of a negative number".into())) } else { Ok(x.sqrt()) }),
        "cbrt" => one(&|x| Ok(x.cbrt())),
        "root" => two(&|x, k| {
            if k == 0.0 {
                return Err(CalcError::Domain("0th root is undefined".into()));
            }
            if x < 0.0 {
                if k.fract() == 0.0 && (k as i64) % 2 != 0 {
                    return Ok(-(-x).powf(1.0 / k));
                }
                return Err(CalcError::Domain("Even root of a negative number".into()));
            }
            Ok(x.powf(1.0 / k))
        }),
        "pow" => two(&|x, y| Ok(x.powf(y))),
        "abs" => one(&|x| Ok(x.abs())),
        "sign" => one(&|x| Ok(if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 })),
        "floor" => one(&|x| Ok(x.floor())),
        "ceil" => one(&|x| Ok(x.ceil())),
        "trunc" => one(&|x| Ok(x.trunc())),
        "frac" => one(&|x| Ok(x.fract())),
        "round" => match n {
            1 => Ok(args[0].round()),
            2 => {
                let p = 10f64.powi(args[1].clamp(-15.0, 15.0) as i32);
                Ok((args[0] * p).round() / p)
            }
            _ => Err(CalcError::Args("round( takes 1 or 2 values".into())),
        },
        "fact" => one(&factorial),
        "gamma" => one(&|x| check(gamma(x))),
        "ncr" | "npr" => two(&|nn, rr| {
            let nn = whole(nn, name)?;
            let rr = whole(rr, name)?;
            if rr < 0.0 || nn < 0.0 || rr > nn {
                return Err(CalcError::Args(format!("{name} needs 0 ≤ r ≤ n")));
            }
            let mut v = 1.0;
            if name == "npr" {
                let mut k = nn - rr + 1.0;
                while k <= nn {
                    v *= k;
                    k += 1.0;
                }
            } else {
                let r = rr.min(nn - rr);
                let mut k = 1.0;
                while k <= r {
                    v = v * (nn - r + k) / k;
                    k += 1.0;
                }
                v = v.round();
            }
            Ok(v)
        }),
        "gcd" => {
            some()?;
            let mut g = 0.0;
            for &x in args {
                g = gcd(g, whole(x, "gcd")?);
            }
            Ok(g)
        }
        "lcm" => {
            some()?;
            let mut l = 1.0;
            for &x in args {
                let x = whole(x, "lcm")?.abs();
                if x == 0.0 {
                    return Ok(0.0);
                }
                l = l / gcd(l, x) * x;
            }
            Ok(l)
        }
        "min" => {
            some()?;
            Ok(args.iter().cloned().fold(f64::INFINITY, f64::min))
        }
        "max" => {
            some()?;
            Ok(args.iter().cloned().fold(f64::NEG_INFINITY, f64::max))
        }
        "sum" => Ok(args.iter().sum()),
        "avg" => {
            some()?;
            Ok(args.iter().sum::<f64>() / n as f64)
        }
        "hyp" => two(&|x, y| Ok(x.hypot(y))),
        "rand" => {
            if n != 0 {
                return Err(CalcError::Args("rand( takes no values".into()));
            }
            Ok(random())
        }
        "randint" => two(&|lo, hi| {
            let (lo, hi) = (lo.ceil().min(hi.floor()), hi.floor().max(lo.ceil()));
            Ok((lo + (random() * (hi - lo + 1.0)).floor()).min(hi))
        }),
        "deg" => one(&|x| Ok(x.to_degrees())),
        "rad" => one(&|x| Ok(x.to_radians())),
        _ => Err(CalcError::Unknown(name.to_string())),
    }?;
    check(r)
}

fn eval(node: &Node, ctx: &EvalCtx) -> CalcResult {
    let v = match node {
        Node::Num(v) => *v,
        Node::Var(name) => match name.as_str() {
            "ans" => ctx.ans,
            "mem" | "m" => ctx.mem,
            _ => CONSTANTS
                .iter()
                .find(|(n, _, _)| *n == name)
                .map(|c| c.1)
                .ok_or_else(|| CalcError::Unknown(name.clone()))?,
        },
        Node::Neg(x) => -eval(x, ctx)?,
        Node::Pct(x) => eval(x, ctx)? / 100.0,
        Node::Fact(x) => factorial(eval(x, ctx)?)?,
        Node::Bin(op, l, r) => {
            let a = eval(l, ctx)?;
            // a ± b%  →  a ± a·b/100
            if let (BinOp::Add | BinOp::Sub, Node::Pct(p)) = (op, r.as_ref()) {
                let b = a * eval(p, ctx)? / 100.0;
                return check(if *op == BinOp::Add { a + b } else { a - b });
            }
            let b = eval(r, ctx)?;
            match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => {
                    if b == 0.0 {
                        return Err(CalcError::DivZero);
                    }
                    a / b
                }
                BinOp::Mod => {
                    if b == 0.0 {
                        return Err(CalcError::DivZero);
                    }
                    ((a % b) + b) % b
                }
                BinOp::Pow => {
                    if a == 0.0 && b < 0.0 {
                        return Err(CalcError::DivZero);
                    }
                    if a < 0.0 && b.fract() != 0.0 {
                        // (−8)^(1/3) = −2 when the root is odd
                        let inv = 1.0 / b;
                        if (inv.round() - inv).abs() < 1e-9 && (inv.round() as i64) % 2 != 0 {
                            -(-a).powf(b)
                        } else {
                            return Err(CalcError::Domain("Fractional power of a negative number".into()));
                        }
                    } else {
                        a.powf(b)
                    }
                }
            }
        }
        Node::Call(name, args) => {
            let vals = args.iter().map(|a| eval(a, ctx)).collect::<Result<Vec<_>, _>>()?;
            return call(name, &vals, ctx);
        }
    };
    check(v)
}

/// Evaluate an expression.
pub fn evaluate(src: &str, ctx: &EvalCtx) -> CalcResult {
    let toks = tokenize(src)?;
    if toks.is_empty() {
        return Err(CalcError::Empty);
    }
    if toks.len() > MAX_TOKENS {
        return Err(CalcError::Syntax("Too long to calculate".into()));
    }
    let nesting = toks
        .iter()
        .scan(0i32, |d, t| {
            *d += match t {
                Tok::LParen => 1,
                Tok::RParen => -1,
                _ => 0,
            };
            Some(*d)
        })
        .max()
        .unwrap_or(0);
    if toks.len() <= SMALL && nesting <= SMALL_NESTING {
        return run(toks, ctx);
    }
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .name("calc".into())
            .stack_size(BIG_STACK)
            .spawn_scoped(s, || run(toks, ctx))
            .map_err(|_| CalcError::Syntax("Too long to calculate".into()))?
            .join()
            .unwrap_or_else(|_| Err(CalcError::Syntax("Too long to calculate".into())))
    })
}

fn run(toks: Vec<Tok>, ctx: &EvalCtx) -> CalcResult {
    let mut p = Parser { toks, pos: 0, depth: 0 };
    let node = p.expr()?;
    if p.pos < p.toks.len() {
        return Err(match &p.toks[p.pos] {
            Tok::RParen => CalcError::Syntax("Too many )".into()),
            t => CalcError::Syntax(format!("Unexpected {t:?}")),
        });
    }
    eval(&node, ctx).map(tidy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_tidy() {
        assert_eq!(ev("0.1+0.2"), 0.3);
        assert_eq!(ev("2*sin(30)"), 1.0);
        assert_eq!(ev("1/3*3"), 1.0);
    }

    fn ev(s: &str) -> f64 {
        evaluate(s, &EvalCtx::default()).unwrap_or_else(|e| panic!("{s}: {e}"))
    }
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * b.abs().max(1.0)
    }

    #[test]
    fn arithmetic() {
        assert_eq!(ev("2+3*4"), 14.0);
        assert_eq!(ev("(2+3)*4"), 20.0);
        assert_eq!(ev("2^3^2"), 512.0);
        assert_eq!(ev("-2^2"), -4.0);
        assert_eq!(ev("2^-1"), 0.5);
        assert_eq!(ev("7 mod 3"), 1.0);
        assert_eq!(ev("-7 mod 3"), 2.0);
        assert_eq!(ev("1.5E-3"), 0.0015);
        assert_eq!(ev("2e3"), 2000.0);
        assert_eq!(ev("10÷4"), 2.5);
        assert_eq!(ev("3×−2"), -6.0);
    }

    #[test]
    fn percent() {
        assert_eq!(ev("100+10%"), 110.0);
        assert_eq!(ev("200-25%"), 150.0);
        assert_eq!(ev("50*10%"), 5.0);
        assert_eq!(ev("50/10%"), 500.0);
        assert_eq!(ev("10%"), 0.1);
        assert!(close(ev("100+10%+10%"), 121.0));
        assert_eq!(ev("(20+30)+10%"), 55.0);
    }

    #[test]
    fn implicit_and_postfix() {
        assert_eq!(ev("2(3+4)"), 14.0);
        assert!(close(ev("2π"), std::f64::consts::TAU));
        assert_eq!(ev("5!"), 120.0);
        assert_eq!(ev("3²"), 9.0);
        assert_eq!(ev("2³"), 8.0);
        assert_eq!(ev("4⁻¹"), 0.25);
        assert_eq!(ev("√16"), 4.0);
        assert_eq!(ev("2√9"), 6.0);
        assert_eq!(ev("(2+3"), 5.0);
        assert_eq!(ev("sqrt(2*(4+4"), 4.0);
    }

    #[test]
    fn functions() {
        assert!(close(ev("sin(30)"), 0.5));
        assert_eq!(ev("sin(180)"), 0.0);
        assert_eq!(ev("cos90"), 0.0);
        assert!(close(ev("sin 30 + 1"), 1.5));
        assert_eq!(ev("log(100)"), 2.0);
        assert!(close(ev("log(8, 2)"), 3.0));
        assert!(close(ev("ln(e)"), 1.0));
        assert_eq!(ev("ncr(5,2)"), 10.0);
        assert_eq!(ev("npr(5,2)"), 20.0);
        assert_eq!(ev("gcd(12, 18)"), 6.0);
        assert_eq!(ev("lcm(4, 6)"), 12.0);
        assert_eq!(ev("root(-8, 3)"), -2.0);
        assert_eq!(ev("round(3.14159, 2)"), 3.14);
        assert_eq!(ev("max(1, 5, 3)"), 5.0);
        assert!(close(ev("fact(0.5)"), 0.886_226_925_452_758));
        let r = evaluate("sin(pi/2)", &EvalCtx { angle: AngleMode::Rad, ..Default::default() }).unwrap();
        assert!(close(r, 1.0));
    }

    #[test]
    fn errors() {
        assert_eq!(evaluate("1/0", &EvalCtx::default()), Err(CalcError::DivZero));
        assert!(evaluate("sqrt(-1)", &EvalCtx::default()).is_err());
        assert!(evaluate("2+", &EvalCtx::default()).is_err());
        assert!(evaluate("tan(90)", &EvalCtx::default()).is_err());
        assert!(evaluate("1..2", &EvalCtx::default()).is_err());
        assert!(evaluate("foo", &EvalCtx::default()).is_err());
        assert!(evaluate("2)", &EvalCtx::default()).is_err());
        assert_eq!(evaluate("", &EvalCtx::default()), Err(CalcError::Empty));
    }

    /// Random input never panics, and every answer is a real number.
    #[test]
    fn fuzz_never_panics() {
        const PARTS: &[&str] = &[
            "1", "0", "2.5", ".5", "9e9", "1e308", "1e-308", "+", "-", "−", "*", "×", "/", "÷", "^", "%", "!", "(", ")", "(", ")", ",", "²", "³", "⁻¹", "√", "π", "e", "E", "sin", "cos", "tan",
            "asin", "ln", "log", "sqrt", "fact", "ncr", "mod", "ans", "mem", "max", "round", "root", "gcd", " ", ".", "..", "x", "é", "∞", "١",
        ];
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for angle in [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad] {
            let ctx = EvalCtx { angle, ans: 3.0, mem: -2.0 };
            for _ in 0..20_000 {
                let len = (next() % 12) as usize + 1;
                let src: String = (0..len).map(|_| PARTS[(next() % PARTS.len() as u64) as usize]).collect();
                if let Ok(v) = evaluate(&src, &ctx) {
                    assert!(v.is_finite(), "{src} gave {v}");
                }
            }
        }
    }

    #[test]
    fn hostile_input() {
        let ctx = EvalCtx::default();
        // Deep nesting is an error or an answer, never a stack overflow.
        for n in [100, 1_000, 100_000] {
            let _ = evaluate(&"(".repeat(n), &ctx);
            let _ = evaluate(&format!("{}1{}", "(".repeat(n), ")".repeat(n)), &ctx);
            let _ = evaluate(&"-".repeat(n), &ctx);
            let _ = evaluate(&"√".repeat(n), &ctx);
            let _ = evaluate(&format!("1{}", "!".repeat(n)), &ctx);
            let _ = evaluate(&format!("2{}", "^2".repeat(n)), &ctx);
            let _ = evaluate(&"sin(".repeat(n), &ctx);
        }
        assert_eq!(evaluate("1e400", &ctx), Err(CalcError::Overflow));
        assert!(evaluate("10^400", &ctx).is_err());
        assert!(evaluate("171!", &ctx).is_err());
        assert!(evaluate("fact(-1)", &ctx).is_err());
        assert!(evaluate("0^-1", &ctx).is_err());
        assert!(evaluate("ln(0)", &ctx).is_err());
        assert!(evaluate("log(-1)", &ctx).is_err());
        assert!(evaluate("asin(2)", &ctx).is_err());
        assert!(evaluate("5 mod 0", &ctx).is_err());
        assert!(evaluate("ncr(2, 5)", &ctx).is_err() || ev("ncr(2, 5)") == 0.0);
        assert!(evaluate("max()", &ctx).is_err());
        assert_eq!(ev("99999999999999999999"), 1e20);
        // Ordinary long expressions still work.
        assert_eq!(ev(&format!("{}1{}", "(".repeat(50), ")".repeat(50))), 1.0);
        assert_eq!(ev(&vec!["1"; 400].join("+")), 400.0);
        assert!(evaluate(&vec!["1"; 600].join("+"), &ctx).is_err(), "too long");
    }

    /// The worst input the limits allow: long input goes to the big-stack helper, and the
    /// longest input kept on the caller's thread fits in a quarter of Windows' 1 MB
    /// main-thread stack, even in a debug build.
    #[test]
    fn limits_fit_the_stack() {
        let patterns = |tokens: usize, depth: usize| {
            vec![
                vec!["1"; tokens / 2].join("+"),
                format!("1{}", "!".repeat(tokens - 1)),
                format!("1{}", "%".repeat(tokens - 1)),
                format!("{}1{}", "(".repeat(depth), ")".repeat(depth)),
                format!("{}2", "-".repeat(depth)),
                format!("2{}", "^2".repeat(depth)),
                format!("{}1{}", "sin(".repeat(depth), ")".repeat(depth)),
            ]
        };
        for src in patterns(MAX_TOKENS, MAX_DEPTH as usize - 1) {
            let _ = evaluate(&src, &EvalCtx::default());
        }
        let small = patterns(SMALL, SMALL_NESTING as usize);
        std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(move || {
                for src in &small {
                    let _ = evaluate(src, &EvalCtx::default());
                }
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(ev(&format!("{}1{}", "(".repeat(150), ")".repeat(150))), 1.0);
        assert_eq!(ev(&format!("1{}", "%".repeat(3))), 1e-6);
    }

    #[test]
    fn percent_more() {
        // "%" of the running total for + and −, a plain hundredth elsewhere.
        assert_eq!(ev("80-50%"), 40.0);
        assert_eq!(ev("10+5%*2"), 10.0 + 0.05 * 2.0);
        assert_eq!(ev("50%+50%"), 0.5 + 0.5 * 0.5);
        assert!(close(ev("2^10%"), 2f64.powf(0.1)));
        assert_eq!(ev("(100)+(10)%"), 110.0);
    }

    #[test]
    fn ans_and_memory() {
        let ctx = EvalCtx { ans: 5.0, mem: 2.0, ..Default::default() };
        assert_eq!(evaluate("ans*2+mem", &ctx).unwrap(), 12.0);
    }
}
