//! Number and expression formatting for the display.

use serde::{Deserialize, Serialize};

/// How many decimals the answer shows (the precision switch on the display).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Precision {
    /// Every digit (up to 15 significant); a number that does not fit ends in "…".
    #[default]
    Full,
    /// Rounded to this many decimals (0 = whole number).
    Fixed(u8),
}

impl Precision {
    pub const ALL: [Precision; 5] = [Precision::Full, Precision::Fixed(0), Precision::Fixed(1), Precision::Fixed(2), Precision::Fixed(3)];

    pub fn label(self) -> &'static str {
        match self {
            Precision::Full => "0.###",
            Precision::Fixed(0) => "0",
            Precision::Fixed(1) => "0.0",
            Precision::Fixed(2) => "0.00",
            Precision::Fixed(3) => "0.000",
            Precision::Fixed(_) => "0.0…",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Precision::Full => "All digits",
            Precision::Fixed(0) => "Whole number",
            Precision::Fixed(1) => "1 decimal",
            Precision::Fixed(2) => "2 decimals",
            Precision::Fixed(3) => "3 decimals",
            Precision::Fixed(_) => "Fixed decimals",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumFormat {
    pub precision: Precision,
    /// '.' or ','
    pub decimal: char,
    /// Thousands separator: None, ' ', ',', '.', '\''
    pub group: Option<char>,
}

impl Default for NumFormat {
    fn default() -> Self {
        Self { precision: Precision::Full, decimal: '.', group: Some(' ') }
    }
}

impl NumFormat {
    /// The plain form used inside expressions: all digits, '.' decimal, no grouping.
    pub const PLAIN: NumFormat = NumFormat { precision: Precision::Full, decimal: '.', group: None };
}

fn trim_zeros(s: &mut String) {
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
}

/// Group the integer digits and swap in the decimal mark ("1234567.5" -> "1 234 567,5").
fn localize(s: &str, f: &NumFormat) -> String {
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') { ("−", r) } else { ("", s) };
    let (int, frac) = match rest.find('.') {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest, None),
    };
    let mut out = String::from(sign);
    out.push_str(&group_digits(int, f.group));
    if let Some(fr) = frac {
        out.push(f.decimal);
        out.push_str(fr);
    }
    out
}

fn group_digits(int: &str, group: Option<char>) -> String {
    let Some(g) = group else { return int.to_string() };
    if int.len() <= 3 {
        return int.to_string();
    }
    let mut out = String::new();
    let n = int.len();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(g);
        }
        out.push(c);
    }
    out
}

fn format_sci(v: f64, f: &NumFormat) -> String {
    let decimals = match f.precision {
        Precision::Full => 14,
        Precision::Fixed(n) => n as usize,
    };
    let s = format!("{:.*e}", decimals, v);
    let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let mut mant = mant.to_string();
    if f.precision == Precision::Full {
        trim_zeros(&mut mant);
    }
    let exp: i32 = exp.parse().unwrap_or(0);
    let mant = localize(&mant, &NumFormat { group: None, ..*f });
    format!("{mant}E{}{}", if exp < 0 { "−" } else { "+" }, exp.abs())
}

/// Format a number for the display.
pub fn format_number(v: f64, f: &NumFormat) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "∞".into() } else { "−∞".into() };
    }
    let v = if v == 0.0 { 0.0 } else { v };
    let abs = v.abs();
    if abs >= 1e15 || (abs != 0.0 && abs < 1e-9 && f.precision == Precision::Full) {
        return format_sci(v, f);
    }
    let mut s = match f.precision {
        Precision::Full => {
            let digits = if abs == 0.0 { 1 } else { abs.log10().floor() as i32 + 1 };
            let decimals = (15 - digits).clamp(0, 15) as usize;
            let mut s = format!("{:.*}", decimals, v);
            trim_zeros(&mut s);
            s
        }
        Precision::Fixed(n) => format!("{:.*}", n as usize, v),
    };
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s.remove(0);
    }
    localize(&s, f)
}

/// The number as it is put into an expression ("1234.5", "1.5E-12").
pub fn plain_number(v: f64) -> String {
    format_number(v, &NumFormat::PLAIN).replace('−', "-").replace("E+", "E")
}

/// Turn the stored expression into what the display shows:
/// grouped digits, the chosen decimal mark, × ÷ − √ π.
pub fn pretty_expr(expr: &str, f: &NumFormat) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let run: String = chars[start..i].iter().collect();
            let after_exp = start > 0 && (chars[start - 1] == 'E' || ((chars[start - 1] == '-' || chars[start - 1] == '+') && start > 1 && chars[start - 2] == 'E' && start > 2 && chars[start - 3].is_ascii_digit()));
            if after_exp {
                out.push_str(&run);
            } else {
                let (int, frac) = match run.find('.') {
                    Some(k) => (&run[..k], Some(&run[k + 1..])),
                    None => (run.as_str(), None),
                };
                out.push_str(&group_digits(int, f.group));
                if let Some(fr) = frac {
                    out.push(f.decimal);
                    out.push_str(fr);
                }
            }
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            // Exponent marker right after digits stays as is.
            if word == "E" && start > 0 && chars[start - 1].is_ascii_digit() {
                out.push('E');
                continue;
            }
            out.push_str(match word.as_str() {
                "pi" => "π",
                "tau" => "τ",
                "phi" => "φ",
                "sqrt" => "√",
                "cbrt" => "∛",
                "ans" => "Ans",
                "mem" => "M",
                _ => &word,
            });
            continue;
        }
        match c {
            '*' => out.push('×'),
            '/' => out.push('÷'),
            '-' => out.push('−'),
            ',' => out.push(if f.decimal == ',' { ';' } else { ',' }),
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> NumFormat {
        NumFormat { precision: Precision::Full, decimal: '.', group: Some(' ') }
    }

    #[test]
    fn numbers() {
        assert_eq!(format_number(0.1 + 0.2, &full()), "0.3");
        assert_eq!(format_number(1234567.5, &full()), "1 234 567.5");
        assert_eq!(format_number(-1234.0, &full()), "−1 234");
        assert_eq!(format_number(1.0 / 3.0, &full()), "0.333333333333333");
        assert_eq!(format_number(2.0 / 3.0, &NumFormat { precision: Precision::Fixed(2), ..full() }), "0.67");
        assert_eq!(format_number(2.5, &NumFormat { precision: Precision::Fixed(0), ..full() }), "2");
        assert_eq!(format_number(-0.0001, &NumFormat { precision: Precision::Fixed(2), ..full() }), "0.00");
        assert_eq!(format_number(1e20, &full()), "1E+20");
        assert_eq!(format_number(1.5e-12, &full()), "1.5E−12");
        assert_eq!(format_number(1234.5, &NumFormat { decimal: ',', group: Some('.'), ..full() }), "1.234,5");
        assert_eq!(format_number(0.0, &full()), "0");
    }

    #[test]
    fn plain() {
        assert_eq!(plain_number(1234.5), "1234.5");
        assert_eq!(plain_number(-2.0), "-2");
        assert_eq!(plain_number(1.5e-12), "1.5E-12");
        assert_eq!(plain_number(1e20), "1E20");
    }

    #[test]
    fn expressions() {
        let f = full();
        assert_eq!(pretty_expr("12345*2-sqrt(9)", &f), "12 345×2−√(9)");
        assert_eq!(pretty_expr("1.5E-12+pi", &f), "1.5E−12+π");
        let comma = NumFormat { decimal: ',', ..f };
        assert_eq!(pretty_expr("max(1.5,2)", &comma), "max(1,5;2)");
    }

    #[test]
    fn odd_values() {
        let f = full();
        for p in Precision::ALL {
            let f = NumFormat { precision: p, ..full() };
            for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0, f64::MAX, f64::MIN, f64::MIN_POSITIVE, 1e-300, 5e-324, 999_999_999_999_999.0, 1e15, 0.5, -0.5, 2.5, 1.005] {
                let s = format_number(v, &f);
                assert!(!s.is_empty(), "{v} with {p:?}");
                assert!(!s.contains("NaN") || v.is_nan());
            }
        }
        assert_eq!(format_number(-0.0, &f), "0", "no minus zero");
        assert!(!format_number(-1e-20, &NumFormat { precision: Precision::Fixed(3), ..f }).starts_with('−'), "rounds to zero: no minus");
        assert_eq!(format_number(999_999_999_999_999.0, &NumFormat { group: None, ..f }), "999999999999999");
        assert_eq!(format_number(1e15, &f), "1E+15");
        for v in [f64::NAN, f64::INFINITY, -0.0, 1e300, 1e-300, 0.1] {
            let s = plain_number(v);
            assert!(!s.is_empty());
            if v.is_finite() {
                // What is copied reads back as the same number.
                let back: f64 = s.replace('E', "e").parse().unwrap();
                assert!((back - v).abs() <= v.abs() * 1e-14, "{v} → {s} → {back}");
            }
        }
        assert_eq!(pretty_expr("", &f), "");
        let _ = pretty_expr(&"(".repeat(10_000), &f);
        let _ = pretty_expr("1..2,,3EE5", &f);
    }

    #[test]
    fn precision_cycle() {
        assert_eq!(Precision::Full.next(), Precision::Fixed(0));
        assert_eq!(Precision::Fixed(3).next(), Precision::Full);
    }
}
